//! Compression Middleware

use super::ResponseMiddleware;
use crate::http::{Request, Response, ResponseBuilder};
use std::io::Write;
use flate2::write::GzEncoder;
use flate2::Compression;

/// Middleware that compresses responses when the client supports it
pub struct CompressionMiddleware {
    /// Minimum body size to compress (in bytes)
    min_size: usize,
    /// Compression level (0-9)
    level: u32,
    /// Content types to compress
    compressible_types: Vec<&'static str>,
}

impl CompressionMiddleware {
    pub fn new() -> Self {
        Self {
            min_size: 1024, // Only compress bodies > 1KB
            level: 6,      // Default compression level
            compressible_types: vec![
                "text/",
                "application/json",
                "application/javascript",
                "application/xml",
                "application/xhtml",
                "image/svg",
            ],
        }
    }

    /// Set minimum size for compression
    pub fn with_min_size(mut self, size: usize) -> Self {
        self.min_size = size;
        self
    }

    /// Set compression level (0-9)
    pub fn with_level(mut self, level: u32) -> Self {
        self.level = level.min(9);
        self
    }

    /// Check if a content type should be compressed
    fn is_compressible(&self, content_type: &str) -> bool {
        self.compressible_types.iter().any(|t| content_type.starts_with(t))
    }

    /// Compress data with gzip
    fn compress(&self, data: &[u8]) -> Option<Vec<u8>> {
        let mut encoder = GzEncoder::new(
            Vec::new(),
            Compression::new(self.level),
        );
        
        encoder.write_all(data).ok()?;
        let compressed = encoder.finish().ok()?;
        
        // Only use compressed version if it's smaller
        if compressed.len() < data.len() {
            Some(compressed)
        } else {
            None
        }
    }
}

impl Default for CompressionMiddleware {
    fn default() -> Self {
        Self::new()
    }
}

impl ResponseMiddleware for CompressionMiddleware {
    fn process(&self, request: &Request, response: Response) -> Response {
        // Check if client accepts gzip
        if !request.accepts_gzip() {
            return response;
        }

        // Check if already compressed
        if response.headers.get("content-encoding").is_some() {
            return response;
        }

        // Check body size
        if response.body.len() < self.min_size {
            return response;
        }

        // Check content type
        let content_type = response.headers
            .get("content-type")
            .unwrap_or("application/octet-stream");
        
        if !self.is_compressible(content_type) {
            return response;
        }

        // Try to compress
        match self.compress(&response.body) {
            Some(compressed) => {
                let mut builder = ResponseBuilder::new(response.status);
                
                // Copy existing headers
                for (key, value) in response.headers.iter() {
                    if key.to_lowercase() != "content-length" {
                        builder = builder.header(key, value);
                    }
                }
                
                // Add compression headers
                builder = builder.header("Content-Encoding", "gzip");
                builder = builder.header("Vary", "Accept-Encoding");
                builder = builder.body(compressed);
                
                builder.build()
            }
            None => response, // Compression didn't help, return original
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::{StatusCode, Headers, Version};

    fn make_request_with_gzip() -> Request {
        let mut headers = Headers::new();
        headers.insert("Accept-Encoding", "gzip, deflate");
        
        Request {
            method: crate::http::Method::GET,
            path: "/".to_string(),
            query: std::collections::HashMap::new(),
            query_string: None,
            version: Version::Http11,
            headers,
            body: Vec::new(),
        }
    }

    #[test]
    fn test_compression_large_text() {
        let middleware = CompressionMiddleware::new().with_min_size(100);
        let request = make_request_with_gzip();
        
        // Create a large text response
        let body = "Hello, World! ".repeat(100);
        let response = Response {
            status: StatusCode::OK,
            version: Version::Http11,
            headers: {
                let mut h = Headers::new();
                h.insert("Content-Type", "text/plain");
                h.insert("Content-Length", body.len().to_string());
                h
            },
            body: body.as_bytes().to_vec(),
        };

        let compressed = middleware.process(&request, response);
        
        assert_eq!(compressed.headers.get("Content-Encoding"), Some("gzip"));
        assert!(compressed.body.len() < body.len());
    }

    #[test]
    fn test_no_compression_small_body() {
        let middleware = CompressionMiddleware::new();
        let request = make_request_with_gzip();
        
        let body = "Hello";
        let response = Response {
            status: StatusCode::OK,
            version: Version::Http11,
            headers: {
                let mut h = Headers::new();
                h.insert("Content-Type", "text/plain");
                h
            },
            body: body.as_bytes().to_vec(),
        };

        let result = middleware.process(&request, response);
        
        // Should not be compressed (too small)
        assert!(result.headers.get("Content-Encoding").is_none());
    }
}
