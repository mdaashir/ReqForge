//! `reqforge run` - Run a collection or a single request

use crate::output;
use crate::OutputFormat;
use anyhow::{anyhow, Context, Result};
use colored::Colorize;
use reqforge_core::collection::{
    apply_request_defaults, Collection, CollectionItem, CollectionStorage,
};
use reqforge_core::environment::{EnvironmentStorage, VariableResolver};
use reqforge_core::request::{
    HttpMethod, Request as CoreRequest, RequestExecutor, Response as CoreResponse,
};
use serde::Serialize;
use std::collections::HashMap;
use std::path::Path;
use std::time::Instant;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct RunResult {
    pub collection_id: String,
    pub collection_name: String,
    pub request_name: String,
    pub url: String,
    pub method: String,
    pub status: u16,
    pub duration_ms: u64,
    pub body_size: u64,
    pub success: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct RunSummary {
    pub results: Vec<RunResult>,
    pub passed: usize,
    pub total: usize,
}

pub fn calculate_summary(results: Vec<RunResult>) -> RunSummary {
    let passed = results.iter().filter(|r| r.success).count();
    let total = results.len();
    RunSummary {
        results,
        passed,
        total,
    }
}

fn escape_xml(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn run_error_diagnostic(name: &str, error: &str, format: OutputFormat) -> Option<String> {
    (format == OutputFormat::Human).then(|| format!("{name}: {error}"))
}

pub fn generate_json_report(summary: &RunSummary) -> serde_json::Value {
    serde_json::json!({
        "results": summary.results,
        "summary": { "passed": summary.passed, "total": summary.total }
    })
}

pub fn generate_junit_report(collection_name: &str, summary: &RunSummary) -> String {
    let mut xml = String::new();
    xml.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    let failures = summary.total - summary.passed;
    xml.push_str(&format!(
        "<testsuite name=\"{}\" tests=\"{}\" failures=\"{}\" errors=\"0\">\n",
        escape_xml(collection_name),
        summary.total,
        failures
    ));
    for result in &summary.results {
        let class = result.request_name.replace(' ', "_");
        let time_secs = result.duration_ms as f64 / 1000.0;
        if result.success {
            xml.push_str(&format!(
                "  <testcase name=\"{}\" classname=\"{}\" time=\"{:.3}\" />\n",
                escape_xml(&result.request_name),
                escape_xml(&class),
                time_secs
            ));
        } else {
            xml.push_str(&format!(
                "  <testcase name=\"{}\" classname=\"{}\" time=\"{:.3}\">\n",
                escape_xml(&result.request_name),
                escape_xml(&class),
                time_secs
            ));
            xml.push_str(&format!(
                "    <failure message=\"{}\">Status: {}</failure>\n",
                escape_xml(result.error.as_deref().unwrap_or("Request failed")),
                result.status
            ));
            xml.push_str("  </testcase>\n");
        }
    }
    xml.push_str("</testsuite>\n");
    xml
}

pub fn build_resolver(
    workspace_path: &Path,
    collection: &Collection,
    env_name: Option<&str>,
) -> Result<VariableResolver> {
    let mut resolver = VariableResolver::new();
    let coll_vars: HashMap<String, String> = collection
        .variables
        .iter()
        .filter(|variable| variable.enabled)
        .map(|variable| (variable.key.clone(), variable.value.clone()))
        .collect();
    resolver.set_collection(coll_vars);

    if let Some(name) = env_name {
        let env_storage = EnvironmentStorage::new(workspace_path)
            .map_err(|e| anyhow!("Failed to access environments in workspace: {e}"))?;
        let env = env_storage
            .load(name)
            .with_context(|| format!("Environment '{name}' not found"))?;
        resolver.set_environment(env);
    }

    Ok(resolver)
}

/// Flatten all requests in a collection into a vec of (request, name)
fn flatten_requests(items: &[CollectionItem]) -> Vec<(String, CoreRequest)> {
    fn walk(items: &[CollectionItem], out: &mut Vec<(String, CoreRequest)>) {
        for item in items {
            match item {
                CollectionItem::Request { name, request, .. } => {
                    out.push((name.clone(), request.clone()));
                }
                CollectionItem::Folder { children, .. } => {
                    walk(children, out);
                }
            }
        }
    }
    let mut out = Vec::new();
    walk(items, &mut out);
    out
}

async fn execute_one(
    executor: &RequestExecutor,
    req: CoreRequest,
    resolver: &VariableResolver,
) -> Result<CoreResponse> {
    executor
        .execute_with_resolver(req, resolver)
        .await
        .context("Request execution failed")
}

pub async fn run_collection(
    workspace_path: &Path,
    collection: &Collection,
    request_name: Option<&str>,
    env_name: Option<&str>,
    format: OutputFormat,
) -> Result<RunSummary> {
    let resolver = build_resolver(workspace_path, collection, env_name)?;
    let executor = RequestExecutor::new()?;

    let requests = flatten_requests(&collection.items);

    if requests.is_empty() {
        return Err(anyhow!(
            "Collection '{}' contains no requests",
            collection.name
        ));
    }

    // Filter to a single request if requested
    let to_run: Vec<(String, CoreRequest)> = if let Some(name) = request_name {
        requests
            .into_iter()
            .filter(|(n, _)| n == name)
            .collect::<Vec<_>>()
            .into_iter()
            .filter(|v| !v.1.url.is_empty())
            .collect()
    } else {
        requests
            .into_iter()
            .filter(|(_, r)| !r.url.is_empty())
            .collect()
    };

    if to_run.is_empty() {
        return Err(anyhow!("No matching requests to run"));
    }

    output::print_header(&format!("Running {} request(s)", to_run.len()), format);

    let mut results: Vec<RunResult> = Vec::with_capacity(to_run.len());

    for (name, mut req) in to_run {
        if req.name.is_empty() {
            req.name = name.clone();
        }
        if req.id.is_empty() {
            req.id = uuid::Uuid::new_v4().to_string();
        }
        // Default to GET when missing
        if matches!(&req.method, HttpMethod::Custom(s) if s.is_empty()) {
            req.method = HttpMethod::Get;
        }

        let resolved_url = resolver
            .resolve(&req.url)
            .unwrap_or_else(|_| resolver.resolve_lenient(&req.url));
        let method = req.method.to_string();
        let start = Instant::now();

        let req = apply_request_defaults(collection, &req);
        match execute_one(&executor, req, &resolver).await {
            Ok(response) => {
                let duration_ms = start.elapsed().as_millis() as u64;
                let success = (200..400).contains(&response.status);

                let result = RunResult {
                    collection_id: collection.id.clone(),
                    collection_name: collection.name.clone(),
                    request_name: name.clone(),
                    url: response.url,
                    method: method.clone(),
                    status: response.status,
                    duration_ms,
                    body_size: response.size.body,
                    success,
                    error: None,
                };

                if format == OutputFormat::Human {
                    let marker = if success {
                        "✓".green().to_string()
                    } else {
                        "✗".red().to_string()
                    };
                    println!(
                        "  {} {} {} ({}ms) - {}",
                        marker,
                        method.cyan(),
                        name,
                        duration_ms,
                        format!("{}", response.status).bold()
                    );
                }

                results.push(result);
            }
            Err(err) => {
                let duration_ms = start.elapsed().as_millis() as u64;
                if let Some(diagnostic) = run_error_diagnostic(&name, &err.to_string(), format) {
                    output::print_error(&diagnostic, format);
                }

                results.push(RunResult {
                    collection_id: collection.id.clone(),
                    collection_name: collection.name.clone(),
                    request_name: name.clone(),
                    url: resolved_url,
                    method: method.clone(),
                    status: 0,
                    duration_ms,
                    body_size: 0,
                    success: false,
                    error: Some(err.to_string()),
                });
            }
        }
    }

    let summary = calculate_summary(results);

    // Final summary
    output::print_header("Summary", format);
    match format {
        OutputFormat::Human => {
            println!("  {}/{} passed", summary.passed, summary.total);
        }
        OutputFormat::Json => {
            output::print_json(&generate_json_report(&summary))?;
        }
        OutputFormat::Junit => {
            println!("{}", generate_junit_report(&collection.name, &summary));
        }
    }

    Ok(summary)
}

pub async fn execute(
    workspace: &str,
    collection_id: &str,
    request_name: Option<&str>,
    env_name: Option<&str>,
    format: OutputFormat,
) -> Result<()> {
    let path = Path::new(workspace);
    let storage = CollectionStorage::new(path);

    let collection: Collection = storage
        .load(collection_id)
        .await
        .with_context(|| format!("Collection '{}' not found", collection_id))?;

    let summary = run_collection(path, &collection, request_name, env_name, format).await?;

    if summary.passed < summary.total || summary.total == 0 {
        std::process::exit(2);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use reqforge_core::environment::Environment;

    #[test]
    fn test_calculate_summary_counts_transport_errors_in_total() {
        let results = vec![
            RunResult {
                collection_id: "col-1".into(),
                collection_name: "Col".into(),
                request_name: "Req Success".into(),
                url: "https://example.com/ok".into(),
                method: "GET".into(),
                status: 200,
                duration_ms: 10,
                body_size: 100,
                success: true,
                error: None,
            },
            RunResult {
                collection_id: "col-1".into(),
                collection_name: "Col".into(),
                request_name: "Req 404".into(),
                url: "https://example.com/notfound".into(),
                method: "GET".into(),
                status: 404,
                duration_ms: 12,
                body_size: 20,
                success: false,
                error: None,
            },
            RunResult {
                collection_id: "col-1".into(),
                collection_name: "Col".into(),
                request_name: "Req Transport Error".into(),
                url: "https://example.com/down".into(),
                method: "GET".into(),
                status: 0,
                duration_ms: 5,
                body_size: 0,
                success: false,
                error: Some("connection refused".into()),
            },
        ];

        let summary = calculate_summary(results);
        assert_eq!(summary.total, 3);
        assert_eq!(summary.passed, 1);

        let json = serde_json::to_value(&summary).unwrap();
        assert_eq!(json["total"], 3);
        assert_eq!(json["passed"], 1);
        assert_eq!(
            json["results"][2]["error"],
            serde_json::Value::String("connection refused".into())
        );
        assert_eq!(json["results"][2]["status"], 0);
    }

    #[test]
    fn machine_reports_include_failures_without_separate_diagnostics() {
        let summary = calculate_summary(vec![RunResult {
            collection_id: "collection".into(),
            collection_name: "API".into(),
            request_name: "offline request".into(),
            url: "http://localhost:1".into(),
            method: "GET".into(),
            status: 0,
            duration_ms: 4,
            body_size: 0,
            success: false,
            error: Some("connection refused".into()),
        }]);

        let json = generate_json_report(&summary);
        assert_eq!(json["summary"]["total"], 1);
        assert_eq!(json["results"][0]["error"], "connection refused");
        assert!(
            run_error_diagnostic("offline request", "connection refused", OutputFormat::Json)
                .is_none()
        );
        assert!(
            run_error_diagnostic("offline request", "connection refused", OutputFormat::Junit)
                .is_none()
        );
        assert_eq!(
            run_error_diagnostic("offline request", "connection refused", OutputFormat::Human),
            Some("offline request: connection refused".to_string())
        );

        let junit = generate_junit_report("API", &summary);
        assert!(junit.contains("tests=\"1\" failures=\"1\""));
        assert!(junit.contains("<failure message=\"connection refused\">Status: 0</failure>"));
    }

    #[test]
    fn junit_report_escapes_xml_text_and_attributes() {
        let summary = calculate_summary(vec![RunResult {
            collection_id: "collection".into(),
            collection_name: "unused".into(),
            request_name: "request <one> & \"two\" 'three'".into(),
            url: "http://localhost".into(),
            method: "GET".into(),
            status: 0,
            duration_ms: 3,
            body_size: 0,
            success: false,
            error: Some("failed: <bad> & \"quoted\" 'value'".into()),
        }]);

        let xml = generate_junit_report("suite <&> \"'", &summary);
        assert!(xml.contains("name=\"suite &lt;&amp;&gt; &quot;&apos;\""));
        assert!(xml.contains("request &lt;one&gt; &amp; &quot;two&quot; &apos;three&apos;"));
        assert!(xml.contains(
            "message=\"failed: &lt;bad&gt; &amp; &quot;quoted&quot; &apos;value&apos;\""
        ));
        assert_eq!(xml.matches("<testsuite ").count(), 1);
        assert_eq!(xml.matches("</testsuite>").count(), 1);
        assert_eq!(xml.matches("<testcase ").count(), 1);
        assert_eq!(xml.matches("</testcase>").count(), 1);
        assert_eq!(xml.matches("<failure ").count(), 1);
        assert_eq!(xml.matches("</failure>").count(), 1);
    }

    #[test]
    fn test_run_request_uses_shared_collection_defaults() {
        let mut collection = Collection::new("API");
        collection.auth = Some(reqforge_core::request::Auth {
            auth_type: reqforge_core::request::AuthType::Bearer,
            config: HashMap::from([("token".to_string(), "collection-token".to_string())]),
        });
        collection.headers.push(reqforge_core::request::KeyValue {
            key: "X-Collection".to_string(),
            value: "default".to_string(),
            enabled: true,
            description: None,
        });
        let mut request = CoreRequest::new(HttpMethod::Get, "http://127.0.0.1/");
        request.headers.push(reqforge_core::request::KeyValue {
            key: "x-collection".to_string(),
            value: "override".to_string(),
            enabled: true,
            description: None,
        });

        let effective = apply_request_defaults(&collection, &request);

        assert_eq!(
            effective.auth.unwrap().auth_type,
            reqforge_core::request::AuthType::Bearer
        );
        assert_eq!(effective.headers.len(), 1);
        assert_eq!(effective.headers[0].value, "override");
        assert!(request.auth.is_none());
    }

    #[test]
    fn test_build_resolver_with_collection_and_environment() {
        let temp_dir = std::env::temp_dir().join(format!("reqforge_test_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&temp_dir).unwrap();
        let env_storage = EnvironmentStorage::new(&temp_dir).unwrap();

        let mut env = Environment::new("staging");
        env.set("api_key", "secret-token");
        env.set("host", "staging.api.com");
        env_storage.save(&env).unwrap();

        let mut collection = Collection::new("API Tests");
        collection.variables.extend([
            reqforge_core::request::KeyValue {
                key: "base_path".into(),
                value: "/v1".into(),
                enabled: true,
                description: None,
            },
            reqforge_core::request::KeyValue {
                key: "host".into(),
                value: "disabled.example.com".into(),
                enabled: false,
                description: None,
            },
            reqforge_core::request::KeyValue {
                key: "disabled_only".into(),
                value: "must-not-resolve".into(),
                enabled: false,
                description: None,
            },
        ]);

        let resolver = build_resolver(&temp_dir, &collection, Some("staging")).unwrap();

        assert_eq!(
            resolver
                .resolve("https://{{host}}{{base_path}}/users")
                .unwrap(),
            "https://staging.api.com/v1/users"
        );
        assert_eq!(
            resolver.resolve("Bearer {{api_key}}").unwrap(),
            "Bearer secret-token"
        );
        assert!(matches!(
            resolver.resolve("{{disabled_only}}"),
            Err(reqforge_core::Error::VariableNotFound(name)) if name == "disabled_only"
        ));

        let _ = std::fs::remove_dir_all(&temp_dir);
    }
}
