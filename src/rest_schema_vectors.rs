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
use wprs_model::rest_schema::{
    RestTypeInfo, rest_get_route_for_post, rest_get_route_for_post_type_items,
    rest_get_route_for_taxonomy_items, rest_get_route_for_term,
};
use wprs_php::{Key, PhpArray, Value};
use wprs_rest::request::{RequestError, WpRestRequest};
use wprs_rest::response::WpRestResponse;
use wprs_rest::rest_misc::{
    ErrorEntry, rest_convert_error_to_response, rest_ensure_request, rest_get_avatar_sizes,
    rest_get_endpoint_args_for_schema, rest_is_field_included,
};
use wprs_rest::rest_misc::{
    RestAuthState, rest_application_password_check_errors,
    rest_application_password_collect_status, rest_cookie_collect_status,
    rest_get_authenticated_app_password,
};
use wprs_rest::schema::{
    WpError, rest_filter_response_by_context, rest_find_any_matching_schema,
    rest_find_one_matching_schema, rest_handle_multi_type_schema, rest_sanitize_value_from_schema,
    rest_validate_array_value_from_schema, rest_validate_enum,
    rest_validate_integer_value_from_schema, rest_validate_number_value_from_schema,
    rest_validate_object_value_from_schema, rest_validate_string_value_from_schema,
    rest_validate_value_from_schema,
};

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

/// The oracle's array form of a `WP_Error`.
fn wp_error_array(error: &WpError) -> Value {
    let mut out = PhpArray::new();
    out.insert(
        Key::from_bytes(b"code".to_vec()),
        Value::String(error.code.clone().into_bytes()),
    );
    out.insert(
        Key::from_bytes(b"message".to_vec()),
        Value::String(error.message.clone()),
    );
    out.insert(Key::from_bytes(b"data".to_vec()), conv(&error.data));
    Value::Array(out)
}

/// `wprs_conv()`: a `WP_Error` becomes `['__wp_error' => [code, message, data]]`.
fn conv(value: &Value) -> Value {
    match value {
        Value::Object { class, properties } if class == "WP_Error" => {
            let mut inner = PhpArray::new();
            for name in ["code", "message", "data"] {
                inner.insert(
                    Key::from_bytes(name.as_bytes().to_vec()),
                    conv(
                        properties
                            .get_bytes(name.as_bytes())
                            .unwrap_or(&Value::Null),
                    ),
                );
            }
            let mut out = PhpArray::new();
            out.insert(Key::from_bytes(b"__wp_error".to_vec()), Value::Array(inner));
            Value::Array(out)
        }
        Value::Array(array) => {
            let mut out = PhpArray::new();
            for (k, v) in array.iter() {
                out.insert(k.clone(), conv(v));
            }
            Value::Array(out)
        }
        other => other.clone(),
    }
}

fn check(result: Result<(), WpError>) -> Json {
    match result {
        Ok(()) => json!(true),
        Err(error) => transport(&wp_error_array(&error)),
    }
}

fn schema_result(result: Result<PhpArray, WpError>) -> Json {
    match result {
        Ok(schema) => transport(&conv(&Value::Array(schema))),
        Err(error) => transport(&conv(&error.to_value())),
    }
}

fn list_value(items: Vec<Value>) -> Value {
    let mut out = PhpArray::new();
    for (i, v) in items.into_iter().enumerate() {
        out.insert(Key::Int(i as i64), v);
    }
    Value::Array(out)
}

fn error_or_true(result: Result<(), WpError>) -> Value {
    match result {
        Ok(()) => Value::Bool(true),
        Err(error) => error.to_value(),
    }
}

