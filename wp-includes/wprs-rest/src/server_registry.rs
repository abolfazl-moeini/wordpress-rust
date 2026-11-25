//! The route registry of `WP_REST_Server` from pinned
//! wp-includes/rest-api/class-wp-rest-server.php: `__construct`, `register_route`,
//! `get_routes`, `get_namespaces`, `get_route_options`, `is_dispatching` and
//! `get_json_encode_options`. The dispatch half lives in the request path.

use wprs_formatting::{escaping::EscapeContext, query_arg::wp_parse_args};
use wprs_hooks::apply_filters;
use wprs_php::{Key, PhpArray, Value};

fn key(name: &str) -> Key {
    Key::from_bytes(name.as_bytes().to_vec())
}

fn text(s: &str) -> Value {
    Value::String(s.as_bytes().to_vec())
}

fn array_key(value: &Value) -> Key {
    match value {
        Value::Int(n) => Key::Int(*n),
        Value::Bool(b) => Key::Int(i64::from(*b)),
        Value::Null => Key::from_bytes(Vec::new()),
        other => Key::from_bytes(other.to_string_bytes()),
    }
}

fn truthy(value: &Value) -> bool {
    match value {
        Value::String(s) => !(s.is_empty() || s == b"0"),
        Value::Null => false,
        Value::Array(a) => a.iter().next().is_some(),
        other => other.to_bool(),
    }
}

fn pairs(items: Vec<(&str, Value)>) -> Value {
    let mut out = PhpArray::new();
    for (k, v) in items {
        out.insert(key(k), v);
    }
    Value::Array(out)
}

fn list(items: Vec<Value>) -> Value {
    let mut out = PhpArray::new();
    for (i, v) in items.into_iter().enumerate() {
        out.insert(Key::Int(i as i64), v);
    }
    Value::Array(out)
}

fn server_object() -> Value {
    Value::Object {
        class: "WP_REST_Server".into(),
        properties: PhpArray::new(),
    }
}

fn server_callback(method: &str) -> Value {
    list(vec![server_object(), text(method)])
}

/// `array_merge( $a, $b )`: string keys overwrite, integer keys renumber.
fn array_merge(a: &PhpArray, b: &PhpArray) -> PhpArray {
    let mut out = PhpArray::new();
    let mut next = 0i64;
    for part in [a, b] {
        for (k, v) in part.iter() {
            match k {
                Key::Int(_) => {
                    out.insert(Key::Int(next), v.clone());
                    next += 1;
                }
                Key::String(_) => out.insert(k.clone(), v.clone()),
            }
        }
    }
    out
}

/// `$endpoints`, `$namespaces`, `$route_options` and `$dispatching_requests`.
#[derive(Clone, Debug, Default)]
pub struct RestServerRegistry {
    pub endpoints: PhpArray,
    pub namespaces: PhpArray,
    pub route_options: PhpArray,
    pub dispatching: i64,
}

