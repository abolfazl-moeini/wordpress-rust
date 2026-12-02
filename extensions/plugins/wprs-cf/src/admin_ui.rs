//! `wp-admin` Field Group Builder UI (`/wp-admin/admin.php?page=wprs-cf`).
//!
//! Strictly gated behind `manage_options` capability and WordPress CSRF nonces,
//! with every user-provided string escaped via `esc_html` / `esc_attr`.

use crate::integrations::php_to_json;
use crate::model::{
    FieldDef, FieldGroup, FieldType, GroupSource, LocationOperator, LocationParam, LocationRule,
    ReturnFormat, export_group_json, format_choices_text, parse_acf_json, parse_choices_text,
    sanitize_field_name,
};
use crate::storage::{
    WprsCfContext, delete_field_group, load_all_field_groups, load_db_field_groups, safe_esc_attr,
    safe_esc_html, upsert_field_group,
};
use serde_json::Value as JsonValue;
use std::sync::Arc;
use wprs_php::{Key, PhpArray, Value as PhpValue};
use wprs_sdk::{
    AdminPageMeta, AdminPageRegistration, AdminPageRequest, AdminPageResponse, register_admin_page,
};

/// Admin page query slug (`/wp-admin/admin.php?page=wprs-cf`).
pub const ADMIN_PAGE_SLUG: &str = "wprs-cf";

/// Nonce action for all mutating operations on the Custom Fields admin screen.
pub const ADMIN_NONCE_ACTION: &str = "wprs_cf_manage_groups";

/// Register the top-level "Custom Fields" admin page.
pub fn register_cf_admin_page<C: WprsCfContext + 'static>(cx: &mut C) {
    register_admin_page(
        cx,
        AdminPageRegistration {
            meta: AdminPageMeta {
                slug: ADMIN_PAGE_SLUG.into(),
                page_title: "Custom Fields".into(),
                menu_title: "Custom Fields".into(),
                capability: "manage_options".into(),
                icon: "dashicons-welcome-widgets-menus".into(),
                position: 80,
            },
            handler: Arc::new(|cx: &mut C, req: &AdminPageRequest| handle_admin_page(cx, req)),
        },
    );
}

/// Dispatch GET and POST requests to `/wp-admin/admin.php?page=wprs-cf`.
pub fn handle_admin_page<C: WprsCfContext>(
    cx: &mut C,
    req: &AdminPageRequest,
) -> AdminPageResponse {
    if !cx.cf_current_user_can("manage_options") {
        return AdminPageResponse::Error {
            status: 403,
            message: "Sorry, you are not allowed to manage Custom Fields.".into(),
        };
    }

    if req.is_post() {
        return handle_post(cx, req);
    }

    let action = req.get_str("action").unwrap_or_default();
    match action.as_str() {
        "new" => AdminPageResponse::Html(render_editor(cx, None, None)),
        "edit" => {
            let key = req.get_str("key").unwrap_or_default();
            let group = load_db_field_groups(cx).into_iter().find(|g| g.key == key);
            match group {
                Some(g) => AdminPageResponse::Html(render_editor(cx, Some(&g), None)),
                None => AdminPageResponse::Html(render_list(
                    cx,
                    Some(("error", "Field group not found or read-only (theme JSON).")),
                )),
            }
        }
        "export" => {
            let key = req.get_str("key").unwrap_or_default();
            let group = load_all_field_groups(cx).into_iter().find(|g| g.key == key);
            match group {
                Some(g) => match export_group_json(&g) {
                    Ok(json) => AdminPageResponse::Download {
                        content_type: "application/json; charset=utf-8".into(),
                        filename: format!("{}.json", sanitize_field_name(&g.key)),
                        body: json.into_bytes(),
                    },
                    Err(err) => AdminPageResponse::Error {
                        status: 500,
                        message: safe_esc_html(cx, &err),
                    },
                },
                None => AdminPageResponse::Error {
                    status: 404,
                    message: "Field group not found.".into(),
                },
            }
        }
        _ => {
            let notice = match req.get_str("notice").as_deref() {
                Some("saved") => Some(("success", "Field group saved.")),
                Some("deleted") => Some(("success", "Field group deleted.")),
                Some("imported") => Some(("success", "Field group(s) imported from JSON.")),
                _ => None,
            };
            AdminPageResponse::Html(render_list(cx, notice))
        }
    }
}

