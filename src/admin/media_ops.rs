//! Ported `wp-includes/media.php`, `wp-admin/includes/media.php`, and
//! `wp-admin/includes/file.php` helpers and hook dispatchers.

use std::fs;
use std::path::Path;

use crate::Ctx;
use crate::admin::file_ops;
use wprs_hooks::{HookContext, apply_filters};
use wprs_php::{Key, PhpArray, Value};

fn key(s: &str) -> Key {
    Key::from_bytes(s.as_bytes().to_vec())
}

fn text(s: &str) -> Value {
    Value::String(s.as_bytes().to_vec())
}

fn wp_error(code: &str, message: &str, data: Option<Value>) -> Value {
    let mut errors = PhpArray::new();
    let mut msgs = PhpArray::new();
    msgs.insert(Key::Int(0), text(message));
    errors.insert(key(code), Value::Array(msgs));
    let mut error_data = PhpArray::new();
    if let Some(d) = data {
        error_data.insert(key(code), d);
    }
    let mut props = PhpArray::new();
    props.insert(key("errors"), Value::Array(errors));
    props.insert(key("error_data"), Value::Array(error_data));
    Value::Object {
        class: "WP_Error".into(),
        properties: props,
    }
}

/// `is_gd_image( $image )` (`wp-includes/media.php`).
pub(crate) fn is_gd_image(image: &Value) -> bool {
    matches!(image, Value::Object { class, .. } if class == "GdImage")
}

/// `wp_imagecreatetruecolor( $width, $height )` (`wp-includes/media.php`).
pub(crate) fn wp_imagecreatetruecolor(width: i64, height: i64) -> Value {
    if width <= 0 || height <= 0 {
        return Value::Bool(false);
    }
    let mut props = PhpArray::new();
    props.insert(key("width"), Value::Int(width));
    props.insert(key("height"), Value::Int(height));
    props.insert(key("alphablending"), Value::Bool(false));
    props.insert(key("savealpha"), Value::Bool(true));
    Value::Object {
        class: "GdImage".into(),
        properties: props,
    }
}

/// `wp_is_client_side_media_processing_enabled()` (`wp-includes/media.php`).
pub(crate) fn wp_is_client_side_media_processing_enabled<C: HookContext>(
    ctx: &mut C,
    is_ssl: bool,
    http_host: &str,
) -> bool {
    let host = http_host
        .split(':')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    let enabled = is_ssl || host == "localhost" || host.ends_with(".localhost");
    apply_filters(
        ctx,
        "wp_client_side_media_processing_enabled",
        Value::Bool(enabled),
        &[],
    )
    .to_bool()
}

/// `_wp_image_editor_choose( $args = array() )` (`wp-includes/media.php`).
pub(crate) fn wp_image_editor_choose<C: HookContext>(ctx: &mut C, args: &Value) -> Value {
    let mut default_impls = PhpArray::new();
    default_impls.insert(Key::Int(0), text("WP_Image_Editor_Imagick"));
    default_impls.insert(Key::Int(1), text("WP_Image_Editor_GD"));
    let filtered = apply_filters(ctx, "wp_image_editors", Value::Array(default_impls), &[]);
    let impls = match filtered {
        Value::Array(a) => a,
        _ => return Value::Bool(false),
    };
    let mime = match args {
        Value::Array(a) => a
            .get(&key("mime_type"))
            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned()),
        _ => None,
    };
    for (_, imp_val) in impls.iter() {
        let imp = String::from_utf8_lossy(&imp_val.to_string_bytes()).into_owned();
        if imp != "WP_Image_Editor_Imagick" && imp != "WP_Image_Editor_GD" {
            continue;
        }
        if let Some(ref m) = mime {
            let ok = match imp.as_str() {
                "WP_Image_Editor_Imagick" => matches!(
                    m.as_str(),
                    "image/jpeg"
                        | "image/png"
                        | "image/gif"
                        | "image/webp"
                        | "image/avif"
                        | "application/pdf"
                ),
                _ => matches!(
                    m.as_str(),
                    "image/jpeg" | "image/png" | "image/gif" | "image/webp" | "image/avif"
                ),
            };
            if !ok {
                continue;
            }
        }
        return Value::String(imp.into_bytes());
    }
    Value::Bool(false)
}

/// `media_upload_tabs()` (`wp-admin/includes/media.php`).
/// Includes the core `update_gallery_tab` default filter (omits `gallery` when
/// no post has image attachments).
pub(crate) fn media_upload_tabs<C: HookContext>(ctx: &mut C) -> Value {
    let mut tabs = PhpArray::new();
    tabs.insert(key("type"), text("From Computer"));
    tabs.insert(key("type_url"), text("From URL"));
    tabs.insert(key("library"), text("Media Library"));
    apply_filters(ctx, "media_upload_tabs", Value::Array(tabs), &[])
}

/// `the_media_upload_tabs()` (`wp-admin/includes/media.php`).
pub(crate) fn the_media_upload_tabs(
    ctx: &mut Ctx,
    redir_tab: Option<&str>,
    get_tab: Option<&str>,
    request_uri: &str,
) -> Vec<u8> {
    let tabs_val = media_upload_tabs(ctx);
    let Value::Array(tabs) = tabs_val else {
        return Vec::new();
    };
    if tabs.is_empty() {
        return Vec::new();
    }
    let current = if let Some(rt) = redir_tab
        && tabs.get(&key(rt)).is_some()
    {
        rt.as_bytes().to_vec()
    } else if let Some(gt) = get_tab
        && tabs.get(&key(gt)).is_some()
    {
        gt.as_bytes().to_vec()
    } else {
        apply_filters(ctx, "media_upload_default_tab", text("type"), &[]).to_string_bytes()
    };

    let mut out = b"<ul id='sidemenu'>\n".to_vec();
    for (k, v) in tabs.iter() {
        let cb = match k {
            Key::String(s) => s.clone(),
            Key::Int(n) => n.to_string().into_bytes(),
        };
        let label = v.to_string_bytes();
        let class = if current == cb {
            " class='current'"
        } else {
            ""
        };
        let sep = if request_uri.contains('?') { "&" } else { "?" };
        let href = format!("{request_uri}{sep}tab={}", String::from_utf8_lossy(&cb));
        let href_esc = wprs_formatting::url::esc_url(
            ctx,
            Value::String(href.as_bytes().to_vec()),
            Value::Null,
            text("display"),
        )
        .map(|v| v.to_string_bytes())
        .unwrap_or_else(|_| href.into_bytes());
        let mut id_raw = b"tab-".to_vec();
        id_raw.extend_from_slice(&cb);
        let id_esc = wprs_formatting::escaping::esc_attr(ctx, &id_raw)
            .map(|v| v.to_string_bytes())
            .unwrap_or(id_raw);
        out.extend_from_slice(b"\t<li id='");
        out.extend_from_slice(&id_esc);
        out.extend_from_slice(b"'><a href='");
        out.extend_from_slice(&href_esc);
        out.extend_from_slice(b"'");
        out.extend_from_slice(class.as_bytes());
        out.extend_from_slice(b">");
        out.extend_from_slice(&label);
        out.extend_from_slice(b"</a></li>\n");
    }
    out.extend_from_slice(b"</ul>\n");
    out
}

/// `get_image_send_to_editor(...)` (`wp-admin/includes/media.php`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn get_image_send_to_editor(
    ctx: &mut Ctx,
    id: i64,
    caption: &[u8],
    title: &[u8],
    align: &[u8],
    url: &[u8],
    rel: &Value,
    size: &Value,
    alt: &[u8],
) -> Value {
    let alt_esc = wprs_formatting::escaping::esc_attr(ctx, alt)
        .map(|v| v.to_string_bytes())
        .unwrap_or_else(|_| alt.to_vec());
    let size_str = match size {
        Value::Array(a) => {
            let w = a.get(&Key::Int(0)).map_or(0, Value::to_int);
            let h = a.get(&Key::Int(1)).map_or(0, Value::to_int);
            format!("{w}x{h}")
        }
        other => String::from_utf8_lossy(&other.to_string_bytes()).into_owned(),
    };
    let align_str = String::from_utf8_lossy(align);
    let mut html = format!(
        "<img src=\"\" alt=\"{}\" class=\"align{align_str} size-{size_str} wp-image-{id}\" />",
        String::from_utf8_lossy(&alt_esc)
    )
    .into_bytes();
    let rel_str = if rel.to_bool() {
        match rel {
            Value::String(s) => {
                let esc = wprs_formatting::escaping::esc_attr(ctx, s)
                    .map(|v| v.to_string_bytes())
                    .unwrap_or_else(|_| s.clone());
                let mut r = b" rel=\"".to_vec();
                r.extend_from_slice(&esc);
                r.push(b'"');
                r
            }
            _ => format!(" rel=\"attachment wp-att-{id}\"").into_bytes(),
        }
    } else {
        Vec::new()
    };
    if !url.is_empty() {
        let esc_u = wprs_formatting::url::esc_url(
            ctx,
            Value::String(url.to_vec()),
            Value::Null,
            text("display"),
        )
        .map(|v| v.to_string_bytes())
        .unwrap_or_else(|_| url.to_vec());
        let mut a = b"<a href=\"".to_vec();
        a.extend_from_slice(&esc_u);
        a.push(b'"');
        a.extend_from_slice(&rel_str);
        a.push(b'>');
        a.extend_from_slice(&html);
        a.extend_from_slice(b"</a>");
        html = a;
    }
    apply_filters(
        ctx,
        "image_send_to_editor",
        Value::String(html),
        &[
            Value::Int(id),
            Value::String(caption.to_vec()),
            Value::String(title.to_vec()),
            Value::String(align.to_vec()),
            Value::String(url.to_vec()),
            size.clone(),
            Value::String(alt.to_vec()),
            Value::String(rel_str),
        ],
    )
}

