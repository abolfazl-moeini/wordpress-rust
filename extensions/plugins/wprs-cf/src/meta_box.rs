//! Post-editor meta boxes (`post.php` / `post-new.php`) for all 17 field types,
//! including nested `Group` fields, dynamic JS `Repeater` rows, CSRF nonces, and
//! `save_post` persistence.

use crate::integrations::php_to_json;
use crate::model::{FieldDef, FieldType, LocationTarget};
use crate::storage::{
    WprsCfContext, json_to_bool, json_to_scalar_string, matching_field_groups,
    matching_field_groups_for_post, read_typed_field, safe_esc_attr, safe_esc_html, safe_esc_url,
    write_typed_field,
};
use serde_json::{Map, Value as JsonValue};
use std::sync::Arc;
use wprs_php::{Key, PhpArray, Value as PhpValue};
use wprs_sdk::{MetaBoxPost, MetaBoxRegistration, register_meta_box};

/// Register the `wprs-cf` meta box on posts & pages with its `save_post` callback.
pub fn register_post_meta_box<C: WprsCfContext + 'static>(cx: &mut C) {
    register_meta_box(
        cx,
        MetaBoxRegistration {
            id: "wprs-cf-meta-box".into(),
            title: "Custom Fields".into(),
            post_types: vec!["post".into(), "page".into()],
            context: "normal".into(),
            render: Arc::new(|cx: &mut C, post: &MetaBoxPost| render_meta_box(cx, post)),
            save_post: Some(Arc::new(
                |cx: &mut C, post_id: i64, post_data: &PhpArray| {
                    let _ = handle_save_post(cx, post_id, post_data);
                },
            )),
        },
    );
}

/// Nonce action string for saving custom fields on `post_id`.
pub fn save_nonce_action(post_id: i64) -> String {
    format!("wprs_cf_save_post_{post_id}")
}

/// Render all active matching field groups for `post`.
///
/// Returns an empty string when no active field group matches `post`'s location rules.
pub fn render_meta_box<C: WprsCfContext>(cx: &mut C, post: &MetaBoxPost) -> String {
    let target = LocationTarget::for_post(&post.post_type, &post.page_template);
    let groups = matching_field_groups(cx, &target);
    if groups.is_empty() {
        return String::new();
    }

    let nonce = cx.cf_create_nonce(&save_nonce_action(post.id));
    let esc_nonce = safe_esc_attr(cx, &nonce);

    let mut out = String::new();
    out.push_str("<div class=\"wprs-cf-metabox\">");
    out.push_str(METABOX_STYLE);
    out.push_str(&format!(
        "<input type=\"hidden\" name=\"wprs_cf_nonce\" value=\"{esc_nonce}\" />"
    ));

    for group in &groups {
        let g_title = safe_esc_html(cx, &group.title);
        let g_key = safe_esc_attr(cx, &group.key);
        out.push_str(&format!(
            "<div class=\"wprs-cf-group\" data-group-key=\"{g_key}\">"
        ));
        out.push_str(&format!("<h3 class=\"wprs-cf-group-title\">{g_title}</h3>"));
        if !group.description.is_empty() {
            let desc = safe_esc_html(cx, &group.description);
            out.push_str(&format!("<p class=\"description\">{desc}</p>"));
        }
        out.push_str("<table class=\"form-table wprs-cf-table\"><tbody>");
        for field in &group.fields {
            let val = read_typed_field(cx, field, &field.name, post.id);
            let input_name = format!("wprs_cf[{}]", field.name);
            let input_id = format!("wprs_cf_{}", field.name);
            render_field_row(cx, field, &input_name, &input_id, val.as_ref(), &mut out);
        }
        out.push_str("</tbody></table></div>");
    }

    out.push_str("<p class=\"submit\"><button type=\"submit\" class=\"button button-primary\">Save Custom Fields</button></p>");
    out.push_str(METABOX_SCRIPT);
    out.push_str("</div>");
    out
}

