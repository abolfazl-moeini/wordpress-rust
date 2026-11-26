#![forbid(unsafe_code)]
//! Single-site roles, password hashing, salts, nonces and auth cookies.
//! Capability resolution (single site) is in `capabilities`; login flows remain unfinished.
pub mod capabilities;
pub mod cookie;
pub mod fast_hash;
pub mod pluggable;
pub mod roles;
pub mod sessions;
pub mod sodium;
