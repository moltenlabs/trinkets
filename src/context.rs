//! Execution context for tools

use std::collections::HashMap;
use std::path::PathBuf;

use warhorn::{AgentId, SessionId, TaskId};

/// Context passed to tool execution
///
/// Contains information about the execution environment
/// and the agent making the call.
#[derive(Debug, Clone, Default)]
pub struct ToolContext {
    /// Current working directory
    pub cwd: PathBuf,
    /// Session ID
    pub session_id: Option<SessionId>,
    /// Agent making the call
    pub agent_id: Option<AgentId>,
    /// Current task ID
    pub task_id: Option<TaskId>,
    /// Environment variables
    pub env: HashMap<String, String>,
    /// Whether running in sandbox
    pub sandboxed: bool,
    /// Writable paths (for sandbox)
    pub writable_paths: Vec<PathBuf>,
    /// Network allowed
    pub network_allowed: bool,
    /// Timeout in seconds
    pub timeout_secs: Option<u64>,
}

impl ToolContext {
    /// Create a new context with working directory
    pub fn new(cwd: impl Into<PathBuf>) -> Self {
        Self {
            cwd: cwd.into(),
            ..Default::default()
        }
    }

    /// Create context with session info
    pub fn with_session(mut self, session_id: SessionId) -> Self {
        self.session_id = Some(session_id);
        self
    }

    /// Set the agent ID
    pub fn with_agent(mut self, agent_id: AgentId) -> Self {
        self.agent_id = Some(agent_id);
        self
    }

    /// Set the task ID
    pub fn with_task(mut self, task_id: TaskId) -> Self {
        self.task_id = Some(task_id);
        self
    }

    /// Add environment variable
    pub fn with_env(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.env.insert(key.into(), value.into());
        self
    }

    /// Set sandboxed mode
    pub fn with_sandbox(mut self, sandboxed: bool) -> Self {
        self.sandboxed = sandboxed;
        self
    }

    /// Add writable path
    pub fn with_writable_path(mut self, path: impl Into<PathBuf>) -> Self {
        self.writable_paths.push(path.into());
        self
    }

    /// Set network access
    pub fn with_network(mut self, allowed: bool) -> Self {
        self.network_allowed = allowed;
        self
    }

    /// Set timeout
    pub fn with_timeout(mut self, secs: u64) -> Self {
        self.timeout_secs = Some(secs);
        self
    }

    /// Get environment variable
    pub fn get_env(&self, key: &str) -> Option<&str> {
        self.env.get(key).map(|s| s.as_str())
    }

    /// Check if a path is writable
    pub fn is_writable(&self, path: &PathBuf) -> bool {
        if !self.sandboxed {
            return true;
        }

        // Check if path is under cwd
        if path.starts_with(&self.cwd) {
            return true;
        }

        // Check explicit writable paths
        self.writable_paths.iter().any(|wp| path.starts_with(wp))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_context_builder() {
        let ctx = ToolContext::new("/tmp")
            .with_env("FOO", "bar")
            .with_sandbox(true)
            .with_timeout(30);

        assert_eq!(ctx.cwd, PathBuf::from("/tmp"));
        assert_eq!(ctx.get_env("FOO"), Some("bar"));
        assert!(ctx.sandboxed);
        assert_eq!(ctx.timeout_secs, Some(30));
    }

    #[test]
    fn test_writable_check() {
        let ctx = ToolContext::new("/home/user/project")
            .with_sandbox(true)
            .with_writable_path("/tmp");

        // Under cwd is writable
        assert!(ctx.is_writable(&PathBuf::from("/home/user/project/src/main.rs")));
        
        // Explicit writable path
        assert!(ctx.is_writable(&PathBuf::from("/tmp/foo.txt")));
        
        // Outside both
        assert!(!ctx.is_writable(&PathBuf::from("/etc/passwd")));
    }
}
