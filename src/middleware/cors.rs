//! CORS (Cross-Origin Resource Sharing) Middleware

use super::{RequestMiddleware, MiddlewareFuture, MiddlewareResult};
use crate::http::{Request, Response, ResponseBuilder, StatusCode, Method};

/// CORS configuration
#[derive(Debug, Clone)]
pub struct CorsConfig {
    /// Allowed origins (use "*" for any)
    pub allowed_origins: Vec<String>,
    /// Allowed HTTP methods
    pub allowed_methods: Vec<Method>,
    /// Allowed headers
    pub allowed_headers: Vec<String>,
    /// Headers to expose to the client
    pub exposed_headers: Vec<String>,
    /// Whether to allow credentials
    pub allow_credentials: bool,
    /// Max age for preflight cache (seconds)
    pub max_age: Option<u32>,
}

impl CorsConfig {
    /// Create a new CORS configuration
    pub fn new() -> Self {
        Self {
            allowed_origins: vec!["*".to_string()],
            allowed_methods: vec![Method::GET, Method::POST, Method::PUT, Method::DELETE, Method::OPTIONS],
            allowed_headers: vec!["Content-Type".to_string(), "Authorization".to_string()],
            exposed_headers: Vec::new(),
            allow_credentials: false,
            max_age: Some(86400), // 24 hours
        }
    }

    /// Create a permissive CORS configuration (allows everything)
    pub fn permissive() -> Self {
        Self {
            allowed_origins: vec!["*".to_string()],
            allowed_methods: vec![
                Method::GET, Method::POST, Method::PUT, Method::DELETE,
                Method::PATCH, Method::HEAD, Method::OPTIONS,
            ],
            allowed_headers: vec!["*".to_string()],
            exposed_headers: Vec::new(),
            allow_credentials: false,
            max_age: Some(86400),
        }
    }

    /// Create a restrictive CORS configuration
    pub fn restrictive() -> Self {
        Self {
            allowed_origins: Vec::new(),
            allowed_methods: vec![Method::GET],
            allowed_headers: Vec::new(),
            exposed_headers: Vec::new(),
            allow_credentials: false,
            max_age: None,
        }
    }

    /// Add an allowed origin
    pub fn allow_origin(mut self, origin: impl Into<String>) -> Self {
        self.allowed_origins.push(origin.into());
        self
    }

    /// Add an allowed method
    pub fn allow_method(mut self, method: Method) -> Self {
        self.allowed_methods.push(method);
        self
    }

    /// Add an allowed header
    pub fn allow_header(mut self, header: impl Into<String>) -> Self {
        self.allowed_headers.push(header.into());
        self
    }

    /// Enable credentials
    pub fn with_credentials(mut self) -> Self {
        self.allow_credentials = true;
        // When credentials are enabled, can't use wildcard origin
        if self.allowed_origins.contains(&"*".to_string()) && self.allowed_origins.len() == 1 {
            self.allowed_origins.clear();
        }
        self
    }

    /// Check if an origin is allowed
    fn is_origin_allowed(&self, origin: &str) -> bool {
        self.allowed_origins.contains(&"*".to_string()) ||
        self.allowed_origins.iter().any(|o| o == origin)
    }

    /// Get the Access-Control-Allow-Origin header value
    fn get_allow_origin(&self, request_origin: Option<&str>) -> Option<String> {
        match request_origin {
            Some(origin) if self.is_origin_allowed(origin) => {
                if self.allowed_origins.contains(&"*".to_string()) && !self.allow_credentials {
                    Some("*".to_string())
                } else {
                    Some(origin.to_string())
                }
            }
            _ if self.allowed_origins.contains(&"*".to_string()) && !self.allow_credentials => {
                Some("*".to_string())
            }
            _ => None,
        }
    }
}

impl Default for CorsConfig {
    fn default() -> Self {
        Self::new()
    }
}

/// CORS middleware
pub struct CorsMiddleware {
    config: CorsConfig,
}

