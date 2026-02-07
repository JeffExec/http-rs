//! Static File Server

use crate::http::{Request, Response, ResponseBuilder, StatusCode, Method, MimeType};
use crate::router::RouteParams;

use std::path::{Path, PathBuf};
use tokio::fs;

/// Handler for serving static files
#[derive(Clone)]
pub struct StaticFileHandler {
    /// Root directory for static files
    root: PathBuf,
    /// Index file name (e.g., "index.html")
    index: Option<String>,
    /// Enable directory listing
    directory_listing: bool,
    /// Cache control header
    cache_control: Option<String>,
}

impl StaticFileHandler {
    /// Create a new static file handler
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            index: Some("index.html".to_string()),
            directory_listing: false,
            cache_control: None,
        }
    }

    /// Set the index file name
    pub fn with_index(mut self, index: impl Into<String>) -> Self {
        self.index = Some(index.into());
        self
    }

    /// Disable index file
    pub fn without_index(mut self) -> Self {
        self.index = None;
        self
    }

    /// Enable directory listing
    pub fn with_directory_listing(mut self) -> Self {
        self.directory_listing = true;
        self
    }

    /// Set cache control header
    pub fn with_cache(mut self, cache_control: impl Into<String>) -> Self {
        self.cache_control = Some(cache_control.into());
        self
    }

    /// Handle a file request
    pub async fn handle(&self, request: Request, params: RouteParams) -> Response {
        // Only handle GET and HEAD
        if request.method != Method::GET && request.method != Method::HEAD {
            return ResponseBuilder::new(StatusCode::METHOD_NOT_ALLOWED)
                .header("Allow", "GET, HEAD")
                .text("Method Not Allowed")
                .build();
        }

        // Get the file path from wildcard or use request path
        let requested_path = params.get("*")
            .map(|s| s.to_string())
            .unwrap_or_else(|| request.path.trim_start_matches('/').to_string());

        // Sanitize path to prevent directory traversal
        let safe_path = match self.sanitize_path(&requested_path) {
            Some(p) => p,
            None => {
                return ResponseBuilder::new(StatusCode::FORBIDDEN)
                    .text("Forbidden")
                    .build();
            }
        };

        let full_path = self.root.join(&safe_path);

        // Check if path exists
        match fs::metadata(&full_path).await {
            Ok(metadata) => {
                if metadata.is_file() {
                    self.serve_file(&full_path, request.method == Method::HEAD).await
                } else if metadata.is_dir() {
                    self.handle_directory(&full_path, &requested_path, request.method == Method::HEAD).await
                } else {
                    ResponseBuilder::new(StatusCode::NOT_FOUND)
                        .text("Not Found")
                        .build()
                }
            }
            Err(_) => {
                ResponseBuilder::new(StatusCode::NOT_FOUND)
                    .text("Not Found")
                    .build()
            }
        }
    }

    /// Sanitize a path to prevent directory traversal attacks
    fn sanitize_path(&self, path: &str) -> Option<PathBuf> {
        // Decode URL-encoded characters
        let decoded = url_decode(path);
        
        // Parse and normalize the path
        let path = Path::new(&decoded);
        let mut result = PathBuf::new();

        for component in path.components() {
            match component {
                std::path::Component::Normal(s) => {
                    result.push(s);
                }
                std::path::Component::CurDir => {
                    // Skip current directory references
                }
                std::path::Component::ParentDir => {
                    // Reject parent directory references
                    return None;
                }
                std::path::Component::RootDir | std::path::Component::Prefix(_) => {
                    // Reject absolute paths
                    return None;
                }
            }
        }

        Some(result)
    }

    /// Serve a file
    async fn serve_file(&self, path: &Path, head_only: bool) -> Response {
        // Read file
        let content = match fs::read(path).await {
            Ok(c) => c,
            Err(_) => {
                return ResponseBuilder::new(StatusCode::INTERNAL_SERVER_ERROR)
                    .text("Error reading file")
                    .build();
            }
        };

        // Determine MIME type
        let mime_type = path.extension()
            .and_then(|e| e.to_str())
            .map(MimeType::from_extension)
            .unwrap_or("application/octet-stream");

        let mut builder = ResponseBuilder::new(StatusCode::OK)
            .content_type(mime_type);

        // Add cache control if configured
        if let Some(ref cache) = self.cache_control {
            builder = builder.header("Cache-Control", cache.as_str());
        }

        if head_only {
            builder = builder.header("Content-Length", content.len().to_string());
        } else {
            builder = builder.body(content);
        }

        builder.build()
    }

    /// Handle directory request
    async fn handle_directory(&self, path: &Path, url_path: &str, head_only: bool) -> Response {
        // Try index file first
        if let Some(ref index) = self.index {
            let index_path = path.join(index);
            if index_path.exists() {
                return self.serve_file(&index_path, head_only).await;
            }
        }

        // Directory listing if enabled
        if self.directory_listing {
            return self.generate_listing(path, url_path).await;
        }

        ResponseBuilder::new(StatusCode::FORBIDDEN)
            .text("Directory listing disabled")
            .build()
    }

    /// Generate directory listing HTML
    async fn generate_listing(&self, path: &Path, url_path: &str) -> Response {
        let mut entries = match fs::read_dir(path).await {
            Ok(e) => e,
            Err(_) => {
                return ResponseBuilder::new(StatusCode::INTERNAL_SERVER_ERROR)
                    .text("Error reading directory")
                    .build();
            }
        };

        let mut html = String::new();
        html.push_str("<!DOCTYPE html>\n<html>\n<head>\n");
        html.push_str(&format!("<title>Index of /{}</title>\n", url_path));
        html.push_str("<style>body{font-family:monospace;padding:20px}a{text-decoration:none}a:hover{text-decoration:underline}</style>\n");
        html.push_str("</head>\n<body>\n");
        html.push_str(&format!("<h1>Index of /{}</h1>\n<hr>\n<ul>\n", url_path));

        // Parent directory link
        if !url_path.is_empty() {
            html.push_str("<li><a href=\"..\">..</a></li>\n");
        }

        // List entries
        let mut items = Vec::new();
        while let Ok(Some(entry)) = entries.next_entry().await {
            if let Ok(name) = entry.file_name().into_string() {
                let is_dir = entry.file_type().await.map(|t| t.is_dir()).unwrap_or(false);
                items.push((name, is_dir));
            }
        }

        // Sort: directories first, then alphabetically
        items.sort_by(|a, b| {
            match (a.1, b.1) {
                (true, false) => std::cmp::Ordering::Less,
                (false, true) => std::cmp::Ordering::Greater,
                _ => a.0.cmp(&b.0),
            }
        });

        for (name, is_dir) in items {
            let display = if is_dir {
                format!("{}/", name)
            } else {
                name.clone()
            };
            html.push_str(&format!("<li><a href=\"{}\">{}</a></li>\n", name, display));
        }

        html.push_str("</ul>\n<hr>\n</body>\n</html>");

        ResponseBuilder::new(StatusCode::OK)
            .html(html)
            .build()
    }
}

/// Simple URL decoding
fn url_decode(s: &str) -> String {
    let mut result = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    
    while let Some(c) = chars.next() {
        if c == '%' {
            let hex: String = chars.by_ref().take(2).collect();
            if let Ok(byte) = u8::from_str_radix(&hex, 16) {
                result.push(byte as char);
            } else {
                result.push('%');
                result.push_str(&hex);
            }
        } else if c == '+' {
            result.push(' ');
        } else {
            result.push(c);
        }
    }
    
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_path_sanitization() {
        let handler = StaticFileHandler::new("/var/www");

        // Normal paths should work
        assert_eq!(
            handler.sanitize_path("css/style.css"),
            Some(PathBuf::from("css/style.css"))
        );

        // Parent traversal should be rejected
        assert_eq!(handler.sanitize_path("../etc/passwd"), None);
        assert_eq!(handler.sanitize_path("css/../../etc/passwd"), None);

        // Absolute paths should be rejected
        assert_eq!(handler.sanitize_path("/etc/passwd"), None);
    }

    #[test]
    fn test_url_decode() {
        assert_eq!(url_decode("hello%20world"), "hello world");
        assert_eq!(url_decode("file%2Fname"), "file/name");
    }
}
