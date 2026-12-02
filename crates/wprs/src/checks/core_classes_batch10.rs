//! Differential check for Slice 45 (`theme:tags-core-classes-batch10`):
//! - `wp-includes/cache-compat.php` (12 functions)
//! - `wp-includes/compat.php` (22 functions)
//! - `wp-includes/connectors.php` (12 functions)
//! - `wp-includes/feed.php` (12 functions)

use crate::Ctx;
use serde_json::{Map, Value as Json, json};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use wprs_cache::ObjectCache;
use wprs_cache::cache_compat::{
    wp_cache_add_multiple, wp_cache_delete_multiple, wp_cache_flush_group, wp_cache_flush_runtime,
    wp_cache_get_multiple, wp_cache_get_multiple_salted, wp_cache_get_salted,
    wp_cache_set_multiple, wp_cache_set_multiple_salted, wp_cache_set_salted, wp_cache_supports,
    wp_cache_switch_to_blog,
};
use wprs_feeds::feed_tags_compat::{
    atom_enclosure, atom_site_icon, comment_author_rss, comments_link_feed, feed_content_type,
    get_default_feed, prep_atom_text_construct, rss2_site_icon, self_link, the_category_rss,
    the_content_feed, the_title_rss,
};
use wprs_formatting::compat_php::{
    array_all, array_any, array_find, array_find_key, array_first, array_is_list, array_last,
    clamp_f64, gettext_compat, mb_chr, mb_ord, mb_strlen, mb_substr, str_contains_compat,
    str_ends_with_compat, str_starts_with_compat, utf8_decode_compat, utf8_encode_compat,
    wp_can_use_pcre_u,
};
use wprs_hooks::connectors::{
    collect_default_connector_settings, collect_default_keys_for_ai_client, connectors_init,
    get_api_key_source, get_application_password_credentials, is_ai_api_key_valid, mask_api_key,
    parse_application_password_credentials, resolve_ai_provider_logo_url, rest_settings_dispatch,
    sanitize_application_password_credentials, wp_get_connector, wp_get_connectors,
    wp_is_connector_registered,
};
use wprs_hooks::{Callback, HookContext};
use wprs_php::{Key, PhpArray, Value};

fn hook_cb<F>(f: F, accepted_args: i64) -> Callback<Ctx>
where
    F: Fn(&mut Ctx, &[Value]) -> Value + Send + Sync + 'static,
{
    Callback {
        function: Arc::new(f),
        accepted_args,
    }
}

fn hex_encode(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(&mut s, "{b:02x}");
    }
    s
}

pub fn run(ctx: &mut Ctx, args: &[Json]) -> Result<Json, String> {
    let op = args
        .first()
        .and_then(|v| v.get("op"))
        .and_then(Json::as_str)
        .unwrap_or("");
    match op {
        "cache_compat" => Ok(run_cache_compat()),
        "php_compat" => Ok(run_php_compat(ctx)),
        "connectors_api" => Ok(run_connectors_api(ctx)),
        "feed_tags_compat" => run_feed_tags_compat(ctx),
        other => Err(format!("unknown core_classes_batch10 op: {other}")),
    }
}

fn val_str(s: &str) -> Value {
    Value::String(s.as_bytes().to_vec())
}

fn val_to_json(v: &Value) -> Json {
    match v {
        Value::Bool(b) => json!(*b),
        Value::Int(n) => json!(*n),
        Value::String(b) => json!(String::from_utf8_lossy(b)),
        Value::Null => Json::Null,
        _ => json!(String::from_utf8_lossy(&v.to_string_bytes())),
    }
}

