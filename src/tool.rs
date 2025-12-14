//! Core tool trait and types

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::Arc;

use warhorn::RiskLevel;
use crate::context::ToolContext;
use crate::error::ToolError;

/// Output from tool execution
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolOutput {
    /// Whether execution succeeded
    pub success: bool,
    /// Text content output
    pub content: String,
    /// Structured data output
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
    /// Exit code (for shell-like tools)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i32>,
    /// Files that were modified
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files_modified: Vec<String>,
}

impl ToolOutput {
    /// Create a successful output with text content
    pub fn success(content: impl Into<String>) -> Self {
        Self {
            success: true,
            content: content.into(),
            data: None,
            exit_code: Some(0),
            files_modified: vec![],
        }
    }

    /// Create a successful output with structured data
    pub fn success_with_data(content: impl Into<String>, data: Value) -> Self {
        Self {
            success: true,
            content: content.into(),
            data: Some(data),
            exit_code: Some(0),
            files_modified: vec![],
        }
    }

    /// Create a failed output
    pub fn failure(content: impl Into<String>) -> Self {
        Self {
            success: false,
            content: content.into(),
            data: None,
            exit_code: Some(1),
            files_modified: vec![],
        }
    }

    /// Create a failed output with exit code
    pub fn failure_with_code(content: impl Into<String>, exit_code: i32) -> Self {
        Self {
            success: false,
            content: content.into(),
            data: None,
            exit_code: Some(exit_code),
            files_modified: vec![],
        }
    }
}

/// JSON Schema for tool arguments
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolSchema {
    /// Tool name
    pub name: String,
    /// Tool description
    pub description: String,
    /// JSON Schema for input parameters
    pub parameters: Value,
    /// Whether tool requires human approval
    #[serde(default)]
    pub requires_approval: bool,
    /// Risk level of this tool
    #[serde(default)]
    pub risk_level: RiskLevel,
}

/// Policy for sandboxing tool execution
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SandboxPolicy {
    /// Whether to run in sandbox
    pub sandboxed: bool,
    /// Allow network access
    pub allow_network: bool,
    /// Writable paths (relative to cwd)
    pub writable_paths: Vec<String>,
    /// Execution timeout in seconds
    pub timeout_secs: Option<u64>,
}

/// A tool that goblin agents can invoke
///
/// Tools are the primary way agents interact with the environment.
/// Each tool has a schema describing its inputs and must implement
/// the execute method.
#[async_trait]
pub trait Tool: Send + Sync {
    /// Unique name of the tool
    fn name(&self) -> &str;

    /// Human-readable description
    fn description(&self) -> &str;

    /// JSON Schema for parameters
    fn parameters_schema(&self) -> Value;

    /// Execute the tool with given arguments
    async fn execute(
        &self,
        ctx: &ToolContext,
        args: Value,
    ) -> Result<ToolOutput, ToolError>;

    /// Whether this tool requires human approval before execution
    fn requires_approval(&self) -> bool {
        false
    }

    /// Risk level of this tool
    fn risk_level(&self) -> RiskLevel {
        RiskLevel::Low
    }

    /// Sandbox policy for execution
    fn sandbox_policy(&self) -> SandboxPolicy {
        SandboxPolicy::default()
    }

    /// Get the full schema for this tool
    fn schema(&self) -> ToolSchema {
        ToolSchema {
            name: self.name().to_string(),
            description: self.description().to_string(),
            parameters: self.parameters_schema(),
            requires_approval: self.requires_approval(),
            risk_level: self.risk_level(),
        }
    }
}

/// Type alias for a boxed tool
pub type BoxedTool = Arc<dyn Tool>;

/// Extension trait for creating boxed tools
pub trait ToolExt: Tool + Sized + 'static {
    fn boxed(self) -> BoxedTool {
        Arc::new(self)
    }
}

impl<T: Tool + 'static> ToolExt for T {}

#[cfg(test)]
mod tests {
    use super::*;

    // === ToolOutput Success Tests ===

    #[test]
    fn test_tool_output_success() {
        let output = ToolOutput::success("Hello");
        assert!(output.success);
        assert_eq!(output.content, "Hello");
        assert_eq!(output.exit_code, Some(0));
        assert!(output.data.is_none());
        assert!(output.files_modified.is_empty());
    }

    #[test]
    fn test_tool_output_success_with_data() {
        let output = ToolOutput::success_with_data(
            "Done",
            serde_json::json!({"lines": 100, "chars": 5000}),
        );
        
        assert!(output.success);
        assert_eq!(output.content, "Done");
        assert!(output.data.is_some());
        assert_eq!(output.exit_code, Some(0));
    }

    #[test]
    fn test_tool_output_success_serialization() {
        let output = ToolOutput::success("Test output");
        let json = serde_json::to_string(&output).unwrap();
        let parsed: ToolOutput = serde_json::from_str(&json).unwrap();
        
        assert!(parsed.success);
        assert_eq!(parsed.content, "Test output");
    }

