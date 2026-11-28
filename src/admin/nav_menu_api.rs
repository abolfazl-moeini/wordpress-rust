//! Ports of `wp-includes/nav-menu.php`: navigation menu CRUD, lookup,
//! item cache priming, auto-add pages, changeset cleanup, parent reset,
//! and nav-menu hooks.

use crate::Ctx;
use crate::theme_functions::{get_theme_mod, set_theme_mod};
use wprs_php::{Key, PhpArray, Value};
use wprs_query::QueryContext as _;

fn key(s: &str) -> Key {
    Key::from_bytes(s.as_bytes().to_vec())
}

fn sval(s: &str) -> Value {
    Value::String(s.as_bytes().to_vec())
}

fn lossy(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

fn sql_quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('\'');
    for ch in s.chars() {
        match ch {
            '\'' => out.push_str("\\'"),
            '\\' => out.push_str("\\\\"),
            '\0' => out.push_str("\\0"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ => out.push(ch),
        }
    }
    out.push('\'');
    out
}

fn wp_error(code: &str, message: &str) -> Value {
    let mut msgs = PhpArray::new();
    msgs.insert(Key::Int(0), sval(message));
    let mut errors = PhpArray::new();
    errors.insert(key(code), Value::Array(msgs));
    let mut props = PhpArray::new();
    props.insert(key("errors"), Value::Array(errors));
    props.insert(key("error_data"), Value::Array(PhpArray::new()));
    props.insert(key("additional_data"), Value::Array(PhpArray::new()));
    Value::Object {
        class: "WP_Error".to_string(),
        properties: props,
    }
}

fn term_row_to_value(row: &wprs_query::Row) -> Value {
    let field = |name: &str| -> Vec<u8> { wprs_feeds::content::field(row, name) };
    let parse_i64 = |name: &str| -> i64 {
        String::from_utf8_lossy(&field(name))
            .parse::<i64>()
            .unwrap_or(0)
    };
    let mut props = PhpArray::new();
    props.insert(key("term_id"), Value::Int(parse_i64("term_id")));
    props.insert(key("name"), Value::String(field("name")));
    props.insert(key("slug"), Value::String(field("slug")));
    props.insert(key("term_group"), Value::Int(parse_i64("term_group")));
    props.insert(
        key("term_taxonomy_id"),
        Value::Int(parse_i64("term_taxonomy_id")),
    );
    props.insert(key("taxonomy"), Value::String(field("taxonomy")));
    props.insert(key("description"), Value::String(field("description")));
    props.insert(key("parent"), Value::Int(parse_i64("parent")));
    props.insert(key("count"), Value::Int(parse_i64("count")));
    props.insert(key("filter"), sval("raw"));
    Value::Object {
        class: "WP_Term".to_string(),
        properties: props,
    }
}

fn term_prop_str(v: &Value, prop: &str) -> Option<String> {
    match v {
        Value::Object { properties, .. } => properties
            .get(&key(prop))
            .map(|x| lossy(&x.to_string_bytes())),
        Value::Array(a) => a.get(&key(prop)).map(|x| lossy(&x.to_string_bytes())),
        _ => None,
    }
}

fn term_prop_i64(v: &Value, prop: &str) -> i64 {
    match v {
        Value::Object { properties, .. } => properties.get(&key(prop)).map_or(0, Value::to_int),
        Value::Array(a) => a.get(&key(prop)).map_or(0, Value::to_int),
        _ => 0,
    }
}

/// `wp-includes/nav-menu.php::wp_get_nav_menu_object( $menu )`.
///
/// Dispatches `wp_get_nav_menu_object`.
pub(crate) fn wp_get_nav_menu_object(ctx: &mut Ctx, menu: &Value) -> Result<Value, String> {
    let mut menu_obj = Value::Bool(false);

    if matches!(menu, Value::Object { .. }) {
        menu_obj = menu.clone();
    } else if menu.to_bool() {
        let p = ctx.table_prefix();
        let id = menu.to_int();
        let mut found = None;
        if id > 0 {
            let rows = ctx
                .query_rows(&format!(
                    "SELECT t.term_id, t.name, t.slug, t.term_group, tt.term_taxonomy_id, tt.taxonomy, tt.description, tt.parent, tt.count \
                     FROM {p}terms AS t INNER JOIN {p}term_taxonomy AS tt ON t.term_id = tt.term_id \
                     WHERE tt.taxonomy = 'nav_menu' AND t.term_id = {id} LIMIT 1"
                ))
                .map_err(|e| e.to_string())?;
            if let Some(row) = rows.first() {
                found = Some(term_row_to_value(row));
            }
        }
        if found.is_none() {
            let s = lossy(&menu.to_string_bytes());
            let qs = sql_quote(&s);
            let rows = ctx
                .query_rows(&format!(
                    "SELECT t.term_id, t.name, t.slug, t.term_group, tt.term_taxonomy_id, tt.taxonomy, tt.description, tt.parent, tt.count \
                     FROM {p}terms AS t INNER JOIN {p}term_taxonomy AS tt ON t.term_id = tt.term_id \
                     WHERE tt.taxonomy = 'nav_menu' AND t.slug = {qs} LIMIT 1"
                ))
                .map_err(|e| e.to_string())?;
            if let Some(row) = rows.first() {
                found = Some(term_row_to_value(row));
            }
        }
        if found.is_none() {
            let s = lossy(&menu.to_string_bytes());
            let qs = sql_quote(&s);
            let rows = ctx
                .query_rows(&format!(
                    "SELECT t.term_id, t.name, t.slug, t.term_group, tt.term_taxonomy_id, tt.taxonomy, tt.description, tt.parent, tt.count \
                     FROM {p}terms AS t INNER JOIN {p}term_taxonomy AS tt ON t.term_id = tt.term_id \
                     WHERE tt.taxonomy = 'nav_menu' AND t.name = {qs} LIMIT 1"
                ))
                .map_err(|e| e.to_string())?;
            if let Some(row) = rows.first() {
                found = Some(term_row_to_value(row));
            }
        }
        if let Some(t) = found {
            menu_obj = t;
        }
    }

    Ok(wprs_hooks::apply_filters(
        ctx,
        "wp_get_nav_menu_object",
        menu_obj,
        std::slice::from_ref(menu),
    ))
}

/// `wp-includes/nav-menu.php::is_nav_menu( $menu )`.
pub(crate) fn is_nav_menu(ctx: &mut Ctx, menu: &Value) -> Result<bool, String> {
    if !menu.to_bool() {
        return Ok(false);
    }
    let menu_obj = wp_get_nav_menu_object(ctx, menu)?;
    if !menu_obj.to_bool() {
        return Ok(false);
    }
    if matches!(&menu_obj, Value::Object { class, .. } if class == "WP_Error") {
        return Ok(false);
    }
    Ok(term_prop_str(&menu_obj, "taxonomy").as_deref() == Some("nav_menu"))
}

/// `wp-includes/nav-menu.php::is_nav_menu_item( $menu_item_id = 0 )`.
pub(crate) fn is_nav_menu_item(ctx: &mut Ctx, menu_item_id: &Value) -> Result<bool, String> {
    if matches!(menu_item_id, Value::Object { class, .. } if class == "WP_Error") {
        return Ok(false);
    }
    let id = menu_item_id.to_int();
    if id <= 0 {
        return Ok(false);
    }
    let p = ctx.table_prefix();
    let rows = ctx
        .query_column(&format!(
            "SELECT post_type FROM {p}posts WHERE ID = {id} LIMIT 1"
        ))
        .map_err(|e| e.to_string())?;
    Ok(rows.first().map(Vec::as_slice) == Some(b"nav_menu_item"))
}

/// `wp-includes/nav-menu.php::wp_get_nav_menu_name( $location )`.
///
/// Dispatches `wp_get_nav_menu_name`.
pub(crate) fn wp_get_nav_menu_name(ctx: &mut Ctx, location: &str) -> Result<String, String> {
    let mut menu_name = String::new();
    let locations = get_theme_mod(ctx, "nav_menu_locations", Value::Bool(false))?;
    if let Value::Array(locs) = locations
        && let Some(loc_id) = locs.get(&key(location))
    {
        let menu = wp_get_nav_menu_object(ctx, loc_id)?;
        if let Some(name) = term_prop_str(&menu, "name")
            && !name.is_empty()
        {
            menu_name = name;
        }
    }
    let filtered = wprs_hooks::apply_filters(
        ctx,
        "wp_get_nav_menu_name",
        sval(&menu_name),
        &[sval(location)],
    );
    Ok(lossy(&filtered.to_string_bytes()))
}

/// `wp-includes/nav-menu.php::wp_get_nav_menus( $args = array() )`.
///
/// Dispatches `wp_get_nav_menus`.
pub(crate) fn wp_get_nav_menus(ctx: &mut Ctx, args: &PhpArray) -> Result<Value, String> {
    let p = ctx.table_prefix();
    let rows = ctx
        .query_rows(&format!(
            "SELECT t.term_id, t.name, t.slug, t.term_group, tt.term_taxonomy_id, tt.taxonomy, tt.description, tt.parent, tt.count \
             FROM {p}terms AS t INNER JOIN {p}term_taxonomy AS tt ON t.term_id = tt.term_id \
             WHERE tt.taxonomy = 'nav_menu' ORDER BY t.name ASC"
        ))
        .map_err(|e| e.to_string())?;
    let mut list = PhpArray::new();
    for (i, row) in rows.iter().enumerate() {
        list.insert(Key::Int(i as i64), term_row_to_value(row));
    }
    let mut parsed_args = PhpArray::new();
    parsed_args.insert(key("taxonomy"), sval("nav_menu"));
    parsed_args.insert(key("hide_empty"), Value::Bool(false));
    parsed_args.insert(key("orderby"), sval("name"));
    for (k, v) in args.iter() {
        parsed_args.insert(k.clone(), v.clone());
    }
    Ok(wprs_hooks::apply_filters(
        ctx,
        "wp_get_nav_menus",
        Value::Array(list),
        &[Value::Array(parsed_args)],
    ))
}

/// `wp-includes/nav-menu.php::wp_create_nav_menu( $menu_name )` &
/// `wp_update_nav_menu_object( $menu_id = 0, $menu_data = array() )`.
///
/// Dispatches `wp_create_nav_menu` on creation and `wp_update_nav_menu` on update.
pub(crate) fn wp_update_nav_menu_object(
    ctx: &mut Ctx,
    menu_id: i64,
    menu_data: &PhpArray,
) -> Result<Value, String> {
    let existing = wp_get_nav_menu_object(ctx, &Value::Int(menu_id))?;
    let menu_name = menu_data
        .get(&key("menu-name"))
        .map(|v| lossy(&v.to_string_bytes()))
        .unwrap_or_default();
    let description = menu_data
        .get(&key("description"))
        .map(|v| lossy(&v.to_string_bytes()))
        .unwrap_or_default();
    let parent = menu_data.get(&key("parent")).map_or(0, Value::to_int);

    let p = ctx.table_prefix();
    let qname = sql_quote(&menu_name);
    let conflict_rows = ctx
        .query_column(&format!(
            "SELECT t.term_id FROM {p}terms AS t INNER JOIN {p}term_taxonomy AS tt ON t.term_id = tt.term_id \
             WHERE tt.taxonomy = 'nav_menu' AND t.name = {qname} LIMIT 1"
        ))
        .map_err(|e| e.to_string())?;
    if let Some(cid_bytes) = conflict_rows.first() {
        let cid = lossy(cid_bytes).parse::<i64>().unwrap_or(0);
        if cid != menu_id {
            let escaped = lossy(&crate::login::esc_html(ctx, menu_name.as_bytes())?);
            return Ok(wp_error(
                "menu_exists",
                &format!(
                    "The menu name <strong>{escaped}</strong> conflicts with another menu name. Please try another."
                ),
            ));
        }
    }

    if !existing.to_bool() {
        let slug = lossy(
            &wprs_formatting::slug::sanitize_title_with_dashes::<String>(
                menu_name.as_bytes(),
                true,
            )
            .map_err(|e| format!("{e:?}"))?,
        );
        let term_id = ctx
            .query_insert_row(
                "terms",
                &[
                    ("name", wprs_db::Field::text(menu_name.as_bytes())),
                    ("slug", wprs_db::Field::text(slug.as_bytes())),
                    ("term_group", wprs_db::Field::Int(0)),
                ],
            )
            .map_err(|e| e.to_string())? as i64;
        ctx.query_insert_row(
            "term_taxonomy",
            &[
                ("term_id", wprs_db::Field::Int(term_id)),
                ("taxonomy", wprs_db::Field::text(b"nav_menu")),
                ("description", wprs_db::Field::text(description.as_bytes())),
                ("parent", wprs_db::Field::Int(parent)),
                ("count", wprs_db::Field::Int(0)),
            ],
        )
        .map_err(|e| e.to_string())?;

        wprs_hooks::do_action(
            ctx,
            "wp_create_nav_menu",
            &[Value::Int(term_id), Value::Array(menu_data.clone())],
        );
        return Ok(Value::Int(term_id));
    }

    let real_id = term_prop_i64(&existing, "term_id");
    if real_id <= 0 {
        return Ok(Value::Int(0));
    }
    let qdesc = sql_quote(&description);
    ctx.query_rows(&format!(
        "UPDATE {p}terms SET name = {qname} WHERE term_id = {real_id}"
    ))
    .map_err(|e| e.to_string())?;
    ctx.query_rows(&format!(
        "UPDATE {p}term_taxonomy SET description = {qdesc}, parent = {parent} WHERE term_id = {real_id} AND taxonomy = 'nav_menu'"
    ))
    .map_err(|e| e.to_string())?;

    wprs_hooks::do_action(
        ctx,
        "wp_update_nav_menu",
        &[Value::Int(real_id), Value::Array(menu_data.clone())],
    );
    Ok(Value::Int(real_id))
}

/// `wp-includes/nav-menu.php::wp_create_nav_menu( $menu_name )`.
pub(crate) fn wp_create_nav_menu(ctx: &mut Ctx, menu_name: &str) -> Result<Value, String> {
    let mut data = PhpArray::new();
    data.insert(key("menu-name"), sval(menu_name));
    wp_update_nav_menu_object(ctx, 0, &data)
}

/// `wp-includes/nav-menu.php::wp_delete_nav_menu( $menu )`.
///
/// Dispatches `wp_delete_nav_menu`.
pub(crate) fn wp_delete_nav_menu(ctx: &mut Ctx, menu: &Value) -> Result<Value, String> {
    let menu_obj = wp_get_nav_menu_object(ctx, menu)?;
    if !menu_obj.to_bool() {
        return Ok(Value::Bool(false));
    }
    let term_id = term_prop_i64(&menu_obj, "term_id");
    let tt_id = term_prop_i64(&menu_obj, "term_taxonomy_id");
    let p = ctx.table_prefix();

    // Delete menu item posts associated with this menu.
    let item_ids = ctx
        .query_column(&format!(
            "SELECT object_id FROM {p}term_relationships WHERE term_taxonomy_id = {tt_id}"
        ))
        .map_err(|e| e.to_string())?;
    for id_bytes in item_ids {
        let oid = lossy(&id_bytes).parse::<i64>().unwrap_or(0);
        if oid > 0 {
            let _ = ctx.query_rows(&format!("DELETE FROM {p}postmeta WHERE post_id = {oid}"));
            let _ = ctx.query_rows(&format!("DELETE FROM {p}posts WHERE ID = {oid}"));
        }
    }
    let _ = ctx.query_rows(&format!(
        "DELETE FROM {p}term_relationships WHERE term_taxonomy_id = {tt_id}"
    ));
    let _ = ctx.query_rows(&format!(
        "DELETE FROM {p}term_taxonomy WHERE term_taxonomy_id = {tt_id}"
    ));
    let _ = ctx.query_rows(&format!("DELETE FROM {p}terms WHERE term_id = {term_id}"));

    // Clear from nav_menu_locations theme mod.
    let mut locations = match get_theme_mod(ctx, "nav_menu_locations", Value::Bool(false))? {
        Value::Array(a) => a,
        _ => PhpArray::new(),
    };
    let mut to_zero = Vec::new();
    for (k, v) in locations.iter() {
        if v.to_int() == term_id {
            to_zero.push(k.clone());
        }
    }
    for k in to_zero {
        locations.insert(k, Value::Int(0));
    }
    set_theme_mod(ctx, "nav_menu_locations", Value::Array(locations))?;

    wprs_hooks::do_action(ctx, "wp_delete_nav_menu", &[Value::Int(term_id)]);
    Ok(Value::Bool(true))
}

/// `wp-includes/nav-menu.php::wp_get_nav_menu_items( $menu, $args = array() )`.
///
/// Dispatches `wp_get_nav_menu_items`.
pub(crate) fn wp_get_nav_menu_items(
    ctx: &mut Ctx,
    menu: &Value,
    args: &PhpArray,
) -> Result<Value, String> {
    let menu_obj = wp_get_nav_menu_object(ctx, menu)?;
    if !menu_obj.to_bool() {
        return Ok(Value::Bool(false));
    }
    let tt_id = term_prop_i64(&menu_obj, "term_taxonomy_id");
    let count = term_prop_i64(&menu_obj, "count");
    let p = ctx.table_prefix();

    let mut items = PhpArray::new();
    if count > 0 {
        let rows = ctx
            .query_rows(&format!(
                "SELECT p.ID, p.post_title, p.post_status, p.post_type, p.menu_order \
                 FROM {p}posts AS p INNER JOIN {p}term_relationships AS tr ON p.ID = tr.object_id \
                 WHERE tr.term_taxonomy_id = {tt_id} AND p.post_type = 'nav_menu_item' AND p.post_status = 'publish' \
                 ORDER BY p.menu_order ASC, p.ID ASC"
            ))
            .map_err(|e| e.to_string())?;
        for (i, row) in rows.iter().enumerate() {
            let id = lossy(&wprs_feeds::content::field(row, "ID"))
                .parse::<i64>()
                .unwrap_or(0);
            let title = wprs_feeds::content::field(row, "post_title");
            let mut item = PhpArray::new();
            item.insert(key("ID"), Value::Int(id));
            item.insert(key("db_id"), Value::Int(id));
            item.insert(key("post_title"), Value::String(title.clone()));
            item.insert(key("title"), Value::String(title));
            item.insert(key("post_type"), sval("nav_menu_item"));
            item.insert(key("menu_order"), Value::Int((i + 1) as i64));
            items.insert(
                Key::Int(i as i64),
                Value::Object {
                    class: "WP_Post".to_string(),
                    properties: item,
                },
            );
        }
    }

    Ok(wprs_hooks::apply_filters(
        ctx,
        "wp_get_nav_menu_items",
        Value::Array(items),
        &[menu_obj, Value::Array(args.clone())],
    ))
}

/// `wp-includes/nav-menu.php::update_menu_item_cache( $menu_items )`.
///
/// Collects linked post IDs and term IDs from `_menu_item_object_id` /
/// `_menu_item_type` meta for `nav_menu_item` posts and primes their caches.
pub(crate) fn update_menu_item_cache(
    ctx: &mut Ctx,
    menu_item_ids: &[i64],
) -> Result<(Vec<i64>, Vec<i64>), String> {
    let mut post_ids = Vec::new();
    let mut term_ids = Vec::new();
    let p = ctx.table_prefix();

    for &id in menu_item_ids {
        if !is_nav_menu_item(ctx, &Value::Int(id))? {
            continue;
        }
        let rows = ctx
            .query_rows(&format!(
                "SELECT meta_key, meta_value FROM {p}postmeta \
                 WHERE post_id = {id} AND meta_key IN ('_menu_item_object_id', '_menu_item_type')"
            ))
            .map_err(|e| e.to_string())?;
        let mut obj_id = 0i64;
        let mut item_type = String::new();
        for row in rows {
            let k = lossy(&wprs_feeds::content::field(&row, "meta_key"));
            let v = lossy(&wprs_feeds::content::field(&row, "meta_value"));
            if k == "_menu_item_object_id" {
                obj_id = v.parse::<i64>().unwrap_or(0);
            } else if k == "_menu_item_type" {
                item_type = v;
            }
        }
        if item_type == "post_type" {
            post_ids.push(obj_id);
        } else if item_type == "taxonomy" {
            term_ids.push(obj_id);
        }
    }

    Ok((post_ids, term_ids))
}

/// `wp-includes/nav-menu.php::_wp_auto_add_pages_to_menu( $new_status, $old_status, $post )`.
pub(crate) fn _wp_auto_add_pages_to_menu(
    ctx: &mut Ctx,
    new_status: &str,
    old_status: &str,
    post_id: i64,
    post_type: &str,
    post_parent: i64,
) -> Result<Vec<i64>, String> {
    if new_status != "publish" || old_status == "publish" || post_type != "page" {
        return Ok(Vec::new());
    }
    if post_parent != 0 {
        return Ok(Vec::new());
    }
    let opt = wprs_options::get(ctx, "nav_menu_options", Some(Value::Bool(false)))
        .map_err(|e| e.to_string())?;
    let auto_add = match opt {
        Value::Array(a) => match a.get(&key("auto_add")) {
            Some(Value::Array(list)) => list.clone(),
            _ => return Ok(Vec::new()),
        },
        _ => return Ok(Vec::new()),
    };
    if auto_add.iter().next().is_none() {
        return Ok(Vec::new());
    }

    let p = ctx.table_prefix();
    let mut created_items = Vec::new();
    for (_, menu_id_val) in auto_add.iter() {
        let menu_id = menu_id_val.to_int();
        let menu_obj = wp_get_nav_menu_object(ctx, &Value::Int(menu_id))?;
        if !menu_obj.to_bool() {
            continue;
        }
        let tt_id = term_prop_i64(&menu_obj, "term_taxonomy_id");
        // Check if this page is already in this menu.
        let dup = ctx
            .query_column(&format!(
                "SELECT p.ID FROM {p}posts AS p \
                 INNER JOIN {p}term_relationships AS tr ON p.ID = tr.object_id \
                 INNER JOIN {p}postmeta AS pm ON p.ID = pm.post_id \
                 WHERE tr.term_taxonomy_id = {tt_id} AND p.post_type = 'nav_menu_item' \
                 AND p.post_status IN ('publish','draft') \
                 AND pm.meta_key = '_menu_item_object_id' AND pm.meta_value = '{post_id}' LIMIT 1"
            ))
            .map_err(|e| e.to_string())?;
        if !dup.is_empty() {
            continue;
        }
        let item_id = ctx
            .query_insert_row(
                "posts",
                &[
                    ("post_author", wprs_db::Field::Int(1)),
                    ("post_date", wprs_db::Field::text(b"2025-01-01 00:00:00")),
                    (
                        "post_date_gmt",
                        wprs_db::Field::text(b"2025-01-01 00:00:00"),
                    ),
                    ("post_content", wprs_db::Field::text(b"")),
                    ("post_title", wprs_db::Field::text(b"")),
                    ("post_excerpt", wprs_db::Field::text(b"")),
                    ("post_status", wprs_db::Field::text(b"publish")),
                    ("comment_status", wprs_db::Field::text(b"closed")),
                    ("ping_status", wprs_db::Field::text(b"closed")),
                    ("post_password", wprs_db::Field::text(b"")),
                    ("post_name", wprs_db::Field::text(b"")),
                    ("to_ping", wprs_db::Field::text(b"")),
                    ("pinged", wprs_db::Field::text(b"")),
                    (
                        "post_modified",
                        wprs_db::Field::text(b"2025-01-01 00:00:00"),
                    ),
                    (
                        "post_modified_gmt",
                        wprs_db::Field::text(b"2025-01-01 00:00:00"),
                    ),
                    ("post_content_filtered", wprs_db::Field::text(b"")),
                    ("post_parent", wprs_db::Field::Int(0)),
                    ("guid", wprs_db::Field::text(b"")),
                    ("menu_order", wprs_db::Field::Int(1)),
                    ("post_type", wprs_db::Field::text(b"nav_menu_item")),
                    ("post_mime_type", wprs_db::Field::text(b"")),
                    ("comment_count", wprs_db::Field::Int(0)),
                ],
            )
            .map_err(|e| e.to_string())? as i64;
        let post_id_s = post_id.to_string();
        for (mk, mv) in [
            ("_menu_item_type", "post_type"),
            ("_menu_item_object", "page"),
            ("_menu_item_object_id", post_id_s.as_str()),
            ("_menu_item_menu_item_parent", "0"),
        ] {
            ctx.query_insert_row(
                "postmeta",
                &[
                    ("post_id", wprs_db::Field::Int(item_id)),
                    ("meta_key", wprs_db::Field::text(mk.as_bytes())),
                    ("meta_value", wprs_db::Field::text(mv.as_bytes())),
                ],
            )
            .map_err(|e| e.to_string())?;
        }
        ctx.query_insert_row(
            "term_relationships",
            &[
                ("object_id", wprs_db::Field::Int(item_id)),
                ("term_taxonomy_id", wprs_db::Field::Int(tt_id)),
                ("term_order", wprs_db::Field::Int(0)),
            ],
        )
        .map_err(|e| e.to_string())?;
        ctx.query_rows(&format!(
            "UPDATE {p}term_taxonomy SET count = count + 1 WHERE term_taxonomy_id = {tt_id}"
        ))
        .map_err(|e| e.to_string())?;
        created_items.push(item_id);
    }

    Ok(created_items)
}

/// `wp-includes/nav-menu.php::_wp_delete_customize_changeset_dependent_auto_drafts( $post_id )`.
pub(crate) fn _wp_delete_customize_changeset_dependent_auto_drafts(
    ctx: &mut Ctx,
    post_id: i64,
) -> Result<(), String> {
    let p = ctx.table_prefix();
    let rows = ctx
        .query_rows(&format!(
            "SELECT post_type, post_content FROM {p}posts WHERE ID = {post_id} LIMIT 1"
        ))
        .map_err(|e| e.to_string())?;
    let Some(row) = rows.first() else {
        return Ok(());
    };
    if wprs_feeds::content::field(row, "post_type") != b"customize_changeset" {
        return Ok(());
    }
    let content = lossy(&wprs_feeds::content::field(row, "post_content"));
    let Ok(json) = serde_json::from_str::<serde_json::Value>(&content) else {
        return Ok(());
    };
    let Some(stub_ids) = json
        .get("nav_menus_created_posts")
        .and_then(|v| v.get("value"))
        .and_then(|v| v.as_array())
    else {
        return Ok(());
    };

    for id_val in stub_ids {
        let stub_id = id_val.as_i64().unwrap_or(0);
        if stub_id <= 0 {
            continue;
        }
        let st_rows = ctx
            .query_column(&format!(
                "SELECT post_status FROM {p}posts WHERE ID = {stub_id} LIMIT 1"
            ))
            .map_err(|e| e.to_string())?;
        match st_rows.first().map(Vec::as_slice) {
            Some(b"auto-draft") => {
                ctx.query_rows(&format!(
                    "DELETE FROM {p}postmeta WHERE post_id = {stub_id}"
                ))
                .map_err(|e| e.to_string())?;
                ctx.query_rows(&format!("DELETE FROM {p}posts WHERE ID = {stub_id}"))
                    .map_err(|e| e.to_string())?;
            }
            Some(b"draft") => {
                ctx.query_rows(&format!(
                    "UPDATE {p}posts SET post_status = 'trash' WHERE ID = {stub_id}"
                ))
                .map_err(|e| e.to_string())?;
                ctx.query_rows(&format!(
                    "DELETE FROM {p}postmeta WHERE post_id = {stub_id} AND meta_key = '_customize_changeset_uuid'"
                ))
                .map_err(|e| e.to_string())?;
            }
            _ => {}
        }
    }

    Ok(())
}

/// `wp-includes/nav-menu.php::_wp_reset_invalid_menu_item_parent( $menu_item_data )`.
pub(crate) fn _wp_reset_invalid_menu_item_parent(menu_item_data: Value) -> Value {
    let Value::Array(mut arr) = menu_item_data else {
        return menu_item_data;
    };
    let id_val = arr.get(&key("ID")).cloned();
    let parent_val = arr.get(&key("menu_item_parent")).cloned();
    if let (Some(id_v), Some(par_v)) = (id_val, parent_val)
        && id_v.to_bool()
        && par_v.to_bool()
        && id_v.to_int() == par_v.to_int()
    {
        arr.insert(key("menu_item_parent"), Value::Int(0));
    }
    Value::Array(arr)
}
