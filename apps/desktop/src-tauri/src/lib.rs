use reqforge_core::collection::CollectionStorage;
use reqforge_core::environment::{Environment, EnvironmentStorage};
use reqforge_core::history::{HistoryEntry, HistoryStorage};
use reqforge_core::import::{
    BrunoImporter, CurlImporter, Importer, InsomniaImporter, PostmanImporter,
};
use reqforge_core::request::{Request as CoreRequest, Response as CoreResponse};
use reqforge_core::testing::{Assertion, AssertionType, TestRunner, TestStatus};
use reqforge_core::{Collection, HttpHandler, ProtocolHandler, Result as CoreResult};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{command, Manager};

mod keychain;
mod oauth;

/// Application state shared across Tauri commands
pub struct AppState {
    pub workspace_root: Mutex<Option<PathBuf>>,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            workspace_root: Mutex::new(None),
        }
    }

    fn with_workspace_root(path: PathBuf) -> Self {
        Self {
            workspace_root: Mutex::new(Some(path)),
        }
    }

    pub fn get_workspace_root(&self) -> PathBuf {
        let guard = self.workspace_root.lock().unwrap();
        if let Some(ref path) = *guard {
            path.clone()
        } else {
            std::env::current_dir()
                .unwrap_or_else(|_| PathBuf::from("."))
                .join("workspace")
        }
    }

    fn initialize_default_workspace(app_data_dir: PathBuf) -> CoreResult<Self> {
        let workspace_root = app_data_dir.join("workspace");
        std::fs::create_dir_all(&workspace_root).map_err(|error| {
            reqforge_core::Error::other(format!("initialize workspace: {error}"))
        })?;
        Ok(Self::with_workspace_root(workspace_root))
    }

    pub fn storage(&self) -> CoreResult<CollectionStorage> {
        let root = self.get_workspace_root();
        Ok(CollectionStorage::new(root))
    }

    pub fn env_storage(&self) -> CoreResult<EnvironmentStorage> {
        let root = self.get_workspace_root();
        let env_dir = root.join("environments");
        EnvironmentStorage::new(env_dir).map_err(|e| reqforge_core::Error::other(e.to_string()))
    }
}

/// Frontend ping request payload
#[derive(Debug, Serialize, Deserialize)]
pub struct PingRequest {
    pub message: String,
}

/// Frontend ping response payload
#[derive(Debug, Serialize, Deserialize)]
pub struct PingResponse {
    pub message: String,
    pub timestamp: u64,
}

/// Initialise the workspace at the given directory path
#[command]
fn init_workspace(state: tauri::State<'_, AppState>, path: String) -> CoreResult<()> {
    let path_buf = PathBuf::from(path);
    *state.workspace_root.lock().unwrap() = Some(path_buf);
    Ok(())
}

/// Initialise a workspace and seed it with the bundled starter collections
/// if no collections exist yet. Returns the count of collections written.
#[command]
async fn bootstrap_workspace(state: tauri::State<'_, AppState>, path: String) -> CoreResult<usize> {
    let path_buf = PathBuf::from(path);
    *state.workspace_root.lock().unwrap() = Some(path_buf);

    let storage = state.storage()?;
    let count = reqforge_core::samples::seed_into(&storage).await?;
    Ok(count)
}

/// Test command: ping the Rust backend
#[command]
fn ping(request: PingRequest) -> PingResponse {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();

    PingResponse {
        message: format!("Pong: {}", request.message),
        timestamp: now,
    }
}

/// Get the application version
#[command]
fn get_app_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