fn handle_post<C: WprsCfContext>(cx: &mut C, req: &AdminPageRequest) -> AdminPageResponse {
    let sent_nonce = req.post_str("_wpnonce").unwrap_or_default();
    if !cx.cf_verify_nonce(&sent_nonce, ADMIN_NONCE_ACTION) {
        return AdminPageResponse::Error {
            status: 403,
            message: "Security check failed (invalid or expired CSRF nonce).".into(),
        };
    }

    let action = req.post_str("wprs_cf_action").unwrap_or_default();
    match action.as_str() {
        "save_group" => match parse_group_from_post(&req.post) {
            Ok(group) => match upsert_field_group(cx, group) {
                Ok(_) => AdminPageResponse::Redirect(
                    cx.cf_admin_url("admin.php?page=wprs-cf&notice=saved"),
                ),
                Err(err) => AdminPageResponse::Html(render_editor(cx, None, Some(&err))),
            },
            Err(err) => AdminPageResponse::Html(render_editor(cx, None, Some(&err))),
        },
        "delete_group" => {
            let key = req.post_str("group_key").unwrap_or_default();
            match delete_field_group(cx, &key) {
                Ok(true) => AdminPageResponse::Redirect(
                    cx.cf_admin_url("admin.php?page=wprs-cf&notice=deleted"),
                ),
                Ok(false) => AdminPageResponse::Html(render_list(
                    cx,
                    Some((
                        "error",
                        "Field group could not be deleted (missing or theme JSON).",
                    )),
                )),
                Err(err) => AdminPageResponse::Html(render_list(cx, Some(("error", &err)))),
            }
        }
        "import_json" => {
            let raw = req.post_str("import_json").unwrap_or_default();
            match parse_acf_json(&raw) {
                Ok(groups) if !groups.is_empty() => {
                    for g in groups {
                        if let Err(err) = upsert_field_group(cx, g) {
                            return AdminPageResponse::Html(render_list(cx, Some(("error", &err))));
                        }
                    }
                    AdminPageResponse::Redirect(
                        cx.cf_admin_url("admin.php?page=wprs-cf&notice=imported"),
                    )
                }
                Ok(_) => AdminPageResponse::Html(render_list(
                    cx,
                    Some(("error", "No field groups found in JSON payload.")),
                )),
                Err(err) => AdminPageResponse::Html(render_list(cx, Some(("error", &err)))),
            }
        }
        _ => AdminPageResponse::Error {
            status: 400,
            message: "Unknown Custom Fields action.".into(),
        },
    }
}

