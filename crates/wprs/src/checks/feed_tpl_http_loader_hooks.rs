//! Differential probes for all 33 feed-template hooks (`feed-rss2.php`,
//! `feed-rss2-comments.php`, `feed-atom.php`, `feed-atom-comments.php`,
//! `feed-rdf.php`, `feed-rss.php`), all 5 `wp-includes/http.php` hooks,
//! and all 6 `wp-includes/template-loader.php` hooks.

use crate::Ctx;
use serde_json::{Value as Json, json};
use std::sync::{Arc, Mutex};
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
        "feed_posts_template_hooks" => feed_posts_template_hooks(ctx),
        "feed_comments_template_hooks" => feed_comments_template_hooks(ctx),
        "http_php_hooks" => http_php_hooks(ctx),
        "template_loader_hooks" => template_loader_hooks(ctx),
        other => Err(format!("unknown feed_tpl_http_loader_hooks op: {other}")),
    }
}

fn feed_posts_template_hooks(ctx: &mut Ctx) -> Result<Json, String> {
    let query = ctx
        .theme
        .main
        .clone()
        .ok_or_else(|| "missing main query".to_owned())?;
    let doc_title =
        wprs_theme::page::feed_document_title(ctx, &query).map_err(|e| e.to_string())?;
    ctx.feed.document_title = Some(doc_title);

    let fired: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let tag_pre_ctxs: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));

    {
        let f = Arc::clone(&fired);
        let c = Arc::clone(&tag_pre_ctxs);
        ctx.hooks.add(
            "rss_tag_pre",
            "ft_pre",
            10,
            hook_cb(
                move |_, a| {
                    f.lock().unwrap().push("rss_tag_pre".to_owned());
                    if let Some(v) = a.first() {
                        c.lock().unwrap().push(s(v));
                    }
                    Value::Null
                },
                1,
            ),
        );
    }

    for hook in [
        "rss2_ns",
        "rss2_head",
        "rss2_item",
        "atom_ns",
        "atom_head",
        "atom_author",
        "atom_entry",
        "rdf_ns",
        "rdf_header",
        "rdf_item",
        "rss_head",
        "rss_item",
    ] {
        let f = Arc::clone(&fired);
        ctx.hooks.add(
            hook,
            "ft_act",
            10,
            hook_cb(
                move |_, _| {
                    f.lock().unwrap().push(hook.to_owned());
                    Value::Null
                },
                0,
            ),
        );
    }

    {
        let f = Arc::clone(&fired);
        ctx.hooks.add(
            "rss_update_period",
            "ft_per",
            10,
            hook_cb(
                move |_, _| {
                    f.lock().unwrap().push("rss_update_period".to_owned());
                    Value::String(b"daily".to_vec())
                },
                1,
            ),
        );
    }
    {
        let f = Arc::clone(&fired);
        ctx.hooks.add(
            "rss_update_frequency",
            "ft_freq",
            10,
            hook_cb(
                move |_, _| {
                    f.lock().unwrap().push("rss_update_frequency".to_owned());
                    Value::String(b"2".to_vec())
                },
                1,
            ),
        );
    }

    let rss2_out = String::from_utf8_lossy(
        &wprs_feeds::rss2::render(ctx, &query, b"UTF-8").map_err(|e| e.to_string())?,
    )
    .into_owned();
    let _atom_out = wprs_feeds::formats::atom(ctx, &query, b"UTF-8").map_err(|e| e.to_string())?;
    let rdf_out = String::from_utf8_lossy(
        &wprs_feeds::formats::rdf(ctx, &query, b"UTF-8").map_err(|e| e.to_string())?,
    )
    .into_owned();
    let _rss_out = wprs_feeds::formats::rss(ctx, &query, b"UTF-8").map_err(|e| e.to_string())?;

    ctx.hooks.remove("rss_tag_pre", "ft_pre", 10);
    ctx.hooks.remove("rss_update_period", "ft_per", 10);
    ctx.hooks.remove("rss_update_frequency", "ft_freq", 10);
    for hook in [
        "rss2_ns",
        "rss2_head",
        "rss2_item",
        "atom_ns",
        "atom_head",
        "atom_author",
        "atom_entry",
        "rdf_ns",
        "rdf_header",
        "rdf_item",
        "rss_head",
        "rss_item",
    ] {
        ctx.hooks.remove(hook, "ft_act", 10);
    }

    let mut uniq = fired.lock().unwrap().clone();
    uniq.sort();
    uniq.dedup();
    let ctxs = tag_pre_ctxs.lock().unwrap().clone();

    Ok(json!({
        "rss_tag_pre_contexts": ctxs,
        "rss2_has_daily": rss2_out.contains("daily"),
        "rss2_has_freq2": rss2_out.contains("<sy:updateFrequency>\n\t2\t</sy:updateFrequency>"),
        "rdf_has_daily": rdf_out.contains("daily"),
        "rdf_has_freq2": rdf_out.contains("<sy:updateFrequency>\n\t2\t</sy:updateFrequency>"),
        "fired": uniq,
    }))
}

