//! Post Quick Edit and editor Ajax actions of wp-admin/includes/ajax-actions.php:
//! `delete-meta`, `add-meta`, `wp-link-ajax`, `find_posts`, `sample-permalink`,
//! `inline-save`.
use super::edit::{check_post_lock, esc_textarea, single_row_ajax};
use super::edit_form_blocks::set_post_lock;
use super::options::{Request, unslash};
use super::page::{
    esc_attr, esc_html, esc_url, lossy, nonce, option, option_bytes, wp_json_encode,
};
use super::terms::{ajax_die, ajax_nonce_ok, ajax_prelude, ajax_response};
use super::{Result, require_unhooked, unsupported};
use crate::{Ctx, login};
use chrono::DateTime;
use serde_json::{Map, Value as Json};
use wprs_auth::capabilities::is_protected_meta;
use wprs_auth::cookie::AuthContext as _;
use wprs_feeds::Response;
use wprs_model::meta::{self, MetaType};
use wprs_model::{Field, RowContext as _};
use wprs_php::{Key, PhpArray, Value};
use wprs_query::cache::{MetaGroup, clean_meta_cache};
use wprs_query::{QueryContext as _, Row};

const ACTIONS: [&str; 10] = [
    "delete-meta",
    "add-meta",
    "wp-link-ajax",
    "find_posts",
    "sample-permalink",
    "inline-save",
    "save-attachment-order",
    "trash-post",
    "untrash-post",
    "delete-page",
];

fn posted_action(ctx: &Ctx) -> Option<&'static str> {
    if ctx.method != "POST" {
        return None;
    }
    let post = wprs_php::functions::parse_str_arrays(&ctx.rest_body.0);
    match post.get(&Key::String(b"action".to_vec())) {
        Some(Value::String(a)) => ACTIONS.iter().copied().find(|n| n.as_bytes() == a),
        _ => None,
    }
}

/// admin-ajax.php for the post Quick Edit and editor actions; `None` leaves the
/// request to the other handlers.
pub(crate) fn serve(ctx: &mut Ctx, query: &str) -> Result<Option<Response>> {
    let Some(action) = posted_action(ctx) else {
        return Ok(None);
    };
    if !ctx.rest_body.1.as_ref().is_some_and(|v| {
        v.split(|b| *b == b';').next().is_some_and(|v| {
            v.trim_ascii()
                .eq_ignore_ascii_case(b"application/x-www-form-urlencoded")
        })
    }) {
        return unsupported("admin-ajax.php bodies outside form encoding");
    }
    let get = wprs_php::functions::parse_str_arrays(query.as_bytes());
    let post =
        crate::login::add_magic_quotes(wprs_php::functions::parse_str_arrays(&ctx.rest_body.0));
    let request = Request { get, post };
    ajax_prelude(ctx, action)?;
    let response = match action {
        "delete-meta" => delete_meta_ajax(ctx, &request)?,
        "add-meta" => add_meta_ajax(ctx, &request)?,
        "wp-link-ajax" => wp_link_ajax(ctx, &request)?,
        "find_posts" => find_posts(ctx, &request)?,
        "sample-permalink" => sample_permalink(ctx, &request)?,
        "inline-save" => inline_save(ctx, &request)?,
        "save-attachment-order" => save_attachment_order(ctx, &request)?,
        "trash-post" => trash_or_untrash_post(ctx, &request, "trash-post")?,
        "untrash-post" => trash_or_untrash_post(ctx, &request, "untrash-post")?,
        "delete-page" => delete_page_ajax(ctx, &request)?,
        _ => unreachable!(),
    };
    Ok(Some(response))
}

fn field(row: &Row, name: &str) -> Vec<u8> {
    row.iter()
        .find(|(column, _)| column == name)
        .and_then(|(_, value)| value.clone())
        .unwrap_or_default()
}

fn int(bytes: &[u8]) -> i64 {
    Value::String(bytes.to_vec()).to_int()
}

fn can(ctx: &mut Ctx, cap: &str, args: &[Value]) -> Result<bool> {
    wprs_auth::capabilities::current_user_can(ctx, cap.as_bytes(), args).map_err(|e| e.to_string())
}

fn posted<'a>(request: &'a Request, name: &str) -> Option<&'a Value> {
    request.post.get(&Key::String(name.as_bytes().to_vec()))
}

fn posted_text(request: &Request, name: &str) -> Result<Option<Vec<u8>>> {
    match posted(request, name) {
        None => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.clone())),
        Some(_) => unsupported(&format!("array {name} field in admin-ajax.php")),
    }
}

fn php_empty(value: Option<&[u8]>) -> bool {
    value.is_none_or(|v| v.is_empty() || v == b"0")
}

fn trim_php(bytes: &[u8]) -> &[u8] {
    wprs_formatting::protocols::trim(bytes)
}

fn post_row(ctx: &mut Ctx, id: i64) -> Result<Option<Row>> {
    if id <= 0 {
        return Ok(None);
    }
    let p = ctx.table_prefix();
    Ok(ctx
        .query_rows(&format!("SELECT * FROM {p}posts WHERE ID = {id} LIMIT 1"))
        .map_err(|e| e.to_string())?
        .into_iter()
        .next())
}

fn meta_row(ctx: &mut Ctx, mid: i64) -> Result<Option<Row>> {
    if mid <= 0 {
        return Ok(None);
    }
    let p = ctx.table_prefix();
    Ok(ctx
        .query_rows(&format!(
            "SELECT meta_id, post_id, meta_key, meta_value FROM {p}postmeta WHERE meta_id = {mid} LIMIT 1"
        ))
        .map_err(|e| e.to_string())?
        .into_iter()
        .next())
}

fn send_json(ctx: &mut Ctx, value: &Json) -> Result<Response> {
    let encoded = wp_json_encode(value);
    ajax_response(ctx, 200, "application/json", encoded.into_bytes())
}

fn cdata(value: &[u8]) -> Result<String> {
    if value.windows(3).any(|w| w == b"]]>") {
        return unsupported("Ajax response values containing ]]>");
    }
    Ok(format!("<![CDATA[{}]]>", lossy(value)))
}

