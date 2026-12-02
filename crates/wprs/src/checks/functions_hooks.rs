//! Differential check adapter for all 16 runtime-triggerable single-site
//! `wp-includes/functions.php` hooks (`theme:tags-functions-hooks`).
//! (`kses_allowed_protocols` is verified separately by `suite:wp_allowed_protocols`,
//! and `get_main_network_id` is multisite-only.)

use crate::Ctx;
use serde_json::{Value as Json, json};
use std::sync::{Arc, Mutex};
use wprs_hooks::Callback;
use wprs_hooks::functions_php::{self as fp, WpDieKind};
use wprs_php::{Key, PhpArray, Value};

fn text(s: &str) -> Value {
    Value::String(s.as_bytes().to_vec())
}

fn s_val(v: &Value) -> String {
    String::from_utf8_lossy(&v.to_string_bytes()).into_owned()
}

/// Valid 1x1 RGB PNG (67 bytes) for `wp_check_filetype_and_ext`.
const TINY_PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90, 0x77, 0x53,
    0xDE, 0x00, 0x00, 0x00, 0x0C, 0x49, 0x44, 0x41, 0x54, 0x08, 0xD7, 0x63, 0xF8, 0xCF, 0xC0, 0x00,
    0x00, 0x03, 0x01, 0x01, 0x00, 0x18, 0xDD, 0x8D, 0xB0, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E,
    0x44, 0xAE, 0x42, 0x60, 0x82,
];

