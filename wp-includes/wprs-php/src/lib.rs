#![forbid(unsafe_code)]

pub mod functions;
pub mod value;

pub use functions::{absint, wp_validate_boolean};
pub use value::{Key, PhpArray, Value};
