//! The `subforge-mcp` server from the desktop app: discovery, supervised child
//! process for the loopback HTTP transport, status and tool listing.
//!
//! The app never binds a port itself and never speaks HTTP to the server: it
//! starts the existing standalone binary on `127.0.0.1` and probes the port
//! with a plain TCP connect.

use crate::config::AppConfig;
use serde::{Deserialize, Serialize};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use subforge_deps::{find_executable, HideWindow, SearchEnv};
use tauri::State;

pub const BINARY_NAME: &str = "subforge-mcp";
pub const LOOPBACK_HOST: &str = "127.0.0.1";
const START_TIMEOUT: Duration = Duration::from_millis(1500);
const VERSION_TIMEOUT: Duration = Duration::from_secs(3);
const PROBE_TIMEOUT: Duration = Duration::from_millis(250);

fn binary_file_name() -> &'static str {
    if cfg!(windows) {
        "subforge-mcp.exe"
    } else {
        BINARY_NAME
    }
}

#[cfg(unix)]
fn is_executable_file(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    path.is_file()
        && std::fs::metadata(path)
            .map(|m| m.permissions().mode() & 0o111 != 0)
            .unwrap_or(false)
}

#[cfg(not(unix))]
fn is_executable_file(path: &Path) -> bool {
    path.is_file()
}

/// Resolves the MCP binary in the documented order: configured path, bundled
/// tools directory, `<exe dir>/bin`, then `PATH`.
pub fn discover_with(
    configured: Option<&str>,
    bundled_dir: Option<&Path>,
    exe_dir: Option<&Path>,
    search: &SearchEnv,
) -> (Option<PathBuf>, &'static str) {
    if let Some(raw) = configured.map(str::trim).filter(|path| !path.is_empty()) {
        let path = PathBuf::from(raw);
        if is_executable_file(&path) {
            return (Some(path), "custom");
        }
    }
    if let Some(dir) = bundled_dir {
        let path = dir.join(binary_file_name());
        if is_executable_file(&path) {
            return (Some(path), "bundled");
        }
    }
    if let Some(dir) = exe_dir {
        let path = dir.join("bin").join(binary_file_name());
        if is_executable_file(&path) {
            return (Some(path), "beside_exe");
        }
    }
    if let Some(found) = find_executable(BINARY_NAME, search) {
        return (Some(found), "path");
    }
    (None, "not_found")
}

pub fn discover(cfg: &AppConfig) -> (Option<PathBuf>, &'static str) {
    let bundled = crate::tools::bundled_dir();
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf));
    discover_with(
        cfg.mcp_binary_path.as_deref(),
        bundled.as_deref(),
        exe_dir.as_deref(),
        &SearchEnv::from_process(),
    )
}

/// Only `"http"` and `"stdio"` are valid transports.
pub fn validate_transport(transport: &str) -> Result<&'static str, String> {
    match transport.trim() {
        "http" => Ok("http"),
        "stdio" => Ok("stdio"),
        other => Err(format!(
            "unsupported MCP transport {other:?}: expected \"http\" or \"stdio\""
        )),
    }
}

/// Arguments for the HTTP child. Refuses any host other than `127.0.0.1` so
/// the unauthenticated endpoint can never be exposed beyond loopback.
pub fn http_args_for(host: &str, port: u16) -> Result<Vec<String>, String> {
    if host != LOOPBACK_HOST {
        return Err(format!(
            "refusing to bind the MCP server to {host}: only {LOOPBACK_HOST} is allowed"
        ));
    }
    if port == 0 {
        return Err("MCP port must be between 1 and 65535".to_string());
    }
    Ok(vec!["--http".to_string(), format!("{host}:{port}")])
}

fn port_open(port: u16) -> bool {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    TcpStream::connect_timeout(&addr, PROBE_TIMEOUT).is_ok()
}

#[derive(Debug, Clone, Serialize)]
pub struct McpStatus {
    pub state: String,
    pub source: String,
    pub binary: Option<String>,
    pub version: Option<String>,
    pub transport: String,
    pub endpoint: Option<String>,
    pub port: u16,
    pub error: Option<String>,
    /// The app's own bundled tools directory, so a client that launches the
    /// server itself can point it at the same ffmpeg/mkvtoolnix the app uses.
    pub bundled_dir: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct McpTool {
    pub name: String,
    pub description: String,
}

struct ManagedChild {
    child: tokio::process::Child,
}

pub struct McpState {
    child: Mutex<Option<ManagedChild>>,
    last_error: Mutex<Option<String>>,
    version_cache: Mutex<Option<(PathBuf, Option<String>)>>,
}

impl Default for McpState {
    fn default() -> Self {
        Self::new()
    }
}

impl McpState {
    pub fn new() -> Self {
        Self {
            child: Mutex::new(None),
            last_error: Mutex::new(None),
            version_cache: Mutex::new(None),
        }
    }