fn ajax_meta_xml_response(
    ctx: &mut Ctx,
    id: i64,
    old_id: Option<i64>,
    position: &str,
    data: &[u8],
    post_id: i64,
) -> Result<Response> {
    let s = format!(
        "<postid>{}</postid>",
        cdata(post_id.to_string().as_bytes())?
    );
    let old_attr = old_id.map_or_else(String::new, |o| format!(" old_id='{o}'"));
    let body = format!("<response_data>{}</response_data>", cdata(data)?);
    let item = format!(
        "<response action='add-meta_{id}'><meta id='{id}'{old_attr} position='{position}'>{body}<supplemental>{s}</supplemental></meta></response>"
    );
    let charset = lossy(&option_bytes(ctx, "blog_charset")?);
    let xml = format!(
        "<?xml version='1.0' encoding='{charset}' standalone='yes'?><wp_ajax>{item}</wp_ajax>"
    );
    ajax_response(ctx, 200, "text/xml", xml.into_bytes())
}

/// wp_ajax_delete_meta().
fn delete_meta_ajax(ctx: &mut Ctx, request: &Request) -> Result<Response> {
    let id = posted_text(request, "id")?.map_or(0, |b| int(&b));
    if !ajax_nonce_ok(ctx, request, &format!("delete-meta_{id}"), "")? {
        return ajax_die(ctx, 403, "-1");
    }
    let Some(meta) = meta_row(ctx, id)? else {
        return ajax_die(ctx, 200, "1");
    };
    let post_id = int(&field(&meta, "post_id"));
    let meta_key = field(&meta, "meta_key");
    if is_protected_meta(ctx, &meta_key, "post").map_err(|e| e.to_string())?
        || !can(
            ctx,
            "delete_post_meta",
            &[Value::Int(post_id), Value::String(meta_key)],
        )?
    {
        return ajax_die(ctx, 200, "-1");
    }
    for hook in [
        "delete_post_metadata_by_mid",
        "delete_post_meta",
        "deleted_post_meta",
    ] {
        require_unhooked(ctx, hook)?;
    }
    let deleted = ctx
        .delete_rows("postmeta", &[("meta_id", Field::Int(id))])
        .map_err(|e| e.to_string())?;
    clean_meta_cache(ctx, MetaGroup::Post, post_id);
    if deleted > 0 {
        ajax_die(ctx, 200, "1")
    } else {
        ajax_die(ctx, 200, "0")
    }
}

/// _list_meta_row() (wp-admin/includes/template.php).
fn list_meta_row(
    ctx: &mut Ctx,
    meta_id: i64,
    meta_key: &[u8],
    meta_value: &[u8],
) -> Result<String> {
    if is_protected_meta(ctx, meta_key, "post").map_err(|e| e.to_string())? {
        return Ok(String::new());
    }
    let display_value = match wprs_php::decode_stored(meta_value) {
        Value::String(s) => s,
        _ => return Ok(String::new()),
    };
    let update_nonce = nonce(ctx, "add-meta")?;
    let delete_nonce = nonce(ctx, &format!("delete-meta_{meta_id}"))?;
    let key_attr = esc_attr(ctx, meta_key)?;
    let val_area = lossy(&esc_textarea(&display_value)?);
    let change_nonce_val = nonce(ctx, "change-meta")?;
    let change_nonce = format!(
        "<input type=\"hidden\" id=\"_ajax_nonce\" name=\"_ajax_nonce\" value=\"{change_nonce_val}\" />"
    );
    let del_lists = esc_attr(
        ctx,
        format!("delete:the-list:meta-{meta_id}::_ajax_nonce={delete_nonce}").as_bytes(),
    )?;
    let upd_lists = esc_attr(
        ctx,
        format!("add:the-list:meta-{meta_id}::_ajax_nonce-add-meta={update_nonce}").as_bytes(),
    )?;
    let del_btn = format!(
        "<input type=\"submit\" name=\"deletemeta[{meta_id}]\" id=\"deletemeta[{meta_id}]\" class=\"button deletemeta button-small\" value=\"Delete\" data-wp-lists=\"{del_lists}\"  />"
    );
    let upd_btn = format!(
        "<input type=\"submit\" name=\"meta-{meta_id}-submit\" id=\"meta-{meta_id}-submit\" class=\"button updatemeta button-small\" value=\"Update\" data-wp-lists=\"{upd_lists}\"  />"
    );
    Ok(format!(
        "\n\t<tr id='meta-{meta_id}'>\n\t\t<td class='left'><label class='screen-reader-text' for='meta-{meta_id}-key'>Key</label><input name='meta[{meta_id}][key]' id='meta-{meta_id}-key' type='text' size='20' value='{key_attr}' />\n\t\t<div class='submit'>{del_btn}\n\t\t{upd_btn}</div>{change_nonce}</td>\n\t\t<td><label class='screen-reader-text' for='meta-{meta_id}-value'>Value</label><textarea name='meta[{meta_id}][value]' id='meta-{meta_id}-value' rows='2' cols='30'>{val_area}</textarea></td>\n\t</tr>"
    ))
}

/// add_meta( $post_id ) (wp-admin/includes/post.php).
fn add_post_meta_from_request(
    ctx: &mut Ctx,
    request: &Request,
    post_id: i64,
) -> Result<Option<i64>> {
    let metakeyselect = posted_text(request, "metakeyselect")?
        .map(|b| unslash(trim_php(&b)))
        .unwrap_or_default();
    let metakeyinput = posted_text(request, "metakeyinput")?
        .map(|b| unslash(trim_php(&b)))
        .unwrap_or_default();
    let metavalue = posted_text(request, "metavalue")?
        .map(|b| unslash(trim_php(&b)))
        .unwrap_or_default();
    let has_select = metakeyselect != b"#NONE#" && !php_empty(Some(&metakeyselect));
    let has_input = !php_empty(Some(&metakeyinput));
    if !has_select && !has_input {
        return Ok(None);
    }
    let mut metakey = Vec::new();
    if metakeyselect != b"#NONE#" {
        metakey = metakeyselect;
    }
    if has_input {
        metakey = metakeyinput;
    }
    if is_protected_meta(ctx, &metakey, "post").map_err(|e| e.to_string())?
        || !can(
            ctx,
            "add_post_meta",
            &[Value::Int(post_id), Value::String(metakey.clone())],
        )?
    {
        return Ok(None);
    }
    let Ok(uid) = u64::try_from(post_id) else {
        return Ok(None);
    };
    let mid = meta::add(
        ctx,
        MetaType::Post,
        uid,
        &metakey,
        Value::String(metavalue),
        false,
    )
    .map_err(|e| e.to_string())?;
    clean_meta_cache(ctx, MetaGroup::Post, post_id);
    Ok(mid.and_then(|id| i64::try_from(id).ok()))
}

