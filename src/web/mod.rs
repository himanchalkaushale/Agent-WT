//! Local web UI: an axum JSON API plus embedded static assets.
//!
//! The server binds to loopback by default and requires a per-process token in
//! the `X-Agentwt-Token` header for every API call. Mutating actions run the
//! `agentwt` binary in a subprocess so their output is captured and returned.

use std::{fs, net::SocketAddr, path::PathBuf, process::Command, sync::Arc};

use axum::{
    Json, Router,
    body::Body,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use rust_embed::RustEmbed;
use serde::{Deserialize, Serialize};

use crate::{Error, Result, cli::ServeArgs, worktree::Service};

#[derive(RustEmbed)]
#[folder = "web/dist/"]
struct Assets;

#[derive(Clone)]
struct AppState {
    service: Arc<Service>,
    token: String,
    host: String,
    port: u16,
    /// Extra origins allowed to call the API, e.g. a Vite dev server.
    allowed_origins: Vec<String>,
}

pub fn serve(service: Service, args: ServeArgs) -> Result<()> {
    if args.status {
        return serve_status();
    }
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    runtime.block_on(serve_async(service, args))
}

async fn serve_async(service: Service, args: ServeArgs) -> Result<()> {
    let ServeArgs {
        port,
        host,
        open,
        token,
        allow_origin,
        status: _,
    } = args;
    let token = token.unwrap_or_else(generate_token);
    // Resolve the state directory before the service is moved into the router.
    let state_dir = service.state_dir().to_owned();
    let state = AppState {
        service: Arc::new(service),
        token: token.clone(),
        host: host.clone(),
        port,
        allowed_origins: allow_origin,
    };
    let app = Router::new()
        .route("/api/health", get(health))
        .route("/api/snapshot", get(snapshot))
        .route("/api/pr", get(pr))
        .route("/api/worktrees/{name}/logs", get(worktree_logs))
        .route("/api/worktrees/{name}/diff", get(worktree_diff))
        .route(
            "/api/worktrees/{name}/logs/download",
            get(worktree_logs_download),
        )
        .route("/api/actions/start", post(action_start))
        .route("/api/actions/batch-start", post(action_batch_start))
        .route("/api/actions/merge/preview", post(action_merge_preview))
        .route("/api/actions/merge", post(action_merge))
        .route("/api/actions/push", post(action_push))
        .route("/api/actions/open", post(action_open))
        .route("/api/actions/sync", post(action_sync))
        .route("/api/actions/stop", post(action_stop))
        .route("/api/actions/cleanup", post(action_cleanup))
        .route("/api/actions/forget", post(action_forget))
        .route("/api/actions/reconcile", post(action_reconcile))
        .route("/api/actions/gc", post(action_gc))
        .route("/api/actions/doctor", post(action_doctor))
        .fallback(static_handler)
        .with_state(state);
    let addr: SocketAddr = format!("{host}:{port}")
        .parse()
        .map_err(|error| Error::Message(format!("invalid listen address: {error}")))?;
    let listener = tokio::net::TcpListener::bind(addr).await?;
    let local = listener.local_addr()?;
    let display_host = if host == "0.0.0.0" {
        "127.0.0.1"
    } else {
        host.as_str()
    };
    let url = format!("http://{display_host}:{}/?token={token}", local.port());
    // Record the URL so the token is recoverable after the terminal that
    // printed it is gone. Without this, a lost token means restarting the
    // server, which is exactly the trap that makes the browser show
    // "token is missing or out of date" with no way forward.
    let record = ServeRecord {
        pid: std::process::id(),
        port: local.port(),
        host: display_host.to_owned(),
        token: token.clone(),
        url: url.clone(),
    };
    let record_path = serve_record_path(&state_dir, local.port());
    if let Err(error) = write_serve_record(&record_path, &record) {
        eprintln!("agentwt: note: could not record the server URL: {error}");
    }
    println!("agentwt web UI: {url}");
    println!("press Ctrl+C to stop");
    if open {
        open_browser(&url);
    }
    let result = axum::serve(listener, app).await;
    // Best effort: Ctrl+C usually skips this, which is why `--status` also
    // checks whether the recorded process is still alive.
    let _ = fs::remove_file(&record_path);
    result?;
    Ok(())
}

/// What a running server records about itself so `--status` can print its URL.
#[derive(Serialize, Deserialize)]
struct ServeRecord {
    pid: u32,
    port: u16,
    host: String,
    token: String,
    url: String,
}

fn serve_record_path(state_dir: &std::path::Path, port: u16) -> PathBuf {
    state_dir.join(format!("serve-{port}.json"))
}

fn write_serve_record(path: &PathBuf, record: &ServeRecord) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let bytes = serde_json::to_vec_pretty(record)
        .map_err(|error| Error::Message(format!("cannot encode server record: {error}")))?;
    fs::write(path, bytes)?;
    // The file holds a live credential, so keep it owner-only where the
    // platform supports it.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

/// Print the URL of every server still running for this repository.
///
/// Records left behind by a server that exited are removed, so a stale entry
/// never sends the user to a dead port.
/// Print the URL of every server still running, across all repositories.
///
/// This deliberately does not need a repository: the whole point is to recover
/// a token when the terminal that printed it is gone, and the user may not be
/// standing in the repository any more. Records left behind by a server that
/// exited are removed, so a stale entry never sends the user to a dead port.
pub fn serve_status() -> Result<()> {
    let root = crate::config::state_root()?.join("repos");
    let mut printed = 0;
    if let Ok(repos) = fs::read_dir(&root) {
        for repo in repos.flatten() {
            let Ok(entries) = fs::read_dir(repo.path()) else {
                continue;
            };
            for entry in entries.flatten() {
                if report_serve_record(&entry.path()) {
                    printed += 1;
                }
            }
        }
    }
    if printed == 0 {
        println!("no running agentwt server; start one with `agentwt serve`");
    }
    Ok(())
}

/// Print one server record if its process is alive, and delete it otherwise.
fn report_serve_record(path: &std::path::Path) -> bool {
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("");
    if !name.starts_with("serve-") || !name.ends_with(".json") {
        return false;
    }
    let Ok(bytes) = fs::read(path) else {
        return false;
    };
    let Ok(record) = serde_json::from_slice::<ServeRecord>(&bytes) else {
        return false;
    };
    if crate::platform::process_identity(record.pid).is_some() {
        println!("{}", record.url);
        true
    } else {
        // The server is gone; drop the record so it is not reported again.
        let _ = fs::remove_file(path);
        false
    }
}

async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({ "ok": true }))
}

