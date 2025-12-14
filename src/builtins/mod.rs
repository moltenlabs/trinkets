//! Built-in tools that ship with Lair
//!
//! These tools provide core functionality for agent operations.

pub mod shell;
pub mod file;
pub mod search;

pub use shell::ShellTool;
pub use file::{ReadFileTool, WriteFileTool, ListFilesTool};
pub use search::{GrepTool, GlobTool};

use crate::registry::ToolRegistry;

/// Register all built-in tools with a registry
pub fn register_builtins(registry: &mut ToolRegistry) {
    registry.register(ShellTool::default());
    registry.register(ReadFileTool);
    registry.register(WriteFileTool);
    registry.register(ListFilesTool);
    registry.register(GrepTool);
    registry.register(GlobTool);
}
