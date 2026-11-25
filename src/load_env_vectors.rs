//! Development-only replay of the load.php request-environment goldens.
use serde_json::{Value as Json, json};
use wprs_php::load_env as l;
use wprs_php::{PhpArray, Value};

fn array(json: &Json) -> PhpArray {
    match Value::from_json(json.clone()) {
        Value::Array(a) => a,
        _ => PhpArray::new(),
    }
}

pub fn replay(function: &str, input: Json) -> Result<Json, String> {
    let transport = |v: &Value| crate::url_vectors::transport(v);
    let mut server = array(&input["server"]);
    Ok(match function {
        "wp_fix_server_vars" => {
            // PHP_SAPI of the oracle (WP-CLI).
            let php_self = l::wp_fix_server_vars(&mut server, "cli");
            json!([transport(&Value::Array(server)), transport(&php_self)])
        }
        "wp_populate_basic_auth_from_authorization_header" => {
            l::wp_populate_basic_auth_from_authorization_header(&mut server);
            transport(&Value::Array(server))
        }
        "is_ssl" => json!(l::is_ssl(&server)),
        "wp_is_json_request" => json!(l::wp_is_json_request(&server)),
        "wp_is_xml_request" => json!(l::wp_is_xml_request(&server)),
        "wp_is_json_media_type" => json!(l::wp_is_json_media_type(
            input["media"].as_str().unwrap_or("").as_bytes()
        )),
        "wp_is_jsonp_request" => json!(l::wp_is_jsonp_request(
            &array(&input["get"]),
            input["enabled"].as_bool().unwrap_or(true)
        )),
        other => return Err(format!("unknown load.php vector {other}")),
    })
}
