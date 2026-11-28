//! Development-only vector transport for `WP_Posts_List_Table`
//! (`wp-admin/includes/class-wp-posts-list-table.php`).

use std::collections::BTreeMap;
use std::sync::Arc;

use serde_json::Value as Json;
use wprs_formatting::entities::EntityTables;
use wprs_formatting::escaping::EscapeContext;
use wprs_formatting::protocols::{ProtocolContext, ProtocolState};
use wprs_formatting::url::UrlContext;
use wprs_formatting::utf8::Utf8Context;
use wprs_hooks::{Callback, HookContext, Hooks};
use wprs_php::{Key, PhpArray, Value};

use crate::admin::plugin_api::php_push;
use crate::admin::posts_list_table_api::{
    MonthRow, PostRecord, PostsListEnv, TermRecord, UserRecord, WpPostsListTable,
    default_taxonomy_spec,
};
use crate::block_objects_vectors::bo_out;

#[derive(Default)]
struct PltCtx {
    hooks: Hooks<Self>,
    protocols: ProtocolState,
    tables: EntityTables,
    utf8: Option<bool>,
}

impl HookContext for PltCtx {
    fn hooks(&mut self) -> &mut Hooks<Self> {
        &mut self.hooks
    }
}

impl ProtocolContext for PltCtx {
    fn protocol_state(&mut self) -> &mut ProtocolState {
        &mut self.protocols
    }
}

impl UrlContext for PltCtx {
    fn url_entity_tables(&self) -> &EntityTables {
        &self.tables
    }
}

impl Utf8Context for PltCtx {
    type Error = std::convert::Infallible;
    fn cached_utf8_charset(&mut self) -> &mut Option<bool> {
        &mut self.utf8
    }
    fn blog_charset(&mut self) -> Result<Value, Self::Error> {
        Ok(Value::String(b"UTF-8".to_vec()))
    }
}

impl EscapeContext for PltCtx {
    fn entity_tables(&self) -> &EntityTables {
        &self.tables
    }
}

fn k(s: &str) -> Key {
    Key::String(s.as_bytes().to_vec())
}

fn php_str(s: &str) -> Value {
    Value::String(s.as_bytes().to_vec())
}

fn php_string(v: &Value) -> String {
    String::from_utf8_lossy(&v.to_string_bytes()).into_owned()
}

fn json_to_php_array(val: &Json) -> PhpArray {
    match Value::from_json(val.clone()) {
        Value::Array(a) => a,
        _ => PhpArray::new(),
    }
}

fn parse_term(v: &Json) -> TermRecord {
    TermRecord {
        term_id: v.get("term_id").and_then(Json::as_i64).unwrap_or(0),
        name: v
            .get("name")
            .and_then(Json::as_str)
            .unwrap_or("")
            .to_owned(),
        slug: v
            .get("slug")
            .and_then(Json::as_str)
            .unwrap_or("")
            .to_owned(),
        parent: v.get("parent").and_then(Json::as_i64).unwrap_or(0),
    }
}

fn parse_user(v: &Json) -> UserRecord {
    UserRecord {
        id: v.get("id").and_then(Json::as_i64).unwrap_or(0),
        user_login: v
            .get("login")
            .and_then(Json::as_str)
            .unwrap_or("")
            .to_owned(),
        display_name: v
            .get("display_name")
            .and_then(Json::as_str)
            .unwrap_or("")
            .to_owned(),
        avatar_html: v
            .get("avatar_html")
            .and_then(Json::as_str)
            .unwrap_or("")
            .to_owned(),
    }
}

fn parse_post(v: &Json) -> PostRecord {
    let mut terms: BTreeMap<String, Vec<TermRecord>> = BTreeMap::new();
    if let Some(obj) = v.get("terms").and_then(Json::as_object) {
        for (tax, list) in obj {
            let parsed: Vec<TermRecord> = list
                .as_array()
                .map(|a| a.iter().map(parse_term).collect())
                .unwrap_or_default();
            terms.insert(tax.clone(), parsed);
        }
    }
    let post_date = v
        .get("post_date")
        .and_then(Json::as_str)
        .unwrap_or("2020-05-10 14:25:30")
        .to_owned();
    let post_date_gmt = v
        .get("post_date_gmt")
        .and_then(Json::as_str)
        .map(str::to_owned)
        .unwrap_or_else(|| post_date.clone());

    PostRecord {
        id: v.get("ID").and_then(Json::as_i64).unwrap_or(1),
        post_type: v
            .get("post_type")
            .and_then(Json::as_str)
            .unwrap_or("post")
            .to_owned(),
        post_status: v
            .get("post_status")
            .and_then(Json::as_str)
            .unwrap_or("publish")
            .to_owned(),
        post_title: v
            .get("post_title")
            .and_then(Json::as_str)
            .unwrap_or("")
            .to_owned(),
        post_name: v
            .get("post_name")
            .and_then(Json::as_str)
            .unwrap_or("")
            .to_owned(),
        post_excerpt: v
            .get("post_excerpt")
            .and_then(Json::as_str)
            .unwrap_or("")
            .to_owned(),
        post_content: v
            .get("post_content")
            .and_then(Json::as_str)
            .unwrap_or("")
            .to_owned(),
        post_author: v.get("post_author").and_then(Json::as_i64).unwrap_or(1),
        post_date,
        post_date_gmt,
        post_parent: v.get("post_parent").and_then(Json::as_i64).unwrap_or(0),
        post_password: v
            .get("post_password")
            .and_then(Json::as_str)
            .unwrap_or("")
            .to_owned(),
        comment_status: v
            .get("comment_status")
            .and_then(Json::as_str)
            .unwrap_or("open")
            .to_owned(),
        ping_status: v
            .get("ping_status")
            .and_then(Json::as_str)
            .unwrap_or("open")
            .to_owned(),
        comment_count: v.get("comment_count").and_then(Json::as_i64).unwrap_or(0),
        menu_order: v.get("menu_order").and_then(Json::as_i64).unwrap_or(0),
        page_template: v
            .get("page_template")
            .and_then(Json::as_str)
            .unwrap_or("")
            .to_owned(),
        sticky: v.get("sticky").and_then(Json::as_bool).unwrap_or(false),
        post_format: v
            .get("post_format")
            .and_then(Json::as_str)
            .unwrap_or("")
            .to_owned(),
        lock_user_id: v.get("lock_user_id").and_then(Json::as_i64).unwrap_or(0),
        customize_changeset_uuid: v
            .get("customize_changeset_uuid")
            .and_then(Json::as_str)
            .unwrap_or("")
            .to_owned(),
        terms,
        password_required: v
            .get("password_required")
            .and_then(Json::as_bool)
            .unwrap_or(false),
    }
}