fn run_cache_compat() -> Json {
    let mut cache = ObjectCache::new(false, 1);
    let grp = b"wprs_b10_grp";

    let add_res = wp_cache_add_multiple(
        &mut cache,
        &[
            (val_str("k1"), val_str("v1")),
            (val_str("k2"), val_str("v2")),
        ],
        grp,
        0,
    )
    .unwrap();
    let add_dup = wp_cache_add_multiple(
        &mut cache,
        &[
            (val_str("k1"), val_str("new")),
            (val_str("k3"), val_str("v3")),
        ],
        grp,
        0,
    )
    .unwrap();
    let set_res = wp_cache_set_multiple(
        &mut cache,
        &[
            (val_str("k1"), val_str("v1_updated")),
            (val_str("k4"), val_str("v4")),
        ],
        grp,
        0,
    )
    .unwrap();
    let got = wp_cache_get_multiple(
        &mut cache,
        &[val_str("k1"), val_str("k2"), val_str("missing")],
        grp,
        false,
    )
    .unwrap();
    let del_res =
        wp_cache_delete_multiple(&mut cache, &[val_str("k2"), val_str("missing")], grp).unwrap();

    // Salted single + multiple
    let set_s = wp_cache_set_salted(
        &mut cache,
        &val_str("sk1"),
        val_str("sv1"),
        grp,
        &["100", "200"],
        0,
    )
    .unwrap();
    let get_s_hit = wp_cache_get_salted(&mut cache, &val_str("sk1"), grp, &["100", "200"]).unwrap();
    let get_s_stale =
        wp_cache_get_salted(&mut cache, &val_str("sk1"), grp, &["100", "201"]).unwrap();

    let set_ms = wp_cache_set_multiple_salted(
        &mut cache,
        &[
            (val_str("ms1"), val_str("mv1")),
            (val_str("ms2"), val_str("mv2")),
        ],
        grp,
        &["s1"],
        0,
    )
    .unwrap();
    let get_ms_hit = wp_cache_get_multiple_salted(
        &mut cache,
        &[val_str("ms1"), val_str("ms2"), val_str("ms_missing")],
        grp,
        &["s1"],
    )
    .unwrap();
    let get_ms_stale =
        wp_cache_get_multiple_salted(&mut cache, &[val_str("ms1")], grp, &["s2"]).unwrap();

    let supports = [
        wp_cache_supports("add_multiple"),
        wp_cache_supports("flush_group"),
        wp_cache_supports("flush_runtime"),
        wp_cache_supports("unknown_feature"),
    ];
    let fg = wp_cache_flush_group(&mut cache, grp);
    let after_fg = wp_cache_get_multiple(&mut cache, &[val_str("k1")], grp, false).unwrap();
    let fr = wp_cache_flush_runtime(&mut cache);
    wp_cache_switch_to_blog(&mut cache, 1);

    let bool_map = |v: Vec<(Value, bool)>| -> BTreeMap<String, bool> {
        v.into_iter()
            .map(|(k, b)| {
                (
                    String::from_utf8_lossy(&k.to_string_bytes()).into_owned(),
                    b,
                )
            })
            .collect()
    };
    let val_map = |v: Vec<(Value, Value)>| -> BTreeMap<String, Json> {
        v.into_iter()
            .map(|(k, val)| {
                (
                    String::from_utf8_lossy(&k.to_string_bytes()).into_owned(),
                    val_to_json(&val),
                )
            })
            .collect()
    };

    json!({
        "add": bool_map(add_res),
        "add_dup": bool_map(add_dup),
        "set": bool_map(set_res),
        "get": val_map(got),
        "del": bool_map(del_res),
        "salted": [set_s, val_to_json(&get_s_hit), val_to_json(&get_s_stale)],
        "salted_multi": [bool_map(set_ms), val_map(get_ms_hit), val_map(get_ms_stale)],
        "supports": supports,
        "flush": [fg, val_map(after_fg), fr],
    })
}

