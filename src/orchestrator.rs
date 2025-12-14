//! Tool orchestrator - coordinates parallel/sequential execution

use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Semaphore;
use tracing::{debug, info, instrument};

use warhorn::CallId;
use crate::router::ToolRouter;
use crate::context::ToolContext;
use crate::tool::ToolOutput;
use crate::error::ToolError;
use serde_json::Value;

/// Coordinates tool execution with concurrency control
pub struct ToolOrchestrator {
    /// Tool router
    router: Arc<ToolRouter>,
    /// Semaphore for concurrency limiting
    semaphore: Arc<Semaphore>,
    /// Max concurrent executions
    max_concurrent: usize,
}

/// A batch of tool calls to execute
#[derive(Debug, Clone)]
pub struct ToolBatch {
    /// Calls in this batch
    pub calls: Vec<ToolCall>,
    /// Execute in parallel or sequential
    pub parallel: bool,
}

/// A single tool call request
#[derive(Debug, Clone)]
pub struct ToolCall {
    /// Call ID for tracking
    pub call_id: CallId,
    /// Tool name
    pub tool_name: String,
    /// Arguments
    pub arguments: Value,
}

/// Result of a batch execution
pub struct BatchResult {
    /// Results keyed by call ID
    pub results: HashMap<CallId, Result<ToolOutput, ToolError>>,
    /// Total duration in milliseconds
    pub duration_ms: u64,
}

impl ToolOrchestrator {
    /// Create a new orchestrator
    pub fn new(router: ToolRouter, max_concurrent: usize) -> Self {
        Self {
            router: Arc::new(router),
            semaphore: Arc::new(Semaphore::new(max_concurrent)),
            max_concurrent,
        }
    }

    /// Get the underlying router
    pub fn router(&self) -> &ToolRouter {
        &self.router
    }

    /// Execute a single tool call
    #[instrument(skip(self, ctx))]
    pub async fn execute_one(
        &self,
        call: ToolCall,
        ctx: &ToolContext,
    ) -> Result<ToolOutput, ToolError> {
        let _permit = self.semaphore.acquire().await.map_err(|_| {
            ToolError::ExecutionError("Semaphore closed".to_string())
        })?;

        debug!(
            call_id = %call.call_id,
            tool = %call.tool_name,
            "Executing single tool call"
        );

        self.router.execute(&call.tool_name, ctx, call.arguments).await
    }

    /// Execute a batch of tool calls
    #[instrument(skip(self, ctx))]
    pub async fn execute_batch(
        &self,
        batch: ToolBatch,
        ctx: &ToolContext,
    ) -> BatchResult {
        let start = std::time::Instant::now();
        let mut results = HashMap::new();

        if batch.parallel {
            // Execute in parallel
            let handles: Vec<_> = batch.calls.into_iter().map(|call| {
                let router = Arc::clone(&self.router);
                let semaphore = Arc::clone(&self.semaphore);
                let ctx = ctx.clone();
                let call_id = call.call_id;

                tokio::spawn(async move {
                    let _permit = semaphore.acquire().await;
                    let result = router.execute(&call.tool_name, &ctx, call.arguments).await;
                    (call_id, result)
                })
            }).collect();

            for handle in handles {
                if let Ok((call_id, result)) = handle.await {
                    results.insert(call_id, result);
                }
            }
        } else {
            // Execute sequentially
            for call in batch.calls {
                let call_id = call.call_id;
                let result = self.execute_one(call, ctx).await;
                results.insert(call_id, result);
            }
        }

        let duration_ms = start.elapsed().as_millis() as u64;
        info!(
            num_calls = results.len(),
            duration_ms = duration_ms,
            parallel = batch.parallel,
            "Batch execution completed"
        );

        BatchResult { results, duration_ms }
    }

    /// Execute multiple independent calls in parallel
    pub async fn execute_parallel(
        &self,
        calls: Vec<ToolCall>,
        ctx: &ToolContext,
    ) -> BatchResult {
        self.execute_batch(
            ToolBatch { calls, parallel: true },
            ctx,
        ).await
    }

    /// Execute calls sequentially
    pub async fn execute_sequential(
        &self,
        calls: Vec<ToolCall>,
        ctx: &ToolContext,
    ) -> BatchResult {
        self.execute_batch(
            ToolBatch { calls, parallel: false },
            ctx,
        ).await
    }

    /// Get current concurrency limit
    pub fn max_concurrent(&self) -> usize {
        self.max_concurrent
    }
}

impl ToolCall {
    /// Create a new tool call
    pub fn new(tool_name: impl Into<String>, arguments: Value) -> Self {
        Self {
            call_id: CallId::new(),
            tool_name: tool_name.into(),
            arguments,
        }
    }

    /// Create with specific call ID
    pub fn with_id(call_id: CallId, tool_name: impl Into<String>, arguments: Value) -> Self {
        Self {
            call_id,
            tool_name: tool_name.into(),
            arguments,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::ToolRegistry;
    use crate::tool::Tool;
    use async_trait::async_trait;
    use serde_json::json;

    struct SlowTool {
        delay_ms: u64,
    }

    #[async_trait]
    impl Tool for SlowTool {
        fn name(&self) -> &str { "slow_tool" }
        fn description(&self) -> &str { "A slow tool" }
        fn parameters_schema(&self) -> Value { json!({}) }
        async fn execute(&self, _ctx: &ToolContext, _args: Value) -> Result<ToolOutput, ToolError> {
            tokio::time::sleep(std::time::Duration::from_millis(self.delay_ms)).await;
            Ok(ToolOutput::success("done"))
        }
    }

    #[tokio::test]
    async fn test_parallel_faster_than_sequential() {
        let mut registry = ToolRegistry::new();
        registry.register(SlowTool { delay_ms: 50 });
        let router = ToolRouter::new(registry);
        let orchestrator = ToolOrchestrator::new(router, 4);
        let ctx = ToolContext::default();

        let calls: Vec<_> = (0..4).map(|_| ToolCall::new("slow_tool", json!({}))).collect();
        
        // Parallel should be ~50ms
        let parallel_result = orchestrator.execute_parallel(calls.clone(), &ctx).await;
        
        // Sequential should be ~200ms
        let sequential_result = orchestrator.execute_sequential(calls, &ctx).await;
        
        // Parallel should be significantly faster
        assert!(parallel_result.duration_ms < sequential_result.duration_ms);
    }
}
