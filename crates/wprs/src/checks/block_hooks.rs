//! Differential probes for `wp-includes/blocks.php` (12 hooks + 2 dynamic),
//! `wp-includes/class-wp-block.php` (6 hooks + dynamic), and
//! `wp-includes/block-template-utils.php` (7 hooks + dynamic).

use crate::Ctx;
use serde_json::{Value as Json, json};
use std::sync::{Arc, Mutex};
use wprs_blocks::render::RenderContext;
use wprs_php::{Key, PhpArray, Value};

fn hook_cb(
    f: impl Fn(&mut Ctx, &[Value]) -> Value + Send + Sync + 'static,
    accepted_args: i64,
) -> wprs_hooks::Callback<Ctx> {
    wprs_hooks::Callback {
        function: Arc::new(f),
        accepted_args,
    }
}

fn s(v: &Value) -> String {
    String::from_utf8_lossy(&v.to_string_bytes()).into_owned()
}

pub fn run(ctx: &mut Ctx, args: &[Json]) -> Result<Json, String> {
    let op = args
        .first()
        .and_then(|v| v.get("op"))
        .and_then(Json::as_str)
        .unwrap_or("");
    match op {
        "blocks_php_hooks" => blocks_php_hooks(ctx),
        "wp_block_hooks" => wp_block_hooks(ctx),
        "block_template_utils_hooks" => block_template_utils_hooks(ctx),
        other => Err(format!("unknown block_hooks op: {other}")),
    }
}

