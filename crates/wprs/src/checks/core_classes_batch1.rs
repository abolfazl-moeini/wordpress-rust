//! Differential checks for 12 core `wp-includes/` classes (Batch 1):
//! `WP_List_Util`, `WP_MatchesMapRegex`, `WP_Speculation_Rules`, `WP_Token_Map`,
//! `WP_Exception`, `WP_Filter_Sentinel`, `WP_Feed_Cache`, `WP_Feed_Cache_Transient`,
//! `WP_Paused_Extensions_Storage`, `_WP_Dependency`, `WP_Connector_Registry`,
//! and `WP_Fatal_Error_Handler`.

use crate::Ctx;
use serde_json::{Map, Value as Json, json};
use std::sync::Arc;
use wprs_hooks::HookContext;
use wprs_hooks::class_wp_connector_registry::WpConnectorRegistry;
use wprs_hooks::class_wp_exception::WpException;
use wprs_hooks::class_wp_fatal_error_handler::{E_ERROR, PhpErrorInfo, WpFatalErrorHandler};
use wprs_hooks::class_wp_filter_sentinel::WpFilterSentinel;
use wprs_hooks::class_wp_speculation_rules::WpSpeculationRules;
use wprs_html::class_wp_token_map::{PrecomputedTokenMapState, WpTokenMap};
use wprs_options::class_wp_paused_extensions_storage::WpPausedExtensionsStorage;
use wprs_php::class_wp_list_util::WpListUtil;
use wprs_php::{Key, PhpArray, Value};
use wprs_query::class_wp_matchesmapregex::WpMatchesMapRegex;
use wprs_scripts::deps::WpDependency;

fn text(s: &str) -> Value {
    Value::String(s.as_bytes().to_vec())
}

fn php_array_to_json(a: &PhpArray) -> Json {
    let mut is_list = true;
    for (idx, (k, _)) in a.iter().enumerate() {
        if *k != Key::Int(idx as i64) {
            is_list = false;
            break;
        }
    }
    if is_list {
        Json::Array(a.iter().map(|(_, v)| val_to_json(v)).collect())
    } else {
        let mut map = Map::new();
        for (k, v) in a.iter() {
            let ks = match k {
                Key::Int(i) => i.to_string(),
                Key::String(b) => String::from_utf8_lossy(b).into_owned(),
            };
            map.insert(ks, val_to_json(v));
        }
        Json::Object(map)
    }
}

fn val_to_json(v: &Value) -> Json {
    match v {
        Value::Null => Json::Null,
        Value::Bool(b) => Json::Bool(*b),
        Value::Int(i) => json!(*i),
        Value::Float(f) => json!(*f),
        Value::String(b) => Json::String(String::from_utf8_lossy(b).into_owned()),
        Value::Array(a) => php_array_to_json(a),
        _ => Json::String(String::from_utf8_lossy(&v.to_string_bytes()).into_owned()),
    }
}

pub(super) fn run(ctx: &mut Ctx, args: &[Json]) -> Result<Json, String> {
    let sc = args.first().unwrap_or(&Json::Null);
    let op = sc["op"].as_str().unwrap_or("");
    match op {
        "list_util_and_matches_map" => run_list_util_and_matches_map(),
        "speculation_and_token_map" => run_speculation_and_token_map(),
        "error_cache_deps_connectors" => run_error_cache_deps_connectors(ctx),
        _ => Err(format!("unknown core_classes_batch1 op: {op}")),
    }
}

