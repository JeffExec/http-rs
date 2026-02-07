//! HTTP Router with Path Matching
//!
//! Supports static routes, path parameters, and wildcards.

use crate::http::{Method, Request, Response, ResponseBuilder, StatusCode};
use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

/// Type alias for async handler functions
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Handler function type
pub type Handler = Arc<dyn Fn(Request, RouteParams) -> BoxFuture<'static, Response> + Send + Sync>;

/// Parameters extracted from the route path
#[derive(Debug, Clone, Default)]
pub struct RouteParams {
    params: HashMap<String, String>,
}

impl RouteParams {
    pub fn new() -> Self {
        Self { params: HashMap::new() }
    }

    pub fn insert(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.params.insert(key.into(), value.into());
    }

    /// Get a route parameter by name
    pub fn get(&self, key: &str) -> Option<&str> {
        self.params.get(key).map(|s| s.as_str())
    }

    /// Get a route parameter, returning 404 if missing
    pub fn require(&self, key: &str) -> Result<&str, Response> {
        self.get(key).ok_or_else(|| {
            ResponseBuilder::new(StatusCode::NOT_FOUND)
                .text(format!("Missing parameter: {}", key))
                .build()
        })
    }
}

/// Route definition
struct Route {
    pattern: RoutePattern,
    handler: Handler,
}

/// Parsed route pattern for efficient matching
#[derive(Debug, Clone)]
struct RoutePattern {
    segments: Vec<PatternSegment>,
    original: String,
}

#[derive(Debug, Clone)]
enum PatternSegment {
    /// Static segment that must match exactly
    Static(String),
    /// Parameter segment like :id
    Param(String),
    /// Wildcard that matches everything remaining
    Wildcard,
}

impl RoutePattern {
    fn parse(pattern: &str) -> Self {
        let segments = pattern
            .trim_matches('/')
            .split('/')
            .filter(|s| !s.is_empty())
            .map(|s| {
                if s.starts_with(':') {
                    PatternSegment::Param(s[1..].to_string())
                } else if s == "*" || s == "**" {
                    PatternSegment::Wildcard
                } else {
                    PatternSegment::Static(s.to_string())
                }
            })
            .collect();

        Self {
            segments,
            original: pattern.to_string(),
        }
    }

    /// Try to match a path against this pattern, extracting parameters
    fn match_path(&self, path: &str) -> Option<RouteParams> {
        let path_segments: Vec<&str> = path
            .trim_matches('/')
            .split('/')
            .filter(|s| !s.is_empty())
            .collect();

        let mut params = RouteParams::new();
        let mut path_idx = 0;

        for (pattern_idx, segment) in self.segments.iter().enumerate() {
            match segment {
                PatternSegment::Static(s) => {
                    if path_idx >= path_segments.len() || path_segments[path_idx] != s {
                        return None;
                    }
                    path_idx += 1;
                }
                PatternSegment::Param(name) => {
                    if path_idx >= path_segments.len() {
                        return None;
                    }
                    params.insert(name.clone(), path_segments[path_idx].to_string());
                    path_idx += 1;
                }
                PatternSegment::Wildcard => {
                    // Wildcard matches everything remaining
                    let remaining: Vec<&str> = path_segments[path_idx..].to_vec();
                    params.insert("*", remaining.join("/"));
                    return Some(params);
                }
            }

            // Check if this is the last pattern segment
            if pattern_idx == self.segments.len() - 1 {
                // If we haven't consumed all path segments, no match
                // (unless the last segment was a wildcard, handled above)
                if path_idx != path_segments.len() {
                    return None;
                }
            }
        }

        // Handle empty pattern matching root
        if self.segments.is_empty() && path_segments.is_empty() {
            return Some(params);
        }

        // If pattern is empty but path isn't, no match
        if self.segments.is_empty() && !path_segments.is_empty() {
            return None;
        }

        Some(params)
    }
}

/// HTTP Router
pub struct Router {
    routes: HashMap<Method, Vec<Route>>,
    not_found_handler: Option<Handler>,
}

impl Router {
    pub fn new() -> Self {
        Self {
            routes: HashMap::new(),
            not_found_handler: None,
        }
    }

    /// Register a route with a handler
    pub fn route<F, Fut>(mut self, method: Method, pattern: &str, handler: F) -> Self
    where
        F: Fn(Request, RouteParams) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Response> + Send + 'static,
    {
        let route = Route {
            pattern: RoutePattern::parse(pattern),
            handler: Arc::new(move |req, params| Box::pin(handler(req, params))),
        };

        self.routes.entry(method).or_default().push(route);
        self
    }

