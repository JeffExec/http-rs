//! HTTP Server Demo Application

use http_rs::prelude::*;
use log::info;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

/// Simple request counter for demo purposes
struct AppState {
    request_count: AtomicU64,
}

impl AppState {
    fn new() -> Self {
        Self {
            request_count: AtomicU64::new(0),
        }
    }

    fn increment(&self) -> u64 {
        self.request_count.fetch_add(1, Ordering::Relaxed) + 1
    }

    fn get(&self) -> u64 {
        self.request_count.load(Ordering::Relaxed)
    }
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    // Initialize logging
    env_logger::Builder::from_env(
        env_logger::Env::default().default_filter_or("info")
    ).init();

    let state = Arc::new(AppState::new());

    // Create router with various routes
    let router = {
        let state = state.clone();
        let state2 = state.clone();
        let state3 = state.clone();

        Router::new()
            // Root route
            .get("/", {
                let state = state.clone();
                move |_req, _params| {
                    let count = state.increment();
                    async move {
                        Response::ok()
                            .html(format!(r#"<!DOCTYPE html>
<html>
<head>
    <title>http-rs Demo</title>
    <style>
        body {{ font-family: system-ui, sans-serif; max-width: 800px; margin: 50px auto; padding: 20px; }}
        h1 {{ color: #333; }}
        code {{ background: #f4f4f4; padding: 2px 6px; border-radius: 3px; }}
        ul {{ line-height: 1.8; }}
        .stats {{ background: #e8f5e9; padding: 15px; border-radius: 8px; margin: 20px 0; }}
    </style>
</head>
<body>
    <h1>🦀 http-rs: HTTP Server from Scratch</h1>
    <div class="stats">
        <strong>Request #{}</strong> - This server is built without any HTTP libraries!
    </div>
    <h2>Features</h2>
    <ul>
        <li>TCP listener with async I/O (tokio)</li>
        <li>HTTP/1.1 request parsing from scratch</li>
        <li>Router with path parameters</li>
        <li>Middleware (logging, CORS, compression)</li>
        <li>Keep-alive connections</li>
        <li>Static file serving</li>
    </ul>
    <h2>Try these endpoints:</h2>
    <ul>
        <li><a href="/api/hello">/api/hello</a> - JSON response</li>
        <li><a href="/api/users/42">/api/users/:id</a> - Path parameters</li>
        <li><a href="/api/echo">/api/echo</a> (POST) - Echo request body</li>
        <li><a href="/stats">/stats</a> - Server statistics</li>
        <li><a href="/static/">/static/*</a> - Static files</li>
    </ul>
</body>
</html>"#, count))
                            .build()
                    }
                }
            })

            // JSON API endpoint
            .get("/api/hello", |_req, _params| async {
                Response::ok()
                    .json(r#"{"message":"Hello from http-rs!","version":"0.1.0"}"#)
                    .build()
            })

            // Path parameter example
            .get("/api/users/:id", |_req, params| async move {
                let id = params.get("id").unwrap_or("unknown");
                Response::ok()
                    .json(format!(r#"{{"id":"{}","name":"User {}"}}"#, id, id))
                    .build()
            })

            // Multiple path parameters
            .get("/api/users/:user_id/posts/:post_id", |_req, params| async move {
                let user_id = params.get("user_id").unwrap_or("?");
                let post_id = params.get("post_id").unwrap_or("?");
                Response::ok()
                    .json(format!(r#"{{"user_id":"{}","post_id":"{}"}}"#, user_id, post_id))
                    .build()
            })

            // POST endpoint
            .post("/api/echo", |req, _params| async move {
                let content_type = req.content_type().unwrap_or("text/plain").to_string();
                Response::ok()
                    .content_type(&content_type)
                    .body(req.body.clone())
                    .build()
            })

            // Statistics endpoint
            .get("/stats", {
                move |_req, _params| {
                    let count = state2.get();
                    async move {
                        Response::ok()
                            .json(format!(r#"{{"total_requests":{},"uptime":"running"}}"#, count))
                            .build()
                    }
                }
            })

            // Health check
            .get("/health", |_req, _params| async {
                Response::ok()
                    .json(r#"{"status":"healthy"}"#)
                    .build()
            })

            // Redirect example
            .get("/old-path", |_req, _params| async {
                Response::redirect("/api/hello", false).build()
            })

            // Custom 404
            .not_found(|req, _params| async move {
                Response::not_found()
                    .json(format!(r#"{{"error":"Not Found","path":"{}"}}"#, req.path))
                    .build()
            })
    };

    // Add static file serving (if static directory exists)
    let static_handler = StaticFileHandler::new("./static")
        .with_directory_listing()
        .with_cache("public, max-age=3600");

    // Add static route to router (we need to rebuild since Router takes ownership)
    let router = {
        let handler = static_handler;
        router.get("/static/*", move |req, params| {
            let handler = handler.clone();
            async move { handler.handle(req, params).await }
        })
    };

    // Create middleware chain
    let middleware = MiddlewareBuilder::new()
        .with_logging()
        .with_cors()
        .with_compression()
        .build();

    // Configure and start server
    let config = ServerConfig::new("0.0.0.0:8080".parse::<std::net::SocketAddr>().unwrap())
        .with_max_connections(10000);

    info!("Starting http-rs demo server...");
    info!("Visit http://localhost:8080 to see it in action!");

    Server::new(config)
        .with_router(router)
        .with_middleware(middleware)
        .run()
        .await
}

// StaticFileHandler now derives Clone