fn render_field_row<C: WprsCfContext>(
    cx: &mut C,
    field: &FieldDef,
    input_name: &str,
    input_id: &str,
    value: Option<&JsonValue>,
    out: &mut String,
) {
    let esc_id = safe_esc_attr(cx, input_id);
    let esc_label = safe_esc_html(cx, &field.label);
    let req_mark = if field.required {
        " <span class=\"required\" aria-hidden=\"true\">*</span>"
    } else {
        ""
    };
    out.push_str(&format!(
        "<tr class=\"wprs-cf-field wprs-cf-type-{}\"><th scope=\"row\"><label for=\"{esc_id}\">{esc_label}{req_mark}</label></th><td>",
        field.field_type.as_str()
    ));
    render_field_input(cx, field, input_name, input_id, value, out);
    if !field.instructions.is_empty() {
        let instr = safe_esc_html(cx, &field.instructions);
        out.push_str(&format!("<p class=\"description\">{instr}</p>"));
    }
    out.push_str("</td></tr>");
}

fn render_field_input<C: WprsCfContext>(
    cx: &mut C,
    field: &FieldDef,
    input_name: &str,
    input_id: &str,
    value: Option<&JsonValue>,
    out: &mut String,
) {
    let esc_name = safe_esc_attr(cx, input_name);
    let esc_id = safe_esc_attr(cx, input_id);
    let esc_ph = safe_esc_attr(cx, &field.placeholder);
    let req_attr = if field.required { " required" } else { "" };
    let scalar = value
        .or(field.default_value.as_ref())
        .map(json_to_scalar_string)
        .unwrap_or_default();

    match field.field_type {
        FieldType::Text => {
            let v = safe_esc_attr(cx, &scalar);
            out.push_str(&format!(
                "<input type=\"text\" id=\"{esc_id}\" name=\"{esc_name}\" value=\"{v}\" placeholder=\"{esc_ph}\" class=\"regular-text\"{req_attr} />"
            ));
        }
        FieldType::Textarea => {
            let v = safe_esc_html(cx, &scalar);
            out.push_str(&format!(
                "<textarea id=\"{esc_id}\" name=\"{esc_name}\" rows=\"4\" placeholder=\"{esc_ph}\" class=\"large-text\"{req_attr}>{v}</textarea>"
            ));
        }
        FieldType::Number => {
            let v = safe_esc_attr(cx, &scalar);
            out.push_str(&format!(
                "<input type=\"number\" step=\"any\" id=\"{esc_id}\" name=\"{esc_name}\" value=\"{v}\" placeholder=\"{esc_ph}\" class=\"regular-text\"{req_attr} />"
            ));
        }
        FieldType::Email => {
            let v = safe_esc_attr(cx, &scalar);
            out.push_str(&format!(
                "<input type=\"email\" id=\"{esc_id}\" name=\"{esc_name}\" value=\"{v}\" placeholder=\"{esc_ph}\" class=\"regular-text\"{req_attr} />"
            ));
        }
        FieldType::Url => {
            let v = safe_esc_attr(cx, &scalar);
            out.push_str(&format!(
                "<input type=\"url\" id=\"{esc_id}\" name=\"{esc_name}\" value=\"{v}\" placeholder=\"{esc_ph}\" class=\"regular-text\"{req_attr} />"
            ));
        }
        FieldType::Wysiwyg => {
            let v = safe_esc_html(cx, &scalar);
            out.push_str(&format!(
                "<textarea id=\"{esc_id}\" name=\"{esc_name}\" rows=\"6\" class=\"large-text wprs-cf-wysiwyg\"{req_attr}>{v}</textarea>"
            ));
        }
        FieldType::Select => {
            let current = extract_choice_key(value).unwrap_or(scalar);
            out.push_str(&format!(
                "<select id=\"{esc_id}\" name=\"{esc_name}\"{req_attr}>"
            ));
            out.push_str("<option value=\"\">— Select —</option>");
            for (k, label) in &field.choices {
                let ek = safe_esc_attr(cx, k);
                let el = safe_esc_html(cx, label);
                let sel = if *k == current { " selected" } else { "" };
                out.push_str(&format!("<option value=\"{ek}\"{sel}>{el}</option>"));
            }
            out.push_str("</select>");
        }
        FieldType::Checkbox => {
            let selected: Vec<String> = match value {
                Some(JsonValue::Array(arr)) => arr
                    .iter()
                    .filter_map(|v| extract_choice_key(Some(v)))
                    .collect(),
                _ => Vec::new(),
            };
            // Hidden marker ensures unchecking all boxes still submits an empty array.
            out.push_str(&format!(
                "<input type=\"hidden\" name=\"{esc_name}[]\" value=\"\" />"
            ));
            out.push_str("<fieldset class=\"wprs-cf-checkboxes\">");
            for (k, label) in &field.choices {
                let ek = safe_esc_attr(cx, k);
                let el = safe_esc_html(cx, label);
                let checked = if selected.iter().any(|s| s == k) {
                    " checked"
                } else {
                    ""
                };
                out.push_str(&format!(
                    "<label style=\"display:block;margin-bottom:4px;\"><input type=\"checkbox\" name=\"{esc_name}[]\" value=\"{ek}\"{checked} /> {el}</label>"
                ));
            }
            out.push_str("</fieldset>");
        }
        FieldType::Radio => {
            let current = extract_choice_key(value).unwrap_or(scalar);
            out.push_str("<fieldset class=\"wprs-cf-radios\">");
            for (k, label) in &field.choices {
                let ek = safe_esc_attr(cx, k);
                let el = safe_esc_html(cx, label);
                let checked = if *k == current { " checked" } else { "" };
                out.push_str(&format!(
                    "<label style=\"display:block;margin-bottom:4px;\"><input type=\"radio\" name=\"{esc_name}\" value=\"{ek}\"{checked} /> {el}</label>"
                ));
            }
            out.push_str("</fieldset>");
        }
        FieldType::TrueFalse => {
            let is_checked = value
                .or(field.default_value.as_ref())
                .is_some_and(json_to_bool);
            let checked = if is_checked { " checked" } else { "" };
            out.push_str(&format!(
                "<input type=\"hidden\" name=\"{esc_name}\" value=\"0\" /><label><input type=\"checkbox\" id=\"{esc_id}\" name=\"{esc_name}\" value=\"1\"{checked} /> Enabled</label>"
            ));
        }
        FieldType::Date => {
            let v = safe_esc_attr(cx, &scalar);
            out.push_str(&format!(
                "<input type=\"date\" id=\"{esc_id}\" name=\"{esc_name}\" value=\"{v}\"{req_attr} />"
            ));
        }
        FieldType::Color => {
            let color_val = if scalar.starts_with('#') {
                scalar
            } else {
                "#000000".to_owned()
            };
            let v = safe_esc_attr(cx, &color_val);
            out.push_str(&format!(
                "<input type=\"color\" id=\"{esc_id}\" name=\"{esc_name}\" value=\"{v}\" />"
            ));
        }
        FieldType::Image => {
            let (id_str, preview_url, preview_alt) = match value {
                Some(JsonValue::Object(obj)) => {
                    let id = obj
                        .get("id")
                        .and_then(JsonValue::as_i64)
                        .map(|n| n.to_string())
                        .unwrap_or_default();
                    let url = obj
                        .get("url")
                        .and_then(JsonValue::as_str)
                        .unwrap_or("")
                        .to_owned();
                    let alt = obj
                        .get("alt")
                        .and_then(JsonValue::as_str)
                        .unwrap_or("")
                        .to_owned();
                    (id, url, alt)
                }
                _ => (scalar, String::new(), String::new()),
            };
            let eid = safe_esc_attr(cx, &id_str);
            out.push_str(&format!(
                "<input type=\"number\" min=\"0\" id=\"{esc_id}\" name=\"{esc_name}\" value=\"{eid}\" placeholder=\"Attachment ID\" class=\"small-text\" />"
            ));
            if !preview_url.is_empty() {
                let eu = safe_esc_url(cx, &preview_url);
                let ea = safe_esc_attr(cx, &preview_alt);
                out.push_str(&format!(
                    "<div style=\"margin-top:6px;\"><img src=\"{eu}\" alt=\"{ea}\" style=\"max-width:150px;height:auto;border:1px solid #dcdcde;\" /></div>"
                ));
            }
        }
        FieldType::Link => {
            let (url, title, target) = match value {
                Some(JsonValue::Object(obj)) => (
                    obj.get("url")
                        .and_then(JsonValue::as_str)
                        .unwrap_or("")
                        .to_owned(),
                    obj.get("title")
                        .and_then(JsonValue::as_str)
                        .unwrap_or("")
                        .to_owned(),
                    obj.get("target")
                        .and_then(JsonValue::as_str)
                        .unwrap_or("")
                        .to_owned(),
                ),
                _ => (String::new(), String::new(), String::new()),
            };
            let eu = safe_esc_attr(cx, &url);
            let et = safe_esc_attr(cx, &title);
            let blank_sel = if target == "_blank" { " selected" } else { "" };
            out.push_str(&format!(
                "<div class=\"wprs-cf-link-inputs\">\
                 <input type=\"url\" id=\"{esc_id}\" name=\"{esc_name}[url]\" value=\"{eu}\" placeholder=\"https://...\" class=\"regular-text\" /> \
                 <input type=\"text\" name=\"{esc_name}[title]\" value=\"{et}\" placeholder=\"Link text\" class=\"regular-text\" /> \
                 <select name=\"{esc_name}[target]\"><option value=\"\">Same window</option><option value=\"_blank\"{blank_sel}>New tab (_blank)</option></select>\
                 </div>"
            ));
        }
        FieldType::PostObject => {
            let current_id: i64 = match value {
                Some(JsonValue::Number(n)) => n.as_i64().unwrap_or(0),
                Some(JsonValue::Object(obj)) => {
                    obj.get("id").and_then(JsonValue::as_i64).unwrap_or(0)
                }
                _ => scalar.trim().parse().unwrap_or(0),
            };
            let posts = cx.cf_list_posts(100);
            out.push_str(&format!(
                "<select id=\"{esc_id}\" name=\"{esc_name}\"{req_attr}>"
            ));
            out.push_str("<option value=\"\">— Select Post —</option>");
            for p in &posts {
                let sel = if p.id == current_id { " selected" } else { "" };
                let et = safe_esc_html(cx, &p.title);
                let ept = safe_esc_html(cx, &p.post_type);
                out.push_str(&format!(
                    "<option value=\"{}\"{sel}>{} ({ept} #{})</option>",
                    p.id, et, p.id
                ));
            }
            out.push_str("</select>");
        }
        FieldType::Group => {
            let obj = value.and_then(JsonValue::as_object);
            out.push_str(
                "<fieldset class=\"wprs-cf-group-fieldset\"><table class=\"form-table\"><tbody>",
            );
            for sub in &field.sub_fields {
                let sub_val = obj.and_then(|m| m.get(&sub.name));
                let sub_name = format!("{input_name}[{}]", sub.name);
                let sub_id = format!("{input_id}_{}", sub.name);
                render_field_row(cx, sub, &sub_name, &sub_id, sub_val, out);
            }
            out.push_str("</tbody></table></fieldset>");
        }
        FieldType::Repeater => {
            let rows = value
                .and_then(JsonValue::as_array)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            out.push_str(&format!(
                "<div class=\"wprs-cf-repeater\" data-field-name=\"{esc_name}\" data-next-index=\"{}\">",
                rows.len()
            ));
            out.push_str("<table class=\"widefat striped wprs-cf-repeater-table\"><thead><tr>");
            for sub in &field.sub_fields {
                let sl = safe_esc_html(cx, &sub.label);
                out.push_str(&format!("<th>{sl}</th>"));
            }
            out.push_str("<th style=\"width:80px;\">Action</th></tr></thead><tbody>");
            for (idx, row) in rows.iter().enumerate() {
                let row_obj = row.as_object();
                out.push_str("<tr class=\"wprs-cf-repeater-row\">");
                for sub in &field.sub_fields {
                    let sub_val = row_obj.and_then(|m| m.get(&sub.name));
                    let sub_name = format!("{input_name}[{idx}][{}]", sub.name);
                    let sub_id = format!("{input_id}_{idx}_{}", sub.name);
                    out.push_str("<td>");
                    render_field_input(cx, sub, &sub_name, &sub_id, sub_val, out);
                    out.push_str("</td>");
                }
                out.push_str("<td><button type=\"button\" class=\"button wprs-cf-remove-row\">Remove</button></td></tr>");
            }
            out.push_str("</tbody></table>");
            // Template row for vanilla JS "+ Add Row".
            out.push_str(
                "<template class=\"wprs-cf-repeater-template\"><tr class=\"wprs-cf-repeater-row\">",
            );
            for sub in &field.sub_fields {
                let sub_name = format!("{input_name}[__INDEX__][{}]", sub.name);
                let sub_id = format!("{input_id}___INDEX___{}", sub.name);
                out.push_str("<td>");
                render_field_input(cx, sub, &sub_name, &sub_id, None, out);
                out.push_str("</td>");
            }
            out.push_str("<td><button type=\"button\" class=\"button wprs-cf-remove-row\">Remove</button></td></tr></template>");
            out.push_str("<p><button type=\"button\" class=\"button wprs-cf-add-row\">+ Add Row</button></p>");
            out.push_str("</div>");
        }
    }
}

