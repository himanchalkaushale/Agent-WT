use std::path::Path;

use crate::{
    Result,
    agent::{AgentAdapter, ConfiguredAgent},
    config::Config,
    platform,
    state::{RepositoryState, RepositoryStore, StateStore},
};

/// Appends one timestamped line to the session log. Logging is best-effort:
/// a failure to write must never break the supervised run.
fn log_line(store: &RepositoryStore, id: &str, message: &str) {
    use std::io::Write;
    let Ok(path) = store.log_path(id) else {
        return;
    };
    let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    else {
        return;
    };
    let _ = writeln!(file, "{message}");
}

pub fn run(
    store: &RepositoryStore,
    config: &Config,
    state: &mut RepositoryState,
    id: &str,
    args: &[String],
) -> Result<i32> {
    // One supervised runner per session. The lock is released by the OS when
    // this process exits, so a crashed runner never leaves a permanent lock.
    let _session_lock = store.try_session_lock(id)?.ok_or_else(|| {
        crate::Error::Safety(format!("session `{id}` already has a running agent"))
    })?;
    let index = state
        .sessions
        .iter()
        .position(|s| s.id == id)
        .ok_or_else(|| crate::Error::SessionNotFound(id.into()))?;
    let path = state.sessions[index].path.to_path()?;
    let agent_name = state.sessions[index].agent.clone();
    let adapter = ConfiguredAgent::new(config, &agent_name)?;
    log_line(
        store,
        id,
        &format!(
            "supervisor: launching `{agent_name}` in {} with {} forwarded argument(s)",
            path.display(),
            args.len()
        ),
    );
    let mut child = match adapter.spawn(Path::new(&path), args) {
        Ok(child) => child,
        Err(error) => {
            log_line(store, id, &format!("supervisor: launch failed: {error}"));
            return Err(error);
        }
    };
    let _process_guard = match platform::configure_session_process(&child, id) {
        Ok(guard) => guard,
        Err(error) => {
            let _ = child.kill();
            let _ = child.wait();
            log_line(
                store,
                id,
                &format!("supervisor: process setup failed: {error}"),
            );
            return Err(error);
        }
    };
    let recorded = (|| -> Result<()> {
        let _lock = store.lock()?;
        *state = store.load()?;
        let index = state
            .sessions
            .iter()
            .position(|s| s.id == id)
            .ok_or_else(|| crate::Error::SessionNotFound(id.into()))?;
        state.sessions[index].runner_pid = Some(child.id());
        state.sessions[index].process_identity = platform::process_identity(child.id());
        state.sessions[index].last_result = "running".into();
        store.save(state)?;
        Ok(())
    })();
    if let Err(error) = recorded {
        // Never leave an unsupervised agent behind if the state write fails.
        let _ = child.kill();
        let _ = child.wait();
        log_line(
            store,
            id,
            &format!("supervisor: aborted because state could not be recorded: {error}"),
        );
        return Err(error);
    }
    log_line(
        store,
        id,
        &format!("supervisor: agent running with pid {}", child.id()),
    );
    let status = match child.wait() {
        Ok(status) => status,
        Err(error) => {
            let _lock = store.lock()?;
            *state = store.load()?;
            if let Some(index) = state.sessions.iter().position(|s| s.id == id) {
                state.sessions[index].runner_pid = None;
                state.sessions[index].process_identity = None;
                state.sessions[index].last_result = "wait-failed".into();
                store.save(state)?;
            }
            log_line(store, id, &format!("supervisor: wait failed: {error}"));
            return Err(error.into());
        }
    };
    {
        let _lock = store.lock()?;
        *state = store.load()?;
        let index = state
            .sessions
            .iter()
            .position(|s| s.id == id)
            .ok_or_else(|| crate::Error::SessionNotFound(id.into()))?;
        state.sessions[index].runner_pid = None;
        state.sessions[index].process_identity = None;
        state.sessions[index].last_result = format!("exited:{}", status.code().unwrap_or(-1));
        store.save(state)?;
    }
    log_line(
        store,
        id,
        &format!(
            "supervisor: agent exited with code {}",
            status.code().unwrap_or(-1)
        ),
    );
    Ok(status.code().unwrap_or(1))
}