/// Runs one `WP_REST_Request` program and returns every op's result.
fn request_program(input: &Json) -> Result<Json, String> {
    let calls: Calls = Arc::default();
    let mut ctx = CommentVecCtx::default();
    if !field(input, "order_filter")?.is_null() {
        install_filter(
            &mut ctx,
            "rest_request_parameter_order",
            field(input, "order_filter")?,
            1,
            &calls,
        )?;
    }
    let permalink = field(input, "permalink")?.as_bool().unwrap_or(false);
    let mut req = WpRestRequest::new(
        &hex_bytes(field(input, "method")?)?,
        value_in(field(input, "route")?)?,
        value_in(field(input, "attributes")?)?,
    );
    let mut results = Vec::new();
    let unsupported = |e: RequestError| match e {
        RequestError::Unsupported(part) => format!("unsupported: {part}"),
    };
    for op in field(input, "ops")?.as_array().ok_or("ops")? {
        let op = op.as_array().ok_or("op")?;
        let name = op[0].as_str().ok_or("op name")?;
        let a: Vec<Value> = op[1..].iter().map(value_in).collect::<Result<_, _>>()?;
        let arg = |i: usize| a.get(i).cloned().unwrap_or(Value::Null);
        let text = |i: usize| arg(i).to_string_bytes();
        let optional = |v: Option<Vec<u8>>| v.map_or(Value::Null, Value::String);
        let result = match name {
            "get_method" => Value::String(req.get_method().to_vec()),
            "set_method" => {
                req.set_method(&text(0));
                Value::Null
            }
            "is_method" => Value::Bool(req.is_method(&text(0))),
            "get_headers" => Value::Array(req.get_headers().clone()),
            "canonicalize_header_name" => {
                Value::String(WpRestRequest::canonicalize_header_name(&text(0)))
            }
            "get_header" => optional(req.get_header(&text(0))),
            "get_header_as_array" => req
                .get_header_as_array(&text(0))
                .map_or(Value::Null, Value::Array),
            "set_header" => {
                req.set_header(&text(0), &arg(1));
                Value::Null
            }
            "add_header" => {
                req.add_header(&text(0), &arg(1));
                Value::Null
            }
            "remove_header" => {
                req.remove_header(&text(0));
                Value::Null
            }
            "set_headers" => {
                let Value::Array(headers) = arg(0) else {
                    return Err("headers".into());
                };
                req.set_headers(&headers, matches!(arg(1), Value::Bool(true)));
                Value::Null
            }
            "get_content_type" => req.get_content_type().map_or(Value::Null, Value::Array),
            "is_json_content_type" => Value::Bool(req.is_json_content_type()),
            "get_parameter_order" => list_value(
                req.get_parameter_order(&mut ctx)
                    .into_iter()
                    .map(Value::String)
                    .collect(),
            ),
            "parse_json_params" => error_or_true(req.parse_json_params()),
            "parse_body_params" => {
                req.parse_body_params();
                Value::Null
            }
            "get_param" | "offsetGet" => req.get_param(&mut ctx, &arg(0)),
            "has_param" => Value::Bool(req.has_param(&mut ctx, &arg(0))),
            "offsetExists" => Value::Bool(req.offset_exists(&mut ctx, &arg(0))),
            "set_param" | "offsetSet" => {
                req.set_param(&mut ctx, &arg(0), &arg(1));
                Value::Null
            }
            "offsetUnset" => {
                req.unset_param(&mut ctx, &arg(0));
                Value::Null
            }
            "get_params" => Value::Array(req.get_params(&mut ctx, permalink)),
            "get_url_params" => req.get_url_params().clone(),
            "set_url_params" => {
                req.set_url_params(arg(0));
                Value::Null
            }
            "get_query_params" => req.get_query_params().clone(),
            "set_query_params" => {
                req.set_query_params(arg(0));
                Value::Null
            }
            "get_body_params" => req.get_body_params().clone(),
            "set_body_params" => {
                req.set_body_params(arg(0));
                Value::Null
            }
            "get_file_params" => req.get_file_params().clone(),
            "set_file_params" => {
                req.set_file_params(arg(0));
                Value::Null
            }
            "get_default_params" => req.get_default_params().clone(),
            "set_default_params" => {
                req.set_default_params(arg(0));
                Value::Null
            }
            "get_body" => req.get_body().clone(),
            "set_body" => {
                req.set_body(arg(0));
                Value::Null
            }
            "get_json_params" => req.get_json_params(),
            "get_route" => req.get_route().clone(),
            "set_route" => {
                req.set_route(arg(0));
                Value::Null
            }
            "get_attributes" => req.get_attributes().clone(),
            "set_attributes" => {
                req.set_attributes(arg(0));
                Value::Null
            }
            "sanitize_params" => error_or_true(req.sanitize_params(&mut ctx).map_err(unsupported)?),
            "has_valid_params" => {
                error_or_true(req.has_valid_params(&mut ctx).map_err(unsupported)?)
            }
            other => return Err(format!("unknown request op {other}")),
        };
        results.push(conv(&result));
    }
    Ok(observed(&list_value(results), &calls))
}