fn parse_group_from_post(post: &PhpArray) -> Result<FieldGroup, String> {
    let get_s = |k: &str| match post.get(&Key::from_bytes(k.as_bytes().to_vec())) {
        Some(PhpValue::String(b)) => String::from_utf8_lossy(b).trim().to_owned(),
        Some(PhpValue::Int(n)) => n.to_string(),
        _ => String::new(),
    };

    let title = get_s("group_title");
    if title.is_empty() {
        return Err("Field group title is required.".into());
    }
    let key = get_s("group_key");
    let description = get_s("group_description");
    let active = matches!(get_s("group_active").as_str(), "1" | "true" | "on");
    let show_in_rest = matches!(get_s("group_show_in_rest").as_str(), "1" | "true" | "on");
    let menu_order: i32 = get_s("group_menu_order").parse().unwrap_or(0);

    // Parse fields from `fields[idx][prop]`.
    let mut fields = Vec::new();
    if let Some(fields_val) = post.get(&Key::from_bytes(b"fields".to_vec())) {
        let json_fields = php_to_json(fields_val);
        let rows: Vec<&JsonValue> = match &json_fields {
            JsonValue::Array(arr) => arr.iter().collect(),
            JsonValue::Object(map) => {
                let mut pairs: Vec<(usize, &JsonValue)> = map
                    .iter()
                    .filter_map(|(k, v)| k.parse::<usize>().ok().map(|i| (i, v)))
                    .collect();
                pairs.sort_by_key(|(i, _)| *i);
                pairs.into_iter().map(|(_, v)| v).collect()
            }
            _ => Vec::new(),
        };
        for row in rows {
            let Some(obj) = row.as_object() else {
                continue;
            };
            let s = |k: &str| {
                obj.get(k)
                    .and_then(JsonValue::as_str)
                    .map(str::trim)
                    .unwrap_or("")
                    .to_owned()
            };
            let label = s("label");
            let name = s("name");
            if label.is_empty() && name.is_empty() {
                continue;
            }
            let ftype = FieldType::parse(&s("type")).unwrap_or(FieldType::Text);
            let mut def = FieldDef::new(
                if name.is_empty() { &label } else { &name },
                if label.is_empty() { &name } else { &label },
                ftype,
            );
            let fkey = s("key");
            if !fkey.is_empty() {
                def.key = fkey;
            }
            def.instructions = s("instructions");
            def.placeholder = s("placeholder");
            def.required = matches!(s("required").as_str(), "1" | "true" | "on");
            let dv = s("default_value");
            if !dv.is_empty() {
                def.default_value = Some(JsonValue::String(dv));
            }
            let choices_raw = s("choices");
            if !choices_raw.is_empty() {
                def.choices = parse_choices_text(&choices_raw);
            }
            let rf = s("return_format");
            if !rf.is_empty() {
                def.return_format = ReturnFormat::parse(&rf);
            }
            let sf_raw = s("sub_fields_json");
            if !sf_raw.is_empty() {
                let parsed: Vec<FieldDef> = serde_json::from_str(&sf_raw)
                    .map_err(|e| format!("Invalid sub_fields JSON for '{}': {e}", def.name))?;
                def.sub_fields = parsed;
            }
            fields.push(def);
        }
    }

    // Parse location rules from `location[group_idx][rule_idx][param|operator|value]`.
    let mut location: Vec<Vec<LocationRule>> = Vec::new();
    if let Some(loc_val) = post.get(&Key::from_bytes(b"location".to_vec())) {
        let json_loc = php_to_json(loc_val);
        let groups = ordered_json_values(&json_loc);
        for g_val in groups {
            let rules = ordered_json_values(g_val);
            let mut and_group = Vec::new();
            for r_val in rules {
                let Some(obj) = r_val.as_object() else {
                    continue;
                };
                let param_s = obj.get("param").and_then(JsonValue::as_str).unwrap_or("");
                let op_s = obj
                    .get("operator")
                    .and_then(JsonValue::as_str)
                    .unwrap_or("==");
                let val_s = obj
                    .get("value")
                    .and_then(JsonValue::as_str)
                    .unwrap_or("")
                    .trim();
                if let Some(param) = LocationParam::parse(param_s)
                    && !val_s.is_empty()
                {
                    and_group.push(LocationRule {
                        param,
                        operator: LocationOperator::parse(op_s),
                        value: val_s.to_owned(),
                    });
                }
            }
            if !and_group.is_empty() {
                location.push(and_group);
            }
        }
    }
    if location.is_empty() {
        location.push(vec![LocationRule {
            param: LocationParam::PostType,
            operator: LocationOperator::Equals,
            value: "post".into(),
        }]);
    }

    let mut group = FieldGroup {
        key,
        title,
        fields,
        location,
        active,
        menu_order,
        description,
        show_in_rest,
        source: GroupSource::Database,
    };
    group.normalize();
    Ok(group)
}

