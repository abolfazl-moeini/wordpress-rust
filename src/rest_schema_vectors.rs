//! Differential vector replay for `wp-includes/rest-api.php` schema helpers
//! (golden files from `harness/php/comment-golden.php`).

use crate::comment_api_vectors::{
    Calls, CommentVecCtx, field, hex_bytes, install_filter, observed, value_in,
};
use crate::url_vectors::transport;
use serde_json::{Value as Json, json};
use std::sync::Arc;
use wprs_model::rest_schema::{
    RestSchemaError, rest_are_values_equal, rest_default_additional_properties_to_false,
    rest_find_matching_pattern_property_schema, rest_get_allowed_schema_keywords,
    rest_get_best_type_for_value, rest_get_url_prefix, rest_is_array, rest_is_ip_address,
    rest_is_object, rest_parse_hex_color, rest_sanitize_array, rest_sanitize_object,
    rest_stabilize_value, rest_validate_array_contains_unique_items,
    rest_validate_boolean_value_from_schema, rest_validate_json_schema_pattern,
    rest_validate_null_value_from_schema,
};
use wprs_php::{Key, PhpArray, Value};

fn bytes_or_false(value: Option<Vec<u8>>) -> Json {
    value.map_or(json!(false), |v| transport(&Value::String(v)))
}

fn array_in(v: &Json) -> Result<PhpArray, String> {
    match value_in(v)? {
        Value::Array(a) => Ok(a),
        _ => Err("expected an array".into()),
    }
}

/// A `WP_Error` result as the oracle reports it: code, message and data.
fn error_json(error: &RestSchemaError) -> Json {
    let mut data = PhpArray::new();
    data.insert(
        Key::from_bytes(b"param".to_vec()),
        Value::String(error.param.clone()),
    );
    let mut out = PhpArray::new();
    out.insert(
        Key::from_bytes(b"code".to_vec()),
        Value::String(error.code.as_bytes().to_vec()),
    );
    out.insert(
        Key::from_bytes(b"message".to_vec()),
        Value::String(error.message.clone()),
    );
    out.insert(Key::from_bytes(b"data".to_vec()), Value::Array(data));
    transport(&Value::Array(out))
}

fn validator(result: Result<(), RestSchemaError>) -> Json {
    match result {
        Ok(()) => json!(true),
        Err(error) => error_json(&error),
    }
}

pub fn replay(function: &str, input: &Json) -> Result<Json, String> {
    let value = || value_in(field(input, "value")?);
    match function {
        "rest_is_array" => Ok(json!(rest_is_array(&value()?))),
        "rest_is_object" => Ok(json!(rest_is_object(&value()?))),
        "rest_sanitize_array" => Ok(transport(&Value::Array(rest_sanitize_array(&value()?)))),
        "rest_sanitize_object" => Ok(transport(&Value::Array(rest_sanitize_object(&value()?)))),
        "rest_is_ip_address" => Ok(bytes_or_false(rest_is_ip_address(&hex_bytes(field(
            input, "ip",
        )?)?))),
        "rest_parse_hex_color" => Ok(bytes_or_false(rest_parse_hex_color(&hex_bytes(field(
            input, "color",
        )?)?))),
        "rest_are_values_equal" => Ok(json!(rest_are_values_equal(
            &value_in(field(input, "a")?)?,
            &value_in(field(input, "b")?)?
        ))),
        "rest_stabilize_value" => Ok(transport(&rest_stabilize_value(&value()?))),
        "rest_get_best_type_for_value" => {
            let types: Vec<Vec<u8>> = field(input, "types")?
                .as_array()
                .ok_or("types")?
                .iter()
                .map(hex_bytes)
                .collect::<Result<_, _>>()?;
            let refs: Vec<&[u8]> = types.iter().map(Vec::as_slice).collect();
            Ok(json!(rest_get_best_type_for_value(&value()?, &refs)))
        }
        "rest_validate_array_contains_unique_items" => Ok(json!(
            rest_validate_array_contains_unique_items(&array_in(field(input, "items")?)?)
        )),
        "rest_get_allowed_schema_keywords" => {
            Ok(transport(&Value::Array(rest_get_allowed_schema_keywords())))
        }
        "rest_default_additional_properties_to_false" => Ok(transport(&Value::Array(
            rest_default_additional_properties_to_false(&array_in(field(input, "schema")?)?),
        ))),
        "rest_validate_json_schema_pattern" => Ok(json!(rest_validate_json_schema_pattern(
            &hex_bytes(field(input, "pattern")?)?,
            &hex_bytes(field(input, "value")?)?
        ))),
        "rest_find_matching_pattern_property_schema" => {
            let found = rest_find_matching_pattern_property_schema(
                &hex_bytes(field(input, "property")?)?,
                &array_in(field(input, "args")?)?,
            );
            Ok(transport(&found.unwrap_or(Value::Null)))
        }
        "rest_get_url_prefix" => {
            let calls: Calls = Arc::default();
            let mut ctx = CommentVecCtx::default();
            install_filter(
                &mut ctx,
                "rest_url_prefix",
                field(input, "filter")?,
                1,
                &calls,
            )?;
            let result = rest_get_url_prefix(&mut ctx);
            Ok(observed(&result, &calls))
        }
        "rest_validate_null_value_from_schema" => Ok(validator(
            rest_validate_null_value_from_schema(&value()?, &hex_bytes(field(input, "param")?)?),
        )),
        "rest_validate_boolean_value_from_schema" => Ok(validator(
            rest_validate_boolean_value_from_schema(&value()?, &hex_bytes(field(input, "param")?)?),
        )),
        _ => Err(format!("unknown rest_schema vector {function}")),
    }
}
