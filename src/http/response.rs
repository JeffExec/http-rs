//! HTTP Response Builder

use super::{Headers, StatusCode, Version};
use std::io::Write;
use flate2::write::GzEncoder;
use flate2::Compression;

/// HTTP Response
#[derive(Debug, Clone)]
pub struct Response {
    pub status: StatusCode,
    pub version: Version,
    pub headers: Headers,
    pub body: Vec<u8>,
}

impl Response {
    /// Create a new response with the given status
    pub fn new(status: StatusCode) -> Self {
        Self {
            status,
            version: Version::Http11,
            headers: Headers::new(),
            body: Vec::new(),
        }
    }

    /// Create a 200 OK response
    pub fn ok() -> ResponseBuilder {
        ResponseBuilder::new(StatusCode::OK)
    }

    /// Create a 404 Not Found response
    pub fn not_found() -> ResponseBuilder {
        ResponseBuilder::new(StatusCode::NOT_FOUND)
    }

    /// Create a 400 Bad Request response
    pub fn bad_request() -> ResponseBuilder {
        ResponseBuilder::new(StatusCode::BAD_REQUEST)
    }

    /// Create a 500 Internal Server Error response
    pub fn internal_error() -> ResponseBuilder {
        ResponseBuilder::new(StatusCode::INTERNAL_SERVER_ERROR)
    }

    /// Create a redirect response
    pub fn redirect(location: &str, permanent: bool) -> ResponseBuilder {
        let status = if permanent {
            StatusCode::MOVED_PERMANENTLY
        } else {
            StatusCode::FOUND
        };
        ResponseBuilder::new(status).header("Location", location)
    }

    /// Serialize the response to bytes for sending over the network
    pub fn serialize(&self) -> Vec<u8> {
        let mut result = Vec::with_capacity(256 + self.body.len());
        
        // Status line
        let status_line = format!(
            "{} {}\r\n",
            self.version.as_str(),
            self.status
        );
        result.extend_from_slice(status_line.as_bytes());
        
        // Headers
        result.extend_from_slice(self.headers.serialize().as_bytes());
        
        // End of headers
        result.extend_from_slice(b"\r\n");
        
        // Body
        result.extend_from_slice(&self.body);
        
        result
    }

    /// Get content length
    pub fn content_length(&self) -> usize {
        self.body.len()
    }
}

/// Builder for constructing HTTP responses
#[derive(Debug, Clone)]
pub struct ResponseBuilder {
    status: StatusCode,
    version: Version,
    headers: Headers,
    body: Vec<u8>,
}

impl ResponseBuilder {
    /// Create a new response builder with the given status
    pub fn new(status: StatusCode) -> Self {
        Self {
            status,
            version: Version::Http11,
            headers: Headers::new(),
            body: Vec::new(),
        }
    }

    /// Set the HTTP version
    pub fn version(mut self, version: Version) -> Self {
        self.version = version;
        self
    }

    /// Add a header
    pub fn header(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.insert(key, value);
        self
    }

    /// Set the Content-Type header
    pub fn content_type(self, content_type: &str) -> Self {
        self.header("Content-Type", content_type)
    }

    /// Set body as raw bytes
    pub fn body(mut self, body: impl Into<Vec<u8>>) -> Self {
        self.body = body.into();
        self
    }

    /// Set body as text
    pub fn text(self, text: impl AsRef<str>) -> Self {
        self.content_type("text/plain; charset=utf-8")
            .body(text.as_ref().as_bytes().to_vec())
    }

    /// Set body as HTML
    pub fn html(self, html: impl AsRef<str>) -> Self {
        self.content_type("text/html; charset=utf-8")
            .body(html.as_ref().as_bytes().to_vec())
    }

    /// Set body as JSON
    pub fn json(self, json: impl AsRef<str>) -> Self {
        self.content_type("application/json")
            .body(json.as_ref().as_bytes().to_vec())
    }

    /// Apply gzip compression to the body
    pub fn gzip(mut self) -> Self {
        if self.body.is_empty() {
            return self;
        }

        let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
        if encoder.write_all(&self.body).is_ok() {
            if let Ok(compressed) = encoder.finish() {
                if compressed.len() < self.body.len() {
                    self.body = compressed;
                    self.headers.insert("Content-Encoding", "gzip");
                }
            }
        }
        self
    }

    /// Set Connection header based on keep-alive preference
    pub fn keep_alive(self, keep_alive: bool) -> Self {
        if keep_alive {
            self.header("Connection", "keep-alive")
        } else {
            self.header("Connection", "close")
        }
    }

    /// Build the final response
    pub fn build(mut self) -> Response {
        // Automatically set Content-Length
        self.headers.insert("Content-Length", self.body.len().to_string());
        
        Response {
            status: self.status,
            version: self.version,
            headers: self.headers,
            body: self.body,
        }
    }
}

/// Helper for common MIME types
pub struct MimeType;

impl MimeType {
    pub fn from_extension(ext: &str) -> &'static str {
        match ext.to_lowercase().as_str() {
            "html" | "htm" => "text/html; charset=utf-8",
            "css" => "text/css; charset=utf-8",
            "js" | "mjs" => "application/javascript; charset=utf-8",
            "json" => "application/json",
            "xml" => "application/xml",
            "txt" => "text/plain; charset=utf-8",
            "md" => "text/markdown; charset=utf-8",
            
            // Images
            "png" => "image/png",
            "jpg" | "jpeg" => "image/jpeg",
            "gif" => "image/gif",
            "svg" => "image/svg+xml",
            "ico" => "image/x-icon",
            "webp" => "image/webp",
            
            // Fonts
            "woff" => "font/woff",
            "woff2" => "font/woff2",
            "ttf" => "font/ttf",
            "otf" => "font/otf",
            
            // Media
            "mp3" => "audio/mpeg",
            "mp4" => "video/mp4",
            "webm" => "video/webm",
            "ogg" => "audio/ogg",
            "wav" => "audio/wav",
            
            // Archives
            "zip" => "application/zip",
            "tar" => "application/x-tar",
            "gz" => "application/gzip",
            
            // Documents
            "pdf" => "application/pdf",
            
            // Default
            _ => "application/octet-stream",
        }
    }

    pub fn from_path(path: &str) -> &'static str {
        path.rsplit('.')
            .next()
            .map(Self::from_extension)
            .unwrap_or("application/octet-stream")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_simple_response() {
        let response = Response::ok()
            .text("Hello, World!")
            .build();
        
        let serialized = String::from_utf8(response.serialize()).unwrap();
        assert!(serialized.starts_with("HTTP/1.1 200 OK\r\n"));
        assert!(serialized.contains("Content-Type: text/plain"));
        assert!(serialized.contains("Content-Length: 13"));
        assert!(serialized.ends_with("Hello, World!"));
    }

    #[test]
    fn test_json_response() {
        let response = Response::ok()
            .json(r#"{"status":"ok"}"#)
            .build();
        
        assert_eq!(response.headers.get("Content-Type"), Some("application/json"));
    }

    #[test]
    fn test_mime_types() {
        assert_eq!(MimeType::from_extension("html"), "text/html; charset=utf-8");
        assert_eq!(MimeType::from_extension("png"), "image/png");
        assert_eq!(MimeType::from_path("/styles/main.css"), "text/css; charset=utf-8");
    }

    #[test]
    fn test_gzip_compression() {
        let text = "Hello, World!".repeat(100); // Make it worth compressing
        let response = Response::ok()
            .text(&text)
            .gzip()
            .build();
        
        assert_eq!(response.headers.get("Content-Encoding"), Some("gzip"));
        assert!(response.body.len() < text.len());
    }
}