async fn snapshot(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if !authorized(&state, &headers) {
        return unauthorized();
    }
    let service = Arc::clone(&state.service);
    match tokio::task::spawn_blocking(move || service.snapshot()).await {
        Ok(Ok(snapshot)) => Json(snapshot).into_response(),
        Ok(Err(error)) => error_response(error),
        Err(error) => error_response(Error::Message(format!("snapshot task failed: {error}"))),
    }
}

async fn pr(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if !authorized(&state, &headers) {
        return unauthorized();
    }
    let service = Arc::clone(&state.service);
    match tokio::task::spawn_blocking(move || service.pr_statuses()).await {
        Ok(Ok(prs)) => Json(prs).into_response(),
        Ok(Err(error)) => error_response(error),
        Err(error) => error_response(Error::Message(format!("PR task failed: {error}"))),
    }
}

#[derive(Deserialize)]
struct StartRequest {
    name: String,
    agent: Option<String>,
    base: Option<String>,
    remote: Option<String>,
    #[serde(default)]
    no_launch: bool,
    prompt: Option<String>,
}

impl StartRequest {
    fn into_args(self) -> Vec<String> {
        let StartRequest {
            name,
            agent,
            base,
            remote,
            no_launch,
            prompt,
        } = self;
        let mut args = vec!["start".to_string(), name];
        if let Some(agent) = agent
            && !agent.is_empty()
        {
            args.push("--agent".into());
            args.push(agent);
        }
        if let Some(base) = base
            && !base.is_empty()
        {
            args.push("--base".into());
            args.push(base);
        }
        if let Some(remote) = remote
            && !remote.is_empty()
        {
            args.push("--remote".into());
            args.push(remote);
        }
        if no_launch {
            args.push("--no-launch".into());
        }
        if let Some(prompt) = prompt {
            let trimmed = prompt.trim();
            if !trimmed.is_empty() {
                args.push("--prompt".into());
                args.push(trimmed.to_owned());
            }
        }
        args
    }
}

async fn action_start(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<StartRequest>,
) -> Response {
    if !authorized(&state, &headers) {
        return unauthorized();
    }
    run_cli(state, request.into_args()).await
}

#[derive(Deserialize)]
struct BatchStartRequest {
    sessions: Vec<StartRequest>,
}

