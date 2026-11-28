//! `general-template:deps` op: replays a WP_Scripts / WP_Styles program on
//! `wprs_scripts::deps::WpDeps` for comparison with the PHP classes. Test
//! tooling only.
use crate::Ctx;
use serde_json::{Map, Value as Json, json};
use wprs_php::Value;
use wprs_scripts::deps::{DepsKind, Group, WpDeps};

fn value(json: &Json) -> Value {
    Value::from_json(json.clone())
}

fn text(bytes: impl AsRef<[u8]>) -> Json {
    json!(String::from_utf8_lossy(bytes.as_ref()))
}

fn handles(json: &Json) -> Vec<String> {
    match json {
        Json::Array(list) => list
            .iter()
            .map(|h| h.as_str().unwrap_or("").to_string())
            .collect(),
        Json::String(s) => vec![s.clone()],
        _ => Vec::new(),
    }
}

fn group(json: &Json) -> Group {
    match json.as_i64() {
        Some(n) => Group::Int(n),
        None => Group::False,
    }
}

fn list(items: &[String]) -> Json {
    json!(items)
}

pub(crate) fn run(ctx: &mut Ctx, op: &Json) -> Json {
    let kind = if op["kind"].as_str() == Some("styles") {
        DepsKind::Styles
    } else {
        DepsKind::Scripts
    };
    let mut d = WpDeps::new(kind);
    let s = |v: &str| Value::String(v.as_bytes().to_vec());
    d.base_url = s("http://base.test");
    d.content_url = s("http://base.test/wp-content");
    d.default_version = s("7.1.4");
    let dirs: &[&str] = match kind {
        DepsKind::Scripts => &["/wp-admin/js/", "/wp-includes/js/"],
        DepsKind::Styles => &["/wp-admin/", "/wp-includes/css/"],
    };
    d.default_dirs = Value::from_json(json!(dirs));
    let mut rows = Vec::new();
    for step in op["steps"].as_array().map_or(&[][..], Vec::as_slice) {
        let a = |i: usize| step.get(i).cloned().unwrap_or(Json::Null);
        let name = a(0);
        let h = a(1).as_str().unwrap_or("").to_string();
        let result: Result<Json, String> = (|| {
            Ok(match name.as_str().unwrap_or("") {
                "add" => json!(d.add(&h, value(&a(2)), value(&a(3)), value(&a(4)), value(&a(5)))),
                "enqueue" => {
                    d.enqueue(&handles(&a(1)));
                    Json::Null
                }
                "dequeue" => {
                    d.dequeue(&handles(&a(1)));
                    Json::Null
                }
                "remove" => {
                    d.remove(&handles(&a(1)));
                    Json::Null
                }
                "add_data" => json!(d.add_data(&h, &value(&a(2)), value(&a(3)))),
                "get_data" => crate::theme_api_check::json_of_value(
                    &d.get_data(&h, a(2).as_str().unwrap_or("")),
                ),
                "localize" => json!(d.localize(&h, a(2).as_str().unwrap_or(""), value(&a(3)))),
                "add_inline_script" => {
                    json!(d.add_inline_script(&h, value(&a(2)), a(3).as_str().unwrap_or("after")))
                }
                "add_inline_style" => json!(d.add_inline_style(&h, value(&a(2)))),
                "set_translations" => json!(d.set_translations(&h, value(&a(2)), s(""))),
                "query" => json!(d.query(&h, a(2).as_str().unwrap_or(""))),
                "do_items" => {
                    let which = match a(1) {
                        Json::Bool(false) => None,
                        other => Some(handles(&other)),
                    };
                    list(
                        &d.do_items(ctx, which, group(&a(2)))
                            .map_err(|e| e.to_string())?,
                    )
                }
                "do_head_items" => list(&d.do_group_items(ctx, 0).map_err(|e| e.to_string())?),
                "do_footer_items" => list(&d.do_group_items(ctx, 1).map_err(|e| e.to_string())?),
                "print_extra_script" => {
                    match d
                        .print_extra_script(ctx, &h, a(2).as_bool().unwrap_or(true))
                        .map_err(|e| e.to_string())?
                    {
                        Some(v) => crate::theme_api_check::json_of_value(&v),
                        None => Json::Null,
                    }
                }
                "get_inline_script_data" => {
                    text(d.get_inline_script_data(&h, a(2).as_str().unwrap_or("after")))
                }
                "get_inline_script_tag" => text(
                    d.get_inline_script_tag(ctx, &h, a(2).as_str().unwrap_or("after"))
                        .map_err(|e| e.to_string())?,
                ),
                "print_inline_style" => crate::theme_api_check::json_of_value(
                    &d.print_inline_style(ctx, &h, a(2).as_bool().unwrap_or(true))
                        .map_err(|e| e.to_string())?,
                ),
                "get_etag" => json!(d.get_etag(&handles(&a(1)), "7.1.4")),
                "all_deps" => json!(
                    d.all_deps(
                        ctx,
                        &handles(&a(1)),
                        a(2).as_bool().unwrap_or(false),
                        group(&a(3))
                    )
                    .map_err(|e| e.to_string())?
                ),
                "print_concat" => {
                    let printed = match kind {
                        DepsKind::Scripts => d.print_concat_scripts(ctx),
                        DepsKind::Styles => d.print_concat_styles(ctx),
                    }
                    .map_err(|e| e.to_string())?;
                    d.out.extend(printed);
                    Json::Null
                }
                "reset" => {
                    d.reset();
                    Json::Null
                }
                "set" => {
                    match h.as_str() {
                        "do_concat" => d.do_concat = a(2).as_bool().unwrap_or(false),
                        "text_direction" => {
                            d.text_direction = a(2).as_str().unwrap_or("ltr").into()
                        }
                        other => return Err(format!("unknown property {other}")),
                    }
                    Json::Null
                }
                other => return Err(format!("unknown deps step {other}")),
            })
        })();
        let echoed = std::mem::take(&mut d.out);
        match result {
            Ok(v) => rows.push(json!([v, text(echoed)])),
            Err(e) => return json!({"error": e}),
        }
    }
    let mut groups = Map::new();
    for (h, g) in &d.groups {
        groups.insert(h.clone(), json!(g));
    }
    let mut args = Map::new();
    for (h, v) in &d.args {
        args.insert(h.clone(), crate::theme_api_check::json_of_value(v));
    }
    let mut state = json!({
        "queue": d.queue,
        "to_do": d.to_do,
        "done": d.done,
        "groups": if groups.is_empty() { json!([]) } else { Json::Object(groups) },
        "args": if args.is_empty() { json!([]) } else { Json::Object(args) },
        "concat": d.concat,
        "concat_version": d.concat_version,
        "print_code": text(&d.print_code),
        "print_html": text(&d.print_html),
    });
    if kind == DepsKind::Scripts {
        state["in_footer"] = json!(d.in_footer);
        state["ext_handles"] = json!(d.ext_handles);
        state["ext_version"] = json!(d.ext_version);
    }
    json!({"rows": rows, "state": state})
}

