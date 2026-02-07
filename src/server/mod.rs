//! HTTP Server Implementation
//!
//! Async TCP server with connection handling, keep-alive, and graceful shutdown.

mod connection;
mod static_files;

pub use connection::Connection;
pub use static_files::StaticFileHandler;

use crate::http::{Request, Response, ResponseBuilder, StatusCode};
use crate::router::Router;
use crate::middleware::{MiddlewareChain, MiddlewareResult};

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use tokio::net::TcpListener;
use tokio::sync::{broadcast, Semaphore};
use tokio::time::timeout;
use log::{info, error, warn, debug};

/// Server configuration
#[derive(Debug, Clone)]
pub struct ServerConfig {
    /// Address to bind to
    pub addr: SocketAddr,
    /// Maximum concurrent connections
    pub max_connections: usize,
    /// Keep-alive timeout
    pub keep_alive_timeout: Duration,
    /// Request timeout
    pub request_timeout: Duration,
    /// Maximum header size
    pub max_header_size: usize,
    /// Maximum body size
    pub max_body_size: usize,
    /// Server name for response headers
    pub server_name: String,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            addr: "127.0.0.1:8080".parse().unwrap(),
            max_connections: 10000,
            keep_alive_timeout: Duration::from_secs(60),
            request_timeout: Duration::from_secs(30),
            max_header_size: 8 * 1024,
            max_body_size: 10 * 1024 * 1024,
            server_name: "http-rs/0.1".to_string(),
        }
    }
}

impl ServerConfig {
    pub fn new(addr: impl Into<SocketAddr>) -> Self {
        Self {
            addr: addr.into(),
            ..Default::default()
        }
    }

    pub fn with_addr(mut self, addr: impl Into<SocketAddr>) -> Self {
        self.addr = addr.into();
        self
    }

    pub fn with_max_connections(mut self, max: usize) -> Self {
        self.max_connections = max;
        self
    }

    pub fn with_keep_alive(mut self, timeout: Duration) -> Self {
        self.keep_alive_timeout = timeout;
        self
    }

    pub fn with_request_timeout(mut self, timeout: Duration) -> Self {
        self.request_timeout = timeout;
        self
    }
}

/// HTTP Server
pub struct Server {
    config: ServerConfig,
    router: Arc<Router>,
    middleware: Arc<MiddlewareChain>,
}

impl Server {
    /// Create a new server with the given configuration
    pub fn new(config: ServerConfig) -> Self {
        Self {
            config,
            router: Arc::new(Router::new()),
            middleware: Arc::new(MiddlewareChain::new()),
        }
    }

    /// Create a server binding to the given address
    pub fn bind(addr: impl Into<SocketAddr>) -> Self {
        Self::new(ServerConfig::new(addr.into()))
    }

    /// Set the router
    pub fn with_router(mut self, router: Router) -> Self {
        self.router = Arc::new(router);
        self
    }

    /// Set the middleware chain
    pub fn with_middleware(mut self, middleware: MiddlewareChain) -> Self {
        self.middleware = Arc::new(middleware);
        self
    }

    /// Run the server (blocking)
    pub async fn run(self) -> std::io::Result<()> {
        self.run_with_shutdown(tokio::signal::ctrl_c()).await
    }

