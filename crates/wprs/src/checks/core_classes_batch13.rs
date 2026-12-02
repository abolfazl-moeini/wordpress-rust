//! Differential check for Slice 48 (`theme:tags-core-classes-batch13`):
//! Part 1 of `wp-includes/deprecated.php` (72 functions + 2 hooks).

use crate::Ctx;
use serde_json::{Value as Json, json};
use std::sync::{Arc, Mutex};
use wprs_hooks::deprecated_part1::{
    PostSnapshot, comments_rss, comments_rss_link, create_user, dropdown_cats,
    get_all_category_ids, get_archives, get_author_link, get_author_name, get_author_rss_link,
    get_category_children, get_category_rss_link, get_catname, get_commentdata, get_linkcatname,
    get_linkobjects, get_linkobjectsbyname, get_linkrating, get_links, get_links_list,
    get_links_withrating, get_linksbyname, get_linksbyname_withrating, get_postdata,
    get_the_author_aim, get_the_author_description, get_the_author_email, get_the_author_firstname,
    get_the_author_icq, get_the_author_id, get_the_author_lastname, get_the_author_login,
    get_the_author_msn, get_the_author_nickname, get_the_author_url, get_the_author_yim,
    link_pages, list_authors, list_cats, next_post, permalink_link, permalink_single_rss,
    previous_post, start_wp, the_author_aim, the_author_description, the_author_email,
    the_author_firstname, the_author_icq, the_author_id, the_author_lastname, the_author_login,
    the_author_msn, the_author_nickname, the_author_url, the_author_yim, the_category_head,
    the_category_id, the_content_rss, user_can_create_draft, user_can_create_post,
    user_can_delete_post, user_can_delete_post_comments, user_can_edit_post,
    user_can_edit_post_comments, user_can_edit_post_date, user_can_edit_user,
    user_can_set_post_date, wp_get_links, wp_get_linksbyname, wp_get_post_cats, wp_list_cats,
    wp_set_post_cats,
};
use wprs_hooks::{Callback, HookContext};
use wprs_php::Value;

fn hook_cb<F>(f: F, accepted_args: i64) -> Callback<Ctx>
where
    F: Fn(&mut Ctx, &[Value]) -> Value + Send + Sync + 'static,
{
    Callback {
        function: Arc::new(f),
        accepted_args,
    }
}

pub fn run(ctx: &mut Ctx, args: &[Json]) -> Result<Json, String> {
    let op = args
        .first()
        .and_then(|v| v.get("op"))
        .and_then(Json::as_str)
        .unwrap_or("");
    match op {
        "deprecated_posts_caps" => run_posts_caps(ctx),
        "deprecated_links_cats" => run_links_cats(ctx),
        "deprecated_authors_rss" => run_authors_rss(ctx),
        other => Err(format!("unknown core_classes_batch13 op: {other}")),
    }
}

