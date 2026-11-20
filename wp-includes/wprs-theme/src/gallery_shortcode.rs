//! media.php::gallery_shortcode for the html5 gallery markup of block
//! themes, with post-template.php::wp_get_attachment_link.
//!
//! The `exclude` argument, non-default item/icon/caption tags, array
//! sizes, feeds, other orderings and the filters below refuse.
use crate::widgets::unsupported;
use crate::{ThemeContext, ThemeError};
use wprs_feeds::content;
use wprs_php::{Key, PhpArray, Value};
use wprs_query::Row;

fn key(name: &str) -> Key {
    Key::from_bytes(name.as_bytes().to_vec())
}
fn text(value: &[u8]) -> Value {
    Value::String(value.to_vec())
}
fn bytes(value: Option<&Value>) -> Vec<u8> {
    match value {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Int(n)) => n.to_string().into_bytes(),
        Some(Value::Bool(true)) => b"1".to_vec(),
        _ => Vec::new(),
    }
}
/// PHP empty() of a scalar.
fn empty(value: &[u8]) -> bool {
    value.is_empty() || value == b"0"
}
fn trim(value: &[u8]) -> &[u8] {
    let ws = |b: &u8| matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0 | 0x0b);
    let start = value.iter().position(|b| !ws(b)).unwrap_or(value.len());
    let end = value.iter().rposition(|b| !ws(b)).map_or(start, |e| e + 1);
    &value[start..end]
}
fn field(row: &Row, name: &str) -> Vec<u8> {
    content::field(row, name)
}

/// wp_parse_id_list(): unique absint IDs from a comma/space list.
fn id_list(value: &[u8]) -> Vec<i64> {
    let mut out = Vec::new();
    for part in value.split(|b| matches!(b, b',' | b' ' | b'\t' | b'\n' | b'\r')) {
        if part.is_empty() {
            continue;
        }
        let id = Value::String(part.to_vec()).to_int().abs();
        if !out.contains(&id) {
            out.push(id);
        }
    }
    out
}