/// wp_ajax_add_meta().
fn add_meta_ajax(ctx: &mut Ctx, request: &Request) -> Result<Response> {
    if !ajax_nonce_ok(ctx, request, "add-meta", "_ajax_nonce-add-meta")? {
        return ajax_die(ctx, 403, "-1");
    }
    let post_id = posted_text(request, "post_id")?.map_or(0, |b| int(&b));
    let post = post_row(ctx, post_id)?;

    if posted(request, "metakeyselect").is_some() || posted(request, "metakeyinput").is_some() {
        let Some(post) = post else {
            return ajax_die(ctx, 200, "-1");
        };
        if !can(ctx, "edit_post", &[Value::Int(post_id)])? {
            return ajax_die(ctx, 200, "-1");
        }
        let sel = posted_text(request, "metakeyselect")?;
        let inp = posted_text(request, "metakeyinput")?;
        if sel.as_deref() == Some(b"#NONE#") && php_empty(inp.as_deref()) {
            return ajax_die(ctx, 200, "1");
        }
        if field(&post, "post_status") == b"auto-draft" {
            let now = ctx.now();
            let dt = DateTime::from_timestamp(now, 0).ok_or("timestamp out of range")?;
            let title = format!(
                "Draft created on {} at {}",
                dt.format("%B %-d, %Y"),
                dt.format("%-I:%M %P")
            );
            let updated = wprs_rest::wp_update_post_fields(
                ctx,
                post_id,
                vec![
                    ("post_status", b"draft".to_vec()),
                    ("post_title", title.into_bytes()),
                ],
            )
            .map_err(|e| e.to_string())?;
            if updated.is_err() {
                return ajax_die(ctx, 200, "0");
            }
        }
        let Some(meta_id) = add_post_meta_from_request(ctx, request, post_id)? else {
            return ajax_die(ctx, 200, "Please provide a custom field value.");
        };
        let Some(meta) = meta_row(ctx, meta_id)? else {
            return ajax_die(ctx, 200, "0");
        };
        let meta_post_id = int(&field(&meta, "post_id"));
        let row_html = list_meta_row(
            ctx,
            meta_id,
            &field(&meta, "meta_key"),
            &field(&meta, "meta_value"),
        )?;
        return ajax_meta_xml_response(ctx, meta_id, None, "1", row_html.as_bytes(), meta_post_id);
    }

    // Update an existing meta row: $_POST['meta'][ $meta_id ]['key'|'value'].
    let Some(Value::Array(meta_arr)) = posted(request, "meta") else {
        return ajax_die(ctx, 200, "0");
    };
    let Some((first_key, Value::Array(entry))) = meta_arr.iter().next() else {
        return ajax_die(ctx, 200, "0");
    };
    let meta_id = match first_key {
        Key::Int(n) => *n,
        Key::String(s) => int(s),
    };
    let key = match entry.get(&Key::String(b"key".to_vec())) {
        Some(Value::String(s)) => unslash(s),
        _ => Vec::new(),
    };
    let value = match entry.get(&Key::String(b"value".to_vec())) {
        Some(Value::String(s)) => unslash(s),
        _ => Vec::new(),
    };
    if trim_php(&key).is_empty() {
        return ajax_die(ctx, 200, "Please provide a custom field name.");
    }
    let Some(meta) = meta_row(ctx, meta_id)? else {
        return ajax_die(ctx, 200, "0");
    };
    let meta_post_id = int(&field(&meta, "post_id"));
    let old_key = field(&meta, "meta_key");
    let old_value = field(&meta, "meta_value");
    if is_protected_meta(ctx, &old_key, "post").map_err(|e| e.to_string())?
        || is_protected_meta(ctx, &key, "post").map_err(|e| e.to_string())?
        || !can(
            ctx,
            "edit_post_meta",
            &[Value::Int(meta_post_id), Value::String(old_key.clone())],
        )?
        || !can(
            ctx,
            "edit_post_meta",
            &[Value::Int(meta_post_id), Value::String(key.clone())],
        )?
    {
        return ajax_die(ctx, 200, "-1");
    }
    if old_value != value || old_key != key {
        for hook in [
            "update_post_metadata_by_mid",
            "update_post_meta",
            "updated_post_meta",
        ] {
            require_unhooked(ctx, hook)?;
        }
        ctx.update_rows(
            "postmeta",
            &[
                ("meta_key", Field::Text(key.clone())),
                ("meta_value", Field::Text(value.clone())),
            ],
            &[("meta_id", Field::Int(meta_id))],
        )
        .map_err(|e| e.to_string())?;
        clean_meta_cache(ctx, MetaGroup::Post, meta_post_id);
    }
    let row_html = list_meta_row(ctx, meta_id, &key, &value)?;
    ajax_meta_xml_response(
        ctx,
        meta_id,
        Some(meta_id),
        "0",
        row_html.as_bytes(),
        meta_post_id,
    )
}

/// Format a MySQL datetime `YYYY-MM-DD HH:MM:SS` as `Y/m/d`.
fn format_ymd(mysql: &[u8]) -> String {
    if mysql.len() >= 10 && mysql != b"0000-00-00 00:00:00" {
        let s = lossy(&mysql[..10]);
        s.replace('-', "/")
    } else {
        String::new()
    }
}

fn singular_post_type_label(post_type: &[u8]) -> &'static str {
    match post_type {
        b"page" => "Page",
        b"attachment" => "Media",
        _ => "Post",
    }
}

