#![forbid(unsafe_code)]
//! Content filters used by feeds and the RSS2 feed (wp-includes/feed.php,
//! feed-rss2.php, post-template.php content/excerpt/title paths). Only the
//! anonymous, plain-permalink single-site paths are ported; unported
//! branches raise [`FeedError::Unsupported`].
pub mod content;
pub mod rss2;

use std::fmt;
use wprs_query::Row;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FeedError {
    Unsupported(String),
    Database,
}
impl fmt::Display for FeedError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported(part) => write!(f, "Feed behavior is not implemented: {part}"),
            Self::Database => f.write_str("Feed database operation failed"),
        }
    }
}
impl std::error::Error for FeedError {}
pub(crate) fn unsupported<T>(part: impl Into<String>) -> Result<T, FeedError> {
    Err(FeedError::Unsupported(part.into()))
}
impl From<wprs_php::pcre::PcreError> for FeedError {
    fn from(error: wprs_php::pcre::PcreError) -> Self {
        Self::Unsupported(error.to_string())
    }
}
impl From<wprs_query::QueryError> for FeedError {
    fn from(error: wprs_query::QueryError) -> Self {
        match error {
            wprs_query::QueryError::Database => Self::Database,
            other => Self::Unsupported(other.to_string()),
        }
    }
}
impl From<wprs_options::OptionError> for FeedError {
    fn from(error: wprs_options::OptionError) -> Self {
        Self::Unsupported(error.to_string())
    }
}
impl From<wprs_blocks::render::RenderError> for FeedError {
    fn from(error: wprs_blocks::render::RenderError) -> Self {
        Self::Unsupported(error.to_string())
    }
}

/// Request-owned loop state: `global $post` and hook-callback failures.
#[derive(Debug, Default)]
pub struct FeedState {
    pub post: Option<Row>,
    pub error: Option<FeedError>,
}

pub trait FeedContext:
    wprs_query::QueryContext
    + wprs_formatting::smilies::SmiliesContext
    + wprs_blocks::render::RenderContext
{
    fn feed_state(&mut self) -> &mut FeedState;
    /// `$_SERVER['REQUEST_URI']`.
    fn request_uri(&self) -> Vec<u8>;
    /// wp_is_block_theme() for the active theme.
    fn is_block_theme(&self) -> bool;
    /// get_bloginfo('version').
    fn version(&self) -> &'static str;
}
