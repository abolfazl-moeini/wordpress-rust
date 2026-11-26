//! Small HTML helpers from pinned `wp-admin/includes/media.php`.

use super::{Result, page};
use crate::{Ctx, login};
use wprs_php::{Key, PhpArray, Value};

/// `media_upload_text_after()`.
pub(crate) fn media_upload_text_after() -> Vec<u8> {
    Vec::new()
}

/// `media_upload_html_bypass()` (echoed output).
pub(crate) fn media_upload_html_bypass() -> Vec<u8> {
    b"\t<p class=\"upload-html-bypass hide-if-no-js\">\n\tYou are using the browser&#8217;s built-in file uploader. The WordPress uploader includes multiple file selection and drag and drop capability. <button type=\"button\" class=\"button-link\">Switch to the multi-file uploader</button>.\t</p>\n\t".to_vec()
}

/// `media_upload_flash_bypass()` (echoed output).
pub(crate) fn media_upload_flash_bypass() -> Vec<u8> {
    b"\t<p class=\"upload-flash-bypass\">\n\tYou are using the multi-file uploader. Problems? Try the <button type=\"button\" class=\"button-link\">browser uploader</button> instead.\t</p>\n\t".to_vec()
}

/// `wp_caption_input_textarea( $edit_post )`.
pub(crate) fn wp_caption_input_textarea(post_id: i64, post_excerpt: &[u8]) -> Vec<u8> {
    let name = format!("attachments[{post_id}][post_excerpt]");
    let mut out = format!("<textarea name=\"{name}\" id=\"{name}\">").into_bytes();
    out.extend_from_slice(post_excerpt);
    out.extend_from_slice(b"</textarea>");
    out
}

/// `image_align_input_fields( $post, $checked )`; `user_align` is the `align` user setting
/// (`get_user_setting( 'align', 'none' )`) used when `$checked` is empty.
pub(crate) fn image_align_input_fields(post_id: i64, checked: &Value, user_align: &str) -> Vec<u8> {
    let user_align = Value::String(user_align.as_bytes().to_vec());
    let checked = if checked.to_bool() {
        checked
    } else {
        &user_align
    };
    let alignments = [
        ("none", "None"),
        ("left", "Left"),
        ("center", "Center"),
        ("right", "Right"),
    ];
    let wanted = checked.to_string_bytes();
    let checked = if alignments
        .iter()
        .any(|(n, _)| n.as_bytes() == wanted.as_slice())
    {
        String::from_utf8_lossy(&wanted).into_owned()
    } else {
        "none".to_owned()
    };
    let output: Vec<String> = alignments
        .iter()
        .map(|(name, label)| {
            format!(
                "<input type='radio' name='attachments[{post_id}][align]' id='image-align-{name}-{post_id}' value='{name}'{} /><label for='image-align-{name}-{post_id}' class='align image-align-{name}-label'>{label}</label>",
                if checked == *name { " checked='checked'" } else { "" }
            )
        })
        .collect();
    output.join("\n").into_bytes()
}

/// `get_upload_iframe_src( $type, $post_id, $tab )`; `global_post_id` is `$post_ID`.
pub(crate) fn get_upload_iframe_src(
    ctx: &mut Ctx,
    kind: &Value,
    post_id: &Value,
    tab: &Value,
    global_post_id: i64,
) -> Result<Vec<u8>> {
    let post_id = if post_id.to_bool() {
        post_id.to_int()
    } else {
        global_post_id
    };
    let admin = login::admin_url(ctx, "media-upload.php", "admin")?;
    let mut src = login::add_query_arg(ctx, &[("post_id", Value::Int(post_id))], &admin)?;
    if kind.to_bool() && !matches!(kind, Value::String(s) if s == b"media") {
        src = login::add_query_arg(ctx, &[("type", kind.clone())], &src)?;
    }
    if tab.to_bool() {
        src = login::add_query_arg(ctx, &[("tab", tab.clone())], &src)?;
    }
    let mut hook = kind.to_string_bytes();
    hook.extend_from_slice(b"_upload_iframe_src");
    let filtered = wprs_hooks::apply_filters(
        ctx,
        &String::from_utf8_lossy(&hook),
        Value::String(src),
        &[],
    )
    .to_string_bytes();
    login::add_query_arg(ctx, &[("TB_iframe", Value::Bool(true))], &filtered)
}