/// `general-template:modules` op: a WP_Script_Modules program.
pub(crate) fn run_modules(ctx: &mut Ctx, op: &Json) -> Json {
    use std::sync::Arc;
    use wprs_hooks::{Callback, HookContext};
    use wprs_scripts::module_registry::WpScriptModules;
    let mut m = WpScriptModules::new();
    let mut classic: Option<WpDeps> = None;
    let mut data_hooks: Vec<String> = Vec::new();
    let mut rows = Vec::new();
    for step in op["steps"].as_array().map_or(&[][..], Vec::as_slice) {
        let a = |i: usize| step.get(i).cloned().unwrap_or(Json::Null);
        let id = a(1).as_str().unwrap_or("").to_string();
        let result: Result<Json, String> = (|| {
            Ok(match a(0).as_str().unwrap_or("") {
                "register" => {
                    m.register(
                        &id,
                        a(2).as_str().unwrap_or(""),
                        &value(&a(3)),
                        value(&a(4)),
                        &value(&a(5)),
                    );
                    Json::Null
                }
                "enqueue" => {
                    m.enqueue(
                        &id,
                        a(2).as_str().unwrap_or(""),
                        &value(&a(3)),
                        value(&a(4)),
                        &value(&a(5)),
                    );
                    Json::Null
                }
                "dequeue" => {
                    m.dequeue(&id);
                    Json::Null
                }
                "deregister" => {
                    m.deregister(&id);
                    Json::Null
                }
                "set_fetchpriority" => json!(m.set_fetchpriority(&id, a(2).as_str().unwrap_or(""))),
                "set_in_footer" => json!(m.set_in_footer(&id, a(2).as_bool().unwrap_or(false))),
                "set_translations" => {
                    json!(m.set_translations(&id, a(2).as_str().unwrap_or("default"), ""))
                }
                "get_queue" => json!(m.get_queue()),
                "get_registered" => match m.get_registered(&id) {
                    Some(array) => crate::theme_api_check::json_of_value(&Value::Array(array)),
                    None => Json::Null,
                },
                "data" => {
                    let hook = format!("script_module_data_{id}");
                    let data = value(&a(2));
                    ctx.hooks().remove(&hook, "modules-test", 10);
                    let function: crate::theme_api_check::FilterFn =
                        Arc::new(move |_, _| data.clone());
                    ctx.hooks().add(
                        &hook,
                        "modules-test",
                        10,
                        Callback {
                            accepted_args: 1,
                            function,
                        },
                    );
                    data_hooks.push(hook);
                    Json::Null
                }
                "classic" => {
                    let scripts = classic.get_or_insert_with(|| WpDeps::new(DepsKind::Scripts));
                    scripts.add(
                        &id,
                        Value::String(b"/x.js".to_vec()),
                        value(&a(2)),
                        Value::Bool(false),
                        Value::Null,
                    );
                    scripts.add_data(
                        &id,
                        &Value::String(b"module_dependencies".to_vec()),
                        value(&a(3)),
                    );
                    if a(4).as_bool().unwrap_or(false) {
                        scripts.enqueue(std::slice::from_ref(&id));
                    }
                    Json::Null
                }
                "print" => {
                    let v = "7.1.4";
                    let e = |e: wprs_scripts::module_registry::ModulesError| e.to_string();
                    match id.as_str() {
                        "import_map" => m.print_import_map(ctx, classic.as_ref(), v).map_err(e)?,
                        "head" => m.print_head_enqueued_script_modules(ctx, v).map_err(e)?,
                        "enqueued" => m.print_enqueued_script_modules(ctx, v).map_err(e)?,
                        "preloads" => m.print_script_module_preloads(ctx, v).map_err(e)?,
                        "data" => m
                            .print_script_module_data(ctx, classic.as_ref(), v)
                            .map_err(e)?,
                        "a11y" => m.print_a11y_script_module_html(),
                        _ => m.print_script_module_translations(),
                    }
                    Json::Null
                }
                other => return Err(format!("unknown modules step {other}")),
            })
        })();
        let echoed = std::mem::take(&mut m.out);
        match result {
            Ok(v) => rows.push(json!([v, text(echoed)])),
            Err(e) => {
                for hook in &data_hooks {
                    ctx.hooks().remove(hook, "modules-test", 10);
                }
                return json!({"error": e});
            }
        }
    }
    for hook in &data_hooks {
        ctx.hooks().remove(hook, "modules-test", 10);
    }
    json!({"rows": rows})
}
