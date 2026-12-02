//! Differential check adapter for all 20 remaining `wp-includes/formatting.php` hooks
//! (`theme:tags-formatting-hooks`).

use crate::Ctx;
use serde_json::{Value as Json, json};
use std::sync::{Arc, Mutex};
use wprs_hooks::Callback;
use wprs_php::{Key, PhpArray, Value};

fn text(s: &str) -> Value {
    Value::String(s.as_bytes().to_vec())
}

fn s_val(v: Value) -> String {
    String::from_utf8_lossy(&v.to_string_bytes()).into_owned()
}

fn s_bytes(b: Vec<u8>) -> String {
    String::from_utf8_lossy(&b).into_owned()
}

pub fn run(ctx: &mut Ctx, args: &[Json]) -> Result<Json, String> {
    let sc = args.first().unwrap_or(&Json::Null);
    let op = sc.get("op").and_then(Json::as_str).unwrap_or("");
    match op {
        "formatting_escaping_and_sanitize" => {
            let add_suffix = |ctx: &mut Ctx, hook: &str, id: &str, suffix: &'static str| {
                ctx.hooks.add(
                    hook,
                    id,
                    20,
                    Callback {
                        function: Arc::new(move |_, a| {
                            let base = a.first().cloned().map(s_val).unwrap_or_default();
                            text(&format!("{base}{suffix}"))
                        }),
                        accepted_args: 2,
                    },
                );
            };
            add_suffix(ctx, "attribute_escape", "wprs_fm_ae", "[AE]");
            add_suffix(ctx, "js_escape", "wprs_fm_je", "[JE]");
            add_suffix(ctx, "esc_textarea", "wprs_fm_et", "[ET]");
            add_suffix(ctx, "esc_xml", "wprs_fm_ex", "[EX]");
            add_suffix(ctx, "tag_escape", "wprs_fm_te", "[TE]");
            add_suffix(ctx, "sanitize_locale_name", "wprs_fm_sln", "[SLN]");
            add_suffix(ctx, "sanitize_mime_type", "wprs_fm_smt", "[SMT]");

            let se_contexts: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
            let se_c = Arc::clone(&se_contexts);
            ctx.hooks.add(
                "sanitize_email",
                "wprs_fm_se",
                20,
                Callback {
                    function: Arc::new(move |_, a| {
                        let c = a
                            .get(2)
                            .map(|v| match v {
                                Value::Null => "null".to_owned(),
                                other => s_val(other.clone()),
                            })
                            .unwrap_or_else(|| "null".to_owned());
                        se_c.lock().unwrap().push(c);
                        let base = a.first().cloned().map(s_val).unwrap_or_default();
                        text(&format!("{base}[SE]"))
                    }),
                    accepted_args: 3,
                },
            );

            let ie_contexts: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
            let ie_c = Arc::clone(&ie_contexts);
            ctx.hooks.add(
                "is_email",
                "wprs_fm_ie",
                20,
                Callback {
                    function: Arc::new(move |_, a| {
                        let c = a
                            .get(2)
                            .map(|v| match v {
                                Value::Null => "null".to_owned(),
                                other => s_val(other.clone()),
                            })
                            .unwrap_or_else(|| "null".to_owned());
                        ie_c.lock().unwrap().push(c);
                        match a.first() {
                            Some(Value::String(s)) => {
                                text(&format!("{}[IE]", String::from_utf8_lossy(s)))
                            }
                            _ => Value::Bool(false),
                        }
                    }),
                    accepted_args: 3,
                },
            );

            ctx.hooks.add(
                "wp_parse_str",
                "wprs_fm_wps",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        let mut arr = match a.first() {
                            Some(Value::Array(m)) => m.clone(),
                            _ => PhpArray::new(),
                        };
                        arr.insert(Key::from_bytes(b"filtered".to_vec()), text("yes"));
                        Value::Array(arr)
                    }),
                    accepted_args: 1,
                },
            );

            let ae = s_val(
                wprs_formatting::escaping::esc_attr(ctx, b"a<b>\"c").map_err(|e| format!("{e}"))?,
            );
            let je = s_val(
                wprs_formatting::escaping::esc_js(ctx, b"a'b\nc").map_err(|e| format!("{e}"))?,
            );
            let et = s_val(
                wprs_formatting::escaping::esc_textarea(ctx, b"<b>a & \"b\"</b>")
                    .map_err(|e| format!("{e}"))?,
            );
            let ex = s_val(
                wprs_formatting::escaping::esc_xml(ctx, b"a < b & <![CDATA[c]]>")
                    .map_err(|e| format!("{e}"))?,
            );
            let te = s_val(wprs_formatting::strings::tag_escape(ctx, b"Div!@#_1"));
            let sln = s_val(wprs_formatting::strings::sanitize_locale_name(
                ctx, b"en_US!@",
            ));
            let smt = s_val(wprs_formatting::strings::sanitize_mime_type(
                ctx,
                b"image/svg+xml; bad",
            ));
            let se_ok = s_val(wprs_formatting::email::sanitize_email(
                ctx,
                b"user+1@example.com",
            ));
            let se_bad = s_val(wprs_formatting::email::sanitize_email(ctx, b"bad"));
            let ie_ok = match wprs_formatting::email::is_email(ctx, b"user@example.com") {
                Value::Bool(b) => json!(b),
                other => json!(s_val(other)),
            };
            let ie_bad = match wprs_formatting::email::is_email(ctx, b"bad") {
                Value::Bool(b) => json!(b),
                other => json!(s_val(other)),
            };
            let parsed = match wprs_formatting::query_arg::wp_parse_str(ctx, b"a=1&b=two") {
                Value::Array(arr) => {
                    let mut map = serde_json::Map::new();
                    for (k, v) in arr.iter() {
                        let ks = match k {
                            Key::String(s) => String::from_utf8_lossy(s).into_owned(),
                            Key::Int(n) => n.to_string(),
                        };
                        map.insert(ks, json!(s_val(v.clone())));
                    }
                    Json::Object(map)
                }
                _ => Json::Null,
            };

            ctx.hooks.remove("attribute_escape", "wprs_fm_ae", 20);
            ctx.hooks.remove("js_escape", "wprs_fm_je", 20);
            ctx.hooks.remove("esc_textarea", "wprs_fm_et", 20);
            ctx.hooks.remove("esc_xml", "wprs_fm_ex", 20);
            ctx.hooks.remove("tag_escape", "wprs_fm_te", 20);
            ctx.hooks.remove("sanitize_locale_name", "wprs_fm_sln", 20);
            ctx.hooks.remove("sanitize_mime_type", "wprs_fm_smt", 20);
            ctx.hooks.remove("sanitize_email", "wprs_fm_se", 20);
            ctx.hooks.remove("is_email", "wprs_fm_ie", 20);
            ctx.hooks.remove("wp_parse_str", "wprs_fm_wps", 20);

            Ok(json!({
                "ae": ae,
                "je": je,
                "et": et,
                "ex": ex,
                "te": te,
                "sln": sln,
                "smt": smt,
                "se_ok": se_ok,
                "se_bad": se_bad,
                "se_ctx": se_contexts.lock().unwrap().clone(),
                "ie_ok": ie_ok,
                "ie_bad": ie_bad,
                "ie_ctx": ie_contexts.lock().unwrap().clone(),
                "parsed": parsed,
            }))
        }
        "formatting_texturize_and_clickable" => {
            ctx.hooks.add(
                "no_texturize_tags",
                "wprs_fm_ntt",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        let mut arr = match a.first() {
                            Some(Value::Array(m)) => m.clone(),
                            _ => PhpArray::new(),
                        };
                        let next = arr.iter().count() as i64;
                        arr.insert(Key::Int(next), text("mytag"));
                        Value::Array(arr)
                    }),
                    accepted_args: 1,
                },
            );
            ctx.hooks.add(
                "no_texturize_shortcodes",
                "wprs_fm_nts",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        let mut arr = match a.first() {
                            Some(Value::Array(m)) => m.clone(),
                            _ => PhpArray::new(),
                        };
                        let next = arr.iter().count() as i64;
                        arr.insert(Key::Int(next), text("mycode"));
                        Value::Array(arr)
                    }),
                    accepted_args: 1,
                },
            );
            ctx.hooks.add(
                "make_clickable_rel",
                "wprs_fm_mcr",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        let rel = a.first().cloned().map(s_val).unwrap_or_default();
                        let url = a.get(1).cloned().map(s_val).unwrap_or_default();
                        let tag = if url.contains("external.example") {
                            "external"
                        } else {
                            "other"
                        };
                        let joined = if rel.is_empty() {
                            tag.to_owned()
                        } else {
                            format!("{rel} {tag}")
                        };
                        text(&joined)
                    }),
                    accepted_args: 2,
                },
            );

            let tex_tag = s_bytes(
                wprs_formatting::texturize::wptexturize(ctx, b"<mytag>'a'</mytag> 'b'")
                    .map_err(|e| format!("{e}"))?,
            );
            let tex_sc = s_bytes(
                wprs_formatting::texturize::wptexturize(ctx, b"[mycode]'a'[/mycode] 'b'")
                    .map_err(|e| format!("{e}"))?,
            );
            let clickable = s_bytes(
                wprs_feeds::clickable::make_clickable(
                    ctx,
                    b"Visit https://external.example/page today",
                )
                .map_err(|e| e.to_string())?,
            );

            ctx.hooks.remove("no_texturize_tags", "wprs_fm_ntt", 20);
            ctx.hooks
                .remove("no_texturize_shortcodes", "wprs_fm_nts", 20);
            ctx.hooks.remove("make_clickable_rel", "wprs_fm_mcr", 20);

            Ok(json!({
                "tex_tag": tex_tag,
                "tex_sc": tex_sc,
                "clickable": clickable,
            }))
        }
        "formatting_excerpt_and_emoji" => {
            let query = ctx
                .theme
                .main
                .clone()
                .ok_or_else(|| "missing main query".to_owned())?;
            let post = query
                .posts
                .first()
                .cloned()
                .ok_or_else(|| "missing post in formatting_hooks query".to_owned())?;

            let tc_seen: Arc<Mutex<bool>> = Arc::new(Mutex::new(false));
            let tc_s = Arc::clone(&tc_seen);
            ctx.hooks.add(
                "the_content",
                "wprs_fm_tc",
                20,
                Callback {
                    function: Arc::new(move |_, a| {
                        *tc_s.lock().unwrap() = true;
                        let base = a.first().cloned().map(s_val).unwrap_or_default();
                        text(&format!("{base} EXTRA_TC"))
                    }),
                    accepted_args: 1,
                },
            );
            ctx.hooks.add(
                "excerpt_length",
                "wprs_fm_el",
                20,
                Callback {
                    function: Arc::new(|_, _| Value::Int(4)),
                    accepted_args: 1,
                },
            );
            ctx.hooks.add(
                "excerpt_more",
                "wprs_fm_em",
                20,
                Callback {
                    function: Arc::new(|_, _| text(" [MORE]")),
                    accepted_args: 1,
                },
            );
            ctx.hooks.add(
                "wp_trim_excerpt",
                "wprs_fm_wte",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        let base = a.first().cloned().map(s_val).unwrap_or_default();
                        text(&format!("{base} [WTE]"))
                    }),
                    accepted_args: 2,
                },
            );

            let excerpt = s_bytes(
                wprs_feeds::content::get_the_excerpt(ctx, &post).map_err(|e| e.to_string())?,
            );

            ctx.hooks.remove("the_content", "wprs_fm_tc", 20);
            ctx.hooks.remove("excerpt_length", "wprs_fm_el", 20);
            ctx.hooks.remove("excerpt_more", "wprs_fm_em", 20);
            ctx.hooks.remove("wp_trim_excerpt", "wprs_fm_wte", 20);

            // Emoji detection script hooks: emoji_svg_url, emoji_svg_ext, script_loader_src.
            ctx.hooks.add(
                "emoji_svg_url",
                "wprs_fm_esu",
                20,
                Callback {
                    function: Arc::new(|_, _| text("https://cdn.example/emoji/svg/")),
                    accepted_args: 1,
                },
            );
            ctx.hooks.add(
                "emoji_svg_ext",
                "wprs_fm_ese",
                20,
                Callback {
                    function: Arc::new(|_, _| text(".svgz")),
                    accepted_args: 1,
                },
            );
            let sls_handles: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
            let sls_h = Arc::clone(&sls_handles);
            ctx.hooks.add(
                "script_loader_src",
                "wprs_fm_sls",
                20,
                Callback {
                    function: Arc::new(move |_, a| {
                        let src = a.first().cloned().map(s_val).unwrap_or_default();
                        let handle = a.get(1).cloned().map(s_val).unwrap_or_default();
                        sls_h.lock().unwrap().push(handle);
                        text(&format!("{src}&fmt=1"))
                    }),
                    accepted_args: 2,
                },
            );

            let emoji_html =
                s_bytes(wprs_theme::page::emoji_detection_script(ctx).map_err(|e| format!("{e}"))?);

            ctx.hooks.remove("emoji_svg_url", "wprs_fm_esu", 20);
            ctx.hooks.remove("emoji_svg_ext", "wprs_fm_ese", 20);
            ctx.hooks.remove("script_loader_src", "wprs_fm_sls", 20);

            Ok(json!({
                "tc_seen": *tc_seen.lock().unwrap(),
                "excerpt": excerpt,
                "sls_handles": sls_handles.lock().unwrap().clone(),
                "emoji_has_svg_url": emoji_html.contains("https://cdn.example/emoji/svg/"),
                "emoji_has_svg_ext": emoji_html.contains(".svgz"),
                "emoji_has_sls": emoji_html.contains("&fmt=1"),
                "emoji_settings": emoji_html
                    .split("<script id=\"wp-emoji-settings\" type=\"application/json\">\n")
                    .nth(1)
                    .and_then(|s| s.split("\n</script>").next())
                    .unwrap_or("")
                    .to_owned(),
            }))
        }
        other => Err(format!("unknown formatting_hooks op: {other}")),
    }
}