impl RestServerRegistry {
    /// `new WP_REST_Server()`.
    pub fn new<C: EscapeContext>(ctx: &mut C) -> Self {
        let max = apply_filters(ctx, "rest_get_max_batch_size", Value::Int(25), &[]);
        let enum_of = |values: &[&str]| list(values.iter().map(|v| text(v)).collect());
        let batch_item = pairs(vec![
            ("type", text("object")),
            (
                "properties",
                pairs(vec![
                    (
                        "method",
                        pairs(vec![
                            ("type", text("string")),
                            ("enum", enum_of(&["POST", "PUT", "PATCH", "DELETE"])),
                            ("default", text("POST")),
                        ]),
                    ),
                    (
                        "path",
                        pairs(vec![
                            ("type", text("string")),
                            ("required", Value::Bool(true)),
                        ]),
                    ),
                    (
                        "body",
                        pairs(vec![
                            ("type", text("object")),
                            ("properties", Value::Array(PhpArray::new())),
                            ("additionalProperties", Value::Bool(true)),
                        ]),
                    ),
                    (
                        "headers",
                        pairs(vec![
                            ("type", text("object")),
                            ("properties", Value::Array(PhpArray::new())),
                            (
                                "additionalProperties",
                                pairs(vec![
                                    ("type", list(vec![text("string"), text("array")])),
                                    ("items", pairs(vec![("type", text("string"))])),
                                ]),
                            ),
                        ]),
                    ),
                ]),
            ),
        ]);
        let index = pairs(vec![
            ("callback", server_callback("get_index")),
            ("methods", text("GET")),
            (
                "args",
                pairs(vec![("context", pairs(vec![("default", text("view"))]))]),
            ),
        ]);
        let batch = pairs(vec![
            ("callback", server_callback("serve_batch_request_v1")),
            ("methods", text("POST")),
            (
                "args",
                pairs(vec![
                    (
                        "validation",
                        pairs(vec![
                            ("type", text("string")),
                            ("enum", enum_of(&["require-all-validate", "normal"])),
                            ("default", text("normal")),
                        ]),
                    ),
                    (
                        "requests",
                        pairs(vec![
                            ("required", Value::Bool(true)),
                            ("type", text("array")),
                            ("maxItems", max),
                            ("items", batch_item),
                        ]),
                    ),
                ]),
            ),
        ]);
        let mut endpoints = PhpArray::new();
        endpoints.insert(key("/"), index);
        endpoints.insert(key("/batch/v1"), batch);
        Self {
            endpoints,
            namespaces: PhpArray::new(),
            route_options: PhpArray::new(),
            dispatching: 0,
        }
    }

    /// `register_route( $route_namespace, $route, $route_args, $override )`.
    pub fn register_route(
        &mut self,
        route_namespace: &Value,
        route: &Value,
        route_args: &Value,
        override_existing: bool,
    ) {
        let ns_key = array_key(route_namespace);
        if self.namespaces.get(&ns_key).is_none() {
            self.namespaces
                .insert(ns_key.clone(), Value::Array(PhpArray::new()));
            let namespace_arg = pairs(vec![("default", route_namespace.clone())]);
            let args = pairs(vec![
                ("namespace", namespace_arg),
                ("context", pairs(vec![("default", text("view"))])),
            ]);
            let handler = pairs(vec![
                ("methods", text("GET")),
                ("callback", server_callback("get_namespace_index")),
                ("args", args),
            ]);
            let mut index_route = Vec::new();
            index_route.push(b'/');
            index_route.extend(route_namespace.to_string_bytes());
            self.register_route(
                route_namespace,
                &Value::String(index_route),
                &list(vec![handler]),
                false,
            );
        }
        let route_key = array_key(route);
        let mut group = match self.namespaces.get(&ns_key) {
            Some(Value::Array(g)) => g.clone(),
            _ => PhpArray::new(),
        };
        group.insert(route_key.clone(), Value::Bool(true));
        self.namespaces.insert(ns_key, Value::Array(group));
        let mut args = match route_args {
            Value::Array(a) => a.clone(),
            _ => PhpArray::new(),
        };
        args.insert(key("namespace"), route_namespace.clone());
        let existing_empty = self.endpoints.get(&route_key).is_none_or(|v| !truthy(v));
        if override_existing || existing_empty {
            self.endpoints.insert(route_key, Value::Array(args));
        } else if let Some(Value::Array(existing)) = self.endpoints.get(&route_key).cloned() {
            self.endpoints
                .insert(route_key, Value::Array(array_merge(&existing, &args)));
        }
    }

