//! SQL adapters for `wprs_auth::capabilities::CapabilityContext` and the
//! `cap-check` oracle replayer (development test tooling).
//!
//! The `sql_*` helpers implement the context's data reads on a database and
//! connection, so a request context can delegate to them.
use serde_json::json;
use std::sync::Arc;
use wprs_auth::capabilities::{self as caps, CapError, CapPost, CapTerm, MetaKind};
use wprs_php::Value;

fn field<'a>(row: &'a wprs_query::Row, name: &str) -> Option<&'a [u8]> {
    wprs_query::wp_query::post_field(row, name)
}
fn number(bytes: Option<&[u8]>) -> u64 {
    Value::String(bytes.unwrap_or_default().to_vec())
        .to_int()
        .max(0) as u64
}

/// WP_Post::get_instance's `SELECT * FROM posts WHERE ID = %d LIMIT 1`.
pub fn sql_post(
    db: &wprs_db::Database,
    conn: &mut wprs_db::Connection,
    id: u64,
) -> Result<Option<CapPost>, CapError> {
    let prefix = db.prefix();
    let rows = db
        .query_rows(conn, &format!(
            "SELECT ID, post_author, post_status, post_type, post_parent FROM {prefix}posts WHERE ID = {id} LIMIT 1"
        ))
        .map_err(|_| CapError::Database)?;
    Ok(rows.first().map(|row| CapPost {
        id: number(field(row, "ID")),
        post_author: field(row, "post_author").unwrap_or_default().to_vec(),
        post_status: field(row, "post_status").unwrap_or_default().to_vec(),
        post_type: field(row, "post_type").unwrap_or_default().to_vec(),
        post_parent: number(field(row, "post_parent")),
    }))
}

/// WP_Comment::get_instance's row lookup, returning comment_post_ID.
pub fn sql_comment_post_id(
    db: &wprs_db::Database,
    conn: &mut wprs_db::Connection,
    id: i64,
) -> Result<Option<Vec<u8>>, CapError> {
    let prefix = db.prefix();
    let rows = db
        .query_rows(
            conn,
            &format!(
                "SELECT comment_post_ID FROM {prefix}comments WHERE comment_ID = {id} LIMIT 1"
            ),
        )
        .map_err(|_| CapError::Database)?;
    Ok(rows
        .first()
        .map(|row| field(row, "comment_post_ID").unwrap_or_default().to_vec()))
}

/// WP_Term::get_instance's join over every taxonomy of the term ID.
pub fn sql_term_rows(
    db: &wprs_db::Database,
    conn: &mut wprs_db::Connection,
    id: i64,
) -> Result<Vec<CapTerm>, CapError> {
    let prefix = db.prefix();
    let rows = db
        .query_rows(conn, &format!(
            "SELECT t.term_id, tt.taxonomy FROM {prefix}terms AS t INNER JOIN {prefix}term_taxonomy AS tt ON t.term_id = tt.term_id WHERE t.term_id = {id}"
        ))
        .map_err(|_| CapError::Database)?;
    Ok(rows
        .iter()
        .map(|row| CapTerm {
            term_id: number(field(row, "term_id")),
            taxonomy: field(row, "taxonomy").unwrap_or_default().to_vec(),
        })
        .collect())
}

/// WP_User::get_data_by('id') existence.
pub fn sql_user_exists(
    db: &wprs_db::Database,
    conn: &mut wprs_db::Connection,
    id: u64,
) -> Result<bool, CapError> {
    let prefix = db.prefix();
    let rows = db
        .query_column(
            conn,
            &format!("SELECT ID FROM {prefix}users WHERE ID = {id} LIMIT 1"),
        )
        .map_err(|_| CapError::Database)?;
    Ok(!rows.is_empty())
}

