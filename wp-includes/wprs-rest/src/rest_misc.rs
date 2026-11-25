//! Small helpers from pinned wp-includes/rest-api.php: `rest_is_field_included`,
//! `rest_get_avatar_sizes`, `rest_get_endpoint_args_for_schema`,
//! `rest_convert_error_to_response` and `rest_ensure_request`.

use crate::request::WpRestRequest;
use wprs_hooks::{HookContext, apply_filters};
use wprs_php::{Key, PhpArray, Value};

fn key(name: &str) -> Key {
    Key::from_bytes(name.as_bytes().to_vec())
}

fn bytes(s: &str) -> Value {
    Value::String(s.as_bytes().to_vec())
}

fn truthy(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::String(s)) => !(s.is_empty() || s == b"0"),
        Some(other) => other.to_bool(),
    }
}

/// rest_is_field_included( $field, $fields ).
pub fn rest_is_field_included(field: &[u8], fields: &[Vec<u8>]) -> bool {
    if fields.iter().any(|f| f == field) {
        return true;
    }
    let with_dot = |prefix: &[u8]| [prefix, b"."].concat();
    fields.iter().any(|accepted| {
        accepted.starts_with(&with_dot(field)) || field.starts_with(&with_dot(accepted))
    })
}

/// rest_get_avatar_sizes(): the `rest_avatar_sizes` filter over 24, 48, 96.
pub fn rest_get_avatar_sizes<C: HookContext>(ctx: &mut C) -> Value {
    let mut sizes = PhpArray::new();
    for (i, n) in [24, 48, 96].into_iter().enumerate() {
        sizes.insert(Key::Int(i as i64), Value::Int(n));
    }
    apply_filters(ctx, "rest_avatar_sizes", Value::Array(sizes), &[])
}

/// rest_get_endpoint_args_for_schema( $schema, $method ); `creatable` is
/// `WP_REST_Server::CREATABLE === $method`.
pub fn rest_get_endpoint_args_for_schema(schema: &PhpArray, creatable: bool) -> PhpArray {
    let properties = match schema.get_bytes(b"properties") {
        Some(Value::Array(p)) if !p.iter().next().is_none() => p.clone(),
        _ => PhpArray::new(),
    };
    let valid: Vec<Vec<u8>> = wprs_model::rest_schema::rest_get_allowed_schema_keywords()
        .iter()
        .map(|(_, v)| v.to_string_bytes())
        .filter(|k| k != b"default" && k != b"required")
        .collect();
    let mut endpoint_args = PhpArray::new();
    for (field_id, params) in properties.iter() {
        let Value::Array(params) = params else {
            continue;
        };
        if truthy(params.get_bytes(b"readonly")) {
            continue;
        }
        let mut arg = PhpArray::new();
        arg.insert(key("validate_callback"), bytes("rest_validate_request_arg"));
        arg.insert(key("sanitize_callback"), bytes("rest_sanitize_request_arg"));
        if creatable
            && let Some(default) = params
                .get_bytes(b"default")
                .filter(|v| !matches!(v, Value::Null))
        {
            arg.insert(key("default"), default.clone());
        }
        if creatable && truthy(params.get_bytes(b"required")) {
            arg.insert(key("required"), Value::Bool(true));
        }
        for prop in &valid {
            if let Some(v) = params.get_bytes(prop).filter(|v| !matches!(v, Value::Null)) {
                arg.insert(Key::from_bytes(prop.clone()), v.clone());
            }
        }
        if let Some(Value::Array(options)) = params.get_bytes(b"arg_options") {
            for (k, v) in options.iter() {
                let skip = !creatable
                    && matches!(k, Key::String(s) if s == b"required" || s == b"default");
                if skip {
                    continue;
                }
                arg.insert(k.clone(), v.clone());
            }
        }
        endpoint_args.insert(field_id.clone(), Value::Array(arg));
    }
    endpoint_args
}

/// One `WP_Error::add()` call.
pub struct ErrorEntry {
    pub code: Vec<u8>,
    pub message: Vec<u8>,
    /// `Null` for `''`/empty data, which `WP_Error::add()` ignores.
    pub data: Value,
}

/// rest_convert_error_to_response( $error ): the response status and data for
/// a `WP_Error` built from `entries` in order.
pub fn rest_convert_error_to_response(entries: &[ErrorEntry]) -> (i64, Value) {
    // WP_Error::$errors, $error_data and $additional_data.
    let mut codes: Vec<Vec<u8>> = Vec::new();
    let mut messages: Vec<Vec<Vec<u8>>> = Vec::new();
    let mut error_data: Vec<Option<Value>> = Vec::new();
    let mut additional: Vec<Vec<Value>> = Vec::new();
    for entry in entries {
        let at = match codes.iter().position(|c| *c == entry.code) {
            Some(at) => at,
            None => {
                codes.push(entry.code.clone());
                messages.push(Vec::new());
                error_data.push(None);
                additional.push(Vec::new());
                codes.len() - 1
            }
        };
        messages[at].push(entry.message.clone());
        if truthy(Some(&entry.data)) {
            if let Some(old) = error_data[at].take() {
                additional[at].push(old);
            }
            error_data[at] = Some(entry.data.clone());
        }
    }
    let all_data = |at: usize| -> Vec<Value> {
        let mut data = additional[at].clone();
        if let Some(last) = &error_data[at] {
            data.push(last.clone());
        }
        data
    };
    let mut status = 500;
    if !codes.is_empty() {
        for data in all_data(0) {
            if let Value::Array(a) = &data
                && let Some(s) = a.get_bytes(b"status")
                && s.numeric_value().is_some()
            {
                status = s.to_int();
            }
        }
    }
    let mut errors: Vec<PhpArray> = Vec::new();
    for at in 0..codes.len() {
        let mut data = all_data(at);
        let last = data.pop().unwrap_or(Value::Null);
        for message in &messages[at] {
            let mut formatted = PhpArray::new();
            formatted.insert(key("code"), Value::String(codes[at].clone()));
            formatted.insert(key("message"), Value::String(message.clone()));
            formatted.insert(key("data"), last.clone());
            if !data.is_empty() {
                let mut list = PhpArray::new();
                for (i, d) in data.iter().enumerate() {
                    list.insert(Key::Int(i as i64), d.clone());
                }
                formatted.insert(key("additional_data"), Value::Array(list));
            }
            errors.push(formatted);
        }
    }
    let mut out = errors.first().cloned().unwrap_or_default();
    if errors.len() > 1 {
        let mut rest = PhpArray::new();
        for (i, e) in errors.iter().skip(1).enumerate() {
            rest.insert(Key::Int(i as i64), Value::Array(e.clone()));
        }
        out.insert(key("additional_errors"), Value::Array(rest));
    }
    (status, Value::Array(out))
}

/// rest_ensure_request( $request ) for a string route or an attributes array.
pub fn rest_ensure_request(request: &Value) -> WpRestRequest {
    match request {
        Value::String(route) => WpRestRequest::new(
            b"GET",
            Value::String(route.clone()),
            Value::Array(PhpArray::new()),
        ),
        other => WpRestRequest::new(b"GET", bytes(""), other.clone()),
    }
}