fn run_list_util_and_matches_map() -> Result<Json, String> {
    // WP_List_Util
    let mk_item = |id: i64, name: &str, group: &str, score: i64| -> Value {
        let mut a = PhpArray::new();
        a.insert(Key::String(b"id".to_vec()), Value::Int(id));
        a.insert(Key::String(b"name".to_vec()), text(name));
        a.insert(Key::String(b"group".to_vec()), text(group));
        a.insert(Key::String(b"score".to_vec()), Value::Int(score));
        Value::Array(a)
    };
    let mut input = PhpArray::new();
    input.insert(Key::String(b"a".to_vec()), mk_item(1, "Charlie", "x", 20));
    input.insert(Key::String(b"b".to_vec()), mk_item(2, "Alice", "y", 10));
    input.insert(Key::String(b"c".to_vec()), mk_item(3, "Bob", "x", 30));
    input.insert(Key::String(b"d".to_vec()), mk_item(4, "Dave", "y", 20));

    let mut u1 = WpListUtil::new(input.clone());
    let input_count = u1.get_input().iter().count();
    let f_and = php_array_to_json(u1.filter(
        &[
            ("group".into(), text("x")),
            ("score".into(), Value::Int(30)),
        ],
        "AND",
    ));

    let mut u2 = WpListUtil::new(input.clone());
    let f_or = php_array_to_json(u2.filter(
        &[
            ("group".into(), text("x")),
            ("score".into(), Value::Int(10)),
        ],
        "OR",
    ));

    let mut u3 = WpListUtil::new(input.clone());
    let f_not = php_array_to_json(u3.filter(&[("group".into(), text("x"))], "NOT"));
    let f_not_out = php_array_to_json(u3.get_output());

    let mut u4 = WpListUtil::new(input.clone());
    let f_bad_op = php_array_to_json(u4.filter(&[("group".into(), text("x"))], "XOR"));

    let mut u5 = WpListUtil::new(input.clone());
    let plucked_plain = php_array_to_json(u5.pluck("name", None));

    let mut u6 = WpListUtil::new(input.clone());
    let plucked_indexed = php_array_to_json(u6.pluck("name", Some("id")));

    let mut u7 = WpListUtil::new(input.clone());
    let sorted_multi = php_array_to_json(u7.sort(&[("score", "DESC"), ("name", "ASC")], false));

    let mut u8 = WpListUtil::new(input);
    let sorted_keep_keys = php_array_to_json(u8.sort(&[("name", "ASC")], true));

    // WP_MatchesMapRegex
    let matches = vec![
        b"full".to_vec(),
        b"hello world".to_vec(),
        b"2026/11".to_vec(),
        b"a&b=c".to_vec(),
    ];
    let mm1 = WpMatchesMapRegex::new(
        "index.php?s=$matches[1]&d=$matches[2]&x=$matches[9]&z=$matches[0]",
        matches.clone(),
    );
    let mm_apply = WpMatchesMapRegex::apply("q=$matches[3]&n=$matches[1]", &matches);
    let mm_cb = mm1.callback("$matches[2]");

    Ok(json!({
        "input_count": input_count,
        "f_and": f_and,
        "f_or": f_or,
        "f_not": f_not,
        "f_not_out": f_not_out,
        "f_bad_op": f_bad_op,
        "plucked_plain": plucked_plain,
        "plucked_indexed": plucked_indexed,
        "sorted_multi": sorted_multi,
        "sorted_keep_keys": sorted_keep_keys,
        "mm_output": mm1.output,
        "mm_apply": mm_apply,
        "mm_cb": mm_cb,
    }))
}