/// update_meta_cache order: the first row by meta ID, decoded from storage.
pub fn sql_meta(
    db: &wprs_db::Database,
    conn: &mut wprs_db::Connection,
    kind: MetaKind,
    object_id: u64,
    key: &[u8],
) -> Result<Option<Value>, CapError> {
    let prefix = db.prefix();
    let (table, column, id) = match kind {
        MetaKind::Post => ("postmeta", "post_id", "meta_id"),
        MetaKind::User => ("usermeta", "user_id", "umeta_id"),
    };
    let key = String::from_utf8(wprs_db::esc_sql(key))
        .map_err(|_| CapError::Unsupported("non-UTF-8 meta keys"))?;
    let rows = db
        .query_rows(conn, &format!(
            "SELECT meta_value FROM {prefix}{table} WHERE {column} = {object_id} AND meta_key = '{key}' ORDER BY {id} ASC LIMIT 1"
        ))
        .map_err(|_| CapError::Database)?;
    Ok(rows.first().map(|row| match row.first() {
        Some((_, Some(stored))) => wprs_php::decode_stored(stored),
        _ => Value::Null,
    }))
}

/// Context for the cap-check replayer: database reads, options, roles, hooks.
pub struct CapCtx {
    pub hooks: wprs_hooks::Hooks<Self>,
    pub cache: wprs_cache::ObjectCache,
    pub roles: wprs_auth::roles::RoleState,
    pub caps: caps::CapState,
    pub database: Arc<wprs_db::Database>,
    pub connection: wprs_db::Connection,
    pub current_user: u64,
}
impl wprs_hooks::HookContext for CapCtx {
    fn hooks(&mut self) -> &mut wprs_hooks::Hooks<Self> {
        &mut self.hooks
    }
}
impl wprs_options::OptionsContext for CapCtx {
    fn cache(&mut self) -> &mut wprs_cache::ObjectCache {
        &mut self.cache
    }
    fn option_flags(&self) -> wprs_options::Flags {
        wprs_options::Flags::default()
    }
    fn option_rows(
        &mut self,
        autoload: Option<&[Vec<u8>]>,
    ) -> Result<wprs_options::Rows, wprs_options::OptionError> {
        self.database
            .option_rows(&mut self.connection, autoload)
            .map_err(|_| wprs_options::OptionError::Database)
    }
    fn option_rows_named(
        &mut self,
        names: &[Vec<u8>],
    ) -> Result<wprs_options::Rows, wprs_options::OptionError> {
        self.database
            .option_rows_named(&mut self.connection, names)
            .map_err(|_| wprs_options::OptionError::Database)
    }
    fn option_value(&mut self, name: &[u8]) -> Result<Option<Vec<u8>>, wprs_options::OptionError> {
        self.database
            .option_value(&mut self.connection, name)
            .map_err(|_| wprs_options::OptionError::Database)
    }
}
impl wprs_auth::roles::RoleContext for CapCtx {
    fn role_state(&mut self) -> &mut wprs_auth::roles::RoleState {
        &mut self.roles
    }
    fn role_key(&self) -> String {
        format!("{}user_roles", self.database.prefix())
    }
}
impl caps::CapabilityContext for CapCtx {
    fn cap_state(&mut self) -> &mut caps::CapState {
        &mut self.caps
    }
    /// The reference wp-config defines none of these constants.
    fn cap_constants(&self) -> caps::CapConstants {
        caps::CapConstants::default()
    }
    fn current_user_id(&self) -> u64 {
        self.current_user
    }
    fn cap_key(&self) -> String {
        format!("{}capabilities", self.database.prefix())
    }
    fn cap_post(&mut self, id: u64) -> Result<Option<CapPost>, CapError> {
        sql_post(&self.database, &mut self.connection, id)
    }
    fn cap_comment_post_id(&mut self, id: i64) -> Result<Option<Vec<u8>>, CapError> {
        sql_comment_post_id(&self.database, &mut self.connection, id)
    }
    fn cap_term_rows(&mut self, id: i64) -> Result<Vec<CapTerm>, CapError> {
        sql_term_rows(&self.database, &mut self.connection, id)
    }
    fn cap_user_exists(&mut self, id: u64) -> Result<bool, CapError> {
        sql_user_exists(&self.database, &mut self.connection, id)
    }
    fn cap_meta(
        &mut self,
        kind: MetaKind,
        object_id: u64,
        key: &[u8],
    ) -> Result<Option<Value>, CapError> {
        sql_meta(&self.database, &mut self.connection, kind, object_id, key)
    }
}