/// Get the application name
#[command]
fn get_app_name() -> String {
    env!("CARGO_PKG_NAME").to_string()
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct IpcResponse {
    status: u16,
    status_text: String,
    headers: std::collections::HashMap<String, String>,
    body: String,
    // Display text is lossy; keep the captured bytes for assertion evaluation.
    body_bytes: Vec<u8>,
    cookies: Vec<IpcCookie>,
    timing: IpcResponseTiming,
    size: IpcResponseSize,
    url: String,
    protocol: String,
    content_type: Option<String>,
    is_text: bool,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct IpcCookie {
    name: String,
    value: String,
    domain: String,
    path: String,
    secure: bool,
    http_only: bool,
    expires: Option<i64>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct IpcResponseTiming {
    dns_ms: u64,
    connect_ms: u64,
    tls_ms: u64,
    send_ms: u64,
    wait_ms: u64,
    receive_ms: u64,
    total_ms: u64,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct IpcResponseSize {
    headers: u64,
    body: u64,
    total: u64,
}

impl From<CoreResponse> for IpcResponse {
    fn from(response: CoreResponse) -> Self {
        Self {
            status: response.status,
            status_text: response.status_text,
            headers: response.headers,
            body: String::from_utf8_lossy(&response.body.content).into_owned(),
            body_bytes: response.body.content,
            cookies: response
                .cookies
                .into_iter()
                .map(|cookie| IpcCookie {
                    name: cookie.name,
                    value: cookie.value,
                    domain: cookie.domain,
                    path: cookie.path,
                    secure: cookie.secure,
                    http_only: cookie.http_only,
                    expires: cookie.expires,
                })
                .collect(),
            timing: IpcResponseTiming {
                dns_ms: response.timing.dns_ms,
                connect_ms: response.timing.connect_ms,
                tls_ms: response.timing.tls_ms,
                send_ms: response.timing.send_ms,
                wait_ms: response.timing.wait_ms,
                receive_ms: response.timing.receive_ms,
                total_ms: response.timing.total_ms,
            },
            size: IpcResponseSize {
                headers: response.size.headers,
                body: response.size.body,
                total: response.size.total,
            },
            url: response.url,
            protocol: response.protocol,
            content_type: response.body.content_type,
            is_text: response.body.is_text,
        }
    }
}

impl From<IpcResponse> for CoreResponse {
    fn from(response: IpcResponse) -> Self {
        use reqforge_core::request::{Cookie, ResponseBody, ResponseSize, ResponseTiming};

        Self {
            status: response.status,
            status_text: response.status_text,
            headers: response.headers,
            body: ResponseBody {
                content: response.body_bytes,
                content_type: response.content_type,
                is_text: response.is_text,
            },
            cookies: response
                .cookies
                .into_iter()
                .map(|cookie| Cookie {
                    name: cookie.name,
                    value: cookie.value,
                    domain: cookie.domain,
                    path: cookie.path,
                    secure: cookie.secure,
                    http_only: cookie.http_only,
                    expires: cookie.expires,
                })
                .collect(),
            timing: ResponseTiming {
                dns_ms: response.timing.dns_ms,
                connect_ms: response.timing.connect_ms,
                tls_ms: response.timing.tls_ms,
                send_ms: response.timing.send_ms,
                wait_ms: response.timing.wait_ms,
                receive_ms: response.timing.receive_ms,
                total_ms: response.timing.total_ms,
            },
            size: ResponseSize {
                headers: response.size.headers,
                body: response.size.body,
                total: response.size.total,
            },
            url: response.url,
            protocol: response.protocol,
        }
    }
}

/// Send an HTTP request through the core engine and map its response to the UI IPC contract.
async fn send_request_inner(request: CoreRequest) -> CoreResult<IpcResponse> {
    let handler = HttpHandler::new();
    handler.send(request).await.map(Into::into)
}

#[command]
async fn send_request(request: CoreRequest) -> CoreResult<IpcResponse> {
    send_request_inner(request).await
}

/// Test assertion payload from the frontend (matches `AssertionConfig`)
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TestAssertionPayload {
    StatusCode {
        expected: u16,
    },
    ResponseTime {
        #[serde(rename = "maxMs")]
        max_ms: u64,
    },
    BodyContains {
        substring: String,
    },
    BodyMatches {
        pattern: String,
    },
    HeaderEquals {
        header: String,
        expected: String,
    },
    HeaderContains {
        header: String,
        substring: String,
    },
    JsonPath {
        path: String,
        expected: String,
    },
    ContentType {
        expected: String,
    },
}

impl From<TestAssertionPayload> for AssertionType {
    fn from(p: TestAssertionPayload) -> Self {
        match p {
            TestAssertionPayload::StatusCode { expected } => AssertionType::StatusCode { expected },
            TestAssertionPayload::ResponseTime { max_ms } => AssertionType::ResponseTime { max_ms },
            TestAssertionPayload::BodyContains { substring } => {
                AssertionType::BodyContains { substring }
            }
            TestAssertionPayload::BodyMatches { pattern } => AssertionType::BodyMatches { pattern },
            TestAssertionPayload::HeaderEquals { header, expected } => {
                AssertionType::HeaderEquals { header, expected }
            }
            TestAssertionPayload::HeaderContains { header, substring } => {
                AssertionType::HeaderContains { header, substring }
            }
            TestAssertionPayload::JsonPath { path, expected } => {
                AssertionType::JsonPath { path, expected }
            }
            TestAssertionPayload::ContentType { expected } => {
                AssertionType::ContentType { expected }
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssertionInput {
    pub name: String,
    #[serde(flatten)]
    pub assertion: TestAssertionPayload,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TestRunResult {
    pub name: String,
    pub status: TestStatus,
    pub assertions: Vec<AssertionResultPayload>,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssertionResultPayload {
    pub passed: bool,
    pub message: String,
    pub expected: Option<String>,
    pub actual: Option<String>,
}

/// Run a set of assertions against an already-captured response
#[command]
fn run_tests(
    response: IpcResponse,
    suite_name: String,
    assertions: Vec<AssertionInput>,
) -> CoreResult<TestRunResult> {
    let response = CoreResponse::from(response);
    let mut runner = TestRunner::new(&suite_name);
    for a in assertions {
        runner = runner.add(Assertion {
            name: a.name,
            assertion: a.assertion.into(),
        });
    }

    let result = runner.run(&response)?;

    Ok(TestRunResult {
        name: result.name,
        status: result.status,
        assertions: result
            .assertions
            .into_iter()
            .map(|a| AssertionResultPayload {
                passed: a.passed,
                message: a.message,
                expected: a.expected,
                actual: a.actual,
            })
            .collect(),
        duration_ms: result.duration_ms,
    })
}

// === Collection commands ===

#[command]
async fn save_collection(
    state: tauri::State<'_, AppState>,
    collection: Collection,
) -> CoreResult<()> {
    let storage = state.storage()?;
    storage.save(&collection).await
}

#[command]
async fn load_collection(state: tauri::State<'_, AppState>, id: String) -> CoreResult<Collection> {
    let storage = state.storage()?;
    storage.load(&id).await
}

#[command]
async fn list_collections(state: tauri::State<'_, AppState>) -> CoreResult<Vec<Collection>> {
    let storage = state.storage()?;
    storage.list_all().await
}

#[command]
async fn delete_collection(state: tauri::State<'_, AppState>, id: String) -> CoreResult<()> {
    let storage = state.storage()?;
    storage.delete(&id).await
}

// === Import commands ===

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ImportFormat {
    Postman,
    Curl,
    Insomnia,
    Bruno,
    Auto,
}

/// Import a collection from a string of content.
///
/// `format` may be `postman`, `curl`, `insomnia`, or `auto` (content sniff).
#[command]
async fn import_collection(
    state: tauri::State<'_, AppState>,
    content: String,
    format: ImportFormat,
    save: bool,
) -> CoreResult<Collection> {
    let collection = match format {
        ImportFormat::Postman => PostmanImporter.import(&content)?,
        ImportFormat::Curl => CurlImporter.import(&content)?,
        ImportFormat::Insomnia => InsomniaImporter.import(&content)?,
        ImportFormat::Bruno => BrunoImporter.import(&content)?,
        ImportFormat::Auto => reqforge_core::import::detect_importer(&content)
            .ok_or_else(|| reqforge_core::Error::other("Could not detect import format"))?
            .import(&content)?,
    };

    if save {
        let storage = state.storage()?;
        storage.save(&collection).await?;
    }

    Ok(collection)
}

/// Import environments bundled with an Insomnia export.
#[command]
fn import_environments(content: String) -> CoreResult<Vec<reqforge_core::Environment>> {
    InsomniaImporter
        .import_environments(&content)
        .map_err(Into::into)
}

// === History commands ===

/// Save a history entry to disk
#[command]
async fn record_history(state: tauri::State<'_, AppState>, entry: HistoryEntry) -> CoreResult<()> {
    let root = state.workspace_root.lock().unwrap().clone();
    let root = root.ok_or_else(|| reqforge_core::Error::config("Workspace not initialised"))?;
    let storage = HistoryStorage::new(root);
    storage.append(entry).await
}

/// List history entries (newest first)
#[command]
async fn list_history(
    state: tauri::State<'_, AppState>,
    limit: Option<usize>,
) -> CoreResult<Vec<HistoryEntry>> {
    let root = state.workspace_root.lock().unwrap().clone();
    let root = root.ok_or_else(|| reqforge_core::Error::config("Workspace not initialised"))?;
    let storage = HistoryStorage::new(root);
    storage.list(limit).await
}

/// Search history by URL / method / status
#[command]
async fn search_history(
    state: tauri::State<'_, AppState>,
    needle: String,
    limit: Option<usize>,
) -> CoreResult<Vec<HistoryEntry>> {
    let root = state.workspace_root.lock().unwrap().clone();
    let root = root.ok_or_else(|| reqforge_core::Error::config("Workspace not initialised"))?;
    let storage = HistoryStorage::new(root);
    storage.search(&needle, limit.unwrap_or(50)).await
}

/// Clear all history
#[command]
async fn clear_history(state: tauri::State<'_, AppState>) -> CoreResult<()> {
    let root = state.workspace_root.lock().unwrap().clone();
    let root = root.ok_or_else(|| reqforge_core::Error::config("Workspace not initialised"))?;
    let storage = HistoryStorage::new(root);
    storage.clear().await
}

/// Replay a request from history. Returns the original request so the
/// frontend can re-send it via the existing `send_request` command.
#[command]
async fn replay_history(state: tauri::State<'_, AppState>, id: String) -> CoreResult<CoreRequest> {
    let root = state.workspace_root.lock().unwrap().clone();
    let root = root.ok_or_else(|| reqforge_core::Error::config("Workspace not initialised"))?;
    let storage = HistoryStorage::new(root);

    let entry = storage
        .list(Some(1000))
        .await?
        .into_iter()
        .find(|e| e.id == id)
        .ok_or_else(|| reqforge_core::Error::other(format!("History entry {} not found", id)))?;

    Ok(entry.request)
}

// === Environment commands ===

/// Save an environment to disk
#[command]
fn save_environment(state: tauri::State<'_, AppState>, env: Environment) -> CoreResult<()> {
    let storage = state.env_storage()?;
    storage
        .save(&env)
        .map_err(|e| reqforge_core::Error::other(e.to_string()))
}

/// Rename an environment while preserving its data and preventing destination collisions.
#[command]
fn rename_environment(
    state: tauri::State<'_, AppState>,
    old_name: String,
    env: Environment,
) -> CoreResult<()> {
    let storage = state.env_storage()?;
    storage
        .rename(&old_name, &env)
        .map_err(|e| reqforge_core::Error::other(e.to_string()))
}

/// Load an environment from disk
#[command]
fn load_environment(state: tauri::State<'_, AppState>, name: String) -> CoreResult<Environment> {
    let storage = state.env_storage()?;
    storage
        .load(&name)
        .map_err(|e| reqforge_core::Error::other(e.to_string()))
}

/// List all available environments
#[command]
fn list_environments(state: tauri::State<'_, AppState>) -> CoreResult<Vec<String>> {
    let storage = state.env_storage()?;
    storage
        .list()
        .map_err(|e| reqforge_core::Error::other(e.to_string()))
}

/// Delete an environment from disk
#[command]
fn delete_environment(state: tauri::State<'_, AppState>, name: String) -> CoreResult<()> {
    let storage = state.env_storage()?;
    storage
        .delete(&name)
        .map_err(|e| reqforge_core::Error::other(e.to_string()))
}

/// Start the OAuth 2.0 PKCE flow (browser popup + loopback listener).
#[command]
async fn start_oauth_flow(
    req: crate::oauth::OAuthFlowRequest,
) -> CoreResult<crate::oauth::OAuthFlowResult> {
    crate::oauth::run_oauth_flow(req).await
}

/// Save a credential to the OS keychain.
#[command]
async fn keychain_set(workspace_root: String, account: String, value: String) -> CoreResult<()> {
    crate::keychain::keychain_set_with_index(workspace_root, account, value)
        .await
        .map_err(reqforge_core::Error::other)
}

/// Retrieve a credential from the OS keychain.
#[command]
async fn keychain_get(account: String) -> CoreResult<Option<String>> {
    crate::keychain::keychain_get(account)
        .await
        .map_err(reqforge_core::Error::other)
}

/// Delete a credential from the OS keychain.
#[command]
async fn keychain_delete(account: String) -> CoreResult<bool> {
    crate::keychain::keychain_delete(account)
        .await
        .map_err(reqforge_core::Error::other)
}

/// List all credentials stored in the OS keychain (workspace-scoped).
#[command]
async fn keychain_list(workspace_root: String) -> CoreResult<Vec<crate::keychain::CredentialMeta>> {
    crate::keychain::keychain_list(workspace_root)
        .await
        .map_err(reqforge_core::Error::other)
}

pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let app_data_dir = app.path().app_data_dir()?;
            let state = AppState::initialize_default_workspace(app_data_dir)?;
            let storage = state.storage()?;
            tauri::async_runtime::block_on(reqforge_core::samples::seed_into(&storage))?;
            app.manage(state);
            Ok(())
        })
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            init_workspace,
            bootstrap_workspace,
            ping,
            get_app_version,
            get_app_name,
            send_request,
            run_tests,
            save_collection,
            load_collection,
            list_collections,
            delete_collection,
            import_collection,
            record_history,
            list_history,
            search_history,
            clear_history,
            save_environment,
            rename_environment,
            load_environment,
            list_environments,
            delete_environment,
            import_environments,
            replay_history,
            start_oauth_flow,
            keychain_set,
            keychain_get,
            keychain_delete,
            keychain_list,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_send_request_ipc_round_trip_with_loopback_server() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut received = Vec::new();
            let mut chunk = [0_u8; 512];
            loop {
                let count = socket.read(&mut chunk).await.unwrap();
                if count == 0 {
                    break;
                }
                received.extend_from_slice(&chunk[..count]);
                if received.windows(4).any(|window| window == b"\r\n\r\n") {
                    let headers = String::from_utf8_lossy(&received);
                    let content_length = headers
                        .lines()
                        .find_map(|line| {
                            let (name, value) = line.split_once(':')?;
                            name.eq_ignore_ascii_case("content-length")
                                .then(|| value.trim().parse::<usize>().ok())
                                .flatten()
                        })
                        .unwrap_or(0);
                    let header_end = received
                        .windows(4)
                        .position(|window| window == b"\r\n\r\n")
                        .unwrap()
                        + 4;
                    if received.len() >= header_end + content_length {
                        break;
                    }
                }
            }

            let response_body = r#"{"ok":true}"#;
            let response = format!(
                "HTTP/1.1 201 Created\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                response_body.len(),
                response_body
            );
            socket.write_all(response.as_bytes()).await.unwrap();
            received
        });

        let mut request = CoreRequest::new(
            reqforge_core::HttpMethod::Post,
            format!("http://{address}/native-send?from=ipc"),
        );
        request.headers.push(reqforge_core::request::KeyValue {
            key: "x-contract".to_string(),
            value: "loopback".to_string(),
            enabled: true,
            description: None,
        });
        request.params.push(reqforge_core::request::KeyValue {
            key: "page".to_string(),
            value: "3".to_string(),
            enabled: true,
            description: None,
        });
        request.body.content_type = Some("application/json".to_string());
        request.body.content = r#"{"request":true}"#.to_string();
        request.settings.timeout_ms = Some(2_000);

        let response = send_request_inner(request).await.unwrap();
        let received = server.await.unwrap();
        let request_text = String::from_utf8_lossy(&received);
        let request_line = request_text.lines().next().unwrap();

        assert_eq!(request_line, "POST /native-send?from=ipc&page=3 HTTP/1.1");
        assert!(request_text
            .to_ascii_lowercase()
            .contains("x-contract: loopback"));
        assert!(request_text
            .to_ascii_lowercase()
            .contains("content-type: application/json"));
        assert!(request_text.contains(r#"{"request":true}"#));
        assert_eq!(response.status, 201);
        assert_eq!(response.status_text, "Created");
        assert_eq!(response.body, r#"{"ok":true}"#);
        assert_eq!(response.content_type.as_deref(), Some("application/json"));
        assert!(response.is_text);
    }

    #[test]
    fn test_ipc_response_matches_ui_camelcase_contract() {
        let response = CoreResponse {
            status: 200,
            status_text: "OK".to_string(),
            headers: std::collections::HashMap::new(),
            body: reqforge_core::request::ResponseBody {
                content: b"{\"ok\":true}".to_vec(),
                content_type: Some("application/json".to_string()),
                is_text: true,
            },
            cookies: vec![reqforge_core::request::Cookie {
                name: "session".to_string(),
                value: "abc".to_string(),
                domain: "example.com".to_string(),
                path: "/".to_string(),
                secure: true,
                http_only: true,
                expires: None,
            }],
            timing: reqforge_core::ResponseTiming {
                dns_ms: 1,
                connect_ms: 2,
                tls_ms: 3,
                send_ms: 4,
                wait_ms: 5,
                receive_ms: 6,
                total_ms: 21,
            },
            size: reqforge_core::request::ResponseSize {
                headers: 10,
                body: 11,
                total: 21,
            },
            url: "https://example.com".to_string(),
            protocol: "HTTP/1.1".to_string(),
        };

        let payload = serde_json::to_value(IpcResponse::from(response)).unwrap();
        assert_eq!(payload["statusText"], "OK");
        assert_eq!(payload["body"], "{\"ok\":true}");
        assert_eq!(payload["contentType"], "application/json");
        assert_eq!(payload["isText"], true);
        assert_eq!(payload["timing"]["dnsMs"], 1);
        assert_eq!(payload["timing"]["totalMs"], 21);
        assert_eq!(payload["size"]["total"], 21);
        assert_eq!(payload["cookies"][0]["httpOnly"], true);
        let ui_response: serde_json::Value = serde_json::from_value(payload.clone()).unwrap();
        assert_eq!(ui_response["statusText"], "OK");
        assert_eq!(ui_response["body"], "{\"ok\":true}");
        assert_eq!(ui_response["timing"]["totalMs"], 21);
        assert!(payload.get("status_text").is_none());
    }

    #[test]
    fn test_ui_response_payload_runs_response_time_assertion() {
        let core_response = CoreResponse {
            status: 200,
            status_text: "OK".to_string(),
            headers: std::collections::HashMap::new(),
            body: reqforge_core::request::ResponseBody {
                content: b"ok".to_vec(),
                content_type: Some("text/plain".to_string()),
                is_text: true,
            },
            cookies: Vec::new(),
            timing: reqforge_core::ResponseTiming {
                total_ms: 25,
                ..Default::default()
            },
            size: reqforge_core::request::ResponseSize::default(),
            url: "http://127.0.0.1/test".to_string(),
            protocol: "HTTP/1.1".to_string(),
        };
        let response_payload = serde_json::to_value(IpcResponse::from(core_response)).unwrap();
        let response: IpcResponse = serde_json::from_value(response_payload).unwrap();
        let assertions: Vec<AssertionInput> = serde_json::from_value(serde_json::json!([
            {"name": "fast enough", "type": "response_time", "maxMs": 100}
        ]))
        .expect("UI response-time assertion uses camelCase maxMs");

        let result = run_tests(response, "Request Tests".to_string(), assertions).unwrap();

        assert_eq!(result.status, TestStatus::Passed);
        assert_eq!(result.assertions.len(), 1);
        assert!(result.assertions[0].passed);
    }

    #[test]
    fn test_ipc_deserialize_rename_environment_payload() {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct RenameEnvironmentArgs {
            old_name: String,
            env: Environment,
        }

        let payload = serde_json::json!({
            "oldName": "dev",
            "env": {
                "id": "environment-id",
                "name": "staging",
                "variables": [],
                "created_at": "2026-01-01T00:00:00Z",
                "updated_at": "2026-01-01T00:00:00Z"
            }
        });
        let args: RenameEnvironmentArgs = serde_json::from_value(payload).unwrap();

        assert_eq!(args.old_name, "dev");
        assert_eq!(args.env.name, "staging");
        assert_eq!(args.env.id, "environment-id");
    }

    #[test]
    fn test_ipc_deserialize_ui_request_payload() {
        // Matches the JSON payload produced by useRequest hook in packages/ui
        let payload = serde_json::json!({
            "request": {
                "id": "11111111-2222-3333-4444-555555555555",
                "name": "Untitled Request",
                "method": "GET",
                "url": "https://httpbin.org/get",
                "headers": [{ "key": "x-test", "value": "enabled", "enabled": true }],
                "params": [{ "key": "page", "value": "2", "enabled": true }],
                "body": { "mode": "json", "contentType": "application/json", "content": "{\"ok\":true}" },
                "auth": { "auth_type": "bearer", "config": { "token": "ipc-token" } },
                "settings": {
                    "timeout_ms": 4321,
                    "follow_redirects": false,
                    "max_redirects": 4,
                    "verify_ssl": false,
                    "proxy_url": "http://127.0.0.1:8080",
                    "retry_count": 2,
                    "retry_delay_ms": 250
                }
            }
        });

        #[derive(Deserialize)]
        struct SendRequestArgs {
            request: CoreRequest,
        }

        let args: SendRequestArgs = serde_json::from_value(payload)
            .expect("Tauri IPC should deserialize UI request payload");

        assert_eq!(args.request.id, "11111111-2222-3333-4444-555555555555");
        assert_eq!(args.request.name, "Untitled Request");
        assert_eq!(args.request.url, "https://httpbin.org/get");
        assert_eq!(args.request.method, reqforge_core::HttpMethod::Get);
        assert_eq!(args.request.headers[0].key, "x-test");
        assert_eq!(args.request.params[0].value, "2");
        assert_eq!(
            args.request.body.content_type.as_deref(),
            Some("application/json")
        );
        assert_eq!(args.request.body.content, "{\"ok\":true}");
        assert_eq!(
            args.request.auth.as_ref().unwrap().auth_type,
            reqforge_core::request::AuthType::Bearer
        );
        assert_eq!(
            args.request.auth.as_ref().unwrap().config["token"],
            "ipc-token"
        );
        assert_eq!(args.request.settings.timeout_ms, Some(4321));
        assert_eq!(args.request.settings.follow_redirects, false);
        assert_eq!(args.request.settings.max_redirects, 4);
        assert_eq!(args.request.settings.verify_ssl, false);
        assert_eq!(
            args.request.settings.proxy_url.as_deref(),
            Some("http://127.0.0.1:8080")
        );
        assert_eq!(args.request.settings.retry_count, 2);
        assert_eq!(args.request.settings.retry_delay_ms, 250);

        let legacy_body: reqforge_core::request::Body = serde_json::from_value(serde_json::json!({
            "content_type": "text/plain",
            "content": "legacy",
            "mode": "text"
        }))
        .expect("legacy persisted body content_type remains supported");
        assert_eq!(legacy_body.content_type.as_deref(), Some("text/plain"));
    }

    fn test_workspace_path(label: &str) -> PathBuf {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("reqforge-{label}-{unique}"))
    }

    #[test]
    fn test_default_workspace_uses_stable_app_data_root() {
        let app_data_dir = test_workspace_path("app-data");
        let state = AppState::initialize_default_workspace(app_data_dir.clone()).unwrap();
        let expected = app_data_dir.join("workspace");

        assert_eq!(state.get_workspace_root(), expected);
        assert!(expected.is_dir());
        assert!(state.storage().is_ok());
        assert!(state.env_storage().is_ok());
        std::fs::remove_dir_all(app_data_dir).unwrap();
    }

    #[tokio::test]
    async fn test_workspace_seeding_preserves_existing_collection() {
        let app_data_dir = test_workspace_path("seed");
        let state = AppState::initialize_default_workspace(app_data_dir.clone()).unwrap();
        let storage = state.storage().unwrap();
        let mut existing = Collection::new("Keep my collection");
        existing.id = "existing-id".to_string();
        storage.save(&existing).await.unwrap();

        reqforge_core::samples::seed_into(&storage).await.unwrap();

        let loaded = storage.load("existing-id").await.unwrap();
        assert_eq!(loaded.name, "Keep my collection");
        std::fs::remove_dir_all(app_data_dir).unwrap();
    }

    #[test]
    fn test_ipc_collection_request_item_flattens_with_single_identity() {
        use reqforge_core::collection::CollectionItem;
        use reqforge_core::HttpMethod;

        let mut collection = Collection::new("IPC contract");
        let mut request = CoreRequest::new(HttpMethod::Get, "https://example.com/posts");
        request.id = "request-id".to_string();
        request.name = "List posts".to_string();
        collection.items.push(CollectionItem::Request { request });

        let payload = serde_json::to_value(&collection).unwrap();
        let item = &payload["items"][0];
        assert_eq!(item["type"], "request");
        assert_eq!(item["id"], "request-id");
        assert_eq!(item["name"], "List posts");
        assert_eq!(item["method"], "GET");
        assert_eq!(item["url"], "https://example.com/posts");
        assert!(
            item.get("request").is_none(),
            "request item is flattened for the UI: {item}"
        );

        // The payload the UI saves back must deserialize into the same model.
        let round_tripped: Collection = serde_json::from_value(payload).unwrap();
        assert!(round_tripped.find_request("request-id").is_some());
    }
}
