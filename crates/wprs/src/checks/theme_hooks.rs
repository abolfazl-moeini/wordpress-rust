//! Differential check adapter for all 19 remaining `wp-includes/theme.php` hooks
//! (`theme:tags-theme-hooks`).

use crate::Ctx;
use serde_json::{Value as Json, json};
use std::sync::{Arc, Mutex};
use wprs_hooks::Callback;
use wprs_php::{Key, PhpArray, Value};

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
        "th_paths_and_uris" => {
            // 1. stylesheet
            ctx.hooks.add(
                "stylesheet",
                "wprs_th_ss",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!("{}-ss", a.first().map(s_val).unwrap_or_default()))
                    }),
                    accepted_args: 1,
                },
            );
            let ss = s_bytes(crate::theme_functions::get_stylesheet(ctx)?);
            ctx.hooks.remove("stylesheet", "wprs_th_ss", 20);

            // 2. template
            ctx.hooks.add(
                "template",
                "wprs_th_tpl",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!("{}-tpl", a.first().map(s_val).unwrap_or_default()))
                    }),
                    accepted_args: 1,
                },
            );
            let tpl = s_bytes(crate::theme_functions::get_template(ctx)?);
            ctx.hooks.remove("template", "wprs_th_tpl", 20);

            // 3. theme_root
            let tr_suffix_ok = Arc::new(Mutex::new(false));
            let trs = Arc::clone(&tr_suffix_ok);
            ctx.hooks.add(
                "theme_root",
                "wprs_th_tr",
                20,
                Callback {
                    function: Arc::new(move |_, a| {
                        let v = a.first().map(s_val).unwrap_or_default();
                        *trs.lock().unwrap() = v.ends_with("/wp-content/themes");
                        text("/filtered-theme-root")
                    }),
                    accepted_args: 1,
                },
            );
            let tr = s_bytes(crate::theme_functions::get_theme_root(ctx, b"")?);
            ctx.hooks.remove("theme_root", "wprs_th_tr", 20);

            // 4. theme_root_uri
            ctx.hooks.add(
                "theme_root_uri",
                "wprs_th_tru",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!("{}/tru", a.first().map(s_val).unwrap_or_default()))
                    }),
                    accepted_args: 3,
                },
            );
            let tru = s_bytes(crate::theme_functions::get_theme_root_uri(ctx, b"", b"")?);
            ctx.hooks.remove("theme_root_uri", "wprs_th_tru", 20);

            // 5. stylesheet_directory
            let sd_suffix_ok = Arc::new(Mutex::new(false));
            let sds = Arc::clone(&sd_suffix_ok);
            ctx.hooks.add(
                "stylesheet_directory",
                "wprs_th_sd",
                20,
                Callback {
                    function: Arc::new(move |_, a| {
                        let v = a.first().map(s_val).unwrap_or_default();
                        *sds.lock().unwrap() = v.ends_with("/wp-content/themes/twentytwentyfive");
                        text("/filtered-style-dir")
                    }),
                    accepted_args: 3,
                },
            );
            let sd = s_bytes(crate::theme_functions::get_stylesheet_directory(ctx)?);
            ctx.hooks.remove("stylesheet_directory", "wprs_th_sd", 20);

            // 6. template_directory
            let td_suffix_ok = Arc::new(Mutex::new(false));
            let tds = Arc::clone(&td_suffix_ok);
            ctx.hooks.add(
                "template_directory",
                "wprs_th_td",
                20,
                Callback {
                    function: Arc::new(move |_, a| {
                        let v = a.first().map(s_val).unwrap_or_default();
                        *tds.lock().unwrap() = v.ends_with("/wp-content/themes/twentytwentyfive");
                        text("/filtered-tpl-dir")
                    }),
                    accepted_args: 3,
                },
            );
            let td = s_bytes(crate::theme_functions::get_template_directory(ctx)?);
            ctx.hooks.remove("template_directory", "wprs_th_td", 20);

            // 7. stylesheet_directory_uri
            ctx.hooks.add(
                "stylesheet_directory_uri",
                "wprs_th_sdu",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!("{}/sdu", a.first().map(s_val).unwrap_or_default()))
                    }),
                    accepted_args: 3,
                },
            );
            let sdu = s_bytes(crate::theme_functions::get_stylesheet_directory_uri(ctx)?);
            ctx.hooks
                .remove("stylesheet_directory_uri", "wprs_th_sdu", 20);

            // 8. template_directory_uri
            ctx.hooks.add(
                "template_directory_uri",
                "wprs_th_tdu",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!("{}/tdu", a.first().map(s_val).unwrap_or_default()))
                    }),
                    accepted_args: 3,
                },
            );
            let tdu = s_bytes(crate::theme_functions::get_template_directory_uri(ctx)?);
            ctx.hooks
                .remove("template_directory_uri", "wprs_th_tdu", 20);

            // 9. stylesheet_uri
            ctx.hooks.add(
                "stylesheet_uri",
                "wprs_th_su",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!(
                            "{}?su=1",
                            a.first().map(s_val).unwrap_or_default()
                        ))
                    }),
                    accepted_args: 2,
                },
            );
            let su = s_bytes(crate::theme_functions::get_stylesheet_uri(ctx)?);
            ctx.hooks.remove("stylesheet_uri", "wprs_th_su", 20);

            // 10. locale_stylesheet_uri
            ctx.hooks.add(
                "locale_stylesheet_uri",
                "wprs_th_lsu",
                20,
                Callback {
                    function: Arc::new(|_, _| text("http://example.test/locale.css")),
                    accepted_args: 2,
                },
            );
            let lsu = s_bytes(crate::theme_functions::get_locale_stylesheet_uri(ctx)?);
            ctx.hooks.remove("locale_stylesheet_uri", "wprs_th_lsu", 20);

            Ok(json!({
                "stylesheet": ss,
                "template": tpl,
                "theme_root": tr,
                "theme_root_suffix_ok": *tr_suffix_ok.lock().unwrap(),
                "theme_root_uri": tru,
                "stylesheet_directory": sd,
                "stylesheet_dir_suffix_ok": *sd_suffix_ok.lock().unwrap(),
                "template_directory": td,
                "template_dir_suffix_ok": *td_suffix_ok.lock().unwrap(),
                "stylesheet_directory_uri": sdu,
                "template_directory_uri": tdu,
                "stylesheet_uri": su,
                "locale_stylesheet_uri": lsu,
            }))
        }
        "th_validation_editor_starter_cache" => {
            // 11. editor_stylesheets
            ctx.hooks.add(
                "editor_stylesheets",
                "wprs_th_es",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        let mut arr = match a.first() {
                            Some(Value::Array(m)) => m.clone(),
                            _ => PhpArray::new(),
                        };
                        let next = arr.iter().count() as i64;
                        arr.insert(Key::Int(next), text("http://example.test/ed.css"));
                        Value::Array(arr)
                    }),
                    accepted_args: 1,
                },
            );
            let es_val = crate::theme_functions::get_editor_stylesheets(ctx)?;
            ctx.hooks.remove("editor_stylesheets", "wprs_th_es", 20);
            let es_has_ed = match es_val {
                Value::Array(arr) => arr
                    .iter()
                    .any(|(_, v)| s_val(v) == "http://example.test/ed.css"),
                _ => false,
            };

            // 12. get_theme_starter_content
            ctx.hooks.add(
                "get_theme_starter_content",
                "wprs_th_sc",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        let mut arr = match a.first() {
                            Some(Value::Array(m)) => m.clone(),
                            _ => PhpArray::new(),
                        };
                        let mut opts = PhpArray::new();
                        opts.insert(Key::from_bytes(b"blogname".to_vec()), text("StarterSite"));
                        arr.insert(Key::from_bytes(b"options".to_vec()), Value::Array(opts));
                        Value::Array(arr)
                    }),
                    accepted_args: 2,
                },
            );
            let sc_val = crate::starter_content::get_theme_starter_content(ctx)?;
            ctx.hooks
                .remove("get_theme_starter_content", "wprs_th_sc", 20);
            let sc_blogname = match sc_val {
                Value::Array(arr) => match arr.get(&Key::from_bytes(b"options".to_vec())) {
                    Some(Value::Array(opts)) => opts
                        .get(&Key::from_bytes(b"blogname".to_vec()))
                        .map(s_val)
                        .unwrap_or_default(),
                    _ => String::new(),
                },
                _ => String::new(),
            };

            // 13. validate_current_theme
            let vct_seen = Arc::new(Mutex::new(false));
            let vcts = Arc::clone(&vct_seen);
            ctx.hooks.add(
                "validate_current_theme",
                "wprs_th_vct",
                20,
                Callback {
                    function: Arc::new(move |_, _| {
                        *vcts.lock().unwrap() = true;
                        Value::Bool(false)
                    }),
                    accepted_args: 1,
                },
            );
            let vct_res = crate::theme_functions::validate_current_theme(ctx)?;
            ctx.hooks
                .remove("validate_current_theme", "wprs_th_vct", 20);

            // 14. validate_theme_requirements
            let vtr_seen = Arc::new(Mutex::new(String::new()));
            let vtrs = Arc::clone(&vtr_seen);
            ctx.hooks.add(
                "validate_theme_requirements",
                "wprs_th_vtr",
                20,
                Callback {
                    function: Arc::new(move |_, a| {
                        *vtrs.lock().unwrap() = a.get(1).map(s_val).unwrap_or_default();
                        Value::Bool(true)
                    }),
                    accepted_args: 2,
                },
            );
            let vtr_res =
                crate::theme_functions::validate_theme_requirements(ctx, "twentytwentyfive")?
                    .to_bool();
            ctx.hooks
                .remove("validate_theme_requirements", "wprs_th_vtr", 20);

            // 15. wp_cache_themes_persistently
            let ctp_context = Arc::new(Mutex::new(String::new()));
            let ctpc = Arc::clone(&ctp_context);
            ctx.hooks.add(
                "wp_cache_themes_persistently",
                "wprs_th_ctp",
                20,
                Callback {
                    function: Arc::new(move |_, a| {
                        *ctpc.lock().unwrap() = a.get(1).map(s_val).unwrap_or_default();
                        Value::Bool(false)
                    }),
                    accepted_args: 2,
                },
            );
            let dirs = crate::theme_functions::search_theme_directories(ctx)?;
            ctx.hooks
                .remove("wp_cache_themes_persistently", "wprs_th_ctp", 20);
            let has_tt5 = dirs
                .get(&Key::from_bytes(b"twentytwentyfive".to_vec()))
                .is_some();

            Ok(json!({
                "es_has_ed": es_has_ed,
                "sc_blogname": sc_blogname,
                "vct_seen": *vct_seen.lock().unwrap(),
                "vct_res": vct_res,
                "vtr_seen": vtr_seen.lock().unwrap().clone(),
                "vtr_res": vtr_res,
                "ctp_context": ctp_context.lock().unwrap().clone(),
                "has_tt5": has_tt5,
            }))
        }
        "th_switch_and_css" => {
            // 16. wp_get_custom_css
            ctx.hooks.add(
                "wp_get_custom_css",
                "wprs_th_gcc",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        text(&format!(
                            "{}/*GCC:{}*/",
                            a.first().map(s_val).unwrap_or_default(),
                            a.get(1).map(s_val).unwrap_or_default()
                        ))
                    }),
                    accepted_args: 2,
                },
            );
            let custom_css = s_bytes(
                wprs_theme::classic::head::wp_get_custom_css(ctx, "twentytwentyfive", true)
                    .map_err(|e| format!("{e}"))?,
            );
            ctx.hooks.remove("wp_get_custom_css", "wprs_th_gcc", 20);

            // 17. update_custom_css_data
            ctx.hooks.add(
                "update_custom_css_data",
                "wprs_th_uccd",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        let mut arr = match a.first() {
                            Some(Value::Array(m)) => m.clone(),
                            _ => PhpArray::new(),
                        };
                        let css = arr
                            .get(&Key::from_bytes(b"css".to_vec()))
                            .map(s_val)
                            .unwrap_or_default();
                        arr.insert(
                            Key::from_bytes(b"css".to_vec()),
                            text(&format!("{css}/*UCCD*/")),
                        );
                        Value::Array(arr)
                    }),
                    accepted_args: 2,
                },
            );
            let mut css_args = PhpArray::new();
            css_args.insert(
                Key::from_bytes(b"stylesheet".to_vec()),
                text("wprs-css-test"),
            );
            css_args.insert(Key::from_bytes(b"preprocessed".to_vec()), text("pre"));
            let css_post_val =
                crate::theme_functions::wp_update_custom_css_post(ctx, b"body{}", &css_args)?;
            let css_post_id = match &css_post_val {
                Value::Object { properties, .. } | Value::Array(properties) => properties
                    .get(&Key::from_bytes(b"ID".to_vec()))
                    .map_or(0, Value::to_int),
                other => other.to_int(),
            };
            ctx.hooks
                .remove("update_custom_css_data", "wprs_th_uccd", 20);
            let css_saved = wprs_query::cache::get_post(ctx, css_post_id)
                .map_err(|e| format!("{e}"))?
                .map(|row| s_bytes(wprs_feeds::content::field(&row, "post_content")))
                .unwrap_or_default();
            let _ = wprs_rest::wp_delete_post(ctx, css_post_id, true);
            wprs_query::cache::clean_post_cache(ctx, &[css_post_id]);

            // 18. switch_theme, 19. after_switch_theme
            // Snapshot touched options to restore pristine DB state afterwards.
            let opt_names = [
                "theme_mods_twentytwentyfive",
                "theme_switch_menu_locations",
                "current_theme",
                "theme_switched",
                "rewrite_rules",
            ];
            let saved_opts: Vec<(&str, Value)> = opt_names
                .iter()
                .map(|&name| {
                    let v = wprs_options::get(ctx, name, None).unwrap_or(Value::Bool(false));
                    (name, v)
                })
                .collect();

            let sw_name = Arc::new(Mutex::new(String::new()));
            let swn = Arc::clone(&sw_name);
            let asw_name = Arc::new(Mutex::new(String::new()));
            let aswn = Arc::clone(&asw_name);
            ctx.hooks.add(
                "switch_theme",
                "wprs_th_sw",
                20,
                Callback {
                    function: Arc::new(move |_, a| {
                        *swn.lock().unwrap() = a.first().map(s_val).unwrap_or_default();
                        Value::Null
                    }),
                    accepted_args: 3,
                },
            );
            ctx.hooks.add(
                "after_switch_theme",
                "wprs_th_asw",
                20,
                Callback {
                    function: Arc::new(move |_, a| {
                        *aswn.lock().unwrap() = a.first().map(s_val).unwrap_or_default();
                        Value::Null
                    }),
                    accepted_args: 2,
                },
            );
            let sw_res = crate::admin::theme_switch::switch_theme(ctx, "twentytwentyfive", false)
                .and_then(|()| crate::admin::theme_switch::check_theme_switched(ctx));
            ctx.hooks.remove("switch_theme", "wprs_th_sw", 20);
            ctx.hooks.remove("after_switch_theme", "wprs_th_asw", 20);
            for (name, val) in saved_opts {
                if val == Value::Bool(false) {
                    let _ = wprs_options::delete(ctx, name);
                } else {
                    let _ = wprs_options::update(ctx, name, val, &Value::Null);
                }
            }
            sw_res?;

            Ok(json!({
                "custom_css": custom_css,
                "css_saved": css_saved,
                "switch_theme_name": sw_name.lock().unwrap().clone(),
                "after_switch_theme_name": asw_name.lock().unwrap().clone(),
            }))
        }
        other => Err(format!("unknown theme_hooks op: {other}")),
    }
}
