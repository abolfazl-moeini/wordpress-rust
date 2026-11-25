#![forbid(unsafe_code)]
//! Shared HTML API. Byte inputs preserve unrelated malformed UTF-8, as PHP does.
pub mod attributes;
pub mod decoder;
pub mod doctype;
mod named;
pub mod processor;
pub mod qualified;
pub mod tag_processor;
