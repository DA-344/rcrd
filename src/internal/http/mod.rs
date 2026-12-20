//! REST API client (`http` feature).
//!
//! [`Http`] performs requests with per-route and global rate limiting. The
//! `endpoints` submodules add one method per documented route plus the request
//! payload types those routes take.

mod client;
pub mod endpoints;
pub mod entities;
pub mod ratelimit;
pub mod route;

pub use client::Http;
pub use endpoints::*;
pub use ratelimit::{
    InMemoryRateLimiter, NoRateLimiter, RateLimitConfig, RateLimitFuture, RateLimitRequest,
    RateLimitResponse, RateLimiter,
};
pub use route::{Body, FileField, FileUpload, Method, Request};
