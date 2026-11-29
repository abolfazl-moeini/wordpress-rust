//! Differential check for Slice 49 (`theme:tags-core-classes-batch14`):
//! Part 2 of `wp-includes/deprecated.php` (67 functions + 15 hooks).

use crate::Ctx;
use serde_json::{Value as Json, json};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::{Arc, Mutex};
use wprs_hooks::deprecated_part2::{
    _save_post_hook, _sort_nav_menu_items, _usort_terms_by_id, _wp_register_meta_args_whitelist,
    AttachmentInfo, LegacyUserMetaStore, RelLinkPost, add_custom_background,
    add_custom_image_header, add_option_whitelist, automatic_feed_links, clean_page_cache,
    delete_usermeta, force_ssl_login, gd_edit_image_support, get_alloptions, get_attachment_icon,
    get_attachment_icon_src, get_attachment_inner_html, get_boundary_post_rel_link,
    get_comments_popup_template, get_current_theme, get_index_rel_link, get_link,
    get_paged_template, get_parent_post_rel_link, get_profile, get_shortcut_link,
    get_the_attachment_link, get_theme, get_theme_data, get_themes, get_user_metavalues,
    get_usermeta, get_usernumposts, get_users_of_blog, image_resize, index_rel_link, is_blog_user,
    is_taxonomy, is_term, parent_post_rel_link, post_permalink, register_sidebar_widget,
    register_widget_control, remove_custom_background, remove_custom_image_header,
    remove_option_whitelist, rich_edit_exists, sanitize_user_object, start_post_rel_link,
    sticky_class, the_editor, unregister_sidebar_widget, unregister_widget_control,
    update_category_cache, update_page_cache, update_usermeta, url_is_accessable_via_ssl,
    user_pass_ok, wp_admin_bar_dashboard_view_site_menu, wp_ajax_press_this_add_category,
    wp_ajax_press_this_save_post, wp_blacklist_check, wp_embed_handler_googlevideo, wp_get_http,
    wp_get_single_post, wp_get_user_request_data, wp_load_image, wp_make_content_images_responsive,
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
    let wp_root = args
        .first()
        .and_then(|v| v.get("wp_root"))
        .and_then(Json::as_str)
        .unwrap_or("");
    match op {
        "deprecated_attach_widgets_usermeta" => run_attach_widgets_usermeta(ctx, wp_root),
        "deprecated_rel_themes_media" => run_rel_themes_media(ctx, wp_root),
        "deprecated_http_misc" => run_http_misc(ctx),
        other => Err(format!("unknown core_classes_batch14 op: {other}")),
    }
}

fn col_str(row: &[(String, Option<Vec<u8>>)], name: &str) -> String {
    row.iter()
        .find(|(k, _)| k == name)
        .and_then(|(_, v)| v.as_deref())
        .map(|b| String::from_utf8_lossy(b).into_owned())
        .unwrap_or_default()
}