fn ordered_json_values(val: &JsonValue) -> Vec<&JsonValue> {
    match val {
        JsonValue::Array(arr) => arr.iter().collect(),
        JsonValue::Object(map) => {
            let mut pairs: Vec<(usize, &JsonValue)> = map
                .iter()
                .filter_map(|(k, v)| k.parse::<usize>().ok().map(|i| (i, v)))
                .collect();
            pairs.sort_by_key(|(i, _)| *i);
            pairs.into_iter().map(|(_, v)| v).collect()
        }
        _ => Vec::new(),
    }
}

fn render_list<C: WprsCfContext>(cx: &mut C, notice: Option<(&str, &str)>) -> String {
    let groups = load_all_field_groups(cx);
    let nonce = cx.cf_create_nonce(ADMIN_NONCE_ACTION);
    let esc_nonce = safe_esc_attr(cx, &nonce);

    let mut out = String::new();
    out.push_str("<div class=\"wrap\">");
    out.push_str("<h1 class=\"wp-heading-inline\">Custom Fields</h1> ");
    out.push_str("<a href=\"admin.php?page=wprs-cf&amp;action=new\" class=\"page-title-action\">Add Field Group</a>");
    out.push_str("<hr class=\"wp-header-end\" />");

    if let Some((kind, msg)) = notice {
        let cls = if kind == "error" {
            "notice notice-error"
        } else {
            "notice notice-success is-dismissible"
        };
        let em = safe_esc_html(cx, msg);
        out.push_str(&format!("<div class=\"{cls}\"><p>{em}</p></div>"));
    }

    out.push_str("<table class=\"wp-list-table widefat fixed striped\">");
    out.push_str("<thead><tr><th>Title</th><th>Key</th><th>Fields</th><th>Location</th><th>Status</th><th>REST</th><th>Actions</th></tr></thead><tbody>");

    if groups.is_empty() {
        out.push_str("<tr><td colspan=\"7\">No field groups yet. Click <strong>Add Field Group</strong> or import ACF JSON below.</td></tr>");
    } else {
        for g in &groups {
            let title = safe_esc_html(cx, &g.title);
            let key_html = safe_esc_html(cx, &g.key);
            let key_attr = safe_esc_attr(cx, &g.key);
            let loc = safe_esc_html(cx, &g.location_summary());
            let status_badge = if g.active {
                "<span style=\"color:#007017;font-weight:600;\">Active</span>"
            } else {
                "<span style=\"color:#646970;\">Inactive</span>"
            };
            let rest_badge = if g.show_in_rest { "Yes" } else { "No" };
            let source_badge = match &g.source {
                GroupSource::Database => String::new(),
                GroupSource::ThemeJson(file) => format!(
                    " <span style=\"background:#f0f0f1;padding:2px 6px;border-radius:3px;font-size:11px;\">Theme JSON: {}</span>",
                    safe_esc_html(cx, file)
                ),
            };

            out.push_str("<tr><td><strong>");
            if g.source.is_read_only() {
                out.push_str(&title);
            } else {
                out.push_str(&format!(
                    "<a href=\"admin.php?page=wprs-cf&amp;action=edit&amp;key={key_attr}\">{title}</a>"
                ));
            }
            out.push_str(&format!(
                "</strong>{source_badge}</td><td><code>{key_html}</code></td><td>{}</td><td>{loc}</td><td>{status_badge}</td><td>{rest_badge}</td><td>",
                g.fields.len()
            ));
            if !g.source.is_read_only() {
                out.push_str(&format!(
                    "<a href=\"admin.php?page=wprs-cf&amp;action=edit&amp;key={key_attr}\" class=\"button button-small\">Edit</a> "
                ));
            }
            out.push_str(&format!(
                "<a href=\"admin.php?page=wprs-cf&amp;action=export&amp;key={key_attr}\" class=\"button button-small\">Export JSON</a>"
            ));
            if !g.source.is_read_only() {
                out.push_str(&format!(
                    " <form method=\"post\" action=\"admin.php?page=wprs-cf\" style=\"display:inline;\">\
                     <input type=\"hidden\" name=\"_wpnonce\" value=\"{esc_nonce}\" />\
                     <input type=\"hidden\" name=\"wprs_cf_action\" value=\"delete_group\" />\
                     <input type=\"hidden\" name=\"group_key\" value=\"{key_attr}\" />\
                     <button type=\"submit\" class=\"button button-small button-link-delete\" onclick=\"return confirm('Delete this field group?');\">Delete</button>\
                     </form>"
                ));
            }
            out.push_str("</td></tr>");
        }
    }
    out.push_str("</tbody></table>");

    // Import JSON postbox
    out.push_str("<div class=\"postbox\" style=\"margin-top:20px;padding:16px;\">");
    out.push_str("<h2>Import Field Groups (ACF / WPRS-CF JSON)</h2>");
    out.push_str("<form method=\"post\" action=\"admin.php?page=wprs-cf\">");
    out.push_str(&format!(
        "<input type=\"hidden\" name=\"_wpnonce\" value=\"{esc_nonce}\" />"
    ));
    out.push_str("<input type=\"hidden\" name=\"wprs_cf_action\" value=\"import_json\" />");
    out.push_str("<p><textarea name=\"import_json\" rows=\"6\" class=\"large-text code\" placeholder=\"Paste an ACF or WPRS-CF JSON object or array here...\"></textarea></p>");
    out.push_str(
        "<p><button type=\"submit\" class=\"button button-primary\">Import JSON</button></p>",
    );
    out.push_str("</form></div>");

    out.push_str("</div>");
    out
}

