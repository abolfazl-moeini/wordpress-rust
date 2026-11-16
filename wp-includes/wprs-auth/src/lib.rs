#![forbid(unsafe_code)]
//! Single-site roles, password hashing, salts, nonces and auth cookies.
//! Capability resolution and login flows are separate, unfinished parts.
pub mod cookie;
pub mod pluggable;
pub mod roles;