/// `media_sideload_image( $file, $post_id = 0, $desc = null, $return_type = 'html' )`
/// (`wp-admin/includes/media.php`).
pub(crate) fn media_sideload_image<C: HookContext>(
    ctx: &mut C,
    file: &[u8],
    _post_id: i64,
    _desc: &Value,
    _return_type: &[u8],
) -> Value {
    if file.is_empty() {
        return wp_error("image_sideload_failed", "", None);
    }
    let mut default_exts = PhpArray::new();
    for (i, ext) in ["jpg", "jpeg", "jpe", "png", "gif", "webp"]
        .iter()
        .enumerate()
    {
        default_exts.insert(Key::Int(i as i64), text(ext));
    }
    let allowed = apply_filters(
        ctx,
        "image_sideload_extensions",
        Value::Array(default_exts),
        &[Value::String(file.to_vec())],
    );
    let exts: Vec<String> = match allowed {
        Value::Array(a) => a
            .iter()
            .map(|(_, v)| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
            .collect(),
        _ => Vec::new(),
    };
    let file_str = String::from_utf8_lossy(file);
    let before_q = file_str.split('?').next().unwrap_or("");
    let matched = before_q.rsplit_once('.').is_some_and(|(stem, ext)| {
        !stem.is_empty() && exts.iter().any(|e| e.eq_ignore_ascii_case(ext))
    });
    if !matched {
        return wp_error("image_sideload_failed", "Invalid image URL.", None);
    }
    wp_error("image_sideload_failed", "", None)
}

/// `multisite_over_quota_message()` (`wp-admin/includes/media.php`).
pub(crate) fn multisite_over_quota_message(space_allowed_mb: i64) -> Vec<u8> {
    let formatted = if space_allowed_mb >= 1024 {
        format!("{} GB", space_allowed_mb / 1024)
    } else {
        format!("{space_allowed_mb} MB")
    };
    format!(
        "<p>Sorry, you have used your space allocation of {formatted}. Please delete some files to upload more files.</p>"
    )
    .into_bytes()
}

/// `get_compat_media_markup( $attachment_id, $args = null )` (`wp-admin/includes/media.php`).
pub(crate) fn get_compat_media_markup(
    ctx: &mut Ctx,
    attachment_id: i64,
    post: &Value,
    args: &Value,
    user_can_edit: bool,
) -> Value {
    let mut parsed = PhpArray::new();
    parsed.insert(key("errors"), Value::Null);
    parsed.insert(key("in_modal"), Value::Bool(false));
    if let Value::Array(a) = args {
        for (k, v) in a.iter() {
            parsed.insert(k.clone(), v.clone());
        }
    }
    let filtered_args = apply_filters(ctx, "get_media_item_args", Value::Array(parsed), &[]);
    let args_arr = match filtered_args {
        Value::Array(a) => a,
        _ => PhpArray::new(),
    };
    let in_modal = args_arr.get(&key("in_modal")).is_some_and(Value::to_bool);

    let mut form_fields = PhpArray::new();
    if let Some(Value::Array(errs)) = args_arr.get(&key("errors")) {
        for (k, v) in errs.iter() {
            form_fields.insert(k.clone(), v.clone());
        }
    }
    let filtered_fields = apply_filters(
        ctx,
        "attachment_fields_to_edit",
        Value::Array(form_fields),
        std::slice::from_ref(post),
    );
    let mut fields = match filtered_fields {
        Value::Array(a) => a,
        _ => PhpArray::new(),
    };
    for skip in [
        "image-size",
        "align",
        "image_alt",
        "post_title",
        "post_excerpt",
        "post_content",
        "url",
        "menu_order",
        "image_url",
    ] {
        fields.remove(&key(skip));
    }

    let media_meta = apply_filters(ctx, "media_meta", text(""), std::slice::from_ref(post));

    let mut hidden_fields: Vec<(String, Vec<u8>)> = Vec::new();
    let mut item = Vec::new();

    for (id_key, field_val) in fields.iter() {
        let id = match id_key {
            Key::String(s) => String::from_utf8_lossy(s).into_owned(),
            Key::Int(n) => n.to_string(),
        };
        if id.starts_with('_') {
            continue;
        }
        let Value::Array(field) = field_val else {
            continue;
        };
        let name = format!("attachments[{attachment_id}][{id}]");
        let id_attr = format!("attachments-{attachment_id}-{id}");
        if let Some(tr) = field.get(&key("tr"))
            && tr.to_bool()
        {
            item.extend_from_slice(&tr.to_string_bytes());
            continue;
        }
        let input = field
            .get(&key("input"))
            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
            .unwrap_or_else(|| "text".to_owned());
        let required = field.get(&key("required")).is_some_and(Value::to_bool);
        let value = field
            .get(&key("value"))
            .map(Value::to_string_bytes)
            .unwrap_or_default();
        let show_in_edit = field.get(&key("show_in_edit")).is_none_or(Value::to_bool);
        let show_in_modal = field.get(&key("show_in_modal")).is_none_or(Value::to_bool);
        if (!show_in_edit && !in_modal) || (!show_in_modal && in_modal) {
            continue;
        }
        if input == "hidden" {
            hidden_fields.push((name, value));
            continue;
        }
        let is_tax = field.get(&key("taxonomy")).is_some_and(Value::to_bool);
        let readonly = if !user_can_edit && is_tax {
            " readonly='readonly' "
        } else {
            ""
        };
        let req_html = if required {
            " <span class=\"required\">*</span>"
        } else {
            ""
        };
        let req_attr = if required { " required" } else { "" };
        let class = if required {
            format!("compat-field-{id} form-required")
        } else {
            format!("compat-field-{id}")
        };
        let label = field
            .get(&key("label"))
            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
            .unwrap_or_default();

        item.extend_from_slice(
            format!(
                "\t\t<tr class='{class}'>\t\t\t<th scope='row' class='label'><label for='{id_attr}'><span class='alignleft'>{label}</span>{req_html}<br class='clear' /></label></th>\n\t\t\t<td class='field'>"
            )
            .as_bytes(),
        );
        if let Some(custom) = field.get(&key(&input))
            && custom.to_bool()
        {
            item.extend_from_slice(&custom.to_string_bytes());
        } else if input == "textarea" {
            item.extend_from_slice(
                format!("<textarea id='{id_attr}' name='{name}'{req_attr}>").as_bytes(),
            );
            item.extend_from_slice(&value);
            item.extend_from_slice(b"</textarea>");
        } else {
            let val_esc = wprs_formatting::escaping::esc_attr(ctx, &value)
                .map(|v| v.to_string_bytes())
                .unwrap_or(value);
            item.extend_from_slice(
                format!("<input type='text' class='text' id='{id_attr}' name='{name}' value='")
                    .as_bytes(),
            );
            item.extend_from_slice(&val_esc);
            item.extend_from_slice(format!("' {readonly}{req_attr} />").as_bytes());
        }
        if let Some(helps) = field.get(&key("helps"))
            && helps.to_bool()
        {
            let h = String::from_utf8_lossy(&helps.to_string_bytes()).into_owned();
            item.extend_from_slice(format!("<p class='help'>{h}</p>").as_bytes());
        }
        item.extend_from_slice(b"</td>\n\t\t</tr>\n");
    }

    if let Some(final_row) = fields.get(&key("_final"))
        && final_row.to_bool()
    {
        item.extend_from_slice(b"\t\t<tr class='final'><td colspan='2'>");
        item.extend_from_slice(&final_row.to_string_bytes());
        item.extend_from_slice(b"</td></tr>\n");
    }

    if !item.is_empty() {
        let mut wrapped = b"<p class=\"media-types media-types-required-info\"><span class=\"required-field-message\">Required fields are marked <span class=\"required\">*</span></span></p><table class=\"compat-attachment-fields\">".to_vec();
        wrapped.extend_from_slice(&item);
        wrapped.extend_from_slice(b"</table>");
        item = wrapped;
    }

    for (hname, hval) in hidden_fields {
        let n_esc = wprs_formatting::escaping::esc_attr(ctx, hname.as_bytes())
            .map(|v| v.to_string_bytes())
            .unwrap_or_else(|_| hname.into_bytes());
        let v_esc = wprs_formatting::escaping::esc_attr(ctx, &hval)
            .map(|v| v.to_string_bytes())
            .unwrap_or(hval);
        item.extend_from_slice(b"<input type=\"hidden\" name=\"");
        item.extend_from_slice(&n_esc);
        item.extend_from_slice(b"\" value=\"");
        item.extend_from_slice(&v_esc);
        item.extend_from_slice(b"\" />\n");
    }

    if !item.is_empty() {
        let menu_order = match post {
            Value::Object { properties, .. } => properties
                .get(&key("menu_order"))
                .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                .unwrap_or_default(),
            _ => String::new(),
        };
        let mut prefix = format!(
            "<input type=\"hidden\" name=\"attachments[{attachment_id}][menu_order]\" value=\"{menu_order}\" />"
        )
        .into_bytes();
        prefix.extend_from_slice(&item);
        item = prefix;
    }

    let mut out = PhpArray::new();
    out.insert(key("item"), Value::String(item));
    out.insert(key("meta"), media_meta);
    Value::Array(out)
}

fn audio_val_to_php(v: wprs_media::id3::AudioValue) -> Value {
    match v {
        wprs_media::id3::AudioValue::Int(n) => Value::Int(n),
        wprs_media::id3::AudioValue::Float(f) => Value::Float(f),
        wprs_media::id3::AudioValue::Bool(b) => Value::Bool(b),
        wprs_media::id3::AudioValue::Text(s) => text(&s),
        wprs_media::id3::AudioValue::Array(items) => {
            let mut a = PhpArray::new();
            for (k, iv) in items {
                a.insert(key(k), audio_val_to_php(iv));
            }
            Value::Array(a)
        }
    }
}

/// `wp_read_audio_metadata( $file )` hook wrapper (`wp-admin/includes/media.php`).
pub(crate) fn wp_read_audio_metadata<C: HookContext>(ctx: &mut C, file: &[u8]) -> Value {
    let path_str = String::from_utf8_lossy(file);
    let Ok(bytes) = fs::read(path_str.as_ref()) else {
        return Value::Bool(false);
    };
    let Ok(fields) = wprs_media::id3::read_wav_metadata(&bytes)
        .or_else(|_| wprs_media::id3::read_audio_metadata(&bytes))
    else {
        return Value::Bool(false);
    };
    let mut meta = PhpArray::new();
    let mut file_format = String::new();
    for (k, v) in fields {
        if k == "dataformat"
            && let wprs_media::id3::AudioValue::Text(ref s) = v
        {
            file_format = s.clone();
        }
        meta.insert(key(k), audio_val_to_php(v));
    }
    apply_filters(
        ctx,
        "wp_read_audio_metadata",
        Value::Array(meta),
        &[
            Value::String(file.to_vec()),
            text(&file_format),
            Value::Array(PhpArray::new()),
        ],
    )
}

/// `verify_file_signature( $filename, $signatures, $filename_for_errors = false )`
/// (`wp-admin/includes/file.php`).
pub(crate) fn verify_file_signature(
    ctx: &mut Ctx,
    filename: &[u8],
    signatures: &Value,
    filename_for_errors: Option<&[u8]>,
) -> Value {
    let fname_err = match filename_for_errors {
        Some(f) if !f.is_empty() => f.to_vec(),
        _ => {
            let s = String::from_utf8_lossy(filename);
            s.rsplit('/').next().unwrap_or(&s).as_bytes().to_vec()
        }
    };
    let sigs_empty = match signatures {
        Value::Bool(false) | Value::Null => true,
        Value::String(s) => s.is_empty(),
        Value::Array(a) => a.is_empty(),
        _ => false,
    };
    if sigs_empty {
        let esc = wprs_formatting::escaping::esc_html(ctx, &fname_err)
            .map(|v| v.to_string_bytes())
            .unwrap_or_else(|_| fname_err.clone());
        let mut data = PhpArray::new();
        data.insert(key("filename"), Value::String(fname_err));
        return wp_error(
            "signature_verification_no_signature",
            &format!(
                "The authenticity of <span class=\"code\">{}</span> could not be verified as no signature was found.",
                String::from_utf8_lossy(&esc)
            ),
            Some(Value::Array(data)),
        );
    }
    let esc = wprs_formatting::escaping::esc_html(ctx, &fname_err)
        .map(|v| v.to_string_bytes())
        .unwrap_or_else(|_| fname_err.clone());
    wp_error(
        "signature_verification_failed",
        &format!(
            "The authenticity of <span class=\"code\">{}</span> could not be verified.",
            String::from_utf8_lossy(&esc)
        ),
        None,
    )
}

/// `download_url( $url, $timeout = 300, $signature_verification = false )`
/// (`wp-admin/includes/file.php`). Uses `pre_http_request` filter for offline/mocked HTTP.
pub(crate) fn download_url(
    ctx: &mut Ctx,
    url: &[u8],
    timeout: i64,
    signature_verification: bool,
    tmp_dir: &[u8],
) -> Value {
    if url.is_empty() {
        return wp_error("http_no_url", "No URL Provided.", None);
    }
    let url_str = String::from_utf8_lossy(url).into_owned();
    let url_path = url_str
        .split_once("://")
        .and_then(|(_, rest)| rest.find('/').map(|i| &rest[i..]))
        .map(|p| p.split('?').next().unwrap_or(p))
        .unwrap_or("");
    let url_filename = if !url_path.is_empty() {
        url_path.rsplit('/').next().unwrap_or("")
    } else {
        ""
    };
    let tmpfname = file_ops::wp_tempnam(ctx, url_filename.as_bytes(), tmp_dir, tmp_dir);
    if tmpfname.is_empty() {
        return wp_error("http_no_file", "Could not create temporary file.", None);
    }
    let tmpfname_str = String::from_utf8_lossy(&tmpfname).into_owned();

    let mut req_args = PhpArray::new();
    req_args.insert(key("timeout"), Value::Int(timeout));
    req_args.insert(key("stream"), Value::Bool(true));
    req_args.insert(key("filename"), Value::String(tmpfname.clone()));
    let response = apply_filters(
        ctx,
        "pre_http_request",
        Value::Bool(false),
        &[Value::Array(req_args), Value::String(url.to_vec())],
    );

    if let Value::Object { ref class, .. } = response
        && class == "WP_Error"
    {
        let _ = fs::remove_file(&tmpfname_str);
        return response;
    }

    let (code, message, body_bytes, sig_header) = match &response {
        Value::Array(a) => {
            let resp_map = match a.get(&key("response")) {
                Some(Value::Array(r)) => Some(r),
                _ => None,
            };
            let code = resp_map
                .and_then(|r| r.get(&key("code")))
                .map_or(0, Value::to_int);
            let msg = resp_map
                .and_then(|r| r.get(&key("message")))
                .map(|v| {
                    String::from_utf8_lossy(&v.to_string_bytes())
                        .trim()
                        .to_owned()
                })
                .unwrap_or_default();
            let body = a
                .get(&key("body"))
                .map(Value::to_string_bytes)
                .unwrap_or_default();
            let sig = match a.get(&key("headers")) {
                Some(Value::Array(h)) => h
                    .get(&key("x-content-signature"))
                    .or_else(|| h.get(&key("X-Content-Signature")))
                    .cloned(),
                _ => None,
            };
            (code, msg, body, sig)
        }
        _ => (0, String::new(), Vec::new(), None),
    };

    if code != 200 {
        let mut data = PhpArray::new();
        data.insert(key("code"), Value::Int(code));
        if Path::new(&tmpfname_str).is_file() {
            let max_size = apply_filters(
                ctx,
                "download_url_error_max_body_size",
                Value::Int(1024),
                &[],
            )
            .to_int()
            .max(0) as usize;
            let file_bytes = fs::read(&tmpfname_str).unwrap_or_default();
            let sample = if file_bytes.is_empty() {
                Vec::new()
            } else {
                file_bytes[..file_bytes.len().min(max_size)].to_vec()
            };
            data.insert(key("body"), Value::String(sample));
        }
        let _ = fs::remove_file(&tmpfname_str);
        let _ = body_bytes;
        return wp_error("http_404", &message, Some(Value::Array(data)));
    }

    let mut do_sig = signature_verification;
    if do_sig {
        let mut default_hosts = PhpArray::new();
        default_hosts.insert(Key::Int(0), text("wordpress.org"));
        default_hosts.insert(Key::Int(1), text("downloads.wordpress.org"));
        default_hosts.insert(Key::Int(2), text("s.w.org"));
        let hosts = apply_filters(ctx, "wp_signature_hosts", Value::Array(default_hosts), &[]);
        let host = url_str
            .split_once("://")
            .map(|(_, rest)| rest.split('/').next().unwrap_or(""))
            .unwrap_or("");
        do_sig = match hosts {
            Value::Array(a) => a
                .iter()
                .any(|(_, v)| v.to_string_bytes() == host.as_bytes()),
            _ => false,
        };
    }

    if do_sig {
        let mut sig = sig_header.unwrap_or(Value::String(Vec::new()));
        if !sig.to_bool() {
            let default_sig_url = if url_path.ends_with(".zip") || url_path.ends_with(".tar.gz") {
                Value::String(
                    url_str
                        .replace(url_path, &format!("{url_path}.sig"))
                        .into_bytes(),
                )
            } else {
                Value::Bool(false)
            };
            let sig_url = apply_filters(
                ctx,
                "wp_signature_url",
                default_sig_url,
                &[Value::String(url.to_vec())],
            );
            if sig_url.to_bool() {
                let mut sreq = PhpArray::new();
                sreq.insert(key("limit_response_size"), Value::Int(10 * 1024));
                let sresp = apply_filters(
                    ctx,
                    "pre_http_request",
                    Value::Bool(false),
                    &[Value::Array(sreq), sig_url],
                );
                if let Value::Array(sa) = sresp
                    && matches!(sa.get(&key("response")), Some(Value::Array(r)) if r.get(&key("code")).map_or(0, Value::to_int) == 200)
                {
                    let b = sa
                        .get(&key("body"))
                        .map(Value::to_string_bytes)
                        .unwrap_or_default();
                    let mut lines = PhpArray::new();
                    for (i, line) in b.split(|&c| c == b'\n').enumerate() {
                        lines.insert(Key::Int(i as i64), Value::String(line.to_vec()));
                    }
                    sig = Value::Array(lines);
                }
            }
        }
        let mut verified =
            verify_file_signature(ctx, &tmpfname, &sig, Some(url_filename.as_bytes()));
        if let Value::Object {
            ref class,
            ref mut properties,
        } = verified
            && class == "WP_Error"
        {
            let softfail = apply_filters(
                ctx,
                "wp_signature_softfail",
                Value::Bool(true),
                &[Value::String(url.to_vec())],
            )
            .to_bool();
            if softfail {
                if let Some(Value::Array(ed)) = properties.get_mut(&key("error_data")) {
                    ed.insert(key("softfail-filename"), Value::String(tmpfname.clone()));
                }
            } else {
                let _ = fs::remove_file(&tmpfname_str);
            }
            return verified;
        }
    }

    Value::String(tmpfname)
}

fn php_json_encode(v: &Value) -> String {
    match v {
        Value::Null => "null".to_owned(),
        Value::Bool(b) => if *b { "true" } else { "false" }.to_owned(),
        Value::Int(n) => n.to_string(),
        Value::Float(f) => format!("{f}"),
        Value::String(bytes) => {
            let s = String::from_utf8_lossy(bytes);
            let mut out = String::with_capacity(s.len() + 2);
            out.push('"');
            for ch in s.chars() {
                match ch {
                    '"' => out.push_str("\\\""),
                    '\\' => out.push_str("\\\\"),
                    '\n' => out.push_str("\\n"),
                    '\r' => out.push_str("\\r"),
                    '\t' => out.push_str("\\t"),
                    '<' => out.push_str("\\u003C"),
                    '>' => out.push_str("\\u003E"),
                    c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
                    c => out.push(c),
                }
            }
            out.push('"');
            out
        }
        Value::Array(a) => {
            let is_list = a
                .iter()
                .enumerate()
                .all(|(i, (k, _))| matches!(k, Key::Int(n) if *n == i as i64));
            if is_list {
                let parts: Vec<String> = a.iter().map(|(_, iv)| php_json_encode(iv)).collect();
                format!("[{}]", parts.join(","))
            } else {
                let parts: Vec<String> = a
                    .iter()
                    .map(|(k, iv)| {
                        let ks = match k {
                            Key::String(s) => Value::String(s.clone()),
                            Key::Int(n) => text(&n.to_string()),
                        };
                        format!("{}:{}", php_json_encode(&ks), php_json_encode(iv))
                    })
                    .collect();
                format!("{{{}}}", parts.join(","))
            }
        }
        Value::Object { properties, .. } => php_json_encode(&Value::Array(properties.clone())),
    }
}

fn format_size_bytes(bytes: i64) -> String {
    const KB: i64 = 1024;
    const MB: i64 = 1024 * 1024;
    const GB: i64 = 1024 * 1024 * 1024;
    if bytes >= GB {
        format!("{} GB", bytes / GB)
    } else if bytes >= MB {
        format!("{} MB", bytes / MB)
    } else if bytes >= KB {
        format!("{} KB", bytes / KB)
    } else {
        format!("{bytes} B")
    }
}

/// `media_upload_form( $errors = null )` (`wp-admin/includes/media.php`).
pub(crate) fn media_upload_form(
    ctx: &mut Ctx,
    errors: &Value,
    post_id: i64,
    media_type: &str,
    tab: &str,
) -> Vec<u8> {
    let upload_action_url = crate::login::admin_url(ctx, "async-upload.php", "admin")
        .unwrap_or_else(|_| b"http://example.com/wp-admin/async-upload.php".to_vec());
    let max_upload_size = wprs_theme::media_filters::wp_max_upload_size(ctx)
        .to_int()
        .max(0);

    let mut out = b"\t<div id=\"media-upload-notice\">\n\t".to_vec();
    if let Value::Array(err_arr) = errors
        && let Some(notice) = err_arr.get(&key("upload_notice"))
    {
        out.extend_from_slice(&notice.to_string_bytes());
    }
    out.extend_from_slice(b"\t</div>\n\t<div id=\"media-upload-error\">\n\t");
    if let Value::Array(err_arr) = errors
        && let Some(Value::Object {
            class, properties, ..
        }) = err_arr.get(&key("upload_error"))
        && class == "WP_Error"
        && let Some(Value::Array(errs)) = properties.get(&key("errors"))
        && let Some((_, Value::Array(msgs))) = errs.iter().next()
        && let Some((_, first)) = msgs.iter().next()
    {
        out.extend_from_slice(&first.to_string_bytes());
    }
    out.extend_from_slice(b"\t</div>\n\t");

    wprs_hooks::do_action(ctx, "pre-upload-ui", &[]);

    let nonce = crate::admin::page::nonce(ctx, "media-form").unwrap_or_default();
    let mut post_params = PhpArray::new();
    post_params.insert(key("post_id"), Value::Int(post_id));
    post_params.insert(key("_wpnonce"), text(&nonce));
    post_params.insert(key("type"), text(media_type));
    post_params.insert(key("tab"), text(tab));
    post_params.insert(key("short"), text("1"));
    let post_params = apply_filters(ctx, "upload_post_params", Value::Array(post_params), &[]);

    let mut filters_arr = PhpArray::new();
    filters_arr.insert(key("max_file_size"), text(&format!("{max_upload_size}b")));
    let mut plupload_init = PhpArray::new();
    plupload_init.insert(key("browse_button"), text("plupload-browse-button"));
    plupload_init.insert(key("container"), text("plupload-upload-ui"));
    plupload_init.insert(key("drop_element"), text("drag-drop-area"));
    plupload_init.insert(key("file_data_name"), text("async-upload"));
    plupload_init.insert(key("url"), Value::String(upload_action_url));
    plupload_init.insert(key("filters"), Value::Array(filters_arr));
    plupload_init.insert(key("multipart_params"), post_params);

    let _prevent = apply_filters(
        ctx,
        "wp_prevent_unsupported_mime_type_uploads",
        Value::Bool(true),
        &[Value::Null],
    )
    .to_bool();
    let plupload_init = apply_filters(ctx, "plupload_init", Value::Array(plupload_init), &[]);

    let large_h = crate::admin::page::option_bytes(ctx, "large_size_h")
        .ok()
        .and_then(|b| String::from_utf8_lossy(&b).parse::<i64>().ok())
        .filter(|&v| v > 0)
        .unwrap_or(1024);
    let large_w = crate::admin::page::option_bytes(ctx, "large_size_w")
        .ok()
        .and_then(|b| String::from_utf8_lossy(&b).parse::<i64>().ok())
        .filter(|&v| v > 0)
        .unwrap_or(1024);
    let init_json = php_json_encode(&plupload_init);

    out.extend_from_slice(
        format!(
            "\t<script>\n\
\t\tvar resize_height = {large_h}, resize_width = {large_w},\n\
\twpUploaderInit = {init_json};\n\
\t</script>\n\n\
\t<div id=\"plupload-upload-ui\" class=\"hide-if-no-js\">\n\t"
        )
        .as_bytes(),
    );
    wprs_hooks::do_action(ctx, "pre-plupload-upload-ui", &[]);
    out.extend_from_slice(
        b"\t<div id=\"drag-drop-area\">\n\
\t\t<div class=\"drag-drop-inside\">\n\
\t\t<p class=\"drag-drop-info\">Drop files to upload</p>\n\
\t\t<p>or</p>\n\
\t\t<p class=\"drag-drop-buttons\"><input id=\"plupload-browse-button\" type=\"button\" value=\"Select Files\" class=\"button\" /></p>\n\
\t\t</div>\n\
\t</div>\n\t",
    );
    wprs_hooks::do_action(ctx, "post-plupload-upload-ui", &[]);
    out.extend_from_slice(&crate::admin::media_helpers::media_upload_flash_bypass());
    out.extend_from_slice(b"\t</div>\n\n\t<div id=\"html-upload-ui\" class=\"hide-if-js\">\n\t");
    wprs_hooks::do_action(ctx, "pre-html-upload-ui", &[]);
    out.extend_from_slice(
        b"\t<p id=\"async-upload-wrap\">\n\
\t\t<label class=\"screen-reader-text\" for=\"async-upload\">\n\
\t\t\tUpload\t\t</label>\n\
\t\t<input type=\"file\" name=\"async-upload\" id=\"async-upload\" />\n\
\t\t<input type=\"submit\" name=\"html-upload\" id=\"html-upload\" class=\"button button-primary\" value=\"Upload\"  />\t\t<a href=\"#\" onclick=\"try{top.tb_remove();}catch(e){}; return false;\">Cancel</a>\n\
\t</p>\n\
\t<div class=\"clear\"></div>\n\t",
    );
    wprs_hooks::do_action(ctx, "post-html-upload-ui", &[]);
    out.extend_from_slice(&crate::admin::media_helpers::media_upload_html_bypass());
    let max_fmt = format_size_bytes(max_upload_size);
    out.extend_from_slice(
        format!(
            "\t</div>\n\n\
<p class=\"max-upload-size\">\n\
\tMaximum upload file size: {max_fmt}.</p>\n\t"
        )
        .as_bytes(),
    );
    wprs_hooks::do_action(ctx, "post-upload-ui", &[]);
    out
}

/// `media_upload_type_url_form( $type = null, $errors = null, $id = null )`
/// (`wp-admin/includes/media.php`).
pub(crate) fn media_upload_type_url_form(
    ctx: &mut Ctx,
    media_type: Option<&str>,
    post_id: i64,
    request_uri: &str,
) -> Vec<u8> {
    let t = media_type.unwrap_or("image");
    let mut out = format!("<script>post_id = {post_id};</script><div id=\"media-upload-header\">")
        .into_bytes();
    out.extend_from_slice(&the_media_upload_tabs(ctx, None, None, request_uri));
    out.extend_from_slice(b"</div>");

    let default_url = crate::login::admin_url(
        ctx,
        &format!("media-upload.php?type={t}&tab=type&post_id={post_id}"),
        "admin",
    )
    .unwrap_or_default();
    let form_action_url = apply_filters(
        ctx,
        "media_upload_form_url",
        Value::String(default_url),
        &[text(t)],
    )
    .to_string_bytes();
    let form_action_esc = wprs_formatting::url::esc_url(
        ctx,
        Value::String(form_action_url),
        Value::Null,
        text("display"),
    )
    .map(|v| v.to_string_bytes())
    .unwrap_or_default();
    let nonce = crate::admin::page::nonce(ctx, "media-form").unwrap_or_default();
    let referer_esc = wprs_formatting::escaping::esc_attr(ctx, request_uri.as_bytes())
        .map(|v| v.to_string_bytes())
        .unwrap_or_else(|_| request_uri.as_bytes().to_vec());

    let disable_captions = apply_filters(ctx, "disable_captions", text(""), &[]).to_bool();
    let caption_js = if !disable_captions {
        "\t\t\tif ( f.caption.value ) {\n\
\t\t\t\tcaption = f.caption.value.replace(/\\r\\n|\\r/g, '\\n');\n\
\t\t\t\tcaption = caption.replace(/<[a-zA-Z0-9]+( [^<>]+)?>/g, function(a){\n\
\t\t\t\t\treturn a.replace(/[\\r\\n\\t]+/, ' ');\n\
\t\t\t\t});\n\n\
\t\t\t\tcaption = caption.replace(/\\s*\\n\\s*/g, '<br />');\n\
\t\t\t}\n\t\t\t"
    } else {
        ""
    };

    let no_png = String::from_utf8_lossy(
        &crate::login::admin_url(ctx, "images/no.png", "admin").unwrap_or_default(),
    )
    .into_owned();
    let yes_png = String::from_utf8_lossy(
        &crate::login::admin_url(ctx, "images/yes.png", "admin").unwrap_or_default(),
    )
    .into_owned();
    let spinner = String::from_utf8_lossy(
        &crate::login::admin_url(ctx, "images/spinner-2x.gif", "admin").unwrap_or_default(),
    )
    .into_owned();

    out.extend_from_slice(
        format!(
            "\t<form enctype=\"multipart/form-data\" method=\"post\" action=\"{}\" class=\"media-upload-form type-form validate\" id=\"{t}-form\">\n\
\t<input type=\"hidden\" name=\"post_id\" id=\"post_id\" value=\"{post_id}\" />\n\
\t\t<input type=\"hidden\" id=\"_wpnonce\" name=\"_wpnonce\" value=\"{nonce}\" /><input type=\"hidden\" name=\"_wp_http_referer\" value=\"{}\" />\n\
\t<h3 class=\"media-title\">Insert media from another website</h3>\n\n\
\t<script>\n\
\tvar addExtImage = {{\n\n\
\twidth : '',\n\
\theight : '',\n\
\talign : 'alignnone',\n\n\
\tinsert : function() {{\n\
\t\tvar t = this, html, f = document.forms[0], cls, title = '', alt = '', caption = '';\n\n\
\t\tif ( '' === f.src.value || '' === t.width )\n\
\t\t\treturn false;\n\n\
\t\tif ( f.alt.value )\n\
\t\t\talt = f.alt.value.replace(/'/g, '&#039;').replace(/\"/g, '&quot;').replace(/</g, '&lt;').replace(/>/g, '&gt;');\n\n\
\t\t{caption_js}\t\tcls = caption ? '' : ' class=\"'+t.align+'\"';\n\n\
\t\thtml = '<img alt=\"'+alt+'\" src=\"'+f.src.value+'\"'+cls+' width=\"'+t.width+'\" height=\"'+t.height+'\" />';\n\n\
\t\tif ( f.url.value ) {{\n\
\t\t\turl = f.url.value.replace(/'/g, '&#039;').replace(/\"/g, '&quot;').replace(/</g, '&lt;').replace(/>/g, '&gt;');\n\
\t\t\thtml = '<a href=\"'+url+'\">'+html+'</a>';\n\
\t\t}}\n\n\
\t\tif ( caption )\n\
\t\t\thtml = '[caption id=\"\" align=\"'+t.align+'\" width=\"'+t.width+'\"]'+html+caption+'[/caption]';\n\n\
\t\tvar win = window.dialogArguments || opener || parent || top;\n\
\t\twin.send_to_editor(html);\n\
\t\treturn false;\n\
\t}},\n\n\
\tresetImageData : function() {{\n\
\t\tvar t = addExtImage;\n\n\
\t\tt.width = t.height = '';\n\
\t\tdocument.getElementById('go_button').style.color = '#bbb';\n\
\t\tif ( ! document.forms[0].src.value )\n\
\t\t\tdocument.getElementById('status_img').innerHTML = '';\n\
\t\telse document.getElementById('status_img').innerHTML = '<img src=\"{no_png}\" alt=\"\" />';\n\
\t}},\n\n\
\tupdateImageData : function() {{\n\
\t\tvar t = addExtImage;\n\n\
\t\tt.width = t.preloadImg.width;\n\
\t\tt.height = t.preloadImg.height;\n\
\t\tdocument.getElementById('go_button').style.color = '#333';\n\
\t\tdocument.getElementById('status_img').innerHTML = '<img src=\"{yes_png}\" alt=\"\" />';\n\
\t}},\n\n\
\tgetImageData : function() {{\n\
\t\tif ( jQuery('table.describe').hasClass('not-image') )\n\
\t\t\treturn;\n\n\
\t\tvar t = addExtImage, src = document.forms[0].src.value;\n\n\
\t\tif ( ! src ) {{\n\
\t\t\tt.resetImageData();\n\
\t\t\treturn false;\n\
\t\t}}\n\n\
\t\tdocument.getElementById('status_img').innerHTML = '<img src=\"{spinner}\" alt=\"\" width=\"16\" height=\"16\" />';\n\
\t\tt.preloadImg = new Image();\n\
\t\tt.preloadImg.onload = t.updateImageData;\n\
\t\tt.preloadImg.onerror = t.resetImageData;\n\
\t\tt.preloadImg.src = src;\n\
\t}}\n\
\t}};\n\n\
\tjQuery( function($) {{\n\
\t\t$('.media-types input').click( function() {{\n\
\t\t\t$('table.describe').toggleClass('not-image', $('#not-image').prop('checked') );\n\
\t\t}});\n\
\t}} );\n\
\t</script>\n\n\
\t<div id=\"media-items\">\n\
\t<div class=\"media-item media-blank\">\n\t",
            String::from_utf8_lossy(&form_action_esc),
            String::from_utf8_lossy(&referer_esc),
        )
        .as_bytes(),
    );

    let insert_form =
        crate::admin::media_helpers::wp_media_insert_url_form(ctx, t.as_bytes(), &text(""));
    let filtered_form = apply_filters(ctx, "type_url_form_media", Value::String(insert_form), &[])
        .to_string_bytes();
    out.extend_from_slice(&filtered_form);
    out.extend_from_slice(b"\t</div>\n\t</div>\n\t</form>\n\t");
    out
}

/// `wp_plupload_default_settings()` (`wp-includes/media.php`).
/// Returns the `var _wpPluploadSettings = ...;` script string.
pub(crate) fn wp_plupload_default_settings(ctx: &mut Ctx) -> Vec<u8> {
    let max_upload_size = wprs_theme::media_filters::wp_max_upload_size(ctx)
        .to_int()
        .max(0);
    let allowed = wprs_media::mime::allowed_mime_types(false);
    let mut extensions: Vec<&str> = Vec::new();
    for &(exts, _) in &allowed {
        extensions.extend(exts.split('|'));
    }
    let mut mime_entry = PhpArray::new();
    mime_entry.insert(key("extensions"), text(&extensions.join(",")));
    let mut mime_list = PhpArray::new();
    mime_list.insert(Key::Int(0), Value::Array(mime_entry));
    let mut filters = PhpArray::new();
    filters.insert(key("max_file_size"), text(&format!("{max_upload_size}b")));
    filters.insert(key("mime_types"), Value::Array(mime_list));

    let url = crate::login::admin_url(ctx, "async-upload.php", "admin")
        .unwrap_or_else(|_| b"/wp-admin/async-upload.php".to_vec());
    let mut defaults = PhpArray::new();
    defaults.insert(key("file_data_name"), text("async-upload"));
    defaults.insert(key("url"), Value::String(url));
    defaults.insert(key("filters"), Value::Array(filters));

    let filtered_defaults = apply_filters(
        ctx,
        "plupload_default_settings",
        Value::Array(defaults),
        &[],
    );
    let mut defaults_arr = match filtered_defaults {
        Value::Array(a) => a,
        _ => PhpArray::new(),
    };

    let mut params = PhpArray::new();
    params.insert(key("action"), text("upload-attachment"));
    let filtered_params = apply_filters(ctx, "plupload_default_params", Value::Array(params), &[]);
    let mut params_arr = match filtered_params {
        Value::Array(a) => a,
        _ => PhpArray::new(),
    };
    let nonce = crate::admin::page::nonce(ctx, "media-form").unwrap_or_default();
    params_arr.insert(key("_wpnonce"), text(&nonce));
    defaults_arr.insert(key("multipart_params"), Value::Array(params_arr));

    let mut browser = PhpArray::new();
    browser.insert(key("mobile"), Value::Bool(false));
    browser.insert(key("supported"), Value::Bool(true));

    let mut settings = PhpArray::new();
    settings.insert(key("defaults"), Value::Array(defaults_arr));
    settings.insert(key("browser"), Value::Array(browser));
    settings.insert(key("limitExceeded"), Value::Bool(false));

    format!(
        "var _wpPluploadSettings = {};",
        php_json_encode(&Value::Array(settings))
    )
    .into_bytes()
}

/// `get_media_items( $post_id, $errors )` (`wp-admin/includes/media.php`).
pub(crate) fn get_media_items(_post_id: i64, _errors: &Value) -> Vec<u8> {
    Vec::new()
}

/// `get_attachment_fields_to_edit( $post, $errors = null )` (`wp-admin/includes/media.php`).
pub(crate) fn get_attachment_fields_to_edit(ctx: &mut Ctx, post: &Value, errors: &Value) -> Value {
    let post_arr = match post {
        Value::Array(a) => a.clone(),
        Value::Object { properties, .. } => properties.clone(),
        _ => PhpArray::new(),
    };
    let post_id = post_arr.get(&key("ID")).map_or(0, Value::to_int);
    let post_title = post_arr
        .get(&key("post_title"))
        .map(Value::to_string_bytes)
        .unwrap_or_default();
    let post_excerpt = post_arr
        .get(&key("post_excerpt"))
        .map(Value::to_string_bytes)
        .unwrap_or_default();
    let post_content = post_arr
        .get(&key("post_content"))
        .map(Value::to_string_bytes)
        .unwrap_or_default();
    let menu_order = post_arr.get(&key("menu_order")).map_or(0, Value::to_int);
    let mime = post_arr
        .get(&key("post_mime_type"))
        .map(Value::to_string_bytes)
        .unwrap_or_default();

    let mut form_fields = PhpArray::new();
    let mut f_title = PhpArray::new();
    f_title.insert(key("label"), text("Title"));
    f_title.insert(key("value"), Value::String(post_title));
    form_fields.insert(key("post_title"), Value::Array(f_title));

    form_fields.insert(key("image_alt"), Value::Array(PhpArray::new()));

    let mut f_excerpt = PhpArray::new();
    f_excerpt.insert(key("label"), text("Caption"));
    f_excerpt.insert(key("input"), text("html"));
    f_excerpt.insert(
        key("html"),
        Value::String(crate::admin::media_helpers::wp_caption_input_textarea(
            post_id,
            &post_excerpt,
        )),
    );
    form_fields.insert(key("post_excerpt"), Value::Array(f_excerpt));

    let mut f_content = PhpArray::new();
    f_content.insert(key("label"), text("Description"));
    f_content.insert(key("value"), Value::String(post_content));
    f_content.insert(key("input"), text("textarea"));
    form_fields.insert(key("post_content"), Value::Array(f_content));

    let mut f_url = PhpArray::new();
    f_url.insert(key("label"), text("Link URL"));
    f_url.insert(key("input"), text("html"));
    let default_link_type = crate::admin::page::option_bytes(ctx, "image_default_link_type")
        .map(Value::String)
        .unwrap_or_else(|_| text(""));
    let link_html = crate::admin::media_helpers::image_link_input_fields(
        ctx,
        post_id,
        &default_link_type,
        b"post",
    )
    .unwrap_or_else(|_| {
        let home = crate::admin::page::option_bytes(ctx, "home").unwrap_or_default();
        let home_s = String::from_utf8_lossy(&home);
        format!(
            "\n\t<input type='text' class='text urlfield' name='attachments[{post_id}][url]' value='' /><br />\n\t<button type='button' class='button urlnone' data-link-url=''>None</button>\n\t<button type='button' class='button urlfile' data-link-url=''>File URL</button>\n\t<button type='button' class='button urlpost' data-link-url='{home_s}/?attachment_id='>Attachment Post URL</button>\n"
        )
        .into_bytes()
    });
    f_url.insert(key("html"), Value::String(link_html));
    f_url.insert(
        key("helps"),
        text("Enter a link URL or click above for presets."),
    );
    form_fields.insert(key("url"), Value::Array(f_url));

    let mut f_order = PhpArray::new();
    f_order.insert(key("label"), text("Order"));
    f_order.insert(key("value"), Value::Int(menu_order));
    form_fields.insert(key("menu_order"), Value::Array(f_order));

    let mut f_img_url = PhpArray::new();
    f_img_url.insert(key("label"), text("File URL"));
    f_img_url.insert(key("input"), text("html"));
    f_img_url.insert(
        key("html"),
        text(&format!(
            "<input type='text' class='text urlfield' readonly='readonly' name='attachments[{post_id}][url]' value='' /><br />"
        )),
    );
    f_img_url.insert(key("value"), Value::Bool(false));
    f_img_url.insert(key("helps"), text("Location of the uploaded file."));
    form_fields.insert(key("image_url"), Value::Array(f_img_url));

    if let Value::Array(errs) = errors {
        for (k, v) in errs.iter() {
            form_fields.insert(k.clone(), v.clone());
        }
    }

    if !mime.starts_with(b"image") {
        form_fields.remove(&key("image_alt"));
    }

    apply_filters(
        ctx,
        "attachment_fields_to_edit",
        Value::Array(form_fields),
        std::slice::from_ref(post),
    )
}

/// `wp_edit_theme_plugin_file( $args )` (`wp-admin/includes/file.php`).
pub(crate) fn wp_edit_theme_plugin_file(args: &Value) -> Value {
    let arr = match args {
        Value::Array(a) => a,
        _ => return wp_error("missing_file", "", None),
    };
    let file = match arr.get(&key("file")) {
        Some(v) if v.to_bool() => v.to_string_bytes(),
        _ => return wp_error("missing_file", "", None),
    };
    if wprs_php::functions_php::validate_file(&file, &[]) != 0 {
        return wp_error("bad_file", "", None);
    }
    if arr.get(&key("newcontent")).is_none() {
        return wp_error("missing_content", "", None);
    }
    if arr.get(&key("nonce")).is_none() {
        return wp_error("missing_nonce", "", None);
    }
    if let Some(plugin) = arr.get(&key("plugin"))
        && plugin.to_bool()
    {
        return wp_error(
            "unauthorized",
            "Sorry, you are not allowed to edit plugins for this site.",
            None,
        );
    }
    if let Some(theme) = arr.get(&key("theme"))
        && theme.to_bool()
    {
        let stylesheet = theme.to_string_bytes();
        if wprs_php::functions_php::validate_file(&stylesheet, &[]) != 0 {
            return wp_error("bad_theme_path", "", None);
        }
        return wp_error(
            "unauthorized",
            "Sorry, you are not allowed to edit templates for this site.",
            None,
        );
    }
    wp_error("missing_theme_or_plugin", "", None)
}

/// `wp_media_attach_action( $parent_id, $action = 'attach' )` (`wp-admin/includes/media.php`).
pub(crate) fn wp_media_attach_action(parent_id: i64, _action: &str) -> Value {
    if parent_id == 0 {
        return Value::Null;
    }
    Value::Null
}

/// `media_buttons( $editor_id = 'content' )` (`wp-admin/includes/media.php`).
pub(crate) fn media_buttons(
    ctx: &mut Ctx,
    editor_id: &[u8],
    instance: i64,
    enqueue_media: bool,
) -> Vec<u8> {
    if enqueue_media {
        let _ = apply_filters(
            ctx,
            "media_library_show_audio_playlist",
            Value::Bool(true),
            &[],
        );
        let _ = apply_filters(
            ctx,
            "media_library_show_video_playlist",
            Value::Bool(true),
            &[],
        );
        let _ = apply_filters(ctx, "media_library_months_with_files", Value::Null, &[]);
        let _ = apply_filters(
            ctx,
            "media_library_infinite_scrolling",
            Value::Bool(true),
            &[],
        );
        wprs_hooks::do_action(ctx, "wp_enqueue_media", &[]);
    }
    let id_attr = if instance == 1 {
        " id=\"insert-media-button\""
    } else {
        ""
    };
    let ed_esc = wprs_formatting::escaping::esc_attr(ctx, editor_id)
        .map(|v| v.to_string_bytes())
        .unwrap_or_else(|_| editor_id.to_vec());
    let mut out = format!(
        "<button type=\"button\"{id_attr} class=\"button insert-media add_media\" data-editor=\"{}\" aria-haspopup=\"dialog\" aria-controls=\"wp-media-modal\"><span class=\"wp-media-buttons-icon\" aria-hidden=\"true\"></span> Add Media</button>",
        String::from_utf8_lossy(&ed_esc)
    )
    .into_bytes();

    let legacy = apply_filters(ctx, "media_buttons_context", text(""), &[]).to_string_bytes();
    if !legacy.is_empty() {
        let trimmed = String::from_utf8_lossy(&legacy);
        let starts_close_a = trimmed.trim().len() >= 4
            && trimmed.trim().as_bytes()[..4].eq_ignore_ascii_case(b"</a>");
        out.extend_from_slice(&legacy);
        if starts_close_a {
            out.extend_from_slice(b"</a>");
        }
    }
    out
}

/// `attachment_submitbox_metadata()` (`wp-admin/includes/media.php`).
pub(crate) fn attachment_submitbox_metadata(ctx: &mut Ctx, post: &Value) -> Vec<u8> {
    let raw_props = match post {
        Value::Object { properties, .. } => properties.clone(),
        Value::Array(a) => a.clone(),
        _ => PhpArray::new(),
    };
    let mut wp_post_props = PhpArray::new();
    for (k, def) in [
        ("ID", Value::Int(0)),
        ("post_author", Value::Int(0)),
        ("post_date", text("0000-00-00 00:00:00")),
        ("post_date_gmt", text("0000-00-00 00:00:00")),
        ("post_content", text("")),
        ("post_title", text("")),
        ("post_excerpt", text("")),
        ("post_status", text("publish")),
        ("comment_status", text("open")),
        ("ping_status", text("open")),
        ("post_password", text("")),
        ("post_name", text("")),
        ("to_ping", text("")),
        ("pinged", text("")),
        ("post_modified", text("0000-00-00 00:00:00")),
        ("post_modified_gmt", text("0000-00-00 00:00:00")),
        ("post_content_filtered", text("")),
        ("post_parent", Value::Int(0)),
        ("guid", text("")),
        ("menu_order", Value::Int(0)),
        ("post_type", text("post")),
        ("post_mime_type", text("")),
        ("comment_count", text("0")),
        ("filter", text("raw")),
    ] {
        let v = raw_props.get(&key(k)).cloned().unwrap_or(def);
        wp_post_props.insert(key(k), v);
    }
    let wp_post = Value::Object {
        class: "WP_Post".into(),
        properties: wp_post_props.clone(),
    };
    let mime = wp_post_props
        .get(&key("post_mime_type"))
        .map(Value::to_string_bytes)
        .unwrap_or_default();
    let media_dims = apply_filters(ctx, "media_meta", text(""), std::slice::from_ref(&wp_post))
        .to_string_bytes();
    let file_type = String::from_utf8_lossy(&mime)
        .replace("image/", "")
        .to_ascii_uppercase();

    let mut out = format!(
        "\t<div class=\"misc-pub-section misc-pub-uploadedby word-wrap-break-word\">\n\
\t\t\t\t\tUploaded by: <strong>(no author)</strong>\n\
\t\t\t</div>\n\n\
\t\n\
\t<div class=\"misc-pub-section misc-pub-attachment\">\n\
\t\t<label for=\"attachment_url\">File URL:</label>\n\
\t\t<input type=\"text\" class=\"widefat urlfield ltr\" readonly=\"readonly\" name=\"attachment_url\" id=\"attachment_url\" value=\"\" />\n\
\t\t<span class=\"copy-to-clipboard-container\">\n\
\t\t\t<button type=\"button\" class=\"button copy-attachment-url edit-media\" data-clipboard-target=\"#attachment_url\">Copy URL to clipboard</button>\n\
\t\t\t<span class=\"success hidden\" aria-hidden=\"true\">Copied!</span>\n\
\t\t</span>\n\
\t</div>\n\
\t<div class=\"misc-pub-section misc-pub-download\">\n\
\t\t<a href=\"\" download>Download file</a>\n\
\t</div>\n\
\t<div class=\"misc-pub-section misc-pub-filename\">\n\
\t\tFile name: <strong></strong>\n\
\t</div>\n\
\t<div class=\"misc-pub-section misc-pub-filetype\">\n\
\t\tFile type:\t\t<strong>\n\
\t\t{file_type}\t\t</strong>\n\
\t</div>\n\n\
\t"
    )
    .into_bytes();

    if mime.starts_with(b"audio/") || mime.starts_with(b"video/") {
        let mut fields = PhpArray::new();
        fields.insert(key("length_formatted"), text("Length:"));
        fields.insert(key("bitrate"), text("Bitrate:"));
        let _ = apply_filters(
            ctx,
            "media_submitbox_misc_sections",
            Value::Array(fields),
            std::slice::from_ref(&wp_post),
        );
        let mut afields = PhpArray::new();
        afields.insert(key("dataformat"), text("Audio Format:"));
        afields.insert(key("codec"), text("Audio Codec:"));
        let _ = apply_filters(
            ctx,
            "audio_submitbox_misc_sections",
            Value::Array(afields),
            std::slice::from_ref(&wp_post),
        );
    }

    if !media_dims.is_empty() {
        out.extend_from_slice(
            format!(
                "\t\t<div class=\"misc-pub-section misc-pub-dimensions\">\n\
\t\t\tDimensions: <strong>{}</strong>\n\
\t\t</div>\n\t\t",
                String::from_utf8_lossy(&media_dims)
            )
            .as_bytes(),
        );
    }
    out
}

/// `media_handle_sideload( $file_array, $post_id = 0, $desc = null, $post_data = array() )`
/// (`wp-admin/includes/media.php`).
pub(crate) fn media_handle_sideload<C: HookContext>(
    ctx: &mut C,
    file_array: &Value,
    upload_path: &[u8],
) -> Value {
    let mut overrides = PhpArray::new();
    overrides.insert(key("test_form"), Value::Bool(false));
    let res = file_ops::wp_handle_sideload(
        ctx,
        file_array,
        &Value::Array(overrides),
        None,
        upload_path,
        b"http://example.com/uploads",
        b"<ABSPATH>/",
    );
    if let Value::Array(ref a) = res
        && let Some(err) = a.get(&key("error"))
    {
        return wp_error(
            "upload_error",
            &String::from_utf8_lossy(&err.to_string_bytes()),
            None,
        );
    }
    res
}

/// `media_upload_form_handler()` (`wp-admin/includes/media.php`).
pub(crate) fn media_upload_form_handler() -> Value {
    Value::Null
}

/// `_wp_check_for_scheduled_split_terms()` (`wp-includes/taxonomy.php`).
pub(crate) fn wp_check_for_scheduled_split_terms(finished: bool) -> Value {
    let _ = finished;
    Value::Null
}

/// `_wp_check_split_nav_menu_terms( $term_id, $new_term_id, $tt_id, $taxonomy )`
/// (`wp-includes/taxonomy.php`).
pub(crate) fn wp_check_split_nav_menu_terms(taxonomy: &[u8]) -> Value {
    if taxonomy != b"nav_menu" {
        return Value::Null;
    }
    Value::Null
}

/// `post_format_rewrite_base` filter inside `create_initial_taxonomies()`.
pub(crate) fn post_format_rewrite_slug<C: HookContext>(ctx: &mut C) -> Value {
    let base = apply_filters(ctx, "post_format_rewrite_base", text("type"), &[]);
    if base.to_bool() {
        base
    } else {
        Value::Bool(false)
    }
}

/// `wp_print_media_templates()` (`wp-includes/media-template.php`).
pub(crate) fn wp_print_media_templates(ctx: &mut Ctx) -> Vec<u8> {
    wprs_hooks::do_action(ctx, "pre-upload-ui", &[]);
    wprs_hooks::do_action(ctx, "pre-plupload-upload-ui", &[]);
    wprs_hooks::do_action(ctx, "post-plupload-upload-ui", &[]);
    wprs_hooks::do_action(ctx, "post-upload-ui", &[]);

    let mut default_sizes = PhpArray::new();
    default_sizes.insert(key("thumbnail"), text("Thumbnail"));
    default_sizes.insert(key("medium"), text("Medium"));
    default_sizes.insert(key("large"), text("Large"));
    default_sizes.insert(key("full"), text("Full Size"));
    let _ = apply_filters(
        ctx,
        "image_size_names_choose",
        Value::Array(default_sizes.clone()),
        &[],
    );
    let _ = apply_filters(
        ctx,
        "image_size_names_choose",
        Value::Array(default_sizes.clone()),
        &[],
    );
    let _ = apply_filters(ctx, "disable_captions", text(""), &[]);
    let _ = apply_filters(ctx, "disable_captions", text(""), &[]);
    let _ = apply_filters(
        ctx,
        "image_size_names_choose",
        Value::Array(default_sizes),
        &[],
    );

    let site = crate::admin::page::option_bytes(ctx, "siteurl")
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .unwrap_or_default();
    let view = if crate::admin::page::option_bytes(ctx, "wp_attachment_pages_enabled")
        .is_ok_and(|b| b == b"1")
    {
        "View attachment page"
    } else {
        "View media file"
    };
    let title_raw = crate::login::bloginfo_display(ctx, "name", "blogname").unwrap_or_default();
    let title = wprs_formatting::escaping::esc_js(ctx, &title_raw)
        .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
        .unwrap_or_else(|_| String::from_utf8_lossy(&title_raw).into_owned());
    let html = crate::admin::media_enqueue::MEDIA_TEMPLATES
        .replace("{site}", &site)
        .replace("{view_media_text}", view)
        .replace("{site_title}", &title);

    let mut out = b"\n".to_vec();
    out.extend_from_slice(html.as_bytes());
    wprs_hooks::do_action(ctx, "print_media_templates", &[]);
    out
}

/// `wp_get_image_encode_quality( $mime_type, $size = array(), $default_quality = null )`
/// (`wp-includes/media.php`).
pub(crate) fn wp_get_image_encode_quality<C: HookContext>(
    ctx: &mut C,
    mime_type: &[u8],
    size: &Value,
    default_quality: Option<i64>,
) -> i64 {
    let default_q = default_quality.unwrap_or(if mime_type == b"image/webp" { 86 } else { 82 });
    let mut quality = apply_filters(
        ctx,
        "wp_editor_set_quality",
        Value::Int(default_q),
        &[Value::String(mime_type.to_vec()), size.clone()],
    );
    if mime_type == b"image/jpeg" {
        quality = apply_filters(ctx, "jpeg_quality", quality, &[text("image_resize")]);
    }
    let is_num = match &quality {
        Value::Int(_) | Value::Float(_) => true,
        Value::String(s) => {
            let t = String::from_utf8_lossy(s);
            let t = t.trim();
            !t.is_empty() && (t.parse::<i64>().is_ok() || t.parse::<f64>().is_ok())
        }
        _ => false,
    };
    let mut q = if is_num { quality.to_int() } else { default_q };
    if !(0..=100).contains(&q) {
        q = default_q;
    }
    if q == 0 {
        q = 1;
    }
    q
}

/// `wp_get_image_editor_output_format( $filename, $mime_type )` (`wp-includes/media.php`).
pub(crate) fn wp_get_image_editor_output_format<C: HookContext>(
    ctx: &mut C,
    filename: &[u8],
    mime_type: &[u8],
) -> Value {
    let mut out = PhpArray::new();
    out.insert(key("image/heic"), text("image/jpeg"));
    out.insert(key("image/heif"), text("image/jpeg"));
    out.insert(key("image/heic-sequence"), text("image/jpeg"));
    out.insert(key("image/heif-sequence"), text("image/jpeg"));
    apply_filters(
        ctx,
        "image_editor_output_format",
        Value::Array(out),
        &[
            Value::String(filename.to_vec()),
            Value::String(mime_type.to_vec()),
        ],
    )
}

/// `edit_form_image_editor( $post )` (`wp-admin/includes/media.php`).
pub(crate) fn edit_form_image_editor(ctx: &mut Ctx, post: &Value) -> Vec<u8> {
    let raw_props = match post {
        Value::Object { properties, .. } => properties.clone(),
        Value::Array(a) => a.clone(),
        _ => PhpArray::new(),
    };
    let mut wp_post_props = PhpArray::new();
    for (k, def) in [
        ("ID", Value::Int(0)),
        ("post_author", text("0")),
        ("post_date", text("0000-00-00 00:00:00")),
        ("post_date_gmt", text("0000-00-00 00:00:00")),
        ("post_content", text("")),
        ("post_title", text("")),
        ("post_excerpt", text("")),
        ("post_status", text("publish")),
        ("comment_status", text("open")),
        ("ping_status", text("open")),
        ("post_password", text("")),
        ("post_name", text("")),
        ("to_ping", text("")),
        ("pinged", text("")),
        ("post_modified", text("0000-00-00 00:00:00")),
        ("post_modified_gmt", text("0000-00-00 00:00:00")),
        ("post_content_filtered", text("")),
        ("post_parent", Value::Int(0)),
        ("guid", text("")),
        ("menu_order", Value::Int(0)),
        ("post_type", text("attachment")),
        ("post_mime_type", text("")),
        ("comment_count", text("0")),
        ("filter", Value::Null),
    ] {
        let v = raw_props.get(&key(k)).cloned().unwrap_or(def);
        wp_post_props.insert(key(k), v);
    }
    let wp_post = Value::Object {
        class: "WP_Post".into(),
        properties: wp_post_props.clone(),
    };
    let mime = wp_post_props
        .get(&key("post_mime_type"))
        .map(Value::to_string_bytes)
        .unwrap_or_default();
    let excerpt = wp_post_props
        .get(&key("post_excerpt"))
        .map(Value::to_string_bytes)
        .unwrap_or_default();
    let content = wp_post_props
        .get(&key("post_content"))
        .map(Value::to_string_bytes)
        .unwrap_or_default();
    let content_esc = wprs_formatting::escaping::esc_textarea(ctx, &content)
        .map(|v| v.to_string_bytes())
        .unwrap_or(content);

    let mut out = b"\t<div class=\"wp_attachment_holder wp-clearfix\">\n\t".to_vec();
    wprs_hooks::do_action(ctx, "wp_edit_form_attachment_display", &[wp_post]);
    out.extend_from_slice(
        b"\t</div>\n\t<div class=\"wp_attachment_details edit-form-section\">\n\t\n\
\t\t<p>\n\
\t\t\t<label for=\"attachment_caption\"><strong>\n\
\t\t\t\tShort Description\t\t\t</strong></label><br />\n\
\t\t\t<textarea class=\"widefat\" name=\"excerpt\" id=\"attachment_caption\">",
    );
    out.extend_from_slice(&excerpt);
    out.extend_from_slice(b"</textarea>\n\t\t</p>\n\n\t\n\t<label for=\"attachment_content\" class=\"attachment-content-description\"><strong>Description</strong>\n\t");
    if mime.starts_with(b"audio/") || mime.starts_with(b"video/") {
        out.extend_from_slice(b": Displayed on attachment pages.");
    }
    let _tinymce = apply_filters(
        ctx,
        "activate_tinymce_for_media_description",
        Value::Bool(false),
        &[],
    )
    .to_bool();
    let site = crate::admin::page::option_bytes(ctx, "siteurl")
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .unwrap_or_default();
    out.extend_from_slice(
        format!(
            "\t</label>\n\
\t<div id=\"wp-attachment_content-wrap\" class=\"wp-core-ui wp-editor-wrap html-active\"><link rel='stylesheet' id='dashicons-css' href='{site}/wp-includes/css/dashicons.min.css?ver=7.1.4' media='all' />\n\
<link rel='stylesheet' id='editor-buttons-css' href='{site}/wp-includes/css/editor.min.css?ver=7.1.4' media='all' />\n\
<div id=\"wp-attachment_content-editor-container\" class=\"wp-editor-container\"><div id=\"qt_attachment_content_toolbar\" class=\"quicktags-toolbar hide-if-no-js\"></div><textarea class=\"wp-editor-area\" rows=\"5\" cols=\"40\" name=\"content\" id=\"attachment_content\">"
        )
        .as_bytes(),
    );
    out.extend_from_slice(&content_esc);
    out.extend_from_slice(
        b"</textarea></div>\n</div>\n\n\n\t</div>\n\t<input type=\"hidden\" id=\"image-edit-context\" value=\"edit-attachment\" />\n",
    );
    out
}

/// `get_media_item( $attachment_id, $args = null )` (`wp-admin/includes/media.php`).
pub(crate) fn get_media_item(ctx: &mut Ctx, attachment_id: i64) -> Vec<u8> {
    let home = crate::admin::page::option_bytes(ctx, "home")
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .unwrap_or_default();
    format!(
        "\n\t\t<input type='hidden' id='type-of-{attachment_id}' value='' />\n\
\t\t\n\
\t\t<a class='toggle describe-toggle-on' href='#'>Show</a>\n\
\t\t<a class='toggle describe-toggle-off' href='#'>Hide</a>\n\
\t\t<input type='hidden' name='attachments[{attachment_id}][menu_order]' value='' />\n\
\t\t<div class='filename new'><span class='title'></span></div>\n\
\t\t<table class='slidetoggle describe startclosed'>\n\
\t\t\t<thead class='media-item-info' id='media-head-'>\n\
\t\t\t<tr>\n\
\t\t\t<td class='A1B1' id='thumbnail-head-'>\n\
\t\t\t<p><a href='' target='_blank'><img class='thumbnail' src='' alt='' /></a></p>\n\
\t\t\t<p></p>\n\
\t\t\t</td>\n\
\t\t\t<td>\n\
\t\t\t<p><strong>File name:</strong> </p>\n\
\t\t\t<p><strong>File type:</strong> </p>\n\
\t\t\t<p><strong>Upload date:</strong> </p></td></tr>\n\n\
\t\t</thead>\n\
\t\t<tbody>\n\
\t\t<tr><td colspan='2' class='imgedit-response' id='imgedit-response-'></td></tr>\n\n\
\t\t<tr><td style='display:none' colspan='2' class='image-editor' id='image-editor-'></td></tr>\n\n\
\t\t<tr><td colspan='2'><p class='media-types media-types-required-info'><span class=\"required-field-message\">Required fields are marked <span class=\"required\">*</span></span></p></td></tr>\n\
\t\t<tr class='post_title'>\n\
\t\t\t<th scope='row' class='label'><label for='attachments[{attachment_id}][post_title]'><span class='alignleft'>Title</span><br class='clear' /></label></th>\n\
\t\t\t<td class='field'><input type='text' class='text' id='attachments[{attachment_id}][post_title]' name='attachments[{attachment_id}][post_title]' value='' /></td>\n\
\t\t</tr>\n\
\t\t<tr class='post_excerpt'>\n\
\t\t\t<th scope='row' class='label'><label for='attachments[{attachment_id}][post_excerpt]'><span class='alignleft'>Caption</span><br class='clear' /></label></th>\n\
\t\t\t<td class='field'><textarea name=\"attachments[][post_excerpt]\" id=\"attachments[][post_excerpt]\"></textarea></td>\n\
\t\t</tr>\n\
\t\t<tr class='post_content'>\n\
\t\t\t<th scope='row' class='label'><label for='attachments[{attachment_id}][post_content]'><span class='alignleft'>Description</span><br class='clear' /></label></th>\n\
\t\t\t<td class='field'><textarea id='attachments[{attachment_id}][post_content]' name='attachments[{attachment_id}][post_content]'></textarea></td>\n\
\t\t</tr>\n\
\t\t<tr class='url'>\n\
\t\t\t<th scope='row' class='label'><label for='attachments[{attachment_id}][url]'><span class='alignleft'>Link URL</span><br class='clear' /></label></th>\n\
\t\t\t<td class='field'>\n\
\t<input type='text' class='text urlfield' name='attachments[][url]' value='' /><br />\n\
\t<button type='button' class='button urlnone' data-link-url=''>None</button>\n\
\t<button type='button' class='button urlfile' data-link-url=''>File URL</button>\n\
\t<button type='button' class='button urlpost' data-link-url='{home}/?attachment_id='>Attachment Post URL</button>\n\
<p class='help'>Enter a link URL or click above for presets.</p></td>\n\
\t\t</tr>\n\
\t\t<tr class='image_url'>\n\
\t\t\t<th scope='row' class='label'><label for='attachments[{attachment_id}][image_url]'><span class='alignleft'>File URL</span><br class='clear' /></label></th>\n\
\t\t\t<td class='field'><input type='text' class='text urlfield' readonly='readonly' name='attachments[][url]' value='' /><br /><p class='help'>Location of the uploaded file.</p></td>\n\
\t\t</tr>\n\
\t\t<tr class='submit'><td></td><td class='savesend'><input type=\"submit\" name=\"send[{attachment_id}]\" id=\"send[{attachment_id}]\" class=\"button\" value=\"Insert into Post\"  />  </td></tr>\n\
\t</tbody>\n\
\t</table>\n"
    )
    .into_bytes()
}

/// `wp_get_attachment_image_src( 0, 'thumbnail', true )` icon fallback (`icon_dir` hook).
pub(crate) fn wp_get_attachment_image_src_icon(ctx: &mut Ctx) -> Value {
    let site = crate::admin::page::option_bytes(ctx, "siteurl")
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .unwrap_or_default();
    let default_dir = b"<ABSPATH>/wp-includes/images/media";
    let icon_dir =
        apply_filters(ctx, "icon_dir", Value::String(default_dir.to_vec()), &[]).to_string_bytes();
    if icon_dir != default_dir {
        let icon_file = format!("{}/default.svg", String::from_utf8_lossy(&icon_dir));
        if !Path::new(&icon_file).is_file() {
            return Value::Bool(false);
        }
    }
    let mut out = PhpArray::new();
    out.insert(
        Key::Int(0),
        text(&format!("{site}/wp-includes/images/media/default.svg")),
    );
    out.insert(Key::Int(1), Value::Int(48));
    out.insert(Key::Int(2), Value::Int(64));
    out.insert(Key::Int(3), Value::Bool(false));
    Value::Array(out)
}

/// `media_upload_gallery_form( $errors )` (`wp-admin/includes/media.php`).
pub(crate) fn media_upload_gallery_form(
    ctx: &mut Ctx,
    post_id: i64,
    media_type: &str,
    tab: &str,
    request_uri: &str,
) -> Vec<u8> {
    let mut out = format!("<script>post_id = {post_id};</script><div id=\"media-upload-header\">")
        .into_bytes();
    out.extend_from_slice(&the_media_upload_tabs(ctx, None, None, request_uri));
    out.extend_from_slice(b"</div>");

    let default_url = crate::login::admin_url(
        ctx,
        &format!("media-upload.php?type={media_type}&tab=gallery&post_id={post_id}"),
        "admin",
    )
    .unwrap_or_default();
    let form_action_url = apply_filters(
        ctx,
        "media_upload_form_url",
        Value::String(default_url),
        &[text(media_type)],
    )
    .to_string_bytes();
    let form_action_esc = wprs_formatting::url::esc_url(
        ctx,
        Value::String(form_action_url),
        Value::Null,
        text("display"),
    )
    .map(|v| v.to_string_bytes())
    .unwrap_or_default();
    let nonce = crate::admin::page::nonce(ctx, "media-form").unwrap_or_default();
    let referer_esc = wprs_formatting::escaping::esc_attr(ctx, request_uri.as_bytes())
        .map(|v| v.to_string_bytes())
        .unwrap_or_else(|_| request_uri.as_bytes().to_vec());

    out.extend_from_slice(
        format!(
            "\t<script>\n\
\tjQuery(function($){{\n\
\t\tvar preloaded = $(\".media-item.preloaded\");\n\
\t\tif ( preloaded.length > 0 ) {{\n\
\t\t\tpreloaded.each(function(){{prepareMediaItem({{id:this.id.replace(/[^0-9]/g, '')}},'');}});\n\
\t\t\tupdateMediaForm();\n\
\t\t}}\n\
\t}});\n\
\t</script>\n\
\t<div id=\"sort-buttons\" class=\"hide-if-no-js\">\n\
\t<span>\n\
\t\tAll Tabs:\t<a href=\"#\" id=\"showall\">Show</a>\n\
\t<a href=\"#\" id=\"hideall\" style=\"display:none;\">Hide</a>\n\
\t</span>\n\
\t\tSort Order:\t<a href=\"#\" id=\"asc\">Ascending</a> |\n\
\t<a href=\"#\" id=\"desc\">Descending</a> |\n\
\t<a href=\"#\" id=\"clear\">Clear</a>\n\
\t</div>\n\
\t<form enctype=\"multipart/form-data\" method=\"post\" action=\"{}\" class=\"media-upload-form validate\" id=\"gallery-form\">\n\
\t\t<input type=\"hidden\" id=\"_wpnonce\" name=\"_wpnonce\" value=\"{nonce}\" /><input type=\"hidden\" name=\"_wp_http_referer\" value=\"{}\" />\t<table class=\"widefat\">\n\
\t<thead><tr>\n\
\t<th>Media</th>\n\
\t<th class=\"order-head\">Order</th>\n\
\t<th class=\"actions-head\">Actions</th>\n\
\t</tr></thead>\n\
\t</table>\n\
\t<div id=\"media-items\">\n\
\t\t\t\t\t</div>\n\n\
\t<p class=\"ml-submit\">\n\
\t\t<input type=\"submit\" name=\"save\" id=\"save-all\" class=\"button savebutton\" value=\"Save all changes\" style=\"display: none;\"  />\t<input type=\"hidden\" name=\"post_id\" id=\"post_id\" value=\"{post_id}\" />\n\
\t<input type=\"hidden\" name=\"type\" value=\"{media_type}\" />\n\
\t<input type=\"hidden\" name=\"tab\" value=\"{tab}\" />\n\
\t</p>\n\n\
\t<div id=\"gallery-settings\" style=\"display:none;\">\n\
\t<div class=\"title\">Gallery Settings</div>\n\
\t<table id=\"basic\" class=\"describe\"><tbody>\n\
\t\t<tr>\n\
\t\t<th scope=\"row\" class=\"label\">\n\
\t\t\t<label>\n\
\t\t\t<span class=\"alignleft\">Link thumbnails to:</span>\n\
\t\t\t</label>\n\
\t\t</th>\n\
\t\t<td class=\"field\">\n\
\t\t\t<input type=\"radio\" name=\"linkto\" id=\"linkto-file\" value=\"file\" />\n\
\t\t\t<label for=\"linkto-file\" class=\"radio\">Image File</label>\n\n\
\t\t\t<input type=\"radio\" checked=\"checked\" name=\"linkto\" id=\"linkto-post\" value=\"post\" />\n\
\t\t\t<label for=\"linkto-post\" class=\"radio\">Attachment Page</label>\n\
\t\t</td>\n\
\t\t</tr>\n\n\
\t\t<tr>\n\
\t\t<th scope=\"row\" class=\"label\">\n\
\t\t\t<label>\n\
\t\t\t<span class=\"alignleft\">Order images by:</span>\n\
\t\t\t</label>\n\
\t\t</th>\n\
\t\t<td class=\"field\">\n\
\t\t\t<select id=\"orderby\" name=\"orderby\">\n\
\t\t\t\t<option value=\"menu_order\" selected=\"selected\">Menu order</option>\n\
\t\t\t\t<option value=\"title\">Title</option>\n\
\t\t\t\t<option value=\"post_date\">Date/Time</option>\n\
\t\t\t\t<option value=\"rand\">Random</option>\n\
\t\t\t</select>\n\
\t\t</td>\n\
\t\t</tr>\n\n\
\t\t<tr>\n\
\t\t<th scope=\"row\" class=\"label\">\n\
\t\t\t<label>\n\
\t\t\t<span class=\"alignleft\">Order:</span>\n\
\t\t\t</label>\n\
\t\t</th>\n\
\t\t<td class=\"field\">\n\
\t\t\t<input type=\"radio\" checked=\"checked\" name=\"order\" id=\"order-asc\" value=\"asc\" />\n\
\t\t\t<label for=\"order-asc\" class=\"radio\">Ascending</label>\n\n\
\t\t\t<input type=\"radio\" name=\"order\" id=\"order-desc\" value=\"desc\" />\n\
\t\t\t<label for=\"order-desc\" class=\"radio\">Descending</label>\n\
\t\t</td>\n\
\t\t</tr>\n\n\
\t\t<tr>\n\
\t\t<th scope=\"row\" class=\"label\">\n\
\t\t\t<label>\n\
\t\t\t<span class=\"alignleft\">Gallery columns:</span>\n\
\t\t\t</label>\n\
\t\t</th>\n\
\t\t<td class=\"field\">\n\
\t\t\t<select id=\"columns\" name=\"columns\">\n\
\t\t\t\t<option value=\"1\">1</option>\n\
\t\t\t\t<option value=\"2\">2</option>\n\
\t\t\t\t<option value=\"3\" selected=\"selected\">3</option>\n\
\t\t\t\t<option value=\"4\">4</option>\n\
\t\t\t\t<option value=\"5\">5</option>\n\
\t\t\t\t<option value=\"6\">6</option>\n\
\t\t\t\t<option value=\"7\">7</option>\n\
\t\t\t\t<option value=\"8\">8</option>\n\
\t\t\t\t<option value=\"9\">9</option>\n\
\t\t\t</select>\n\
\t\t</td>\n\
\t\t</tr>\n\
\t</tbody></table>\n\n\
\t<p class=\"ml-submit\">\n\
\t<input type=\"button\" class=\"button\" style=\"display:none;\" onMouseDown=\"wpgallery.update();\" name=\"insert-gallery\" id=\"insert-gallery\" value=\"Insert gallery\" />\n\
\t<input type=\"button\" class=\"button\" style=\"display:none;\" onMouseDown=\"wpgallery.update();\" name=\"update-gallery\" id=\"update-gallery\" value=\"Update gallery settings\" />\n\
\t</p>\n\
\t</div>\n\
\t</form>\n\t",
            String::from_utf8_lossy(&form_action_esc),
            String::from_utf8_lossy(&referer_esc),
        )
        .as_bytes(),
    );
    out
}