fn render_editor<C: WprsCfContext>(
    cx: &mut C,
    existing: Option<&FieldGroup>,
    error: Option<&str>,
) -> String {
    let nonce = cx.cf_create_nonce(ADMIN_NONCE_ACTION);
    let esc_nonce = safe_esc_attr(cx, &nonce);

    let default_group = FieldGroup::new("", Vec::new());
    let group = existing.unwrap_or(&default_group);
    let heading = if existing.is_some() {
        "Edit Field Group"
    } else {
        "Add Field Group"
    };
    let esc_title = safe_esc_attr(cx, &group.title);
    let esc_key = safe_esc_attr(cx, if existing.is_some() { &group.key } else { "" });
    let esc_desc = safe_esc_html(cx, &group.description);
    let active_chk = if group.active { " checked" } else { "" };
    let rest_chk = if group.show_in_rest { " checked" } else { "" };

    let mut out = String::new();
    out.push_str("<div class=\"wrap\">");
    out.push_str(&format!(
        "<h1>{heading} <a href=\"admin.php?page=wprs-cf\" class=\"page-title-action\">Back to Field Groups</a></h1>"
    ));
    if let Some(err) = error {
        let ee = safe_esc_html(cx, err);
        out.push_str(&format!(
            "<div class=\"notice notice-error\"><p>{ee}</p></div>"
        ));
    }

    out.push_str(
        "<form method=\"post\" action=\"admin.php?page=wprs-cf\" id=\"wprs-cf-group-form\">",
    );
    out.push_str(&format!(
        "<input type=\"hidden\" name=\"_wpnonce\" value=\"{esc_nonce}\" />"
    ));
    out.push_str("<input type=\"hidden\" name=\"wprs_cf_action\" value=\"save_group\" />");

    // General Settings postbox
    out.push_str(
        "<div class=\"postbox\" style=\"padding:16px;margin-top:12px;\"><h2>Group Settings</h2>",
    );
    out.push_str("<table class=\"form-table\"><tbody>");
    out.push_str(&format!(
        "<tr><th><label for=\"group_title\">Title</label></th><td><input type=\"text\" id=\"group_title\" name=\"group_title\" value=\"{esc_title}\" class=\"regular-text\" required /></td></tr>"
    ));
    out.push_str(&format!(
        "<tr><th><label for=\"group_key\">Key</label></th><td><input type=\"text\" id=\"group_key\" name=\"group_key\" value=\"{esc_key}\" class=\"regular-text code\" placeholder=\"Auto-generated from title\" /></td></tr>"
    ));
    out.push_str(&format!(
        "<tr><th><label for=\"group_description\">Description</label></th><td><textarea id=\"group_description\" name=\"group_description\" rows=\"2\" class=\"large-text\">{esc_desc}</textarea></td></tr>"
    ));
    out.push_str(&format!(
        "<tr><th>Options</th><td>\
         <label style=\"margin-right:16px;\"><input type=\"checkbox\" name=\"group_active\" value=\"1\"{active_chk} /> Active</label>\
         <label style=\"margin-right:16px;\"><input type=\"checkbox\" name=\"group_show_in_rest\" value=\"1\"{rest_chk} /> Show in REST API</label>\
         <label>Menu Order: <input type=\"number\" name=\"group_menu_order\" value=\"{}\" class=\"small-text\" /></label>\
         </td></tr>",
        group.menu_order
    ));
    out.push_str("</tbody></table></div>");

    // Fields postbox
    out.push_str(&format!(
        "<div class=\"postbox\" style=\"padding:16px;margin-top:12px;\" id=\"wprs-cf-fields-box\" data-next-field=\"{}\">",
        group.fields.len()
    ));
    out.push_str("<h2>Fields</h2>");
    out.push_str("<div id=\"wprs-cf-fields-list\">");
    for (idx, field) in group.fields.iter().enumerate() {
        render_builder_field_card(cx, idx, Some(field), &mut out);
    }
    out.push_str("</div>");
    out.push_str("<template id=\"wprs-cf-field-template\">");
    render_builder_field_card(cx, usize::MAX, None, &mut out);
    out.push_str("</template>");
    out.push_str("<p><button type=\"button\" class=\"button\" id=\"wprs-cf-add-field\">+ Add Field</button></p>");
    out.push_str("</div>");

    // Location rules postbox
    out.push_str(
        "<div class=\"postbox\" style=\"padding:16px;margin-top:12px;\"><h2>Location Rules</h2>",
    );
    out.push_str("<p class=\"description\">Show this field group when any OR group matches all of its AND rules.</p>");
    out.push_str("<div id=\"wprs-cf-locations\">");
    for (g_idx, and_group) in group.location.iter().enumerate() {
        out.push_str("<div class=\"wprs-cf-loc-group\" style=\"border:1px solid #dcdcde;padding:10px;margin-bottom:10px;\">");
        for (r_idx, rule) in and_group.iter().enumerate() {
            render_location_rule_row(cx, g_idx, r_idx, rule, &mut out);
        }
        out.push_str("</div>");
    }
    out.push_str("</div></div>");

    out.push_str("<p class=\"submit\"><button type=\"submit\" class=\"button button-primary button-large\">Save Field Group</button></p>");
    out.push_str("</form>");
    out.push_str(BUILDER_SCRIPT);
    out.push_str("</div>");
    out
}

