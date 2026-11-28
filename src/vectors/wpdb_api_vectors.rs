//! Vector replayer for `wpdb` methods (`wp-includes/class-wpdb.php`).

use serde_json::{Map, Value as Json, json};
use std::sync::Arc;
use wprs_hooks::{Callback, HookContext, Hooks};
use wprs_model::wpdb_api::{
    BailResult, FieldLength, FieldLengthKind, StripField, TablesResult, Wpdb,
};
use wprs_php::{Key, PhpArray, Value, functions_php::BacktraceFrame};

struct Ctx {
    hooks: Hooks<Self>,
}

impl Ctx {
    fn new() -> Self {
        Self {
            hooks: Hooks::default(),
        }
    }
}

impl HookContext for Ctx {
    fn hooks(&mut self) -> &mut Hooks<Self> {
        &mut self.hooks
    }
}

fn hex_bytes(value: &Json) -> Result<Vec<u8>, String> {
    let hex = value.as_str().ok_or("expected hex string")?;
    if !hex.len().is_multiple_of(2) {
        return Err("odd hex length".into());
    }
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).map_err(|e| e.to_string()))
        .collect()
}

fn hex_out(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn value_in(value: &Json) -> Result<Value, String> {
    match value {
        Json::Null => Ok(Value::Null),
        Json::Bool(b) => Ok(Value::Bool(*b)),
        Json::Number(n) => {
            if let Some(i) = n.as_i64() {
                Ok(Value::Int(i))
            } else {
                Ok(Value::Float(n.as_f64().ok_or("bad float")?))
            }
        }
        Json::String(s) => Ok(Value::String(s.as_bytes().to_vec())),
        Json::Array(items) => {
            let mut out = PhpArray::new();
            for (idx, item) in items.iter().enumerate() {
                out.insert(Key::Int(idx as i64), value_in(item)?);
            }
            Ok(Value::Array(out))
        }
        Json::Object(map) => {
            if let Some(hex) = map.get("__hex") {
                return Ok(Value::String(hex_bytes(hex)?));
            }
            if let Some(entries) = map.get("__assoc").and_then(Json::as_array) {
                let mut out = PhpArray::new();
                for entry in entries {
                    let pair = entry.as_array().ok_or("bad assoc entry")?;
                    let key = match &pair[0] {
                        Json::Number(n) => Key::Int(n.as_i64().ok_or("bad int key")?),
                        Json::String(s) => Key::String(s.as_bytes().to_vec()),
                        Json::Object(kmap) if kmap.contains_key("__hex") => {
                            Key::String(hex_bytes(&kmap["__hex"])?)
                        }
                        _ => return Err("bad assoc key".into()),
                    };
                    out.insert(key, value_in(&pair[1])?);
                }
                return Ok(Value::Array(out));
            }
            let mut out = PhpArray::new();
            for (k, v) in map {
                out.insert(Key::String(k.as_bytes().to_vec()), value_in(v)?);
            }
            Ok(Value::Array(out))
        }
    }
}

fn value_out(value: &Value) -> Json {
    match value {
        Value::Null => Json::Null,
        Value::Bool(b) => json!(b),
        Value::Int(i) => json!(i),
        Value::Float(f) => json!(f),
        Value::String(bytes) => json!({"__hex": hex_out(bytes)}),
        Value::Array(arr) => {
            let mut entries = Vec::new();
            for (k, v) in arr.iter() {
                let kj = match k {
                    Key::Int(i) => json!(i),
                    Key::String(s) => json!({"__hex": hex_out(s)}),
                };
                entries.push(json!([kj, value_out(v)]));
            }
            json!({"__assoc": entries})
        }
        Value::Object { .. } => Json::Null,
    }
}

fn replace_placeholder(bytes: &[u8], ph: &[u8]) -> Vec<u8> {
    if ph.is_empty() {
        return bytes.to_vec();
    }
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i..].starts_with(ph) {
            out.extend_from_slice(b"<PH>");
            i += ph.len();
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    out
}

fn normalize_value_ph(value: &Value, ph: &[u8]) -> Value {
    match value {
        Value::String(b) => Value::String(replace_placeholder(b, ph)),
        Value::Array(arr) => {
            let mut out = PhpArray::new();
            for (k, v) in arr.iter() {
                out.insert(k.clone(), normalize_value_ph(v, ph));
            }
            Value::Array(out)
        }
        other => other.clone(),
    }
}

fn configure_wpdb(input: &Json) -> Result<Wpdb, String> {
    let mut db = Wpdb::default();
    if let Some(v) = input.get("base_prefix")
        && !v.is_null()
    {
        db.base_prefix = Some(hex_bytes(v)?);
    }
    if let Some(v) = input.get("prefix")
        && !v.is_null()
    {
        db.prefix = hex_bytes(v)?;
    }
    if let Some(v) = input.get("blogid").and_then(Json::as_i64) {
        db.blogid = v;
    }
    if let Some(v) = input.get("siteid").and_then(Json::as_i64) {
        db.siteid = v;
    }
    if let Some(v) = input.get("charset")
        && !v.is_null()
    {
        db.charset = Some(hex_bytes(v)?);
    }
    if let Some(v) = input.get("collate")
        && !v.is_null()
    {
        db.collate = Some(hex_bytes(v)?);
    }
    if let Some(v) = input.get("show_errors").and_then(Json::as_bool) {
        db.show_errors = v;
    }
    if let Some(v) = input.get("suppress_errors").and_then(Json::as_bool) {
        db.suppress_errors = v;
    }
    if let Some(v) = input.get("server_info")
        && !v.is_null()
    {
        db.server_info = hex_bytes(v)?;
    }
    if let Some(v) = input.get("connected").and_then(Json::as_bool) {
        db.connected = v;
    }
    if let Some(v) = input.get("last_query")
        && !v.is_null()
    {
        db.last_query = Some(hex_bytes(v)?);
    }
    if let Some(obj) = input.get("field_types").and_then(Json::as_object) {
        for (k, v) in obj {
            db.field_types.insert(k.as_bytes().to_vec(), hex_bytes(v)?);
        }
    }
    if let Some(arr) = input.get("extra_tables").and_then(Json::as_array) {
        for item in arr {
            db.tables
                .push(item.as_str().ok_or("table str")?.to_string());
        }
    }
    Ok(db)
}

fn table_props_json(db: &Wpdb) -> Json {
    let mut map = Map::new();
    for (k, v) in &db.table_props {
        map.insert(k.clone(), json!(hex_out(v)));
    }
    Json::Object(map)
}

pub fn replay(function: &str, input: &Json) -> Result<Json, String> {
    let mut ctx = Ctx::new();
    match function {
        "wpdb::get_table_from_query" => {
            let query = hex_bytes(input.get("query").ok_or("missing query")?)?;
            Ok(match Wpdb::get_table_from_query(&query) {
                Some(table) => json!(hex_out(&table)),
                None => json!(false),
            })
        }
        "wpdb::get_charset_collate" => {
            let db = configure_wpdb(input)?;
            Ok(json!(hex_out(&db.get_charset_collate())))
        }
        "wpdb::init_charset" => {
            let mut db = configure_wpdb(input)?;
            let db_charset = match input.get("db_charset") {
                Some(v) if !v.is_null() => Some(hex_bytes(v)?),
                _ => None,
            };
            let db_collate = match input.get("db_collate") {
                Some(v) if !v.is_null() => Some(hex_bytes(v)?),
                _ => None,
            };
            db.init_charset(db_charset.as_deref(), db_collate.as_deref());
            Ok(json!({
                "charset": db.charset.as_deref().map(hex_out),
                "collate": db.collate.as_deref().map(hex_out),
            }))
        }
        "wpdb::get_blog_prefix" => {
            let db = configure_wpdb(input)?;
            let blog_id = input.get("arg_blog_id").and_then(Json::as_i64);
            Ok(json!(hex_out(&db.get_blog_prefix(blog_id))))
        }
        "wpdb::tables" => {
            let db = configure_wpdb(input)?;
            let scope = input.get("scope").and_then(Json::as_str).unwrap_or("all");
            let prefix = input
                .get("use_prefix")
                .and_then(Json::as_bool)
                .unwrap_or(true);
            let blog_id = input.get("arg_blog_id").and_then(Json::as_i64).unwrap_or(0);
            Ok(match db.tables(scope, prefix, blog_id) {
                TablesResult::List(list) => json!({"kind": "list", "items": list}),
                TablesResult::Map(pairs) => {
                    let entries: Vec<Json> = pairs
                        .into_iter()
                        .map(|(k, v)| json!([k, hex_out(&v)]))
                        .collect();
                    json!({"kind": "map", "items": entries})
                }
            })
        }
        "wpdb::set_prefix" => {
            let mut db = configure_wpdb(input)?;
            let new_prefix = hex_bytes(input.get("new_prefix").ok_or("missing new_prefix")?)?;
            let set_names = input
                .get("set_table_names")
                .and_then(Json::as_bool)
                .unwrap_or(true);
            let result = match db.set_prefix(&new_prefix, set_names) {
                Ok(old) => json!({"ok": hex_out(&old)}),
                Err(e) => json!({"error": {"code": e.code, "message": e.message}}),
            };
            Ok(json!({
                "result": result,
                "base_prefix": db.base_prefix.as_deref().map(hex_out),
                "prefix": hex_out(&db.prefix),
                "tables": table_props_json(&db),
            }))
        }
        "wpdb::set_blog_id" => {
            let mut db = configure_wpdb(input)?;
            let new_blog_id = input.get("new_blog_id").and_then(Json::as_i64).unwrap_or(0);
            let network_id = input.get("network_id").and_then(Json::as_i64).unwrap_or(0);
            let old = db.set_blog_id(new_blog_id, network_id);
            Ok(json!({
                "old": old,
                "blogid": db.blogid,
                "siteid": db.siteid,
                "prefix": hex_out(&db.prefix),
                "tables": table_props_json(&db),
            }))
        }
        "wpdb::_escape" => {
            let mut db = configure_wpdb(input)?;
            let data = value_in(input.get("data").ok_or("missing data")?)?;
            let escaped = db.escape_internal(&mut ctx, &data);
            let ph = db.placeholder_escape(&mut ctx);
            Ok(value_out(&normalize_value_ph(&escaped, &ph)))
        }
        "wpdb::escape" => {
            let mut db = configure_wpdb(input)?;
            let data = value_in(input.get("data").ok_or("missing data")?)?;
            let escaped = db.escape(&mut ctx, &data);
            Ok(value_out(&escaped))
        }
        "wpdb::escape_by_ref" => {
            let mut db = configure_wpdb(input)?;
            let mut data = value_in(input.get("data").ok_or("missing data")?)?;
            db.escape_by_ref(&mut ctx, &mut data);
            let ph = db.placeholder_escape(&mut ctx);
            Ok(value_out(&normalize_value_ph(&data, &ph)))
        }
        "wpdb::show_errors" => {
            let mut db = configure_wpdb(input)?;
            let steps = input
                .get("steps")
                .and_then(Json::as_array)
                .ok_or("missing steps")?;
            let mut out = Vec::new();
            for step in steps {
                let prev = match step.as_bool() {
                    Some(b) => db.show_errors(b),
                    None => db.show_errors(true),
                };
                out.push(json!([prev, db.show_errors]));
            }
            Ok(Json::Array(out))
        }
        "wpdb::hide_errors" => {
            let mut db = configure_wpdb(input)?;
            let steps = input
                .get("steps")
                .and_then(Json::as_array)
                .ok_or("missing steps")?;
            let mut out = Vec::new();
            for step in steps {
                let op = step.as_str().ok_or("step str")?;
                let prev = match op {
                    "hide" => db.hide_errors(),
                    "show" => db.show_errors(true),
                    _ => return Err("bad op".into()),
                };
                out.push(json!([prev, db.show_errors]));
            }
            Ok(Json::Array(out))
        }
        "wpdb::suppress_errors" => {
            let mut db = configure_wpdb(input)?;
            let steps = input
                .get("steps")
                .and_then(Json::as_array)
                .ok_or("missing steps")?;
            let mut out = Vec::new();
            for step in steps {
                let prev = match step.as_bool() {
                    Some(b) => db.suppress_errors(b),
                    None => db.suppress_errors(true),
                };
                out.push(json!([prev, db.suppress_errors]));
            }
            Ok(Json::Array(out))
        }
        "wpdb::flush" => {
            let mut db = configure_wpdb(input)?;
            db.last_result = vec![Value::Int(1), Value::Int(2)];
            db.col_info = Some(vec![Value::String(b"id".to_vec())]);
            db.last_query = Some(b"SELECT 1".to_vec());
            db.rows_affected = input
                .get("rows_affected")
                .and_then(Json::as_i64)
                .unwrap_or(0);
            db.num_rows = input.get("num_rows").and_then(Json::as_i64).unwrap_or(0);
            db.last_error = hex_bytes(input.get("last_error").ok_or("missing last_error")?)?;
            db.num_queries = input.get("num_queries").and_then(Json::as_i64).unwrap_or(0);
            db.insert_id = input.get("insert_id").and_then(Json::as_i64).unwrap_or(0);
            db.flush();
            Ok(json!({
                "last_result_len": db.last_result.len(),
                "col_info_null": db.col_info.is_none(),
                "last_query_null": db.last_query.is_none(),
                "rows_affected": db.rows_affected,
                "num_rows": db.num_rows,
                "last_error": hex_out(&db.last_error),
                "num_queries": db.num_queries,
                "insert_id": db.insert_id,
            }))
        }
        "wpdb::print_error" => {
            let mut db = configure_wpdb(input)?;
            let err = hex_bytes(input.get("error").ok_or("missing error")?)?;
            let res = db.print_error(&err);
            let logged: Vec<Json> = db
                .ezsql_error
                .iter()
                .map(|e| {
                    json!({
                        "query": e.query.as_deref().map(hex_out),
                        "error_str": hex_out(&e.error_str),
                    })
                })
                .collect();
            Ok(json!({
                "result": if res.returned_false { json!(false) } else { Json::Null },
                "output": hex_out(&res.output),
                "logged": logged,
            }))
        }
        "wpdb::bail" => {
            let mut db = configure_wpdb(input)?;
            let msg = hex_bytes(input.get("message").ok_or("missing message")?)?;
            let code = input.get("code").and_then(Json::as_str).unwrap_or("500");
            let outcome = db.bail(&msg, code, b"");
            Ok(match outcome {
                BailResult::ReturnedFalse => {
                    let err = db.error.as_ref().map(|e| {
                        let code_json = match e.php_code_key() {
                            Key::Int(i) => json!(i),
                            Key::String(s) => json!(String::from_utf8_lossy(&s)),
                        };
                        json!({"code": code_json, "message": hex_out(e.message.as_bytes())})
                    });
                    json!({"died": false, "return": false, "error": err})
                }
                BailResult::Died(died_msg) => {
                    json!({"died": true, "message": hex_out(&died_msg)})
                }
            })
        }
        "wpdb::placeholder_escape" => {
            let mut db = configure_wpdb(input)?;
            let calls = input.get("calls").and_then(Json::as_u64).unwrap_or(2);
            let first = db.placeholder_escape(&mut ctx);
            let mut same = true;
            for _ in 1..calls {
                if db.placeholder_escape(&mut ctx) != first {
                    same = false;
                }
            }
            let valid_format = first.len() == 66
                && first[0] == b'{'
                && first[65] == b'}'
                && first[1..65]
                    .iter()
                    .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
            let has_filter_prio =
                match ctx
                    .hooks()
                    .has("query", Some("wpdb::remove_placeholder_escape"), None)
                {
                    Value::Int(p) => Some(p),
                    _ => None,
                };
            Ok(json!({
                "valid_format": valid_format,
                "stable": same,
                "filter_priority": has_filter_prio,
            }))
        }
        "wpdb::remove_placeholder_escape" => {
            let mut db = configure_wpdb(input)?;
            let ph = db.placeholder_escape(&mut ctx);
            let raw = hex_bytes(input.get("query").ok_or("missing query")?)?;
            // Substitute `<PH>` marker in the input with the live placeholder token.
            let mut with_ph = Vec::with_capacity(raw.len());
            let mut i = 0;
            while i < raw.len() {
                if raw[i..].starts_with(b"<PH>") {
                    with_ph.extend_from_slice(&ph);
                    i += 4;
                } else {
                    with_ph.push(raw[i]);
                    i += 1;
                }
            }
            let cleaned = db.remove_placeholder_escape(&mut ctx, &with_ph);
            Ok(json!(hex_out(&cleaned)))
        }
        "wpdb::process_field_formats" => {
            let db = configure_wpdb(input)?;
            let data = match value_in(input.get("data").ok_or("missing data")?)? {
                Value::Array(arr) => arr,
                _ => return Err("data must be array".into()),
            };
            let format = value_in(input.get("format").unwrap_or(&Json::Null))?;
            let out = db.process_field_formats(&data, &format);
            Ok(value_out(&Value::Array(out)))
        }
        "wpdb::has_cap" => {
            let db = configure_wpdb(input)?;
            let cap = hex_bytes(input.get("cap").ok_or("missing cap")?)?;
            Ok(json!(db.has_cap(&cap)))
        }
        "wpdb::supports_collation" => {
            let db = configure_wpdb(input)?;
            Ok(json!(db.supports_collation(&mut ctx)))
        }
        "wpdb::db_version" => {
            let db = configure_wpdb(input)?;
            Ok(json!(hex_out(&db.db_version())))
        }
        "wpdb::check_database_version" => {
            let db = configure_wpdb(input)?;
            let req = hex_bytes(input.get("required").ok_or("missing required")?)?;
            Ok(match db.check_database_version(&req) {
                Ok(()) => Json::Null,
                Err(e) => json!({"error": {"code": e.code, "message": e.message}}),
            })
        }
        "wpdb::timer_start" => {
            let mut db = configure_wpdb(input)?;
            let initial = input.get("initial").and_then(Json::as_f64);
            db.time_start = initial;
            let ret = db.timer_start(1_700_000_000.5);
            Ok(json!({
                "return": ret,
                "is_positive_float": db.time_start.is_some_and(|t| t > 0.0),
            }))
        }
        "wpdb::timer_stop" => {
            let mut db = configure_wpdb(input)?;
            let delta = input.get("delta").and_then(Json::as_i64).unwrap_or(0);
            let now = 1_700_000_100.0;
            db.time_start = Some(now - delta as f64);
            let elapsed = db.timer_stop(now);
            Ok(json!(elapsed.round() as i64))
        }
        "wpdb::log_query" => {
            let mut db = configure_wpdb(input)?;
            if let Some(tag) = input.get("filter_tag").and_then(Json::as_str) {
                let tag_bytes = tag.as_bytes().to_vec();
                ctx.hooks().add(
                    "log_query_custom_data",
                    "test_filter",
                    10,
                    Callback {
                        function: Arc::new(move |_, args| {
                            let mut arr = match args.first() {
                                Some(Value::Array(a)) => a.clone(),
                                _ => PhpArray::new(),
                            };
                            let q_len = args
                                .get(1)
                                .map(|v| v.to_string_bytes().len() as i64)
                                .unwrap_or(0);
                            arr.insert(
                                Key::String(b"tag".to_vec()),
                                Value::String(tag_bytes.clone()),
                            );
                            arr.insert(Key::String(b"qlen".to_vec()), Value::Int(q_len));
                            Value::Array(arr)
                        }),
                        accepted_args: 5,
                    },
                );
            }
            let entries = input
                .get("entries")
                .and_then(Json::as_array)
                .ok_or("missing entries")?;
            for entry in entries {
                let q = hex_bytes(entry.get("query").ok_or("missing query")?)?;
                let qt = entry.get("time").and_then(Json::as_f64).unwrap_or(0.0);
                let cs = hex_bytes(entry.get("callstack").ok_or("missing callstack")?)?;
                let qs = entry.get("start").and_then(Json::as_f64).unwrap_or(0.0);
                let qd = value_in(entry.get("data").unwrap_or(&Json::Null))?;
                db.log_query(&mut ctx, q, qt, cs, qs, qd);
            }
            let out: Vec<Json> = db
                .queries
                .iter()
                .map(|e| {
                    json!([
                        hex_out(&e.query),
                        e.query_time,
                        hex_out(&e.query_callstack),
                        e.query_start,
                        value_out(&e.query_data),
                    ])
                })
                .collect();
            Ok(Json::Array(out))
        }
        "wpdb::__get" | "wpdb::__set" | "wpdb::__isset" | "wpdb::__unset" => {
            let mut db = configure_wpdb(input)?;
            let ops = input
                .get("ops")
                .and_then(Json::as_array)
                .ok_or("missing ops")?;
            let mut results = Vec::new();
            for op in ops {
                let kind = op.get("op").and_then(Json::as_str).ok_or("op")?;
                let name = op.get("name").and_then(Json::as_str).ok_or("name")?;
                match kind {
                    "get" => results.push(value_out(&db.magic_get(name))),
                    "set" => {
                        let val = value_in(op.get("value").unwrap_or(&Json::Null))?;
                        db.magic_set(name, val);
                        results.push(Json::Null);
                    }
                    "isset" => results.push(json!(db.magic_isset(name))),
                    "unset" => {
                        db.magic_unset(name);
                        results.push(Json::Null);
                    }
                    other => return Err(format!("unknown magic op {other}")),
                }
            }
            Ok(Json::Array(results))
        }
        "wpdb::strip_invalid_text" => {
            let db = configure_wpdb(input)?;
            let fields = input
                .get("fields")
                .and_then(Json::as_array)
                .ok_or("missing fields")?;
            let mut data = Vec::with_capacity(fields.len());
            for f in fields {
                let name = f
                    .get("name")
                    .and_then(Json::as_str)
                    .ok_or("name")?
                    .to_string();
                let val = value_in(f.get("value").ok_or("value")?)?;
                let charset = match f.get("charset") {
                    Some(Json::Bool(false)) | Some(Json::Null) | None => None,
                    Some(v) => Some(hex_bytes(v)?),
                };
                let length = match f.get("length") {
                    Some(Json::Object(obj)) => {
                        let kind = match obj.get("type").and_then(Json::as_str) {
                            Some("byte") => FieldLengthKind::Byte,
                            _ => FieldLengthKind::Char,
                        };
                        let length = obj.get("length").and_then(Json::as_i64).unwrap_or(0);
                        Some(FieldLength { kind, length })
                    }
                    _ => None,
                };
                let ascii = f.get("ascii").and_then(Json::as_bool);
                data.push((
                    name,
                    StripField {
                        value: val,
                        charset,
                        length,
                        ascii,
                    },
                ));
            }
            let out = match db.strip_invalid_text(data) {
                Ok(fields) => {
                    let items: Vec<Json> = fields
                        .into_iter()
                        .map(|(k, f)| json!([k, value_out(&f.value)]))
                        .collect();
                    json!({"ok": items})
                }
                Err(e) => json!({"error": {"code": e.code, "message": e.message}}),
            };
            Ok(out)
        }
        "wpdb::get_caller" => {
            let via_wpdb = input
                .get("via_wpdb")
                .and_then(Json::as_bool)
                .unwrap_or(false);
            let outer = input
                .get("outer")
                .and_then(Json::as_str)
                .unwrap_or("wprs_caller_entry");
            let mut trace = vec![
                BacktraceFrame {
                    function: b"wp_debug_backtrace_summary".to_vec(),
                    class: None,
                    call_type: Vec::new(),
                    arg0: None,
                },
                BacktraceFrame {
                    function: b"get_caller".to_vec(),
                    class: Some(b"wpdb".to_vec()),
                    call_type: b"->".to_vec(),
                    arg0: None,
                },
            ];
            if via_wpdb {
                trace.push(BacktraceFrame {
                    function: b"inner_query".to_vec(),
                    class: Some(b"wpdb".to_vec()),
                    call_type: b"->".to_vec(),
                    arg0: None,
                });
            }
            trace.push(BacktraceFrame {
                function: b"run".to_vec(),
                class: Some(b"WprsCallerHelper".to_vec()),
                call_type: b"->".to_vec(),
                arg0: None,
            });
            trace.push(BacktraceFrame {
                function: outer.as_bytes().to_vec(),
                class: None,
                call_type: Vec::new(),
                arg0: None,
            });
            let summary = Wpdb::get_caller(&trace, b"/virtual/wp-content", b"/virtual");
            Ok(json!(hex_out(&summary.to_string_bytes())))
        }
        other => Err(format!("unknown wpdb vector {other}")),
    }
}
