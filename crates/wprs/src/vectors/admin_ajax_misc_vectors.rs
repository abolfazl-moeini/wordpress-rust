//! wprs: auto-vector
//! Differential golden vectors for `wp_ajax_press_this_save_post`,
//! `wp_ajax_press_this_add_category`, and
//! `WP_Plugin_Dependencies::check_plugin_dependencies_during_ajax`.

use serde_json::{Value as J, json};
use crate::admin::screen_ajax::{
    check_plugin_dependencies_payload, press_this_ajax_payload,
};

pub const NAMES: &[&str] = &[
    "wp_ajax_press_this_save_post",
    "wp_ajax_press_this_add_category",
    "WP_Plugin_Dependencies::check_plugin_dependencies_during_ajax",
];

pub fn replay(function: &str, input: J) -> Result<J, Box<dyn std::error::Error>> {
    match function {
        "wp_ajax_press_this_save_post" | "wp_ajax_press_this_add_category" => {
            Ok(press_this_ajax_payload())
        }
        "WP_Plugin_Dependencies::check_plugin_dependencies_during_ajax" => {
            if !input["valid_nonce"].as_bool().unwrap_or(true) {
                return Ok(json!({ "die": "-1", "status": 403 }));
            }
            let slug = input.get("slug").and_then(|v| v.as_str());
            Ok(check_plugin_dependencies_payload(slug))
        }
        _ => Err(format!("unknown admin_ajax_misc vector: {function}").into()),
    }
}
