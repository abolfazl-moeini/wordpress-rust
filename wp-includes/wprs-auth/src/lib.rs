#![forbid(unsafe_code)]
//! Single-site roles, password hashing, salts, nonces and auth cookies.
//! Capability resolution (single site) is in `capabilities`; login flows remain unfinished.
pub mod capabilities;
#[path = "pluggable/cookie.rs"]
pub mod cookie;
pub mod error_protection;
pub mod fast_hash;
#[path = "pluggable/auth.rs"]
pub mod pluggable;
pub mod recovery_mode;
#[path = "wp_roles.rs"]
pub mod roles;
#[path = "wp_user_meta_session_tokens.rs"]
pub mod sessions;
pub mod sodium;
