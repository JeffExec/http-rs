//! Logging Middleware

use super::{RequestMiddleware, MiddlewareFuture, MiddlewareResult};
use crate::http::Request;
use log::info;
use std::time::Instant;

/// Middleware that logs incoming requests
pub struct LoggingMiddleware {
    start_time: Option<Instant>,
}

impl LoggingMiddleware {
    pub fn new() -> Self {
        Self { start_time: None }
    }
}

impl Default for LoggingMiddleware {
    fn default() -> Self {
        Self::new()
    }
}

impl RequestMiddleware for LoggingMiddleware {
    fn process(&self, request: Request) -> MiddlewareFuture {
        let method = request.method;
        let path = request.path.clone();
        let host = request.host().unwrap_or("-").to_string();
        let user_agent = request.headers.get("user-agent")
            .unwrap_or("-")
            .to_string();
        
        info!(
            "{} {} {} \"{}\"",
            method,
            path,
            host,
            user_agent
        );

        Box::pin(async move {
            MiddlewareResult::Continue(request)
        })
    }
}

/// Extended logging that also logs response details
pub struct ExtendedLoggingMiddleware;

impl ExtendedLoggingMiddleware {
    pub fn new() -> Self {
        Self
    }
}

impl Default for ExtendedLoggingMiddleware {
    fn default() -> Self {
        Self::new()
    }
}
