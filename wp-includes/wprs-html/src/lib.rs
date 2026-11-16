#![forbid(unsafe_code)]
//! Shared HTML API. Byte inputs preserve unrelated malformed UTF-8, as PHP does.
pub mod attributes;
pub mod decoder;
mod named;
pub mod tag_processor;