/// `image_size_input_fields( $post, $check )`; `user_imgsize` is `get_user_setting( 'imgsize', 'medium' )`.
pub(crate) fn image_size_input_fields(
    ctx: &mut Ctx,
    post_id: i64,
    check: &Value,
    user_imgsize: &[u8],
) -> Result<Value> {
    let mut defaults = PhpArray::new();
    for (name, label) in [
        ("thumbnail", "Thumbnail"),
        ("medium", "Medium"),
        ("large", "Large"),
        ("full", "Full Size"),
    ] {
        defaults.insert(
            Key::from_bytes(name.as_bytes().to_vec()),
            Value::String(label.as_bytes().to_vec()),
        );
    }
    let names =
        wprs_hooks::apply_filters(ctx, "image_size_names_choose", Value::Array(defaults), &[]);
    let mut check = if check.to_bool() {
        check.clone()
    } else {
        Value::String(user_imgsize.to_vec())
    };
    let Value::Array(names) = names else {
        return Err("image_size_names_choose filter result that is not an array".to_owned());
    };
    let mut output: Vec<Vec<u8>> = Vec::new();
    for (key, label) in names.iter() {
        let size_value = match key {
            Key::Int(i) => Value::Int(*i),
            Key::String(s) => Value::String(s.clone()),
        };
        let size = size_value.to_string_bytes();
        let downsize = wprs_theme::attachment::image_downsize_info(ctx, post_id, &size)
            .map_err(|e| format!("{e:?}"))?;
        let mut checked = "";
        let enabled = downsize.as_ref().is_some_and(|d| d.3) || size == b"full";
        let css_id = format!("image-size-{}-{post_id}", String::from_utf8_lossy(&size));
        if size_value == check {
            if enabled {
                checked = " checked='checked'";
            } else {
                check = Value::String(Vec::new());
            }
        } else if !check.to_bool() && enabled && size != b"thumbnail" {
            check = size_value.clone();
            checked = " checked='checked'";
        }
        let size_text = String::from_utf8_lossy(&size).into_owned();
        let mut html = format!(
            "<div class='image-size-item'><input type='radio' {}name='attachments[{post_id}][image-size]' id='{css_id}' value='{size_text}'{checked} />",
            if enabled { "" } else { " disabled='disabled'" }
        )
        .into_bytes();
        html.extend_from_slice(format!("<label for='{css_id}'>").as_bytes());
        html.extend_from_slice(&label.to_string_bytes());
        html.extend_from_slice(b"</label>");
        if enabled {
            let (w, h) = downsize.as_ref().map_or((0, 0), |d| (d.1, d.2));
            html.extend_from_slice(
                format!(" <label for='{css_id}' class='help'>({w}&nbsp;&times;&nbsp;{h})</label>")
                    .as_bytes(),
            );
        }
        html.extend_from_slice(b"</div>");
        output.push(html);
    }
    let mut out = PhpArray::new();
    out.insert(
        Key::from_bytes(b"label".to_vec()),
        Value::String(b"Size".to_vec()),
    );
    out.insert(
        Key::from_bytes(b"input".to_vec()),
        Value::String(b"html".to_vec()),
    );
    out.insert(
        Key::from_bytes(b"html".to_vec()),
        Value::String(output.join(&b'\n')),
    );
    Ok(Value::Array(out))
}

