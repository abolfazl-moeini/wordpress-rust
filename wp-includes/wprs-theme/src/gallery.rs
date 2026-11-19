//! blocks/gallery.php::block_core_gallery_render for galleries of inner
//! image blocks: the unique gallery class and the
//! `--wp--style--unstable-gallery-gap` block-supports rule.
//!
//! Dynamic galleries (`dynamicContent`), `randomOrder` (shuffle()),
//! viewport (`@mobile`/`@tablet`) gaps and lightbox state refuse.
use crate::blocks::attribute;
use crate::widgets::unsupported;
use crate::{ThemeContext, ThemeError};
use serde_json::Value as Json;
use wprs_blocks::Block;
use wprs_html::tag_processor::TagProcessor;
use wprs_php::{Key, PhpArray, Value};

const FALLBACK_GAP: &str = "var( --wp--style--gallery-gap-default, var( --gallery-block--gutter-size, var( --wp--style--block-gap, 0.5em ) ) )";

/// serde_json to PHP for the global styles values read here.
fn php(value: &Json) -> Value {
    match value {
        Json::Null => Value::Null,
        Json::Bool(b) => Value::Bool(*b),
        Json::Number(n) => n
            .as_i64()
            .map_or_else(|| Value::Float(n.as_f64().unwrap_or(0.0)), Value::Int),
        Json::String(s) => Value::String(s.as_bytes().to_vec()),
        Json::Array(items) => {
            let mut array = PhpArray::new();
            for (i, item) in items.iter().enumerate() {
                array.insert(Key::Int(i as i64), php(item));
            }
            Value::Array(array)
        }
        Json::Object(map) => {
            let mut array = PhpArray::new();
            for (k, v) in map {
                array.insert(Key::from_bytes(k.as_bytes().to_vec()), php(v));
            }
            Value::Array(array)
        }
    }
}

/// block_core_gallery_get_column_gap_value.
fn column_gap(gap: &Value) -> Result<Vec<u8>, ThemeError> {
    let gap = match gap {
        Value::Array(gap) => gap
            .get(&Key::from_bytes(b"left".to_vec()))
            .filter(|v| !matches!(v, Value::Null))
            .cloned()
            .unwrap_or_else(|| Value::String(FALLBACK_GAP.as_bytes().to_vec())),
        other => other.clone(),
    };
    let gap = match gap {
        Value::String(s) => s,
        _ => Vec::new(),
    };
    // preg_match( '%[\\\(&=}]|/\*%', $gap ).
    let unsafe_value =
        gap.iter().any(|c| b"\\(&=}".contains(c)) || gap.windows(2).any(|w| w == b"/*");
    let mut gap = if Value::String(gap.clone()).to_bool() && unsafe_value {
        None
    } else {
        Some(gap)
    };
    if let Some(value) = &gap
        && let Some(at) = value.windows(19).position(|w| w == b"var:preset|spacing|")
    {
        let _ = at;
        let index = value.iter().rposition(|c| *c == b'|').map_or(0, |i| i + 1);
        let slug = crate::style_engine::kebab_case(&value[index..])?;
        gap = Some([b"var(--wp--preset--spacing--".as_slice(), &slug, b")"].concat());
    }
    let column = match gap {
        Some(value) if !value.is_empty() => value,
        _ => FALLBACK_GAP.as_bytes().to_vec(),
    };
    Ok(if column == b"0" {
        b"0px".to_vec()
    } else {
        column
    })
}

fn has_block_gap(style: Option<&Value>) -> bool {
    match style {
        Some(Value::Array(style)) => matches!(
            style.get(&Key::from_bytes(b"spacing".to_vec())),
            Some(Value::Array(spacing)) if spacing.get(&Key::from_bytes(b"blockGap".to_vec())).is_some()
        ),
        _ => false,
    }
}

