#![forbid(unsafe_code)]
//! Content and user data model (wp-includes/meta.php, user.php, class-wp-user.php).
//! Only the paths the fresh installer needs are ported; each entry point
//! documents its scope and unported branches fail explicitly.
pub mod comment_api;
pub mod comment_object;
pub mod comment_query;
pub mod core_widgets;
pub mod customize_manager;
pub mod customize_widgets;
pub mod meta;
pub mod meta_api;
pub mod meta_lazyloader;
pub mod post_api;
pub mod post_attachments;
pub mod post_cache;
pub mod post_read;
pub mod post_type_api;
pub mod post_types;
pub mod registry;
pub mod rest_schema;
pub mod rewrite_state;
pub mod taxonomy_api;
pub mod user;
pub mod user_object;
pub mod user_save;
pub mod widget_class;
pub mod widget_factory;
pub mod widget_runtime;
pub mod widgets_api;
#[path = "wpdb/api.rs"]
pub mod wpdb_api;
#[path = "wpdb/prepare.rs"]
pub mod wpdb_prepare;
#[path = "wpdb/query.rs"]
pub mod wpdb_query;

use std::fmt;
pub use wprs_db::Field;
use wprs_options::OptionError;

#[derive(Debug)]
pub enum ModelError {
    Option(OptionError),
    Database,
    Storage,
    Password,
    Unsupported(&'static str),
    /// A WP_Error the source returns to its caller: code and English message.
    Invalid(&'static str, &'static str),
}
impl fmt::Display for ModelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Option(error) => error.fmt(f),
            Self::Database => f.write_str("Data model database operation failed"),
            Self::Storage => f.write_str("Could not encode stored value"),
            Self::Password => f.write_str("Password hashing failed"),
            Self::Unsupported(part) => write!(f, "Data model behavior is not implemented: {part}"),
            Self::Invalid(code, message) => write!(f, "{message} ({code})"),
        }
    }
}
impl std::error::Error for ModelError {}
impl From<OptionError> for ModelError {
    fn from(error: OptionError) -> Self {
        Self::Option(error)
    }
}
impl<E: fmt::Display> From<wprs_formatting::escaping::EscapeError<E>> for ModelError {
    fn from(error: wprs_formatting::escaping::EscapeError<E>) -> Self {
        match error {
            wprs_formatting::escaping::EscapeError::Unsupported(part) => Self::Unsupported(part),
            wprs_formatting::escaping::EscapeError::Context(_) => Self::Database,
        }
    }
}

/// class-wpdb.php insert/update/get_col over prefixed core tables.
pub trait RowContext {
    fn insert_row(&mut self, table: &str, fields: &[(&str, Field)]) -> Result<u64, ModelError>;
    fn update_rows(
        &mut self,
        table: &str,
        set: &[(&str, Field)],
        conditions: &[(&str, Field)],
    ) -> Result<u64, ModelError>;
    /// wpdb::delete on AND-joined equality conditions; returns the affected rows.
    fn delete_rows(&mut self, table: &str, conditions: &[(&str, Field)])
    -> Result<u64, ModelError>;
    fn select_column(
        &mut self,
        table: &str,
        column: &str,
        conditions: &[(&str, Field)],
        order_by: &str,
    ) -> Result<Vec<Vec<u8>>, ModelError>;
    /// Hook callbacks cannot return errors; they park the first one here and
    /// the calling API returns it once the action finishes.
    fn deferred_error(&mut self) -> &mut Option<ModelError>;
}

pub fn take_deferred<C: RowContext>(ctx: &mut C) -> Result<(), ModelError> {
    match ctx.deferred_error().take() {
        Some(error) => Err(error),
        None => Ok(()),
    }
}
pub(crate) fn defer<C: RowContext>(ctx: &mut C, result: Result<(), ModelError>) {
    if let Err(error) = result {
        ctx.deferred_error().get_or_insert(error);
    }
}
