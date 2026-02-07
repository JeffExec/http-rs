//! Benchmarks comparing http-rs vs hyper baseline
//!
//! Run with: cargo bench

use criterion::{criterion_group, criterion_main, Criterion, BenchmarkId, Throughput};
use std::time::Duration;

/// Benchmark HTTP request parsing
fn bench_request_parsing(c: &mut Criterion) {
    use http_rs::http::RequestParser;

    let simple_get = b"GET /api/hello HTTP/1.1\r\nHost: localhost\r\n\r\n";
    let get_with_headers = b"GET /api/users/123 HTTP/1.1\r\nHost: localhost\r\nUser-Agent: benchmark/1.0\r\nAccept: application/json\r\nAccept-Encoding: gzip, deflate\r\nConnection: keep-alive\r\n\r\n";
    let post_with_body = b"POST /api/data HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: 27\r\n\r\n{\"name\":\"test\",\"value\":42}";

    let mut group = c.benchmark_group("request_parsing");

    group.bench_function("simple_get", |b| {
        b.iter(|| {
            let mut parser = RequestParser::new();
            parser.feed(simple_get);
            parser.try_parse().unwrap()
        })
    });

    group.bench_function("get_with_headers", |b| {
        b.iter(|| {
            let mut parser = RequestParser::new();
            parser.feed(get_with_headers);
            parser.try_parse().unwrap()
        })
    });

    group.bench_function("post_with_body", |b| {
        b.iter(|| {
            let mut parser = RequestParser::new();
            parser.feed(post_with_body);
            parser.try_parse().unwrap()
        })
    });

    group.finish();
}

/// Benchmark response building
fn bench_response_building(c: &mut Criterion) {
    use http_rs::http::{Response, StatusCode};

    let mut group = c.benchmark_group("response_building");

    group.bench_function("simple_text", |b| {
        b.iter(|| {
            Response::ok()
                .text("Hello, World!")
                .build()
                .serialize()
        })
    });

    group.bench_function("json_response", |b| {
        b.iter(|| {
            Response::ok()
                .json(r#"{"status":"ok","data":{"id":123,"name":"test"}}"#)
                .build()
                .serialize()
        })
    });

    group.bench_function("with_multiple_headers", |b| {
        b.iter(|| {
            Response::ok()
                .header("X-Custom-1", "value1")
                .header("X-Custom-2", "value2")
                .header("X-Custom-3", "value3")
                .header("Cache-Control", "no-cache")
                .json(r#"{"status":"ok"}"#)
                .build()
                .serialize()
        })
    });

    group.finish();
}

/// Benchmark response with compression
fn bench_compression(c: &mut Criterion) {
    use http_rs::http::Response;

    let mut group = c.benchmark_group("compression");

    // Small body (might not compress well)
    let small_body = "Hello, World!";
    // Medium body
    let medium_body = "Hello, World! ".repeat(100);
    // Large body
    let large_body = "Hello, World! ".repeat(1000);

    group.throughput(Throughput::Bytes(small_body.len() as u64));
    group.bench_with_input(
        BenchmarkId::new("gzip", "small"),
        &small_body,
        |b, body| {
            b.iter(|| {
                Response::ok()
                    .text(body)
                    .gzip()
                    .build()
            })
        },
    );

    group.throughput(Throughput::Bytes(medium_body.len() as u64));
    group.bench_with_input(
        BenchmarkId::new("gzip", "medium"),
        &medium_body,
        |b, body| {
            b.iter(|| {
                Response::ok()
                    .text(body)
                    .gzip()
                    .build()
            })
        },
    );

    group.throughput(Throughput::Bytes(large_body.len() as u64));
    group.bench_with_input(
        BenchmarkId::new("gzip", "large"),
        &large_body,
        |b, body| {
            b.iter(|| {
                Response::ok()
                    .text(body)
                    .gzip()
                    .build()
            })
        },
    );

    group.finish();
}

/// Benchmark router matching
fn bench_router(c: &mut Criterion) {
    use http_rs::router::Router;
    use http_rs::http::{Request, Response, Headers, Method, Version};
    use std::collections::HashMap;

    let router = Router::new()
        .get("/", |_req, _params| async {
            Response::ok().text("root").build()
        })
        .get("/api/hello", |_req, _params| async {
            Response::ok().text("hello").build()
        })
        .get("/api/users/:id", |_req, _params| async {
            Response::ok().text("user").build()
        })
        .get("/api/users/:user_id/posts/:post_id", |_req, _params| async {
            Response::ok().text("post").build()
        })
        .post("/api/data", |_req, _params| async {
            Response::ok().text("data").build()
        });

    let make_request = |method: Method, path: &str| Request {
        method,
        path: path.to_string(),
        query: HashMap::new(),
        query_string: None,
        version: Version::Http11,
        headers: Headers::new(),
        body: Vec::new(),
    };

    let mut group = c.benchmark_group("router");

    group.bench_function("static_root", |b| {
        let req = make_request(Method::GET, "/");
        b.iter(|| router.match_route(&req))
    });

    group.bench_function("static_path", |b| {
        let req = make_request(Method::GET, "/api/hello");
        b.iter(|| router.match_route(&req))
    });

    group.bench_function("single_param", |b| {
        let req = make_request(Method::GET, "/api/users/12345");
        b.iter(|| router.match_route(&req))
    });

    group.bench_function("multi_param", |b| {
        let req = make_request(Method::GET, "/api/users/123/posts/456");
        b.iter(|| router.match_route(&req))
    });

    group.bench_function("not_found", |b| {
        let req = make_request(Method::GET, "/nonexistent/path/here");
        b.iter(|| router.match_route(&req))
    });

    group.finish();
}

/// Benchmark headers operations
fn bench_headers(c: &mut Criterion) {
    use http_rs::http::Headers;

    let mut group = c.benchmark_group("headers");

    group.bench_function("insert_and_get", |b| {
        b.iter(|| {
            let mut headers = Headers::new();
            headers.insert("Content-Type", "application/json");
            headers.insert("Content-Length", "1234");
            headers.insert("X-Custom-Header", "custom-value");
            headers.get("content-type")
        })
    });

    group.bench_function("case_insensitive_get", |b| {
        let mut headers = Headers::new();
        headers.insert("Content-Type", "application/json");
        b.iter(|| {
            headers.get("CONTENT-TYPE")
        })
    });

    group.bench_function("serialize", |b| {
        let mut headers = Headers::new();
        headers.insert("Content-Type", "application/json");
        headers.insert("Content-Length", "1234");
        headers.insert("Cache-Control", "no-cache");
        headers.insert("X-Custom-1", "value1");
        headers.insert("X-Custom-2", "value2");
        
        b.iter(|| headers.serialize())
    });

    group.finish();
}

criterion_group! {
    name = benches;
    config = Criterion::default()
        .measurement_time(Duration::from_secs(5))
        .sample_size(100);
    targets = bench_request_parsing, bench_response_building, bench_compression, bench_router, bench_headers
}

criterion_main!(benches);