fn run_attach_widgets_usermeta(ctx: &mut Ctx, wp_root: &str) -> Result<Json, String> {
    let dep_seen = Arc::new(Mutex::new(Vec::<String>::new()));
    let ds = dep_seen.clone();
    ctx.hooks().add(
        "deprecated_function_run",
        "wprs_b14_dep1",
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

    let mut all_map = BTreeMap::new();
    if let Ok(Value::String(b)) = wprs_options::get(ctx, "blogname", None) {
        all_map.insert(
            "blogname".to_string(),
            String::from_utf8_lossy(&b).into_owned(),
        );
    }
    let allopts = get_alloptions(ctx, all_map);
    let has_blogname = allopts.contains_key("blogname");

    let p5 = crate::post_template::get_post(ctx, &Value::Int(5))
        .map_err(|e| format!("{e:?}"))?
        .ok_or_else(|| "post 5 missing".to_string())?;
    let p5_type = col_str(&p5, "post_type");
    let p5_title = col_str(&p5, "post_title");
    let home = match wprs_options::get(ctx, "home", None) {
        Ok(Value::String(b)) => String::from_utf8_lossy(&b).into_owned(),
        _ => "http://127.0.0.1:8081".to_string(),
    };
    let default_icon_url = format!(
        "{}/wp-includes/images/media/default.svg",
        home.trim_end_matches('/')
    );
    let tpl_dir = format!("{wp_root}/wp-content/themes/twentytwentyfive");
    let att5 = AttachmentInfo {
        id: 5,
        post_type: &p5_type,
        post_title: &p5_title,
        attachment_url: None,
        permalink: None,
        attached_file: None,
        thumb_url: None,
        is_image: false,
        mime_icon_url: Some(&default_icon_url),
        template_dir: &tpl_dir,
        image_dims: None,
    };

    let hook_log = Arc::new(Mutex::new(Vec::<String>::new()));
    let hl1 = hook_log.clone();
    ctx.hooks().add(
        "icon_dir",
        "wprs_b14_id",
        20,
        hook_cb(
            move |_ctx, a| {
                hl1.lock().unwrap().push("icon_dir".to_string());
                a.first().cloned().unwrap_or(Value::String(Vec::new()))
            },
            1,
        ),
    );
    let hl2 = hook_log.clone();
    ctx.hooks().add(
        "attachment_max_dims",
        "wprs_b14_md",
        20,
        hook_cb(
            move |_ctx, a| {
                hl2.lock().unwrap().push("attachment_max_dims".to_string());
                a.first().cloned().unwrap_or(Value::Bool(false))
            },
            1,
        ),
    );
    let hl3 = hook_log.clone();
    ctx.hooks().add(
        "attachment_icon",
        "wprs_b14_ai",
        20,
        hook_cb(
            move |_ctx, a| {
                hl3.lock().unwrap().push("attachment_icon".to_string());
                let s = a
                    .first()
                    .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                    .unwrap_or_default();
                Value::String(format!("{s}<!--ai-->").into_bytes())
            },
            2,
        ),
    );
    let hl4 = hook_log.clone();
    ctx.hooks().add(
        "attachment_innerHTML",
        "wprs_b14_aih",
        20,
        hook_cb(
            move |_ctx, a| {
                hl4.lock().unwrap().push("attachment_innerHTML".to_string());
                let s = a
                    .first()
                    .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                    .unwrap_or_default();
                Value::String(format!("{s}<!--aih-->").into_bytes())
            },
            2,
        ),
    );

    let att_link = get_the_attachment_link(ctx, Some(&att5), false, None, false);
    let icon_src = get_attachment_icon_src(ctx, Some(&att5), false);
    let icon_html = get_attachment_icon(ctx, Some(&att5), false, None).unwrap_or_default();

    // Suppress attachment_icon so get_attachment_innerHTML falls through to attachment_innerHTML filter
    ctx.hooks().remove("attachment_icon", "wprs_b14_ai", 20);
    ctx.hooks().add(
        "attachment_icon",
        "wprs_b14_ai_empty",
        20,
        hook_cb(move |_ctx, _a| Value::String(Vec::new()), 2),
    );
    let inner_html = get_attachment_inner_html(ctx, Some(&att5), false, None).unwrap_or_default();
    ctx.hooks()
        .remove("attachment_icon", "wprs_b14_ai_empty", 20);
    ctx.hooks()
        .remove("attachment_innerHTML", "wprs_b14_aih", 20);
    ctx.hooks().remove("attachment_max_dims", "wprs_b14_md", 20);
    ctx.hooks().remove("icon_dir", "wprs_b14_id", 20);

    let link_none: Option<i64> = get_link(ctx, None);

    let mut w_reg = BTreeMap::new();
    let wid = register_sidebar_widget(
        ctx,
        &mut w_reg,
        &["Wprs Widget %s", "cb", "1"],
        Some("__return_empty_string"),
        "wprs_cls",
    );
    let w_present = w_reg.contains_key(&wid);
    unregister_sidebar_widget(ctx, &mut w_reg, &wid);
    let w_removed = !w_reg.contains_key(&wid);

    let mut c_reg = BTreeMap::new();
    let cid = register_widget_control(
        ctx,
        &mut c_reg,
        &["Wprs Control"],
        Some("__return_empty_string"),
        Some(250),
        Some(120),
    );
    let c_present = c_reg.contains_key(&cid);
    unregister_widget_control(ctx, &mut c_reg, &cid);
    let c_removed = !c_reg.contains_key(&cid);

    let um_hooks = Arc::new(Mutex::new(Vec::<String>::new()));
    for hk in [
        "added_usermeta",
        "update_usermeta",
        "updated_usermeta",
        "delete_usermeta",
        "deleted_usermeta",
    ] {
        let log = um_hooks.clone();
        let name = hk.to_string();
        ctx.hooks().add(
            hk,
            &format!("wprs_b14_{hk}"),
            20,
            hook_cb(
                move |_ctx, a| {
                    let uid_ok = a.first().map(Value::to_int).unwrap_or(0) > 0;
                    let key = a
                        .get(2)
                        .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                        .unwrap_or_default();
                    if key == "wprs_b14_meta" {
                        log.lock().unwrap().push(format!("{name}:{uid_ok}"));
                    }
                    Value::Null
                },
                4,
            ),
        );
    }

    let mut um_store = LegacyUserMetaStore::new();
    let um_add = update_usermeta(ctx, &mut um_store, Some(1), "wprs_b14_meta", "v1");
    let um_same = update_usermeta(ctx, &mut um_store, Some(1), "wprs_b14_meta", "v1");
    let um_upd = update_usermeta(ctx, &mut um_store, Some(1), "wprs_b14_meta", "v2");
    let um_get = get_usermeta(ctx, &um_store, 1, "wprs_b14_meta");
    let um_get_zero = get_usermeta(ctx, &um_store, 0, "wprs_b14_meta");
    let um_del = delete_usermeta(ctx, &mut um_store, Some(1), "wprs_b14_meta", "");
    let um_del_bad = delete_usermeta(ctx, &mut um_store, None, "wprs_b14_meta", "");
    for hk in [
        "added_usermeta",
        "update_usermeta",
        "updated_usermeta",
        "delete_usermeta",
        "deleted_usermeta",
    ] {
        ctx.hooks().remove(hk, &format!("wprs_b14_{hk}"), 20);
    }

    let blog_users = get_users_of_blog(ctx, vec![1i64]);
    let mut tf = BTreeMap::new();
    automatic_feed_links(ctx, true, &mut tf);
    let afl_on = tf.contains_key("automatic-feed-links");
    let prof = get_profile(ctx, "admin");
    let num_posts = get_usernumposts(ctx, 1);
    let is_tax_cat = is_taxonomy(ctx, true);
    let is_tax_no = is_taxonomy(ctx, false);
    let is_term_1 = is_term(ctx, Some(1)).is_some();
    let is_term_no = is_term(ctx, None).is_some();
    let upd_cat_cache = update_category_cache(ctx);
    let editor_out = the_editor(ctx, "hello", "wprsed", false);
    let mut umv_src = BTreeMap::new();
    umv_src.insert(1i64, vec![("nickname".to_string(), "admin".to_string())]);
    let umv = get_user_metavalues(ctx, &[1], &umv_src);
    let mut uobj = BTreeMap::new();
    uobj.insert("user_login".to_string(), Value::String(b"admin".to_vec()));
    let su = sanitize_user_object(ctx, uobj, "raw");

    ctx.hooks()
        .remove("deprecated_function_run", "wprs_b14_dep1", 20);
    let mut seen = dep_seen.lock().unwrap().clone();
    seen.sort();
    seen.dedup();
    let mut hlog = hook_log.lock().unwrap().clone();
    hlog.sort();
    hlog.dedup();

    Ok(json!({
        "allopts_blogname": has_blogname,
        "att": [
            att_link,
            icon_src.as_ref().map(|(u, _)| u.ends_with("default.svg")).unwrap_or(false),
            icon_html.contains("<!--ai-->"),
            inner_html.ends_with("<!--aih-->"),
            hlog
        ],
        "link_none": link_none.is_none(),
        "widgets": [wid, w_present, w_removed, cid, c_present, c_removed],
        "usermeta": [
            um_add,
            um_same,
            um_upd,
            String::from_utf8_lossy(&um_get.to_string_bytes()),
            um_get_zero.to_bool(),
            um_del,
            um_del_bad,
            *um_hooks.lock().unwrap()
        ],
        "misc": [
            !blog_users.is_empty(),
            afl_on,
            !prof.is_empty(),
            num_posts > 0,
            is_tax_cat,
            is_tax_no,
            is_term_1,
            is_term_no,
            upd_cat_cache,
            editor_out.contains("wprsed"),
            umv.contains_key(&1),
            su.get("ID").map(Value::to_int).unwrap_or(-1),
            su.get("filter").map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned()).unwrap_or_default()
        ],
        "seen": seen,
    }))
}

