//! `wp-includes/user.php` cache helpers: `clean_user_cache`,
//! `update_user_caches` and `wp_cache_set_users_last_changed`.

use wprs_hooks::do_action;
use wprs_php::Value;

use crate::{QueryContext, QueryError, Row, cache, wp_query::post_field};

fn field(row: &Row, name: &str) -> Vec<u8> {
    post_field(row, name).unwrap_or_default().to_vec()
}

fn key(bytes: &[u8]) -> Value {
    Value::String(bytes.to_vec())
}

/// `wp_cache_set_users_last_changed()`: `wp_cache_set_last_changed( 'users' )`.
pub fn wp_cache_set_users_last_changed<C: QueryContext>(ctx: &mut C) {
    let before = ctx.cache().get_last_changed(b"users");
    let after = ctx.cache().set_last_changed(b"users");
    do_action(
        ctx,
        "wp_cache_set_last_changed",
        &[
            key(b"users"),
            Value::String(after.to_string().into_bytes()),
            Value::String(before.to_string().into_bytes()),
        ],
    );
}

/// `clean_user_cache( $user )` for a user ID.
pub fn clean_user_cache<C: QueryContext>(ctx: &mut C, user: &Value) -> Result<(), QueryError> {
    let id = user.to_int();
    let Some(row) = cache::get_user(ctx, id)? else {
        return Ok(());
    };
    let nicename = field(&row, "user_nicename");
    let email = field(&row, "user_email");
    {
        let cache = ctx.cache();
        let _ = cache.delete(&key(&nicename), b"userslugs");
        if !email.is_empty() {
            let _ = cache.delete(&key(&email), b"useremail");
        }
        // wp_cache_delete( $user->ID, 'users' ), 'userlogins' and 'user_meta'.
        cache.clean_user_cache(&[id]);
    }
    wp_cache_set_users_last_changed(ctx);
    do_action(ctx, "clean_user_cache", &[Value::Int(id), Value::Int(id)]);
    Ok(())
}

/// `update_user_caches( $user )` for a `users` row.
pub fn update_user_caches<C: QueryContext>(ctx: &mut C, user: &Row) {
    let id = Value::String(field(user, "ID")).to_int();
    let login = field(user, "user_login");
    let nicename = field(user, "user_nicename");
    let email = field(user, "user_email");
    let cache = ctx.cache();
    cache.add_user(id, user.clone(), Some(login));
    let _ = cache.add(&key(&nicename), Value::Int(id), b"userslugs", 0);
    if !email.is_empty() {
        let _ = cache.add(&key(&email), Value::Int(id), b"useremail", 0);
    }
}
