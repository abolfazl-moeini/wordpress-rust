//! Small HTML helpers from pinned `wp-admin/includes/media.php`.

use wprs_php::Value;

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