fn run_php_compat(ctx: &mut Ctx) -> Json {
    let dep = Arc::new(Mutex::new(Vec::<String>::new()));
    let d1 = dep.clone();
    ctx.hooks().add(
        "deprecated_argument_run",
        "wprs_b10_da",
        20,
        hook_cb(
            move |_ctx, a| {
                d1.lock().unwrap().push(
                    a.first()
                        .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                        .unwrap_or_default(),
                );
                Value::Null
            },
            3,
        ),
    );
    let pcre_u = wp_can_use_pcre_u(ctx, None);
    let pcre_u_dep = wp_can_use_pcre_u(ctx, Some(true));
    ctx.hooks()
        .remove("deprecated_argument_run", "wprs_b10_da", 20);

    let chrs = [
        mb_chr(65, None),
        mb_chr(0x1F418, Some("UTF-8")),
        mb_chr(0xD800, None),
        mb_chr(-1, None),
        mb_chr(65, Some("ASCII")),
    ];
    let ords = [
        mb_ord(b"A", None),
        mb_ord("🐘x".as_bytes(), Some("UTF-8")),
        mb_ord(b"", None),
        mb_ord(b"\xFF", None),
    ];
    let sample = "a🐘b😀c";
    let strlens = [
        mb_strlen(sample.as_bytes(), None, "UTF-8"),
        mb_strlen(sample.as_bytes(), Some("latin1"), "UTF-8"),
    ];
    let substrs = [
        String::from_utf8_lossy(&mb_substr(sample.as_bytes(), 1, Some(2), None, "UTF-8"))
            .into_owned(),
        String::from_utf8_lossy(&mb_substr(sample.as_bytes(), -2, None, None, "UTF-8"))
            .into_owned(),
        String::from_utf8_lossy(&mb_substr(sample.as_bytes(), 1, Some(-1), None, "UTF-8"))
            .into_owned(),
        String::from_utf8_lossy(&mb_substr(b"abcdef", 2, Some(3), Some("latin1"), "UTF-8"))
            .into_owned(),
    ];

    let u8_enc = hex_encode(&utf8_encode_compat(b"caf\xE9"));
    let u8_dec = hex_encode(&utf8_decode_compat("café".as_bytes()));

    let mut list_arr = PhpArray::new();
    list_arr.insert(Key::Int(0), Value::Int(10));
    list_arr.insert(Key::Int(1), Value::Int(20));
    list_arr.insert(Key::Int(2), Value::Int(30));
    let mut assoc_arr = PhpArray::new();
    assoc_arr.insert(Key::from_bytes(b"a".to_vec()), Value::Int(5));
    assoc_arr.insert(Key::from_bytes(b"b".to_vec()), Value::Int(15));
    assoc_arr.insert(Key::from_bytes(b"c".to_vec()), Value::Int(25));
    let empty_arr = PhpArray::new();

    let found = array_find(&assoc_arr, |v, _| v.to_int() > 10);
    let found_key = array_find_key(&assoc_arr, |v, _| v.to_int() > 10).map(|k| match k {
        Key::Int(n) => json!(n),
        Key::String(b) => json!(String::from_utf8_lossy(&b)),
    });
    let any_gt20 = array_any(&assoc_arr, |v, _| v.to_int() > 20);
    let all_gt0 = array_all(&assoc_arr, |v, _| v.to_int() > 0);
    let all_gt10 = array_all(&assoc_arr, |v, _| v.to_int() > 10);

    let clamps = json!([
        clamp_f64(5.0, 1.0, 10.0).ok(),
        clamp_f64(-3.0, 1.0, 10.0).ok(),
        clamp_f64(42.0, 1.0, 10.0).ok(),
        clamp_f64(5.0, 10.0, 1.0).is_err(),
    ]);

    json!({
        "gettext": gettext_compat("Hello"),
        "pcre_u": [pcre_u, pcre_u_dep, *dep.lock().unwrap()],
        "mb_chr": chrs,
        "mb_ord": ords,
        "mb_strlen": strlens,
        "mb_substr": substrs,
        "utf8_hex": [u8_enc, u8_dec],
        "str_ops": [
            str_contains_compat("foobar", "bar"),
            str_contains_compat("foobar", "baz"),
            str_starts_with_compat("foobar", "foo"),
            str_ends_with_compat("foobar", "bar"),
            str_ends_with_compat("", ""),
        ],
        "arr_ops": [
            array_is_list(&list_arr),
            array_is_list(&assoc_arr),
            array_is_list(&empty_arr),
            val_to_json(&found),
            found_key,
            any_gt20,
            all_gt0,
            all_gt10,
            val_to_json(&array_first(&assoc_arr)),
            val_to_json(&array_last(&assoc_arr)),
            val_to_json(&array_first(&empty_arr)),
            val_to_json(&array_last(&empty_arr)),
        ],
        "clamp": clamps,
    })
}

