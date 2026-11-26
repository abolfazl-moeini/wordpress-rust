//! `theme-api:wpdb` op: replays a wpdb program on a fresh wpdb object for
//! comparison with class-wpdb.php. Test tooling only.
use crate::Ctx;
use crate::wpdb_db::{Charset, ColLength, Wpdb};
use serde_json::{Value as Json, json};
use wprs_php::{Key, PhpArray, Value};

/// Inputs: `{"hex": "..."}` carries bytes that are not UTF-8.
fn decode(json: &Json) -> Value {
    if let Some(hex) = json
        .as_object()
        .filter(|o| o.len() == 1)
        .and_then(|o| o.get("hex"))
        .and_then(Json::as_str)
    {
        let bytes = (0..hex.len() / 2)
            .map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap_or(0))
            .collect();
        return Value::String(bytes);
    }
    match json {
        Json::Array(items) => {
            let mut array = PhpArray::new();
            for (i, item) in items.iter().enumerate() {
                array.insert(Key::Int(i as i64), decode(item));
            }
            Value::Array(array)
        }
        Json::Object(map) => {
            let mut array = PhpArray::new();
            for (k, v) in map {
                array.insert(Key::from_bytes(k.as_bytes().to_vec()), decode(v));
            }
            Value::Array(array)
        }
        other => Value::from_json(other.clone()),
    }
}

fn bytes(json: &Json) -> Option<Vec<u8>> {
    match decode(json) {
        Value::Null => None,
        other => Some(other.to_string_bytes()),
    }
}

fn plain(value: &Value) -> Json {
    match value {
        Value::String(s) if std::str::from_utf8(s).is_err() => {
            let hex: String = s.iter().map(|b| format!("{b:02x}")).collect();
            json!(["hex", hex])
        }
        Value::Object { properties, .. } => {
            json!(["object", plain(&Value::Array(properties.clone()))])
        }
        Value::Array(array) => {
            let is_list = array
                .iter()
                .enumerate()
                .all(|(i, (k, _))| matches!(k, Key::Int(n) if *n == i as i64));
            if is_list {
                Json::Array(array.iter().map(|(_, v)| plain(v)).collect())
            } else {
                let mut map = serde_json::Map::new();
                for (k, v) in array.iter() {
                    let key = match k {
                        Key::Int(n) => n.to_string(),
                        Key::String(b) => String::from_utf8_lossy(b).into_owned(),
                    };
                    map.insert(key, plain(v));
                }
                Json::Object(map)
            }
        }
        other => crate::theme_api_check::json_of_value(other),
    }
}

fn charset(c: Charset) -> Json {
    match c {
        Charset::Name(n) => plain(&Value::String(n)),
        Charset::False => json!(false),
        Charset::Error => json!(["error", "wpdb_get_table_charset_failure"]),
    }
}

fn database_name(ctx: &mut Ctx) -> Vec<u8> {
    ctx.database
        .raw_query(&mut ctx.connection, b"SELECT DATABASE()")
        .ok()
        .and_then(|o| o.rows.into_iter().next())
        .and_then(|r| r.into_iter().next().flatten())
        .unwrap_or_default()
}

fn replace(haystack: &[u8], needle: &[u8], with: &[u8]) -> Vec<u8> {
    if needle.is_empty() {
        return haystack.to_vec();
    }
    let mut out = Vec::new();
    let mut at = 0;
    while at < haystack.len() {
        if haystack[at..].starts_with(needle) {
            out.extend_from_slice(with);
            at += needle.len();
        } else {
            out.push(haystack[at]);
            at += 1;
        }
    }
    out
}

pub(crate) fn run(ctx: &mut Ctx, op: &Json) -> Json {
    let name = database_name(ctx);
    let mut db = Wpdb::new();
    let mut rows = Vec::new();
    for step in op["steps"].as_array().map_or(&[][..], Vec::as_slice) {
        let a = |i: usize| step.get(i).cloned().unwrap_or(Json::Null);
        let n = |i: usize| a(i).as_u64().unwrap_or(0) as usize;
        let s = |i: usize| bytes(&a(i)).unwrap_or_default();
        let r: Result<Json, String> = match a(0).as_str().unwrap_or("") {
            "query" => db.query(ctx, bytes(&a(1))).map(|v| plain(&v)),
            "insert" => db
                .insert(ctx, &s(1), &decode(&a(2)), &decode(&a(3)))
                .map(|v| plain(&v)),
            "replace" => db
                .replace(ctx, &s(1), &decode(&a(2)), &decode(&a(3)))
                .map(|v| plain(&v)),
            "update" => db
                .update(
                    ctx,
                    &s(1),
                    &decode(&a(2)),
                    &decode(&a(3)),
                    &decode(&a(4)),
                    &decode(&a(5)),
                )
                .map(|v| plain(&v)),
            "delete" => db
                .delete(ctx, &s(1), &decode(&a(2)), &decode(&a(3)))
                .map(|v| plain(&v)),
            "get_var" => db.get_var(ctx, bytes(&a(1)), n(2), n(3)).map(|v| plain(&v)),
            "get_row" => {
                let output = a(2).as_str().unwrap_or("OBJECT").to_string();
                db.get_row(ctx, bytes(&a(1)), &output, n(3))
                    .map(|v| plain(&v))
            }
            "get_col" => db.get_col(ctx, bytes(&a(1)), n(2)).map(|v| plain(&v)),
            "get_results" => {
                let output = a(2).as_str().unwrap_or("OBJECT").to_string();
                db.get_results(ctx, bytes(&a(1)), &output)
                    .map(|v| plain(&v))
            }
            "table_charset" => db.get_table_charset(ctx, &s(1)).map(charset),
            "col_charset" => db.get_col_charset(ctx, &s(1), &s(2)).map(charset),
            "col_length" => db.get_col_length(ctx, &s(1), &s(2)).map(|l| match l {
                ColLength::False => json!(false),
                ColLength::Error => json!(["error", "wpdb_get_table_charset_failure"]),
                ColLength::Length { byte, length } => {
                    json!({"type": if byte { "byte" } else { "char" }, "length": length})
                }
            }),
            "strip_col" => db
                .strip_invalid_text_for_column(ctx, &s(1), &s(2), decode(&a(3)))
                .map(|r| match r {
                    Ok(v) => plain(&v),
                    Err(code) => json!(["error", code]),
                }),
            other => Err(format!("unknown wpdb step {other}")),
        };
        match r {
            Ok(v) => {
                let query = db.last_query.clone().map_or(Value::Null, Value::String);
                let error = Value::String(replace(&db.last_error, &name, b"DB"));
                rows.push(json!([
                    v,
                    plain(&query),
                    plain(&error),
                    db.insert_id,
                    db.rows_affected,
                    db.num_rows
                ]));
            }
            Err(e) => return json!({"error": e}),
        }
    }
    Json::Array(rows)
}
