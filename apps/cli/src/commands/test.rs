//! `reqforge test` — run tests from a collection.
//!
//! Executes every request in the collection through the test runner and
//! reports pass/fail per request.

use crate::OutputFormat;
use anyhow::{Context, Result};
use reqforge_core::collection::{CollectionRunner, CollectionStorage, RunMode};
use reqforge_core::request::RequestExecutor;
use reqforge_core::testing::{AssertionResult, TestResult, TestStatus};
use std::path::Path;

fn load_test_environment(
    workspace_path: &Path,
    name: &str,
) -> Result<std::collections::HashMap<String, String>> {
    let storage = reqforge_core::environment::EnvironmentStorage::new(workspace_path)
        .context("Failed to access environments in workspace")?;
    let environment = storage
        .load(name)
        .with_context(|| format!("Environment '{name}' not found"))?;
    Ok(environment
        .variables
        .into_iter()
        .filter(|variable| variable.enabled)
        .map(|variable| (variable.key, variable.value))
        .collect())
}

fn format_assertion_failure(assertion: &AssertionResult) -> String {
    match (&assertion.expected, &assertion.actual) {
        (Some(expected), Some(actual)) => format!(
            "{} (expected: {}; actual: {})",
            assertion.message, expected, actual
        ),
        _ => assertion.message.clone(),
    }
}

fn report_results(results: &[reqforge_core::collection::CollectionRunResult]) -> Vec<TestResult> {
    results
        .iter()
        .map(|result| {
            if let Some(test_result) = &result.test_result {
                let mut test_result = test_result.clone();
                if test_result.status == TestStatus::Error {
                    test_result.status = TestStatus::Failed;
                }
                return test_result;
            }

            let (status, assertions) = match &result.error {
                Some(error) => (
                    TestStatus::Failed,
                    vec![AssertionResult::failed(format!("Request error: {error}"))],
                ),
                None => (TestStatus::Passed, Vec::new()),
            };
            TestResult {
                name: result.request_name.clone(),
                status,
                assertions,
                duration_ms: result.duration_ms,
            }
        })
        .collect()
}

pub async fn execute(
    workspace: &str,
    collection_id: &str,
    env_name: Option<&str>,
    format: OutputFormat,
) -> Result<()> {
    let workspace_path = Path::new(workspace);
    let storage = CollectionStorage::new(workspace_path);
    let collection = storage
        .load(collection_id)
        .await
        .context("collection not found")?;

    // A requested environment must load successfully; silently running without it can
    // produce misleading results when collection requests depend on its variables.
    let env_vars = env_name
        .map(|name| load_test_environment(workspace_path, name))
        .transpose()?;

    let executor = RequestExecutor::new()?;
    let runner = CollectionRunner::new(executor);

    let summary = runner
        .run(
            &collection,
            None,
            RunMode::Sequential,
            env_vars.as_ref(),
            None,
        )
        .await?;

    let report_results = report_results(&summary.results);

    match format {
        OutputFormat::Human => {
            println!("Collection: {}", summary.collection_name);
            println!(
                "Results: {} total, {} passed, {} failed, {} errors",
                summary.total, summary.passed, summary.failed, summary.errors
            );
            println!("Duration: {} ms", summary.total_duration_ms);
            println!();
            for r in &summary.results {
                let icon = if r.error.is_some() {
                    "❌"
                } else if r.test_result.as_ref().map(|t| t.status)
                    == Some(reqforge_core::testing::TestStatus::Passed)
                {
                    "✅"
                } else {
                    "❌"
                };
                println!(
                    "  {} {} — {} {} ({} ms)",
                    icon, r.request_name, r.method, r.status, r.duration_ms
                );
                if let Some(ref tr) = r.test_result {
                    for a in &tr.assertions {
                        if !a.passed {
                            println!("    - {}", format_assertion_failure(a));
                        }
                    }
                }
                if let Some(ref err) = r.error {
                    println!("    error: {}", err);
                }
            }
        }
        OutputFormat::Json => {
            let json = reqforge_core::testing::reporter::generate_json(&report_results)?;
            println!("{}", json);
        }
        OutputFormat::Junit => {
            let xml = reqforge_core::testing::reporter::generate_junit_xml(&report_results)?;
            println!("{}", xml);
        }
    }

    if summary.errors + summary.failed > 0 {
        anyhow::bail!("{} tests failed", summary.failed + summary.errors);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{format_assertion_failure, load_test_environment, report_results};
    use reqforge_core::collection::CollectionRunResult;
    use reqforge_core::testing::reporter::{generate_json, generate_junit_xml};
    use reqforge_core::testing::{AssertionResult, TestResult, TestStatus};

    fn run_result(
        name: &str,
        test_result: Option<TestResult>,
        error: Option<&str>,
    ) -> CollectionRunResult {
        CollectionRunResult {
            request_id: name.to_string(),
            request_name: name.to_string(),
            url: "http://localhost".to_string(),
            method: "GET".to_string(),
            status: if error.is_some() { 0 } else { 200 },
            duration_ms: 3,
            size_bytes: 0,
            test_result,
            error: error.map(str::to_string),
        }
    }

    #[test]
    fn requested_missing_environment_returns_an_error() {
        let workspace = std::env::temp_dir().join(format!(
            "reqforge-test-env-missing-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&workspace).unwrap();
        let error = load_test_environment(&workspace, "missing").unwrap_err();
        std::fs::remove_dir_all(workspace).unwrap();

        assert!(error
            .to_string()
            .contains("Environment 'missing' not found"));
    }

    #[test]
    fn human_assertion_failure_includes_expected_and_actual_values() {
        let assertion = AssertionResult::failed_with("status mismatch", "201", "200");
        assert_eq!(
            format_assertion_failure(&assertion),
            "status mismatch (expected: 201; actual: 200)"
        );

        let message_only = AssertionResult::failed("response assertion failed");
        assert_eq!(
            format_assertion_failure(&message_only),
            "response assertion failed"
        );
    }

    #[test]
    fn reports_each_collection_request_and_preserves_failures() {
        let results = vec![
            run_result("passed request", None, None),
            run_result(
                "failed assertion",
                Some(TestResult {
                    name: "failed assertion".to_string(),
                    status: TestStatus::Failed,
                    assertions: vec![AssertionResult::failed("expected 201")],
                    duration_ms: 3,
                }),
                None,
            ),
            run_result("transport error", None, Some("connection refused")),
            run_result(
                "test runner error",
                Some(TestResult {
                    name: "test runner error".to_string(),
                    status: TestStatus::Error,
                    assertions: Vec::new(),
                    duration_ms: 3,
                }),
                None,
            ),
        ];

        let report = report_results(&results);
        let json = generate_json(&report).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["summary"]["total"], 4);
        assert_eq!(parsed["summary"]["passed"], 1);
        assert_eq!(parsed["summary"]["failed"], 3);
        assert_eq!(parsed["tests"].as_array().unwrap().len(), 4);
        assert!(json.contains("connection refused"));

        let junit = generate_junit_xml(&report).unwrap();
        assert!(junit.contains("tests=\"4\""));
        assert!(junit.contains("passed request"));
        assert!(junit.contains("failed assertion"));
        assert!(junit.contains("transport error"));
        assert!(junit.contains("test runner error"));
        assert!(junit.contains("connection refused"));
    }
}