fn run_connectors_api(ctx: &mut Ctx) -> Json {
    let diw = Arc::new(Mutex::new(Vec::<String>::new()));
    let d1 = diw.clone();
    ctx.hooks().add(
        "doing_it_wrong_run",
        "wprs_b10_diw",
        20,
        hook_cb(
            move |_ctx, a| {
                d1.lock().unwrap().push(
                    a.first()
                        .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                        .unwrap_or_default(),
                );
                Value::Null
            },
            3,
        ),
    );
    let init_fired = Arc::new(Mutex::new(0usize));
    let i1 = init_fired.clone();
    ctx.hooks().add(
        "wp_connectors_init",
        "wprs_b10_ci",
        20,
        hook_cb(
            move |_ctx, _a| {
                *i1.lock().unwrap() += 1;
                Value::Null
            },
            1,
        ),
    );

    let _reg = connectors_init(ctx);
    let mut keys: Vec<String> = wp_get_connectors().keys().cloned().collect();
    keys.sort();
    let has_openai = wp_is_connector_registered("openai");
    let has_missing = wp_is_connector_registered("nonexistent");
    let openai_name = wp_get_connector("openai")
        .and_then(|m| m.get("name").and_then(Json::as_str).map(str::to_string));

    // Logo resolution (empty, nonexistent, outside plugins dir -> doing_it_wrong)
    let logo_empty =
        resolve_ai_provider_logo_url(ctx, "", "/p", "/mu", "http://x/p", "http://x/mu");
    let logo_missing = resolve_ai_provider_logo_url(
        ctx,
        "/no/such/file.svg",
        "/p",
        "/mu",
        "http://x/p",
        "http://x/mu",
    );
    let logo_outside = resolve_ai_provider_logo_url(
        ctx,
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../harness/fixtures/mailer-attachment"
        ),
        "/p",
        "/mu",
        "http://x/p",
        "http://x/mu",
    );

    // Key sources & masking
    let mask_short = mask_api_key("1234");
    let mask_long = mask_api_key("sk-1234567890abcdef");
    let src_none = get_api_key_source("", None, "", None, "");
    let src_db = get_api_key_source("", None, "", None, "db_secret");

    // Application password credentials parsing, lookup, sanitization
    let parsed_ok = parse_application_password_credentials(" alice : pass:with:colons \n");
    let parsed_bad = parse_application_password_credentials("no_colon");
    let parsed_empty = parse_application_password_credentials(":onlypass");
    let creds_db = get_application_password_credentials(ctx, "", None, "", None, "u1", "p1");
    let creds_none = get_application_password_credentials(ctx, "", None, "", None, "", "");

    let mask16 = "\u{2022}".repeat(16);
    let san_keep_mask =
        sanitize_application_password_credentials(Some("u2"), Some(&mask16), "u1", "real_pw");
    let san_clear = sanitize_application_password_credentials(Some(""), Some("x"), "u1", "real_pw");
    let san_partial =
        sanitize_application_password_credentials(None, Some("new_pw"), "u1", "real_pw");

    // AI key validity for unregistered provider triggers doing_it_wrong + returns None
    let valid_missing = is_ai_api_key_valid(ctx, "k", "no_such_provider", false);

    // REST settings dispatch masking
    let connectors = wp_get_connectors();
    let mut data: Map<String, Json> = Map::new();
    data.insert(
        "connectors_ai_openai_api_key".into(),
        Json::String("sk-1234567890abcdef".into()),
    );
    data.insert("other".into(), Json::String("unchanged".into()));
    rest_settings_dispatch("/wp/v2/settings", &mut data, &connectors);

    let default_settings = collect_default_connector_settings(&connectors, &["openai"]);
    let mut db_keys = BTreeMap::new();
    db_keys.insert(
        "connectors_ai_openai_api_key".to_string(),
        "sk-test".to_string(),
    );
    let passed_keys = collect_default_keys_for_ai_client(&connectors, &["openai"], &db_keys);

    ctx.hooks().remove("doing_it_wrong_run", "wprs_b10_diw", 20);
    ctx.hooks().remove("wp_connectors_init", "wprs_b10_ci", 20);

    json!({
        "init_fired": *init_fired.lock().unwrap() > 0,
        "keys": keys,
        "has": [has_openai, has_missing],
        "openai_name": openai_name,
        "logos": [logo_empty, logo_missing, logo_outside],
        "mask": [mask_short, mask_long],
        "src": [src_none, src_db],
        "parsed": [parsed_ok, parsed_bad, parsed_empty],
        "creds": [creds_db, creds_none],
        "sanitized": [san_keep_mask, san_clear, san_partial],
        "valid_missing": valid_missing,
        "rest_masked": data.get("connectors_ai_openai_api_key"),
        "rest_other": data.get("other"),
        "default_settings": default_settings,
        "passed_keys": passed_keys,
        "diw": *diw.lock().unwrap(),
    })
}

