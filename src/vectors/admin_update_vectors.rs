//! wprs: auto-vector
//! Differential golden vector for the remaining 4 functions of
//! `wp-admin/includes/update.php`: `find_core_auto_update`,
//! `get_core_checksums`, `wp_plugin_update_row`, `wp_theme_update_row`.

use serde_json::{Value as J, json};
use wprs_admin::update::{
    PluginUpdateRowArgs, ThemeUpdateRowArgs, find_core_auto_update_from, get_core_checksums,
    get_core_checksums_url, parse_core_checksums_response, wp_plugin_update_row_html,
    wp_theme_update_row_html,
};
use wprs_php::{Key, PhpArray, Value};

pub const NAMES: &[&str] = &[
    "find_core_auto_update",
    "get_core_checksums",
    "wp_plugin_update_row",
    "wp_theme_update_row",
];

fn k(s: &str) -> Key {
    Key::from_bytes(s.as_bytes().to_vec())
}

fn json_to_obj(v: &J) -> Value {
    match v {
        J::Object(map) => {
            let mut props = PhpArray::new();
            for (name, val) in map {
                props.insert(k(name), Value::from_json(val.clone()));
            }
            Value::Object {
                class: "stdClass".into(),
                properties: props,
            }
        }
        other => Value::from_json(other.clone()),
    }
}

pub fn replay(function: &str, input: J) -> Result<J, Box<dyn std::error::Error>> {
    match function {
        "find_core_auto_update" => {
            let updates_json = input.get("updates").and_then(|v| v.as_array());
            let mut root_props = PhpArray::new();
            if let Some(items) = updates_json {
                let mut arr = PhpArray::new();
                for (i, item) in items.iter().enumerate() {
                    arr.insert(Key::Int(i as i64), json_to_obj(item));
                }
                root_props.insert(k("updates"), Value::Array(arr));
            }
            let transient = Value::Object {
                class: "stdClass".into(),
                properties: root_props,
            };
            let res = find_core_auto_update_from(&transient, |_| Ok(true))?;
            match res {
                Value::Bool(false) => Ok(json!({ "found": false })),
                Value::Object { properties, .. } => {
                    let current = properties
                        .get(&k("current"))
                        .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                        .unwrap_or_default();
                    let locale = properties
                        .get(&k("locale"))
                        .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                        .unwrap_or_default();
                    let response = properties
                        .get(&k("response"))
                        .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                        .unwrap_or_default();
                    Ok(json!({
                        "found": true,
                        "current": current,
                        "locale": locale,
                        "response": response,
                    }))
                }
                _ => Ok(json!({ "found": false })),
            }
        }
        "get_core_checksums" => {
            let version = input["version"].as_str().unwrap_or("");
            let locale = input["locale"].as_str().unwrap_or("");
            let offline_res = get_core_checksums(version, locale);
            let url = get_core_checksums_url(version, locale, true);
            let parsed = if let Some(body) = input.get("mock_body").and_then(|v| v.as_str()) {
                let status = input["mock_status"].as_i64().unwrap_or(200);
                match parse_core_checksums_response(status, body) {
                    Value::Array(arr) => {
                        let mut map = serde_json::Map::new();
                        for (key, val) in arr.iter() {
                            let ks = match key {
                                Key::String(s) => String::from_utf8_lossy(s).into_owned(),
                                Key::Int(i) => i.to_string(),
                            };
                            map.insert(
                                ks,
                                J::String(
                                    String::from_utf8_lossy(&val.to_string_bytes()).into_owned(),
                                ),
                            );
                        }
                        J::Object(map)
                    }
                    _ => J::Bool(false),
                }
            } else {
                J::Bool(false)
            };
            Ok(json!({
                "offline": matches!(offline_res, Value::Bool(true)),
                "url": url,
                "parsed": parsed,
            }))
        }
        "wp_plugin_update_row" => {
            let file = input["file"].as_str().unwrap_or("");
            let mut resp_map = PhpArray::new();
            if let Some(entry) = input.get("response").filter(|v| !v.is_null()) {
                resp_map.insert(k(file), json_to_obj(entry));
            }
            let mut root_props = PhpArray::new();
            root_props.insert(k("response"), Value::Array(resp_map));
            let transient = Value::Object {
                class: "stdClass".into(),
                properties: root_props,
            };
            let args = PluginUpdateRowArgs {
                file,
                plugin_name: input["plugin_name"].as_str().unwrap_or(""),
                plugin_uri: input["plugin_uri"].as_str().unwrap_or(""),
                admin_base_url: input["admin_base_url"].as_str().unwrap_or(""),
                active: input["active"].as_bool().unwrap_or(false),
                colspan: input["colspan"].as_u64().unwrap_or(3) as usize,
                can_update_plugins: input["can_update_plugins"].as_bool().unwrap_or(false),
                compatible_php: input["compatible_php"].as_bool().unwrap_or(true),
                update_php_url: input["update_php_url"].as_str().unwrap_or(""),
                update_nonce_url: input["update_nonce_url"].as_str().unwrap_or(""),
            };
            match wp_plugin_update_row_html(&transient, &args) {
                None => Ok(json!({ "returned_false": true, "html": "" })),
                Some(html) => Ok(json!({ "returned_false": false, "html": html })),
            }
        }
        "wp_theme_update_row" => {
            let theme_key = input["theme_key"].as_str().unwrap_or("");
            let mut resp_map = PhpArray::new();
            if let Some(entry) = input.get("response").filter(|v| !v.is_null()) {
                resp_map.insert(k(theme_key), Value::from_json(entry.clone()));
            }
            let mut root_props = PhpArray::new();
            root_props.insert(k("response"), Value::Array(resp_map));
            let transient = Value::Object {
                class: "stdClass".into(),
                properties: root_props,
            };
            let args = ThemeUpdateRowArgs {
                theme_key,
                stylesheet: input["stylesheet"].as_str().unwrap_or(theme_key),
                theme_name: input["theme_name"].as_str().unwrap_or(""),
                admin_base_url: input["admin_base_url"].as_str().unwrap_or(""),
                network_allowed: input["network_allowed"].as_bool().unwrap_or(false),
                colspan: input["colspan"].as_u64().unwrap_or(4) as usize,
                can_update_themes: input["can_update_themes"].as_bool().unwrap_or(false),
                can_update_core: input["can_update_core"].as_bool().unwrap_or(false),
                can_update_php: input["can_update_php"].as_bool().unwrap_or(false),
                compatible_wp: input["compatible_wp"].as_bool().unwrap_or(true),
                compatible_php: input["compatible_php"].as_bool().unwrap_or(true),
                update_php_url: input["update_php_url"].as_str().unwrap_or(""),
                update_nonce_url: input["update_nonce_url"].as_str().unwrap_or(""),
            };
            match wp_theme_update_row_html(&transient, &args) {
                None => Ok(json!({ "returned_false": true, "html": "" })),
                Some(html) => Ok(json!({ "returned_false": false, "html": html })),
            }
        }
        other => Err(format!("unknown admin_update vector: {other}").into()),
    }
}