/// `['errors' => $e->errors, 'error_data' => $e->error_data]` for the `add()` calls.
fn error_props(entries: &[ErrorEntry]) -> Value {
    let mut errors = PhpArray::new();
    let mut error_data = PhpArray::new();
    for entry in entries {
        let k = Key::from_bytes(entry.code.clone());
        let mut messages = match errors.get(&k) {
            Some(Value::Array(m)) => m.clone(),
            _ => PhpArray::new(),
        };
        let next = messages.iter().count() as i64;
        messages.insert(Key::Int(next), Value::String(entry.message.clone()));
        errors.insert(k.clone(), Value::Array(messages));
        let non_empty = match &entry.data {
            Value::Null => false,
            Value::String(d) => !(d.is_empty() || d == b"0"),
            Value::Array(a) => a.iter().next().is_some(),
            other => other.to_bool(),
        };
        if non_empty {
            error_data.insert(k, entry.data.clone());
        }
    }
    let mut out = PhpArray::new();
    out.insert(Key::from_bytes(b"errors".to_vec()), Value::Array(errors));
    out.insert(
        Key::from_bytes(b"error_data".to_vec()),
        Value::Array(error_data),
    );
    Value::Array(out)
}

fn response_program(input: &Json) -> Result<Json, String> {
    let calls: Calls = Arc::default();
    let mut ctx = CommentVecCtx::default();
    if !field(input, "curie_filter")?.is_null() {
        install_filter(
            &mut ctx,
            "rest_response_link_curies",
            field(input, "curie_filter")?,
            1,
            &calls,
        )?;
    }
    let mut response = WpRestResponse::new(
        value_in(field(input, "data")?)?,
        &value_in(field(input, "status")?)?,
        value_in(field(input, "headers")?)?,
    );
    let mut results = Vec::new();
    for op in field(input, "ops")?.as_array().ok_or("ops")? {
        let op = op.as_array().ok_or("op")?;
        let name = op[0].as_str().ok_or("op name")?;
        let a: Vec<Value> = op[1..].iter().map(value_in).collect::<Result<_, _>>()?;
        let arg = |i: usize| a.get(i).cloned().unwrap_or(Value::Null);
        let array_arg = |i: usize| match arg(i) {
            Value::Array(arr) => arr,
            _ => PhpArray::new(),
        };
        results.push(match name {
            "get_data" | "jsonSerialize" => response.get_data().clone(),
            "set_data" => {
                response.set_data(arg(0));
                Value::Null
            }
            "get_headers" => response.get_headers().clone(),
            "set_headers" => {
                response.set_headers(arg(0));
                Value::Null
            }
            "header" => {
                response.header(&arg(0), &arg(1), matches!(arg(2), Value::Bool(true)));
                Value::Null
            }
            "get_status" => Value::Int(response.get_status()),
            "set_status" => {
                response.set_status(&arg(0));
                Value::Null
            }
            "add_link" => {
                response.add_link(&arg(0), &arg(1), &arg(2));
                Value::Null
            }
            "remove_link" => {
                let href = a.get(1).filter(|v| !matches!(v, Value::Null)).cloned();
                response.remove_link(&arg(0), href.as_ref());
                Value::Null
            }
            "add_links" => {
                response.add_links(&array_arg(0));
                Value::Null
            }
            "get_links" => Value::Array(response.get_links().clone()),
            "link_header" => {
                response.link_header(
                    &arg(0).to_string_bytes(),
                    &arg(1).to_string_bytes(),
                    &array_arg(2),
                );
                Value::Null
            }
            "get_matched_route" => response.get_matched_route().clone(),
            "set_matched_route" => {
                response.set_matched_route(arg(0));
                Value::Null
            }
            "get_matched_handler" => response.get_matched_handler().clone(),
            "set_matched_handler" => {
                response.set_matched_handler(arg(0));
                Value::Null
            }
            "is_error" => Value::Bool(response.is_error()),
            "as_error" => response.as_error().map_or(Value::Null, |e| error_props(&e)),
            "get_curies" => response.get_curies(&mut ctx),
            other => return Err(format!("unknown response op {other}")),
        });
    }
    Ok(observed(&list_value(results), &calls))
}

