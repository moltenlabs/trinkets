//! Tool routing - dispatches tool calls to handlers

use serde_json::Value;
use tracing::{debug, info, warn, instrument};

use crate::registry::ToolRegistry;
use crate::context::ToolContext;
use crate::tool::ToolOutput;
use crate::error::ToolError;

/// Routes tool calls to appropriate handlers
pub struct ToolRouter {
    /// Tool registry
    registry: ToolRegistry,
}

/// Result of routing a tool call
pub enum RouteResult {
    /// Tool found, ready to execute
    Ready {
        tool_name: String,
        requires_approval: bool,
    },
    /// Tool requires MCP server call
    McpCall {
        server_id: String,
        tool_name: String,
        requires_approval: bool,
    },
    /// Tool not found
    NotFound {
        tool_name: String,
    },
}

impl ToolRouter {
    /// Create a new router with the given registry
    pub fn new(registry: ToolRegistry) -> Self {
        Self { registry }
    }

    /// Get the underlying registry
    pub fn registry(&self) -> &ToolRegistry {
        &self.registry
    }

    /// Get mutable access to the registry
    pub fn registry_mut(&mut self) -> &mut ToolRegistry {
        &mut self.registry
    }

    /// Route a tool call to determine how to handle it
    pub fn route(&self, tool_name: &str) -> RouteResult {
        // Check built-in tools first
        if let Some(tool) = self.registry.get(tool_name) {
            return RouteResult::Ready {
                tool_name: tool_name.to_string(),
                requires_approval: tool.requires_approval(),
            };
        }

        // Check MCP tools
        if let Some(proxy) = self.registry.get_mcp(tool_name) {
            return RouteResult::McpCall {
                server_id: proxy.server_id.clone(),
                tool_name: proxy.tool_name.clone(),
                requires_approval: proxy.schema.requires_approval,
            };
        }

        // Tool not found
        RouteResult::NotFound {
            tool_name: tool_name.to_string(),
        }
    }

    /// Execute a tool call
    #[instrument(skip(self, ctx, args))]
    pub async fn execute(
        &self,
        tool_name: &str,
        ctx: &ToolContext,
        args: Value,
    ) -> Result<ToolOutput, ToolError> {
        debug!(tool = %tool_name, "Executing tool");

        // Get the tool
        let tool = self.registry.get(tool_name).ok_or_else(|| {
            ToolError::NotFound(tool_name.to_string())
        })?;

        // Execute
        let result = tool.execute(ctx, args).await;

        match &result {
            Ok(output) => {
                info!(
                    tool = %tool_name, 
                    success = output.success,
                    "Tool execution completed"
                );
            }
            Err(e) => {
                warn!(
                    tool = %tool_name,
                    error = %e,
                    "Tool execution failed"
                );
            }
        }

        result
    }

    /// Check if a tool exists
    pub fn has_tool(&self, name: &str) -> bool {
        self.registry.contains(name)
    }

    /// Get all available tool names
    pub fn available_tools(&self) -> Vec<String> {
        self.registry.tool_names()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tool::Tool;
    use async_trait::async_trait;
    use serde_json::json;

    struct EchoTool;

    #[async_trait]
    impl Tool for EchoTool {
        fn name(&self) -> &str { "echo" }
        fn description(&self) -> &str { "Echoes input" }
        fn parameters_schema(&self) -> Value {
            json!({"type": "object", "properties": {"message": {"type": "string"}}})
        }
        async fn execute(&self, _ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
            let message = args["message"].as_str().unwrap_or("no message");
            Ok(ToolOutput::success(message))
        }
    }

    #[test]
    fn test_route_builtin() {
        let mut registry = ToolRegistry::new();
        registry.register(EchoTool);
        let router = ToolRouter::new(registry);

        match router.route("echo") {
            RouteResult::Ready { tool_name, .. } => assert_eq!(tool_name, "echo"),
            _ => panic!("Expected Ready"),
        }
    }

    #[test]
    fn test_route_not_found() {
        let registry = ToolRegistry::new();
        let router = ToolRouter::new(registry);

        match router.route("nonexistent") {
            RouteResult::NotFound { tool_name } => assert_eq!(tool_name, "nonexistent"),
            _ => panic!("Expected NotFound"),
        }
    }

    #[tokio::test]
    async fn test_execute() {
        let mut registry = ToolRegistry::new();
        registry.register(EchoTool);
        let router = ToolRouter::new(registry);
        
        let ctx = ToolContext::default();
        let result = router.execute("echo", &ctx, json!({"message": "hello"})).await;
        
        assert!(result.is_ok());
        assert_eq!(result.unwrap().content, "hello");
    }
}