fn feed_comments_template_hooks(ctx: &mut Ctx) -> Result<Json, String> {
    let base_query = ctx
        .theme
        .main
        .clone()
        .ok_or_else(|| "missing main query".to_owned())?;
    let wp = wprs_query::wp::Wp::default();

    let fired: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let tag_pre_ctxs: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let rss2_pairs: Arc<Mutex<Vec<(i64, i64)>>> = Arc::new(Mutex::new(Vec::new()));
    let atom_pairs: Arc<Mutex<Vec<(i64, i64)>>> = Arc::new(Mutex::new(Vec::new()));

    {
        let f = Arc::clone(&fired);
        let c = Arc::clone(&tag_pre_ctxs);
        ctx.hooks.add(
            "rss_tag_pre",
            "fc_pre",
            10,
            hook_cb(
                move |_, a| {
                    f.lock().unwrap().push("rss_tag_pre".to_owned());
                    if let Some(v) = a.first() {
                        c.lock().unwrap().push(s(v));
                    }
                    Value::Null
                },
                1,
            ),
        );
    }
    for hook in [
        "rss2_ns",
        "rss2_comments_ns",
        "commentsrss2_head",
        "atom_ns",
        "atom_comments_ns",
        "comments_atom_head",
    ] {
        let f = Arc::clone(&fired);
        ctx.hooks.add(
            hook,
            "fc_act",
            10,
            hook_cb(
                move |_, _| {
                    f.lock().unwrap().push(hook.to_owned());
                    Value::Null
                },
                0,
            ),
        );
    }
    {
        let f = Arc::clone(&fired);
        let p = Arc::clone(&rss2_pairs);
        ctx.hooks.add(
            "commentrss2_item",
            "fc_ci",
            10,
            hook_cb(
                move |_, a| {
                    f.lock().unwrap().push("commentrss2_item".to_owned());
                    let cid = a.first().map_or(0, Value::to_int);
                    let pid = a.get(1).map_or(0, Value::to_int);
                    p.lock().unwrap().push((cid, pid));
                    Value::Null
                },
                2,
            ),
        );
    }
    {
        let f = Arc::clone(&fired);
        let p = Arc::clone(&atom_pairs);
        ctx.hooks.add(
            "comment_atom_entry",
            "fc_ae",
            10,
            hook_cb(
                move |_, a| {
                    f.lock().unwrap().push("comment_atom_entry".to_owned());
                    let cid = a.first().map_or(0, Value::to_int);
                    let pid = a.get(1).map_or(0, Value::to_int);
                    p.lock().unwrap().push((cid, pid));
                    Value::Null
                },
                2,
            ),
        );
    }
    {
        let f = Arc::clone(&fired);
        ctx.hooks.add(
            "rss_update_period",
            "fc_per",
            10,
            hook_cb(
                move |_, _| {
                    f.lock().unwrap().push("rss_update_period".to_owned());
                    Value::String(b"weekly".to_vec())
                },
                1,
            ),
        );
    }
    {
        let f = Arc::clone(&fired);
        ctx.hooks.add(
            "rss_update_frequency",
            "fc_freq",
            10,
            hook_cb(
                move |_, _| {
                    f.lock().unwrap().push("rss_update_frequency".to_owned());
                    Value::String(b"3".to_vec())
                },
                1,
            ),
        );
    }
    {
        let f = Arc::clone(&fired);
        ctx.hooks.add(
            "the_title_rss",
            "fc_ttr",
            20,
            hook_cb(
                move |_, a| {
                    f.lock().unwrap().push("the_title_rss".to_owned());
                    let t = a.first().map(s).unwrap_or_default();
                    Value::String(format!("{t} [TR]").into_bytes())
                },
                1,
            ),
        );
    }

    let mut rss2_q = base_query.clone();
    rss2_q.vars.insert(
        Key::from_bytes(b"feed".to_vec()),
        Value::String(b"rss2".to_vec()),
    );
    let rss2_resp =
        wprs_theme::comment_feed::serve(ctx, &wp, &rss2_q).map_err(|e| e.to_string())?;
    let rss2_body = String::from_utf8_lossy(&rss2_resp.body).into_owned();

    let mut atom_q = base_query;
    atom_q.vars.insert(
        Key::from_bytes(b"feed".to_vec()),
        Value::String(b"atom".to_vec()),
    );
    let atom_resp =
        wprs_theme::comment_feed::serve(ctx, &wp, &atom_q).map_err(|e| e.to_string())?;
    let atom_body = String::from_utf8_lossy(&atom_resp.body).into_owned();

    ctx.hooks.remove("rss_tag_pre", "fc_pre", 10);
    ctx.hooks.remove("commentrss2_item", "fc_ci", 10);
    ctx.hooks.remove("comment_atom_entry", "fc_ae", 10);
    ctx.hooks.remove("rss_update_period", "fc_per", 10);
    ctx.hooks.remove("rss_update_frequency", "fc_freq", 10);
    ctx.hooks.remove("the_title_rss", "fc_ttr", 20);
    for hook in [
        "rss2_ns",
        "rss2_comments_ns",
        "commentsrss2_head",
        "atom_ns",
        "atom_comments_ns",
        "comments_atom_head",
    ] {
        ctx.hooks.remove(hook, "fc_act", 10);
    }

    let mut uniq = fired.lock().unwrap().clone();
    uniq.sort();
    uniq.dedup();
    let r_first = rss2_pairs
        .lock()
        .unwrap()
        .first()
        .copied()
        .map(|(a, b)| vec![a, b]);
    let a_first = atom_pairs
        .lock()
        .unwrap()
        .first()
        .copied()
        .map(|(a, b)| vec![a, b]);

    Ok(json!({
        "rss_tag_pre_contexts": tag_pre_ctxs.lock().unwrap().clone(),
        "rss2_has_weekly": rss2_body.contains("weekly"),
        "rss2_has_freq3": rss2_body.contains("<sy:updateFrequency>\n\t3\t</sy:updateFrequency>"),
        "rss2_has_title_filter": rss2_body.contains(" [TR]"),
        "atom_has_title_filter": atom_body.contains(" [TR]"),
        "rss2_first_pair": r_first,
        "atom_first_pair": a_first,
        "fired": uniq,
    }))
}