/// gallery_shortcode( $attr ).
/// `instance` is the shortcode's `static $instance` after its increment.
pub fn render<C: ThemeContext>(
    ctx: &mut C,
    attr: &PhpArray,
    instance: i64,
) -> Result<Vec<u8>, ThemeError> {
    for hook in [
        "post_gallery",
        "use_default_gallery_style",
        "gallery_style",
        "wp_get_attachment_link",
        "wp_get_attachment_link_attributes",
        "attachment_link",
        "get_attached_file",
        "wp_get_attachment_url",
        "wp_get_attachment_metadata",
    ] {
        if ctx.hooks().has(hook, None, None).to_bool() {
            return unsupported(format!("{hook} callbacks"));
        }
    }
    let post = ctx.feed_state().post.clone();
    let mut attr = attr.clone();
    let ids = bytes(attr.get(&key("ids")));
    if !empty(&ids) {
        if empty(&bytes(attr.get(&key("orderby")))) {
            attr.insert(key("orderby"), text(b"post__in"));
        }
        attr.insert(key("include"), text(&ids));
    }
    // current_theme_supports( 'html5', 'gallery' ): every bundled block theme.
    let post_id = post
        .as_ref()
        .map_or(0, |p| Value::String(field(p, "ID")).to_int());
    let mut defaults = PhpArray::new();
    for (name, value) in [
        ("order", text(b"ASC")),
        ("orderby", text(b"menu_order ID")),
        ("id", Value::Int(post_id)),
        ("itemtag", text(b"figure")),
        ("icontag", text(b"div")),
        ("captiontag", text(b"figcaption")),
        ("columns", Value::Int(3)),
        ("size", text(b"thumbnail")),
        ("include", text(b"")),
        ("exclude", text(b"")),
        ("link", text(b"")),
    ] {
        defaults.insert(key(name), value);
    }
    let atts = wprs_feeds::content::shortcodes::shortcode_atts(ctx, defaults, &attr, "gallery")?;
    let get = |name: &str| bytes(atts.get(&key(name)));
    let id = Value::String(get("id")).to_int();
    if !empty(&get("exclude")) {
        return unsupported("gallery shortcode exclude");
    }
    if get("itemtag") != b"figure" || get("icontag") != b"div" || get("captiontag") != b"figcaption"
    {
        return unsupported("gallery shortcode item, icon or caption tags");
    }
    if matches!(atts.get(&key("size")), Some(Value::Array(_))) {
        return unsupported("gallery shortcode array sizes");
    }
    let order = match get("order").to_ascii_uppercase().as_slice() {
        b"DESC" => "DESC",
        _ => "ASC",
    };
    let include = get("include");
    let p = ctx.table_prefix();
    let mut sql = format!(
        "SELECT * FROM {p}posts WHERE post_type = 'attachment' AND post_status = 'inherit' AND post_mime_type LIKE 'image/%'"
    );
    let mut unordered = false;
    let parent_check = if !empty(&include) {
        // get_posts( include ): post__in, posts_per_page = count( $include ).
        let list = id_list(&include);
        if list.is_empty() {
            return Ok(Vec::new());
        }
        let joined = list
            .iter()
            .map(i64::to_string)
            .collect::<Vec<_>>()
            .join(",");
        sql.push_str(&format!(" AND ID IN ({joined})"));
        match get("orderby").as_slice() {
            b"post__in" => sql.push_str(&format!(" ORDER BY FIELD( ID, {joined} )")),
            b"menu_order ID" => sql.push_str(&format!(" ORDER BY menu_order {order}, ID {order}")),
            // Other orderings (rand, ...) only matter when images match.
            _ => unordered = true,
        }
        sql.push_str(&format!(" LIMIT 0, {}", list.len()));
        0
    } else {
        // get_children( post_parent ).
        sql.push_str(&format!(" AND post_parent = {id}"));
        match get("orderby").as_slice() {
            b"menu_order ID" => sql.push_str(&format!(" ORDER BY menu_order {order}, ID {order}")),
            _ => unordered = true,
        }
        id
    };
    if parent_check != 0 {
        // is_post_publicly_viewable() or read_post, and no password.
        let Some(parent) = crate::comments::get_post(ctx, parent_check)? else {
            return unsupported("gallery shortcode for a missing parent");
        };
        if field(&parent, "post_status") != b"publish"
            || !field(&parent, "post_password").is_empty()
        {
            return unsupported("gallery shortcode for non-public or protected parents");
        }
    }
    let attachments = ctx.query_rows(&sql)?;
    if attachments.is_empty() {
        return Ok(Vec::new());
    }
    if unordered {
        return unsupported("gallery shortcode orderings");
    }
    if ctx
        .feed_state()
        .wp_query
        .as_ref()
        .is_some_and(|q| q.flags.is_feed)
    {
        // is_feed(): one attachment link (or image) per line.
        let link = get("link");
        let mut output = b"\n".to_vec();
        for attachment in &attachments {
            if !empty(&link) {
                if link == b"none" {
                    // wp_get_attachment_image( ..., $attr ) with the shortcode's
                    // own attributes as image attributes.
                    return unsupported("feed galleries without links");
                }
                output.extend(attachment_link(ctx, attachment, &get("size"), false, &[])?);
            } else {
                output.extend(attachment_link(ctx, attachment, &get("size"), true, &[])?);
            }
            output.push(b'\n');
        }
        return Ok(output);
    }
    let columns = Value::String(get("columns")).to_int();
    let size = get("size");
    let size_class = crate::query_loop::sanitize_html_class(ctx, &size, b"")?;
    let selector = format!("gallery-{instance}");
    let mut out = format!(
        "<div id='{selector}' class='gallery galleryid-{id} gallery-columns-{columns} gallery-size-{}'>",
        String::from_utf8_lossy(&size_class)
    )
    .into_bytes();
    let link = get("link");
    for attachment in &attachments {
        let att_id = Value::String(field(attachment, "ID")).to_int();
        let excerpt = field(attachment, "post_excerpt");
        let attr: Vec<(Vec<u8>, Vec<u8>)> = if trim(&excerpt).is_empty() {
            Vec::new()
        } else {
            vec![(
                b"aria-describedby".to_vec(),
                format!("{selector}-{att_id}").into_bytes(),
            )]
        };
        let image_output = if !empty(&link) && link == b"file" {
            attachment_link(ctx, attachment, &size, false, &attr)?
        } else if !empty(&link) && link == b"none" {
            crate::attachment::wp_get_attachment_image(ctx, att_id, &size, &attr, false)?
        } else {
            attachment_link(ctx, attachment, &size, true, &attr)?
        };
        let meta = crate::attachment::wp_get_attachment_metadata(ctx, att_id)?;
        let orientation = match meta
            .as_ref()
            .map(|m| (m.get(&key("height")), m.get(&key("width"))))
        {
            Some((Some(h), Some(w))) => {
                if h.to_int() > w.to_int() {
                    "portrait"
                } else {
                    "landscape"
                }
            }
            _ => "",
        };
        out.extend(b"<figure class='gallery-item'>");
        out.extend(
            format!("\n\t\t\t<div class='gallery-icon {orientation}'>\n\t\t\t\t").as_bytes(),
        );
        out.extend(&image_output);
        out.extend(b"\n\t\t\t</div>");
        if !trim(&excerpt).is_empty() {
            let caption = wprs_formatting::texturize::wptexturize(ctx, &excerpt)
                .map_err(|e| ThemeError::Unsupported(format!("{e:?}")))?;
            out.extend(
                format!(
                    "\n\t\t\t\t<figcaption class='wp-caption-text gallery-caption' id='{selector}-{att_id}'>\n\t\t\t\t"
                )
                .as_bytes(),
            );
            out.extend(&caption);
            out.extend(b"\n\t\t\t\t</figcaption>");
        }
        out.extend(b"</figure>");
    }
    out.extend(b"\n\t\t</div>\n");
    Ok(out)
}

/// wp_get_attachment_link( $id, $size, $permalink, false, false, $attr ).
pub(crate) fn attachment_link<C: ThemeContext>(
    ctx: &mut C,
    attachment: &Row,
    size: &[u8],
    permalink: bool,
    attr: &[(Vec<u8>, Vec<u8>)],
) -> Result<Vec<u8>, ThemeError> {
    let id = Value::String(field(attachment, "ID")).to_int();
    let Some(file_url) = crate::attachment::wp_get_attachment_url(ctx, id)? else {
        return Ok(b"Missing Attachment".to_vec());
    };
    let url = if permalink {
        wprs_feeds::permalinks::get_attachment_link(ctx, attachment)?
    } else {
        file_url
    };
    let mut link_text = if !size.is_empty() && size != b"none" {
        crate::attachment::wp_get_attachment_image(ctx, id, size, attr, false)?
    } else {
        Vec::new()
    };
    if trim(&link_text).is_empty() {
        link_text = field(attachment, "post_title");
    }
    if trim(&link_text).is_empty() {
        return unsupported("attachment links named after the file");
    }
    let href = content::esc_url(ctx, &url)?;
    let mut out = b"<a href='".to_vec();
    out.extend(&href);
    out.extend(b"'>");
    out.extend(&link_text);
    out.extend(b"</a>");
    Ok(out)
}
