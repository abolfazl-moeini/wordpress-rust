//! Development-only JSON transport for the pure helpers of theme.php.
use serde_json::Value as Json;
use wprs_php::Value;

pub fn replay(function: &str, input: Json) -> Result<Json, String> {
    Ok(match function {
        "_wp_customize_changeset_filter_insert_post_data" => {
            let post = Value::from_json(input["post"].clone());
            let supplied = Value::from_json(input["supplied"].clone());
            crate::url_vectors::transport(
                &wprs_theme::customize_preview::changeset_filter_insert_post_data(post, &supplied),
            )
        }
        other => return Err(format!("unknown theme.php vector {other}")),
    })
}