    fn set_last_error(&self, message: Option<String>) {
        *self
            .last_error
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = message;
    }

    fn last_error(&self) -> Option<String> {
        self.last_error
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    fn version_for(&self, binary: &Path) -> Option<String> {
        let mut cache = self
            .version_cache
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if let Some((path, version)) = cache.as_ref() {
            if path == binary {
                return version.clone();
            }
        }
        let version = subforge_deps::tool_version_with_timeout(
            binary,
            "--version",
            VERSION_TIMEOUT,
        );
        *cache = Some((binary.to_path_buf(), version.clone()));
        version
    }

    /// Current status. `running` requires both a live child and an open TCP
    /// port on `127.0.0.1:<port>`.
    pub fn status(&self, cfg: &AppConfig) -> McpStatus {
        let (binary, source) = discover(cfg);
        let transport = cfg.mcp_transport.clone();
        let port = cfg.mcp_port;
        let endpoint = if transport == "http" {
            Some(format!("http://{LOOPBACK_HOST}:{port}/mcp"))
        } else {
            None
        };
        let binary_string = binary
            .as_ref()
            .map(|path| path.to_string_lossy().to_string());
        let version = binary.as_ref().and_then(|path| self.version_for(path));

        let mut state = if binary.is_none() {
            "not_found"
        } else if self.last_error().is_some() {
            "error"
        } else {
            "stopped"
        };
        let mut error = if state == "not_found" {
            None
        } else {
            self.last_error()
        };

        let mut child_alive = false;
        let mut exited_error = None;
        {
            let mut guard = self.child.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(managed) = guard.as_mut() {
                match managed.child.try_wait() {
                    Ok(Some(exit)) => {
                        exited_error = Some(format!("MCP server exited ({exit})"));
                    }
                    Ok(None) => child_alive = true,
                    Err(e) => {
                        exited_error = Some(format!("could not check the MCP server: {e}"));
                    }
                }
            }
            if exited_error.is_some() {
                *guard = None;
            }
        }

        if let Some(message) = exited_error {
            self.set_last_error(Some(message.clone()));
            error = Some(message);
            state = "error";
        } else if child_alive {
            if port_open(port) {
                state = "running";
                error = None;
            } else {
                state = "error";
                error = Some(format!(
                    "the MCP server is running but not accepting connections on {LOOPBACK_HOST}:{port}"
                ));
            }
        }

        McpStatus {
            state: state.to_string(),
            source: source.to_string(),
            binary: binary_string,
            version,
            transport,
            endpoint,
            port,
            error,
            bundled_dir: crate::tools::bundled_dir()
                .map(|dir| dir.to_string_lossy().to_string()),
        }
    }

    /// Start the HTTP child with `--http 127.0.0.1:<port>`. Starting when it
    /// is already running is a no-op that returns the current status.
    pub fn start(&self, cfg: &AppConfig) -> Result<McpStatus, String> {
        let transport = validate_transport(&cfg.mcp_transport)?;
        if transport == "stdio" {
            return Err(
                "stdio transport is launched by the MCP client itself; use the client configuration instead."
                    .to_string(),
            );
        }

        let already_running = {
            let mut guard = self.child.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(managed) = guard.as_mut() {
                match managed.child.try_wait() {
                    Ok(None) => true,
                    _ => {
                        *guard = None;
                        false
                    }
                }
            } else {
                false
            }
        };
        if already_running {
            return Ok(self.status(cfg));
        }

        let (binary, _source) = discover(cfg);
        let Some(binary) = binary else {
            return Err(
                "The MCP server binary was not found. Build it or point to it in Settings."
                    .to_string(),
            );
        };
        let args = http_args_for(LOOPBACK_HOST, cfg.mcp_port)?;

        self.set_last_error(None);
        let mut command = tokio::process::Command::new(&binary);
        command
            .args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        // The server resolves ffmpeg/mkvtoolnix from SUBFORGE_BUNDLED_DIR, then
        // `<its own exe dir>/bin`, then PATH. Without this it would not see the
        // tools the app ships with.
        if let Some(dir) = crate::tools::bundled_dir() {
            command.env("SUBFORGE_BUNDLED_DIR", dir);
        }
        command.hide_window();
        let mut child = command.spawn().map_err(|e| {
            let message = format!("could not start the MCP server: {e}");
            self.set_last_error(Some(message.clone()));
            message
        })?;

        if let Err(message) = wait_until_listening(&mut child, cfg.mcp_port, START_TIMEOUT) {
            let _ = child.start_kill();
            self.set_last_error(Some(message.clone()));
            return Err(message);
        }

        {
            let mut guard = self.child.lock().unwrap_or_else(|e| e.into_inner());
            *guard = Some(ManagedChild { child });
        }
        Ok(self.status(cfg))
    }

    /// Kill the child and await its exit.
    pub async fn stop(&self) {
        let managed = {
            let mut guard = self.child.lock().unwrap_or_else(|e| e.into_inner());
            guard.take()
        };
        if let Some(mut managed) = managed {
            let _ = managed.child.start_kill();
            let _ = managed.child.wait().await;
        }
        self.set_last_error(None);
    }

    /// Synchronous stop for the app exit hook.
    pub fn shutdown_blocking(&self) {
        let managed = {
            let mut guard = self.child.lock().unwrap_or_else(|e| e.into_inner());
            guard.take()
        };
        if let Some(mut managed) = managed {
            let _ = managed.child.start_kill();
            let deadline = Instant::now() + Duration::from_secs(1);
            loop {
                match managed.child.try_wait() {
                    Ok(Some(_)) | Err(_) => break,
                    Ok(None) if Instant::now() < deadline => {
                        std::thread::sleep(Duration::from_millis(10));
                    }
                    Ok(None) => break,
                }
            }
        }
        self.set_last_error(None);
    }
}

fn wait_until_listening(
    child: &mut tokio::process::Child,
    port: u16,
    timeout: Duration,
) -> Result<(), String> {
    let deadline = Instant::now() + timeout;
    loop {
        if port_open(port) {
            return Ok(());
        }
        match child.try_wait() {
            Ok(Some(status)) => {
                return Err(format!(
                    "the MCP server exited before accepting connections ({status})"
                ));
            }
            Err(e) => return Err(format!("could not check the MCP server: {e}")),
            Ok(None) => {}
        }
        if Instant::now() >= deadline {
            return Err(format!(
                "the MCP server did not start listening on {LOOPBACK_HOST}:{port}"
            ));
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}

pub fn parse_tools(json: &str) -> Result<Vec<McpTool>, String> {
    #[derive(Deserialize)]
    struct ToolSpec {
        name: String,
        #[serde(default)]
        description: String,
    }
    #[derive(Deserialize)]
    struct ToolList {
        tools: Vec<ToolSpec>,
    }
    let list: ToolList =
        serde_json::from_str(json).map_err(|e| format!("could not parse the tool list: {e}"))?;
    Ok(list
        .tools
        .into_iter()
        .map(|tool| McpTool {
            name: tool.name,
            description: tool.description,
        })
        .collect())
}

pub async fn tools() -> Result<Vec<McpTool>, String> {
    let cfg = AppConfig::load();
    let (binary, _source) = discover(&cfg);
    let Some(binary) = binary else {
        return Err(
            "The MCP server binary was not found. Build it or point to it in Settings.".to_string(),
        );
    };
    let mut command = tokio::process::Command::new(&binary);
    command
        .arg("--list-tools")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    command.hide_window();
    let output = command
        .output()
        .await
        .map_err(|e| format!("could not run the MCP server: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let detail = stderr.trim();
        return Err(if detail.is_empty() {
            format!("the MCP server exited with {}", output.status)
        } else {
            format!("the MCP server exited with {}: {detail}", output.status)
        });
    }
    let stdout =
        String::from_utf8(output.stdout).map_err(|e| format!("tool list is not UTF-8: {e}"))?;
    parse_tools(&stdout)
}

#[tauri::command]
pub fn mcp_status(state: State<'_, McpState>) -> McpStatus {
    state.status(&AppConfig::load())
}

#[tauri::command]
pub async fn mcp_start(state: State<'_, McpState>) -> Result<McpStatus, String> {
    let cfg = AppConfig::load();
    state.start(&cfg)
}

#[tauri::command]
pub async fn mcp_stop(state: State<'_, McpState>) -> Result<McpStatus, String> {
    state.stop().await;
    Ok(state.status(&AppConfig::load()))
}

#[tauri::command]
pub async fn mcp_tools() -> Result<Vec<McpTool>, String> {
    tools().await
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use subforge_deps::Os;

    fn temp_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("subforge_mcp_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn fake_exe(dir: &Path, name: &str) -> PathBuf {
        std::fs::create_dir_all(dir).unwrap();
        let path = dir.join(name);
        std::fs::write(&path, "#!/bin/sh\nexit 0\n").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    fn search_env(dirs: Vec<PathBuf>) -> SearchEnv {
        SearchEnv {
            dirs,
            os: Os::current(),
        }
    }

    #[test]
    fn discovery_follows_custom_bundled_beside_exe_then_path() {
        let root = temp_dir();
        let custom = fake_exe(&root.join("custom"), binary_file_name());
        let bundled = fake_exe(&root.join("bundled"), binary_file_name());
        let exe_dir = root.join("app");
        let beside = fake_exe(&exe_dir.join("bin"), binary_file_name());
        let path_dir = root.join("path");
        let on_path = fake_exe(&path_dir, binary_file_name());
        let search = search_env(vec![path_dir]);

        let (found, source) = discover_with(
            Some(custom.to_str().unwrap()),
            Some(&root.join("bundled")),
            Some(&exe_dir),
            &search,
        );
        assert_eq!(source, "custom");
        assert_eq!(found.as_deref(), Some(custom.as_path()));

        let (found, source) = discover_with(
            None,
            Some(&root.join("bundled")),
            Some(&exe_dir),
            &search,
        );
        assert_eq!(source, "bundled");
        assert_eq!(found.as_deref(), Some(bundled.as_path()));

        let (found, source) = discover_with(None, None, Some(&exe_dir), &search);
        assert_eq!(source, "beside_exe");
        assert_eq!(found.as_deref(), Some(beside.as_path()));

        let (found, source) = discover_with(None, None, None, &search);
        assert_eq!(source, "path");
        assert_eq!(found.as_deref(), Some(on_path.as_path()));

        let (found, source) = discover_with(None, None, None, &search_env(vec![]));
        assert_eq!(source, "not_found");
        assert_eq!(found, None);
    }

    #[test]
    fn a_missing_custom_path_falls_through_to_the_next_source() {
        let root = temp_dir();
        let bundled = fake_exe(&root.join("bundled"), binary_file_name());
        let (found, source) = discover_with(
            Some(root.join("missing").to_str().unwrap()),
            Some(&root.join("bundled")),
            None,
            &search_env(vec![]),
        );
        assert_eq!(source, "bundled");
        assert_eq!(found.as_deref(), Some(bundled.as_path()));
    }

    #[test]
    fn rejected_paths_are_ignored_and_blank_paths_are_not_custom() {
        let blank = "   ";
        let (found, source) = discover_with(Some(blank), None, None, &search_env(vec![]));
        assert_eq!(source, "not_found");
        assert_eq!(found, None);
    }

    #[test]
    fn only_http_and_stdio_transports_are_accepted() {
        assert_eq!(validate_transport("http").unwrap(), "http");
        assert_eq!(validate_transport("stdio").unwrap(), "stdio");
        assert!(validate_transport("").is_err());
        assert!(validate_transport("tcp").is_err());
        assert!(validate_transport("HTTP").is_err());
    }

    #[test]
    fn http_binding_refuses_every_host_but_loopback() {
        assert_eq!(
            http_args_for("127.0.0.1", 8091).unwrap(),
            vec!["--http".to_string(), "127.0.0.1:8091".to_string()]
        );
        for host in ["0.0.0.0", "::1", "localhost", "192.168.1.10", ""] {
            assert!(http_args_for(host, 8091).is_err(), "host {host:?}");
        }
        assert!(http_args_for("127.0.0.1", 0).is_err());
    }

    #[test]
    fn mcp_config_defaults_are_off_http_and_8091() {
        let cfg = AppConfig::default();
        assert!(!cfg.mcp_enabled);
        assert_eq!(cfg.mcp_transport, "http");
        assert_eq!(cfg.mcp_port, 8091);
        assert_eq!(cfg.mcp_binary_path, None);

        let parsed: AppConfig = serde_json::from_str(r#"{"theme":"dark"}"#).unwrap();
        assert!(!parsed.mcp_enabled);
        assert_eq!(parsed.mcp_transport, "http");
        assert_eq!(parsed.mcp_port, 8091);
        assert_eq!(parsed.mcp_binary_path, None);
    }

    #[test]
    fn tool_list_parses_names_and_descriptions() {
        let parsed = parse_tools(
            r#"{"tools":[{"name":"list_tracks","description":"List tracks","inputSchema":{}}]}"#,
        )
        .unwrap();
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].name, "list_tracks");
        assert_eq!(parsed[0].description, "List tracks");
        assert!(parse_tools("not json").is_err());
    }
}