/// wp_ajax_wp_link_ajax() and _WP_Editors::wp_link_query().
fn wp_link_ajax(ctx: &mut Ctx, request: &Request) -> Result<Response> {
    if !ajax_nonce_ok(ctx, request, "internal-linking", "_ajax_linking_nonce")? {
        return ajax_die(ctx, 403, "-1");
    }
    for hook in ["wp_link_query_args", "wp_link_query"] {
        require_unhooked(ctx, hook)?;
    }
    let mut search = posted_text(request, "search")?.map(|b| unslash(&b));
    if let Some(term) = posted_text(request, "term")? {
        search = Some(unslash(&term));
    }
    let pagenum = posted_text(request, "page")?.map_or(1, |b| {
        let n = int(&b).saturating_abs();
        if n == 0 { 1 } else { n }
    });
    let mut pt = PhpArray::new();
    pt.insert(Key::Int(0), Value::String(b"post".to_vec()));
    pt.insert(Key::Int(1), Value::String(b"page".to_vec()));
    pt.insert(Key::Int(2), Value::String(b"attachment".to_vec()));
    let mut qargs = PhpArray::new();
    qargs.insert(Key::String(b"post_type".to_vec()), Value::Array(pt));
    qargs.insert(Key::String(b"suppress_filters".to_vec()), Value::Bool(true));
    qargs.insert(
        Key::String(b"post_status".to_vec()),
        Value::String(b"publish".to_vec()),
    );
    qargs.insert(Key::String(b"posts_per_page".to_vec()), Value::Int(20));
    let offset = if pagenum > 1 { 20 * (pagenum - 1) } else { 0 };
    qargs.insert(Key::String(b"offset".to_vec()), Value::Int(offset));
    if let Some(s) = search {
        qargs.insert(Key::String(b"s".to_vec()), Value::String(s));
    }
    let mut query = wprs_query::wp_query::WpQuery::default();
    query.admin = true;
    query.query(ctx, qargs).map_err(|e| e.to_string())?;
    if query.posts.is_empty() {
        return ajax_response(ctx, 200, "text/html", b"false\n".to_vec());
    }
    let mut results = Vec::with_capacity(query.posts.len());
    for post in &query.posts {
        let id = wprs_query::wp_query::post_id(post);
        let ptype = field(post, "post_type");
        let info = if ptype == b"post" {
            format_ymd(&field(post, "post_date"))
        } else {
            singular_post_type_label(&ptype).to_string()
        };
        let title_filtered =
            wprs_feeds::content::get_the_title(ctx, post).map_err(|e| e.to_string())?;
        let stripped = wprs_php::tags::strip_tags(&title_filtered);
        let title = esc_html(ctx, &stripped)?;
        let title = title
            .trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B'])
            .to_string();
        let permalink =
            lossy(&wprs_feeds::content::get_permalink(ctx, post).map_err(|e| e.to_string())?);
        let mut obj = Map::new();
        obj.insert("ID".into(), Json::from(id));
        obj.insert("title".into(), Json::from(title));
        obj.insert("permalink".into(), Json::from(permalink));
        obj.insert("info".into(), Json::from(info));
        results.push(Json::Object(obj));
    }
    let mut out = wp_json_encode(&Json::Array(results));
    out.push('\n');
    ajax_response(ctx, 200, "text/html", out.into_bytes())
}

/// wp_ajax_find_posts().
fn find_posts(ctx: &mut Ctx, request: &Request) -> Result<Response> {
    if !ajax_nonce_ok(ctx, request, "find-posts", "")? {
        return ajax_die(ctx, 403, "-1");
    }
    let search = posted_text(request, "ps")?
        .map(|b| unslash(&b))
        .unwrap_or_default();
    let mut pt = PhpArray::new();
    pt.insert(Key::Int(0), Value::String(b"post".to_vec()));
    pt.insert(Key::Int(1), Value::String(b"page".to_vec()));
    let mut qargs = PhpArray::new();
    qargs.insert(Key::String(b"post_type".to_vec()), Value::Array(pt));
    qargs.insert(
        Key::String(b"post_status".to_vec()),
        Value::String(b"any".to_vec()),
    );
    qargs.insert(Key::String(b"posts_per_page".to_vec()), Value::Int(50));
    qargs.insert(
        Key::String(b"ignore_sticky_posts".to_vec()),
        Value::Bool(true),
    );
    qargs.insert(Key::String(b"no_found_rows".to_vec()), Value::Bool(true));
    qargs.insert(Key::String(b"suppress_filters".to_vec()), Value::Bool(true));
    if !search.is_empty() {
        qargs.insert(Key::String(b"s".to_vec()), Value::String(search));
    }
    let mut query = wprs_query::wp_query::WpQuery::default();
    query.admin = true;
    query.query(ctx, qargs).map_err(|e| e.to_string())?;
    if query.posts.is_empty() {
        let mut resp = Map::new();
        resp.insert("success".into(), Json::Bool(false));
        resp.insert("data".into(), Json::String("No items found.".into()));
        return send_json(ctx, &Json::Object(resp));
    }
    let mut html = String::from(
        "<table class=\"widefat\"><thead><tr><th class=\"found-radio\"><br /></th><th>Title</th><th class=\"no-break\">Type</th><th class=\"no-break\">Date</th><th class=\"no-break\">Status</th></tr></thead><tbody>",
    );
    let mut alternate = false;
    let mut last_stat = "";
    for post in &query.posts {
        let id = wprs_query::wp_query::post_id(post);
        let raw_title = field(post, "post_title");
        let title = if trim_php(&raw_title).is_empty() {
            b"(no title)".as_slice()
        } else {
            &raw_title
        };
        alternate = !alternate;
        let row_class = if alternate {
            "found-posts alternate"
        } else {
            "found-posts"
        };
        let stat = match field(post, "post_status").as_slice() {
            b"publish" | b"private" => "Published",
            b"future" => "Scheduled",
            b"pending" => "Pending Review",
            b"draft" => "Draft",
            _ => last_stat,
        };
        last_stat = stat;
        let date = field(post, "post_date");
        let time = if date == b"0000-00-00 00:00:00" {
            String::new()
        } else {
            format_ymd(&date)
        };
        let label = singular_post_type_label(&field(post, "post_type"));
        html.push_str(&format!(
            "<tr class=\"{row_class}\"><td class=\"found-radio\"><input type=\"radio\" id=\"found-{id}\" name=\"found_post_id\" value=\"{id}\"></td><td><label for=\"found-{id}\">{}</label></td><td class=\"no-break\">{}</td><td class=\"no-break\">{}</td><td class=\"no-break\">{} </td></tr>\n\n",
            esc_html(ctx, title)?,
            esc_html(ctx, label.as_bytes())?,
            esc_html(ctx, time.as_bytes())?,
            esc_html(ctx, stat.as_bytes())?,
        ));
    }
    html.push_str("</tbody></table>");
    let mut resp = Map::new();
    resp.insert("success".into(), Json::Bool(true));
    resp.insert("data".into(), Json::String(html));
    send_json(ctx, &Json::Object(resp))
}

