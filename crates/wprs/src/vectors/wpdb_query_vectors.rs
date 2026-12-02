//! Vector replayer for `wpdb` query, schema, CRUD and lifecycle methods.

use serde_json::{Value as Json, json};
use std::collections::BTreeMap;
use std::sync::Arc;
use wprs_hooks::{Callback, HookContext, Hooks};
use wprs_model::{
    wpdb_api::{ColInfo, ColMeta, FieldLengthKind, Wpdb},
    wpdb_query::{
        CharsetResult, ColInfoValue, ColLengthResult, ExecOutcome, QueryResult, WpdbTransport,
    },
};
use wprs_php::{Key, PhpArray, Value};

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

#[derive(Default)]
struct MockTransport {
    columns: BTreeMap<String, Vec<ColMeta>>,
    recorded_sql: Vec<Vec<u8>>,
    next_outcome: ExecOutcome,
    select_ok: bool,
    ping_ok: bool,
    connect_ok: bool,
    close_ok: bool,
    set_charset_ok: bool,
    session_modes: Option<Vec<String>>,
    recorded_modes: Vec<String>,
}

impl WpdbTransport for MockTransport {
    fn execute_sql(&mut self, sql: &[u8]) -> ExecOutcome {
        self.recorded_sql.push(sql.to_vec());
        self.next_outcome.clone()
    }
    fn show_full_columns(&mut self, table: &str) -> Option<Vec<ColMeta>> {
        self.columns.get(&table.to_ascii_lowercase()).cloned()
    }
    fn select_db(&mut self, _db: &[u8]) -> bool {
        self.select_ok
    }
    fn ping(&mut self) -> bool {
        self.ping_ok
    }
    fn connect(&mut self, _host: &[u8], _user: &[u8], _password: &[u8]) -> bool {
        self.connect_ok
    }
    fn close_conn(&mut self) -> bool {
        self.close_ok
    }
    fn set_charset_conn(&mut self, _charset: &[u8], _collate: Option<&[u8]>) -> bool {
        self.set_charset_ok
    }
    fn get_session_sql_modes(&mut self) -> Option<Vec<String>> {
        self.session_modes.clone()
    }
    fn set_session_sql_mode(&mut self, modes: &str) {
        self.recorded_modes.push(modes.to_string());
    }
}

fn hex_bytes(v: &Json) -> Result<Vec<u8>, String> {
    let s = v.as_str().ok_or("expected hex")?;
    if !s.len().is_multiple_of(2) {
        return Err("odd hex".into());
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).map_err(|e| e.to_string()))
        .collect()
}