pub fn run(ctx: &mut Ctx, args: &[Json]) -> Result<Json, String> {
    let sc = args.first().unwrap_or(&Json::Null);
    let op = sc.get("op").and_then(Json::as_str).unwrap_or("");
    match op {
        "fn_format_and_headers" => {
            // 1. number_format_i18n
            let nf_seen = Arc::new(Mutex::new(String::new()));
            let nfs = Arc::clone(&nf_seen);
            ctx.hooks.add(
                "number_format_i18n",
                "wprs_fn_nf",
                20,
                Callback {
                    function: Arc::new(move |_, a| {
                        let f = a.first().map(s_val).unwrap_or_default();
                        let n = a.get(1).map(s_val).unwrap_or_default();
                        let d = a.get(2).map(s_val).unwrap_or_default();
                        *nfs.lock().unwrap() = format!("{f}|{n}|{d}");
                        text(&format!("[{f}]"))
                    }),
                    accepted_args: 3,
                },
            );
            let nf_out = s_val(&wprs_formatting::numbers::number_format_i18n(
                ctx,
                &Value::Float(12345.67),
                &Value::Int(2),
            ));
            ctx.hooks.remove("number_format_i18n", "wprs_fn_nf", 20);

            // 2. admin_referrer_policy
            let rp_seen = Arc::new(Mutex::new(String::new()));
            let rps = Arc::clone(&rp_seen);
            ctx.hooks.add(
                "admin_referrer_policy",
                "wprs_fn_rp",
                20,
                Callback {
                    function: Arc::new(move |_, a| {
                        *rps.lock().unwrap() = a.first().map(s_val).unwrap_or_default();
                        text("no-referrer")
                    }),
                    accepted_args: 1,
                },
            );
            let rp_header = String::from_utf8_lossy(&fp::wp_admin_headers(ctx)).into_owned();
            ctx.hooks.remove("admin_referrer_policy", "wprs_fn_rp", 20);

            // 3. do_robotstxt + 4. robots_txt
            wprs_feeds::robots::init(ctx).map_err(|e| e.to_string())?;
            let rtxt_fired = Arc::new(Mutex::new(0i64));
            let rtf = Arc::clone(&rtxt_fired);
            ctx.hooks.add(
                "do_robotstxt",
                "wprs_fn_drt",
                20,
                Callback {
                    function: Arc::new(move |_, _| {
                        *rtf.lock().unwrap() += 1;
                        Value::Null
                    }),
                    accepted_args: 0,
                },
            );
            let rpub_seen = Arc::new(Mutex::new(false));
            let rps2 = Arc::clone(&rpub_seen);
            ctx.hooks.add(
                "robots_txt",
                "wprs_fn_rt",
                20,
                Callback {
                    function: Arc::new(move |_, a| {
                        let base = a.first().map(s_val).unwrap_or_default();
                        *rps2.lock().unwrap() = a.get(1).is_some_and(Value::to_bool);
                        text(&format!("{base}# wprs-robots\n"))
                    }),
                    accepted_args: 2,
                },
            );
            let robots_resp = wprs_feeds::robots::serve(ctx).map_err(|e| e.to_string())?;
            ctx.hooks.remove("do_robotstxt", "wprs_fn_drt", 20);
            ctx.hooks.remove("robots_txt", "wprs_fn_rt", 20);
            ctx.hooks.remove("robots_txt", "WP_Sitemaps::add_robots", 0);

            // 5. do_faviconico
            let fav_fired = Arc::new(Mutex::new(0i64));
            let ff = Arc::clone(&fav_fired);
            ctx.hooks.add(
                "do_faviconico",
                "wprs_fn_fav",
                20,
                Callback {
                    function: Arc::new(move |_, _| {
                        *ff.lock().unwrap() += 1;
                        Value::Null
                    }),
                    accepted_args: 0,
                },
            );
            fp::do_favicon_action(ctx);
            ctx.hooks.remove("do_faviconico", "wprs_fn_fav", 20);

            Ok(json!({
                "nf_out": nf_out,
                "nf_seen": *nf_seen.lock().unwrap(),
                "rp_seen": *rp_seen.lock().unwrap(),
                "rp_header": rp_header,
                "do_robotstxt_count": *rtxt_fired.lock().unwrap(),
                "robots_public": *rpub_seen.lock().unwrap(),
                "robots_body": String::from_utf8_lossy(&robots_resp.body),
                "do_faviconico_count": *fav_fired.lock().unwrap(),
            }))
        }
        "fn_mime_and_filetype" => {
            // 6. mime_types
            ctx.hooks.add(
                "mime_types",
                "wprs_fn_mt",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        let mut arr = match a.first().cloned() {
                            Some(Value::Array(m)) => m,
                            _ => PhpArray::new(),
                        };
                        arr.insert(
                            Key::from_bytes(b"wprs".to_vec()),
                            text("application/x-wprs"),
                        );
                        Value::Array(arr)
                    }),
                    accepted_args: 1,
                },
            );
            let mimes_val = fp::wp_get_mime_types(ctx, wprs_media::mime::MIME_TYPES);
            ctx.hooks.remove("mime_types", "wprs_fn_mt", 20);
            let custom_mime = match &mimes_val {
                Value::Array(a) => a
                    .get(&Key::from_bytes(b"wprs".to_vec()))
                    .map(s_val)
                    .unwrap_or_default(),
                _ => String::new(),
            };
            let jpg_mime = match &mimes_val {
                Value::Array(a) => a
                    .get(&Key::from_bytes(b"jpg|jpeg|jpe".to_vec()))
                    .map(s_val)
                    .unwrap_or_default(),
                _ => String::new(),
            };

            // 7. ext2type
            ctx.hooks.add(
                "ext2type",
                "wprs_fn_e2t",
                20,
                Callback {
                    function: Arc::new(|_, a| {
                        let mut arr = match a.first().cloned() {
                            Some(Value::Array(m)) => m,
                            _ => PhpArray::new(),
                        };
                        let mut custom = PhpArray::new();
                        custom.insert(Key::Int(0), text("wprsx"));
                        arr.insert(
                            Key::from_bytes(b"custom_group".to_vec()),
                            Value::Array(custom),
                        );
                        Value::Array(arr)
                    }),
                    accepted_args: 1,
                },
            );
            let ext_type = fp::wp_ext2type(ctx, b"wprsx", wprs_media::mime::EXT_TYPES)
                .map(|b| String::from_utf8_lossy(&b).into_owned());
            let ext_png = fp::wp_ext2type(ctx, b"png", wprs_media::mime::EXT_TYPES)
                .map(|b| String::from_utf8_lossy(&b).into_owned());
            ctx.hooks.remove("ext2type", "wprs_fn_e2t", 20);

            // 8. getimagesize_mimes_to_exts + 9. wp_check_filetype_and_ext
            let gm_has_png = Arc::new(Mutex::new(false));
            let gmp = Arc::clone(&gm_has_png);
            ctx.hooks.add(
                "getimagesize_mimes_to_exts",
                "wprs_fn_gm",
                20,
                Callback {
                    function: Arc::new(move |_, a| {
                        let mut arr = match a.first().cloned() {
                            Some(Value::Array(m)) => m,
                            _ => PhpArray::new(),
                        };
                        *gmp.lock().unwrap() = arr
                            .get(&Key::from_bytes(b"image/png".to_vec()))
                            .map(s_val)
                            .as_deref()
                            == Some("png");
                        arr.insert(Key::from_bytes(b"image/png".to_vec()), text("gif"));
                        Value::Array(arr)
                    }),
                    accepted_args: 1,
                },
            );
            let cft_seen = Arc::new(Mutex::new(String::new()));
            let cfts = Arc::clone(&cft_seen);
            ctx.hooks.add(
                "wp_check_filetype_and_ext",
                "wprs_fn_cft",
                20,
                Callback {
                    function: Arc::new(move |_, a| {
                        let mut arr = match a.first().cloned() {
                            Some(Value::Array(m)) => m,
                            _ => PhpArray::new(),
                        };
                        let fname = a.get(2).map(s_val).unwrap_or_default();
                        let rm = a.get(4).map(s_val).unwrap_or_default();
                        let pf = arr
                            .get(&Key::from_bytes(b"proper_filename".to_vec()))
                            .map(s_val)
                            .unwrap_or_default();
                        *cfts.lock().unwrap() = format!("{fname}|{rm}|{pf}");
                        arr.insert(
                            Key::from_bytes(b"proper_filename".to_vec()),
                            text("filtered.gif"),
                        );
                        Value::Array(arr)
                    }),
                    accepted_args: 5,
                },
            );
            let checked = fp::wp_check_filetype_and_ext(
                ctx,
                b"virtual.png",
                b"mismatch.jpg",
                None,
                wprs_media::mime::MIME_TYPES,
                false,
                |_| {
                    wprs_media::image::wp_get_image_mime(TINY_PNG)
                        .ok()
                        .flatten()
                },
            );
            ctx.hooks
                .remove("getimagesize_mimes_to_exts", "wprs_fn_gm", 20);
            ctx.hooks
                .remove("wp_check_filetype_and_ext", "wprs_fn_cft", 20);

            let (c_ext, c_type, c_proper) = match &checked {
                Value::Array(a) => (
                    a.get(&Key::from_bytes(b"ext".to_vec()))
                        .map(s_val)
                        .unwrap_or_default(),
                    a.get(&Key::from_bytes(b"type".to_vec()))
                        .map(s_val)
                        .unwrap_or_default(),
                    a.get(&Key::from_bytes(b"proper_filename".to_vec()))
                        .map(s_val)
                        .unwrap_or_default(),
                ),
                _ => (String::new(), String::new(), String::new()),
            };

            Ok(json!({
                "custom_mime": custom_mime,
                "jpg_mime": jpg_mime,
                "ext_type": ext_type,
                "ext_png": ext_png,
                "gm_has_png": *gm_has_png.lock().unwrap(),
                "cft_seen": *cft_seen.lock().unwrap(),
                "checked_ext": c_ext,
                "checked_type": c_type,
                "checked_proper": c_proper,
            }))
        }
        "fn_enclosure_and_wp_die" => {
            // 10. enclosure_links (filter observes extracted links & post_id and returns [] so no HTTP occurs)
            let enc_seen = Arc::new(Mutex::new(Vec::<String>::new()));
            let enc_pid = Arc::new(Mutex::new(0i64));
            let es = Arc::clone(&enc_seen);
            let ep = Arc::clone(&enc_pid);
            ctx.hooks.add(
                "enclosure_links",
                "wprs_fn_enc",
                20,
                Callback {
                    function: Arc::new(move |_, a| {
                        let mut out = Vec::new();
                        if let Some(Value::Array(arr)) = a.first() {
                            for (_, v) in arr.iter() {
                                out.push(s_val(v));
                            }
                        }
                        *es.lock().unwrap() = out;
                        *ep.lock().unwrap() = a.get(1).map_or(0, Value::to_int);
                        Value::Array(PhpArray::new())
                    }),
                    accepted_args: 2,
                },
            );
            let content = b"Listen at https://example.org/media/clip.mp3 and https://example.org/ and https://example.org/?a=1";
            let extracted = wprs_formatting::query_arg::wp_extract_urls(content);
            let filtered_links = fp::do_enclose_filter_links(ctx, 5, &extracted, &[], |u| {
                let parts = wprs_formatting::url_parse::wp_parse_url(u, -1);
                let Value::Array(arr) = parts else {
                    return false;
                };
                if arr.get(&Key::from_bytes(b"query".to_vec())).is_some() {
                    return true;
                }
                if let Some(p) = arr.get(&Key::from_bytes(b"path".to_vec())) {
                    let pb = p.to_string_bytes();
                    return pb != b"/" && !pb.is_empty();
                }
                false
            });
            ctx.hooks.remove("enclosure_links", "wprs_fn_enc", 20);
            let enc_after_count = match filtered_links {
                Value::Array(a) => a.iter().count(),
                _ => 0,
            };

            // 11-16. All 6 wp_die_*_handler hooks
            let kinds = [
                ("default", "wp_die_handler", WpDieKind::Default),
                ("ajax", "wp_die_ajax_handler", WpDieKind::Ajax),
                ("json", "wp_die_json_handler", WpDieKind::Json),
                ("xml", "wp_die_xml_handler", WpDieKind::Xml),
                ("jsonp", "wp_die_jsonp_handler", WpDieKind::Jsonp),
                ("xmlrpc", "wp_die_xmlrpc_handler", WpDieKind::XmlRpc),
            ];
            let mut die_defaults = serde_json::Map::new();
            for (label, hook, kind) in kinds {
                let seen = Arc::new(Mutex::new(String::new()));
                let sc = Arc::clone(&seen);
                ctx.hooks.add(
                    hook,
                    "wprs_fn_die",
                    20,
                    Callback {
                        function: Arc::new(move |_, a| {
                            *sc.lock().unwrap() = a.first().map(s_val).unwrap_or_default();
                            text("wprs_die_noop")
                        }),
                        accepted_args: 1,
                    },
                );
                let chosen = s_val(&fp::wp_die_select_handler(ctx, kind));
                ctx.hooks.remove(hook, "wprs_fn_die", 20);
                die_defaults.insert(
                    label.to_owned(),
                    json!({
                        "default": seen.lock().unwrap().clone(),
                        "chosen": chosen,
                    }),
                );
            }

            Ok(json!({
                "enc_seen": *enc_seen.lock().unwrap(),
                "enc_pid": *enc_pid.lock().unwrap(),
                "enc_after_count": enc_after_count,
                "wp_die": die_defaults,
            }))
        }
        _ => Err(format!("unknown functions_hooks op: {op}")),
    }
}