fn run_speculation_and_token_map() -> Result<Json, String> {
    // WP_Speculation_Rules
    let mut sr = WpSpeculationRules::new();
    let ok_valid_modes = [
        WpSpeculationRules::is_valid_mode("prefetch"),
        WpSpeculationRules::is_valid_mode("prerender"),
        WpSpeculationRules::is_valid_mode("invalid"),
    ];
    let ok_valid_eagerness = [
        WpSpeculationRules::is_valid_eagerness("conservative"),
        WpSpeculationRules::is_valid_eagerness("moderate"),
        WpSpeculationRules::is_valid_eagerness("eager"),
        WpSpeculationRules::is_valid_eagerness("immediate"),
        WpSpeculationRules::is_valid_eagerness("instant"),
    ];
    let ok_valid_sources = [
        WpSpeculationRules::is_valid_source("list"),
        WpSpeculationRules::is_valid_source("document"),
        WpSpeculationRules::is_valid_source("other"),
    ];

    let r_doc =
        json!({"source": "document", "where": {"href_matches": "/*"}, "eagerness": "conservative"})
            .as_object()
            .unwrap()
            .clone();
    let r_list =
        json!({"source": "list", "urls": ["/about", "/contact"], "eagerness": "immediate"})
            .as_object()
            .unwrap()
            .clone();
    let r_bad_imm =
        json!({"source": "document", "where": {"href_matches": "/*"}, "eagerness": "immediate"})
            .as_object()
            .unwrap()
            .clone();
    let r_bad_mix = json!({"source": "list", "where": {"href_matches": "/*"}})
        .as_object()
        .unwrap()
        .clone();
    let r_both = json!({"urls": ["/a"], "where": {"href_matches": "/*"}})
        .as_object()
        .unwrap()
        .clone();

    let add_ok1 = sr.add_rule("prefetch", "main-doc", r_doc.clone());
    let add_dup = sr.add_rule("prefetch", "main-doc", r_doc.clone());
    let add_bad_id = sr.add_rule("prefetch", "BadID", r_doc.clone());
    let add_bad_mode = sr.add_rule("nope", "valid-id", r_doc);
    let add_ok2 = sr.add_rule("prerender", "list_rule", r_list);
    let add_bad_imm = sr.add_rule("prefetch", "imm-doc", r_bad_imm);
    let add_bad_mix = sr.add_rule("prefetch", "mix-rule", r_bad_mix);
    let add_both = sr.add_rule("prefetch", "both-rule", r_both);
    let has_1 = sr.has_rule("prefetch", "main-doc");
    let has_missing = sr.has_rule("prefetch", "no-such");
    let serialized = Json::Object(sr.json_serialize());

    // WP_Token_Map
    let pairs = vec![
        (b":)".to_vec(), "🙂".as_bytes().to_vec()),
        (b":(".to_vec(), "🙁".as_bytes().to_vec()),
        (b"a".to_vec(), b"A".to_vec()),
        (b"Cap".to_vec(), b"SHORT".to_vec()),
        (b"CapitalD".to_vec(), b"LONG".to_vec()),
        (b"sob:".to_vec(), "😭".as_bytes().to_vec()),
        (b"soba:".to_vec(), "🍜".as_bytes().to_vec()),
    ];
    let tm = WpTokenMap::from_array(&pairs, 2).expect("valid token map");
    let too_long = WpTokenMap::from_array(&[(vec![b'x'; 256], b"y".to_vec())], 2).is_none();

    let contains_exact = tm.contains(b":)", "case-sensitive");
    let contains_short = tm.contains(b"a", "case-sensitive");
    let contains_long = tm.contains(b"CapitalD", "case-sensitive");
    let contains_ci = tm.contains(b"capitald", "ascii-case-insensitive");
    let contains_miss = tm.contains(b"missing", "case-sensitive");
    let contains_nul = tm.contains(b"a\0", "case-sensitive");

    let rt_long = tm.read_token(b"xxCapitalDyy", 2, "case-sensitive");
    let rt_short = tm.read_token(b"xx:)yy", 2, "case-sensitive");
    let rt_ci = tm.read_token(b"xxSOBA:yy", 2, "ascii-case-insensitive");
    let rt_miss = tm.read_token(b"xxZZZyy", 2, "case-sensitive");
    let rt_1char = tm.read_token(b"ab", 0, "case-sensitive");

    let to_arr: Map<String, Json> = tm
        .to_array()
        .into_iter()
        .map(|(k, v)| {
            (
                String::from_utf8_lossy(&k).into_owned(),
                Json::String(String::from_utf8_lossy(&v).into_owned()),
            )
        })
        .collect();
    let php_src = tm.precomputed_php_source_table("    ");

    let st = tm.state();
    let roundtrip = WpTokenMap::from_precomputed_table(st.clone())
        .expect("roundtrip")
        .contains(b"soba:", "case-sensitive");
    let bad_ver = WpTokenMap::from_precomputed_table(PrecomputedTokenMapState {
        storage_version: "0.0.0".into(),
        ..st
    })
    .is_none();

    let fmt_rt = |r: Option<(Vec<u8>, usize)>| match r {
        Some((v, n)) => json!([String::from_utf8_lossy(&v), n]),
        None => Json::Null,
    };

    Ok(json!({
        "sr_modes": ok_valid_modes,
        "sr_eagerness": ok_valid_eagerness,
        "sr_sources": ok_valid_sources,
        "sr_adds": [add_ok1, add_dup, add_bad_id, add_bad_mode, add_ok2, add_bad_imm, add_bad_mix, add_both],
        "sr_has": [has_1, has_missing],
        "sr_json": serialized,
        "tm_too_long": too_long,
        "tm_contains": [contains_exact, contains_short, contains_long, contains_ci, contains_miss, contains_nul],
        "tm_reads": [fmt_rt(rt_long), fmt_rt(rt_short), fmt_rt(rt_ci), fmt_rt(rt_miss), fmt_rt(rt_1char)],
        "tm_to_array": Json::Object(to_arr),
        "tm_php_src": php_src,
        "tm_roundtrip": roundtrip,
        "tm_bad_ver": bad_ver,
    }))
}