fn hex_out(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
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
                    let pair = entry.as_array().ok_or("assoc pair")?;
                    let key = match &pair[0] {
                        Json::Number(n) => Key::Int(n.as_i64().ok_or("int key")?),
                        Json::String(s) => Key::from_bytes(s.as_bytes().to_vec()),
                        Json::Object(km) if km.contains_key("__hex") => {
                            Key::from_bytes(hex_bytes(&km["__hex"])?)
                        }
                        _ => return Err("bad key".into()),
                    };
                    out.insert(key, value_in(&pair[1])?);
                }
                return Ok(Value::Array(out));
            }
            let mut out = PhpArray::new();
            for (k, v) in map {
                out.insert(Key::from_bytes(k.as_bytes().to_vec()), value_in(v)?);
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

fn parse_schema(input: &Json, transport: &mut MockTransport) -> Result<(), String> {
    if let Some(schema) = input.get("schema").and_then(Json::as_object) {
        for (tbl, cols_json) in schema {
            if let Some(cols_arr) = cols_json.as_array() {
                let mut cols = Vec::new();
                for c in cols_arr {
                    let field = c
                        .get("Field")
                        .and_then(Json::as_str)
                        .unwrap_or("")
                        .to_string();
                    let col_type = c
                        .get("Type")
                        .and_then(Json::as_str)
                        .unwrap_or("")
                        .to_string();
                    let collation = c
                        .get("Collation")
                        .and_then(Json::as_str)
                        .map(|s| s.to_string());
                    cols.push(ColMeta {
                        field,
                        col_type,
                        collation,
                    });
                }
                transport.columns.insert(tbl.to_ascii_lowercase(), cols);
            }
        }
    }
    Ok(())
}

type Row = Vec<(String, Option<Vec<u8>>)>;

fn parse_rows(v: &Json) -> Result<Vec<Row>, String> {
    let mut rows = Vec::new();
    if let Some(arr) = v.as_array() {
        for r in arr {
            let mut row = Vec::new();
            if let Some(pairs) = r.as_array() {
                for p in pairs {
                    let pair = p.as_array().ok_or("row pair")?;
                    let col = pair[0].as_str().ok_or("col name")?.to_string();
                    let val = if pair[1].is_null() {
                        None
                    } else {
                        Some(hex_bytes(&pair[1])?)
                    };
                    row.push((col, val));
                }
            }
            rows.push(row);
        }
    }
    Ok(rows)
}

fn parse_col_infos(v: &Json) -> Vec<ColInfo> {
    let mut out = Vec::new();
    if let Some(arr) = v.as_array() {
        for c in arr {
            out.push(ColInfo {
                name: c
                    .get("name")
                    .and_then(Json::as_str)
                    .unwrap_or("")
                    .to_string(),
                table: c
                    .get("table")
                    .and_then(Json::as_str)
                    .unwrap_or("")
                    .to_string(),
                def: c
                    .get("def")
                    .and_then(Json::as_str)
                    .unwrap_or("")
                    .to_string(),
                max_length: c.get("max_length").and_then(Json::as_i64).unwrap_or(0),
                not_null: c.get("not_null").and_then(Json::as_i64).unwrap_or(0),
                primary_key: c.get("primary_key").and_then(Json::as_i64).unwrap_or(0),
                multiple_key: c.get("multiple_key").and_then(Json::as_i64).unwrap_or(0),
                unique_key: c.get("unique_key").and_then(Json::as_i64).unwrap_or(0),
                numeric: c.get("numeric").and_then(Json::as_i64).unwrap_or(0),
                blob: c.get("blob").and_then(Json::as_i64).unwrap_or(0),
                col_type: c
                    .get("type")
                    .and_then(Json::as_str)
                    .unwrap_or("")
                    .to_string(),
                unsigned: c.get("unsigned").and_then(Json::as_i64).unwrap_or(0),
                zerofill: c.get("zerofill").and_then(Json::as_i64).unwrap_or(0),
            });
        }
    }
    out
}

fn charset_json(res: CharsetResult) -> Json {
    match res {
        CharsetResult::Charset(cs) => json!({"charset": hex_out(&cs)}),
        CharsetResult::NoCharset => json!({"charset": false}),
        CharsetResult::Error(e) => json!({"error": {"code": e.code, "message": e.message}}),
    }
}

fn col_length_json(res: ColLengthResult) -> Json {
    match res {
        ColLengthResult::Length(l) => json!({
            "type": match l.kind {
                FieldLengthKind::Byte => "byte",
                FieldLengthKind::Char => "char",
            },
            "length": l.length,
        }),
        ColLengthResult::NoLength => json!(false),
        ColLengthResult::Error(e) => json!({"error": {"code": e.code, "message": e.message}}),
    }
}

fn query_result_json(res: QueryResult) -> Json {
    match res {
        QueryResult::Bool(b) => json!(b),
        QueryResult::Count(c) => json!(c),
    }
}

fn replace_ph(bytes: &[u8], ph: &[u8]) -> Vec<u8> {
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

pub fn replay(function: &str, input: &Json) -> Result<Json, String> {
    let mut ctx = Ctx::new();
    let mut transport = MockTransport::default();
    parse_schema(input, &mut transport)?;
    let mut db = Wpdb {
        is_mysql: Some(
            input
                .get("is_mysql")
                .and_then(Json::as_bool)
                .unwrap_or(true),
        ),
        ready: input.get("ready").and_then(Json::as_bool).unwrap_or(true),
        connected: input
            .get("connected")
            .and_then(Json::as_bool)
            .unwrap_or(true),
        suppress_errors: input
            .get("suppress_errors")
            .and_then(Json::as_bool)
            .unwrap_or(true),
        ..Default::default()
    };
    if let Some(cs) = input.get("charset")
        && !cs.is_null()
    {
        db.charset = Some(hex_bytes(cs)?);
    }
    if let Some(co) = input.get("collate")
        && !co.is_null()
    {
        db.collate = Some(hex_bytes(co)?);
    }
    if let Some(si) = input.get("server_info")
        && !si.is_null()
    {
        db.server_info = hex_bytes(si)?;
    }
    if let Some(obj) = input.get("field_types").and_then(Json::as_object) {
        for (k, v) in obj {
            db.field_types.insert(k.as_bytes().to_vec(), hex_bytes(v)?);
        }
    }

    match function {
        "wpdb::get_table_charset" => {
            if let Some(pre) = input.get("pre_filter")
                && !pre.is_null()
            {
                let v = value_in(pre)?;
                ctx.hooks().add(
                    "pre_get_table_charset",
                    "test_pre",
                    10,
                    Callback {
                        function: Arc::new(move |_, _| v.clone()),
                        accepted_args: 2,
                    },
                );
            }
            let table = input.get("table").and_then(Json::as_str).unwrap_or("");
            Ok(charset_json(db.get_table_charset(
                &mut ctx,
                &mut transport,
                table,
            )))
        }
        "wpdb::get_col_charset" => {
            if let Some(pre) = input.get("pre_filter")
                && !pre.is_null()
            {
                let v = value_in(pre)?;
                ctx.hooks().add(
                    "pre_get_col_charset",
                    "test_pre",
                    10,
                    Callback {
                        function: Arc::new(move |_, _| v.clone()),
                        accepted_args: 3,
                    },
                );
            }
            let table = input.get("table").and_then(Json::as_str).unwrap_or("");
            let col = input.get("column").and_then(Json::as_str).unwrap_or("");
            Ok(charset_json(db.get_col_charset(
                &mut ctx,
                &mut transport,
                table,
                col,
            )))
        }
        "wpdb::get_col_length" => {
            let table = input.get("table").and_then(Json::as_str).unwrap_or("");
            let col = input.get("column").and_then(Json::as_str).unwrap_or("");
            Ok(col_length_json(db.get_col_length(
                &mut ctx,
                &mut transport,
                table,
                col,
            )))
        }
        "wpdb::process_field_charsets" => {
            let table = input.get("table").and_then(Json::as_str).unwrap_or("");
            let data = match value_in(input.get("data").ok_or("missing data")?)? {
                Value::Array(a) => a,
                _ => return Err("data must be array".into()),
            };
            let fmt = value_in(input.get("format").unwrap_or(&Json::Null))?;
            let formatted = db.process_field_formats(&data, &fmt);
            Ok(
                match db.process_field_charsets(&mut ctx, &mut transport, &formatted, table) {
                    Some(arr) => value_out(&Value::Array(arr)),
                    None => json!(false),
                },
            )
        }
        "wpdb::process_field_lengths" => {
            let table = input.get("table").and_then(Json::as_str).unwrap_or("");
            let data = match value_in(input.get("data").ok_or("missing data")?)? {
                Value::Array(a) => a,
                _ => return Err("data must be array".into()),
            };
            let fmt = value_in(input.get("format").unwrap_or(&Json::Null))?;
            let formatted = db.process_field_formats(&data, &fmt);
            let Some(with_cs) =
                db.process_field_charsets(&mut ctx, &mut transport, &formatted, table)
            else {
                return Ok(json!(false));
            };
            Ok(
                match db.process_field_lengths(&mut ctx, &mut transport, &with_cs, table) {
                    Some(arr) => value_out(&Value::Array(arr)),
                    None => json!(false),
                },
            )
        }
        "wpdb::process_fields" => {
            let table = input.get("table").and_then(Json::as_str).unwrap_or("");
            let data = match value_in(input.get("data").ok_or("missing data")?)? {
                Value::Array(a) => a,
                _ => return Err("data must be array".into()),
            };
            let fmt = value_in(input.get("format").unwrap_or(&Json::Null))?;
            Ok(
                match db.process_fields(&mut ctx, &mut transport, table, &data, &fmt) {
                    Some(fields) => {
                        let items: Vec<Json> = fields
                            .into_iter()
                            .map(|(k, f)| {
                                json!([
                                    k,
                                    value_out(&f.value),
                                    hex_out(&f.format),
                                    f.charset.as_deref().map(hex_out),
                                ])
                            })
                            .collect();
                        json!({"ok": items, "last_error": hex_out(&db.last_error)})
                    }
                    None => json!({"ok": false, "last_error": hex_out(&db.last_error)}),
                },
            )
        }
        "wpdb::check_safe_collation" => {
            let query = hex_bytes(input.get("query").ok_or("missing query")?)?;
            Ok(json!(db.check_safe_collation(
                &mut ctx,
                &mut transport,
                &query
            )))
        }
        "wpdb::strip_invalid_text_from_query" => {
            let query = hex_bytes(input.get("query").ok_or("missing query")?)?;
            Ok(
                match db.strip_invalid_text_from_query(&mut ctx, &mut transport, &query) {
                    Ok(out) => json!({"ok": hex_out(&out)}),
                    Err(e) => json!({"error": {"code": e.code, "message": e.message}}),
                },
            )
        }
        "wpdb::strip_invalid_text_for_column" => {
            let table = input.get("table").and_then(Json::as_str).unwrap_or("");
            let col = input.get("column").and_then(Json::as_str).unwrap_or("");
            let val = value_in(input.get("value").ok_or("missing value")?)?;
            Ok(
                match db.strip_invalid_text_for_column(&mut ctx, &mut transport, table, col, val) {
                    Ok(v) => json!({"ok": value_out(&v)}),
                    Err(e) => json!({"error": {"code": e.code, "message": e.message}}),
                },
            )
        }
        "wpdb::get_var" => {
            if let Some(r) = input.get("rows") {
                db.last_rows = parse_rows(r)?;
                transport.next_outcome.rows = db.last_rows.clone();
            }
            let q = match input.get("query") {
                Some(v) if !v.is_null() => Some(hex_bytes(v)?),
                _ => None,
            };
            let x = input.get("x").and_then(Json::as_u64).unwrap_or(0) as usize;
            let y = input.get("y").and_then(Json::as_u64).unwrap_or(0) as usize;
            let res = db.get_var(&mut ctx, &mut transport, q.as_deref(), x, y);
            Ok(json!(res.as_deref().map(hex_out)))
        }
        "wpdb::get_row" => {
            if let Some(r) = input.get("rows") {
                transport.next_outcome.rows = parse_rows(r)?;
            }
            let q = match input.get("query") {
                Some(v) if !v.is_null() => Some(hex_bytes(v)?),
                _ => None,
            };
            let output = input
                .get("output")
                .and_then(Json::as_str)
                .unwrap_or("OBJECT");
            let y = input.get("y").and_then(Json::as_u64).unwrap_or(0) as usize;
            let res = db.get_row(&mut ctx, &mut transport, q.as_deref(), output, y);
            Ok(match res {
                Some(v) => value_out(&v),
                None => Json::Null,
            })
        }
        "wpdb::get_col" => {
            if let Some(r) = input.get("rows") {
                db.last_rows = parse_rows(r)?;
                transport.next_outcome.rows = db.last_rows.clone();
            }
            let q = match input.get("query") {
                Some(v) if !v.is_null() => Some(hex_bytes(v)?),
                _ => None,
            };
            let x = input.get("x").and_then(Json::as_u64).unwrap_or(0) as usize;
            let res = db.get_col(&mut ctx, &mut transport, q.as_deref(), x);
            Ok(Json::Array(
                res.into_iter()
                    .map(|v| match v {
                        Some(b) => json!(hex_out(&b)),
                        None => Json::Null,
                    })
                    .collect(),
            ))
        }
        "wpdb::get_results" => {
            if let Some(r) = input.get("rows") {
                transport.next_outcome.rows = parse_rows(r)?;
            }
            let q = match input.get("query") {
                Some(v) if !v.is_null() => Some(hex_bytes(v)?),
                _ => None,
            };
            let output = input
                .get("output")
                .and_then(Json::as_str)
                .unwrap_or("OBJECT");
            let res = db.get_results(&mut ctx, &mut transport, q.as_deref(), output);
            Ok(match res {
                Some(v) => value_out(&v),
                None => Json::Null,
            })
        }
        "wpdb::insert"
        | "wpdb::replace"
        | "wpdb::_insert_replace_helper"
        | "wpdb::update"
        | "wpdb::delete" => {
            transport.next_outcome.affected_rows =
                input.get("affected").and_then(Json::as_i64).unwrap_or(1);
            transport.next_outcome.insert_id = input
                .get("ret_insert_id")
                .and_then(Json::as_i64)
                .unwrap_or(0);
            let table = input.get("table").and_then(Json::as_str).unwrap_or("");
            let res = match function {
                "wpdb::insert" => {
                    let data = value_in(input.get("data").unwrap_or(&Json::Null))?;
                    let fmt = value_in(input.get("format").unwrap_or(&Json::Null))?;
                    db.insert(&mut ctx, &mut transport, table, &data, &fmt)
                }
                "wpdb::replace" => {
                    let data = value_in(input.get("data").unwrap_or(&Json::Null))?;
                    let fmt = value_in(input.get("format").unwrap_or(&Json::Null))?;
                    db.replace(&mut ctx, &mut transport, table, &data, &fmt)
                }
                "wpdb::_insert_replace_helper" => {
                    let data = value_in(input.get("data").unwrap_or(&Json::Null))?;
                    let fmt = value_in(input.get("format").unwrap_or(&Json::Null))?;
                    let kind = input.get("type").and_then(Json::as_str).unwrap_or("INSERT");
                    db.insert_replace_helper(&mut ctx, &mut transport, table, &data, &fmt, kind)
                }
                "wpdb::update" => {
                    let data = value_in(input.get("data").unwrap_or(&Json::Null))?;
                    let wh = value_in(input.get("where").unwrap_or(&Json::Null))?;
                    let fmt = value_in(input.get("format").unwrap_or(&Json::Null))?;
                    let wfmt = value_in(input.get("where_format").unwrap_or(&Json::Null))?;
                    db.update(&mut ctx, &mut transport, table, &data, &wh, &fmt, &wfmt)
                }
                "wpdb::delete" => {
                    let wh = value_in(input.get("where").unwrap_or(&Json::Null))?;
                    let wfmt = value_in(input.get("where_format").unwrap_or(&Json::Null))?;
                    db.delete(&mut ctx, &mut transport, table, &wh, &wfmt)
                }
                _ => unreachable!(),
            };
            let ph = db.placeholder_escape(&mut ctx);
            let sql = transport
                .recorded_sql
                .last()
                .map(|s| hex_out(&replace_ph(s, &ph)));
            Ok(json!({
                "result": query_result_json(res),
                "sql": sql,
                "insert_id": db.insert_id,
                "last_error": hex_out(&db.last_error),
            }))
        }
        "wpdb::query" => {
            if let Some(replacement) = input.get("query_filter")
                && !replacement.is_null()
            {
                let rep = hex_bytes(replacement)?;
                ctx.hooks().add(
                    "query",
                    "test_q_filter",
                    10,
                    Callback {
                        function: Arc::new(move |_, _| Value::String(rep.clone())),
                        accepted_args: 1,
                    },
                );
            }
            if let Some(r) = input.get("rows") {
                transport.next_outcome.rows = parse_rows(r)?;
            }
            transport.next_outcome.affected_rows =
                input.get("affected").and_then(Json::as_i64).unwrap_or(0);
            transport.next_outcome.insert_id = input
                .get("ret_insert_id")
                .and_then(Json::as_i64)
                .unwrap_or(0);
            transport.next_outcome.ddl_ok =
                input.get("ddl_ok").and_then(Json::as_bool).unwrap_or(true);
            if let Some(err) = input.get("exec_error")
                && !err.is_null()
            {
                transport.next_outcome.error = Some(hex_bytes(err)?);
            }
            let q = hex_bytes(input.get("query").ok_or("missing query")?)?;
            let res = db.query(&mut ctx, &mut transport, &q);
            Ok(json!({
                "result": query_result_json(res),
                "num_rows": db.num_rows,
                "rows_affected": db.rows_affected,
                "insert_id": db.insert_id,
                "num_queries": db.num_queries,
                "last_error": hex_out(&db.last_error),
            }))
        }
        "wpdb::_do_query" => {
            let q = hex_bytes(input.get("query").ok_or("missing query")?)?;
            let save = input
                .get("savequeries")
                .and_then(Json::as_bool)
                .unwrap_or(false);
            let _ = db.do_query(&mut ctx, &mut transport, &q, save);
            Ok(json!({
                "num_queries": db.num_queries,
                "logged_count": db.queries.len(),
                "executed": !transport.recorded_sql.is_empty(),
            }))
        }
        "wpdb::set_sql_mode" => {
            if let Some(extra) = input.get("add_incompatible").and_then(Json::as_str) {
                let extra_bytes = extra.as_bytes().to_vec();
                ctx.hooks().add(
                    "incompatible_sql_modes",
                    "test_incompat",
                    10,
                    Callback {
                        function: Arc::new(move |_, args| {
                            let mut arr = match args.first() {
                                Some(Value::Array(a)) => a.clone(),
                                _ => PhpArray::new(),
                            };
                            let next = arr.iter().count() as i64;
                            arr.insert(Key::Int(next), Value::String(extra_bytes.clone()));
                            Value::Array(arr)
                        }),
                        accepted_args: 1,
                    },
                );
            }
            let modes: Vec<String> = input
                .get("modes")
                .and_then(Json::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Json::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            let _ = db.set_sql_mode(&mut ctx, &mut transport, modes);
            let mut result_modes: Vec<String> = transport
                .recorded_modes
                .last()
                .map(|s| {
                    s.split(',')
                        .filter(|p| !p.is_empty())
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            result_modes.sort();
            Ok(json!(result_modes))
        }
        "wpdb::set_charset" => {
            transport.set_charset_ok = true;
            let cs = match input.get("arg_charset") {
                Some(v) if !v.is_null() => Some(hex_bytes(v)?),
                _ => None,
            };
            let co = match input.get("arg_collate") {
                Some(v) if !v.is_null() => Some(hex_bytes(v)?),
                _ => None,
            };
            let sql = db.set_charset(&mut ctx, &mut transport, cs.as_deref(), co.as_deref());
            let effective_cs = if sql.is_some() {
                cs.or_else(|| db.charset.clone()).unwrap_or_default()
            } else {
                b"utf8mb4".to_vec()
            };
            let effective_co = if sql.is_some() {
                let raw_co = co.or_else(|| db.collate.clone()).unwrap_or_default();
                if !raw_co.is_empty() && raw_co != b"0" {
                    raw_co
                } else {
                    match effective_cs.as_slice() {
                        b"latin1" => b"latin1_swedish_ci".to_vec(),
                        b"ascii" => b"ascii_general_ci".to_vec(),
                        b"utf8mb4" => b"utf8mb4_0900_ai_ci".to_vec(),
                        _ => raw_co,
                    }
                }
            } else {
                b"utf8mb4_0900_ai_ci".to_vec()
            };
            Ok(json!({
                "applied": sql.is_some(),
                "charset": hex_out(&effective_cs),
                "collate": hex_out(&effective_co),
            }))
        }
        "wpdb::select" => {
            transport.select_ok = input.get("ok").and_then(Json::as_bool).unwrap_or(false);
            db.dbuser = hex_bytes(input.get("dbuser").ok_or("missing dbuser")?)?;
            db.show_errors = false;
            if input.get("after_template_redirect").and_then(Json::as_bool) == Some(true) {
                wprs_hooks::do_action(&mut ctx, "template_redirect", &[]);
            }
            let dbname = hex_bytes(input.get("dbname").ok_or("missing dbname")?)?;
            db.select(&mut ctx, &mut transport, &dbname);
            let err = db
                .error
                .as_ref()
                .map(|e| json!({"code": e.code, "message": hex_out(e.message.as_bytes())}));
            Ok(json!({"ready": db.ready, "error": err}))
        }
        "wpdb::close" => {
            transport.close_ok = true;
            let first = db.close(&mut transport);
            let second = db.close(&mut transport);
            Ok(json!({
                "first": first,
                "second": second,
                "ready": db.ready,
                "has_connected": db.has_connected,
            }))
        }
        "wpdb::db_connect" => {
            transport.connect_ok = input.get("ok").and_then(Json::as_bool).unwrap_or(false);
            transport.select_ok = true;
            transport.set_charset_ok = true;
            db.dbuser = hex_bytes(input.get("dbuser").ok_or("dbuser")?)?;
            db.dbpassword = hex_bytes(input.get("dbpassword").ok_or("dbpassword")?)?;
            db.dbname = hex_bytes(input.get("dbname").ok_or("dbname")?)?;
            db.dbhost = hex_bytes(input.get("dbhost").ok_or("dbhost")?)?;
            db.show_errors = false;
            db.ready = false;
            let allow_bail = input
                .get("allow_bail")
                .and_then(Json::as_bool)
                .unwrap_or(true);
            let ret = db.db_connect(
                &mut ctx,
                &mut transport,
                allow_bail,
                Some(b"utf8mb4"),
                Some(b""),
            );
            let err = db
                .error
                .as_ref()
                .map(|e| json!({"code": e.code, "message": hex_out(e.message.as_bytes())}));
            Ok(json!({
                "return": ret,
                "is_mysql": db.is_mysql,
                "ready": db.ready,
                "error": err,
            }))
        }
        "wpdb::check_connection" => {
            transport.ping_ok = input
                .get("ping_ok")
                .and_then(Json::as_bool)
                .unwrap_or(false);
            transport.connect_ok = input
                .get("reconnect_ok")
                .and_then(Json::as_bool)
                .unwrap_or(false);
            transport.select_ok = true;
            transport.set_charset_ok = true;
            db.reconnect_retries = input.get("retries").and_then(Json::as_i64).unwrap_or(0);
            db.dbhost = hex_bytes(input.get("dbhost").ok_or("dbhost")?)?;
            db.show_errors = false;
            if input.get("after_template_redirect").and_then(Json::as_bool) == Some(true) {
                wprs_hooks::do_action(&mut ctx, "template_redirect", &[]);
            }
            let allow_bail = input
                .get("allow_bail")
                .and_then(Json::as_bool)
                .unwrap_or(false);
            let ret = db.check_connection(
                &mut ctx,
                &mut transport,
                allow_bail,
                Some(b"utf8mb4"),
                Some(b""),
            );
            Ok(json!({"return": ret, "ready": db.ready}))
        }
        "wpdb::__construct" => {
            transport.connect_ok = input.get("ok").and_then(Json::as_bool).unwrap_or(true);
            transport.select_ok = true;
            transport.set_charset_ok = true;
            let user = hex_bytes(input.get("dbuser").ok_or("dbuser")?)?;
            let pass = hex_bytes(input.get("dbpassword").ok_or("dbpassword")?)?;
            let name = hex_bytes(input.get("dbname").ok_or("dbname")?)?;
            let host = hex_bytes(input.get("dbhost").ok_or("dbhost")?)?;
            let dbg = input
                .get("wp_debug")
                .and_then(Json::as_bool)
                .unwrap_or(false);
            let disp = input
                .get("wp_debug_display")
                .and_then(Json::as_bool)
                .unwrap_or(false);
            let w = Wpdb::construct(
                &mut ctx,
                &mut transport,
                user,
                pass,
                name,
                host,
                dbg,
                disp,
                false,
                Some(b"utf8mb4"),
                Some(b""),
            );
            Ok(json!({
                "dbuser": hex_out(&w.dbuser),
                "dbname": hex_out(&w.dbname),
                "dbhost": hex_out(&w.dbhost),
                "ready": w.ready,
                "is_mysql": w.is_mysql,
                "show_errors": w.show_errors,
            }))
        }
        "wpdb::db_server_info" => {
            let info = db.db_server_info();
            let ver = db.db_version();
            Ok(json!({
                "non_empty": !info.is_empty(),
                "has_version": !ver.is_empty(),
            }))
        }
        "wpdb::load_col_info" => {
            db.pending_col_info = Some(parse_col_infos(input.get("cols").ok_or("cols")?));
            db.load_col_info();
            let names: Vec<String> = db
                .loaded_col_info
                .as_deref()
                .unwrap_or(&[])
                .iter()
                .map(|c| c.name.clone())
                .collect();
            Ok(json!({"count": names.len(), "names": names}))
        }
        "wpdb::get_col_info" => {
            db.pending_col_info = Some(parse_col_infos(input.get("cols").ok_or("cols")?));
            let info_type = input
                .get("info_type")
                .and_then(Json::as_str)
                .unwrap_or("name");
            let offset = input.get("offset").and_then(Json::as_i64).unwrap_or(-1);
            Ok(match db.get_col_info(info_type, offset) {
                ColInfoValue::Null => Json::Null,
                ColInfoValue::Single(v) => value_out(&v),
                ColInfoValue::All(items) => Json::Array(items.iter().map(value_out).collect()),
            })
        }
        other => Err(format!("unknown wpdb query vector {other}")),
    }
}