/// `image_link_input_fields( $post, $url_type )`; `user_urlbutton` is `get_user_setting( 'urlbutton', 'post' )`.
pub(crate) fn image_link_input_fields(
    ctx: &mut Ctx,
    post_id: i64,
    url_type: &Value,
    user_urlbutton: &[u8],
) -> Result<Vec<u8>> {
    let file = wprs_theme::attachment::wp_get_attachment_url(ctx, post_id)
        .map_err(|e| format!("{e:?}"))?
        .unwrap_or_default();
    let post = wprs_theme::comments::get_post(ctx, post_id)
        .map_err(|e| format!("{e:?}"))?
        .ok_or_else(|| "get_attachment_link for a missing post".to_owned())?;
    let link =
        wprs_feeds::permalinks::get_attachment_link(ctx, &post).map_err(|e| e.to_string())?;
    let url_type = if url_type.to_bool() {
        url_type.to_string_bytes()
    } else {
        user_urlbutton.to_vec()
    };
    let url: &[u8] = match url_type.as_slice() {
        b"file" => &file,
        b"post" => &link,
        _ => b"",
    };
    let mut out = format!(
        "\n\t<input type='text' class='text urlfield' name='attachments[{post_id}][url]' value='{}' /><br />\n\t<button type='button' class='button urlnone' data-link-url=''>None</button>\n\t<button type='button' class='button urlfile' data-link-url='{}'>File URL</button>\n\t<button type='button' class='button urlpost' data-link-url='{}'>Attachment Post URL</button>\n",
        page::esc_attr(ctx, url)?,
        page::esc_url(ctx, &file)?,
        page::esc_url(ctx, &link)?,
    )
    .into_bytes();
    out.shrink_to_fit();
    Ok(out)
}

/// `image_attachment_fields_to_edit( $form_fields, $post )`.
pub(crate) fn image_attachment_fields_to_edit(form_fields: Value) -> Value {
    form_fields
}

/// `media_single_attachment_fields_to_edit( $form_fields, $post )`.
pub(crate) fn media_single_attachment_fields_to_edit(form_fields: Value) -> Value {
    unset_keys(form_fields, &[b"url", b"align", b"image-size"])
}

/// `media_post_single_attachment_fields_to_edit( $form_fields, $post )`.
pub(crate) fn media_post_single_attachment_fields_to_edit(form_fields: Value) -> Value {
    unset_keys(form_fields, &[b"image_url"])
}

fn unset_keys(form_fields: Value, keys: &[&[u8]]) -> Value {
    match form_fields {
        Value::Array(mut array) => {
            for key in keys {
                array.remove(&Key::from_bytes(key.to_vec()));
            }
            Value::Array(array)
        }
        other => other,
    }
}

/// `media_upload_max_image_resize()` (echoed output); `upload_resize` is `get_user_setting( 'upload_resize' )`
/// and `can_manage_options` is `current_user_can( 'manage_options' )`.
pub(crate) fn media_upload_max_image_resize(
    ctx: &mut Ctx,
    upload_resize: bool,
    can_manage_options: bool,
) -> Result<Vec<u8>> {
    let checked = if upload_resize {
        " checked=\"true\""
    } else {
        ""
    };
    let (a, end) = if can_manage_options {
        let url = login::admin_url(ctx, "options-media.php", "admin")?;
        (
            format!(
                "<a href=\"{}\" target=\"_blank\">",
                page::esc_url(ctx, &url)?
            ),
            "</a>",
        )
    } else {
        (String::new(), "")
    };
    let size = |ctx: &mut Ctx, name: &str| -> Result<i64> {
        wprs_options::get(ctx, name, Some(Value::String(b"1024".to_vec())))
            .map(|v| v.to_int())
            .map_err(|e| e.to_string())
    };
    let width = size(ctx, "large_size_w")?;
    let height = size(ctx, "large_size_h")?;
    Ok(format!(
        "\t<p class=\"hide-if-no-js\"><label>\n\t<input name=\"image_resize\" type=\"checkbox\" id=\"image_resize\" value=\"true\"{checked} />\n\tScale images to match the large size selected in {a}image options{end} ({width} &times; {height}).\t</label></p>\n\t"
    )
    .into_bytes())
}
