//! Differential check adapter for all 20 remaining `wp-includes/script-loader.php` hooks
//! (`theme:tags-script-loader-hooks`).

use crate::Ctx;
use serde_json::{Value as Json, json};
use std::sync::{Arc, Mutex};
use wprs_hooks::Callback;
use wprs_php::{Key, PhpArray, Value};
use wprs_scripts::loader_functions::{self as slf, RequestKind};
use wprs_scripts::{ConcatSettings, Dependencies, Dependency, Kind, Ver};

fn text(s: &str) -> Value {
    Value::String(s.as_bytes().to_vec())
}

fn s_val(v: &Value) -> String {
    String::from_utf8_lossy(&v.to_string_bytes()).into_owned()
}

fn s_bytes(b: Vec<u8>) -> String {
    String::from_utf8_lossy(&b).into_owned()
}

pub fn run(ctx: &mut Ctx, args: &[Json]) -> Result<Json, String> {
    let sc = args.first().unwrap_or(&Json::Null);
    let op = sc.get("op").and_then(Json::as_str).unwrap_or("");
    match op {
        "sl_tags_and_booleans" => {
            // 1. wp_script_attributes
            ctx.hooks.add(
                "wp_script_attributes",
                "wprs_sl_sa",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        let mut arr = match a.first().cloned() {
                            Some(Value::Array(m)) => m,
                            _ => PhpArray::new(),
                        };
                        arr.insert(Key::from_bytes(b"data-wprs".to_vec()), text("1"));
                        Value::Array(arr)
                    }),
                    accepted_args: 1,
                },
            );
            let script_tag = s_bytes(
                wprs_scripts::wp_get_script_tag(
                    ctx,
                    vec![("src".into(), text("https://example.org/app.js"))],
                )
                .map_err(|e| e.to_string())?,
            );
            ctx.hooks.remove("wp_script_attributes", "wprs_sl_sa", 20);

            // 2. wp_inline_script_attributes
            let inline_data_seen = Arc::new(Mutex::new(String::new()));
            let ids = Arc::clone(&inline_data_seen);
            ctx.hooks.add(
                "wp_inline_script_attributes",
                "wprs_sl_isa",
                20,
                Callback {
                    function: Arc::new(move |_, a| {
                        let mut arr = match a.first().cloned() {
                            Some(Value::Array(m)) => m,
                            _ => PhpArray::new(),
                        };
                        *ids.lock().unwrap() = a.get(1).map(s_val).unwrap_or_default();
                        arr.insert(Key::from_bytes(b"data-inline".to_vec()), text("yes"));
                        Value::Array(arr)
                    }),
                    accepted_args: 2,
                },
            );
            let inline_tag = s_bytes(
                wprs_scripts::wp_get_inline_script_tag(
                    ctx,
                    "console.log(1);",
                    vec![("id".into(), text("inline-js"))],
                )
                .map_err(|e| e.to_string())?,
            );
            ctx.hooks
                .remove("wp_inline_script_attributes", "wprs_sl_isa", 20);

            // 3. script_loader_src (via wp_get_script_polyfill)
            let sls_handle = Arc::new(Mutex::new(String::new()));
            let slsh = Arc::clone(&sls_handle);
            ctx.hooks.add(
                "script_loader_src",
                "wprs_sl_src",
                20,
                Callback {
                    function: Arc::new(move |_, a| {
                        let src = a.first().map(s_val).unwrap_or_default();
                        *slsh.lock().unwrap() = a.get(1).map(s_val).unwrap_or_default();
                        text(&format!("{src}&wprs=1"))
                    }),
                    accepted_args: 2,
                },
            );
            let mut poly_deps =
                Dependencies::new(Kind::Scripts, "https://example.org", "7.1.4", &[]);
            poly_deps.add(Dependency::new(
                "my-poly",
                Some("/wp-includes/js/poly.js"),
                &[],
                Ver::Text("2.0".into()),
                false,
            ));
            let polyfill = wprs_scripts::wp_get_script_polyfill(
                ctx,
                &poly_deps,
                &[("window.Foo".into(), "my-poly".into())],
            )
            .map_err(|e| e.to_string())?;
            ctx.hooks.remove("script_loader_src", "wprs_sl_src", 20);

            // 4. should_load_block_editor_scripts_and_styles
            ctx.hooks.add(
                "should_load_block_editor_scripts_and_styles",
                "wprs_sl_be",
                20,
                Callback {
                    function: Arc::new(|_, _| Value::Bool(true)),
                    accepted_args: 1,
                },
            );
            let load_be =
                crate::script_loader::wp_should_load_block_editor_scripts_and_styles(ctx, None)
                    .to_bool();
            ctx.hooks.remove(
                "should_load_block_editor_scripts_and_styles",
                "wprs_sl_be",
                20,
            );

            // 5. should_load_separate_core_block_assets + 6. should_load_block_assets_on_demand
            ctx.hooks.add(
                "should_load_separate_core_block_assets",
                "wprs_sl_sep",
                20,
                Callback {
                    function: Arc::new(|_, _| Value::Bool(true)),
                    accepted_args: 1,
                },
            );
            let on_demand_in = Arc::new(Mutex::new(false));
            let odi = Arc::clone(&on_demand_in);
            ctx.hooks.add(
                "should_load_block_assets_on_demand",
                "wprs_sl_od",
                20,
                Callback {
                    function: Arc::new(move |_, a| {
                        *odi.lock().unwrap() = a.first().is_some_and(Value::to_bool);
                        Value::Bool(false)
                    }),
                    accepted_args: 1,
                },
            );
            let req = RequestKind::default();
            let sep = slf::wp_should_load_separate_core_block_assets(ctx, req).to_bool();
            let od = slf::wp_should_load_block_assets_on_demand(ctx, req).to_bool();
            ctx.hooks
                .remove("should_load_separate_core_block_assets", "wprs_sl_sep", 20);
            ctx.hooks
                .remove("should_load_block_assets_on_demand", "wprs_sl_od", 20);

            // 7. styles_inline_size_limit
            let limit_seen = Arc::new(Mutex::new(0i64));
            let ls = Arc::clone(&limit_seen);
            ctx.hooks.add(
                "styles_inline_size_limit",
                "wprs_sl_lim",
                20,
                Callback {
                    function: Arc::new(move |_, a| {
                        *ls.lock().unwrap() = a.first().map_or(0, Value::to_int);
                        Value::Int(12345)
                    }),
                    accepted_args: 1,
                },
            );
            let limit_after = slf::wp_styles_inline_size_limit(ctx).to_int();
            ctx.hooks
                .remove("styles_inline_size_limit", "wprs_sl_lim", 20);

            Ok(json!({
                "script_tag": script_tag,
                "inline_tag": inline_tag,
                "inline_data_seen": *inline_data_seen.lock().unwrap(),
                "sls_handle": *sls_handle.lock().unwrap(),
                "polyfill": polyfill,
                "load_be": load_be,
                "sep": sep,
                "od_in": *on_demand_in.lock().unwrap(),
                "od": od,
                "limit_seen": *limit_seen.lock().unwrap(),
                "limit_after": limit_after,
            }))
        }
        "sl_default_scripts_filters" => {
            // 8. bulk_action_observer_ids
            let bao_seen = Arc::new(Mutex::new(String::new()));
            let baos = Arc::clone(&bao_seen);
            ctx.hooks.add(
                "bulk_action_observer_ids",
                "wprs_sl_bao",
                20,
                Callback {
                    function: Arc::new(move |_, a| {
                        let mut arr = match a.first().cloned() {
                            Some(Value::Array(m)) => m,
                            _ => PhpArray::new(),
                        };
                        let ba = arr
                            .get(&Key::from_bytes(b"bulk_action".to_vec()))
                            .map(s_val)
                            .unwrap_or_default();
                        let ch = arr
                            .get(&Key::from_bytes(b"changeit".to_vec()))
                            .map(s_val)
                            .unwrap_or_default();
                        *baos.lock().unwrap() = format!("{ba}|{ch}");
                        arr.insert(Key::from_bytes(b"extra".to_vec()), text("custom_act"));
                        Value::Array(arr)
                    }),
                    accepted_args: 1,
                },
            );
            let bao = slf::wp_default_scripts_bulk_action_observer_ids(ctx);
            ctx.hooks
                .remove("bulk_action_observer_ids", "wprs_sl_bao", 20);
            let bao_extra = match &bao {
                Value::Array(a) => a
                    .get(&Key::from_bytes(b"extra".to_vec()))
                    .map(s_val)
                    .unwrap_or_default(),
                _ => String::new(),
            };

            // 9. heartbeat_settings
            ctx.hooks.add(
                "heartbeat_settings",
                "wprs_sl_hb",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        let mut arr = match a.first().cloned() {
                            Some(Value::Array(m)) => m,
                            _ => PhpArray::new(),
                        };
                        arr.insert(Key::from_bytes(b"wprs_hb".to_vec()), text("ok"));
                        Value::Array(arr)
                    }),
                    accepted_args: 1,
                },
            );
            let hb = slf::wp_default_scripts_heartbeat_settings(ctx);
            ctx.hooks.remove("heartbeat_settings", "wprs_sl_hb", 20);
            let hb_val = match &hb {
                Value::Array(a) => a
                    .get(&Key::from_bytes(b"wprs_hb".to_vec()))
                    .map(s_val)
                    .unwrap_or_default(),
                _ => String::new(),
            };

            // 10. wp_audio_shortcode_library + 11. wp_video_shortcode_library + 12. mejs_settings
            ctx.hooks.add(
                "wp_audio_shortcode_library",
                "wprs_sl_aud",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!("{}-aud", a.first().map(s_val).unwrap_or_default()))
                    }),
                    accepted_args: 1,
                },
            );
            ctx.hooks.add(
                "wp_video_shortcode_library",
                "wprs_sl_vid",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!("{}-vid", a.first().map(s_val).unwrap_or_default()))
                    }),
                    accepted_args: 1,
                },
            );
            let mejs_seen = Arc::new(Mutex::new(String::new()));
            let ms = Arc::clone(&mejs_seen);
            ctx.hooks.add(
                "mejs_settings",
                "wprs_sl_mejs",
                20,
                Callback {
                    function: Arc::new(move |_, a| {
                        let mut arr = match a.first().cloned() {
                            Some(Value::Array(m)) => m,
                            _ => PhpArray::new(),
                        };
                        let cp = arr
                            .get(&Key::from_bytes(b"classPrefix".to_vec()))
                            .map(s_val)
                            .unwrap_or_default();
                        let al = arr
                            .get(&Key::from_bytes(b"audioShortcodeLibrary".to_vec()))
                            .map(s_val)
                            .unwrap_or_default();
                        let vl = arr
                            .get(&Key::from_bytes(b"videoShortcodeLibrary".to_vec()))
                            .map(s_val)
                            .unwrap_or_default();
                        *ms.lock().unwrap() = format!("{cp}|{al}|{vl}");
                        arr.insert(Key::from_bytes(b"custom".to_vec()), text("mejs"));
                        Value::Array(arr)
                    }),
                    accepted_args: 1,
                },
            );
            let mejs = slf::wp_default_scripts_mejs_settings(ctx, b"/wp-includes/js/mediaelement/");
            ctx.hooks
                .remove("wp_audio_shortcode_library", "wprs_sl_aud", 20);
            ctx.hooks
                .remove("wp_video_shortcode_library", "wprs_sl_vid", 20);
            ctx.hooks.remove("mejs_settings", "wprs_sl_mejs", 20);
            let mejs_custom = match &mejs {
                Value::Array(a) => a
                    .get(&Key::from_bytes(b"custom".to_vec()))
                    .map(s_val)
                    .unwrap_or_default(),
                _ => String::new(),
            };

            Ok(json!({
                "bao_seen": *bao_seen.lock().unwrap(),
                "bao_extra": bao_extra,
                "hb_val": hb_val,
                "mejs_seen": *mejs_seen.lock().unwrap(),
                "mejs_custom": mejs_custom,
            }))
        }
        "sl_print_and_enqueue_hooks" => {
            // 13-20: wp_print_scripts, print_head_scripts, print_footer_scripts,
            // wp_print_footer_scripts, wp_enqueue_scripts, print_admin_styles,
            // print_late_styles, enqueue_block_assets.
            let counts = Arc::new(Mutex::new(std::collections::BTreeMap::<String, i64>::new()));
            let bump = |map: &Arc<Mutex<std::collections::BTreeMap<String, i64>>>, k: &str| {
                *map.lock().unwrap().entry(k.to_owned()).or_insert(0) += 1;
            };

            for action in [
                "wp_print_scripts",
                "wp_print_footer_scripts",
                "wp_enqueue_scripts",
                "enqueue_block_assets",
            ] {
                let c = Arc::clone(&counts);
                let name = action.to_owned();
                ctx.hooks.add(
                    action,
                    "wprs_sl_act",
                    20,
                    Callback {
                        function: Arc::new(move |_, _| {
                            bump(&c, &name);
                            Value::Null
                        }),
                        accepted_args: 0,
                    },
                );
            }
            for filter in [
                "print_head_scripts",
                "print_footer_scripts",
                "print_admin_styles",
                "print_late_styles",
            ] {
                let c = Arc::clone(&counts);
                let name = filter.to_owned();
                ctx.hooks.add(
                    filter,
                    "wprs_sl_flt",
                    20,
                    Callback {
                        function: Arc::new(move |_, _| {
                            bump(&c, &name);
                            Value::Bool(false)
                        }),
                        accepted_args: 1,
                    },
                );
            }

            let settings = ConcatSettings {
                concatenate_scripts: false,
                compress_scripts: false,
                compress_css: false,
            };
            let mut scripts = Dependencies::new(Kind::Scripts, "https://example.org", "7.1.4", &[]);
            let mut styles = Dependencies::new(Kind::Styles, "https://example.org", "7.1.4", &[]);
            let mut out = Vec::new();
            wprs_scripts::wp_print_head_scripts(ctx, &mut scripts, &settings, &mut out)
                .map_err(|e| e.to_string())?;
            wprs_scripts::print_footer_scripts(ctx, &mut scripts, &settings, &mut out)
                .map_err(|e| e.to_string())?;
            wprs_scripts::print_admin_styles(ctx, &mut styles, &settings, &mut out)
                .map_err(|e| e.to_string())?;
            wprs_scripts::print_late_styles(ctx, &mut styles, &settings, &mut out)
                .map_err(|e| e.to_string())?;
            slf::wp_print_footer_scripts_action(ctx);
            slf::wp_enqueue_scripts_action(ctx);
            slf::wp_common_block_enqueue_assets(ctx);

            for action in [
                "wp_print_scripts",
                "wp_print_footer_scripts",
                "wp_enqueue_scripts",
                "enqueue_block_assets",
            ] {
                ctx.hooks.remove(action, "wprs_sl_act", 20);
            }
            for filter in [
                "print_head_scripts",
                "print_footer_scripts",
                "print_admin_styles",
                "print_late_styles",
            ] {
                ctx.hooks.remove(filter, "wprs_sl_flt", 20);
            }

            Ok(json!({
                "counts": *counts.lock().unwrap(),
                "out_empty": out.is_empty(),
            }))
        }
        _ => Err(format!("unknown script_loader_hooks op: {op}")),
    }
}