async fn action_batch_start(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<BatchStartRequest>,
) -> Response {
    if !authorized(&state, &headers) {
        return unauthorized();
    }
    let mut results = vec![];
    for session in request.sessions {
        let name = session.name.clone();
        let response = run_cli(state.clone(), session.into_args()).await;
        let (status, body) = split_json(response).await;
        let ok = body
            .get("ok")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false)
            && status.is_success();
        results.push(serde_json::json!({
            "name": name,
            "ok": ok,
            "stdout": body.get("stdout").cloned().unwrap_or(serde_json::Value::Null),
            "stderr": body.get("stderr").cloned().unwrap_or_else(|| {
                body.get("error").cloned().unwrap_or(serde_json::Value::Null)
            }),
        }));
    }
    Json(serde_json::json!({ "results": results })).into_response()
}

#[derive(Deserialize)]
struct MergeRequest {
    name: String,
    target: Option<String>,
}

async fn action_merge_preview(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<MergeRequest>,
) -> Response {
    if !authorized(&state, &headers) {
        return unauthorized();
    }
    let service = Arc::clone(&state.service);
    match tokio::task::spawn_blocking(move || {
        service.merge_preview(&request.name, request.target.as_deref())
    })
    .await
    {
        Ok(Ok(preview)) => Json(preview).into_response(),
        Ok(Err(error)) => error_response(error),
        Err(error) => error_response(Error::Message(format!("merge preview failed: {error}"))),
    }
}

async fn action_merge(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<MergeRequest>,
) -> Response {
    if !authorized(&state, &headers) {
        return unauthorized();
    }
    let mut args = vec!["merge".to_string(), request.name];
    if let Some(target) = request.target
        && !target.is_empty()
    {
        args.push("--into".into());
        args.push(target);
    }
    run_cli(state, args).await
}

#[derive(Deserialize)]
struct PushRequest {
    name: String,
    target: Option<String>,
    remote: Option<String>,
}

async fn action_push(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<PushRequest>,
) -> Response {
    if !authorized(&state, &headers) {
        return unauthorized();
    }
    let mut args = vec!["push".to_string(), request.name];
    if let Some(target) = request.target
        && !target.is_empty()
    {
        args.push("--into".into());
        args.push(target);
    }
    if let Some(remote) = request.remote
        && !remote.is_empty()
    {
        args.push("--remote".into());
        args.push(remote);
    }
    run_cli(state, args).await
}

#[derive(Deserialize)]
struct LogsQuery {
    #[serde(default = "default_lines")]
    lines: usize,
}

fn default_lines() -> usize {
    200
}

async fn worktree_logs(
    State(state): State<AppState>,
    headers: HeaderMap,
    axum::extract::Path(name): axum::extract::Path<String>,
    axum::extract::Query(query): axum::extract::Query<LogsQuery>,
) -> Response {
    if !authorized(&state, &headers) {
        return unauthorized();
    }
    let service = Arc::clone(&state.service);
    let lines = query.lines.clamp(1, 5_000);
    match tokio::task::spawn_blocking(move || service.logs_view(&name, lines)).await {
        Ok(Ok(view)) => Json(view).into_response(),
        Ok(Err(error)) => error_response(error),
        Err(error) => error_response(Error::Message(format!("logs task failed: {error}"))),
    }
}

async fn worktree_logs_download(
    State(state): State<AppState>,
    headers: HeaderMap,
    axum::extract::Path(name): axum::extract::Path<String>,
) -> Response {
    if !authorized(&state, &headers) {
        return unauthorized();
    }
    let service = Arc::clone(&state.service);
    match tokio::task::spawn_blocking(move || service.logs_view(&name, 100_000)).await {
        Ok(Ok(view)) => (
            StatusCode::OK,
            [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
            view.lines.join("\n"),
        )
            .into_response(),
        Ok(Err(error)) => error_response(error),
        Err(error) => error_response(Error::Message(format!("logs task failed: {error}"))),
    }
}

async fn worktree_diff(
    State(state): State<AppState>,
    headers: HeaderMap,
    axum::extract::Path(name): axum::extract::Path<String>,
) -> Response {
    if !authorized(&state, &headers) {
        return unauthorized();
    }
    let service = Arc::clone(&state.service);
    match tokio::task::spawn_blocking(move || service.diff_data(&name)).await {
        Ok(Ok(diff)) => Json(diff).into_response(),
        Ok(Err(error)) => error_response(error),
        Err(error) => error_response(Error::Message(format!("diff task failed: {error}"))),
    }
}

/// Reads the JSON body and status out of an axum response.
async fn split_json(response: axum::response::Response) -> (StatusCode, serde_json::Value) {
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), 10 * 1024 * 1024)
        .await
        .unwrap_or_default();
    let value = serde_json::from_slice(&bytes).unwrap_or_else(|_| serde_json::json!({}));
    (status, value)
}