fn run_posts_caps(ctx: &mut Ctx) -> Result<Json, String> {
    let dep_seen = Arc::new(Mutex::new(Vec::<String>::new()));
    let ds = dep_seen.clone();
    ctx.hooks().add(
        "deprecated_function_run",
        "wprs_b13_dep",
        20,
        hook_cb(
            move |_ctx, a| {
                if let Some(v) = a.first() {
                    ds.lock()
                        .unwrap()
                        .push(String::from_utf8_lossy(&v.to_string_bytes()).into_owned());
                }
                Value::Null
            },
            3,
        ),
    );

    let p5 = crate::post_template::get_post(ctx, &Value::Int(5))
        .map_err(|e| format!("{e:?}"))?
        .ok_or_else(|| "post 5 missing".to_string())?;
    let col = |name: &str| -> String {
        p5.iter()
            .find(|(k, _)| k == name)
            .and_then(|(_, v)| v.as_deref())
            .map(|b| String::from_utf8_lossy(b).into_owned())
            .unwrap_or_default()
    };
    let p5_id: i64 = col("ID").parse().unwrap_or(5);
    let p5_author: i64 = col("post_author").parse().unwrap_or(1);
    let p5_date = col("post_date");
    let p5_content = col("post_content");
    let p5_excerpt = col("post_excerpt");
    let p5_title = col("post_title");
    let p5_status = col("post_status");
    let p5_cstatus = col("comment_status");
    let p5_pstatus = col("ping_status");
    let p5_pw = col("post_password");
    let p5_toping = col("to_ping");
    let p5_pinged = col("pinged");
    let p5_type = col("post_type");
    let p5_name = col("post_name");
    let snap = PostSnapshot {
        id: p5_id,
        author: p5_author,
        date: &p5_date,
        content: &p5_content,
        excerpt: &p5_excerpt,
        title: &p5_title,
        post_status: &p5_status,
        comment_status: &p5_cstatus,
        ping_status: &p5_pstatus,
        post_password: &p5_pw,
        to_ping: &p5_toping,
        pinged: &p5_pinged,
        post_type: &p5_type,
        post_name: &p5_name,
    };
    let pd = get_postdata(ctx, &snap);
    let mut loop_idx = 0usize;
    start_wp(ctx, &mut loop_idx);
    let p5_cats_val = crate::category_template::get_the_category(ctx, &Value::Int(5))
        .map_err(|e| format!("{e:?}"))?;
    let p5_cat_ids: Vec<i64> = match &p5_cats_val {
        Value::Array(items) => items
            .iter()
            .filter_map(|(_, v)| {
                match v {
                Value::Object { properties, .. } | Value::Array(properties) => properties
                    .iter()
                    .find(|(k, _)| {
                        matches!(k, wprs_php::Key::String(s) if s == b"term_id" || s == b"cat_ID")
                    })
                    .map(|(_, id)| id.to_int()),
                _ => None,
            }
            })
            .collect(),
        _ => Vec::new(),
    };
    let first_cat_id = p5_cat_ids.first().copied().unwrap_or(0);
    let (cat_id, cat_out) = the_category_id(ctx, first_cat_id, false);
    // In WP, `$categories[0]->category_id` is `null` on `WP_Term` (no `category_id` property),
    // and `$previouscat` starts `null`, so `None != None` is false and both calls output empty.
    let mut prev_cat: Option<i64> = None;
    let head1 = the_category_head(ctx, None, "", &mut prev_cat, "[", "]");
    let head2 = the_category_head(ctx, None, "", &mut prev_cat, "[", "]");

    let prev_out = previous_post(ctx, None, "%", "prev: ", "yes");
    let next_out = next_post(ctx, None, "%", "next: ", "yes");

    // Admin user 1 has user_level 10
    let caps = [
        user_can_create_post(ctx, 10),
        user_can_create_draft(ctx, 10),
        user_can_edit_post(ctx, 1, 10, p5_author, 10, &p5_status),
        user_can_delete_post(ctx, 1, 10, p5_author, 10, &p5_status),
        user_can_set_post_date(ctx, 10),
        user_can_edit_post_date(ctx, 1, 10, p5_author, 10, &p5_status),
        user_can_edit_post_comments(ctx, 1, 10, p5_author, 10, &p5_status),
        user_can_delete_post_comments(ctx, 1, 10, p5_author, 10, &p5_status),
        user_can_edit_user(ctx, 1, 10, 1, 10),
    ];

    ctx.hooks()
        .remove("deprecated_function_run", "wprs_b13_dep", 20);
    let mut seen = dep_seen.lock().unwrap().clone();
    seen.sort();
    seen.dedup();

    Ok(json!({
        "pd_id_type": [pd.get("ID").cloned(), pd.get("post_type").cloned(), pd.get("post_status").cloned()],
        "cat_id": [cat_id, cat_out],
        "cat_head": [head1, head2],
        "adj": [prev_out, next_out],
        "caps": caps,
        "seen": seen,
    }))
}

