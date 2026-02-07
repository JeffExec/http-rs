//! # http-rs: HTTP/1.1 Server from Scratch
//!
//! A fully-featured HTTP/1.1 server implementation in Rust without using
//! existing HTTP libraries. Built for learning networking, protocol parsing,
//! and systems programming.
//!
//! ## Features
//!
//! - **TCP Listener**: Async TCP server using tokio
//! - **HTTP Parser**: Complete HTTP/1.1 request parsing
//! - **Router**: Path matching with parameters and wildcards
//! - **Response Builder**: Fluent API for building responses
//! - **Middleware**: Logging, CORS, compression
//! - **Keep-Alive**: Connection reuse
//! - **Static Files**: File serving with MIME types
//! - **Graceful Shutdown**: Clean server shutdown
//!
//! ## Example
//!
//! ```rust,no_run
//! use http_rs::prelude::*;
//!
//! #[tokio::main]
//! async fn main() -> std::io::Result<()> {
//!     // Create router with routes
//!     let router = Router::new()
//!         .get("/", |_req, _params| async {
//!             Response::ok().text("Hello, World!").build()
//!         })
//!         .get("/api/users/:id", |_req, params| async move {
//!             let id = params.get("id").unwrap_or("unknown");
//!             Response::ok().json(&format!(r#"{{"id":"{}"}}"#, id)).build()
//!         });
//!
//!     // Create middleware chain
//!     let middleware = MiddlewareBuilder::new()
//!         .with_logging()
//!         .with_cors()
//!         .with_compression()
//!         .build();
//!
//!     // Start server
//!     Server::bind("127.0.0.1:8080".parse().unwrap())
//!         .with_router(router)
//!         .with_middleware(middleware)
//!         .run()
//!         .await
//! }
//! ```

pub mod http;
pub mod router;
pub mod middleware;
pub mod server;

/// Convenient re-exports for common usage
pub mod prelude {
    pub use crate::http::{
        Request, Response, ResponseBuilder,
        Method, StatusCode, Headers, Version,
    };
    pub use crate::router::{Router, RouteParams};
    pub use crate::middleware::{
        MiddlewareChain, MiddlewareBuilder,
        LoggingMiddleware, CorsMiddleware, CorsConfig, CompressionMiddleware,
    };
    pub use crate::server::{Server, ServerConfig, StaticFileHandler};
}