    /// GET route
    pub fn get<F, Fut>(self, pattern: &str, handler: F) -> Self
    where
        F: Fn(Request, RouteParams) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Response> + Send + 'static,
    {
        self.route(Method::GET, pattern, handler)
    }

    /// POST route
    pub fn post<F, Fut>(self, pattern: &str, handler: F) -> Self
    where
        F: Fn(Request, RouteParams) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Response> + Send + 'static,
    {
        self.route(Method::POST, pattern, handler)
    }

    /// PUT route
    pub fn put<F, Fut>(self, pattern: &str, handler: F) -> Self
    where
        F: Fn(Request, RouteParams) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Response> + Send + 'static,
    {
        self.route(Method::PUT, pattern, handler)
    }

    /// DELETE route
    pub fn delete<F, Fut>(self, pattern: &str, handler: F) -> Self
    where
        F: Fn(Request, RouteParams) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Response> + Send + 'static,
    {
        self.route(Method::DELETE, pattern, handler)
    }

    /// PATCH route
    pub fn patch<F, Fut>(self, pattern: &str, handler: F) -> Self
    where
        F: Fn(Request, RouteParams) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Response> + Send + 'static,
    {
        self.route(Method::PATCH, pattern, handler)
    }

    /// Set custom 404 handler
    pub fn not_found<F, Fut>(mut self, handler: F) -> Self
    where
        F: Fn(Request, RouteParams) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Response> + Send + 'static,
    {
        self.not_found_handler = Some(Arc::new(move |req, params| Box::pin(handler(req, params))));
        self
    }

    /// Match a request and return the handler with extracted params
    pub fn match_route(&self, request: &Request) -> (Handler, RouteParams) {
        // Try to find a matching route for this method
        if let Some(routes) = self.routes.get(&request.method) {
            for route in routes {
                if let Some(params) = route.pattern.match_path(&request.path) {
                    return (route.handler.clone(), params);
                }
            }
        }

        // No match - return 404 handler
        if let Some(handler) = &self.not_found_handler {
            (handler.clone(), RouteParams::new())
        } else {
            // Default 404 handler
            let handler: Handler = Arc::new(|_req, _params| {
                Box::pin(async {
                    ResponseBuilder::new(StatusCode::NOT_FOUND)
                        .text("404 Not Found")
                        .build()
                })
            });
            (handler, RouteParams::new())
        }
    }

    /// Handle OPTIONS requests for CORS preflight
    pub fn options_handler(&self, path: &str) -> Option<Vec<Method>> {
        let mut methods = Vec::new();
        
        for (method, routes) in &self.routes {
            for route in routes {
                if route.pattern.match_path(path).is_some() {
                    methods.push(*method);
                    break;
                }
            }
        }

        if methods.is_empty() {
            None
        } else {
            methods.push(Method::OPTIONS);
            Some(methods)
        }
    }
}

impl Default for Router {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_static_route_match() {
        let pattern = RoutePattern::parse("/api/users");
        
        assert!(pattern.match_path("/api/users").is_some());
        assert!(pattern.match_path("/api/users/").is_some());
        assert!(pattern.match_path("/api/posts").is_none());
        assert!(pattern.match_path("/api/users/123").is_none());
    }

    #[test]
    fn test_param_route_match() {
        let pattern = RoutePattern::parse("/api/users/:id");
        
        let params = pattern.match_path("/api/users/123").unwrap();
        assert_eq!(params.get("id"), Some("123"));
        
        let params = pattern.match_path("/api/users/abc").unwrap();
        assert_eq!(params.get("id"), Some("abc"));
        
        assert!(pattern.match_path("/api/users").is_none());
        assert!(pattern.match_path("/api/users/123/posts").is_none());
    }

    #[test]
    fn test_multiple_params() {
        let pattern = RoutePattern::parse("/api/:resource/:id");
        
        let params = pattern.match_path("/api/users/123").unwrap();
        assert_eq!(params.get("resource"), Some("users"));
        assert_eq!(params.get("id"), Some("123"));
    }

    #[test]
    fn test_wildcard_match() {
        let pattern = RoutePattern::parse("/static/*");
        
        let params = pattern.match_path("/static/css/main.css").unwrap();
        assert_eq!(params.get("*"), Some("css/main.css"));
        
        let params = pattern.match_path("/static/").unwrap();
        assert_eq!(params.get("*"), Some(""));
    }

    #[test]
    fn test_root_match() {
        let pattern = RoutePattern::parse("/");
        
        assert!(pattern.match_path("/").is_some());
        assert!(pattern.match_path("").is_some());
        assert!(pattern.match_path("/api").is_none());
    }
}