pub fn render<C: ThemeContext>(
    ctx: &mut C,
    block: &Block,
    content: &[u8],
) -> Result<Vec<u8>, ThemeError> {
    if attribute(block, &["dynamicContent"])
        .is_some_and(|v| !matches!(v, Value::Null) && v.to_bool())
    {
        return unsupported("dynamic gallery content");
    }
    let style = match attribute(block, &["style"]) {
        Some(Value::Array(style)) => style.clone(),
        _ => PhpArray::new(),
    };
    ctx.theme_state().unique_id += 1;
    let class = format!("wp-block-gallery-{}", ctx.theme_state().unique_id);
    let mut tags = TagProcessor::new(content.to_vec());
    tags.next_tag(None);
    tags.add_class(class.as_bytes());

    let data = crate::global_styles::data(ctx)?;
    let global = &data["styles"]["blocks"]["core/gallery"];
    let global_gap = match global["spacing"].get("blockGap") {
        Some(gap) => php(gap),
        None => Value::String(FALLBACK_GAP.as_bytes().to_vec()),
    };
    let block_has_gap = has_block_gap(Some(&Value::Array(style.clone())));
    let gap = if block_has_gap {
        registry_get(&style, &["spacing", "blockGap"])
    } else {
        global_gap
    };
    let gap = column_gap(&gap)?;
    if !data["settings"]["viewport"].is_null() {
        return unsupported("gallery viewport settings");
    }
    for breakpoint in ["@mobile", "@tablet"] {
        let viewport = style.get(&Key::from_bytes(breakpoint.as_bytes().to_vec()));
        let global_viewport = global[breakpoint]["spacing"].is_object()
            && global[breakpoint]["spacing"].get("blockGap").is_some();
        if has_block_gap(viewport) || (!block_has_gap && global_viewport) {
            return unsupported("gallery viewport gaps");
        }
    }
    crate::style_engine::store_rule(
        ctx,
        &format!(".wp-block-gallery.{class}"),
        &[(b"--wp--style--unstable-gallery-gap".to_vec(), gap)],
    )?;
    let updated = tags.get_updated_html();
    if attribute(block, &["randomOrder"]).is_some_and(|v| !matches!(v, Value::Null) && v.to_bool())
    {
        return unsupported("gallery randomOrder (shuffle)");
    }
    Ok(updated)
}

fn registry_get(array: &PhpArray, path: &[&str]) -> Value {
    wprs_blocks::registry::array_get(array, path)
        .cloned()
        .unwrap_or(Value::Null)
}