#[derive(Deserialize)]
struct OpenRequest {
    name: String,
    #[serde(default)]
    agent: bool,
}

async fn action_open(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<OpenRequest>,
) -> Response {
    if !authorized(&state, &headers) {
        return unauthorized();
    }
    let mut args = vec!["open".to_string(), request.name];
    if request.agent {
        args.push("--agent".into());
    }
    run_cli(state, args).await
}

#[derive(Deserialize)]
struct NameRequest {
    name: String,
}

async fn action_sync(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<NameRequest>,
) -> Response {
    if !authorized(&state, &headers) {
        return unauthorized();
    }
    run_cli(state, vec!["sync".into(), request.name]).await
}

#[derive(Deserialize)]
struct StopRequest {
    name: String,
    #[serde(default)]
    force: bool,
}

async fn action_stop(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<StopRequest>,
) -> Response {
    if !authorized(&state, &headers) {
        return unauthorized();
    }
    let mut args = vec!["stop".to_string(), request.name];
    if request.force {
        args.push("--force".into());
    }
    run_cli(state, args).await
}

#[derive(Deserialize)]
struct CleanupRequest {
    name: String,
    #[serde(default)]
    keep_branch: bool,
    #[serde(default)]
    force_unmerged: bool,
    #[serde(default)]
    force_dirty: bool,
    /// Stop a running agent for this session before removing it.
    #[serde(default)]
    stop: bool,
    /// Throw the session away: implies stop, force-dirty, and force-unmerged.
    #[serde(default)]
    discard: bool,
}

async fn action_cleanup(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<CleanupRequest>,
) -> Response {
    if !authorized(&state, &headers) {
        return unauthorized();
    }
    let mut args = vec!["cleanup".to_string(), request.name, "--yes".into()];
    if request.keep_branch {
        args.push("--keep-branch".into());
    }
    if request.force_unmerged {
        args.push("--force-unmerged".into());
    }
    if request.force_dirty {
        args.push("--force-dirty".into());
    }
    if request.stop {
        args.push("--stop".into());
    }
    if request.discard {
        args.push("--discard".into());
    }
    run_cli(state, args).await
}

async fn action_forget(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<NameRequest>,
) -> Response {
    if !authorized(&state, &headers) {
        return unauthorized();
    }
    run_cli(state, vec!["forget".into(), request.name, "--yes".into()]).await
}

#[derive(Deserialize)]
struct ReconcileRequest {
    #[serde(default)]
    drop_stale: bool,
    #[serde(default)]
    prune: bool,
}

async fn action_reconcile(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<ReconcileRequest>,
) -> Response {
    if !authorized(&state, &headers) {
        return unauthorized();
    }
    let mut args = vec!["reconcile".to_string(), "--yes".into()];
    if request.drop_stale {
        args.push("--drop-stale".into());
    }
    if request.prune {
        args.push("--prune".into());
    }
    run_cli(state, args).await
}

async fn action_gc(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if !authorized(&state, &headers) {
        return unauthorized();
    }
    run_cli(state, vec!["gc".into(), "--yes".into()]).await
}

#[derive(Deserialize)]
struct DoctorRequest {
    #[serde(default)]
    repair: bool,
}

async fn action_doctor(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<DoctorRequest>,
) -> Response {
    if !authorized(&state, &headers) {
        return unauthorized();
    }
    let mut args = vec!["doctor".to_string()];
    if request.repair {
        args.push("--repair".into());
        args.push("--yes".into());
    }
    run_cli(state, args).await
}

async fn run_cli(state: AppState, args: Vec<String>) -> Response {
    let executable = match std::env::current_exe() {
        Ok(path) => path,
        Err(error) => return error_response(Error::Io(error)),
    };
    let cwd = state.service.repo_root().to_owned();
    let mut full_args = vec![
        "--git".to_string(),
        state
            .service
            .git_executable()
            .to_string_lossy()
            .into_owned(),
        "--lock-timeout".to_string(),
        state.service.lock_timeout_secs().to_string(),
    ];
    full_args.extend(args);
    let result = tokio::task::spawn_blocking(move || {
        Command::new(executable)
            .args(&full_args)
            .current_dir(&cwd)
            .output()
    })
    .await;
    match result {
        Ok(Ok(output)) => {
            let body = serde_json::json!({
                "ok": output.status.success(),
                "code": output.status.code(),
                "stdout": String::from_utf8_lossy(&output.stdout),
                "stderr": String::from_utf8_lossy(&output.stderr),
            });
            Json(body).into_response()
        }
        Ok(Err(error)) => error_response(Error::Io(error)),
        Err(error) => error_response(Error::Message(format!("action task failed: {error}"))),
    }
}

