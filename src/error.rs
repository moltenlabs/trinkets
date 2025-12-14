//! Tool error types

use thiserror::Error;

/// Errors that can occur during tool execution
#[derive(Debug, Error)]
pub enum ToolError {
    /// Tool not found in registry
    #[error("Tool not found: {0}")]
    NotFound(String),

    /// Invalid arguments provided
    #[error("Invalid arguments: {0}")]
    InvalidArguments(String),

    /// Permission denied (sandbox violation)
    #[error("Permission denied: {0}")]
    PermissionDenied(String),

    /// Execution failed
    #[error("Execution failed: {0}")]
    ExecutionError(String),

    /// Execution timed out
    #[error("Execution timed out after {0} seconds")]
    Timeout(u64),

    /// User cancelled/denied execution
    #[error("Execution cancelled by user")]
    Cancelled,

    /// MCP error
    #[error("MCP error: {0}")]
    McpError(String),

    /// IO error
    #[error("IO error: {0}")]
    IoError(#[from] std::io::Error),

    /// JSON error
    #[error("JSON error: {0}")]
    JsonError(#[from] serde_json::Error),
}