/// The `[gallery]` shortcode: media.php::gallery_shortcode for block themes
/// (html5 gallery support). `exclude`, other orderby values, array sizes,
/// filters on the output and custom tags refuse.
pub fn shortcode<C: ThemeContext>(ctx: &mut C, attr: &PhpArray) -> Result<Vec<u8>, ThemeError> {
    use wprs_feeds::content;
    let post = ctx.feed_state().post.clone();
    // static $instance.
    ctx.theme_state().gallery_instance += 1;
    let instance = ctx.theme_state().gallery_instance;
    let get = |a: &PhpArray, name: &str| a.get(&Key::from_bytes(name.as_bytes().to_vec())).cloned();
    let mut attr = attr.clone();
    if get(&attr, "ids").is_some_and(|v| v.to_bool()) {
        if !get(&attr, "orderby").is_some_and(|v| v.to_bool()) {
            attr.insert(
                Key::from_bytes(b"orderby".to_vec()),
                Value::String(b"post__in".to_vec()),
            );
        }
        let ids = get(&attr, "ids").unwrap_or(Value::Null);
        attr.insert(Key::from_bytes(b"include".to_vec()), ids);
    }
    for hook in ["post_gallery", "gallery_style", "use_default_gallery_style"] {
        if ctx.hooks().has(hook, None, None).to_bool() {
            return unsupported(format!("{hook} callbacks"));
        }
    }
    if !ctx.is_block_theme() {
        return unsupported("gallery shortcode HTML5 support of classic themes");
    }
    let s = |v: &str| Value::String(v.as_bytes().to_vec());
    let mut pairs = PhpArray::new();
    for (name, value) in [
        ("order", s("ASC")),
        ("orderby", s("menu_order ID")),
        (
            "id",
            Value::Int(post.as_ref().map_or(0, wprs_query::wp_query::post_id)),
        ),
        ("itemtag", s("figure")),
        ("icontag", s("div")),
        ("captiontag", s("figcaption")),
        ("columns", Value::Int(3)),
        ("size", s("thumbnail")),
        ("include", s("")),
        ("exclude", s("")),
        ("link", s("")),
    ] {
        pairs.insert(Key::from_bytes(name.as_bytes().to_vec()), value);
    }
    let atts = wprs_feeds::content::shortcodes::shortcode_atts(ctx, pairs, &attr, "gallery")?;
    let att = |name: &str| get(&atts, name).unwrap_or(Value::Null);
    let string = |v: Value, what: &str| -> Result<Vec<u8>, ThemeError> {
        match v {
            Value::String(s) => Ok(s),
            Value::Int(n) => Ok(n.to_string().into_bytes()),
            _ => unsupported(format!("non-string gallery {what}")),
        }
    };
    let id = att("id").to_int();
    let prefix = ctx.table_prefix();
    let order = string(att("order"), "order")?.to_ascii_uppercase();
    let order = if order == b"ASC" { "ASC" } else { "DESC" };
    let orderby = string(att("orderby"), "orderby")?;
    let base = format!(
        "SELECT * FROM {prefix}posts WHERE post_type = 'attachment' AND post_status = 'inherit' AND post_mime_type LIKE 'image/%'"
    );
    let mut post_parent_id = 0;
    let attachments = if att("include").to_bool() {
        // get_posts( include ): wp_parse_id_list into post__in.
        let include = string(att("include"), "include")?;
        let mut ids: Vec<i64> = Vec::new();
        for part in include.split(|c| matches!(c, b' ' | b',' | b'\t' | b'\n' | b'\r')) {
            if part.is_empty() {
                continue;
            }
            let n = Value::String(part.to_vec()).to_int().abs();
            if !ids.contains(&n) {
                ids.push(n);
            }
        }
        if ids.is_empty() {
            Vec::new()
        } else {
            let list = ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
            let order_sql = match orderby.as_slice() {
                b"post__in" => format!(" ORDER BY FIELD( {prefix}posts.ID, {list} )"),
                b"menu_order ID" => {
                    format!(" ORDER BY {prefix}posts.menu_order {order}, {prefix}posts.ID {order}")
                }
                // ORDER BY RAND(): only an order of fewer than two images
                // is reproducible.
                b"rand" => String::new(),
                _ => return unsupported("gallery orderby values"),
            };
            let rows = ctx.query_rows(&format!(
                "{base} AND {prefix}posts.ID IN ({list}){order_sql} LIMIT 0, {}",
                ids.len()
            ))?;
            if orderby == b"rand" && rows.len() > 1 {
                return unsupported("random gallery order");
            }
            rows
        }
    } else if att("exclude").to_bool() {
        return unsupported("gallery exclude lists");
    } else {
        if id <= 0 {
            return unsupported("galleries of unattached images");
        }
        post_parent_id = id;
        if orderby != b"menu_order ID" {
            return unsupported("gallery orderby values");
        }
        ctx.query_rows(&format!(
            "{base} AND post_parent = {id} ORDER BY {prefix}posts.menu_order {order}, {prefix}posts.ID {order}"
        ))?
    };
    if post_parent_id != 0 {
        let parent = crate::comments::get_post(ctx, post_parent_id)?;
        let Some(parent) = parent else {
            return unsupported("galleries of missing posts");
        };
        let viewable = content::field(&parent, "post_status") == b"publish"
            && wprs_model::registry::post_type(&content::field(&parent, "post_type"))
                .is_some_and(wprs_model::registry::is_post_type_viewable);
        if !viewable {
            if ctx.current_user_id() != 0 {
                return unsupported("galleries of non-public posts for logged-in users");
            }
            return Ok(Vec::new());
        }
        if content::post_password_required(ctx, &parent) {
            return Ok(Vec::new());
        }
    }
    if attachments.is_empty() {
        return Ok(Vec::new());
    }
    let size = string(att("size"), "size")?;
    let link = string(att("link"), "link")?;
    let link = if link == b"0" { Vec::new() } else { link };
    if ctx
        .theme_state()
        .main
        .as_ref()
        .is_some_and(|m| m.flags.is_feed)
    {
        let mut output = b"\n".to_vec();
        for attachment in &attachments {
            output.extend(match link.as_slice() {
                // wp_get_attachment_image( $att_id, $size, false, $attr ) with
                // the shortcode attributes as image attributes.
                b"none" => return unsupported("feed galleries without links"),
                b"" => attachment_link(ctx, attachment, &size, true, &[])?,
                _ => attachment_link(ctx, attachment, &size, false, &[])?,
            });
            output.push(b'\n');
        }
        return Ok(output);
    }
    let tag = |name: &str| -> Result<Vec<u8>, ThemeError> {
        let value = string(get(&atts, name).unwrap_or(Value::Null), name)?;
        let value: Vec<u8> = value
            .to_ascii_lowercase()
            .into_iter()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b':' | b'-'))
            .collect();
        match value.as_slice() {
            b"figure" | b"div" | b"figcaption" | b"dl" | b"dt" | b"dd" | b"span" | b"p" => {
                Ok(value)
            }
            _ => unsupported("custom gallery tags"),
        }
    };
    let itemtag = tag("itemtag")?;
    let captiontag = tag("captiontag")?;
    let icontag = tag("icontag")?;
    let columns = att("columns").to_int();
    let selector = format!("gallery-{instance}");
    let size_class = crate::query_loop::sanitize_html_class(ctx, &size, b"")?;
    let mut output = format!(
        "<div id='{selector}' class='gallery galleryid-{id} gallery-columns-{columns} gallery-size-"
    )
    .into_bytes();
    output.extend(&size_class);
    output.extend(b"'>");
    for attachment in &attachments {
        let att_id = wprs_query::wp_query::post_id(attachment);
        let excerpt = content::field(attachment, "post_excerpt");
        let has_caption = !wprs_formatting::protocols::trim(&excerpt).is_empty();
        let image_attr: Vec<(Vec<u8>, Vec<u8>)> = if has_caption {
            vec![(
                b"aria-describedby".to_vec(),
                format!("{selector}-{att_id}").into_bytes(),
            )]
        } else {
            Vec::new()
        };
        let image_output = match link.as_slice() {
            b"file" => attachment_link(ctx, attachment, &size, false, &image_attr)?,
            b"none" => {
                crate::attachment::wp_get_attachment_image(ctx, att_id, &size, &image_attr, false)?
            }
            _ => attachment_link(ctx, attachment, &size, true, &image_attr)?,
        };
        let meta = crate::attachment::wp_get_attachment_metadata(ctx, att_id)?;
        let orientation: &[u8] = match meta.as_ref().map(|m| (get(m, "height"), get(m, "width"))) {
            Some((Some(h), Some(w))) if !matches!(h, Value::Null) && !matches!(w, Value::Null) => {
                if h.to_int() > w.to_int() {
                    b"portrait"
                } else {
                    b"landscape"
                }
            }
            _ => b"",
        };
        output.extend(b"<");
        output.extend(&itemtag);
        output.extend(b" class='gallery-item'>\n\t\t\t<");
        output.extend(&icontag);
        output.extend(b" class='gallery-icon ");
        output.extend(orientation);
        output.extend(b"'>\n\t\t\t\t");
        output.extend(&image_output);
        output.extend(b"\n\t\t\t</");
        output.extend(&icontag);
        output.extend(b">");
        if !captiontag.is_empty() && has_caption {
            output.extend(b"\n\t\t\t\t<");
            output.extend(&captiontag);
            output.extend(
                format!(
                    " class='wp-caption-text gallery-caption' id='{selector}-{att_id}'>\n\t\t\t\t"
                )
                .as_bytes(),
            );
            let texturized = wprs_formatting::texturize::wptexturize(ctx, &excerpt)
                .map_err(|e| ThemeError::Unsupported(format!("wptexturize: {e:?}")))?;
            output.extend(texturized);
            output.extend(b"\n\t\t\t\t</");
            output.extend(&captiontag);
            output.extend(b">");
        }
        output.extend(b"</");
        output.extend(&itemtag);
        output.extend(b">");
    }
    output.extend(b"\n\t\t</div>\n");
    Ok(output)
}