fn run_rel_themes_media(ctx: &mut Ctx, wp_root: &str) -> Result<Json, String> {
    let dep_seen = Arc::new(Mutex::new(Vec::<String>::new()));
    let ds = dep_seen.clone();
    ctx.hooks().add(
        "deprecated_function_run",
        "wprs_b14_dep2",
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
    let p5_title = col_str(&p5, "post_title");
    let p5_url = String::from_utf8_lossy(
        &wprs_feeds::permalinks::get_permalink(ctx, &p5).map_err(|e| format!("{e:?}"))?,
    )
    .into_owned();
    let blogname = match wprs_options::get(ctx, "blogname", None) {
        Ok(Value::String(b)) => String::from_utf8_lossy(&b).into_owned(),
        _ => String::new(),
    };
    let home = match wprs_options::get(ctx, "home", None) {
        Ok(Value::String(b)) => String::from_utf8_lossy(&b).into_owned(),
        _ => "http://127.0.0.1:8081".to_string(),
    };
    let home_slashed = format!("{}/", home.trim_end_matches('/'));

    let rel_hooks = Arc::new(Mutex::new(Vec::<String>::new()));
    let rh1 = rel_hooks.clone();
    ctx.hooks().add(
        "index_rel_link",
        "wprs_b14_irl",
        20,
        hook_cb(
            move |_ctx, a| {
                rh1.lock().unwrap().push("index_rel_link".to_string());
                let s = a
                    .first()
                    .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                    .unwrap_or_default();
                Value::String(format!("{s}<!--irl-->").into_bytes())
            },
            1,
        ),
    );
    let rh2 = rel_hooks.clone();
    ctx.hooks().add(
        "parent_post_rel_link",
        "wprs_b14_pprl",
        20,
        hook_cb(
            move |_ctx, a| {
                rh2.lock().unwrap().push("parent_post_rel_link".to_string());
                let s = a
                    .first()
                    .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                    .unwrap_or_default();
                Value::String(format!("{s}<!--pprl-->").into_bytes())
            },
            1,
        ),
    );

    let rel_p5 = RelLinkPost {
        id: 5,
        title: &p5_title,
        formatted_date: "",
        permalink: &p5_url,
    };
    // On path '/', `is_single()` is false so `get_boundary_post()` returns null.
    let bnd = get_boundary_post_rel_link(ctx, None, "%title", true).unwrap_or_default();
    let start_rel = start_post_rel_link(ctx, None, "%title");
    let idx_rel = get_index_rel_link(ctx, &blogname, &home_slashed);
    let idx_echo = index_rel_link(ctx, &blogname, &home_slashed);
    let par_rel = get_parent_post_rel_link(ctx, Some(&rel_p5), "%title").unwrap_or_default();
    let par_echo = parent_post_rel_link(ctx, Some(&rel_p5), "%title");

    ctx.hooks().remove("index_rel_link", "wprs_b14_irl", 20);
    ctx.hooks()
        .remove("parent_post_rel_link", "wprs_b14_pprl", 20);

    let ab_node = wp_admin_bar_dashboard_view_site_menu(
        ctx,
        1,
        false,
        &home,
        &format!("{}/wp-admin/", home.trim_end_matches('/')),
    );
    let blog_user_0 = is_blog_user(ctx, false);

    let theme_list = vec![(
        "Twenty Twenty-Five".to_string(),
        "twentytwentyfive".to_string(),
    )];
    let themes = get_themes(ctx, &theme_list);
    let tt5 = get_theme(ctx, &theme_list, "Twenty Twenty-Five");
    let cur_theme = get_current_theme(ctx, None, "Twenty Twenty-Five");

    let mut tf = BTreeMap::new();
    let h_add = add_custom_image_header(ctx, &mut tf, "cb1", "cb2", "").unwrap_or(false);
    let h_rem = remove_custom_image_header(ctx, &mut tf);
    let b_add = add_custom_background(ctx, &mut tf, "cb1", "", "").unwrap_or(false);
    let b_rem = remove_custom_background(ctx, &mut tf);

    let eth_seen = Arc::new(Mutex::new(false));
    let es = eth_seen.clone();
    ctx.hooks().add(
        "extra_theme_headers",
        "wprs_b14_eth",
        20,
        hook_cb(
            move |_ctx, _a| {
                *es.lock().unwrap() = true;
                let mut a = wprs_php::PhpArray::new();
                a.insert(wprs_php::Key::Int(0), Value::String(b"WprsExtra".to_vec()));
                Value::Array(a)
            },
            1,
        ),
    );
    let style_path = Path::new(wp_root).join("wp-content/themes/twentytwentyfive/style.css");
    let tdata = get_theme_data(ctx, &style_path);
    ctx.hooks()
        .remove("extra_theme_headers", "wprs_b14_eth", 20);

    update_page_cache(ctx);
    clean_page_cache(ctx, 5);
    let is_p5_sticky = match wprs_options::get(ctx, "sticky_posts", None) {
        Ok(Value::Array(arr)) => arr.iter().any(|(_, v)| v.to_int() == 5),
        _ => false,
    };
    let sticky_5 = sticky_class(ctx, is_p5_sticky);
    let load_missing = wp_load_image(ctx, "/nonexistent-wprs-image.png").unwrap_err();
    let resize_missing = image_resize(ctx, "/nonexistent-wprs-image.png", 100, 100).is_err();
    let single_ok = wp_get_single_post(ctx, Some(5i64)) == Some(5);
    let pass_bad = user_pass_ok(ctx, false);
    _save_post_hook();
    let gd_bmp = gd_edit_image_support(ctx, "image/bmp", &["image/jpeg", "image/png", "image/gif"]);
    let re_exists = rich_edit_exists(ctx, Path::new(wp_root));

    ctx.hooks()
        .remove("deprecated_function_run", "wprs_b14_dep2", 20);
    let mut seen = dep_seen.lock().unwrap().clone();
    seen.sort();
    seen.dedup();
    let mut rh = rel_hooks.lock().unwrap().clone();
    rh.sort();
    rh.dedup();

    Ok(json!({
        "rel": [
            bnd.contains("<link rel='start'"),
            start_rel == bnd,
            idx_rel.contains("<!--irl-->"),
            idx_echo == idx_rel,
            par_rel.contains("<!--pprl-->") && par_rel.contains("rel='up'"),
            par_echo == par_rel,
            rh
        ],
        "ab_blog": [ab_node.as_ref().map(|(id, t, _)| format!("{id}:{t}")), blog_user_0],
        "themes": [
            themes.contains_key("Twenty Twenty-Five"),
            tt5.is_some(),
            cur_theme,
            h_add,
            h_rem,
            b_add,
            b_rem,
            tdata.get("Name").map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned()),
            tdata.contains_key("WprsExtra"),
            *eth_seen.lock().unwrap()
        ],
        "media_misc": [
            sticky_5,
            load_missing,
            resize_missing,
            single_ok,
            pass_bad,
            gd_bmp,
            re_exists
        ],
        "seen": seen,
    }))
}