fn blocks_php_hooks(ctx: &mut Ctx) -> Result<Json, String> {
    // 1. block_parser_class
    let bp_seen: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let bp_c = Arc::clone(&bp_seen);
    ctx.hooks.add(
        "block_parser_class",
        "bh_bp",
        10,
        hook_cb(
            move |_, a| {
                let cls = s(a.first().unwrap_or(&Value::Null));
                bp_c.lock().unwrap().push(cls.clone());
                Value::String(cls.into_bytes())
            },
            1,
        ),
    );
    let parsed =
        wprs_blocks::parse_blocks(ctx, b"<!-- wp:paragraph --><p>Hi</p><!-- /wp:paragraph -->")
            .map_err(|e| e.to_string())?;
    ctx.hooks.remove("block_parser_class", "bh_bp", 10);

    // 2. block_type_metadata & block_type_metadata_settings
    let btm_seen: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let btm_c = Arc::clone(&btm_seen);
    ctx.hooks.add(
        "block_type_metadata",
        "bh_btm",
        10,
        hook_cb(
            move |_, a| {
                let mut m = match a.first().cloned() {
                    Some(Value::Array(m)) => m,
                    _ => PhpArray::new(),
                };
                btm_c.lock().unwrap().push(
                    m.get(&Key::from_bytes(b"name".to_vec()))
                        .map(s)
                        .unwrap_or_default(),
                );
                m.insert(
                    Key::from_bytes(b"title".to_vec()),
                    Value::String(b"Filtered Meta".to_vec()),
                );
                Value::Array(m)
            },
            1,
        ),
    );
    let btms_seen: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let btms_c = Arc::clone(&btms_seen);
    ctx.hooks.add(
        "block_type_metadata_settings",
        "bh_btms",
        10,
        hook_cb(
            move |_, a| {
                let mut st = match a.first().cloned() {
                    Some(Value::Array(m)) => m,
                    _ => PhpArray::new(),
                };
                if let Some(Value::Array(meta)) = a.get(1) {
                    btms_c.lock().unwrap().push(
                        meta.get(&Key::from_bytes(b"title".to_vec()))
                            .map(s)
                            .unwrap_or_default(),
                    );
                }
                st.insert(
                    Key::from_bytes(b"category".to_vec()),
                    Value::String(b"widgets".to_vec()),
                );
                Value::Array(st)
            },
            2,
        ),
    );
    let mut meta_in = PhpArray::new();
    meta_in.insert(
        Key::from_bytes(b"name".to_vec()),
        Value::String(b"wprs/test-block".to_vec()),
    );
    meta_in.insert(
        Key::from_bytes(b"title".to_vec()),
        Value::String(b"Orig".to_vec()),
    );
    let mut settings_in = PhpArray::new();
    settings_in.insert(
        Key::from_bytes(b"category".to_vec()),
        Value::String(b"text".to_vec()),
    );
    let (meta_out, settings_out) =
        wprs_blocks::block_functions::apply_block_type_metadata_filters(ctx, meta_in, settings_in);
    ctx.hooks.remove("block_type_metadata", "bh_btm", 10);
    ctx.hooks
        .remove("block_type_metadata_settings", "bh_btms", 10);

    // 3. hooked_block_types, hooked_block, hooked_block_{$hooked_block_type}
    //    (exercised in both insert_hooked_blocks AND set_ignored_hooked_blocks_metadata)
    let hb_trace: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let hb_t1 = Arc::clone(&hb_trace);
    ctx.hooks.add(
        "hooked_block_types",
        "bh_hbt",
        10,
        hook_cb(
            move |_, a| {
                let mut arr = match a.first().cloned() {
                    Some(Value::Array(arr)) => arr,
                    _ => PhpArray::new(),
                };
                let pos = s(a.get(1).unwrap_or(&Value::Null));
                let anchor = s(a.get(2).unwrap_or(&Value::Null));
                hb_t1.lock().unwrap().push(format!("types:{pos}:{anchor}"));
                if pos == "after" && anchor == "core/paragraph" {
                    let n = arr.iter().count() as i64;
                    arr.insert(Key::Int(n), Value::String(b"core/separator".to_vec()));
                }
                Value::Array(arr)
            },
            4,
        ),
    );
    let hb_t2 = Arc::clone(&hb_trace);
    ctx.hooks.add(
        "hooked_block",
        "bh_hb",
        10,
        hook_cb(
            move |_, a| {
                hb_t2
                    .lock()
                    .unwrap()
                    .push(format!("hb:{}", s(a.get(1).unwrap_or(&Value::Null))));
                a.first().cloned().unwrap_or(Value::Null)
            },
            5,
        ),
    );
    let hb_t3 = Arc::clone(&hb_trace);
    ctx.hooks.add(
        "hooked_block_core/separator",
        "bh_hb_sep",
        10,
        hook_cb(
            move |_, a| {
                hb_t3
                    .lock()
                    .unwrap()
                    .push(format!("hb_sep:{}", s(a.get(2).unwrap_or(&Value::Null))));
                a.first().cloned().unwrap_or(Value::Null)
            },
            5,
        ),
    );
    let mut anchor = parsed[0].clone();
    let inserted = wprs_blocks::hooked_blocks::insert_hooked_blocks(
        ctx,
        &mut anchor,
        "after",
        &PhpArray::new(),
        &Value::Null,
    )
    .map_err(|e| format!("{e:?}"))?;
    let ignored_res = wprs_blocks::hooked_blocks::set_ignored_hooked_blocks_metadata(
        ctx,
        &mut anchor,
        "after",
        &PhpArray::new(),
        &Value::Null,
    );
    ctx.hooks.remove("hooked_block_types", "bh_hbt", 10);
    ctx.hooks.remove("hooked_block", "bh_hb", 10);
    ctx.hooks
        .remove("hooked_block_core/separator", "bh_hb_sep", 10);

    // 4. excerpt_allowed_wrapper_blocks & excerpt_allowed_blocks
    let eaw_seen: Arc<Mutex<Vec<usize>>> = Arc::new(Mutex::new(Vec::new()));
    let eaw_c = Arc::clone(&eaw_seen);
    ctx.hooks.add(
        "excerpt_allowed_wrapper_blocks",
        "bh_eaw",
        10,
        hook_cb(
            move |_, a| {
                if let Some(Value::Array(arr)) = a.first() {
                    eaw_c.lock().unwrap().push(arr.iter().count());
                }
                a.first().cloned().unwrap_or(Value::Null)
            },
            1,
        ),
    );
    let eab_seen: Arc<Mutex<Vec<usize>>> = Arc::new(Mutex::new(Vec::new()));
    let eab_c = Arc::clone(&eab_seen);
    ctx.hooks.add(
        "excerpt_allowed_blocks",
        "bh_eab",
        10,
        hook_cb(
            move |_, a| {
                let mut arr = match a.first().cloned() {
                    Some(Value::Array(arr)) => arr,
                    _ => PhpArray::new(),
                };
                eab_c.lock().unwrap().push(arr.iter().count());
                // Remove core/heading from allowed blocks so we prove filtering takes effect
                let mut out = PhpArray::new();
                let mut idx = 0i64;
                for (_, v) in arr.iter() {
                    if v.to_string_bytes() != b"core/heading" {
                        out.insert(Key::Int(idx), v.clone());
                        idx += 1;
                    }
                }
                arr = out;
                Value::Array(arr)
            },
            1,
        ),
    );
    let excerpt_out = wprs_feeds::content::excerpt_remove_blocks(
        ctx,
        b"<!-- wp:heading --><h2>Drop</h2><!-- /wp:heading --><!-- wp:paragraph --><p>Keep</p><!-- /wp:paragraph -->",
    )
    .map_err(|e| e.to_string())?;
    ctx.hooks
        .remove("excerpt_allowed_wrapper_blocks", "bh_eaw", 10);
    ctx.hooks.remove("excerpt_allowed_blocks", "bh_eab", 10);

    // 5. query_loop_block_query_vars
    let ql_seen: Arc<Mutex<Vec<i64>>> = Arc::new(Mutex::new(Vec::new()));
    let ql_c = Arc::clone(&ql_seen);
    ctx.hooks.add(
        "query_loop_block_query_vars",
        "bh_ql",
        10,
        hook_cb(
            move |_, a| {
                let mut q = match a.first().cloned() {
                    Some(Value::Array(q)) => q,
                    _ => PhpArray::new(),
                };
                ql_c.lock().unwrap().push(a.get(2).map_or(0, Value::to_int));
                q.insert(Key::from_bytes(b"posts_per_page".to_vec()), Value::Int(7));
                Value::Array(q)
            },
            3,
        ),
    );
    let mut qctx = PhpArray::new();
    let mut qmap = PhpArray::new();
    qmap.insert(
        Key::from_bytes(b"postType".to_vec()),
        Value::String(b"post".to_vec()),
    );
    qmap.insert(Key::from_bytes(b"perPage".to_vec()), Value::Int(3));
    qctx.insert(Key::from_bytes(b"query".to_vec()), Value::Array(qmap));
    let saved_ctx = std::mem::replace(&mut ctx.render_state().context, qctx);
    let ql_vars = wprs_theme::query_loop::build_query_vars_from_query_block(ctx, 2)
        .map_err(|e| e.to_string())?;
    ctx.render_state().context = saved_ctx;
    ctx.hooks.remove("query_loop_block_query_vars", "bh_ql", 10);

    // 6. the_content
    ctx.hooks.add(
        "the_content",
        "bh_tc",
        10,
        hook_cb(
            |_, a| {
                let mut out = s(a.first().unwrap_or(&Value::Null));
                out.push_str("[tc]");
                Value::String(out.into_bytes())
            },
            1,
        ),
    );
    let tc_val =
        wprs_hooks::apply_filters(ctx, "the_content", Value::String(b"body".to_vec()), &[]);
    ctx.hooks.remove("the_content", "bh_tc", 10);

    Ok(json!({
        "bp_seen": *bp_seen.lock().unwrap(),
        "meta_title": meta_out.get(&Key::from_bytes(b"title".to_vec())).map(s),
        "settings_cat": settings_out.get(&Key::from_bytes(b"category".to_vec())).map(s),
        "btm_seen": *btm_seen.lock().unwrap(),
        "btms_seen": *btms_seen.lock().unwrap(),
        "inserted_has_sep": String::from_utf8_lossy(&inserted).contains("wp:separator"),
        "ignored_empty": ignored_res.is_empty(),
        "hb_trace": *hb_trace.lock().unwrap(),
        "eaw_seen": *eaw_seen.lock().unwrap(),
        "eab_seen": *eab_seen.lock().unwrap(),
        "excerpt_out": String::from_utf8_lossy(&excerpt_out).trim(),
        "ql_ppp": ql_vars.get(&Key::from_bytes(b"posts_per_page".to_vec())).map(Value::to_int),
        "ql_seen": *ql_seen.lock().unwrap(),
        "tc_val": s(&tc_val),
    }))
}