fn render_builder_field_card<C: WprsCfContext>(
    cx: &mut C,
    idx: usize,
    field: Option<&FieldDef>,
    out: &mut String,
) {
    let idx_str = if idx == usize::MAX {
        "__FIDX__".to_owned()
    } else {
        idx.to_string()
    };
    let label = field
        .map(|f| safe_esc_attr(cx, &f.label))
        .unwrap_or_default();
    let name = field
        .map(|f| safe_esc_attr(cx, &f.name))
        .unwrap_or_default();
    let key = field.map(|f| safe_esc_attr(cx, &f.key)).unwrap_or_default();
    let instr = field
        .map(|f| safe_esc_attr(cx, &f.instructions))
        .unwrap_or_default();
    let ph = field
        .map(|f| safe_esc_attr(cx, &f.placeholder))
        .unwrap_or_default();
    let dv = field
        .and_then(|f| f.default_value.as_ref())
        .map(|v| safe_esc_attr(cx, &crate::storage::json_to_scalar_string(v)))
        .unwrap_or_default();
    let req_chk = if field.is_some_and(|f| f.required) {
        " checked"
    } else {
        ""
    };
    let cur_type = field.map(|f| f.field_type).unwrap_or(FieldType::Text);
    let cur_rf = field
        .map(|f| f.return_format)
        .unwrap_or(ReturnFormat::Value);
    let choices_txt = field
        .map(|f| safe_esc_html(cx, &format_choices_text(&f.choices)))
        .unwrap_or_default();
    let sub_fields_json = field
        .filter(|f| !f.sub_fields.is_empty())
        .and_then(|f| serde_json::to_string_pretty(&f.sub_fields).ok())
        .map(|s| safe_esc_html(cx, &s))
        .unwrap_or_default();

    out.push_str("<div class=\"wprs-cf-field-card\" style=\"border:1px solid #c3c4c7;padding:12px;margin-bottom:10px;background:#fff;\">");
    out.push_str("<div style=\"display:grid;grid-template-columns:1fr 1fr 1fr auto;gap:8px;align-items:end;\">");
    out.push_str(&format!(
        "<div><label>Label<br /><input type=\"text\" name=\"fields[{idx_str}][label]\" value=\"{label}\" class=\"widefat wprs-cf-label-input\" required /></label></div>"
    ));
    out.push_str(&format!(
        "<div><label>Name<br /><input type=\"text\" name=\"fields[{idx_str}][name]\" value=\"{name}\" class=\"widefat code wprs-cf-name-input\" /></label></div>"
    ));
    out.push_str(&format!(
        "<div><label>Type<br /><select name=\"fields[{idx_str}][type]\" class=\"widefat\">"
    ));
    for ft in FieldType::ALL {
        let sel = if *ft == cur_type { " selected" } else { "" };
        out.push_str(&format!(
            "<option value=\"{}\"{sel}>{}</option>",
            ft.as_str(),
            ft.label()
        ));
    }
    out.push_str("</select></label></div>");
    out.push_str(
        "<div><button type=\"button\" class=\"button wprs-cf-remove-field\">Remove</button></div>",
    );
    out.push_str("</div>");

    out.push_str(&format!(
        "<input type=\"hidden\" name=\"fields[{idx_str}][key]\" value=\"{key}\" />"
    ));
    out.push_str(
        "<div style=\"display:grid;grid-template-columns:1fr 1fr 1fr;gap:8px;margin-top:8px;\">",
    );
    out.push_str(&format!(
        "<div><label>Instructions<br /><input type=\"text\" name=\"fields[{idx_str}][instructions]\" value=\"{instr}\" class=\"widefat\" /></label></div>"
    ));
    out.push_str(&format!(
        "<div><label>Default Value<br /><input type=\"text\" name=\"fields[{idx_str}][default_value]\" value=\"{dv}\" class=\"widefat\" /></label></div>"
    ));
    out.push_str(&format!(
        "<div><label>Placeholder<br /><input type=\"text\" name=\"fields[{idx_str}][placeholder]\" value=\"{ph}\" class=\"widefat\" /></label></div>"
    ));
    out.push_str("</div>");

    out.push_str("<div style=\"display:grid;grid-template-columns:1fr 1fr auto;gap:8px;margin-top:8px;align-items:start;\">");
    out.push_str(&format!(
        "<div><label>Choices (one <code>key : Label</code> per line)<br /><textarea name=\"fields[{idx_str}][choices]\" rows=\"2\" class=\"widefat code\">{choices_txt}</textarea></label></div>"
    ));
    out.push_str(&format!(
        "<div><label>Sub-Fields JSON (for Group / Repeater)<br /><textarea name=\"fields[{idx_str}][sub_fields_json]\" rows=\"2\" class=\"widefat code\">{sub_fields_json}</textarea></label></div>"
    ));
    out.push_str(&format!(
        "<div><label>Return Format<br /><select name=\"fields[{idx_str}][return_format]\">"
    ));
    for rf in [
        ReturnFormat::Value,
        ReturnFormat::Array,
        ReturnFormat::Url,
        ReturnFormat::Id,
        ReturnFormat::Object,
        ReturnFormat::Label,
        ReturnFormat::Both,
    ] {
        let sel = if rf == cur_rf { " selected" } else { "" };
        out.push_str(&format!(
            "<option value=\"{}\"{sel}>{}</option>",
            rf.as_str(),
            rf.as_str()
        ));
    }
    out.push_str("</select></label><br />");
    out.push_str(&format!(
        "<label style=\"display:inline-block;margin-top:6px;\"><input type=\"checkbox\" name=\"fields[{idx_str}][required]\" value=\"1\"{req_chk} /> Required</label></div>"
    ));
    out.push_str("</div></div>");
}