fn run_http_misc(ctx: &mut Ctx) -> Result<Json, String> {
    let dep_seen = Arc::new(Mutex::new(Vec::<String>::new()));
    let ds = dep_seen.clone();
    ctx.hooks().add(
        "deprecated_function_run",
        "wprs_b14_dep3",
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

    let ssl_ok = url_is_accessable_via_ssl(ctx, Some(200));
    let ssl_404 = url_is_accessable_via_ssl(ctx, Some(404));
    let p5 = crate::post_template::get_post(ctx, &Value::Int(5))
        .map_err(|e| format!("{e:?}"))?
        .ok_or_else(|| "post 5 missing".to_string())?;
    let p5_url = String::from_utf8_lossy(
        &wprs_feeds::permalinks::get_permalink(ctx, &p5).map_err(|e| format!("{e:?}"))?,
    )
    .into_owned();
    let ppl = post_permalink(ctx, Some(p5_url)).unwrap_or_default();
    let http_red_limit = wp_get_http(ctx, 6, None).is_none();
    let mut mock_hdrs = BTreeMap::new();
    mock_hdrs.insert("x-wprs".to_string(), "1".to_string());
    let http_ok = wp_get_http(ctx, 1, Some((200, mock_hdrs)))
        .and_then(|h| h.get("response").cloned())
        .unwrap_or_default();

    let mut ssl_state = false;
    let fsl_old = force_ssl_login(ctx, &mut ssl_state, Some(true));
    let fsl_now = force_ssl_login(ctx, &mut ssl_state, Some(fsl_old));

    let cpt = get_comments_popup_template(ctx);
    let gv = wp_embed_handler_googlevideo(ctx);
    let paged = get_paged_template(ctx, "");
    let cmp_ids = [
        _usort_terms_by_id(ctx, 1, 2),
        _usort_terms_by_id(ctx, 2, 1),
        _usort_terms_by_id(ctx, 3, 3),
    ];
    let a_item = HashMap::from([("menu_order".to_string(), "2".to_string())]);
    let b_item = HashMap::from([("menu_order".to_string(), "10".to_string())]);
    let cmp_menu = [
        _sort_nav_menu_items(ctx, Some("menu_order"), &a_item, &b_item),
        _sort_nav_menu_items(ctx, Some("menu_order"), &b_item, &a_item),
        _sort_nav_menu_items(ctx, None, &a_item, &b_item),
    ];

    ctx.hooks().add(
        "shortcut_link",
        "wprs_b14_sl",
        20,
        hook_cb(
            move |_ctx, _a| Value::String(b"javascript:void(0)".to_vec()),
            1,
        ),
    );
    let slink = get_shortcut_link(ctx);
    ctx.hooks().remove("shortcut_link", "wprs_b14_sl", 20);

    let pt_save = wp_ajax_press_this_save_post(ctx, false);
    let pt_cat = wp_ajax_press_this_add_category(ctx, false);
    let ureq_none: Option<i64> = wp_get_user_request_data(ctx, None);
    let resp = wp_make_content_images_responsive(ctx, "<p>hello</p>");
    let bl = wp_blacklist_check(ctx, false);

    let mut reg_args = BTreeMap::new();
    reg_args.insert("type".to_string(), Value::String(b"string".to_vec()));
    reg_args.insert("extra".to_string(), Value::Int(1));
    let mut reg_defs = BTreeMap::new();
    reg_defs.insert("type".to_string(), Value::String(Vec::new()));
    let wl_meta = _wp_register_meta_args_whitelist(ctx, &reg_args, &reg_defs);

    let mut add_in = BTreeMap::new();
    add_in.insert("general".to_string(), vec!["wprs_opt".to_string()]);
    let added_opts = add_option_whitelist(ctx, &add_in, BTreeMap::new());
    let removed_opts = remove_option_whitelist(ctx, &add_in, added_opts.clone());

    // Also verify richedit_pre and htmledit_pre hooks via wprs_formatting::deprecated
    ctx.hooks().add(
        "richedit_pre",
        "wprs_b14_re",
        20,
        hook_cb(
            move |_ctx, a| {
                let s = a
                    .first()
                    .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                    .unwrap_or_default();
                Value::String(format!("{s}[re]").into_bytes())
            },
            1,
        ),
    );
    ctx.hooks().add(
        "htmledit_pre",
        "wprs_b14_he",
        20,
        hook_cb(
            move |_ctx, a| {
                let s = a
                    .first()
                    .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                    .unwrap_or_default();
                Value::String(format!("{s}[he]").into_bytes())
            },
            1,
        ),
    );
    let re_val = wprs_formatting::deprecated::wp_richedit_pre(ctx, b"", false)?;
    let he_val = wprs_formatting::deprecated::wp_htmledit_pre(ctx, b"<b>hi</b>", false)?;
    ctx.hooks().remove("richedit_pre", "wprs_b14_re", 20);
    ctx.hooks().remove("htmledit_pre", "wprs_b14_he", 20);

    ctx.hooks()
        .remove("deprecated_function_run", "wprs_b14_dep3", 20);
    let mut seen = dep_seen.lock().unwrap().clone();
    seen.sort();
    seen.dedup();

    Ok(json!({
        "http_ssl": [ssl_ok, ssl_404, ppl, http_red_limit, http_ok, fsl_old, fsl_now],
        "tpl_sort": [cpt, gv, paged, cmp_ids, cmp_menu, slink],
        "press_this": [pt_save, pt_cat],
        "misc": [
            ureq_none.is_none(),
            resp,
            bl,
            wl_meta.keys().collect::<Vec<_>>(),
            added_opts.get("general"),
            removed_opts.get("general"),
            String::from_utf8_lossy(&re_val.to_string_bytes()),
            String::from_utf8_lossy(&he_val.to_string_bytes())
        ],
        "seen": seen,
    }))
}