pub fn replay(function: &str, input: &Json) -> Result<Json, String> {
    if matches!(
        function,
        "register_rest_route"
            | "rest_handle_options_request"
            | "wp_is_rest_endpoint"
            | "WP_REST_Server::check_authentication"
    ) {
        return crate::rest_route_vectors::replay(input);
    }
    if matches!(
        function,
        "register_widget" | "unregister_widget" | "the_widget" | "dynamic_sidebar"
    ) {
        return crate::widget_runtime_vectors::replay(input);
    }
    if function.starts_with("WP_Widget_Factory::") {
        return crate::widget_factory_vectors::replay(input);
    }
    if function.starts_with("WP_Widget::") {
        return crate::widget_class_vectors::replay(input);
    }
    if function.ends_with("::__construct")
        && wprs_model::core_widgets::core_widget_classes()
            .any(|c| function.split("::").next() == Some(c))
    {
        return crate::core_widgets_vectors::replay(function, input);
    }
    if matches!(function, "WP_Widget_RSS::form" | "WP_Widget_RSS::update") {
        return crate::core_widgets_vectors::replay_rss(input);
    }
    if function.starts_with("WP_Customize_Manager::") {
        return crate::customize_manager_vectors::replay(input);
    }
    if function.starts_with("WP_Customize_Widgets::") {
        return crate::customize_widgets_vectors::replay(input);
    }
    if function.starts_with("WP_Comment_Query::") {
        return crate::comment_query_vectors::replay(input);
    }
    if function.starts_with("WP_Comment::") {
        return crate::comment_object_vectors::replay(input);
    }
    if function.starts_with("WP_REST_Server::") {
        return crate::rest_server_vectors::replay(input);
    }
    if function.starts_with("WP_REST_Response::") || function.starts_with("WP_HTTP_Response::") {
        return response_program(input);
    }
    if function == "WP_REST_Request::from_url" {
        return from_url_program(input);
    }
    if function.starts_with("WP_REST_Request::") {
        return request_program(input);
    }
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
        "rest_validate_value_from_schema"
        | "rest_validate_enum"
        | "rest_validate_string_value_from_schema"
        | "rest_validate_integer_value_from_schema"
        | "rest_validate_number_value_from_schema"
        | "rest_validate_array_value_from_schema"
        | "rest_validate_object_value_from_schema" => {
            let mut ctx = CommentVecCtx::default();
            let (value, schema, param) = (
                value()?,
                array_in(field(input, "schema")?)?,
                hex_bytes(field(input, "param")?)?,
            );
            Ok(check(match function {
                "rest_validate_value_from_schema" => {
                    rest_validate_value_from_schema(&mut ctx, &value, &schema, &param)
                }
                "rest_validate_enum" => rest_validate_enum(&mut ctx, &value, &schema, &param),
                "rest_validate_string_value_from_schema" => {
                    rest_validate_string_value_from_schema(&mut ctx, &value, &schema, &param)
                }
                "rest_validate_integer_value_from_schema" => {
                    rest_validate_integer_value_from_schema(&value, &schema, &param)
                }
                "rest_validate_number_value_from_schema" => {
                    rest_validate_number_value_from_schema(&value, &schema, &param)
                }
                "rest_validate_array_value_from_schema" => {
                    rest_validate_array_value_from_schema(&mut ctx, &value, &schema, &param)
                }
                _ => rest_validate_object_value_from_schema(&mut ctx, &value, &schema, &param),
            }))
        }
        "rest_sanitize_value_from_schema" => {
            let mut ctx = CommentVecCtx::default();
            let result = rest_sanitize_value_from_schema(
                &mut ctx,
                &value()?,
                &array_in(field(input, "schema")?)?,
                &hex_bytes(field(input, "param")?)?,
            );
            Ok(transport(&conv(&result)))
        }
        "rest_find_any_matching_schema" | "rest_find_one_matching_schema" => {
            let mut ctx = CommentVecCtx::default();
            let (value, schema, param) = (
                value()?,
                array_in(field(input, "schema")?)?,
                hex_bytes(field(input, "param")?)?,
            );
            Ok(schema_result(if function.contains("any") {
                rest_find_any_matching_schema(&mut ctx, &value, &schema, &param)
            } else {
                rest_find_one_matching_schema(&mut ctx, &value, &schema, &param)
            }))
        }
        "rest_handle_multi_type_schema" => Ok(transport(&Value::String(
            rest_handle_multi_type_schema(&value()?, &array_in(field(input, "schema")?)?),
        ))),
        "rest_is_field_included" => {
            let fields: Vec<Vec<u8>> = field(input, "fields")?
                .as_array()
                .ok_or("fields")?
                .iter()
                .map(hex_bytes)
                .collect::<Result<_, _>>()?;
            Ok(json!(rest_is_field_included(
                &hex_bytes(field(input, "field")?)?,
                &fields
            )))
        }
        "rest_get_avatar_sizes" => {
            let calls: Calls = Arc::default();
            let mut ctx = CommentVecCtx::default();
            install_filter(
                &mut ctx,
                "rest_avatar_sizes",
                field(input, "filter")?,
                1,
                &calls,
            )?;
            let result = rest_get_avatar_sizes(&mut ctx);
            Ok(observed(&result, &calls))
        }
        "rest_get_endpoint_args_for_schema" => {
            Ok(transport(&Value::Array(rest_get_endpoint_args_for_schema(
                &array_in(field(input, "schema")?)?,
                hex_bytes(field(input, "method")?)? == b"POST",
            ))))
        }
        "rest_convert_error_to_response" => {
            let mut entries = Vec::new();
            for entry in field(input, "entries")?.as_array().ok_or("entries")? {
                entries.push(ErrorEntry {
                    code: hex_bytes(field(entry, "code")?)?,
                    message: hex_bytes(field(entry, "message")?)?,
                    data: value_in(field(entry, "data")?)?,
                });
            }
            let (status, data) = rest_convert_error_to_response(&entries);
            Ok(transport(&list_value(vec![Value::Int(status), data])))
        }
        "rest_ensure_request" => {
            let request = rest_ensure_request(&value()?);
            Ok(transport(&list_value(vec![
                Value::String(request.get_method().to_vec()),
                request.get_route().clone(),
                request.get_attributes().clone(),
            ])))
        }
        "rest_get_route_for_post_type_items"
        | "rest_get_route_for_taxonomy_items"
        | "rest_get_route_for_post"
        | "rest_get_route_for_term" => {
            let calls: Calls = Arc::default();
            let mut ctx = CommentVecCtx::default();
            let hook = match function {
                "rest_get_route_for_post_type_items" => "rest_route_for_post_type_items",
                "rest_get_route_for_taxonomy_items" => "rest_route_for_taxonomy_items",
                "rest_get_route_for_post" => "rest_route_for_post",
                _ => "rest_route_for_term",
            };
            install_filter(&mut ctx, hook, field(input, "filter")?, 1, &calls)?;
            let info = match field(input, "ty")? {
                Json::Null => None,
                ty => Some(RestTypeInfo {
                    name: hex_bytes(field(ty, "name")?)?,
                    show_in_rest: value_in(field(ty, "show_in_rest")?)?.to_bool(),
                    rest_namespace: match field(ty, "ns")? {
                        Json::Null => Value::Null,
                        v => value_in(v)?,
                    },
                    rest_base: match field(ty, "base")? {
                        Json::Null => Value::Null,
                        v => value_in(v)?,
                    },
                }),
            };
            let item = |ctx: &mut CommentVecCtx, post: bool| {
                let exists = input.get("exists").and_then(Json::as_bool).unwrap_or(true);
                let matches = input
                    .get("type_matches")
                    .and_then(Json::as_bool)
                    .unwrap_or(true);
                if !exists {
                    return Value::String(Vec::new());
                }
                let id = input.get("id").and_then(Json::as_i64).unwrap_or(0);
                let info = if matches { info.as_ref() } else { None };
                if post {
                    rest_get_route_for_post(ctx, id, info)
                } else {
                    rest_get_route_for_term(ctx, id, info)
                }
            };
            let result = match function {
                "rest_get_route_for_post_type_items" => {
                    rest_get_route_for_post_type_items(&mut ctx, info.as_ref())
                }
                "rest_get_route_for_taxonomy_items" => {
                    rest_get_route_for_taxonomy_items(&mut ctx, info.as_ref())
                }
                "rest_get_route_for_post" => item(&mut ctx, true),
                _ => item(&mut ctx, false),
            };
            Ok(observed(&result, &calls))
        }
        "rest_filter_response_by_context" => {
            let mut ctx = CommentVecCtx::default();
            Ok(transport(&rest_filter_response_by_context(
                &mut ctx,
                &value_in(field(input, "data")?)?,
                &array_in(field(input, "schema")?)?,
                &hex_bytes(field(input, "context")?)?,
            )))
        }
        "register_rest_field" => {
            let mut ctx = CommentVecCtx::default();
            let mut fields = PhpArray::new();
            for op in field(input, "ops")?.as_array().ok_or("ops")? {
                let op = op.as_array().ok_or("op")?;
                wprs_model::rest_schema::register_rest_field(
                    &mut ctx,
                    &mut fields,
                    &value_in(&op[0])?,
                    &value_in(&op[1])?,
                    &value_in(&op[2])?,
                );
            }
            Ok(transport(&Value::Array(fields)))
        }
        "rest_cookie_collect_status"
        | "rest_application_password_collect_status"
        | "rest_application_password_check_errors"
        | "rest_get_authenticated_app_password" => {
            let mut state = RestAuthState::default();
            let mut results = Vec::new();
            for op in field(input, "ops")?.as_array().ok_or("ops")? {
                let op = op.as_array().ok_or("op")?;
                let name = op[0].as_str().ok_or("op name")?;
                let a: Vec<Value> = op[1..].iter().map(value_in).collect::<Result<_, _>>()?;
                let arg = |i: usize| a.get(i).cloned().unwrap_or(Value::Null);
                results.push(match name {
                    "cookie" => {
                        rest_cookie_collect_status(&mut state, &arg(0).to_string_bytes());
                        Value::Null
                    }
                    "collect_app" => {
                        let kind = arg(0).to_string_bytes();
                        let object = |class: &str, props: &[(&str, Value)]| {
                            let mut properties = PhpArray::new();
                            for (k, v) in props {
                                properties
                                    .insert(Key::from_bytes(k.as_bytes().to_vec()), v.clone());
                            }
                            Value::Object {
                                class: class.into(),
                                properties,
                            }
                        };
                        let text = |s: &str| Value::String(s.as_bytes().to_vec());
                        let status_data = |pairs: &[(&str, i64)]| {
                            let mut data = PhpArray::new();
                            for (k, v) in pairs {
                                data.insert(Key::from_bytes(k.as_bytes().to_vec()), Value::Int(*v));
                            }
                            Value::Array(data)
                        };
                        let subject = match &kind[..] {
                            b"user" => object("WP_User", &[]),
                            b"error" => object(
                                "WP_Error",
                                &[
                                    ("code", text("app_pw_error")),
                                    ("message", text("Bad password")),
                                    ("data", Value::Null),
                                ],
                            ),
                            b"error_status" => object(
                                "WP_Error",
                                &[
                                    ("code", text("app_pw_status")),
                                    ("message", text("Forbidden")),
                                    ("data", status_data(&[("status", 403), ("x", 1)])),
                                ],
                            ),
                            b"error_data" => object(
                                "WP_Error",
                                &[
                                    ("code", text("app_pw_data")),
                                    ("message", text("Data")),
                                    ("data", status_data(&[("x", 1)])),
                                ],
                            ),
                            b"false" => Value::Bool(false),
                            _ => Value::Null,
                        };
                        rest_application_password_collect_status(&mut state, &subject, &arg(1));
                        Value::Null
                    }
                    "check_errors" => {
                        conv(&rest_application_password_check_errors(&mut state, &arg(0)))
                    }
                    _ => rest_get_authenticated_app_password(&state),
                });
            }
            let mut out = PhpArray::new();
            out.insert(Key::from_bytes(b"results".to_vec()), list_value(results));
            out.insert(
                Key::from_bytes(b"cookie".to_vec()),
                state.auth_cookie.clone(),
            );
            let status = match &state.app_password_status {
                Value::Object { class, .. } if class == "WP_User" => {
                    let mut marker = PhpArray::new();
                    marker.insert(Key::from_bytes(b"__wp_user".to_vec()), Value::Bool(true));
                    Value::Array(marker)
                }
                other => conv(other),
            };
            out.insert(Key::from_bytes(b"status".to_vec()), status);
            out.insert(
                Key::from_bytes(b"uuid".to_vec()),
                state.app_password_uuid.clone(),
            );
            Ok(transport(&Value::Array(out)))
        }
        _ => Err(format!("unknown rest_schema vector {function}")),
    }
}

