//! wprs: auto-vector
//! Differential golden vector for `WP_REST_Edit_Site_Export_Controller::export`
//! (`GET /wp-block-editor/v1/export`) and `wp_generate_block_templates_export_file()`.

use serde_json::{Map, Value as J, json};
use std::collections::BTreeMap;
use wprs_rest::edit_site_export::{
    format_export_theme_json, read_zip_archive, remove_theme_attribute_from_template_part_blocks,
    wp_is_theme_directory_ignored, write_zip_archive,
};

pub const NAMES: &[&str] = &["WP_REST_Edit_Site_Export_Controller::export"];

pub fn replay(function: &str, input: J) -> Result<J, Box<dyn std::error::Error>> {
    if function != "WP_REST_Edit_Site_Export_Controller::export" {
        return Err(format!("unknown edit_site_export vector: {function}").into());
    }
    let op = input["op"].as_str().unwrap_or("");
    match op {
        "ignored_paths" => {
            let paths = input["paths"].as_array().ok_or("missing paths")?;
            let mut results = Map::new();
            for p in paths {
                let s = p.as_str().ok_or("non-string path")?;
                results.insert(s.to_string(), J::Bool(wp_is_theme_directory_ignored(s)));
            }
            Ok(J::Object(results))
        }
        "strip_theme_attr" => {
            let content = input["content"].as_str().ok_or("missing content")?;
            let out = remove_theme_attribute_from_template_part_blocks(content.as_bytes())
                .map_err(|e| format!("{e:?}"))?;
            Ok(json!({ "content": String::from_utf8(out)? }))
        }
        "export_zip" => {
            let stylesheet = input["stylesheet"].as_str().unwrap_or("twentytwentyfive");
            let wp_version = input["wp_version"].as_str().unwrap_or("7.1.4");
            let theme = wprs_theme::bundled::by_stylesheet(stylesheet)
                .ok_or_else(|| format!("unknown bundled theme {stylesheet}"))?;

            let mut files: BTreeMap<String, Vec<u8>> = BTreeMap::new();

            // Build template entries just as wp_generate_block_templates_export_file() does.
            for slug in wprs_theme::files::slugs(stylesheet, "wp_template") {
                if let Some(raw) = wprs_theme::files::file(stylesheet, "wp_template", slug) {
                    let stripped =
                        remove_theme_attribute_from_template_part_blocks(raw.as_bytes())
                            .map_err(|e| format!("{e:?}"))?;
                    files.insert(format!("templates/{slug}.html"), stripped);
                }
            }

            // Build template part entries.
            for slug in wprs_theme::files::slugs(stylesheet, "wp_template_part") {
                if let Some(raw) = wprs_theme::files::file(stylesheet, "wp_template_part", slug) {
                    files.insert(format!("parts/{slug}.html"), raw.as_bytes().to_vec());
                }
            }

            // Build merged theme.json (theme data + optional user data).
            let mut tree = wprs_theme::theme_json::theme_data_without_supports(theme)
                .map_err(|e| format!("{e:?}"))?;
            if let Some(user_json) = input.get("user_theme_json").filter(|v| !v.is_null()) {
                let user_tree = wprs_theme::theme_json::user_raw_data(theme, user_json.clone())
                    .map_err(|e| format!("{e:?}"))?;
                tree = wprs_theme::theme_json::merge_theme_json(tree, &user_tree)
                    .map_err(|e| format!("{e:?}"))?;
            }
            let data = wprs_theme::theme_json::get_data(&tree);
            let theme_json_str =
                format_export_theme_json(data, wp_version).map_err(|e| format!("{e:?}"))?;
            files.insert("theme.json".to_string(), theme_json_str.into_bytes());

            let zip_bytes = write_zip_archive(
                &["templates/", "parts/"],
                files.iter().map(|(k, v)| (k.as_str(), v.as_slice())),
            );
            let parsed = read_zip_archive(&zip_bytes)?;

            let mut template_entries = Map::new();
            let mut part_entries = Map::new();
            let mut keys: Vec<String> = parsed.keys().cloned().collect();
            keys.sort();
            for (k, v) in &parsed {
                if k.starts_with("templates/") && k.ends_with(".html") {
                    template_entries.insert(k.clone(), J::String(String::from_utf8(v.clone())?));
                } else if k.starts_with("parts/") && k.ends_with(".html") {
                    part_entries.insert(k.clone(), J::String(String::from_utf8(v.clone())?));
                }
            }
            let theme_json_out = parsed
                .get("theme.json")
                .map(|b| String::from_utf8(b.clone()))
                .transpose()?;

            Ok(json!({
                "content_type": "application/zip",
                "content_disposition": format!("attachment; filename={stylesheet}.zip"),
                "has_templates_dir": parsed.contains_key("templates/"),
                "has_parts_dir": parsed.contains_key("parts/"),
                "template_keys": template_entries.keys().cloned().collect::<Vec<_>>(),
                "part_keys": part_entries.keys().cloned().collect::<Vec<_>>(),
                "templates": template_entries,
                "parts": part_entries,
                "theme_json": theme_json_out,
            }))
        }
        other => Err(format!("unknown op: {other}").into()),
    }
}