fn run_links_cats(ctx: &mut Ctx) -> Result<Json, String> {
    let dep_seen = Arc::new(Mutex::new(Vec::<String>::new()));
    let ds = dep_seen.clone();
    ctx.hooks().add(
        "deprecated_function_run",
        "wprs_b13_dep2",
        20,
        hook_cb(
            move |_ctx, a| {
                if let Some(v) = a.first() {
                    ds.lock()
                        .unwrap()
                        .push(String::from_utf8_lossy(&v.to_string_bytes()).into_owned());
                }
                Value::Null
            },
            3,
        ),
    );

    let l1 = get_linksbyname(ctx);
    let l2 = wp_get_linksbyname(ctx);
    let l3 = get_linkobjectsbyname(ctx);
    let l4 = get_linkobjects(ctx);
    let l5 = get_linksbyname_withrating(ctx);
    let l6 = get_links_withrating(ctx);
    let l7 = wp_get_links(ctx);
    let l8 = get_links(ctx);

    let lc_seen = Arc::new(Mutex::new(Vec::<String>::new()));
    let lcs = lc_seen.clone();
    ctx.hooks().add(
        "link_category",
        "wprs_b13_lc",
        20,
        hook_cb(
            move |_ctx, a| {
                let s = a
                    .first()
                    .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                    .unwrap_or_default();
                lcs.lock().unwrap().push(s.clone());
                Value::String(format!("{s}!").into_bytes())
            },
            1,
        ),
    );
    let ll = get_links_list(ctx, &[]);
    let ll_filtered = get_links_list(ctx, &[(7, "Blogroll")]);
    ctx.hooks().remove("link_category", "wprs_b13_lc", 20);

    let rating = get_linkrating(ctx, 5);
    let lcat = get_linkcatname(ctx, 0, None);

    let c1 = list_cats(ctx, "");
    let c2 = wp_list_cats(ctx, "");
    let c3 = dropdown_cats(ctx, "");
    let c4 = list_authors(ctx, "");
    let p5_cats_val = crate::category_template::get_the_category(ctx, &Value::Int(5))
        .map_err(|e| format!("{e:?}"))?;
    let p5_cat_ids: Vec<i64> = match &p5_cats_val {
        Value::Array(items) => items
            .iter()
            .filter_map(|(_, v)| {
                match v {
                Value::Object { properties, .. } | Value::Array(properties) => properties
                    .iter()
                    .find(|(k, _)| {
                        matches!(k, wprs_php::Key::String(s) if s == b"term_id" || s == b"cat_ID")
                    })
                    .map(|(_, id)| id.to_int()),
                _ => None,
            }
            })
            .collect(),
        _ => Vec::new(),
    };
    let post_cats = wp_get_post_cats(ctx, &p5_cat_ids);
    let set_cats_zero = wp_set_post_cats(ctx, 0);
    let arch = get_archives(ctx, "");
    let p5 = crate::post_template::get_post(ctx, &Value::Int(5))
        .map_err(|e| format!("{e:?}"))?
        .ok_or_else(|| "post 5 missing".to_string())?;
    let auth_url = String::from_utf8_lossy(
        &wprs_feeds::permalinks::get_author_posts_url(ctx, 1, b"").map_err(|e| format!("{e:?}"))?,
    )
    .into_owned();
    let p5_url = String::from_utf8_lossy(
        &wprs_feeds::permalinks::get_permalink(ctx, &p5).map_err(|e| format!("{e:?}"))?,
    )
    .into_owned();
    let cat_rss_url = String::from_utf8_lossy(
        &wprs_feeds::permalinks::get_category_feed_link(ctx, 1)
            .map_err(|e| format!("{e:?}"))?
            .unwrap_or_default(),
    )
    .into_owned();
    let auth_rss_url = String::from_utf8_lossy(
        &wprs_feeds::permalinks::get_author_feed_link(ctx, 1).map_err(|e| format!("{e:?}"))?,
    )
    .into_owned();
    let raw_crss = wprs_feeds::permalinks::get_post_comments_feed_link(ctx, &p5)
        .map_err(|e| format!("{e:?}"))?;
    let crss_url = String::from_utf8_lossy(
        &wprs_theme::classic::general::esc_url(ctx, &raw_crss).map_err(|e| format!("{e:?}"))?,
    )
    .into_owned();

    let (auth_link, auth_echo) = get_author_link(ctx, false, &auth_url);
    let lp = link_pages(ctx, "");
    let pl = permalink_link(ctx, &p5_url);
    let pl_rss = permalink_single_rss(ctx, &p5_url);
    let crl = comments_rss_link(ctx, "");
    let (cat_rss, cat_rss_echo) = get_category_rss_link(ctx, false, &cat_rss_url);
    let (auth_rss, auth_rss_echo) = get_author_rss_link(ctx, false, &auth_rss_url);
    let crss = comments_rss(ctx, &crss_url);
    let cu_err = create_user(ctx, true).is_err();
    let cdata_none = get_commentdata(ctx, None).is_none();
    let cname = get_catname(ctx, "Uncategorized");
    let cchildren = get_category_children(ctx, 0, &[], "/", "");
    let all_cats = get_all_category_ids(ctx, &[1, 2]);

    ctx.hooks()
        .remove("deprecated_function_run", "wprs_b13_dep2", 20);
    let mut seen = dep_seen.lock().unwrap().clone();
    seen.sort();
    seen.dedup();

    Ok(json!({
        "links_empty": [l1.is_empty(), l2.is_empty(), l3.is_empty(), l4.is_empty(), l5.is_empty(), l6.is_empty(), l7.is_empty(), l8.is_empty(), ll.is_empty()],
        "link_cat_hook": [ll_filtered.contains("Blogroll!"), *lc_seen.lock().unwrap()],
        "rating_cat": [rating, lcat],
        "cat_post": [c1.is_empty(), c2.is_empty(), c3.is_empty(), c4.is_empty(), post_cats, set_cats_zero, arch.is_empty(), lp.is_empty(), crl.is_empty()],
        "urls": [auth_link, auth_echo, pl, pl_rss, cat_rss, cat_rss_echo, auth_rss, auth_rss_echo, crss],
        "misc": [cu_err, cdata_none, cname, cchildren, !all_cats.is_empty()],
        "seen": seen,
    }))
}