fn render_location_rule_row<C: WprsCfContext>(
    cx: &mut C,
    g_idx: usize,
    r_idx: usize,
    rule: &LocationRule,
    out: &mut String,
) {
    let val = safe_esc_attr(cx, &rule.value);
    out.push_str("<div class=\"wprs-cf-loc-row\" style=\"display:flex;gap:8px;margin-bottom:6px;align-items:center;\">");
    out.push_str(&format!(
        "<select name=\"location[{g_idx}][{r_idx}][param]\">"
    ));
    for (p, lbl) in [
        (LocationParam::PostType, "Post Type"),
        (LocationParam::PageTemplate, "Page Template"),
        (LocationParam::OptionsPage, "Options Page"),
    ] {
        let sel = if rule.param == p { " selected" } else { "" };
        out.push_str(&format!(
            "<option value=\"{}\"{sel}>{lbl}</option>",
            p.as_str()
        ));
    }
    out.push_str("</select>");
    out.push_str(&format!(
        "<select name=\"location[{g_idx}][{r_idx}][operator]\">"
    ));
    let eq_sel = if rule.operator == LocationOperator::Equals {
        " selected"
    } else {
        ""
    };
    let neq_sel = if rule.operator == LocationOperator::NotEquals {
        " selected"
    } else {
        ""
    };
    out.push_str(&format!(
        "<option value=\"==\"{eq_sel}>is equal to</option><option value=\"!=\"{neq_sel}>is not equal to</option></select>"
    ));
    out.push_str(&format!(
        "<input type=\"text\" name=\"location[{g_idx}][{r_idx}][value]\" value=\"{val}\" class=\"regular-text\" placeholder=\"post, page, default...\" />"
    ));
    out.push_str("</div>");
}

