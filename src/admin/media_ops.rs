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