    /// Run the server with a custom shutdown signal
    pub async fn run_with_shutdown<F>(self, shutdown_signal: F) -> std::io::Result<()>
    where
        F: std::future::Future<Output = Result<(), std::io::Error>> + Send + 'static,
    {
        let listener = TcpListener::bind(self.config.addr).await?;
        info!("Server listening on {}", self.config.addr);

        // Shutdown channel
        let (shutdown_tx, _) = broadcast::channel::<()>(1);
        
        // Connection limiter
        let semaphore = Arc::new(Semaphore::new(self.config.max_connections));

        // Spawn shutdown listener
        let shutdown_tx_clone = shutdown_tx.clone();
        tokio::spawn(async move {
            if shutdown_signal.await.is_ok() {
                info!("Shutdown signal received, stopping server...");
                let _ = shutdown_tx_clone.send(());
            }
        });

        let config = Arc::new(self.config);

        loop {
            let mut shutdown_rx = shutdown_tx.subscribe();
            
            tokio::select! {
                // Accept new connection
                result = listener.accept() => {
                    match result {
                        Ok((stream, addr)) => {
                            debug!("New connection from {}", addr);
                            
                            // Acquire semaphore permit
                            let permit = match semaphore.clone().try_acquire_owned() {
                                Ok(permit) => permit,
                                Err(_) => {
                                    warn!("Max connections reached, rejecting {}", addr);
                                    continue;
                                }
                            };

                            let router = self.router.clone();
                            let middleware = self.middleware.clone();
                            let config = config.clone();
                            let mut conn_shutdown = shutdown_tx.subscribe();

                            tokio::spawn(async move {
                                let mut connection = Connection::new(
                                    stream,
                                    addr,
                                    config.keep_alive_timeout,
                                    config.request_timeout,
                                    config.max_header_size,
                                    config.max_body_size,
                                );

                                // Handle requests on this connection
                                loop {
                                    tokio::select! {
                                        result = connection.read_request() => {
                                            match result {
                                                Ok(Some(request)) => {
                                                    let response = Self::handle_request(
                                                        request,
                                                        &router,
                                                        &middleware,
                                                        &config.server_name,
                                                    ).await;

                                                    let keep_alive = response.headers
                                                        .get("connection")
                                                        .map(|v| v.to_lowercase() != "close")
                                                        .unwrap_or(true);

                                                    if let Err(e) = connection.write_response(response).await {
                                                        debug!("Error writing response: {}", e);
                                                        break;
                                                    }

                                                    if !keep_alive {
                                                        break;
                                                    }
                                                }
                                                Ok(None) => {
                                                    // Connection closed gracefully
                                                    break;
                                                }
                                                Err(e) => {
                                                    debug!("Error reading request from {}: {}", addr, e);
                                                    // Try to send error response
                                                    let response = ResponseBuilder::new(StatusCode::BAD_REQUEST)
                                                        .text(format!("Bad Request: {}", e))
                                                        .keep_alive(false)
                                                        .build();
                                                    let _ = connection.write_response(response).await;
                                                    break;
                                                }
                                            }
                                        }
                                        _ = conn_shutdown.recv() => {
                                            debug!("Connection {} closing due to shutdown", addr);
                                            break;
                                        }
                                    }
                                }

                                drop(permit); // Release connection slot
                                debug!("Connection from {} closed", addr);
                            });
                        }
                        Err(e) => {
                            error!("Accept error: {}", e);
                        }
                    }
                }
                // Shutdown signal
                _ = shutdown_rx.recv() => {
                    info!("Server shutting down...");
                    break;
                }
            }
        }

        // Wait for active connections to finish (with timeout)
        info!("Waiting for active connections to finish...");
        let drain_timeout = Duration::from_secs(30);
        let max_conns = config.max_connections;
        let _ = timeout(drain_timeout, async move {
            while semaphore.available_permits() < max_conns {
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        }).await;

        info!("Server stopped");
        Ok(())
    }

    /// Handle a single request through middleware and router
    async fn handle_request(
        request: Request,
        router: &Router,
        middleware: &MiddlewareChain,
        server_name: &str,
    ) -> Response {
        // Process through request middleware
        let request = match middleware.process_request(request).await {
            MiddlewareResult::Continue(req) => req,
            MiddlewareResult::Response(resp) => return Self::finalize_response(resp, server_name),
        };

        // Store keep-alive preference
        let keep_alive = request.keep_alive();

        // Extract CORS headers that middleware added
        let mut cors_headers: Vec<(String, String)> = Vec::new();
        for (key, value) in request.headers.iter() {
            if key.starts_with("_cors_") {
                cors_headers.push((key[6..].to_string(), value.to_string()));
            }
        }

        // Route the request
        let (handler, params) = router.match_route(&request);
        let mut response = handler(request.clone(), params).await;

        // Add CORS headers to response
        for (key, value) in cors_headers {
            response.headers.insert(key, value);
        }

        // Process through response middleware
        let mut response = middleware.process_response(&request, response);

        // Set keep-alive header
        if !keep_alive {
            response.headers.insert("Connection", "close");
        }

        Self::finalize_response(response, server_name)
    }

    /// Add final headers to response
    fn finalize_response(mut response: Response, server_name: &str) -> Response {
        // Add server header if not present
        if !response.headers.contains("server") {
            response.headers.insert("Server", server_name);
        }

        // Add date header
        response.headers.insert("Date", http_date());

        response
    }
}

/// Generate HTTP-date format timestamp
fn http_date() -> String {
    use std::time::SystemTime;
    
    let now = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default();
    
    // Simple formatting - in production you'd use chrono or time crate
    let secs = now.as_secs();
    let days = secs / 86400;
    let day_secs = secs % 86400;
    let hours = day_secs / 3600;
    let mins = (day_secs % 3600) / 60;
    let seconds = day_secs % 60;
    
    // Days since Jan 1, 1970
    // This is a simplified version - proper implementation would calculate actual date
    format!(
        "Thu, {:02} Jan 2025 {:02}:{:02}:{:02} GMT",
        (days % 28) + 1, // Simplified day of month
        hours, mins, seconds
    )
}
