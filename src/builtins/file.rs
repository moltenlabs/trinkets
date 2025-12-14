//! File operation tools

use async_trait::async_trait;
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::PathBuf;
use tokio::fs;
use tracing::debug;

use warhorn::RiskLevel;
use crate::tool::{Tool, ToolOutput};
use crate::context::ToolContext;
use crate::error::ToolError;

/// Read file contents
pub struct ReadFileTool;

#[derive(Deserialize)]
struct ReadFileArgs {
    path: String,
    #[serde(default)]
    offset: Option<usize>,
    #[serde(default)]
    limit: Option<usize>,
}

#[async_trait]
impl Tool for ReadFileTool {
    fn name(&self) -> &str { "read_file" }
    
    fn description(&self) -> &str {
        "Read the contents of a file. Can optionally read a specific range of lines."
    }

    fn parameters_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "path": {
                    "type": "string",
                    "description": "Path to the file to read"
                },
                "offset": {
                    "type": "integer",
                    "description": "Line number to start reading from (0-based)"
                },
                "limit": {
                    "type": "integer",
                    "description": "Maximum number of lines to read"
                }
            },
            "required": ["path"]
        })
    }

    fn risk_level(&self) -> RiskLevel {
        RiskLevel::None
    }

    async fn execute(&self, ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let args: ReadFileArgs = serde_json::from_value(args)
            .map_err(|e| ToolError::InvalidArguments(e.to_string()))?;

        let path = if PathBuf::from(&args.path).is_absolute() {
            PathBuf::from(&args.path)
        } else {
            ctx.cwd.join(&args.path)
        };

        debug!(path = %path.display(), "Reading file");

        let content = fs::read_to_string(&path).await
            .map_err(|e| ToolError::ExecutionError(format!("Failed to read file: {}", e)))?;

        let lines: Vec<&str> = content.lines().collect();
        let offset = args.offset.unwrap_or(0);
        let limit = args.limit.unwrap_or(lines.len());

        let selected: Vec<String> = lines
            .iter()
            .skip(offset)
            .take(limit)
            .enumerate()
            .map(|(i, line)| format!("{:6}|{}", offset + i + 1, line))
            .collect();

        Ok(ToolOutput::success(selected.join("\n")))
    }
}

/// Write file contents
pub struct WriteFileTool;

#[derive(Deserialize)]
struct WriteFileArgs {
    path: String,
    contents: String,
}

#[async_trait]
impl Tool for WriteFileTool {
    fn name(&self) -> &str { "write_file" }
    
    fn description(&self) -> &str {
        "Write contents to a file, creating it if it doesn't exist."
    }

    fn parameters_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "path": {
                    "type": "string",
                    "description": "Path to the file to write"
                },
                "contents": {
                    "type": "string",
                    "description": "Content to write to the file"
                }
            },
            "required": ["path", "contents"]
        })
    }

    fn requires_approval(&self) -> bool {
        true
    }

    fn risk_level(&self) -> RiskLevel {
        RiskLevel::Medium
    }

    async fn execute(&self, ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let args: WriteFileArgs = serde_json::from_value(args)
            .map_err(|e| ToolError::InvalidArguments(e.to_string()))?;

        let path = if PathBuf::from(&args.path).is_absolute() {
            PathBuf::from(&args.path)
        } else {
            ctx.cwd.join(&args.path)
        };

        // Check if writable in sandbox mode
        if ctx.sandboxed && !ctx.is_writable(&path) {
            return Err(ToolError::PermissionDenied(format!(
                "Path {} is not writable in sandbox mode",
                path.display()
            )));
        }

        debug!(path = %path.display(), "Writing file");

        // Create parent directories if needed
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).await
                .map_err(|e| ToolError::ExecutionError(format!("Failed to create directory: {}", e)))?;
        }

        fs::write(&path, &args.contents).await
            .map_err(|e| ToolError::ExecutionError(format!("Failed to write file: {}", e)))?;

        Ok(ToolOutput {
            success: true,
            content: format!("Wrote {} bytes to {}", args.contents.len(), path.display()),
            data: None,
            exit_code: Some(0),
            files_modified: vec![path.to_string_lossy().to_string()],
        })
    }
}

/// List files in directory
pub struct ListFilesTool;

#[derive(Deserialize)]
struct ListFilesArgs {
    path: String,
    #[serde(default)]
    recursive: bool,
    #[serde(default)]
    ignore_globs: Vec<String>,
}

#[async_trait]
impl Tool for ListFilesTool {
    fn name(&self) -> &str { "list_files" }
    
    fn description(&self) -> &str {
        "List files and directories in a path."
    }

    fn parameters_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "path": {
                    "type": "string",
                    "description": "Path to list"
                },
                "recursive": {
                    "type": "boolean",
                    "description": "List recursively"
                },
                "ignore_globs": {
                    "type": "array",
                    "items": { "type": "string" },
                    "description": "Glob patterns to ignore"
                }
            },
            "required": ["path"]
        })
    }

    fn risk_level(&self) -> RiskLevel {
        RiskLevel::None
    }

    async fn execute(&self, ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let args: ListFilesArgs = serde_json::from_value(args)
            .map_err(|e| ToolError::InvalidArguments(e.to_string()))?;

        let path = if PathBuf::from(&args.path).is_absolute() {
            PathBuf::from(&args.path)
        } else {
            ctx.cwd.join(&args.path)
        };

        debug!(path = %path.display(), recursive = args.recursive, "Listing files");

        let mut entries = Vec::new();
        let mut read_dir = fs::read_dir(&path).await
            .map_err(|e| ToolError::ExecutionError(format!("Failed to read directory: {}", e)))?;

        while let Some(entry) = read_dir.next_entry().await
            .map_err(|e| ToolError::ExecutionError(format!("Failed to read entry: {}", e)))? 
        {
            let file_type = entry.file_type().await
                .map_err(|e| ToolError::ExecutionError(format!("Failed to get file type: {}", e)))?;
            
            let name = entry.file_name().to_string_lossy().to_string();
            let prefix = if file_type.is_dir() { "📁" } else { "📄" };
            entries.push(format!("{} {}", prefix, name));
        }

        entries.sort();
        Ok(ToolOutput::success(entries.join("\n")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_read_write_file() {
        let dir = tempdir().unwrap();
        let ctx = ToolContext::new(dir.path());

        // Write
        let write_result = WriteFileTool.execute(&ctx, json!({
            "path": "test.txt",
            "contents": "hello\nworld"
        })).await;
        assert!(write_result.is_ok());

        // Read
        let read_result = ReadFileTool.execute(&ctx, json!({
            "path": "test.txt"
        })).await;
        assert!(read_result.is_ok());
        let output = read_result.unwrap();
        assert!(output.content.contains("hello"));
        assert!(output.content.contains("world"));
    }
}
