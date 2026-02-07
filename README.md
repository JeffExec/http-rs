# http-rs: HTTP/1.1 Server from Scratch 🦀

A fully-featured HTTP/1.1 server implementation in Rust built **without using existing HTTP libraries** (no hyper, actix-web, etc.). This project demonstrates low-level networking, protocol parsing, and systems programming concepts.

## Features

- **TCP Listener** — Async connection handling with tokio
- **HTTP Parser** — Complete HTTP/1.1 request parsing from raw bytes
- **Router** — Path matching with parameters (`:id`) and wildcards (`*`)
- **Response Builder** — Fluent API for constructing responses
- **Middleware** — Logging, CORS, gzip compression
- **Keep-Alive** — Connection reuse for HTTP/1.1
- **Static Files** — File serving with proper MIME types
- **Graceful Shutdown** — Clean server termination

## Project Structure

```
src/
├── lib.rs              # Library entry point
├── main.rs             # Demo server application
├── http/               # HTTP protocol implementation
│   ├── mod.rs
│   ├── method.rs       # HTTP methods
│   ├── headers.rs      # Header collection (case-insensitive)
│   ├── status.rs       # Status codes
│   ├── request.rs      # Request parser
│   └── response.rs     # Response builder
├── router/
│   └── mod.rs          # Path routing with parameters
├── middleware/
│   ├── mod.rs          # Middleware chain
│   ├── logging.rs      # Request logging
│   ├── cors.rs         # CORS handling
│   └── compression.rs  # Gzip compression
├── server/
│   ├── mod.rs          # TCP server & config
│   ├── connection.rs   # Connection handling
│   └── static_files.rs # Static file serving
└── bin/
    └── hyper_baseline.rs  # Hyper comparison server
```

## Quick Start

```bash
# Build the project
cargo build --release

# Run the server
cargo run --release

# Server starts at http://localhost:8080
```

## API Examples

### Basic Router

```rust
use http_rs::prelude::*;

let router = Router::new()
    .get("/", |_req, _params| async {
        Response::ok().text("Hello!").build()
    })
    .get("/api/users/:id", |_req, params| async move {
        let id = params.get("id").unwrap();
        Response::ok().json(format!(r#"{{"id":"{}"}}"#, id)).build()
    })
    .post("/api/data", |req, _params| async move {
        Response::ok().body(req.body.clone()).build()
    });
```

### Middleware

```rust
let middleware = MiddlewareBuilder::new()
    .with_logging()      // Log all requests
    .with_cors()         // Enable CORS
    .with_compression()  // Gzip responses
    .build();
```

### Static Files

```rust
let static_handler = StaticFileHandler::new("./static")
    .with_directory_listing()
    .with_cache("public, max-age=3600");

let router = router.get("/static/*", move |req, params| {
    let handler = static_handler.clone();
    async move { handler.handle(req, params).await }
});
```

### Server Configuration

```rust
let config = ServerConfig::new("0.0.0.0:8080".parse().unwrap())
    .with_max_connections(10000)
    .with_keep_alive(Duration::from_secs(60))
    .with_request_timeout(Duration::from_secs(30));

Server::new(config)
    .with_router(router)
    .with_middleware(middleware)
    .run()
    .await?;
```

## Endpoints (Demo Server)

| Endpoint | Method | Description |
|----------|--------|-------------|
| `/` | GET | HTML welcome page |
| `/api/hello` | GET | JSON greeting |
| `/api/users/:id` | GET | User by ID (path param) |
| `/api/echo` | POST | Echo request body |
| `/stats` | GET | Server statistics |
| `/health` | GET | Health check |
| `/static/*` | GET | Static file serving |

## Running Benchmarks

```bash
# Run criterion benchmarks
cargo bench

# Compare with hyper baseline
cargo run --release --bin hyper_baseline &  # Port 8081
cargo run --release &                        # Port 8080

# Use wrk or ab for load testing
wrk -t4 -c100 -d10s http://localhost:8080/api/hello
wrk -t4 -c100 -d10s http://localhost:8081/api/hello
```

## HTTP/1.1 Compliance

This implementation handles:

- ✅ Request line parsing (method, path, version)
- ✅ Header parsing (case-insensitive)
- ✅ Query string parsing
- ✅ Request body (Content-Length)
- ✅ Keep-alive connections
- ✅ Proper status codes and reason phrases
- ✅ Content-Type negotiation
- ✅ Gzip compression (Accept-Encoding)
- ✅ CORS preflight requests

Not implemented (out of scope):

- ❌ Chunked transfer encoding
- ❌ HTTP/2 upgrade
- ❌ TLS/HTTPS (would need rustls)
- ❌ WebSocket upgrade

## Dependencies

- `tokio` — Async runtime only (not its HTTP features)
- `flate2` — Gzip compression
- `log` + `env_logger` — Logging

**No HTTP libraries used!** All protocol handling is implemented from scratch.

## Learning Outcomes

Building this project teaches:

1. **Networking** — TCP listeners, sockets, async I/O
2. **Protocol Parsing** — Parsing text protocols, state machines
3. **Concurrency** — Connection handling, graceful shutdown
4. **API Design** — Builder patterns, middleware chains
5. **Systems Programming** — Buffer management, zero-copy techniques

## License

MIT