/// JSON transport for arguments: `{"__object": {...}}` is a plain object.
fn argument(value: &serde_json::Value) -> Value {
    match value {
        serde_json::Value::Object(map) if map.contains_key("__object") => {
            let mut properties = wprs_php::PhpArray::new();
            if let Some(serde_json::Value::Object(props)) = map.get("__object") {
                for (k, v) in props {
                    properties.insert(
                        wprs_php::Key::from_bytes(k.as_bytes().to_vec()),
                        argument(v),
                    );
                }
            }
            Value::Object {
                class: "stdClass".into(),
                properties,
            }
        }
        other => Value::from_json(other.clone()),
    }
}

fn registry() -> serde_json::Value {
    let mut types = serde_json::Map::new();
    for post_type in caps::POST_TYPES {
        let cap: serde_json::Map<String, serde_json::Value> = post_type
            .cap
            .iter()
            .map(|(k, v)| ((*k).to_string(), json!(v)))
            .collect();
        types.insert(
            post_type.name.into(),
            json!({"map_meta_cap": post_type.map_meta_cap, "cap": cap}),
        );
    }
    let mut taxonomies = serde_json::Map::new();
    for (name, [manage, edit, delete, assign]) in caps::TAXONOMIES {
        taxonomies.insert(
            (*name).into(),
            json!({"manage_terms": manage, "edit_terms": edit, "delete_terms": delete, "assign_terms": assign}),
        );
    }
    json!({"post_types": types, "taxonomies": taxonomies})
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// One replayed request; state persists across requests as in the PHP run.
fn replay(ctx: &mut CapCtx, request: &serde_json::Value) -> Result<serde_json::Value, CapError> {
    ctx.current_user = request["current"].as_u64().unwrap_or(0);
    let user = request["user"].as_i64().unwrap_or(0);
    let cap = request["cap"].as_str().unwrap_or_default().as_bytes();
    let args: Vec<Value> = request["args"]
        .as_array()
        .map(|args| args.iter().map(argument).collect())
        .unwrap_or_default();
    Ok(match request["op"].as_str().unwrap_or_default() {
        "check" => {
            let mapped = caps::map_meta_cap(ctx, cap, user, &args)?;
            let can = caps::user_can(ctx, user, cap, &args)?;
            let current_can = caps::current_user_can(ctx, cap, &args)?;
            json!({"caps": mapped.iter().map(|c| text(c)).collect::<Vec<_>>(), "can": can, "current_can": current_can})
        }
        "super" => json!(caps::is_super_admin(ctx, user)?),
        "author" => {
            let post = args.first().cloned().unwrap_or(Value::Null);
            json!(caps::author_can(ctx, &post, cap, &args)?)
        }
        "registry" => registry(),
        _ => json!({"error": "unknown op"}),
    })
}

pub fn run(config: &crate::config::Config) -> Result<(), Box<dyn std::error::Error>> {
    use std::io::{BufRead, Write};
    let database = Arc::new(wprs_db::Database::connect(&config.database)?);
    let mut registry = wprs_hooks::Registry::default();
    wprs_options::register_autoload_filter(&mut registry);
    caps::register_defaults(&mut registry, database.prefix());
    let mut ctx = CapCtx {
        hooks: wprs_hooks::Hooks::new(Arc::new(registry)),
        cache: wprs_cache::ObjectCache::default(),
        roles: Default::default(),
        caps: Default::default(),
        connection: database.connection()?,
        database,
        current_user: 0,
    };
    let mut stdout = std::io::BufWriter::new(std::io::stdout().lock());
    for line in std::io::stdin().lock().lines() {
        let request: serde_json::Value = serde_json::from_str(&line?)?;
        let output =
            replay(&mut ctx, &request).unwrap_or_else(|error| json!({"error": error.to_string()}));
        writeln!(stdout, "{output}")?;
    }
    Ok(())
}