fn run_feed_tags_compat(ctx: &mut Ctx) -> Result<Json, String> {
    let post = crate::post_template::get_post(ctx, &Value::Int(5))
        .map_err(|e| format!("{e:?}"))?
        .ok_or_else(|| "post 5 missing".to_string())?;
    ctx.feed.post = Some(post.clone());

    let def_feed = String::from_utf8_lossy(&get_default_feed(ctx)).into_owned();
    let cts = [
        String::from_utf8_lossy(&feed_content_type(ctx, "")).into_owned(),
        String::from_utf8_lossy(&feed_content_type(ctx, "rss")).into_owned(),
        String::from_utf8_lossy(&feed_content_type(ctx, "rss2")).into_owned(),
        String::from_utf8_lossy(&feed_content_type(ctx, "rss-http")).into_owned(),
        String::from_utf8_lossy(&feed_content_type(ctx, "atom")).into_owned(),
        String::from_utf8_lossy(&feed_content_type(ctx, "rdf")).into_owned(),
        String::from_utf8_lossy(&feed_content_type(ctx, "custom")).into_owned(),
    ];

    let atom_constructs = [
        prep_atom_text_construct("plain text"),
        prep_atom_text_construct("a &amp; b"),
        prep_atom_text_construct("<b>bold</b>"),
        prep_atom_text_construct("<b>unclosed"),
        prep_atom_text_construct("<b>bad ]]> end"),
    ];

    let title_rss = String::from_utf8_lossy(&the_title_rss(ctx, &post).map_err(|e| e.to_string())?)
        .into_owned();
    let content_feed = String::from_utf8_lossy(
        &the_content_feed(ctx, &post, Some(b"rss2")).map_err(|e| e.to_string())?,
    )
    .into_owned();
    let comments_link =
        String::from_utf8_lossy(&comments_link_feed(ctx, &post).map_err(|e| e.to_string())?)
            .into_owned();
    let comment_author =
        String::from_utf8_lossy(&comment_author_rss(ctx, b"Jane Doe")).into_owned();
    let cat_rss2 = String::from_utf8_lossy(
        &the_category_rss(ctx, &post, Some("rss2")).map_err(|e| e.to_string())?,
    )
    .into_owned();
    let cat_atom = String::from_utf8_lossy(
        &the_category_rss(ctx, &post, Some("atom")).map_err(|e| e.to_string())?,
    )
    .into_owned();
    let cat_rdf = String::from_utf8_lossy(
        &the_category_rss(ctx, &post, Some("rdf")).map_err(|e| e.to_string())?,
    )
    .into_owned();
    let atom_enc = String::from_utf8_lossy(&atom_enclosure(ctx, &post).map_err(|e| e.to_string())?)
        .into_owned();
    let atom_icon_empty = atom_site_icon(None);
    let rss2_icon_empty = rss2_site_icon(None, "Site", "http://example.com");
    let sl = String::from_utf8_lossy(&self_link(ctx).map_err(|e| e.to_string())?).into_owned();

    Ok(json!({
        "default_feed": def_feed,
        "content_types": cts,
        "atom_constructs": atom_constructs,
        "title_rss": title_rss,
        "content_feed": content_feed,
        "comments_link": comments_link,
        "comment_author": comment_author,
        "cat_rss2": cat_rss2,
        "cat_atom": cat_atom,
        "cat_rdf": cat_rdf,
        "atom_enc": atom_enc,
        "icons_empty": [atom_icon_empty, rss2_icon_empty],
        "self_link": sl,
    }))
}