fn default_users_map() -> BTreeMap<i64, UserRecord> {
    let mut m = BTreeMap::new();
    m.insert(
        1,
        UserRecord {
            id: 1,
            user_login: "wprs_admin".to_owned(),
            display_name: "wprs_admin".to_owned(),
            avatar_html: "<img alt='' src='http://127.0.0.1:8889/avatar/1.png' class='avatar avatar-18 photo' height='18' width='18' />".to_owned(),
        },
    );
    m.insert(
        2,
        UserRecord {
            id: 2,
            user_login: "wprs_editor".to_owned(),
            display_name: "Editor Two".to_owned(),
            avatar_html: "<img alt='' src='http://127.0.0.1:8889/avatar/2.png' class='avatar avatar-18 photo' height='18' width='18' />".to_owned(),
        },
    );
    m
}

pub(crate) fn evaluate(_function: &str, input: Json) -> Result<Json, Box<dyn std::error::Error>> {
    let ops = input
        .get("ops")
        .and_then(Json::as_array)
        .ok_or("missing ops")?;

    let mut env = PostsListEnv {
        users: default_users_map(),
        ..PostsListEnv::default()
    };
    let mut table = WpPostsListTable::construct(&mut env, "edit-post", "post");
    let mut results: Vec<Json> = Vec::with_capacity(ops.len());

    for op in ops {
        let arr = op.as_array().ok_or("op not array")?;
        let name = arr.first().and_then(Json::as_str).unwrap_or("");
        let mut ctx = PltCtx::default();

        let res: Value = match name {
            "construct" => {
                let pt = arr.get(1).and_then(Json::as_str).unwrap_or("post");
                let screen_id = arr.get(2).and_then(Json::as_str).unwrap_or("edit-post");
                let user_cnt = arr.get(3).and_then(Json::as_i64).unwrap_or(0);
                let sticky_ids: Vec<i64> = arr
                    .get(4)
                    .and_then(Json::as_array)
                    .map(|a| a.iter().filter_map(Json::as_i64).collect())
                    .unwrap_or_default();
                let sticky_cnt = arr.get(5).and_then(Json::as_i64).unwrap_or(0);
                let can_edit_others = arr.get(6).and_then(Json::as_bool).unwrap_or(true);
                let req = arr.get(7).map(json_to_php_array).unwrap_or_default();

                env = PostsListEnv {
                    users: default_users_map(),
                    user_posts_count_db: user_cnt,
                    sticky_posts_option: sticky_ids,
                    sticky_posts_count_db: sticky_cnt,
                    request: req,
                    ..PostsListEnv::default()
                };
                if !can_edit_others {
                    env.caps.remove("edit_others_posts");
                    env.caps.remove("edit_others_pages");
                }
                table = WpPostsListTable::construct(&mut env, screen_id, pt);
                let mut out = PhpArray::new();
                out.insert(k("user_posts_count"), Value::Int(table.user_posts_count));
                out.insert(
                    k("sticky_posts_count"),
                    Value::Int(table.sticky_posts_count),
                );
                out.insert(
                    k("get_author"),
                    env.get.get(&k("author")).cloned().unwrap_or(Value::Null),
                );
                Value::Array(out)
            }
            "set_hierarchical_display" => {
                let display = arr.get(1).and_then(Json::as_bool).unwrap_or(false);
                table.set_hierarchical_display(display);
                Value::Bool(table.hierarchical_display)
            }
            "ajax_user_can" => {
                let can_edit = arr.get(1).and_then(Json::as_bool).unwrap_or(true);
                if can_edit {
                    env.caps.insert("edit_posts".to_owned());
                    env.caps.insert("edit_pages".to_owned());
                } else {
                    env.caps.remove("edit_posts");
                    env.caps.remove("edit_pages");
                }
                Value::Bool(table.ajax_user_can(&env))
            }
            "prepare_items" => {
                let opts = arr.get(1).ok_or("missing opts")?;
                let pt = opts
                    .get("post_type")
                    .and_then(Json::as_str)
                    .unwrap_or("post");
                let screen_id = format!("edit-{pt}");
                env = PostsListEnv {
                    users: default_users_map(),
                    user_posts_count_db: opts
                        .get("user_posts_count")
                        .and_then(Json::as_i64)
                        .unwrap_or(0),
                    sticky_posts_option: if opts
                        .get("sticky_posts_count")
                        .and_then(Json::as_i64)
                        .unwrap_or(0)
                        > 0
                    {
                        vec![1]
                    } else {
                        Vec::new()
                    },
                    sticky_posts_count_db: opts
                        .get("sticky_posts_count")
                        .and_then(Json::as_i64)
                        .unwrap_or(0),
                    user_setting_mode: opts
                        .get("user_setting_mode")
                        .and_then(Json::as_str)
                        .unwrap_or("list")
                        .to_owned(),
                    query_found_posts: opts.get("found_posts").and_then(Json::as_i64).unwrap_or(0),
                    query_orderby: opts
                        .get("orderby")
                        .and_then(Json::as_str)
                        .unwrap_or("")
                        .to_owned(),
                    ..PostsListEnv::default()
                };
                if let Some(m) = opts.get("mode_req").and_then(Json::as_str)
                    && !m.is_empty()
                {
                    env.request.insert(k("mode"), php_str(m));
                }
                if let Some(paged) = opts.get("paged").and_then(Json::as_i64) {
                    env.request.insert(k("paged"), Value::Int(paged));
                }
                if let Some(ps) = opts.get("post_status").and_then(Json::as_str) {
                    env.request.insert(k("post_status"), php_str(ps));
                }
                if opts
                    .get("show_sticky")
                    .and_then(Json::as_bool)
                    .unwrap_or(false)
                {
                    env.request.insert(k("show_sticky"), Value::Int(1));
                }
                if let Some(a) = opts.get("get_author").and_then(Json::as_i64) {
                    env.get.insert(k("author"), Value::Int(a));
                }
                if let Some(counts) = opts.get("post_counts").and_then(Json::as_object) {
                    for (k, v) in counts {
                        env.post_counts.insert(k.clone(), v.as_i64().unwrap_or(0));
                    }
                }
                let pcount = opts.get("post_count").and_then(Json::as_i64).unwrap_or(0);
                for i in 0..pcount {
                    env.query_posts.push(PostRecord {
                        id: 90001 + i,
                        post_type: pt.to_owned(),
                        ..PostRecord::default()
                    });
                }
                if let Some(fp) = opts.get("filter_per_page").and_then(Json::as_i64) {
                    ctx.hooks().add(
                        "edit_posts_per_page",
                        "test_per_page",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(move |_: &mut PltCtx, _: &[Value]| Value::Int(fp)),
                        },
                    );
                }
                table = WpPostsListTable::construct(&mut env, &screen_id, pt);
                table.prepare_items(&mut ctx, &mut env);

                let lt_env = env.list_table_env();
                let mut out = PhpArray::new();
                out.insert(k("mode"), php_str(&env.mode));
                out.insert(k("hierarchical"), Value::Bool(table.hierarchical_display));
                out.insert(k("is_trash"), Value::Bool(table.is_trash));
                out.insert(
                    k("total_items"),
                    table.base.get_pagination_arg(&lt_env, "total_items"),
                );
                out.insert(
                    k("per_page"),
                    table.base.get_pagination_arg(&lt_env, "per_page"),
                );
                Value::Array(out)
            }
            "has_items" => {
                let count = arr.get(1).and_then(Json::as_i64).unwrap_or(0);
                env.query_posts.clear();
                for i in 0..count {
                    env.query_posts.push(PostRecord {
                        id: 90001 + i,
                        ..PostRecord::default()
                    });
                }
                Value::Bool(table.has_items(&env))
            }
            "no_items" => {
                let pt = arr.get(1).and_then(Json::as_str).unwrap_or("post");
                env.request = PhpArray::new();
                if let Some(ps) = arr.get(2).and_then(Json::as_str) {
                    env.request.insert(k("post_status"), php_str(ps));
                }
                table = WpPostsListTable::construct(&mut env, &format!("edit-{pt}"), pt);
                php_str(&table.no_items(&env))
            }
            "is_base_request" => {
                let pt = arr.get(1).and_then(Json::as_str).unwrap_or("post");
                env.get = arr.get(2).map(json_to_php_array).unwrap_or_default();
                table = WpPostsListTable::construct(&mut env, &format!("edit-{pt}"), pt);
                Value::Bool(table.is_base_request(&env))
            }
            "get_edit_link" => {
                let args = arr.get(1).map(json_to_php_array).unwrap_or_default();
                let text = arr.get(2).and_then(Json::as_str).unwrap_or("");
                let css = arr.get(3).and_then(Json::as_str).unwrap_or("");
                php_str(&table.get_edit_link(&mut ctx, &args, text, css))
            }
            "get_views" => {
                let opts = arr.get(1).ok_or("missing opts")?;
                let pt = opts
                    .get("post_type")
                    .and_then(Json::as_str)
                    .unwrap_or("post");
                env = PostsListEnv {
                    users: default_users_map(),
                    locked_post_status: opts
                        .get("locked")
                        .and_then(Json::as_str)
                        .unwrap_or("")
                        .to_owned(),
                    user_posts_count_db: opts
                        .get("user_posts_count")
                        .and_then(Json::as_i64)
                        .unwrap_or(0),
                    sticky_posts_option: if opts
                        .get("sticky_posts_count")
                        .and_then(Json::as_i64)
                        .unwrap_or(0)
                        > 0
                    {
                        vec![1]
                    } else {
                        Vec::new()
                    },
                    sticky_posts_count_db: opts
                        .get("sticky_posts_count")
                        .and_then(Json::as_i64)
                        .unwrap_or(0),
                    get: opts.get("get").map(json_to_php_array).unwrap_or_default(),
                    request: opts
                        .get("request")
                        .map(json_to_php_array)
                        .unwrap_or_default(),
                    ..PostsListEnv::default()
                };
                if let Some(counts) = opts.get("post_counts").and_then(Json::as_object) {
                    for (k, v) in counts {
                        env.post_counts.insert(k.clone(), v.as_i64().unwrap_or(0));
                    }
                }
                table = WpPostsListTable::construct(&mut env, &format!("edit-{pt}"), pt);
                Value::Array(table.get_views(&mut ctx, &env))
            }
            "get_bulk_actions" => {
                let pt = arr.get(1).and_then(Json::as_str).unwrap_or("post");
                let is_trash = arr.get(2).and_then(Json::as_bool).unwrap_or(false);
                let can_edit = arr.get(3).and_then(Json::as_bool).unwrap_or(true);
                let can_delete = arr.get(4).and_then(Json::as_bool).unwrap_or(true);
                env = PostsListEnv::default();
                if !can_edit {
                    env.caps.remove("edit_posts");
                    env.caps.remove("edit_pages");
                }
                if !can_delete {
                    env.caps.remove("delete_posts");
                    env.caps.remove("delete_pages");
                }
                table = WpPostsListTable::construct(&mut env, &format!("edit-{pt}"), pt);
                table.is_trash = is_trash;
                Value::Array(table.get_bulk_actions(&env))
            }
            "current_action" => {
                env.request = arr.get(1).map(json_to_php_array).unwrap_or_default();
                table.current_action(&env)
            }
            "get_table_classes" => {
                let pt = arr.get(1).and_then(Json::as_str).unwrap_or("post");
                let mode = arr.get(2).and_then(Json::as_str).unwrap_or("list");
                env = PostsListEnv {
                    mode: mode.to_owned(),
                    ..PostsListEnv::default()
                };
                table = WpPostsListTable::construct(&mut env, &format!("edit-{pt}"), pt);
                Value::Array(table.get_table_classes(&mut ctx, &env))
            }
            "get_columns" => {
                let pt = arr.get(1).and_then(Json::as_str).unwrap_or("post");
                env = PostsListEnv::default();
                if let Some(ps) = arr.get(2).and_then(Json::as_str) {
                    env.request.insert(k("post_status"), php_str(ps));
                }
                let with_hooks = arr.get(3).and_then(Json::as_bool).unwrap_or(false);
                if with_hooks {
                    let tax_hook = format!("manage_taxonomies_for_{pt}_columns");
                    ctx.hooks().add(
                        &tax_hook,
                        "test_tax_cols",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(|_: &mut PltCtx, args: &[Value]| {
                                let mut a = match args.first() {
                                    Some(Value::Array(arr)) => arr.clone(),
                                    _ => PhpArray::new(),
                                };
                                // Filter out 'post_tag' if present to prove hook ran.
                                let mut out = PhpArray::new();
                                for (k, v) in a.iter() {
                                    if php_string(v) != "post_tag" {
                                        out.insert(k.clone(), v.clone());
                                    }
                                }
                                let _ = &mut a;
                                Value::Array(out)
                            }),
                        },
                    );
                    ctx.hooks().add(
                        "manage_posts_columns",
                        "test_posts_cols",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(|_: &mut PltCtx, args: &[Value]| {
                                let mut a = match args.first() {
                                    Some(Value::Array(arr)) => arr.clone(),
                                    _ => PhpArray::new(),
                                };
                                a.insert(k("custom_p"), php_str("Custom P"));
                                Value::Array(a)
                            }),
                        },
                    );
                    ctx.hooks().add(
                        "manage_pages_columns",
                        "test_pages_cols",
                        10,
                        Callback {
                            accepted_args: 1,
                            function: Arc::new(|_: &mut PltCtx, args: &[Value]| {
                                let mut a = match args.first() {
                                    Some(Value::Array(arr)) => arr.clone(),
                                    _ => PhpArray::new(),
                                };
                                a.insert(k("custom_pg"), php_str("Custom Pg"));
                                Value::Array(a)
                            }),
                        },
                    );
                    let dyn_hook = format!("manage_{pt}_posts_columns");
                    ctx.hooks().add(
                        &dyn_hook,
                        "test_dyn_cols",
                        10,
                        Callback {
                            accepted_args: 1,
                            function: Arc::new(|_: &mut PltCtx, args: &[Value]| {
                                let mut a = match args.first() {
                                    Some(Value::Array(arr)) => arr.clone(),
                                    _ => PhpArray::new(),
                                };
                                a.insert(k("custom_dyn"), php_str("Dyn"));
                                Value::Array(a)
                            }),
                        },
                    );
                }
                table = WpPostsListTable::construct(&mut env, &format!("edit-{pt}"), pt);
                Value::Array(table.get_columns(&mut ctx, &env))
            }
            "get_sortable_columns" => {
                let pt = arr.get(1).and_then(Json::as_str).unwrap_or("post");
                env = PostsListEnv::default();
                if let Some(ob) = arr.get(2).and_then(Json::as_str) {
                    env.get.insert(k("orderby"), php_str(ob));
                }
                table = WpPostsListTable::construct(&mut env, &format!("edit-{pt}"), pt);
                Value::Array(table.get_sortable_columns(&env))
            }
            "get_default_primary_column_name" => php_str(&table.get_default_primary_column_name()),
            "categories_dropdown" => {
                let pt = arr.get(1).and_then(Json::as_str).unwrap_or("post");
                let cats: Vec<TermRecord> = arr
                    .get(2)
                    .and_then(Json::as_array)
                    .map(|a| a.iter().map(parse_term).collect())
                    .unwrap_or_default();
                let selected_cat = arr.get(3).and_then(Json::as_i64).unwrap_or(0);
                let disable = arr.get(4).and_then(Json::as_bool).unwrap_or(false);
                env = PostsListEnv {
                    category_terms: cats,
                    cat: selected_cat,
                    ..PostsListEnv::default()
                };
                if disable {
                    ctx.hooks().add(
                        "disable_categories_dropdown",
                        "test_disable_cats",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(|_: &mut PltCtx, _: &[Value]| Value::Bool(true)),
                        },
                    );
                }
                table = WpPostsListTable::construct(&mut env, &format!("edit-{pt}"), pt);
                php_str(&table.categories_dropdown(&mut ctx, &env, pt))
            }
            "formats_dropdown" => {
                let pt = arr.get(1).and_then(Json::as_str).unwrap_or("post");
                let is_trash = arr.get(2).and_then(Json::as_bool).unwrap_or(false);
                let slugs: Vec<TermRecord> = arr
                    .get(3)
                    .and_then(Json::as_array)
                    .map(|a| {
                        a.iter()
                            .enumerate()
                            .filter_map(|(i, v)| {
                                v.as_str().map(|s| TermRecord {
                                    term_id: 500 + i as i64,
                                    name: s.to_owned(),
                                    slug: format!("post-format-{s}"),
                                    parent: 0,
                                })
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                let selected = arr.get(4).and_then(Json::as_str).unwrap_or("");
                let disable = arr.get(5).and_then(Json::as_bool).unwrap_or(false);
                env = PostsListEnv {
                    used_post_formats: slugs,
                    ..PostsListEnv::default()
                };
                if !selected.is_empty() {
                    env.get.insert(k("post_format"), php_str(selected));
                }
                if disable {
                    ctx.hooks().add(
                        "disable_formats_dropdown",
                        "test_disable_fmts",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(|_: &mut PltCtx, _: &[Value]| Value::Bool(true)),
                        },
                    );
                }
                table = WpPostsListTable::construct(&mut env, &format!("edit-{pt}"), pt);
                table.is_trash = is_trash;
                php_str(&table.formats_dropdown(&mut ctx, &env, pt))
            }
            "extra_tablenav" => {
                let opts = arr.get(1).ok_or("missing opts")?;
                let pt = opts
                    .get("post_type")
                    .and_then(Json::as_str)
                    .unwrap_or("post");
                let which = opts.get("which").and_then(Json::as_str).unwrap_or("top");
                let is_trash = opts
                    .get("is_trash")
                    .and_then(Json::as_bool)
                    .unwrap_or(false);
                let has_items = opts
                    .get("has_items")
                    .and_then(Json::as_bool)
                    .unwrap_or(false);
                let can_edit_others = opts
                    .get("can_edit_others")
                    .and_then(Json::as_bool)
                    .unwrap_or(true);
                env = PostsListEnv::default();
                if !can_edit_others {
                    env.caps.remove("edit_others_posts");
                    env.caps.remove("edit_others_pages");
                }
                if has_items {
                    env.query_posts.push(PostRecord {
                        id: 90001,
                        post_type: pt.to_owned(),
                        ..PostRecord::default()
                    });
                }
                if let Some(ms) = opts.get("months").and_then(Json::as_array) {
                    for m in ms {
                        env.months.push(MonthRow {
                            year: m.get("year").and_then(Json::as_i64).unwrap_or(0),
                            month: m.get("month").and_then(Json::as_i64).unwrap_or(0),
                        });
                    }
                }
                if let Some(cs) = opts.get("categories").and_then(Json::as_array) {
                    env.category_terms = cs.iter().map(parse_term).collect();
                }
                if let Some(fs) = opts.get("used_formats").and_then(Json::as_array) {
                    env.used_post_formats = fs
                        .iter()
                        .enumerate()
                        .filter_map(|(i, v)| {
                            v.as_str().map(|s| TermRecord {
                                term_id: 500 + i as i64,
                                name: s.to_owned(),
                                slug: format!("post-format-{s}"),
                                parent: 0,
                            })
                        })
                        .collect();
                }
                if opts
                    .get("disable_months")
                    .and_then(Json::as_bool)
                    .unwrap_or(false)
                {
                    ctx.hooks().add(
                        "disable_months_dropdown",
                        "test_dm",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(|_: &mut PltCtx, _: &[Value]| Value::Bool(true)),
                        },
                    );
                }
                if opts
                    .get("disable_cats")
                    .and_then(Json::as_bool)
                    .unwrap_or(false)
                {
                    ctx.hooks().add(
                        "disable_categories_dropdown",
                        "test_dc",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(|_: &mut PltCtx, _: &[Value]| Value::Bool(true)),
                        },
                    );
                }
                if opts
                    .get("disable_fmts")
                    .and_then(Json::as_bool)
                    .unwrap_or(false)
                {
                    ctx.hooks().add(
                        "disable_formats_dropdown",
                        "test_df",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(|_: &mut PltCtx, _: &[Value]| Value::Bool(true)),
                        },
                    );
                }
                if opts
                    .get("with_restrict_hook")
                    .and_then(Json::as_bool)
                    .unwrap_or(false)
                {
                    ctx.hooks().add(
                        "wprs_capture_restrict_manage_posts",
                        "test_restrict",
                        10,
                        Callback {
                            accepted_args: 3,
                            function: Arc::new(|_: &mut PltCtx, args: &[Value]| {
                                let p = args.get(1).map(php_string).unwrap_or_default();
                                let w = args.get(2).map(php_string).unwrap_or_default();
                                php_str(&format!("<span class=\"restrict-hook\">{p}:{w}</span>"))
                            }),
                        },
                    );
                }
                if opts
                    .get("with_extra_hook")
                    .and_then(Json::as_bool)
                    .unwrap_or(false)
                {
                    ctx.hooks().add(
                        "wprs_capture_manage_posts_extra_tablenav",
                        "test_extra_nav",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(|_: &mut PltCtx, args: &[Value]| {
                                let w = args.get(1).map(php_string).unwrap_or_default();
                                php_str(&format!("<span class=\"extra-nav-hook\">{w}</span>"))
                            }),
                        },
                    );
                }
                table = WpPostsListTable::construct(&mut env, &format!("edit-{pt}"), pt);
                table.is_trash = is_trash;
                php_str(&table.extra_tablenav(&mut ctx, &env, which))
            }
            "display_rows_flat" => {
                let pt = arr.get(1).and_then(Json::as_str).unwrap_or("post");
                let posts: Vec<PostRecord> = arr
                    .get(2)
                    .and_then(Json::as_array)
                    .map(|a| a.iter().map(parse_post).collect())
                    .unwrap_or_default();
                env = PostsListEnv {
                    users: default_users_map(),
                    ..PostsListEnv::default()
                };
                if let Some(pm) = arr.get(3).and_then(Json::as_object) {
                    for (k, v) in pm {
                        if let Ok(id) = k.parse::<i64>() {
                            env.pending_comments_map.insert(id, v.as_i64().unwrap_or(0));
                        }
                    }
                }
                for p in &posts {
                    env.all_posts_by_id.insert(p.id, p.clone());
                }
                table = WpPostsListTable::construct(&mut env, &format!("edit-{pt}"), pt);
                table.set_hierarchical_display(false);
                php_str(&table.display_rows(&mut ctx, &mut env, &posts, 0))
            }
            "display_rows_hierarchical" => {
                let pages: Vec<PostRecord> = arr
                    .get(1)
                    .and_then(Json::as_array)
                    .map(|a| a.iter().map(parse_post).collect())
                    .unwrap_or_default();
                let pagenum = arr.get(2).and_then(Json::as_i64).unwrap_or(1);
                let per_page = arr.get(3).and_then(Json::as_i64).unwrap_or(2);
                let search_s = arr.get(4).and_then(Json::as_str).unwrap_or("");
                env = PostsListEnv {
                    users: default_users_map(),
                    per_page,
                    ..PostsListEnv::default()
                };
                env.request.insert(k("paged"), Value::Int(pagenum));
                if !search_s.is_empty() {
                    env.request.insert(k("s"), php_str(search_s));
                }
                for p in &pages {
                    env.all_posts_by_id.insert(p.id, p.clone());
                }
                table = WpPostsListTable::construct(&mut env, "edit-page", "page");
                table.set_hierarchical_display(true);
                php_str(&table.display_rows(&mut ctx, &mut env, &pages, 0))
            }
            "get_no_title_excerpt" => {
                let post = parse_post(arr.get(1).ok_or("missing post")?);
                let mode = arr.get(2).and_then(Json::as_str).unwrap_or("list");
                let can_read = arr.get(3).and_then(Json::as_bool).unwrap_or(true);
                env = PostsListEnv {
                    mode: mode.to_owned(),
                    ..PostsListEnv::default()
                };
                env.post_caps
                    .insert(("read_post".to_owned(), post.id), can_read);
                table = WpPostsListTable::construct(
                    &mut env,
                    &format!("edit-{}", post.post_type),
                    &post.post_type,
                );
                php_str(&table.get_no_title_excerpt(&mut ctx, &env, &post))
            }
            "column_cb" => {
                let post = parse_post(arr.get(1).ok_or("missing post")?);
                let mode = arr.get(2).and_then(Json::as_str).unwrap_or("list");
                let can_edit = arr.get(3).and_then(Json::as_bool).unwrap_or(true);
                let can_read = arr.get(4).and_then(Json::as_bool).unwrap_or(true);
                let filter_override = arr.get(5).and_then(Json::as_bool);
                env = PostsListEnv {
                    mode: mode.to_owned(),
                    ..PostsListEnv::default()
                };
                env.post_caps
                    .insert(("edit_post".to_owned(), post.id), can_edit);
                env.post_caps
                    .insert(("read_post".to_owned(), post.id), can_read);
                if let Some(ov) = filter_override {
                    ctx.hooks().add(
                        "wp_list_table_show_post_checkbox",
                        "test_show_cb",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(move |_: &mut PltCtx, _: &[Value]| Value::Bool(ov)),
                        },
                    );
                }
                table = WpPostsListTable::construct(
                    &mut env,
                    &format!("edit-{}", post.post_type),
                    &post.post_type,
                );
                php_str(&table.column_cb(&mut ctx, &env, &post))
            }
            "get_primary_column_aria_label" => {
                let post = parse_post(arr.get(1).ok_or("missing post")?);
                php_str(&table.get_primary_column_aria_label(&post))
            }
            "column_title" => {
                let post = parse_post(arr.get(1).ok_or("missing post")?);
                let opts = arr.get(2).ok_or("missing opts")?;
                env = PostsListEnv {
                    users: default_users_map(),
                    mode: opts
                        .get("mode")
                        .and_then(Json::as_str)
                        .unwrap_or("list")
                        .to_owned(),
                    show_on_front: opts
                        .get("show_on_front")
                        .and_then(Json::as_str)
                        .unwrap_or("posts")
                        .to_owned(),
                    page_on_front: opts
                        .get("page_on_front")
                        .and_then(Json::as_i64)
                        .unwrap_or(0),
                    page_for_posts: opts
                        .get("page_for_posts")
                        .and_then(Json::as_i64)
                        .unwrap_or(0),
                    ..PostsListEnv::default()
                };
                env.post_caps.insert(
                    ("edit_post".to_owned(), post.id),
                    opts.get("can_edit").and_then(Json::as_bool).unwrap_or(true),
                );
                env.post_caps.insert(
                    ("read_post".to_owned(), post.id),
                    opts.get("can_read").and_then(Json::as_bool).unwrap_or(true),
                );
                env.all_posts_by_id.insert(post.id, post.clone());
                if let Some(parents) = opts.get("parents").and_then(Json::as_array) {
                    for p in parents {
                        let pr = parse_post(p);
                        env.all_posts_by_id.insert(pr.id, pr);
                    }
                }
                if let Some(qe) = opts.get("quick_edit_enabled").and_then(Json::as_bool)
                    && !qe
                {
                    ctx.hooks().add(
                        "quick_edit_enabled_for_post_type",
                        "test_qe_disable",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(|_: &mut PltCtx, _: &[Value]| Value::Bool(false)),
                        },
                    );
                }
                table = WpPostsListTable::construct(
                    &mut env,
                    &format!("edit-{}", post.post_type),
                    &post.post_type,
                );
                table.set_hierarchical_display(
                    opts.get("hierarchical")
                        .and_then(Json::as_bool)
                        .unwrap_or(false),
                );
                table.current_level = opts
                    .get("current_level")
                    .and_then(Json::as_u64)
                    .unwrap_or(0) as usize;
                php_str(&table.column_title(&mut ctx, &env, &post))
            }
            "_column_title" => {
                let post = parse_post(arr.get(1).ok_or("missing post")?);
                let classes = arr.get(2).and_then(Json::as_str).unwrap_or("");
                let data = arr.get(3).and_then(Json::as_str).unwrap_or("");
                let primary = arr.get(4).and_then(Json::as_str).unwrap_or("title");
                env = PostsListEnv {
                    users: default_users_map(),
                    ..PostsListEnv::default()
                };
                env.all_posts_by_id.insert(post.id, post.clone());
                table = WpPostsListTable::construct(
                    &mut env,
                    &format!("edit-{}", post.post_type),
                    &post.post_type,
                );
                php_str(&table._column_title(&mut ctx, &env, &post, classes, data, primary))
            }
            "column_date" => {
                let post = parse_post(arr.get(1).ok_or("missing post")?);
                let mode = arr.get(2).and_then(Json::as_str).unwrap_or("list");
                let with_hooks = arr.get(3).and_then(Json::as_bool).unwrap_or(false);
                env = PostsListEnv {
                    mode: mode.to_owned(),
                    ..PostsListEnv::default()
                };
                if with_hooks {
                    ctx.hooks().add(
                        "post_date_column_status",
                        "test_date_status",
                        10,
                        Callback {
                            accepted_args: 4,
                            function: Arc::new(|_: &mut PltCtx, args: &[Value]| {
                                let s = args.first().map(php_string).unwrap_or_default();
                                php_str(&format!("[{s}]"))
                            }),
                        },
                    );
                    ctx.hooks().add(
                        "post_date_column_time",
                        "test_date_time",
                        10,
                        Callback {
                            accepted_args: 4,
                            function: Arc::new(|_: &mut PltCtx, args: &[Value]| {
                                let t = args.first().map(php_string).unwrap_or_default();
                                php_str(&format!("({t})"))
                            }),
                        },
                    );
                }
                php_str(&table.column_date(&mut ctx, &env, &post))
            }
            "column_comments" => {
                let post = parse_post(arr.get(1).ok_or("missing post")?);
                let pending = arr.get(2).and_then(Json::as_i64).unwrap_or(0);
                let can_edit = arr.get(3).and_then(Json::as_bool).unwrap_or(true);
                let can_read = arr.get(4).and_then(Json::as_bool).unwrap_or(true);
                env = PostsListEnv::default();
                env.post_caps
                    .insert(("edit_post".to_owned(), post.id), can_edit);
                env.post_caps
                    .insert(("read_post".to_owned(), post.id), can_read);
                table = WpPostsListTable::construct(
                    &mut env,
                    &format!("edit-{}", post.post_type),
                    &post.post_type,
                );
                table.comment_pending_count.insert(post.id, pending);
                php_str(&table.column_comments(&mut ctx, &env, &post))
            }
            "column_author" => {
                let post = parse_post(arr.get(1).ok_or("missing post")?);
                env = PostsListEnv {
                    users: default_users_map(),
                    ..PostsListEnv::default()
                };
                if let Some(us) = arr.get(2).and_then(Json::as_array) {
                    env.users.clear();
                    for u in us {
                        let ur = parse_user(u);
                        env.users.insert(ur.id, ur);
                    }
                }
                php_str(&table.column_author(&mut ctx, &env, &post))
            }
            "column_default" => {
                let post = parse_post(arr.get(1).ok_or("missing post")?);
                let col_name = arr.get(2).and_then(Json::as_str).unwrap_or("");
                let with_hooks = arr.get(3).and_then(Json::as_bool).unwrap_or(false);
                let custom_qv = arr.get(4).and_then(Json::as_str);
                env = PostsListEnv::default();
                let mut ctax = default_taxonomy_spec("wprs_genre");
                ctax.label_name = "Genres".to_owned();
                ctax.label_no_terms = "No genres".to_owned();
                ctax.query_var = custom_qv.map(str::to_owned);
                env.taxonomies.insert("wprs_genre".to_owned(), ctax);
                if with_hooks {
                    ctx.hooks().add(
                        "post_column_taxonomy_links",
                        "test_tax_links",
                        10,
                        Callback {
                            accepted_args: 3,
                            function: Arc::new(|_: &mut PltCtx, args: &[Value]| {
                                let mut a = match args.first() {
                                    Some(Value::Array(arr)) => arr.clone(),
                                    _ => PhpArray::new(),
                                };
                                php_push(&mut a, php_str("[extra-tax]"));
                                Value::Array(a)
                            }),
                        },
                    );
                    ctx.hooks().add(
                        "wprs_capture_manage_posts_custom_column",
                        "test_p_col",
                        10,
                        Callback {
                            accepted_args: 3,
                            function: Arc::new(|_: &mut PltCtx, args: &[Value]| {
                                let c = args.get(1).map(php_string).unwrap_or_default();
                                let id = args.get(2).map(|v| v.to_int()).unwrap_or(0);
                                php_str(&format!("posts:{c}:{id};"))
                            }),
                        },
                    );
                    ctx.hooks().add(
                        "wprs_capture_manage_pages_custom_column",
                        "test_pg_col",
                        10,
                        Callback {
                            accepted_args: 3,
                            function: Arc::new(|_: &mut PltCtx, args: &[Value]| {
                                let c = args.get(1).map(php_string).unwrap_or_default();
                                let id = args.get(2).map(|v| v.to_int()).unwrap_or(0);
                                php_str(&format!("pages:{c}:{id};"))
                            }),
                        },
                    );
                    ctx.hooks().add(
                        "wprs_capture_manage_dyn_custom_column",
                        "test_dyn_col",
                        10,
                        Callback {
                            accepted_args: 4,
                            function: Arc::new(|_: &mut PltCtx, args: &[Value]| {
                                let pt = args.get(1).map(php_string).unwrap_or_default();
                                let c = args.get(2).map(php_string).unwrap_or_default();
                                let id = args.get(3).map(|v| v.to_int()).unwrap_or(0);
                                php_str(&format!("dyn:{pt}:{c}:{id};"))
                            }),
                        },
                    );
                }
                php_str(&table.column_default(&mut ctx, &env, &post, col_name))
            }
            "handle_row_actions" => {
                let post = parse_post(arr.get(1).ok_or("missing post")?);
                let col_name = arr.get(2).and_then(Json::as_str).unwrap_or("title");
                let primary = arr.get(3).and_then(Json::as_str).unwrap_or("title");
                let opts = arr.get(4).ok_or("missing opts")?;
                env = PostsListEnv::default();
                env.post_caps.insert(
                    ("edit_post".to_owned(), post.id),
                    opts.get("can_edit").and_then(Json::as_bool).unwrap_or(true),
                );
                env.post_caps.insert(
                    ("delete_post".to_owned(), post.id),
                    opts.get("can_delete")
                        .and_then(Json::as_bool)
                        .unwrap_or(true),
                );
                if let Some(qe) = opts.get("quick_edit_enabled").and_then(Json::as_bool)
                    && !qe
                {
                    ctx.hooks().add(
                        "quick_edit_enabled_for_post_type",
                        "test_qe_off",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(|_: &mut PltCtx, _: &[Value]| Value::Bool(false)),
                        },
                    );
                }
                if opts
                    .get("with_row_hooks")
                    .and_then(Json::as_bool)
                    .unwrap_or(false)
                {
                    ctx.hooks().add(
                        "post_row_actions",
                        "test_post_ra",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(|_: &mut PltCtx, args: &[Value]| {
                                let mut a = match args.first() {
                                    Some(Value::Array(arr)) => arr.clone(),
                                    _ => PhpArray::new(),
                                };
                                a.insert(k("custom_post"), php_str("<a href=\"#p\">PostAct</a>"));
                                Value::Array(a)
                            }),
                        },
                    );
                    ctx.hooks().add(
                        "page_row_actions",
                        "test_page_ra",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(|_: &mut PltCtx, args: &[Value]| {
                                let mut a = match args.first() {
                                    Some(Value::Array(arr)) => arr.clone(),
                                    _ => PhpArray::new(),
                                };
                                a.insert(k("custom_page"), php_str("<a href=\"#pg\">PageAct</a>"));
                                Value::Array(a)
                            }),
                        },
                    );
                }
                table = WpPostsListTable::construct(
                    &mut env,
                    &format!("edit-{}", post.post_type),
                    &post.post_type,
                );
                php_str(&table.handle_row_actions(&mut ctx, &env, &post, col_name, primary))
            }
            "inline_edit" => {
                let opts = arr.get(1).ok_or("missing opts")?;
                let pt = opts
                    .get("post_type")
                    .and_then(Json::as_str)
                    .unwrap_or("post");
                let screen_id = format!("edit-{pt}");
                env = PostsListEnv {
                    users: default_users_map(),
                    mode: opts
                        .get("mode")
                        .and_then(Json::as_str)
                        .unwrap_or("list")
                        .to_owned(),
                    dropdown_users: opts
                        .get("dropdown_users")
                        .and_then(Json::as_array)
                        .map(|a| a.iter().map(parse_user).collect())
                        .unwrap_or_default(),
                    category_terms: opts
                        .get("categories")
                        .and_then(Json::as_array)
                        .map(|a| a.iter().map(parse_term).collect())
                        .unwrap_or_default(),
                    all_pages: opts
                        .get("pages")
                        .and_then(Json::as_array)
                        .map(|a| a.iter().map(parse_post).collect())
                        .unwrap_or_default(),
                    theme_post_formats: opts
                        .get("theme_post_formats")
                        .and_then(Json::as_array)
                        .map(|a| {
                            a.iter()
                                .filter_map(Json::as_str)
                                .map(str::to_owned)
                                .collect()
                        }),
                    ..PostsListEnv::default()
                };
                if let Some(tpls) = opts.get("page_templates").and_then(Json::as_object) {
                    for (k, v) in tpls {
                        if let Some(s) = v.as_str() {
                            env.page_templates.insert(k.clone(), s.to_owned());
                        }
                    }
                }
                if opts
                    .get("with_hooks")
                    .and_then(Json::as_bool)
                    .unwrap_or(false)
                {
                    ctx.hooks().add(
                        "quick_edit_show_taxonomy",
                        "test_qe_tax",
                        10,
                        Callback {
                            accepted_args: 3,
                            function: Arc::new(|_: &mut PltCtx, args: &[Value]| {
                                let show = args.first().map(|v| v.to_bool()).unwrap_or(false);
                                let tax = args.get(1).map(php_string).unwrap_or_default();
                                Value::Bool(show && tax != "post_format")
                            }),
                        },
                    );
                    ctx.hooks().add(
                        "quick_edit_dropdown_authors_args",
                        "test_qe_authors",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(|_: &mut PltCtx, args: &[Value]| {
                                let mut a = match args.first() {
                                    Some(Value::Array(arr)) => arr.clone(),
                                    _ => PhpArray::new(),
                                };
                                a.insert(k("class"), php_str("authors custom-authors"));
                                Value::Array(a)
                            }),
                        },
                    );
                    ctx.hooks().add(
                        "quick_edit_dropdown_pages_args",
                        "test_qe_pages",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(|_: &mut PltCtx, args: &[Value]| {
                                let mut a = match args.first() {
                                    Some(Value::Array(arr)) => arr.clone(),
                                    _ => PhpArray::new(),
                                };
                                a.insert(k("show_option_none"), php_str("Top Level"));
                                Value::Array(a)
                            }),
                        },
                    );
                    ctx.hooks().add(
                        "default_page_template_title",
                        "test_tpl_title",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(|_: &mut PltCtx, _: &[Value]| {
                                php_str("Standard Template")
                            }),
                        },
                    );
                    ctx.hooks().add(
                        "quick_edit_statuses",
                        "test_qe_statuses",
                        10,
                        Callback {
                            accepted_args: 4,
                            function: Arc::new(|_: &mut PltCtx, args: &[Value]| {
                                let mut a = match args.first() {
                                    Some(Value::Array(arr)) => arr.clone(),
                                    _ => PhpArray::new(),
                                };
                                a.insert(k("custom_st"), php_str("Custom Status"));
                                Value::Array(a)
                            }),
                        },
                    );
                    let dyn_col_hook = format!("manage_{pt}_posts_columns");
                    ctx.hooks().add(
                        &dyn_col_hook,
                        "test_ie_col",
                        10,
                        Callback {
                            accepted_args: 1,
                            function: Arc::new(|_: &mut PltCtx, args: &[Value]| {
                                let mut a = match args.first() {
                                    Some(Value::Array(arr)) => arr.clone(),
                                    _ => PhpArray::new(),
                                };
                                a.insert(k("custom_box"), php_str("Custom Box"));
                                Value::Array(a)
                            }),
                        },
                    );
                    ctx.hooks().add(
                        "wprs_capture_quick_edit_custom_box",
                        "test_qe_box",
                        10,
                        Callback {
                            accepted_args: 4,
                            function: Arc::new(|_: &mut PltCtx, args: &[Value]| {
                                let c = args.get(1).map(php_string).unwrap_or_default();
                                let p = args.get(2).map(php_string).unwrap_or_default();
                                php_str(&format!("<fieldset class=\"qe-box\">{c}:{p}</fieldset>"))
                            }),
                        },
                    );
                    ctx.hooks().add(
                        "wprs_capture_bulk_edit_custom_box",
                        "test_be_box",
                        10,
                        Callback {
                            accepted_args: 3,
                            function: Arc::new(|_: &mut PltCtx, args: &[Value]| {
                                let c = args.get(1).map(php_string).unwrap_or_default();
                                let p = args.get(2).map(php_string).unwrap_or_default();
                                php_str(&format!("<fieldset class=\"be-box\">{c}:{p}</fieldset>"))
                            }),
                        },
                    );
                }
                table = WpPostsListTable::construct(&mut env, &screen_id, pt);
                php_str(&table.inline_edit(&mut ctx, &env))
            }
            other => return Err(format!("unknown WP_Posts_List_Table op: {other}").into()),
        };

        results.push(bo_out(&res));
    }

    Ok(Json::Array(results))
}