    /// `get_routes( $route_namespace )`.
    pub fn get_routes<C: EscapeContext>(
        &mut self,
        ctx: &mut C,
        route_namespace: &Value,
    ) -> PhpArray {
        let mut endpoints = self.endpoints.clone();
        if truthy(route_namespace) {
            let mut kept = PhpArray::new();
            for (route, entry) in endpoints.iter() {
                let matches = match entry {
                    Value::Array(a) => a
                        .get_bytes(b"namespace")
                        .is_some_and(|ns| ns.loose_eq(route_namespace)),
                    _ => false,
                };
                if matches {
                    kept.insert(route.clone(), entry.clone());
                }
            }
            endpoints = kept;
        }
        let filtered = apply_filters(ctx, "rest_endpoints", Value::Array(endpoints), &[]);
        let Value::Array(endpoints) = filtered else {
            return PhpArray::new();
        };
        let mut defaults = PhpArray::new();
        defaults.insert(key("methods"), text(""));
        defaults.insert(key("accept_json"), Value::Bool(false));
        defaults.insert(key("accept_raw"), Value::Bool(false));
        defaults.insert(key("show_in_index"), Value::Bool(true));
        defaults.insert(key("args"), Value::Array(PhpArray::new()));
        let defaults = Value::Array(defaults);
        let mut out = PhpArray::new();
        for (route, handlers) in endpoints.iter() {
            let mut handlers = match handlers {
                Value::Array(a) => a.clone(),
                other => {
                    out.insert(route.clone(), other.clone());
                    continue;
                }
            };
            if handlers
                .get_bytes(b"callback")
                .is_some_and(|v| !matches!(v, Value::Null))
            {
                let mut wrapped = PhpArray::new();
                wrapped.insert(Key::Int(0), Value::Array(handlers));
                handlers = wrapped;
            }
            let options_slot = match self.route_options.get(route) {
                Some(Value::Array(o)) => o.clone(),
                _ => PhpArray::new(),
            };
            let mut options = options_slot;
            let keys: Vec<Key> = handlers.iter().map(|(k, _)| k.clone()).collect();
            for handler_key in keys {
                let handler = handlers.get(&handler_key).cloned().unwrap_or(Value::Null);
                let numeric = match &handler_key {
                    Key::Int(_) => true,
                    Key::String(s) => Value::String(s.clone()).numeric_value().is_some(),
                };
                if !numeric {
                    options.insert(handler_key.clone(), handler);
                    handlers.remove(&handler_key);
                    continue;
                }
                let mut parsed = wp_parse_args(ctx, &handler, &defaults);
                let methods: Vec<Vec<u8>> = match parsed.get_bytes(b"methods") {
                    Some(Value::String(s)) => s.split(|b| *b == b',').map(<[u8]>::to_vec).collect(),
                    Some(Value::Array(a)) => a.iter().map(|(_, v)| v.to_string_bytes()).collect(),
                    _ => Vec::new(),
                };
                let mut normalized = PhpArray::new();
                for method in methods {
                    let trimmed = wprs_php::functions::trim_default(&method).to_ascii_uppercase();
                    normalized.insert(Key::from_bytes(trimmed), Value::Bool(true));
                }
                parsed.insert(key("methods"), Value::Array(normalized));
                handlers.insert(handler_key, Value::Array(parsed));
            }
            self.route_options
                .insert(route.clone(), Value::Array(options));
            out.insert(route.clone(), Value::Array(handlers));
        }
        out
    }

    /// `get_namespaces()`.
    pub fn get_namespaces(&self) -> PhpArray {
        let mut out = PhpArray::new();
        for (i, (k, _)) in self.namespaces.iter().enumerate() {
            let value = match k {
                Key::Int(n) => Value::Int(*n),
                Key::String(s) => Value::String(s.clone()),
            };
            out.insert(Key::Int(i as i64), value);
        }
        out
    }

    /// `get_route_options( $route )`: `Null` when the route has none.
    pub fn get_route_options(&self, route: &Value) -> Value {
        self.route_options
            .get(&array_key(route))
            .cloned()
            .unwrap_or(Value::Null)
    }

    /// `is_dispatching()`.
    pub fn is_dispatching(&self) -> bool {
        self.dispatching != 0
    }
}

/// `get_json_encode_options( $request )`: `JSON_PRETTY_PRINT` (128) for `_pretty`, filtered.
pub fn get_json_encode_options<C: EscapeContext>(ctx: &mut C, has_pretty_param: bool) -> Value {
    let options = if has_pretty_param { 128 } else { 0 };
    apply_filters(
        ctx,
        "rest_json_encode_options",
        Value::Int(options),
        &[Value::Object {
            class: "WP_REST_Request".into(),
            properties: PhpArray::new(),
        }],
    )
}