fn extract_choice_key(value: Option<&JsonValue>) -> Option<String> {
    match value? {
        JsonValue::String(s) => Some(s.clone()),
        JsonValue::Object(map) => map
            .get("value")
            .and_then(JsonValue::as_str)
            .map(str::to_owned),
        JsonValue::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// Handle `save_post` submission from `post.php` POST (or REST meta box payload).
///
/// Validates CSRF nonce (`wprs_cf_nonce`) and user capability before persisting
/// all submitted custom field values for matching active field groups.
pub fn handle_save_post<C: WprsCfContext>(
    cx: &mut C,
    post_id: i64,
    post_data: &PhpArray,
) -> Result<bool, String> {
    let Some(cf_raw) = post_data.get(&Key::from_bytes(b"wprs_cf".to_vec())) else {
        return Ok(false);
    };

    // Verify CSRF nonce submitted with the meta box.
    let sent_nonce = match post_data.get(&Key::from_bytes(b"wprs_cf_nonce".to_vec())) {
        Some(PhpValue::String(bytes)) => String::from_utf8_lossy(bytes).into_owned(),
        _ => return Err("Missing custom fields CSRF nonce.".into()),
    };
    if !cx.cf_verify_nonce(&sent_nonce, &save_nonce_action(post_id)) {
        return Err("Invalid custom fields CSRF nonce.".into());
    }

    let post_type = cx.cf_post_type(post_id).unwrap_or_else(|| "post".into());
    let cap = if post_type == "page" {
        "edit_pages"
    } else {
        "edit_posts"
    };
    if !cx.cf_current_user_can(cap) {
        return Err("Insufficient permissions to save custom fields.".into());
    }

    let submitted = match php_to_json(cf_raw) {
        JsonValue::Object(map) => map,
        _ => Map::new(),
    };

    let groups = matching_field_groups_for_post(cx, post_id);
    for group in &groups {
        for field in &group.fields {
            if let Some(raw_val) = submitted.get(&field.name) {
                let normalized = normalize_submitted_value(field, raw_val);
                write_typed_field(cx, field, &field.name, &normalized, post_id)?;
            } else if field.field_type == FieldType::Repeater {
                // All repeater rows removed -> write empty array.
                write_typed_field(
                    cx,
                    field,
                    &field.name,
                    &JsonValue::Array(Vec::new()),
                    post_id,
                )?;
            }
        }
    }
    Ok(true)
}

/// Normalize PHP form-submitted structures (such as repeater associative maps or
/// empty checkbox markers) into clean JSON values matching the field schema.
fn normalize_submitted_value(field: &FieldDef, raw: &JsonValue) -> JsonValue {
    match field.field_type {
        FieldType::Checkbox => match raw {
            JsonValue::Array(arr) => JsonValue::Array(
                arr.iter()
                    .filter(|v| !json_to_scalar_string(v).is_empty())
                    .cloned()
                    .collect(),
            ),
            JsonValue::Object(map) => JsonValue::Array(
                map.values()
                    .filter(|v| !json_to_scalar_string(v).is_empty())
                    .cloned()
                    .collect(),
            ),
            other => other.clone(),
        },
        FieldType::Repeater => {
            let raw_rows: Vec<&JsonValue> = match raw {
                JsonValue::Array(arr) => arr.iter().collect(),
                JsonValue::Object(map) => {
                    let mut indexed: Vec<(usize, &JsonValue)> = map
                        .iter()
                        .filter_map(|(k, v)| k.parse::<usize>().ok().map(|i| (i, v)))
                        .collect();
                    indexed.sort_by_key(|(i, _)| *i);
                    indexed.into_iter().map(|(_, v)| v).collect()
                }
                _ => Vec::new(),
            };
            let mut clean_rows = Vec::new();
            for row in raw_rows {
                if let JsonValue::Object(row_obj) = row {
                    let mut clean = Map::new();
                    for sub in &field.sub_fields {
                        if let Some(sv) = row_obj.get(&sub.name) {
                            clean.insert(sub.name.clone(), normalize_submitted_value(sub, sv));
                        }
                    }
                    clean_rows.push(JsonValue::Object(clean));
                }
            }
            JsonValue::Array(clean_rows)
        }
        FieldType::Group => {
            if let JsonValue::Object(obj) = raw {
                let mut clean = Map::new();
                for sub in &field.sub_fields {
                    if let Some(sv) = obj.get(&sub.name) {
                        clean.insert(sub.name.clone(), normalize_submitted_value(sub, sv));
                    }
                }
                JsonValue::Object(clean)
            } else {
                raw.clone()
            }
        }
        _ => raw.clone(),
    }
}

const METABOX_STYLE: &str = r#"<style>
.wprs-cf-group { margin-bottom: 18px; padding-bottom: 12px; border-bottom: 1px solid #dcdcde; }
.wprs-cf-group:last-of-type { border-bottom: none; }
.wprs-cf-group-title { margin: 0 0 8px; font-size: 14px; font-weight: 600; }
.wprs-cf-group-fieldset { border: 1px solid #dcdcde; padding: 8px 12px; background: #f9f9f9; }
.wprs-cf-link-inputs { display: flex; flex-wrap: wrap; gap: 6px; align-items: center; }
.wprs-cf-repeater-table { margin-bottom: 8px; }
</style>"#;

const METABOX_SCRIPT: &str = r#"<script>
(function() {
  document.addEventListener('click', function(ev) {
    var addBtn = ev.target.closest('.wprs-cf-add-row');
    if (addBtn) {
      var wrap = addBtn.closest('.wprs-cf-repeater');
      if (!wrap) return;
      var tpl = wrap.querySelector('template.wprs-cf-repeater-template');
      var tbody = wrap.querySelector('tbody');
      if (!tpl || !tbody) return;
      var idx = parseInt(wrap.getAttribute('data-next-index') || '0', 10);
      wrap.setAttribute('data-next-index', String(idx + 1));
      var html = tpl.innerHTML.replace(/__INDEX__/g, String(idx));
      var tmp = document.createElement('tbody');
      tmp.innerHTML = html;
      while (tmp.firstChild) { tbody.appendChild(tmp.firstChild); }
      return;
    }
    var rmBtn = ev.target.closest('.wprs-cf-remove-row');
    if (rmBtn) {
      var row = rmBtn.closest('tr.wprs-cf-repeater-row');
      if (row) row.remove();
    }
  });
})();
</script>"#;