impl CorsMiddleware {
    pub fn new(config: CorsConfig) -> Self {
        Self { config }
    }

    /// Build CORS headers for a response
    fn build_cors_headers(&self, request_origin: Option<&str>) -> Vec<(String, String)> {
        let mut headers = Vec::new();

        if let Some(allow_origin) = self.config.get_allow_origin(request_origin) {
            headers.push(("Access-Control-Allow-Origin".to_string(), allow_origin));
        }

        if self.config.allow_credentials {
            headers.push(("Access-Control-Allow-Credentials".to_string(), "true".to_string()));
        }

        if !self.config.exposed_headers.is_empty() {
            headers.push((
                "Access-Control-Expose-Headers".to_string(),
                self.config.exposed_headers.join(", "),
            ));
        }

        // Add Vary header when origin-specific responses are possible
        if !self.config.allowed_origins.contains(&"*".to_string()) || self.config.allow_credentials {
            headers.push(("Vary".to_string(), "Origin".to_string()));
        }

        headers
    }

    /// Handle preflight (OPTIONS) request
    fn handle_preflight(&self, request: &Request) -> Response {
        let request_origin = request.headers.get("origin");
        let mut builder = ResponseBuilder::new(StatusCode::NO_CONTENT);

        // Add basic CORS headers
        for (key, value) in self.build_cors_headers(request_origin) {
            builder = builder.header(key, value);
        }

        // Add preflight-specific headers
        let methods: Vec<&str> = self.config.allowed_methods.iter()
            .map(|m| m.as_str())
            .collect();
        builder = builder.header("Access-Control-Allow-Methods", methods.join(", "));

        if self.config.allowed_headers.contains(&"*".to_string()) {
            // If we allow all headers, echo back the requested headers
            if let Some(requested) = request.headers.get("access-control-request-headers") {
                builder = builder.header("Access-Control-Allow-Headers", requested);
            }
        } else if !self.config.allowed_headers.is_empty() {
            builder = builder.header(
                "Access-Control-Allow-Headers",
                self.config.allowed_headers.join(", "),
            );
        }

        if let Some(max_age) = self.config.max_age {
            builder = builder.header("Access-Control-Max-Age", max_age.to_string());
        }

        builder.build()
    }
}

impl RequestMiddleware for CorsMiddleware {
    fn process(&self, request: Request) -> MiddlewareFuture {
        // Handle preflight requests
        if request.method == Method::OPTIONS && request.headers.contains("access-control-request-method") {
            let response = self.handle_preflight(&request);
            return Box::pin(async move {
                MiddlewareResult::Response(response)
            });
        }

        // For non-preflight requests, add CORS headers to the request context
        // These will be added to the response by the server
        let headers = self.build_cors_headers(request.headers.get("origin"));
        
        // Store CORS headers in request for later use
        // (In a real implementation, you'd want a proper context system)
        let mut modified_request = request;
        for (key, value) in headers {
            // Use a prefix to mark these as CORS headers to add to response
            modified_request.headers.insert(format!("_cors_{}", key), value);
        }

        Box::pin(async move {
            MiddlewareResult::Continue(modified_request)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::Headers;

    fn make_request(method: Method, origin: Option<&str>) -> Request {
        let mut headers = Headers::new();
        headers.insert("Host", "localhost");
        if let Some(o) = origin {
            headers.insert("Origin", o);
        }
        
        Request {
            method,
            path: "/api/test".to_string(),
            query: std::collections::HashMap::new(),
            query_string: None,
            version: crate::http::Version::Http11,
            headers,
            body: Vec::new(),
        }
    }

    #[tokio::test]
    async fn test_cors_allows_request() {
        let cors = CorsMiddleware::new(CorsConfig::permissive());
        let request = make_request(Method::GET, Some("http://example.com"));
        
        match cors.process(request).await {
            MiddlewareResult::Continue(req) => {
                assert!(req.headers.get("_cors_Access-Control-Allow-Origin").is_some());
            }
            MiddlewareResult::Response(_) => panic!("Should continue, not respond"),
        }
    }
}
