//! Search tools (grep, glob)

use async_trait::async_trait;
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::process::Stdio;
use tokio::process::Command;
use tracing::debug;

use warhorn::RiskLevel;
use crate::tool::{Tool, ToolOutput};
use crate::context::ToolContext;
use crate::error::ToolError;

/// Grep-style search tool
pub struct GrepTool;

#[derive(Deserialize)]
struct GrepArgs {
    pattern: String,
    #[serde(default)]
    path: Option<String>,
    #[serde(default = "default_true")]
    case_insensitive: bool,
    #[serde(default)]
    file_type: Option<String>,
    #[serde(default)]
    context_lines: Option<usize>,
}

fn default_true() -> bool { true }

#[async_trait]
impl Tool for GrepTool {
    fn name(&self) -> &str { "grep" }
    
    fn description(&self) -> &str {
        "Search for a pattern in files using ripgrep. Returns matching lines with context."
    }

    fn parameters_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "pattern": {
                    "type": "string",
                    "description": "Regex pattern to search for"
                },
                "path": {
                    "type": "string",
                    "description": "Path to search in (defaults to cwd)"
                },
                "case_insensitive": {
                    "type": "boolean",
                    "description": "Case insensitive search (default: true)"
                },
                "file_type": {
                    "type": "string",
                    "description": "File type filter (e.g., 'rust', 'js', 'py')"
                },
                "context_lines": {
                    "type": "integer",
                    "description": "Lines of context around matches"
                }
            },
            "required": ["pattern"]
        })
    }

    fn risk_level(&self) -> RiskLevel {
        RiskLevel::None
    }

    async fn execute(&self, ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let args: GrepArgs = serde_json::from_value(args)
            .map_err(|e| ToolError::InvalidArguments(e.to_string()))?;

        let search_path = args.path
            .map(PathBuf::from)
            .unwrap_or_else(|| ctx.cwd.clone());

        debug!(pattern = %args.pattern, path = %search_path.display(), "Running grep");

        let mut cmd = Command::new("rg");
        cmd.arg(&args.pattern)
            .arg(&search_path)
            .arg("--color=never")
            .arg("--line-number")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        if args.case_insensitive {
            cmd.arg("-i");
        }

        if let Some(ft) = &args.file_type {
            cmd.arg("--type").arg(ft);
        }

        if let Some(ctx_lines) = args.context_lines {
            cmd.arg("-C").arg(ctx_lines.to_string());
        }

        let output = cmd.output().await
            .map_err(|e| ToolError::ExecutionError(format!("Failed to run ripgrep: {}", e)))?;

        let stdout = String::from_utf8_lossy(&output.stdout);
        
        if output.status.success() || output.status.code() == Some(1) {
            // Exit code 1 means no matches, which is fine
            Ok(ToolOutput::success(if stdout.is_empty() {
                "No matches found".to_string()
            } else {
                stdout.to_string()
            }))
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr);
            Err(ToolError::ExecutionError(format!("ripgrep failed: {}", stderr)))
        }
    }
}

/// Glob file finder tool
pub struct GlobTool;

#[derive(Deserialize)]
struct GlobArgs {
    pattern: String,
    #[serde(default)]
    path: Option<String>,
}

#[async_trait]
impl Tool for GlobTool {
    fn name(&self) -> &str { "glob" }
    
    fn description(&self) -> &str {
        "Find files matching a glob pattern."
    }

    fn parameters_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "pattern": {
                    "type": "string",
                    "description": "Glob pattern (e.g., '**/*.rs', 'src/*.ts')"
                },
                "path": {
                    "type": "string",
                    "description": "Base path to search from (defaults to cwd)"
                }
            },
            "required": ["pattern"]
        })
    }

    fn risk_level(&self) -> RiskLevel {
        RiskLevel::None
    }

    async fn execute(&self, ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let args: GlobArgs = serde_json::from_value(args)
            .map_err(|e| ToolError::InvalidArguments(e.to_string()))?;

        let search_path = args.path
            .map(PathBuf::from)
            .unwrap_or_else(|| ctx.cwd.clone());

        debug!(pattern = %args.pattern, path = %search_path.display(), "Running glob");

        // Use fd for fast glob matching
        let mut cmd = Command::new("fd");
        cmd.arg("--glob")
            .arg(&args.pattern)
            .arg(&search_path)
            .arg("--color=never")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        let output = cmd.output().await
            .map_err(|e| ToolError::ExecutionError(format!("Failed to run fd: {}", e)))?;

        let stdout = String::from_utf8_lossy(&output.stdout);
        
        if output.status.success() {
            Ok(ToolOutput::success(if stdout.is_empty() {
                "No files found".to_string()
            } else {
                stdout.to_string()
            }))
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr);
            Err(ToolError::ExecutionError(format!("fd failed: {}", stderr)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Note: These tests require rg and fd to be installed
    
    #[tokio::test]
    #[ignore] // Requires rg
    async fn test_grep() {
        let ctx = ToolContext::new(std::env::current_dir().unwrap());
        let result = GrepTool.execute(&ctx, json!({
            "pattern": "fn main",
            "file_type": "rust"
        })).await;
        
        // Should succeed even if no matches
        assert!(result.is_ok());
    }
}
