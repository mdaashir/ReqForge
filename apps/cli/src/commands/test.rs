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

    // Load environment if specified
    let env_vars = if let Some(name) = env_name {
        if let Ok(env_storage) = reqforge_core::environment::EnvironmentStorage::new(workspace_path)
        {
            if let Ok(env) = env_storage.load(name) {
                Some(
                    env.variables
                        .into_iter()
                        .filter(|v| v.enabled)
                        .map(|v| (v.key, v.value))
                        .collect::<std::collections::HashMap<_, _>>(),
                )
            } else {
                None
            }
        } else {
            None
        }
    } else {
        None
    };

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
                            println!("    - {}: {}", a.message, a.message);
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
    use super::report_results;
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