/// post-template.php::wp_get_attachment_link( $id, $size, $permalink, false, false, $attr ).
fn attachment_link<C: ThemeContext>(
    ctx: &mut C,
    attachment: &wprs_query::Row,
    size: &[u8],
    permalink: bool,
    attr: &[(Vec<u8>, Vec<u8>)],
) -> Result<Vec<u8>, ThemeError> {
    use wprs_feeds::content;
    for hook in [
        "wp_get_attachment_link_attributes",
        "wp_get_attachment_link",
    ] {
        if ctx.hooks().has(hook, None, None).to_bool() {
            return unsupported(format!("{hook} callbacks"));
        }
    }
    let id = wprs_query::wp_query::post_id(attachment);
    let Some(file_url) = crate::attachment::wp_get_attachment_url(ctx, id)? else {
        return Ok(b"Missing Attachment".to_vec());
    };
    let url = if permalink {
        wprs_feeds::permalinks::get_attachment_link(ctx, attachment)?
    } else {
        file_url
    };
    let mut text = if !size.is_empty() && size != b"none" {
        crate::attachment::wp_get_attachment_image(ctx, id, size, attr, false)?
    } else {
        Vec::new()
    };
    if wprs_formatting::protocols::trim(&text).is_empty() {
        text = content::field(attachment, "post_title");
    }
    if wprs_formatting::protocols::trim(&text).is_empty() {
        return unsupported("attachment links named after their file");
    }
    let href = content::esc_url(ctx, &url)?;
    Ok([b"<a href='".as_slice(), &href, b"'>", &text, b"</a>"].concat())
}