/// `WP_REST_Request::from_url()` (`wprs_from_url_program`).
fn from_url_program(input: &Json) -> Result<Json, String> {
    let calls: Calls = Arc::default();
    let mut ctx = CommentVecCtx::default();
    let spec = field(input, "filter")?;
    if !spec.is_null() {
        let ret = match spec.get("ret") {
            Some(v) => Some(value_in(v)?),
            None => None,
        };
        let sink = Arc::clone(&calls);
        ctx.hooks.add(
            "rest_request_from_url",
            "oracle_filter",
            10,
            wprs_hooks::Callback {
                function: Arc::new(move |_, args| {
                    let first = args.first().cloned().unwrap_or(Value::Null);
                    let url = args.get(1).cloned().unwrap_or(Value::Null);
                    sink.lock().expect("calls").push(json!([
                        transport(&crate::rest_server_vectors::sconv(&first)),
                        transport(&url)
                    ]));
                    ret.clone().unwrap_or(first)
                }),
                accepted_args: 2,
            },
        );
    }
    let pretty = field(input, "pretty")?.as_bool().unwrap_or(false);
    let root: &[u8] = if pretty {
        b"http://x.test/wp-json/"
    } else {
        b"http://x.test/index.php?rest_route=/"
    };
    let url = value_in(field(input, "url")?)?.to_string_bytes();
    let result = match wprs_rest::request::from_url(&mut ctx, &url, root, pretty)? {
        wprs_rest::request::FromUrl::Request(r) => list_value(vec![
            Value::String(r.get_method().to_vec()),
            r.get_route().clone(),
            r.get_query_params().clone(),
        ]),
        wprs_rest::request::FromUrl::Other(v) => crate::rest_server_vectors::sconv(&v),
    };
    Ok(observed(&result, &calls))
}