    // === ToolOutput Failure Tests ===

    #[test]
    fn test_tool_output_failure() {
        let output = ToolOutput::failure("Something went wrong");
        assert!(!output.success);
        assert_eq!(output.content, "Something went wrong");
        assert_eq!(output.exit_code, Some(1));
    }

    #[test]
    fn test_tool_output_failure_with_code() {
        let output = ToolOutput::failure_with_code("Command not found", 127);
        assert!(!output.success);
        assert_eq!(output.exit_code, Some(127));
    }

    #[test]
    fn test_tool_output_failure_various_codes() {
        for code in [1, 2, 127, 128, 255] {
            let output = ToolOutput::failure_with_code("Error", code);
            assert_eq!(output.exit_code, Some(code));
        }
    }

    // === ToolSchema Tests ===

    #[test]
    fn test_tool_schema_basic() {
        let schema = ToolSchema {
            name: "test_tool".to_string(),
            description: "A test tool".to_string(),
            parameters: serde_json::json!({
                "type": "object",
                "properties": {
                    "input": { "type": "string" }
                }
            }),
            requires_approval: false,
            risk_level: RiskLevel::Low,
        };
        
        assert_eq!(schema.name, "test_tool");
        assert!(!schema.requires_approval);
    }

    #[test]
    fn test_tool_schema_serialization() {
        let schema = ToolSchema {
            name: "my_tool".to_string(),
            description: "Does something".to_string(),
            parameters: serde_json::json!({}),
            requires_approval: true,
            risk_level: RiskLevel::High,
        };
        
        let json = serde_json::to_string(&schema).unwrap();
        let parsed: ToolSchema = serde_json::from_str(&json).unwrap();
        
        assert_eq!(parsed.name, "my_tool");
        assert!(parsed.requires_approval);
        assert_eq!(parsed.risk_level, RiskLevel::High);
    }

    #[test]
    fn test_tool_schema_complex_parameters() {
        let schema = ToolSchema {
            name: "complex_tool".to_string(),
            description: "Tool with complex params".to_string(),
            parameters: serde_json::json!({
                "type": "object",
                "properties": {
                    "command": {
                        "type": "string",
                        "description": "Command to run"
                    },
                    "args": {
                        "type": "array",
                        "items": { "type": "string" }
                    },
                    "timeout": {
                        "type": "integer",
                        "minimum": 0,
                        "maximum": 3600
                    }
                },
                "required": ["command"]
            }),
            requires_approval: true,
            risk_level: RiskLevel::High,
        };
        
        assert!(schema.parameters.get("properties").is_some());
        assert!(schema.parameters.get("required").is_some());
    }

    // === SandboxPolicy Tests ===

    #[test]
    fn test_sandbox_policy_default() {
        let policy: SandboxPolicy = Default::default();
        assert!(!policy.sandboxed);
        assert!(!policy.allow_network);
        assert!(policy.writable_paths.is_empty());
        assert!(policy.timeout_secs.is_none());
    }

    #[test]
    fn test_sandbox_policy_custom() {
        let policy = SandboxPolicy {
            sandboxed: true,
            allow_network: false,
            writable_paths: vec!["./src".to_string(), "./tests".to_string()],
            timeout_secs: Some(120),
        };
        
        assert!(policy.sandboxed);
        assert_eq!(policy.writable_paths.len(), 2);
        assert_eq!(policy.timeout_secs, Some(120));
    }

    #[test]
    fn test_sandbox_policy_serialization() {
        let policy = SandboxPolicy {
            sandboxed: true,
            allow_network: true,
            writable_paths: vec!["./".to_string()],
            timeout_secs: Some(60),
        };
        
        let json = serde_json::to_string(&policy).unwrap();
        let parsed: SandboxPolicy = serde_json::from_str(&json).unwrap();
        
        assert!(parsed.sandboxed);
        assert!(parsed.allow_network);
    }

    // === ToolOutput Files Modified Tests ===

    #[test]
    fn test_tool_output_with_files_modified() {
        let mut output = ToolOutput::success("Files written");
        output.files_modified = vec![
            "src/main.rs".to_string(),
            "src/lib.rs".to_string(),
        ];
        
        assert_eq!(output.files_modified.len(), 2);
    }

    // === ToolOutput Edge Cases ===

    #[test]
    fn test_tool_output_empty_content() {
        let output = ToolOutput::success("");
        assert!(output.success);
        assert!(output.content.is_empty());
    }

    #[test]
    fn test_tool_output_large_content() {
        let large_content = "x".repeat(100_000);
        let output = ToolOutput::success(large_content.clone());
        assert_eq!(output.content, large_content);
    }

    #[test]
    fn test_tool_output_unicode_content() {
        let output = ToolOutput::success("Hello 世界 🎉 Привет");
        assert!(output.content.contains("世界"));
        assert!(output.content.contains("🎉"));
    }
}
