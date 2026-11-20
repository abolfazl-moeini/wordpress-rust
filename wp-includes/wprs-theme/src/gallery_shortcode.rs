//! media.php::gallery_shortcode for the html5 gallery markup of block
//! themes, with post-template.php::wp_get_attachment_link.
//!
//! Array sizes, feeds without links and the filters below refuse.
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

fn id_array(ids: &[i64]) -> Value {
    let mut out = PhpArray::new();
    for (i, id) in ids.iter().enumerate() {
        out.insert(Key::Int(i as i64), Value::Int(*id));
    }
    Value::Array(out)
}

/// tag_escape(): strtolower( preg_replace( '/[^a-zA-Z0-9_:]/', '', $tag ) ).
fn tag_escape(tag: &[u8]) -> String {
    tag.iter()
        .filter(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b':'))
        .map(|b| b.to_ascii_lowercase() as char)
        .collect()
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
    if matches!(atts.get(&key("size")), Some(Value::Array(_))) {
        return unsupported("gallery shortcode array sizes");
    }
    let include = get("include");
    let exclude = get("exclude");
    // get_posts( $args ) / get_children( $args ): WP_Query with get_posts'
    // forced arguments; a missing order or orderby is left to WP_Query.
    let mut vars = PhpArray::new();
    vars.insert(key("numberposts"), Value::Int(-1));
    vars.insert(key("post_status"), text(b"inherit"));
    vars.insert(key("post_type"), text(b"attachment"));
    vars.insert(key("post_mime_type"), text(b"image"));
    vars.insert(key("order"), text(&get("order")));
    vars.insert(key("orderby"), text(&get("orderby")));
    vars.insert(key("ignore_sticky_posts"), Value::Bool(true));
    vars.insert(key("no_found_rows"), Value::Bool(true));
    let parent_check = if !empty(&include) {
        let list = id_list(&include);
        if list.is_empty() {
            return Ok(Vec::new());
        }
        vars.insert(key("posts_per_page"), Value::Int(list.len() as i64));
        vars.insert(key("post__in"), id_array(&list));
        0
    } else {
        vars.insert(key("posts_per_page"), Value::Int(-1));
        vars.insert(key("post_parent"), Value::Int(id));
        if !empty(&exclude) {
            vars.insert(key("post__not_in"), id_array(&id_list(&exclude)));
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
    let mut query = wprs_query::wp_query::WpQuery::default();
    query.query(ctx, vars)?;
    let attachments = query.posts;
    if attachments.is_empty() {
        return Ok(Vec::new());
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
    let valid_tags = wprs_formatting::kses::allowed_html_post(ctx)
        .map_err(|e| ThemeError::Unsupported(format!("{e:?}")))?;
    let tag_for = |name: &str, fallback: &str| {
        let tag = tag_escape(&get(name));
        if valid_tags
            .get(&Key::String(tag.clone().into_bytes()))
            .is_some_and(|v| !matches!(v, Value::Null))
        {
            tag
        } else {
            fallback.to_string()
        }
    };
    let itemtag = tag_for("itemtag", "dl");
    let captiontag = tag_for("captiontag", "dd");
    let icontag = tag_for("icontag", "dt");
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
        out.extend(format!("<{itemtag} class='gallery-item'>").as_bytes());
        out.extend(
            format!("\n\t\t\t<{icontag} class='gallery-icon {orientation}'>\n\t\t\t\t").as_bytes(),
        );
        out.extend(&image_output);
        out.extend(format!("\n\t\t\t</{icontag}>").as_bytes());
        if !trim(&excerpt).is_empty() {
            let caption = wprs_formatting::texturize::wptexturize(ctx, &excerpt)
                .map_err(|e| ThemeError::Unsupported(format!("{e:?}")))?;
            out.extend(
                format!(
                    "\n\t\t\t\t<{captiontag} class='wp-caption-text gallery-caption' id='{selector}-{att_id}'>\n\t\t\t\t"
                )
                .as_bytes(),
            );
            out.extend(&caption);
            out.extend(format!("\n\t\t\t\t</{captiontag}>").as_bytes());
        }
        out.extend(format!("</{itemtag}>").as_bytes());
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