fn set_row_field(row: &mut Row, name: &str, value: Vec<u8>) {
    for (col, val) in row.iter_mut() {
        if col == name {
            *val = Some(value);
            return;
        }
    }
    row.push((name.to_string(), Some(value)));
}

/// wp-admin/includes/post.php::get_sample_permalink().
fn get_sample_permalink(
    ctx: &mut Ctx,
    post: &Row,
    title: Option<&[u8]>,
    name: Option<&[u8]>,
) -> Result<(Vec<u8>, Vec<u8>)> {
    for hook in [
        "editable_slug",
        "get_sample_permalink",
        "get_sample_permalink_html",
        "preview_post_link",
    ] {
        require_unhooked(ctx, hook)?;
    }
    let id = wprs_query::wp_query::post_id(post);
    let post_type = field(post, "post_type");
    let parent = int(&field(post, "post_parent"));
    let mut sample = post.clone();
    let orig_status = field(post, "post_status");
    let mut status = orig_status.clone();
    let mut post_name = field(post, "post_name");
    let id_bytes = id.to_string().into_bytes();
    if matches!(
        orig_status.as_slice(),
        b"auto-draft" | b"draft" | b"pending" | b"future"
    ) {
        status = b"publish".to_vec();
        let src = if !post_name.is_empty() {
            post_name.clone()
        } else {
            field(post, "post_title")
        };
        post_name = wprs_formatting::slug::sanitize_title::<_, ()>(ctx, &src, &id_bytes)
            .map_err(|e| format!("{e:?}"))?;
    }
    if let Some(new_name) = name {
        let src = if !new_name.is_empty() && new_name != b"0" {
            new_name
        } else {
            title.unwrap_or_default()
        };
        post_name = wprs_formatting::slug::sanitize_title::<_, ()>(ctx, src, &id_bytes)
            .map_err(|e| format!("{e:?}"))?;
    }
    post_name = wprs_rest::wp_unique_post_slug(ctx, post_name, id, &status, &post_type, parent)
        .map_err(|e| e.to_string())?;
    set_row_field(&mut sample, "post_status", status);
    set_row_field(&mut sample, "post_name", post_name.clone());
    let mut permalink = wprs_feeds::permalinks::get_permalink_leavename(ctx, &sample, true)
        .map_err(|e| e.to_string())?;
    let pt_token = format!("%{}%", lossy(&post_type));
    let permalink_str = lossy(&permalink).replace(&pt_token, "%pagename%");
    permalink = permalink_str.into_bytes();
    if post_type == b"page" {
        let mut uri =
            wprs_feeds::permalinks::get_page_uri(ctx, &sample).map_err(|e| e.to_string())?;
        if !uri.is_empty() {
            while uri.last() == Some(&b'/') {
                uri.pop();
            }
            if let Some(pos) = uri.iter().rposition(|&b| b == b'/') {
                uri.truncate(pos);
                while uri.last() == Some(&b'/') {
                    uri.pop();
                }
            } else {
                uri.clear();
            }
        }
        if !uri.is_empty() {
            uri.push(b'/');
            let replacement = format!("{}%pagename%", lossy(&uri));
            permalink = lossy(&permalink)
                .replace("%pagename%", &replacement)
                .into_bytes();
        }
    }
    Ok((permalink, post_name))
}

