//! Shell command execution tool

use async_trait::async_trait;
use serde::Deserialize;
use serde_json::{json, Value};
use std::process::Stdio;
use tokio::process::Command;
use tracing::debug;

use warhorn::RiskLevel;
use crate::tool::{Tool, ToolOutput, SandboxPolicy};
use crate::context::ToolContext;
use crate::error::ToolError;

/// Shell command execution tool
#[derive(Debug, Clone)]
pub struct ShellTool {
    /// Default shell to use
    pub shell: String,
    /// Default timeout in seconds
    pub default_timeout: u64,
}

impl Default for ShellTool {
    fn default() -> Self {
        Self {
            shell: if cfg!(windows) { "powershell".to_string() } else { "bash".to_string() },
            default_timeout: 120,
        }
    }
}

#[derive(Debug, Deserialize)]
struct ShellArgs {
    command: String,
    #[serde(default)]
    working_directory: Option<String>,
    #[serde(default)]
    timeout: Option<u64>,
}

#[async_trait]
impl Tool for ShellTool {
    fn name(&self) -> &str {
        "shell"
    }

    fn description(&self) -> &str {
        "Execute a shell command in the working directory. Use for running scripts, installing packages, running tests, git operations, etc."
    }

    fn parameters_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "command": {
                    "type": "string",
                    "description": "The shell command to execute"
                },
                "working_directory": {
                    "type": "string",
                    "description": "Optional working directory (defaults to session cwd)"
                },
                "timeout": {
                    "type": "integer",
                    "description": "Timeout in seconds (defaults to 120)"
                }
            },
            "required": ["command"]
        })
    }

    fn requires_approval(&self) -> bool {
        true
    }

    fn risk_level(&self) -> RiskLevel {
        RiskLevel::High
    }

    fn sandbox_policy(&self) -> SandboxPolicy {
        SandboxPolicy {
            sandboxed: true,
            allow_network: false,
            writable_paths: vec![".".to_string()],
            timeout_secs: Some(self.default_timeout),
        }
    }

    async fn execute(
        &self,
        ctx: &ToolContext,
        args: Value,
    ) -> Result<ToolOutput, ToolError> {
        let args: ShellArgs = serde_json::from_value(args)
            .map_err(|e| ToolError::InvalidArguments(e.to_string()))?;

        let cwd = args.working_directory
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| ctx.cwd.clone());

        let timeout = args.timeout.unwrap_or(ctx.timeout_secs.unwrap_or(self.default_timeout));

        debug!(
            command = %args.command,
            cwd = %cwd.display(),
            timeout = timeout,
            "Executing shell command"
        );

        // Build command
        let mut cmd = if cfg!(windows) {
            let mut c = Command::new("powershell");
            c.args(["-NoProfile", "-Command", &args.command]);
            c
        } else {
            let mut c = Command::new(&self.shell);
            c.args(["-c", &args.command]);
            c
        };

        cmd.current_dir(&cwd)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);

        // Add environment from context
        for (key, value) in &ctx.env {
            cmd.env(key, value);
        }

        // Execute with timeout
        let result = tokio::time::timeout(
            std::time::Duration::from_secs(timeout),
            cmd.output()
        ).await;

        match result {
            Ok(Ok(output)) => {
                let stdout = String::from_utf8_lossy(&output.stdout);
                let stderr = String::from_utf8_lossy(&output.stderr);
                let exit_code = output.status.code().unwrap_or(-1);

                let content = if stderr.is_empty() {
                    stdout.to_string()
                } else if stdout.is_empty() {
                    stderr.to_string()
                } else {
                    format!("{}\n\nSTDERR:\n{}", stdout, stderr)
                };

                if output.status.success() {
                    Ok(ToolOutput {
                        success: true,
                        content,
                        data: None,
                        exit_code: Some(exit_code),
                        files_modified: vec![],
                    })
                } else {
                    Ok(ToolOutput::failure_with_code(content, exit_code))
                }
            }
            Ok(Err(e)) => {
                Err(ToolError::ExecutionError(format!("Failed to execute command: {}", e)))
            }
            Err(_) => {
                Err(ToolError::Timeout(timeout))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_shell_echo() {
        let tool = ShellTool::default();
        let ctx = ToolContext::new(std::env::temp_dir());
        
        let result = tool.execute(&ctx, json!({"command": "echo hello"})).await;
        
        assert!(result.is_ok());
        let output = result.unwrap();
        assert!(output.success);
        assert!(output.content.contains("hello"));
    }

    #[tokio::test]
    async fn test_shell_failure() {
        let tool = ShellTool::default();
        let ctx = ToolContext::new(std::env::temp_dir());
        
        let result = tool.execute(&ctx, json!({"command": "exit 42"})).await;
        
        assert!(result.is_ok());
        let output = result.unwrap();
        assert!(!output.success);
        assert_eq!(output.exit_code, Some(42));
    }
}
