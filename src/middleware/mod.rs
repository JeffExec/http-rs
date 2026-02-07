//! Middleware System
//!
//! Middleware can intercept requests before they reach handlers
//! and modify responses before they're sent back.

mod logging;
mod cors;
mod compression;

pub use logging::LoggingMiddleware;
pub use cors::{CorsMiddleware, CorsConfig};
pub use compression::CompressionMiddleware;

use crate::http::{Request, Response};
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

/// Type for async middleware result
pub type MiddlewareFuture = Pin<Box<dyn Future<Output = MiddlewareResult> + Send>>;

/// Result from middleware processing
pub enum MiddlewareResult {
    /// Continue to the next middleware/handler with potentially modified request
    Continue(Request),
    /// Short-circuit and return this response immediately
    Response(Response),
}

/// Trait for request middleware (runs before handler)
pub trait RequestMiddleware: Send + Sync {
    /// Process a request, optionally modifying it or returning early
    fn process(&self, request: Request) -> MiddlewareFuture;
}

/// Trait for response middleware (runs after handler)
pub trait ResponseMiddleware: Send + Sync {
    /// Process a response, optionally modifying it
    fn process(&self, request: &Request, response: Response) -> Response;
}

/// Middleware chain that combines multiple middleware
pub struct MiddlewareChain {
    request_middleware: Vec<Arc<dyn RequestMiddleware>>,
    response_middleware: Vec<Arc<dyn ResponseMiddleware>>,
}

impl MiddlewareChain {
    pub fn new() -> Self {
        Self {
            request_middleware: Vec::new(),
            response_middleware: Vec::new(),
        }
    }

    /// Add request middleware
    pub fn add_request<M: RequestMiddleware + 'static>(mut self, middleware: M) -> Self {
        self.request_middleware.push(Arc::new(middleware));
        self
    }

    /// Add response middleware
    pub fn add_response<M: ResponseMiddleware + 'static>(mut self, middleware: M) -> Self {
        self.response_middleware.push(Arc::new(middleware));
        self
    }

    /// Process request through all request middleware
    pub async fn process_request(&self, mut request: Request) -> MiddlewareResult {
        for middleware in &self.request_middleware {
            match middleware.process(request).await {
                MiddlewareResult::Continue(req) => {
                    request = req;
                }
                MiddlewareResult::Response(resp) => {
                    return MiddlewareResult::Response(resp);
                }
            }
        }
        MiddlewareResult::Continue(request)
    }

    /// Process response through all response middleware
    pub fn process_response(&self, request: &Request, mut response: Response) -> Response {
        for middleware in &self.response_middleware {
            response = middleware.process(request, response);
        }
        response
    }
}

impl Default for MiddlewareChain {
    fn default() -> Self {
        Self::new()
    }
}

/// Builder for common middleware configurations
pub struct MiddlewareBuilder {
    chain: MiddlewareChain,
}

impl MiddlewareBuilder {
    pub fn new() -> Self {
        Self {
            chain: MiddlewareChain::new(),
        }
    }

    /// Add logging middleware
    pub fn with_logging(self) -> Self {
        Self {
            chain: self.chain.add_request(LoggingMiddleware::new()),
        }
    }

    /// Add CORS middleware with default configuration
    pub fn with_cors(self) -> Self {
        Self {
            chain: self.chain.add_request(CorsMiddleware::new(CorsConfig::permissive())),
        }
    }

    /// Add CORS middleware with custom configuration
    pub fn with_cors_config(self, config: CorsConfig) -> Self {
        Self {
            chain: self.chain.add_request(CorsMiddleware::new(config)),
        }
    }

    /// Add compression middleware
    pub fn with_compression(self) -> Self {
        Self {
            chain: self.chain.add_response(CompressionMiddleware::new()),
        }
    }

    /// Build the middleware chain
    pub fn build(self) -> MiddlewareChain {
        self.chain
    }
}

impl Default for MiddlewareBuilder {
    fn default() -> Self {
        Self::new()
    }
}