fn wp_block_hooks(ctx: &mut Ctx) -> Result<Json, String> {
    let parsed = wprs_blocks::parse_blocks(
        ctx,
        b"<!-- wp:paragraph --><p>Hello</p><!-- /wp:paragraph -->",
    )
    .map_err(|e| e.to_string())?;
    let block = &parsed[0];

    // 1. pre_render_block short-circuit
    ctx.hooks.add(
        "pre_render_block",
        "wb_pre",
        10,
        hook_cb(|_, _| Value::String(b"<p>Pre</p>".to_vec()), 3),
    );
    let pre_out = wprs_blocks::render::render_block(ctx, block).map_err(|e| e.to_string())?;
    ctx.hooks.remove("pre_render_block", "wb_pre", 10);

    // 2. Full WP_Block::render pipeline:
    //    render_block_data, render_block_context, interactivity_process_directives,
    //    render_block, render_block_core/paragraph
    let trace: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let t1 = Arc::clone(&trace);
    ctx.hooks.add(
        "render_block_data",
        "wb_data",
        10,
        hook_cb(
            move |_, a| {
                t1.lock().unwrap().push("data".into());
                a.first().cloned().unwrap_or(Value::Null)
            },
            3,
        ),
    );
    let t2 = Arc::clone(&trace);
    ctx.hooks.add(
        "render_block_context",
        "wb_ctx",
        10,
        hook_cb(
            move |_, a| {
                t2.lock().unwrap().push("context".into());
                a.first().cloned().unwrap_or(Value::Null)
            },
            3,
        ),
    );
    let t3 = Arc::clone(&trace);
    ctx.hooks.add(
        "interactivity_process_directives",
        "wb_int",
        10,
        hook_cb(
            move |_, a| {
                t3.lock().unwrap().push(format!(
                    "interactivity:{}",
                    a.first().is_some_and(Value::to_bool)
                ));
                Value::Bool(true)
            },
            1,
        ),
    );
    let t4 = Arc::clone(&trace);
    ctx.hooks.add(
        "render_block",
        "wb_rb",
        10,
        hook_cb(
            move |_, a| {
                t4.lock().unwrap().push("render_block".into());
                let mut out = s(a.first().unwrap_or(&Value::Null));
                out.push_str("[rb]");
                Value::String(out.into_bytes())
            },
            3,
        ),
    );
    let t5 = Arc::clone(&trace);
    ctx.hooks.add(
        "render_block_core/paragraph",
        "wb_rbp",
        10,
        hook_cb(
            move |_, a| {
                t5.lock()
                    .unwrap()
                    .push("render_block_core/paragraph".into());
                let mut out = s(a.first().unwrap_or(&Value::Null));
                out.push_str("[p]");
                Value::String(out.into_bytes())
            },
            3,
        ),
    );
    let full_out = wprs_blocks::render::render_block(ctx, block).map_err(|e| e.to_string())?;
    for (h, id) in [
        ("render_block_data", "wb_data"),
        ("render_block_context", "wb_ctx"),
        ("interactivity_process_directives", "wb_int"),
        ("render_block", "wb_rb"),
        ("render_block_core/paragraph", "wb_rbp"),
    ] {
        ctx.hooks.remove(h, id, 10);
    }

    // 3. enqueue_empty_block_content_assets (empty rendered output of a styled block)
    let empty_seen: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let ec = Arc::clone(&empty_seen);
    ctx.render_state().enqueued_styles.clear();
    ctx.hooks.add(
        "render_block_core/paragraph",
        "wb_empty_content",
        10,
        hook_cb(|_, _| Value::String(Vec::new()), 3),
    );
    ctx.hooks.add(
        "enqueue_empty_block_content_assets",
        "wb_empty_assets",
        10,
        hook_cb(
            move |_, a| {
                ec.lock().unwrap().push(s(a.get(1).unwrap_or(&Value::Null)));
                Value::Bool(false)
            },
            2,
        ),
    );
    let empty_out = wprs_blocks::render::render_block(ctx, block).map_err(|e| e.to_string())?;
    ctx.hooks
        .remove("render_block_core/paragraph", "wb_empty_content", 10);
    ctx.hooks
        .remove("enqueue_empty_block_content_assets", "wb_empty_assets", 10);

    Ok(json!({
        "pre_out": String::from_utf8_lossy(&pre_out),
        "full_out": String::from_utf8_lossy(&full_out),
        "trace": *trace.lock().unwrap(),
        "empty_out": String::from_utf8_lossy(&empty_out),
        "empty_seen": *empty_seen.lock().unwrap(),
    }))
}