/// wp_ajax_sample_permalink() and get_sample_permalink_html().
fn sample_permalink(ctx: &mut Ctx, request: &Request) -> Result<Response> {
    if !ajax_nonce_ok(ctx, request, "samplepermalink", "samplepermalinknonce")? {
        return ajax_die(ctx, 403, "-1");
    }
    let post_id = posted_text(request, "post_id")?.map_or(0, |b| int(&b));
    if post_id == 0 {
        return ajax_die(ctx, 200, "");
    }
    if !can(ctx, "edit_post", &[Value::Int(post_id)])? {
        return ajax_die(ctx, 200, "-1");
    }
    let Some(post) = post_row(ctx, post_id)? else {
        return ajax_die(ctx, 200, "");
    };
    let title = posted_text(request, "new_title")?.unwrap_or_default();
    let slug = posted_text(request, "new_slug")?;
    let (permalink, post_name) = get_sample_permalink(ctx, &post, Some(&title), slug.as_deref())?;
    let status = field(&post, "post_status");
    let orig_name = field(&post, "post_name");
    let post_type = field(&post, "post_type");
    let mut view_link: Option<Vec<u8>> = None;
    let mut preview_target = String::new();
    if can(ctx, "read_post", &[Value::Int(post_id)])? {
        if status == b"draft" || orig_name.is_empty() {
            let base = wprs_feeds::content::get_permalink(ctx, &post).map_err(|e| e.to_string())?;
            let preview =
                login::add_query_arg(ctx, &[("preview", Value::String(b"true".to_vec()))], &base)?;
            view_link = Some(preview);
            preview_target = format!(" target='wp-preview-{post_id}'");
        } else if status == b"publish" || post_type == b"attachment" {
            view_link =
                Some(wprs_feeds::content::get_permalink(ctx, &post).map_err(|e| e.to_string())?);
        } else {
            let replaced = lossy(&permalink)
                .replace("%pagename%", &lossy(&orig_name))
                .replace("%postname%", &lossy(&orig_name));
            view_link = Some(replaced.into_bytes());
        }
    }
    let perm_str = lossy(&permalink);
    let mut out = String::new();
    if !perm_str.contains("%postname%") && !perm_str.contains("%pagename%") {
        out.push_str("<strong>Permalink:</strong>\n");
        if let Some(vl) = view_link {
            let display = wprs_php::functions::urldecode(&vl);
            out.push_str(&format!(
                "<a id=\"sample-permalink\" href=\"{}\"{preview_target}>{}</a>\n",
                esc_url(ctx, &vl)?,
                esc_html(ctx, &display)?,
            ));
        } else {
            out.push_str(&format!(
                "<span id=\"sample-permalink\">{perm_str}</span>\n"
            ));
        }
        let plain = option_bytes(ctx, "permalink_structure")?.is_empty();
        let is_front = option_bytes(ctx, "show_on_front")? == b"page"
            && int(&option_bytes(ctx, "page_on_front")?) == post_id;
        if plain && can(ctx, "manage_options", &[])? && !is_front {
            out.push_str("<span id=\"change-permalinks\"><a href=\"options-permalink.php\" class=\"button button-small\">Change Permalink Structure</a></span>\n");
        }
    } else {
        let name_str = lossy(&post_name);
        let chars: Vec<char> = name_str.chars().collect();
        let abridged_html = if chars.len() > 34 {
            let head: String = chars[..16].iter().collect();
            let tail: String = chars[chars.len() - 16..].iter().collect();
            format!(
                "{}&hellip;{}",
                esc_html(ctx, head.as_bytes())?,
                esc_html(ctx, tail.as_bytes())?
            )
        } else {
            esc_html(ctx, &post_name)?
        };
        let post_name_html = format!("<span id=\"editable-post-name\">{abridged_html}</span>");
        let decoded = wprs_php::functions::urldecode(&permalink);
        let display_link = esc_html(ctx, &decoded)?
            .replace("%pagename%", &post_name_html)
            .replace("%postname%", &post_name_html);
        let href = match view_link {
            Some(vl) => esc_url(ctx, &vl)?,
            None => String::new(),
        };
        out.push_str("<strong>Permalink:</strong>\n");
        out.push_str(&format!(
            "<span id=\"sample-permalink\"><a href=\"{href}\"{preview_target}>{display_link}</a></span>\n"
        ));
        out.push_str("&lrm;");
        out.push_str("<span id=\"edit-slug-buttons\"><button type=\"button\" class=\"edit-slug button button-small hide-if-no-js\" aria-label=\"Edit permalink\">Edit</button></span>\n");
        out.push_str(&format!(
            "<span id=\"editable-post-name-full\">{}</span>\n",
            esc_html(ctx, &post_name)?
        ));
    }
    ajax_die(ctx, 200, &out)
}

