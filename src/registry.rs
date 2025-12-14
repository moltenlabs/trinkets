//! Tool registry for managing available tools

use std::collections::HashMap;
use std::sync::Arc;
use tracing::{debug, info, warn};

use crate::tool::{BoxedTool, Tool, ToolSchema};

/// Central registry for all available tools
///
/// The registry manages tool discovery and provides schemas
/// for LLM function calling.
pub struct ToolRegistry {
    /// Registered tools by name
    tools: HashMap<String, BoxedTool>,
    /// MCP tool proxies by server::tool name
    mcp_tools: HashMap<String, McpToolProxy>,
}

/// Proxy for an MCP-provided tool
#[derive(Clone)]
pub struct McpToolProxy {
    /// Server ID
    pub server_id: String,
    /// Tool name on server
    pub tool_name: String,
    /// Tool schema
    pub schema: ToolSchema,
}

impl ToolRegistry {
    /// Create a new empty registry
    pub fn new() -> Self {
        Self {
            tools: HashMap::new(),
            mcp_tools: HashMap::new(),
        }
    }

    /// Register a built-in tool
    pub fn register<T: Tool + 'static>(&mut self, tool: T) {
        let name = tool.name().to_string();
        info!(tool = %name, "Registering tool");
        self.tools.insert(name, Arc::new(tool));
    }

    /// Register a boxed tool
    pub fn register_boxed(&mut self, tool: BoxedTool) {
        let name = tool.name().to_string();
        info!(tool = %name, "Registering boxed tool");
        self.tools.insert(name, tool);
    }

    /// Register an MCP tool proxy
    pub fn register_mcp(&mut self, proxy: McpToolProxy) {
        let key = format!("{}::{}", proxy.server_id, proxy.tool_name);
        info!(tool = %key, "Registering MCP tool");
        self.mcp_tools.insert(key, proxy);
    }

    /// Unregister a tool by name
    pub fn unregister(&mut self, name: &str) -> bool {
        if self.tools.remove(name).is_some() {
            debug!(tool = %name, "Unregistered tool");
            true
        } else if self.mcp_tools.remove(name).is_some() {
            debug!(tool = %name, "Unregistered MCP tool");
            true
        } else {
            warn!(tool = %name, "Tool not found for unregistration");
            false
        }
    }

    /// Get a tool by name
    pub fn get(&self, name: &str) -> Option<&BoxedTool> {
        self.tools.get(name)
    }

    /// Get an MCP tool proxy by name
    pub fn get_mcp(&self, name: &str) -> Option<&McpToolProxy> {
        self.mcp_tools.get(name)
    }

    /// Check if a tool exists
    pub fn contains(&self, name: &str) -> bool {
        self.tools.contains_key(name) || self.mcp_tools.contains_key(name)
    }

    /// Get all tool names
    pub fn tool_names(&self) -> Vec<String> {
        let mut names: Vec<_> = self.tools.keys().cloned().collect();
        names.extend(self.mcp_tools.keys().cloned());
        names.sort();
        names
    }

    /// Get schemas for all registered tools
    pub fn schemas(&self) -> Vec<ToolSchema> {
        let mut schemas: Vec<_> = self.tools.values().map(|t| t.schema()).collect();
        schemas.extend(self.mcp_tools.values().map(|p| p.schema.clone()));
        schemas.sort_by(|a, b| a.name.cmp(&b.name));
        schemas
    }

    /// Get schemas for tools available to a specific agent role
    pub fn schemas_for_role(&self, role: &str) -> Vec<ToolSchema> {
        // TODO: Implement role-based filtering
        self.schemas()
    }

    /// Get number of registered tools
    pub fn len(&self) -> usize {
        self.tools.len() + self.mcp_tools.len()
    }

    /// Check if registry is empty
    pub fn is_empty(&self) -> bool {
        self.tools.is_empty() && self.mcp_tools.is_empty()
    }

    /// Clear all registered tools
    pub fn clear(&mut self) {
        self.tools.clear();
        self.mcp_tools.clear();
    }
}

impl Default for ToolRegistry {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tool::ToolOutput;
    use crate::context::ToolContext;
    use async_trait::async_trait;
    use serde_json::json;

    struct TestTool;

    #[async_trait]
    impl Tool for TestTool {
        fn name(&self) -> &str { "test_tool" }
        fn description(&self) -> &str { "A test tool" }
        fn parameters_schema(&self) -> serde_json::Value {
            json!({
                "type": "object",
                "properties": {
                    "input": { "type": "string" }
                }
            })
        }
        async fn execute(&self, _ctx: &ToolContext, _args: serde_json::Value) -> Result<ToolOutput, crate::error::ToolError> {
            Ok(ToolOutput::success("Test output"))
        }
    }

    #[test]
    fn test_registry_register() {
        let mut registry = ToolRegistry::new();
        registry.register(TestTool);
        
        assert!(registry.contains("test_tool"));
        assert_eq!(registry.len(), 1);
    }

    #[test]
    fn test_registry_schemas() {
        let mut registry = ToolRegistry::new();
        registry.register(TestTool);
        
        let schemas = registry.schemas();
        assert_eq!(schemas.len(), 1);
        assert_eq!(schemas[0].name, "test_tool");
    }

    #[test]
    fn test_registry_unregister() {
        let mut registry = ToolRegistry::new();
        registry.register(TestTool);
        
        assert!(registry.unregister("test_tool"));
        assert!(!registry.contains("test_tool"));
        assert!(!registry.unregister("nonexistent"));
    }
}
