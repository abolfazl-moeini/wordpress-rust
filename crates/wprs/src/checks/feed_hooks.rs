//! Differential check adapter for all 22 `wp-includes/feed.php` hooks
//! (`theme:tags-feed-hooks`).

use crate::Ctx;
use serde_json::{Value as Json, json};
use std::sync::{Arc, Mutex};
use wprs_feeds::rss2::{self, FeedKind};
use wprs_hooks::Callback;
use wprs_php::{PhpArray, Value};

fn text(s: &str) -> Value {
    Value::String(s.as_bytes().to_vec())
}

fn s_bytes(b: Vec<u8>) -> String {
    String::from_utf8_lossy(&b).into_owned()
}

pub fn run(ctx: &mut Ctx, args: &[Json]) -> Result<Json, String> {
    let query = ctx
        .theme
        .main
        .clone()
        .ok_or_else(|| "missing main query".to_owned())?;
    let sc = args.first().unwrap_or(&Json::Null);
    let op = sc.get("op").and_then(Json::as_str).unwrap_or("");
    match op {
        "feed_bloginfo_and_meta" => {
            let add_suffix = |ctx: &mut Ctx, hook: &str, id: &str, suffix: &'static str| {
                ctx.hooks.add(
                    hook,
                    id,
                    20,
                    Callback {
                        function: Arc::new(move |_, a| {
                            let base = a
                                .first()
                                .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                                .unwrap_or_default();
                            text(&format!("{base}{suffix}"))
                        }),
                        accepted_args: 2,
                    },
                );
            };
            add_suffix(ctx, "get_bloginfo_rss", "wprs_fh_gbr", " [GBR]");
            add_suffix(ctx, "bloginfo_rss", "wprs_fh_br", " [BR]");
            add_suffix(ctx, "get_wp_title_rss", "wprs_fh_gwtr", " [GWTR]");
            add_suffix(ctx, "wp_title_rss", "wprs_fh_wtr", " [WTR]");
            add_suffix(ctx, "self_link", "wprs_fh_sl", "#self");
            add_suffix(ctx, "get_feed_build_date", "wprs_fh_gbd", " [GBD]");
            add_suffix(ctx, "feed_content_type", "wprs_fh_fct", ";x=1");
            ctx.hooks.add(
                "default_feed",
                "wprs_fh_df",
                20,
                Callback {
                    function: Arc::new(|_, _| text("atom")),
                    accepted_args: 1,
                },
            );

            let gbr = s_bytes(rss2::get_bloginfo_rss(ctx, "name").map_err(|e| e.to_string())?);
            let br = s_bytes(rss2::bloginfo_rss(ctx, "name").map_err(|e| e.to_string())?);
            let def_atom = s_bytes(rss2::get_default_feed(ctx));
            ctx.hooks.remove("default_feed", "wprs_fh_df", 20);
            ctx.hooks.add(
                "default_feed",
                "wprs_fh_df_rss",
                20,
                Callback {
                    function: Arc::new(|_, _| text("rss")),
                    accepted_args: 1,
                },
            );
            let def_rss_maps_rss2 = s_bytes(rss2::get_default_feed(ctx));
            ctx.hooks.remove("default_feed", "wprs_fh_df_rss", 20);

            let doc_title =
                wprs_theme::page::feed_document_title(ctx, &query).map_err(|e| e.to_string())?;
            ctx.feed.document_title = Some(doc_title);
            let gwtr = s_bytes(
                rss2::get_wp_title_rss(ctx, &query, b"&#8211;").map_err(|e| e.to_string())?,
            );
            let wtr =
                s_bytes(rss2::wp_title_rss(ctx, &query, b"&#8211;").map_err(|e| e.to_string())?);
            let sl = s_bytes(rss2::self_link(ctx).map_err(|e| e.to_string())?);
            let gbd = s_bytes(
                rss2::get_feed_build_date(ctx, &query, "Y-m-d").map_err(|e| e.to_string())?,
            );
            let fct_rss2 = s_bytes(rss2::feed_content_type(ctx, FeedKind::Rss2));
            let fct_atom = s_bytes(rss2::feed_content_type(ctx, FeedKind::Atom));

            ctx.hooks.remove("get_bloginfo_rss", "wprs_fh_gbr", 20);
            ctx.hooks.remove("bloginfo_rss", "wprs_fh_br", 20);
            ctx.hooks.remove("get_wp_title_rss", "wprs_fh_gwtr", 20);
            ctx.hooks.remove("wp_title_rss", "wprs_fh_wtr", 20);
            ctx.hooks.remove("self_link", "wprs_fh_sl", 20);
            ctx.hooks.remove("get_feed_build_date", "wprs_fh_gbd", 20);
            ctx.hooks.remove("feed_content_type", "wprs_fh_fct", 20);

            Ok(json!({
                "gbr": gbr,
                "br": br,
                "def_atom": def_atom,
                "def_rss_maps_rss2": def_rss_maps_rss2,
                "gwtr": gwtr,
                "wtr": wtr,
                "sl": sl,
                "gbd": gbd,
                "fct_rss2": fct_rss2,
                "fct_atom": fct_atom,
            }))
        }
        "feed_post_and_enclosure" => {
            let post = query
                .posts
                .first()
                .cloned()
                .ok_or_else(|| "missing post in feed_hooks query".to_owned())?;
            let add_suffix = |ctx: &mut Ctx, hook: &str, id: &str, suffix: &'static str| {
                ctx.hooks.add(
                    hook,
                    id,
                    20,
                    Callback {
                        function: Arc::new(move |_, a| {
                            let base = a
                                .first()
                                .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                                .unwrap_or_default();
                            text(&format!("{base}{suffix}"))
                        }),
                        accepted_args: 2,
                    },
                );
            };
            add_suffix(ctx, "the_title_rss", "wprs_fh_ttr", " [TTR]");
            add_suffix(ctx, "the_content", "wprs_fh_tc", " [TC]");
            add_suffix(ctx, "the_content_feed", "wprs_fh_tcf", " [TCF]");
            add_suffix(ctx, "the_excerpt_rss", "wprs_fh_ter", " [TER]");
            add_suffix(ctx, "the_permalink_rss", "wprs_fh_tpr", "#perm");
            add_suffix(ctx, "comments_link_feed", "wprs_fh_clf", "#clf");
            add_suffix(ctx, "the_category_rss", "wprs_fh_tcr", "<!--TCR-->");
            add_suffix(ctx, "rss_enclosure", "wprs_fh_re", "<!--RE-->");
            add_suffix(ctx, "atom_enclosure", "wprs_fh_ae", "<!--AE-->");

            let ttr = s_bytes(
                wprs_feeds::content::get_the_title_rss(ctx, &post).map_err(|e| e.to_string())?,
            );
            let tcf = s_bytes(
                wprs_feeds::content::get_the_content_feed(ctx, &post, b"rss2")
                    .map_err(|e| e.to_string())?,
            );
            let ter = s_bytes(
                wprs_feeds::content::the_excerpt_rss(ctx, &post).map_err(|e| e.to_string())?,
            );
            let tpr = s_bytes(rss2::the_permalink_rss(ctx, &post).map_err(|e| e.to_string())?);
            let clf = s_bytes(rss2::comments_link_feed(ctx, &post).map_err(|e| e.to_string())?);
            let tcr =
                s_bytes(rss2::categories(ctx, &post, FeedKind::Rss2).map_err(|e| e.to_string())?);

            // Temporarily seed enclosure postmeta on post 5, render rss/atom enclosures, then remove.
            let prefix = ctx.database.prefix().to_owned();
            let enc_val = "https://example.com/audio.mp3\n12345\naudio/mpeg";
            ctx.database
                .query_rows(
                    &mut ctx.connection,
                    &format!(
                        "INSERT INTO {prefix}postmeta (post_id, meta_key, meta_value) VALUES (5, 'enclosure', '{enc_val}')"
                    ),
                )
                .map_err(|e| e.to_string())?;
            let _ = ctx.cache.delete(&Value::Int(5), b"post_meta");
            let re = rss2::rss_enclosure(ctx, &post).map(s_bytes);
            let ae = rss2::atom_enclosure(ctx, &post).map(s_bytes);
            let _ = ctx.database.query_rows(
                &mut ctx.connection,
                &format!(
                    "DELETE FROM {prefix}postmeta WHERE post_id = 5 AND meta_key = 'enclosure' AND meta_value = '{enc_val}'"
                ),
            );
            let _ = ctx.cache.delete(&Value::Int(5), b"post_meta");
            let re = re.map_err(|e| e.to_string())?;
            let ae = ae.map_err(|e| e.to_string())?;

            ctx.hooks.remove("the_title_rss", "wprs_fh_ttr", 20);
            ctx.hooks.remove("the_content", "wprs_fh_tc", 20);
            ctx.hooks.remove("the_content_feed", "wprs_fh_tcf", 20);
            ctx.hooks.remove("the_excerpt_rss", "wprs_fh_ter", 20);
            ctx.hooks.remove("the_permalink_rss", "wprs_fh_tpr", 20);
            ctx.hooks.remove("comments_link_feed", "wprs_fh_clf", 20);
            ctx.hooks.remove("the_category_rss", "wprs_fh_tcr", 20);
            ctx.hooks.remove("rss_enclosure", "wprs_fh_re", 20);
            ctx.hooks.remove("atom_enclosure", "wprs_fh_ae", 20);

            Ok(json!({
                "ttr": ttr,
                "tcf": tcf,
                "ter": ter,
                "tpr": tpr,
                "clf": clf,
                "tcr": tcr,
                "re": re,
                "ae": ae,
            }))
        }
        "feed_comment_and_fetch" => {
            let comment = wprs_theme::comments::get_comment(ctx, 1)
                .map_err(|e| format!("{e}"))?
                .ok_or_else(|| "fixture comment 1 missing".to_owned())?;
            let raw_link =
                wprs_theme::comments::comment_link(ctx, &comment).map_err(|e| format!("{e}"))?;
            let raw_author =
                wprs_theme::comments::comment_author(ctx, &comment).map_err(|e| format!("{e}"))?;
            let raw_text = wprs_theme::comment_tags::get_comment_text(
                ctx,
                &comment,
                Value::Array(PhpArray::new()),
            )
            .map_err(|e| format!("{e}"))?;

            let add_suffix = |ctx: &mut Ctx, hook: &str, id: &str, suffix: &'static str| {
                ctx.hooks.add(
                    hook,
                    id,
                    20,
                    Callback {
                        function: Arc::new(move |_, a| {
                            let base = a
                                .first()
                                .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                                .unwrap_or_default();
                            text(&format!("{base}{suffix}"))
                        }),
                        accepted_args: 1,
                    },
                );
            };
            add_suffix(ctx, "comment_link", "wprs_fh_cl", "#cl");
            add_suffix(ctx, "comment_author_rss", "wprs_fh_car", " [CAR]");
            add_suffix(ctx, "comment_text_rss", "wprs_fh_ctr", " [CTR]");

            let cl = s_bytes(rss2::comment_link(ctx, &raw_link).map_err(|e| e.to_string())?);
            let car = s_bytes(rss2::get_comment_author_rss(ctx, &raw_author));
            let ctr = s_bytes(rss2::comment_text_rss(ctx, &raw_text));

            ctx.hooks.remove("comment_link", "wprs_fh_cl", 20);
            ctx.hooks.remove("comment_author_rss", "wprs_fh_car", 20);
            ctx.hooks.remove("comment_text_rss", "wprs_fh_ctr", 20);

            // fetch_feed hooks: wp_feed_cache_transient_lifetime & wp_feed_options
            let lifetime_seen = Arc::new(Mutex::new(Vec::<i64>::new()));
            let ls = Arc::clone(&lifetime_seen);
            ctx.hooks.add(
                "wp_feed_cache_transient_lifetime",
                "wprs_fh_life",
                20,
                Callback {
                    function: Arc::new(move |_, a| {
                        let v = a.first().map(Value::to_int).unwrap_or(0);
                        if let Ok(mut g) = ls.lock() {
                            g.push(v);
                        }
                        Value::Int(1800)
                    }),
                    accepted_args: 2,
                },
            );
            let options_fired = Arc::new(Mutex::new(0i64));
            let of = Arc::clone(&options_fired);
            ctx.hooks.add(
                "wp_feed_options",
                "wprs_fh_opts",
                20,
                Callback {
                    function: Arc::new(move |_, _| {
                        if let Ok(mut g) = of.lock() {
                            *g += 1;
                        }
                        Value::Null
                    }),
                    accepted_args: 2,
                },
            );
            let lifetime_out = rss2::feed_cache_transient_lifetime(ctx, b"");
            rss2::dispatch_wp_feed_options(ctx, Value::Null, b"");
            ctx.hooks
                .remove("wp_feed_cache_transient_lifetime", "wprs_fh_life", 20);
            ctx.hooks.remove("wp_feed_options", "wprs_fh_opts", 20);

            Ok(json!({
                "cl": cl,
                "car": car,
                "ctr": ctr,
                "lifetime_seen": lifetime_seen.lock().unwrap_or_else(|e| e.into_inner()).clone(),
                "lifetime_out": lifetime_out,
                "options_fired": *options_fired.lock().unwrap_or_else(|e| e.into_inner()),
            }))
        }
        other => Err(format!("unknown feed_hooks op: {other}")),
    }
}
