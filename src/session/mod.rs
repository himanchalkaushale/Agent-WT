use std::path::Path;

use crate::{
    Result,
    agent::{AgentAdapter, ConfiguredAgent},
    config::Config,
    platform,
    state::{RepositoryState, RepositoryStore, StateStore},
};

pub fn run(
    store: &RepositoryStore,
    config: &Config,
    state: &mut RepositoryState,
    id: &str,
    args: &[String],
) -> Result<i32> {
    let index = state
        .sessions
        .iter()
        .position(|s| s.id == id)
        .ok_or_else(|| crate::Error::SessionNotFound(id.into()))?;
    let path = state.sessions[index].path.to_path()?;
    let agent_name = state.sessions[index].agent.clone();
    let adapter = ConfiguredAgent::new(config, &agent_name)?;
    let mut child = adapter.spawn(Path::new(&path), args)?;
    let _process_guard = match platform::configure_session_process(&child, id) {
        Ok(guard) => guard,
        Err(error) => {
            let _ = child.kill();
            let _ = child.wait();
            return Err(error);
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
        state.sessions[index].runner_pid = Some(child.id());
        state.sessions[index].process_identity = platform::process_identity(child.id());
        state.sessions[index].last_result = "running".into();
        store.save(state)?;
    }
    let status = child.wait()?;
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
    Ok(status.code().unwrap_or(1))
}