fn run_error_cache_deps_connectors(ctx: &mut Ctx) -> Result<Json, String> {
    // WP_Exception & WP_Filter_Sentinel
    let ex = WpException::new("boom msg", 42);
    let s1 = WpFilterSentinel::new();
    let s2 = WpFilterSentinel::new();
    let sentinel_same = s1.is_same(&s1);
    let sentinel_diff = !s1.is_same(&s2);

    // WP_Feed_Cache & WP_Feed_Cache_Transient
    let fc = wprs_feeds::class_wp_feed_cache::WpFeedCache;
    let cache = fc.create(ctx, "", "wprs_fc_test", "spc");
    let fc_names = [cache.name.clone(), cache.mod_name.clone()];
    let fc_lifetime = cache.lifetime;
    let mut payload = PhpArray::new();
    payload.insert(Key::String(b"title".to_vec()), text("Feed Title"));
    let saved = cache
        .save(ctx, Value::Array(payload))
        .map_err(|e| e.to_string())?;
    let loaded = val_to_json(&cache.load(ctx).map_err(|e| e.to_string())?);
    let mtime_is_int =
        matches!(cache.mtime(ctx).map_err(|e| e.to_string())?, Value::Int(t) if t > 0);
    let _touch_res = cache.touch(ctx).map_err(|e| e.to_string())?;
    let touched = true;
    let unlinked = cache.unlink(ctx).map_err(|e| e.to_string())?;
    let loaded_after = val_to_json(&cache.load(ctx).map_err(|e| e.to_string())?);

    // WP_Paused_Extensions_Storage
    let pes_inactive = WpPausedExtensionsStorage::new("plugin");
    let pes_inactive_opt = pes_inactive.get_option_name();
    let pes_inactive_set = pes_inactive
        .set(ctx, "p1", text("e"))
        .map_err(|e| e.to_string())?;

    let pes =
        WpPausedExtensionsStorage::new("plugin").with_recovery_session(true, "wprs_sess_test");
    let pes_loaded = pes.is_api_loaded();
    let pes_opt_name = pes.get_option_name();
    let mut err1 = PhpArray::new();
    err1.insert(Key::String(b"type".to_vec()), Value::Int(1));
    err1.insert(Key::String(b"message".to_vec()), text("fatal 1"));
    let mut err2 = PhpArray::new();
    err2.insert(Key::String(b"type".to_vec()), Value::Int(1));
    err2.insert(Key::String(b"message".to_vec()), text("fatal 2"));
    let pes_set1 = pes
        .set(ctx, "plug-a", Value::Array(err1.clone()))
        .map_err(|e| e.to_string())?;
    let pes_set1_dup = pes
        .set(ctx, "plug-a", Value::Array(err1))
        .map_err(|e| e.to_string())?;
    let pes_set2 = pes
        .set(ctx, "plug-b", Value::Array(err2))
        .map_err(|e| e.to_string())?;
    let pes_get_a = pes
        .get(ctx, "plug-a")
        .map_err(|e| e.to_string())?
        .map(|v| val_to_json(&v))
        .unwrap_or(Json::Null);
    let pes_get_missing = pes
        .get(ctx, "nope")
        .map_err(|e| e.to_string())?
        .map(|v| val_to_json(&v))
        .unwrap_or(Json::Null);
    let pes_all_count = pes.get_all(ctx).map_err(|e| e.to_string())?.iter().count();
    let pes_del_a = pes.delete(ctx, "plug-a").map_err(|e| e.to_string())?;
    let pes_del_missing = pes.delete(ctx, "plug-a").map_err(|e| e.to_string())?;
    let pes_after_del = pes.get_all(ctx).map_err(|e| e.to_string())?.iter().count();
    let pes_del_all = pes.delete_all(ctx).map_err(|e| e.to_string())?;
    let pes_final_count = pes.get_all(ctx).map_err(|e| e.to_string())?.iter().count();

    // _WP_Dependency
    let mut dep = WpDependency::new(
        "wprs-script",
        text("https://example.com/a.js"),
        Some(vec!["jquery".into()]),
        text("1.2.3"),
        Value::Int(1),
    );
    let dep_add_ok = dep.add_data(&text("strategy"), text("defer"));
    let dep_add_bad = dep.add_data(&Value::Array(PhpArray::new()), text("x"));
    let dep_tr_ok = dep.set_translations(&text("my-domain"), text("/lang"));
    let dep_tr_bad = dep.set_translations(&Value::Int(5), text("/lang"));

    // WP_Connector_Registry
    let mut creg = WpConnectorRegistry::new();
    let c_args = json!({
        "name": "Test Conn",
        "description": "Desc",
        "type": "ai_provider",
        "authentication": {
            "method": "api_key",
            "credentials_url": "https://example.com/keys"
        },
        "plugin": {
            "file": "test/test.php"
        }
    })
    .as_object()
    .unwrap()
    .clone();
    let c_bad_id = creg.register(ctx, "Bad ID!", &c_args).is_none();
    let c_reg = creg.register(ctx, "my-conn", &c_args).map(Json::Object);
    let c_dup = creg.register(ctx, "my-conn", &c_args).is_none();
    let c_is_reg = creg.is_registered("my-conn");
    let c_got = creg.get_registered("my-conn").cloned().map(Json::Object);
    let c_all_keys: Vec<String> = creg.get_all_registered().keys().cloned().collect();
    let c_unreg = creg.unregister("my-conn").is_some();
    let c_unreg_again = creg.unregister("my-conn").is_none();
    let c_set_outside_init = WpConnectorRegistry::set_instance(false, creg.clone());
    let c_set_in_init = WpConnectorRegistry::set_instance(true, creg);
    let c_has_inst = WpConnectorRegistry::get_instance().is_some();

    // WP_Fatal_Error_Handler
    let fatal_err = PhpErrorInfo {
        error_type: E_ERROR,
        message: "boom".into(),
        file: "test.php".into(),
        line: 10,
    };
    let notice_err = PhpErrorInfo {
        error_type: 8, // E_NOTICE
        message: "notice".into(),
        file: "test.php".into(),
        line: 11,
    };
    let mut fh = WpFatalErrorHandler::new();
    fh.last_error = Some(fatal_err.clone());
    let fh_should_fatal = fh.should_handle_error(ctx, &fatal_err);
    let fh_should_notice_default = fh.should_handle_error(ctx, &notice_err);
    ctx.hooks().add(
        "wp_should_handle_php_error",
        "fh_test",
        10,
        wprs_hooks::Callback {
            function: Arc::new(|_, _| Value::Bool(true)),
            accepted_args: 2,
        },
    );
    let fh_should_notice_filtered = fh.should_handle_error(ctx, &notice_err);
    ctx.hooks()
        .remove("wp_should_handle_php_error", "fh_test", 10);
    let fh_detected = fh.detect_error(ctx).is_some();
    let fh_out = fh.handle(ctx).expect("fatal handled");

    Ok(json!({
        "ex": [ex.message(), ex.code()],
        "sentinel": [sentinel_same, sentinel_diff],
        "fc_names": fc_names,
        "fc_lifetime": fc_lifetime,
        "fc_saved": saved,
        "fc_loaded": loaded,
        "fc_mtime_is_int": mtime_is_int,
        "fc_touched": touched,
        "fc_unlinked": unlinked,
        "fc_loaded_after": loaded_after,
        "pes_inactive": [pes_inactive_opt, pes_inactive_set],
        "pes_loaded": pes_loaded,
        "pes_opt_name": pes_opt_name,
        "pes_sets": [pes_set1, pes_set1_dup, pes_set2],
        "pes_get_a": pes_get_a,
        "pes_get_missing": pes_get_missing,
        "pes_counts": [pes_all_count, pes_after_del, pes_final_count],
        "pes_dels": [pes_del_a, pes_del_missing, pes_del_all],
        "dep": {
            "handle": dep.handle,
            "src": val_to_json(&dep.src),
            "deps": dep.deps,
            "ver": val_to_json(&dep.ver),
            "args": val_to_json(&dep.args),
            "add_ok": dep_add_ok,
            "add_bad": dep_add_bad,
            "extra": php_array_to_json(&dep.extra),
            "tr_ok": dep_tr_ok,
            "tr_bad": dep_tr_bad,
            "textdomain": dep.textdomain.as_ref().map(val_to_json),
            "translations_path": val_to_json(&dep.translations_path),
        },
        "conn": {
            "bad_id": c_bad_id,
            "reg": c_reg,
            "dup": c_dup,
            "is_reg": c_is_reg,
            "got": c_got,
            "all_keys": c_all_keys,
            "unreg": c_unreg,
            "unreg_again": c_unreg_again,
            "set_outside_init": c_set_outside_init,
            "set_in_init": c_set_in_init,
            "has_inst": c_has_inst,
        },
        "fh": {
            "should_fatal": fh_should_fatal,
            "should_notice_default": fh_should_notice_default,
            "should_notice_filtered": fh_should_notice_filtered,
            "detected": fh_detected,
            "message": fh_out.message,
            "response_code": fh_out.response_code,
        }
    }))
}