fn block_template_utils_hooks(ctx: &mut Ctx) -> Result<Json, String> {
    use wprs_theme::block_templates as bt;

    // 1. default_template_types
    ctx.hooks.add(
        "default_template_types",
        "btu_dtt",
        10,
        hook_cb(
            |_, a| {
                let mut m = match a.first().cloned() {
                    Some(Value::Array(m)) => m,
                    _ => PhpArray::new(),
                };
                let mut custom = PhpArray::new();
                custom.insert(
                    Key::from_bytes(b"title".to_vec()),
                    Value::String(b"Custom Type".to_vec()),
                );
                custom.insert(
                    Key::from_bytes(b"description".to_vec()),
                    Value::String(b"Desc".to_vec()),
                );
                m.insert(
                    Key::from_bytes(b"wprs-custom".to_vec()),
                    Value::Array(custom),
                );
                Value::Array(m)
            },
            1,
        ),
    );
    let types = bt::get_default_block_template_types(ctx);
    ctx.hooks.remove("default_template_types", "btu_dtt", 10);
    let has_custom_type = types
        .get(&Key::from_bytes(b"wprs-custom".to_vec()))
        .is_some();

    // 2. {$template_type}_template_hierarchy via get_template_hierarchy
    ctx.hooks.add(
        "single_template_hierarchy",
        "btu_hier",
        10,
        hook_cb(
            |_, a| {
                let mut arr = match a.first().cloned() {
                    Some(Value::Array(arr)) => arr,
                    _ => PhpArray::new(),
                };
                let n = arr.iter().count() as i64;
                arr.insert(Key::Int(n), Value::String(b"wprs-fallback".to_vec()));
                Value::Array(arr)
            },
            1,
        ),
    );
    let hier = bt::get_template_hierarchy(ctx, "single-post", false, "");
    ctx.hooks
        .remove("single_template_hierarchy", "btu_hier", 10);

    // 3. pre_get_block_templates (short-circuit empty) & get_block_templates
    ctx.hooks.add(
        "pre_get_block_templates",
        "btu_pre_list",
        10,
        hook_cb(|_, _| Value::Array(PhpArray::new()), 3),
    );
    let pre_list = bt::get_block_templates(ctx, &bt::TemplateQuery::default(), "wp_template")
        .map_err(|e| e.to_string())?;
    ctx.hooks
        .remove("pre_get_block_templates", "btu_pre_list", 10);

    let gbt_seen: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let gbt_c = Arc::clone(&gbt_seen);
    ctx.hooks.add(
        "get_block_templates",
        "btu_list",
        10,
        hook_cb(
            move |_, a| {
                gbt_c
                    .lock()
                    .unwrap()
                    .push(s(a.get(2).unwrap_or(&Value::Null)));
                a.first().cloned().unwrap_or(Value::Null)
            },
            3,
        ),
    );
    let list_res = bt::get_block_templates(
        ctx,
        &bt::TemplateQuery {
            slug_in: vec!["index".into()],
            ..Default::default()
        },
        "wp_template",
    )
    .map_err(|e| e.to_string())?;
    ctx.hooks.remove("get_block_templates", "btu_list", 10);

    // 4. pre_get_block_file_template, get_block_file_template,
    //    pre_get_block_template, get_block_template
    let tpl_hooks_seen: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    for h in [
        "pre_get_block_template",
        "pre_get_block_file_template",
        "get_block_file_template",
        "get_block_template",
    ] {
        let seen_c = Arc::clone(&tpl_hooks_seen);
        let h_str = h.to_string();
        ctx.hooks.add(
            h,
            "btu_one",
            10,
            hook_cb(
                move |_, a| {
                    seen_c.lock().unwrap().push(format!(
                        "{}:{}",
                        h_str,
                        s(a.get(1).unwrap_or(&Value::Null))
                    ));
                    a.first().cloned().unwrap_or(Value::Null)
                },
                3,
            ),
        );
    }
    let one = bt::get_block_template(ctx, "twentytwentyfive//index", "wp_template")
        .map_err(|e| e.to_string())?;
    for h in [
        "pre_get_block_template",
        "pre_get_block_file_template",
        "get_block_file_template",
        "get_block_template",
    ] {
        ctx.hooks.remove(h, "btu_one", 10);
    }

    Ok(json!({
        "has_custom_type": has_custom_type,
        "hier": hier,
        "pre_list_len": pre_list.len(),
        "list_slugs": list_res.iter().map(|t| t.slug.clone()).collect::<Vec<_>>(),
        "gbt_seen": *gbt_seen.lock().unwrap(),
        "one_slug": one.map(|t| t.slug),
        "tpl_hooks_seen": *tpl_hooks_seen.lock().unwrap(),
    }))
}