fn http_php_hooks(ctx: &mut Ctx) -> Result<Json, String> {
    use wprs_http_client::{
        get_allowed_http_origins, get_http_origin, is_allowed_http_origin, wp_http_validate_url,
    };

    let fired: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let siteurl = wprs_options::get(ctx, "siteurl", None)
        .map(|v| s(&v))
        .unwrap_or_default();
    let home = wprs_options::get(ctx, "home", None)
        .map(|v| s(&v))
        .unwrap_or_default();
    let admin_url = format!("{}/wp-admin/", siteurl.trim_end_matches('/'));

    // 1. http_origin
    {
        let f = Arc::clone(&fired);
        ctx.hooks.add(
            "http_origin",
            "hh_orig",
            10,
            hook_cb(
                move |_, a| {
                    f.lock().unwrap().push("http_origin".to_owned());
                    let base = a.first().map(s).unwrap_or_default();
                    Value::String(format!("{base}/orig").into_bytes())
                },
                1,
            ),
        );
    }
    let got_origin = get_http_origin(ctx, Some("https://origin.example"));

    // 2. allowed_http_origins
    {
        let f = Arc::clone(&fired);
        ctx.hooks.add(
            "allowed_http_origins",
            "hh_origs",
            10,
            hook_cb(
                move |_, a| {
                    f.lock().unwrap().push("allowed_http_origins".to_owned());
                    let mut arr = match a.first() {
                        Some(Value::Array(arr)) => arr.clone(),
                        _ => PhpArray::new(),
                    };
                    let next_idx = arr.iter().count() as i64;
                    arr.insert(
                        Key::Int(next_idx),
                        Value::String(b"https://extra.example".to_vec()),
                    );
                    Value::Array(arr)
                },
                1,
            ),
        );
    }
    let allowed_list = get_allowed_http_origins(ctx, &admin_url, &home);
    let has_extra = allowed_list.iter().any(|o| o == "https://extra.example");

    // 3. allowed_http_origin
    let seen_orig_args: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    {
        let f = Arc::clone(&fired);
        let sa = Arc::clone(&seen_orig_args);
        ctx.hooks.add(
            "allowed_http_origin",
            "hh_allow",
            10,
            hook_cb(
                move |_, a| {
                    f.lock().unwrap().push("allowed_http_origin".to_owned());
                    let cur = a.first().map(s).unwrap_or_default();
                    let arg = a.get(1).map(s).unwrap_or_default();
                    sa.lock().unwrap().push(format!("{cur}|{arg}"));
                    if arg == "https://denied.example" {
                        Value::String(b"https://override.example".to_vec())
                    } else {
                        Value::String(cur.into_bytes())
                    }
                },
                2,
            ),
        );
    }
    let allowed_extra = is_allowed_http_origin(
        ctx,
        Some("https://extra.example"),
        Some("https://origin.example"),
        &admin_url,
        &home,
    );
    let allowed_denied = is_allowed_http_origin(
        ctx,
        Some("https://denied.example"),
        Some("https://origin.example"),
        &admin_url,
        &home,
    );

    // 4. http_request_host_is_external (use 10.0.0.1 so never same_host as 127.0.0.1 siteurl)
    let ext_allow = Arc::new(Mutex::new(false));
    let ext_hosts: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    {
        let f = Arc::clone(&fired);
        let allow = Arc::clone(&ext_allow);
        let hosts = Arc::clone(&ext_hosts);
        ctx.hooks.add(
            "http_request_host_is_external",
            "hh_ext",
            10,
            hook_cb(
                move |_, a| {
                    f.lock()
                        .unwrap()
                        .push("http_request_host_is_external".to_owned());
                    if let Some(h) = a.get(1) {
                        hosts.lock().unwrap().push(s(h));
                    }
                    Value::Bool(*allow.lock().unwrap())
                },
                3,
            ),
        );
    }
    let ext_blocked = wp_http_validate_url(ctx, "http://10.0.0.1/test").is_some();
    *ext_allow.lock().unwrap() = true;
    let ext_allowed = wp_http_validate_url(ctx, "http://10.0.0.1/test");

    // 5. http_allowed_safe_ports
    let add_port = Arc::new(Mutex::new(false));
    {
        let f = Arc::clone(&fired);
        let ap = Arc::clone(&add_port);
        ctx.hooks.add(
            "http_allowed_safe_ports",
            "hh_ports",
            10,
            hook_cb(
                move |_, a| {
                    f.lock().unwrap().push("http_allowed_safe_ports".to_owned());
                    let mut arr = match a.first() {
                        Some(Value::Array(arr)) => arr.clone(),
                        _ => PhpArray::new(),
                    };
                    if *ap.lock().unwrap() {
                        let next_idx = arr.iter().count() as i64;
                        arr.insert(Key::Int(next_idx), Value::Int(8443));
                    }
                    Value::Array(arr)
                },
                3,
            ),
        );
    }
    let port_blocked = wp_http_validate_url(ctx, "http://8.8.8.8:8443/ok").is_some();
    *add_port.lock().unwrap() = true;
    let port_allowed = wp_http_validate_url(ctx, "http://8.8.8.8:8443/ok");

    ctx.hooks.remove("http_origin", "hh_orig", 10);
    ctx.hooks.remove("allowed_http_origins", "hh_origs", 10);
    ctx.hooks.remove("allowed_http_origin", "hh_allow", 10);
    ctx.hooks
        .remove("http_request_host_is_external", "hh_ext", 10);
    ctx.hooks.remove("http_allowed_safe_ports", "hh_ports", 10);

    let mut uniq = fired.lock().unwrap().clone();
    uniq.sort();
    uniq.dedup();

    Ok(json!({
        "http_origin": got_origin,
        "has_extra": has_extra,
        "allowed_extra": allowed_extra,
        "allowed_denied": allowed_denied,
        "seen_orig_args": seen_orig_args.lock().unwrap().clone(),
        "ext_blocked": ext_blocked,
        "ext_allowed": ext_allowed,
        "ext_hosts": ext_hosts.lock().unwrap().clone(),
        "port_blocked": port_blocked,
        "port_allowed": port_allowed,
        "fired": uniq,
    }))
}