fn authorized(state: &AppState, headers: &HeaderMap) -> bool {
    let token_ok = headers
        .get("x-agentwt-token")
        .and_then(|value| value.to_str().ok())
        == Some(state.token.as_str());
    token_ok && origin_ok(&state.host, state.port, &state.allowed_origins, headers)
}

fn origin_ok(host: &str, port: u16, allowed: &[String], headers: &HeaderMap) -> bool {
    let host = if host == "0.0.0.0" { "127.0.0.1" } else { host };
    match headers
        .get(header::ORIGIN)
        .and_then(|value| value.to_str().ok())
    {
        Some(origin) => {
            origin == format!("http://{host}:{port}")
                || origin == format!("http://localhost:{port}")
                // Explicitly allowed origins, such as a Vite dev server. These
                // are opt-in per invocation so the default stays loopback-only.
                || allowed.iter().any(|candidate| candidate == origin)
        }
        None => true,
    }
}

fn unauthorized() -> Response {
    (
        StatusCode::UNAUTHORIZED,
        Json(serde_json::json!({ "error": "missing or invalid token" })),
    )
        .into_response()
}

fn error_response(error: Error) -> Response {
    let status = match error.exit_code() {
        2 => StatusCode::BAD_REQUEST,
        3 => StatusCode::CONFLICT,
        4 => StatusCode::FAILED_DEPENDENCY,
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    };
    (
        status,
        Json(serde_json::json!({ "error": error.to_string() })),
    )
        .into_response()
}

async fn static_handler(uri: axum::http::Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    if path.starts_with("api/") {
        return (StatusCode::NOT_FOUND, "not found").into_response();
    }
    let path = if path.is_empty() { "index.html" } else { path };
    if let Some(content) = Assets::get(path) {
        return asset_response(path, content.data.into_owned());
    }
    if let Some(content) = Assets::get("index.html") {
        return asset_response("index.html", content.data.into_owned());
    }
    (StatusCode::NOT_FOUND, "not found").into_response()
}

fn asset_response(path: &str, data: Vec<u8>) -> Response {
    let mime = mime_guess::from_path(path).first_or_octet_stream();
    let mut response = Response::new(Body::from(data));
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        mime.as_ref().parse().expect("valid mime type"),
    );
    response.headers_mut().insert(
        "referrer-policy",
        "no-referrer".parse().expect("valid header value"),
    );
    response
}

fn generate_token() -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(&std::process::id().to_le_bytes());
    if let Ok(now) = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
        hasher.update(&now.as_nanos().to_le_bytes());
    }
    hasher.update(format!("{:?}", std::time::Instant::now()).as_bytes());
    hasher.finalize().to_hex()[..32].to_string()
}

fn open_browser(url: &str) {
    #[cfg(target_os = "windows")]
    {
        let _ = Command::new("cmd").args(["/c", "start", "", url]).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("open").arg(url).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = Command::new("xdg-open").arg(url).spawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_tokens_are_long_and_unique() {
        let first = generate_token();
        let second = generate_token();
        assert_eq!(first.len(), 32);
        assert_ne!(first, second);
    }

    #[test]
    fn origin_check_accepts_loopback_and_rejects_others() {
        let mut headers = HeaderMap::new();
        headers.insert(header::ORIGIN, "http://127.0.0.1:7878".parse().unwrap());
        assert!(origin_ok("127.0.0.1", 7878, &[], &headers));
        headers.insert(header::ORIGIN, "http://evil.example".parse().unwrap());
        assert!(!origin_ok("127.0.0.1", 7878, &[], &headers));
    }

    #[test]
    fn origin_check_allows_explicitly_permitted_dev_origins() {
        let mut headers = HeaderMap::new();
        headers.insert(header::ORIGIN, "http://localhost:5173".parse().unwrap());
        // Rejected by default: the dev server is not the served page.
        assert!(!origin_ok("127.0.0.1", 7878, &[], &headers));
        // Accepted only when the user opted in.
        let allowed = vec!["http://localhost:5173".to_owned()];
        assert!(origin_ok("127.0.0.1", 7878, &allowed, &headers));
        // An unrelated origin is still rejected.
        headers.insert(header::ORIGIN, "http://evil.example".parse().unwrap());
        assert!(!origin_ok("127.0.0.1", 7878, &allowed, &headers));
    }
}