const BUILDER_SCRIPT: &str = r#"<script>
(function() {
  var addBtn = document.getElementById('wprs-cf-add-field');
  var list = document.getElementById('wprs-cf-fields-list');
  var box = document.getElementById('wprs-cf-fields-box');
  var tpl = document.getElementById('wprs-cf-field-template');
  if (addBtn && list && box && tpl) {
    addBtn.addEventListener('click', function() {
      var idx = parseInt(box.getAttribute('data-next-field') || '0', 10);
      box.setAttribute('data-next-field', String(idx + 1));
      var tmp = document.createElement('div');
      tmp.innerHTML = tpl.innerHTML.replace(/__FIDX__/g, String(idx));
      while (tmp.firstChild) { list.appendChild(tmp.firstChild); }
    });
  }
  document.addEventListener('click', function(ev) {
    var rm = ev.target.closest('.wprs-cf-remove-field');
    if (rm) {
      var card = rm.closest('.wprs-cf-field-card');
      if (card) card.remove();
    }
  });
  document.addEventListener('input', function(ev) {
    if (ev.target.classList && ev.target.classList.contains('wprs-cf-label-input')) {
      var card = ev.target.closest('.wprs-cf-field-card');
      if (!card) return;
      var nameInput = card.querySelector('.wprs-cf-name-input');
      if (nameInput && !nameInput.dataset.touched) {
        nameInput.value = ev.target.value.toLowerCase().replace(/[^a-z0-9]+/g, '_').replace(/^_+|_+$/g, '');
      }
    } else if (ev.target.classList && ev.target.classList.contains('wprs-cf-name-input')) {
      ev.target.dataset.touched = '1';
    }
  });
})();
</script>"#;