/// stick_post() / unstick_post() (wp-includes/post.php).
fn set_sticky(ctx: &mut Ctx, post_id: i64, stick: bool) -> Result<()> {
    let mut ids: Vec<i64> = match option(ctx, "sticky_posts")? {
        Value::Array(arr) => arr.iter().map(|(_, v)| v.to_int()).collect(),
        _ => Vec::new(),
    };
    let changed = if stick {
        if ids.contains(&post_id) {
            false
        } else {
            ids.push(post_id);
            true
        }
    } else {
        let before = ids.len();
        ids.retain(|&id| id != post_id);
        ids.len() != before
    };
    if changed {
        let mut arr = PhpArray::new();
        for (i, id) in ids.into_iter().enumerate() {
            arr.insert(Key::Int(i as i64), Value::Int(id));
        }
        wprs_options::update(ctx, "sticky_posts", Value::Array(arr), &Value::Null)
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// wp_ajax_inline_save().
fn inline_save(ctx: &mut Ctx, request: &Request) -> Result<Response> {
    if !ajax_nonce_ok(ctx, request, "inlineeditnonce", "_inline_edit")? {
        return ajax_die(ctx, 403, "-1");
    }
    let post_id = posted_text(request, "post_ID")?.map_or(0, |b| int(&b));
    if post_id == 0 {
        return ajax_die(ctx, 200, "");
    }
    let req_post_type = posted_text(request, "post_type")?.unwrap_or_default();
    if req_post_type == b"page" {
        if !can(ctx, "edit_page", &[Value::Int(post_id)])? {
            return ajax_die(ctx, 200, "Sorry, you are not allowed to edit this page.");
        }
    } else if !can(ctx, "edit_post", &[Value::Int(post_id)])? {
        return ajax_die(ctx, 200, "Sorry, you are not allowed to edit this post.");
    }
    if let Some(holder) = check_post_lock(ctx, post_id, ctx.current_user)? {
        let p = ctx.table_prefix();
        let name = ctx
            .query_column(&format!(
                "SELECT display_name FROM {p}users WHERE ID = {holder} LIMIT 1"
            ))
            .map_err(|e| e.to_string())?
            .into_iter()
            .next()
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| b"Someone".to_vec());
        let noun = if req_post_type == b"page" {
            "page"
        } else {
            "post"
        };
        let escaped_name = esc_html(ctx, &name)?;
        return ajax_die(
            ctx,
            200,
            &format!("Saving is disabled: {escaped_name} is currently editing this {noun}."),
        );
    }
    let Some(post) = post_row(ctx, post_id)? else {
        return ajax_die(ctx, 200, "");
    };
    let post_type = field(&post, "post_type");
    let post_type_str = lossy(&post_type);
    if !matches!(post_type.as_slice(), b"post" | b"page") {
        return unsupported(&format!("inline-save for post type {post_type_str}"));
    }
    let is_page = post_type == b"page";
    let (edit_others_cap, publish_cap) = if is_page {
        ("edit_others_pages", "publish_pages")
    } else {
        ("edit_others_posts", "publish_posts")
    };
    let mut fields: Vec<(&'static str, Vec<u8>)> = Vec::new();
    // Title.
    if let Some(title) = posted_text(request, "post_title")? {
        fields.push(("post_title", unslash(&title)));
    }
    // Author.
    let mut author = posted_text(request, "post_author")?.map_or(0, |b| int(&b));
    if author == 0 {
        author = i64::try_from(ctx.current_user).unwrap_or(0);
    }
    if author != i64::try_from(ctx.current_user).unwrap_or(0) && !can(ctx, edit_others_cap, &[])? {
        let msg = if is_page {
            "Sorry, you are not allowed to edit pages as this user."
        } else {
            "Sorry, you are not allowed to edit posts as this user."
        };
        return ajax_die(ctx, 200, msg);
    }
    fields.push(("post_author", author.to_string().into_bytes()));
    // Parent & menu_order.
    let parent = if let Some(p) = posted_text(request, "post_parent")? {
        let p_id = int(&p);
        fields.push(("post_parent", p_id.to_string().into_bytes()));
        p_id
    } else {
        int(&field(&post, "post_parent"))
    };
    if let Some(mo) = posted_text(request, "menu_order")? {
        fields.push(("menu_order", int(&mo).to_string().into_bytes()));
    }
    // Status & visibility.
    let prev_status = field(&post, "post_status");
    let keep_private = posted_text(request, "keep_private")?.as_deref() == Some(b"private");
    let mut status = if keep_private {
        b"private".to_vec()
    } else if let Some(st) = posted_text(request, "_status")? {
        super::ajax::sanitize_key(ctx, &Value::String(unslash(&st)))?.into_bytes()
    } else {
        prev_status.clone()
    };
    if status == b"auto-draft" {
        status = b"draft".to_vec();
    }
    if status == b"private" && !can(ctx, publish_cap, &[])? {
        status = if !prev_status.is_empty() {
            prev_status.clone()
        } else {
            b"pending".to_vec()
        };
    }
    if matches!(status.as_slice(), b"publish" | b"future")
        && !can(ctx, publish_cap, &[])?
        && !matches!(prev_status.as_slice(), b"publish" | b"future")
    {
        status = b"pending".to_vec();
    }
    fields.push(("post_status", status.clone()));
    // Password.
    if keep_private {
        fields.push(("post_password", Vec::new()));
    } else if let Some(pw) = posted_text(request, "post_password")?
        && can(ctx, publish_cap, &[])?
    {
        fields.push(("post_password", unslash(&pw)));
    }
    // Comment & ping status.
    let comment_status = match posted_text(request, "comment_status")? {
        Some(v) if !php_empty(Some(&v)) => unslash(&v),
        _ => b"closed".to_vec(),
    };
    let ping_status = match posted_text(request, "ping_status")? {
        Some(v) if !php_empty(Some(&v)) => unslash(&v),
        _ => b"closed".to_vec(),
    };
    fields.push(("comment_status", comment_status));
    fields.push(("ping_status", ping_status));
    // Post name (with wp_ajax_inline_save's draft/pending unique slug hack).
    if let Some(raw_name) = posted_text(request, "post_name")? {
        let mut slug = unslash(&raw_name);
        if !php_empty(Some(&slug)) && matches!(prev_status.as_slice(), b"draft" | b"pending") {
            slug =
                wprs_rest::wp_unique_post_slug(ctx, slug, post_id, b"publish", &post_type, parent)
                    .map_err(|e| e.to_string())?;
        }
        fields.push(("post_name", slug));
    }
    // Date editing.
    let mut edit_date = !php_empty(posted_text(request, "edit_date")?.as_deref());
    for unit in ["aa", "mm", "jj", "hh", "mn"] {
        let hidden = posted_text(request, &format!("hidden_{unit}"))?;
        let cur = posted_text(request, unit)?;
        if !php_empty(hidden.as_deref()) && hidden != cur {
            edit_date = true;
            break;
        }
    }
    if edit_date {
        let now = DateTime::from_timestamp(ctx.now(), 0).ok_or("timestamp out of range")?;
        let mut aa = posted_text(request, "aa")?.map_or(0, |b| int(&b));
        let mut mm = posted_text(request, "mm")?.map_or(0, |b| int(&b));
        let mut jj = posted_text(request, "jj")?.map_or(0, |b| int(&b));
        let mut hh = posted_text(request, "hh")?.map_or(0, |b| int(&b));
        let mut mn = posted_text(request, "mn")?.map_or(0, |b| int(&b));
        let mut ss = posted_text(request, "ss")?.map_or(0, |b| int(&b));
        if aa <= 0 {
            aa = now.format("%Y").to_string().parse().unwrap_or(2026);
        }
        if mm <= 0 {
            mm = now.format("%m").to_string().parse().unwrap_or(1);
        }
        if jj > 31 {
            jj = 31;
        }
        if jj <= 0 {
            jj = now.format("%d").to_string().parse().unwrap_or(1);
        }
        if hh > 23 {
            hh -= 24;
        }
        if mn > 59 {
            mn -= 60;
        }
        if ss > 59 {
            ss -= 60;
        }
        let date_str = format!("{aa:04}-{mm:02}-{jj:02} {hh:02}:{mn:02}:{ss:02}");
        fields.push(("post_date", date_str.into_bytes()));
        fields.push(("post_date_gmt", Vec::new()));
    }
    // _edit_last meta.
    if let Ok(uid) = u64::try_from(post_id) {
        let _ = meta::update(
            ctx,
            MetaType::Post,
            uid,
            b"_edit_last",
            Value::Int(i64::try_from(ctx.current_user).unwrap_or(0)),
        );
        clean_meta_cache(ctx, MetaGroup::Post, post_id);
    }
    // Update the post row + revision.
    let _ = wprs_rest::wp_update_post_fields(ctx, post_id, fields).map_err(|e| e.to_string())?;
    // Page template for pages.
    if is_page
        && let Some(tpl) = posted_text(request, "page_template")?
        && let Ok(uid) = u64::try_from(post_id)
    {
        let tpl = unslash(&tpl);
        let _ = meta::update(
            ctx,
            MetaType::Post,
            uid,
            b"_wp_page_template",
            Value::String(tpl),
        );
        clean_meta_cache(ctx, MetaGroup::Post, post_id);
    }
    // Categories (`post_category[]`) for posts.
    if !is_page && let Some(Value::Array(cats)) = posted(request, "post_category") {
        let mut cat_ids: Vec<i64> = cats
            .iter()
            .map(|(_, v)| v.to_int())
            .filter(|&id| id > 0)
            .collect();
        if cat_ids.is_empty() {
            cat_ids.push(option(ctx, "default_category")?.to_int());
        }
        wprs_rest::wp_set_object_terms(ctx, post_id, &cat_ids, "category")
            .map_err(|e| e.to_string())?;
    }
    // Lock & sticky.
    let _ = set_post_lock(ctx, post_id, ctx.current_user)?;
    if !is_page && can(ctx, edit_others_cap, &[])? && can(ctx, publish_cap, &[])? {
        let sticky = !keep_private && !php_empty(posted_text(request, "sticky")?.as_deref());
        set_sticky(ctx, post_id, sticky)?;
    }
    // Render the updated row.
    let Some(updated_post) = post_row(ctx, post_id)? else {
        return ajax_die(ctx, 200, "");
    };
    let mut level = 0;
    if is_page {
        let mut p_id = int(&field(&updated_post, "post_parent"));
        while p_id > 0 {
            let Some(p_row) = post_row(ctx, p_id)? else {
                break;
            };
            p_id = int(&field(&p_row, "post_parent"));
            level += 1;
        }
    }
    let row_html = single_row_ajax(ctx, &post_type_str, &updated_post, level)?;
    ajax_die(ctx, 200, &row_html)
}

/// wp_ajax_save_attachment_order().
fn save_attachment_order(ctx: &mut Ctx, request: &Request) -> Result<Response> {
    let Some(raw_post_id) = request.request_value("post_id") else {
        require_unhooked(ctx, "wp_send_json")?;
        return ajax_response(
            ctx,
            200,
            "application/json",
            b"{\"success\":false}".to_vec(),
        );
    };
    let post_id = raw_post_id.to_int().abs();
    if post_id == 0 {
        require_unhooked(ctx, "wp_send_json")?;
        return ajax_response(
            ctx,
            200,
            "application/json",
            b"{\"success\":false}".to_vec(),
        );
    }
    let attachments = match request.request_value("attachments") {
        Some(Value::Array(arr)) if !arr.is_empty() => arr.clone(),
        _ => {
            require_unhooked(ctx, "wp_send_json")?;
            return ajax_response(
                ctx,
                200,
                "application/json",
                b"{\"success\":false}".to_vec(),
            );
        }
    };
    if !ajax_nonce_ok(ctx, request, &format!("update-post_{post_id}"), "nonce")? {
        return ajax_die(ctx, 403, "-1");
    }
    if !can(ctx, "edit_post", &[Value::Int(post_id)])? {
        require_unhooked(ctx, "wp_send_json")?;
        return ajax_response(
            ctx,
            200,
            "application/json",
            b"{\"success\":false}".to_vec(),
        );
    }
    let now = wprs_auth::cookie::AuthContext::now(ctx);
    let utc = DateTime::from_timestamp(now, 0)
        .ok_or("timestamp out of range")?
        .naive_utc();
    let tz = lossy(&option_bytes(ctx, "timezone_string")?);
    let local = if !tz.is_empty()
        && let Ok(zone) = tz.parse::<chrono_tz::Tz>()
    {
        DateTime::<chrono::Utc>::from_naive_utc_and_offset(utc, chrono::Utc)
            .with_timezone(&zone)
            .naive_local()
    } else {
        let offset = match option(ctx, "gmt_offset")? {
            Value::Int(n) => n as f64,
            Value::Float(n) => n,
            Value::String(s) => String::from_utf8_lossy(&s).parse().unwrap_or(0.0),
            _ => 0.0,
        };
        utc + chrono::Duration::seconds((offset * 3600.0).round() as i64)
    };
    let now_local = local.format("%Y-%m-%d %H:%M:%S").to_string().into_bytes();
    let now_gmt = wprs_php::date::gmdate_mysql(now).into_bytes();
    for (k, v) in attachments.iter() {
        let att_id = match k {
            Key::Int(n) => *n,
            Key::String(s) => int(s),
        };
        if att_id <= 0 || !can(ctx, "edit_post", &[Value::Int(att_id)])? {
            continue;
        }
        let Some(att) = post_row(ctx, att_id)? else {
            continue;
        };
        if field(&att, "post_type") != b"attachment" {
            continue;
        }
        let menu_order = v.to_int();
        ctx.update_rows(
            "posts",
            &[
                ("menu_order", Field::Int(menu_order)),
                ("post_modified", Field::Text(now_local.clone())),
                ("post_modified_gmt", Field::Text(now_gmt.clone())),
            ],
            &[("ID", Field::Int(att_id))],
        )
        .map_err(|e| e.to_string())?;
        let _ = ctx.cache.delete(&Value::Int(att_id), b"posts");
    }
    require_unhooked(ctx, "wp_send_json")?;
    ajax_response(ctx, 200, "application/json", b"{\"success\":true}".to_vec())
}

/// wp_ajax_trash_post() and wp_ajax_untrash_post().
fn trash_or_untrash_post(ctx: &mut Ctx, request: &Request, action: &str) -> Result<Response> {
    let id = posted_text(request, "id")?.map_or(0, |b| int(&b));
    if !ajax_nonce_ok(ctx, request, &format!("{action}_{id}"), "")? {
        return ajax_die(ctx, 403, "-1");
    }
    if !can(ctx, "delete_post", &[Value::Int(id)])? {
        return ajax_die(ctx, 200, "-1");
    }
    if post_row(ctx, id)?.is_none() {
        return ajax_die(ctx, 200, "1");
    }
    let done = if action == "trash-post" {
        wprs_rest::wp_trash_post(ctx, id).map_err(|e| e.to_string())?
    } else {
        wprs_rest::wp_untrash_post(ctx, id).map_err(|e| e.to_string())?
    };
    ajax_die(ctx, 200, if done { "1" } else { "0" })
}

/// wp_ajax_delete_page().
fn delete_page_ajax(ctx: &mut Ctx, request: &Request) -> Result<Response> {
    let id = posted_text(request, "id")?.map_or(0, |b| int(&b));
    if !ajax_nonce_ok(ctx, request, &format!("delete-page_{id}"), "")? {
        return ajax_die(ctx, 403, "-1");
    }
    if !can(ctx, "delete_page", &[Value::Int(id)])? {
        return ajax_die(ctx, 200, "-1");
    }
    if post_row(ctx, id)?.is_none() {
        return ajax_die(ctx, 200, "1");
    }
    let done = wprs_rest::wp_delete_post_for_ajax(ctx, id).map_err(|e| e.to_string())?;
    ajax_die(ctx, 200, if done { "1" } else { "0" })
}