fn template_loader_hooks(ctx: &mut Ctx) -> Result<Json, String> {
    let mut query = ctx
        .theme
        .main
        .clone()
        .ok_or_else(|| "missing main query".to_owned())?;
    let fired: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let before_inc_ends_index = Arc::new(Mutex::new(false));

    for hook in ["template_redirect", "do_robots", "do_favicon"] {
        let f = Arc::clone(&fired);
        ctx.hooks.add(
            hook,
            "tl_act",
            10,
            hook_cb(
                move |_, _| {
                    f.lock().unwrap().push(hook.to_owned());
                    Value::Null
                },
                0,
            ),
        );
    }
    {
        let f = Arc::clone(&fired);
        ctx.hooks.add(
            "exit_on_http_head",
            "tl_head",
            10,
            hook_cb(
                move |_, _| {
                    f.lock().unwrap().push("exit_on_http_head".to_owned());
                    Value::Bool(false)
                },
                1,
            ),
        );
    }
    {
        let f = Arc::clone(&fired);
        ctx.hooks.add(
            "template_include",
            "tl_inc",
            10,
            hook_cb(
                move |_, _| {
                    f.lock().unwrap().push("template_include".to_owned());
                    Value::String(b"wp-content/index.php".to_vec())
                },
                1,
            ),
        );
    }
    {
        let f = Arc::clone(&fired);
        let flag = Arc::clone(&before_inc_ends_index);
        ctx.hooks.add(
            "wp_before_include_template",
            "tl_before",
            10,
            hook_cb(
                move |_, a| {
                    f.lock()
                        .unwrap()
                        .push("wp_before_include_template".to_owned());
                    let path = a.first().map(s).unwrap_or_default();
                    if path.ends_with("wp-content/index.php") {
                        *flag.lock().unwrap() = true;
                    }
                    Value::Null
                },
                1,
            ),
        );
    }

    // 1. template_redirect
    let _ = wprs_theme::template_redirect(ctx, &mut query);
    // 2. exit_on_http_head (filtered to false for HEAD)
    let head_exited = wprs_theme::exit_on_http_head(ctx, "HEAD");
    // 3. do_robots
    let _ = wprs_feeds::robots::serve(ctx).map_err(|e| e.to_string())?;
    // 4. do_favicon
    wprs_feeds::robots::dispatch_do_favicon(ctx);
    // 5. template_include + 6. wp_before_include_template
    let resolved = wprs_theme::resolve_template_include(ctx, b"wp-includes/template-canvas.php");
    let resolved_ends_index = resolved
        .as_deref()
        .is_some_and(|p| p.ends_with(b"wp-content/index.php"));

    ctx.hooks.remove("template_redirect", "tl_act", 10);
    ctx.hooks.remove("do_robots", "tl_act", 10);
    ctx.hooks.remove("do_favicon", "tl_act", 10);
    ctx.hooks.remove("exit_on_http_head", "tl_head", 10);
    ctx.hooks.remove("template_include", "tl_inc", 10);
    ctx.hooks
        .remove("wp_before_include_template", "tl_before", 10);

    let mut uniq = fired.lock().unwrap().clone();
    uniq.sort();
    uniq.dedup();

    Ok(json!({
        "head_exited": head_exited,
        "resolved_ends_index": resolved_ends_index,
        "before_inc_ends_index": *before_inc_ends_index.lock().unwrap(),
        "fired": uniq,
    }))
}
