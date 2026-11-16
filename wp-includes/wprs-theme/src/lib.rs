#![forbid(unsafe_code)]
//! Block-theme template resolution (template.php, block-template.php and
//! block-template-utils.php). Bundled HTML is compiled into the Rust product;
//! no PHP files are loaded. Canvas output remains explicitly unsupported.
mod canonical;
mod files;
pub mod template;

use std::fmt;
use wprs_feeds::{FeedContext, Response};
use wprs_query::wp_query::WpQuery;

#[derive(Debug)]
pub enum ThemeError {
    Unsupported(String),
    Query(wprs_query::QueryError),
    Option(wprs_options::OptionError),
}
impl fmt::Display for ThemeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported(part) => write!(f, "Theme rendering is not implemented: {part}"),
            Self::Query(error) => error.fmt(f),
            Self::Option(error) => error.fmt(f),
        }
    }
}
impl std::error::Error for ThemeError {}
impl From<wprs_feeds::FeedError> for ThemeError {
    fn from(value: wprs_feeds::FeedError) -> Self {
        Self::Unsupported(value.to_string())
    }
}
impl From<wprs_query::QueryError> for ThemeError {
    fn from(value: wprs_query::QueryError) -> Self {
        Self::Query(value)
    }
}
impl From<wprs_options::OptionError> for ThemeError {
    fn from(value: wprs_options::OptionError) -> Self {
        Self::Option(value)
    }
}

pub fn serve<C: FeedContext>(ctx: &mut C, main: &WpQuery) -> Result<Response, ThemeError> {
    if let Some(response) = canonical::recover_numeric(ctx, main)? {
        return Ok(response);
    }
    let resolved = template::select(ctx, main)?;
    Err(ThemeError::Unsupported(format!(
        "block template canvas for {}",
        resolved.id
    )))
}
