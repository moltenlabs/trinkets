//! # Trinkets
//!
//! Tool registry and execution system for AI agents - goblin loot and treasures.
//!
//! This crate provides:
//! - **Tool trait**: Interface for implementing tools
//! - **Registry**: Central registry for tool discovery
//! - **Router**: Routes tool calls to appropriate handlers
//! - **Orchestrator**: Coordinates parallel/sequential execution
//!
//! ## Architecture
//!
//! ```text
//! ┌─────────────┐     ┌─────────────┐     ┌─────────────┐
//! │   Agent     │────▶│   Router    │────▶│   Handler   │
//! │             │     │             │     │             │
//! └─────────────┘     └──────┬──────┘     └─────────────┘
//!                            │
//!                     ┌──────┴──────┐
//!                     │  Registry   │
//!                     │  (schemas)  │
//!                     └─────────────┘
//! ```
//!
//! ## Example
//!
//! ```rust,ignore
//! use trinkets::{Tool, ToolRegistry, ToolContext};
//!
//! struct MyTool;
//!
//! #[async_trait]
//! impl Tool for MyTool {
//!     fn name(&self) -> &str { "my_tool" }
//!     fn description(&self) -> &str { "Does something useful" }
//!     
//!     async fn execute(&self, ctx: &ToolContext, args: Value) -> Result<ToolOutput> {
//!         // Implementation
//!     }
//! }
//!
//! let mut registry = ToolRegistry::new();
//! registry.register(MyTool);
//! ```

pub mod tool;
pub mod registry;
pub mod router;
pub mod orchestrator;
pub mod context;
pub mod builtins;
pub mod error;

pub use tool::{Tool, ToolSchema, ToolOutput};
pub use registry::ToolRegistry;
pub use router::ToolRouter;
pub use orchestrator::ToolOrchestrator;
pub use context::ToolContext;
pub use error::ToolError;