fn run_authors_rss(ctx: &mut Ctx) -> Result<Json, String> {
    let dep_seen = Arc::new(Mutex::new(Vec::<String>::new()));
    let ds = dep_seen.clone();
    ctx.hooks().add(
        "deprecated_function_run",
        "wprs_b13_dep3",
        20,
        hook_cb(
            move |_ctx, a| {
                if let Some(v) = a.first() {
                    ds.lock()
                        .unwrap()
                        .push(String::from_utf8_lossy(&v.to_string_bytes()).into_owned());
                }
                Value::Null
            },
            3,
        ),
    );

    // Author 1 in fixture: ID=1, login="wprs_admin" (let's compare non-empty/exact via user 1 fields)
    let auth_pairs = [
        (
            get_the_author_description(ctx, ""),
            the_author_description(ctx, ""),
        ),
        (get_the_author_login(ctx, "a"), the_author_login(ctx, "a")),
        (
            get_the_author_firstname(ctx, ""),
            the_author_firstname(ctx, ""),
        ),
        (
            get_the_author_lastname(ctx, ""),
            the_author_lastname(ctx, ""),
        ),
        (
            get_the_author_nickname(ctx, "a"),
            the_author_nickname(ctx, "a"),
        ),
        (get_the_author_email(ctx, "a"), the_author_email(ctx, "a")),
        (get_the_author_icq(ctx, ""), the_author_icq(ctx, "")),
        (get_the_author_yim(ctx, ""), the_author_yim(ctx, "")),
        (get_the_author_msn(ctx, ""), the_author_msn(ctx, "")),
        (get_the_author_aim(ctx, ""), the_author_aim(ctx, "")),
        (get_the_author_url(ctx, ""), the_author_url(ctx, "")),
        (get_the_author_id(ctx, "1"), the_author_id(ctx, "1")),
    ];
    let pairs_match: Vec<bool> = auth_pairs.iter().map(|(g, t)| g == t).collect();
    let aname = get_author_name(ctx, "a");

    ctx.hooks().add(
        "the_content_rss",
        "wprs_b13_tcr",
        20,
        hook_cb(
            |_ctx, a| {
                let s = a
                    .first()
                    .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                    .unwrap_or_default();
                Value::String(format!("{s} end]]>").into_bytes())
            },
            1,
        ),
    );
    let rss_enc1 = the_content_rss(ctx, "<p>one two three four</p>", 0, 1);
    let rss_cut2 = the_content_rss(ctx, "<p>one two three four</p>", 2, 0);
    ctx.hooks().remove("the_content_rss", "wprs_b13_tcr", 20);

    ctx.hooks()
        .remove("deprecated_function_run", "wprs_b13_dep3", 20);
    let mut seen = dep_seen.lock().unwrap().clone();
    seen.sort();
    seen.dedup();

    Ok(json!({
        "pairs_match": pairs_match,
        "aname_nonempty": !aname.is_empty(),
        "rss": [rss_enc1, rss_cut2],
        "seen": seen,
    }))
}
