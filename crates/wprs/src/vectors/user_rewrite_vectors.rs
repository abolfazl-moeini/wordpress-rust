//! Vector replayer for remaining `WP_User` (10 methods) and `WP_Rewrite`
//! (7 methods + 4 hooks) suites.

use serde_json::{Value as Json, json};
use std::collections::BTreeMap;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};
use wprs_hooks::{Callback, HookContext, Hooks};
use wprs_model::{
    rewrite_state::{PageUriRow, RewriteOptions, RewriteState},
    user_object::{UserConstructArg, UserObjectStore, WpUserObject},
};
use wprs_php::{Key, PhpArray, Value};

struct Ctx {
    hooks: Hooks<Self>,
}

impl Ctx {
    fn new() -> Self {
        Self {
            hooks: Hooks::default(),
        }
    }
}

impl HookContext for Ctx {
    fn hooks(&mut self) -> &mut Hooks<Self> {
        &mut self.hooks
    }
}

struct MockUserStore {
    prefix: String,
    blog_id: i64,
    users_by_id: BTreeMap<i64, PhpArray>,
    users_by_login: BTreeMap<String, i64>,
    meta: BTreeMap<(i64, String), Value>,
    roles: BTreeMap<String, BTreeMap<String, bool>>,
}

impl MockUserStore {
    fn from_input(input: &Json) -> Result<Self, String> {
        let mut roles = BTreeMap::new();
        for (rname, caps) in [
            (
                "administrator",
                vec!["manage_options", "edit_posts", "read", "level_10"],
            ),
            (
                "editor",
                vec!["edit_others_posts", "edit_posts", "read", "level_7"],
            ),
            (
                "author",
                vec!["publish_posts", "edit_posts", "read", "level_2"],
            ),
            ("contributor", vec!["edit_posts", "read", "level_1"]),
            ("subscriber", vec!["read", "level_0"]),
        ] {
            let mut m = BTreeMap::new();
            for c in caps {
                m.insert(c.to_string(), true);
            }
            roles.insert(rname.to_string(), m);
        }

        let mut users_by_id = BTreeMap::new();
        let mut users_by_login = BTreeMap::new();
        if let Some(users) = input.get("users").and_then(Json::as_array) {
            for u in users {
                let id = u.get("ID").and_then(Json::as_i64).unwrap_or(0);
                let login = u
                    .get("user_login")
                    .and_then(Json::as_str)
                    .unwrap_or("")
                    .to_string();
                let mut row = PhpArray::new();
                row.insert(
                    Key::String(b"ID".to_vec()),
                    Value::String(id.to_string().into_bytes()),
                );
                row.insert(
                    Key::String(b"user_login".to_vec()),
                    Value::String(login.as_bytes().to_vec()),
                );
                if let Some(email) = u.get("user_email").and_then(Json::as_str) {
                    row.insert(
                        Key::String(b"user_email".to_vec()),
                        Value::String(email.as_bytes().to_vec()),
                    );
                }
                users_by_id.insert(id, row);
                if !login.is_empty() {
                    users_by_login.insert(login, id);
                }
            }
        }

        let mut meta = BTreeMap::new();
        if let Some(entries) = input.get("meta").and_then(Json::as_array) {
            for m in entries {
                let uid = m.get("user_id").and_then(Json::as_i64).unwrap_or(0);
                let key = m
                    .get("key")
                    .and_then(Json::as_str)
                    .unwrap_or("")
                    .to_string();
                let val = value_in(m.get("value").unwrap_or(&Json::Null))?;
                meta.insert((uid, key), val);
            }
        }

        Ok(Self {
            prefix: input
                .get("prefix")
                .and_then(Json::as_str)
                .unwrap_or("wp_")
                .to_string(),
            blog_id: input.get("blog_id").and_then(Json::as_i64).unwrap_or(1),
            users_by_id,
            users_by_login,
            meta,
            roles,
        })
    }
}

impl UserObjectStore for MockUserStore {
    fn blog_prefix(&self, _site_id: i64) -> String {
        self.prefix.clone()
    }
    fn current_blog_id(&self) -> i64 {
        self.blog_id
    }
    fn get_data_by(&self, field: &str, value: &Value) -> Option<PhpArray> {
        match field {
            "id" => {
                let id = value.to_int();
                if id < 1 {
                    return None;
                }
                self.users_by_id.get(&id).cloned()
            }
            "login" => {
                let raw = String::from_utf8_lossy(&value.to_string_bytes())
                    .trim()
                    .to_string();
                if raw.is_empty() {
                    return None;
                }
                let uid = *self.users_by_login.get(&raw)?;
                self.users_by_id.get(&uid).cloned()
            }
            _ => None,
        }
    }
    fn get_user_meta_single(&self, user_id: i64, key: &str) -> Value {
        self.meta
            .get(&(user_id, key.to_string()))
            .cloned()
            .unwrap_or_else(|| Value::String(Vec::new()))
    }
    fn role_capabilities(&self, role: &str) -> Option<BTreeMap<String, bool>> {
        self.roles.get(role).cloned()
    }
}

fn hex_bytes(v: &Json) -> Result<Vec<u8>, String> {
    let s = v.as_str().ok_or("expected hex")?;
    if !s.len().is_multiple_of(2) {
        return Err("odd hex".into());
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).map_err(|e| e.to_string()))
        .collect()
}

fn hex_out(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn value_in(value: &Json) -> Result<Value, String> {
    match value {
        Json::Null => Ok(Value::Null),
        Json::Bool(b) => Ok(Value::Bool(*b)),
        Json::Number(n) => {
            if let Some(i) = n.as_i64() {
                Ok(Value::Int(i))
            } else {
                Ok(Value::Float(n.as_f64().ok_or("bad float")?))
            }
        }
        Json::String(s) => Ok(Value::String(s.as_bytes().to_vec())),
        Json::Array(items) => {
            let mut out = PhpArray::new();
            for (i, item) in items.iter().enumerate() {
                out.insert(Key::Int(i as i64), value_in(item)?);
            }
            Ok(Value::Array(out))
        }
        Json::Object(map) => {
            if let Some(h) = map.get("__hex") {
                return Ok(Value::String(hex_bytes(h)?));
            }
            if let Some(entries) = map.get("__assoc").and_then(Json::as_array) {
                let mut out = PhpArray::new();
                for e in entries {
                    let pair = e.as_array().ok_or("assoc pair")?;
                    let key = match &pair[0] {
                        Json::Number(n) => Key::Int(n.as_i64().ok_or("int key")?),
                        Json::String(s) => Key::from_bytes(s.as_bytes().to_vec()),
                        Json::Object(km) if km.contains_key("__hex") => {
                            Key::from_bytes(hex_bytes(&km["__hex"])?)
                        }
                        _ => return Err("bad key".into()),
                    };
                    out.insert(key, value_in(&pair[1])?);
                }
                return Ok(Value::Array(out));
            }
            let mut out = PhpArray::new();
            for (k, v) in map {
                out.insert(Key::from_bytes(k.as_bytes().to_vec()), value_in(v)?);
            }
            Ok(Value::Array(out))
        }
    }
}

fn value_out(value: &Value) -> Json {
    match value {
        Value::Null => Json::Null,
        Value::Bool(b) => json!(b),
        Value::Int(i) => json!(i),
        Value::Float(f) => json!(f),
        Value::String(b) => json!({"__hex": hex_out(b)}),
        Value::Array(arr) => {
            let mut entries = Vec::new();
            for (k, v) in arr.iter() {
                let kj = match k {
                    Key::Int(i) => json!(i),
                    Key::String(s) => json!({"__hex": hex_out(s)}),
                };
                entries.push(json!([kj, value_out(v)]));
            }
            json!({"__assoc": entries})
        }
        Value::Object { .. } => Json::Null,
    }
}

fn user_snapshot(u: &WpUserObject) -> Json {
    json!({
        "ID": u.id,
        "site_id": u.site_id,
        "cap_key": u.cap_key,
        "roles": u.roles,
        "caps": value_out(&Value::Array(u.caps.clone())),
        "has_read": u.allcaps.get(&Key::String(b"read".to_vec())).is_some_and(Value::to_bool),
        "has_edit_posts": u.allcaps.get(&Key::String(b"edit_posts".to_vec())).is_some_and(Value::to_bool),
        "data": value_out(&Value::Array(u.data.clone())),
    })
}

fn make_construct_arg(spec: &Json) -> Result<UserConstructArg, String> {
    if let Some(obj) = spec.get("object") {
        let Value::Array(arr) = value_in(obj)? else {
            return Err("object must be array".into());
        };
        return Ok(UserConstructArg::Object(arr));
    }
    Ok(UserConstructArg::Scalar(value_in(
        spec.get("scalar").unwrap_or(&Json::Null),
    )?))
}

pub fn replay(function: &str, input: &Json) -> Result<Json, String> {
    let mut ctx = Ctx::new();
    match function {
        "WP_User::__construct" => {
            let store = MockUserStore::from_input(input)?;
            let id_arg = make_construct_arg(input.get("id_arg").ok_or("missing id_arg")?)?;
            let name = value_in(input.get("name").unwrap_or(&Json::String(String::new())))?;
            let site_id = input.get("site_id").and_then(Json::as_i64).unwrap_or(0);
            let user = WpUserObject::construct(&store, id_arg, name, site_id);
            Ok(user_snapshot(&user))
        }
        "WP_User::__set" | "WP_User::__unset" => {
            let store = MockUserStore::from_input(input)?;
            let id_arg = make_construct_arg(input.get("id_arg").ok_or("missing id_arg")?)?;
            let mut user = WpUserObject::construct(&store, id_arg, Value::String(Vec::new()), 0);
            let ops = input
                .get("ops")
                .and_then(Json::as_array)
                .ok_or("missing ops")?;
            for op in ops {
                let kind = op.get("op").and_then(Json::as_str).ok_or("op")?;
                let key = op.get("key").and_then(Json::as_str).ok_or("key")?;
                if kind == "set" {
                    let val = value_in(op.get("value").unwrap_or(&Json::Null))?;
                    user.magic_set(&mut ctx, key, val);
                } else if kind == "unset" {
                    user.magic_unset(&mut ctx, key);
                }
            }
            Ok(user_snapshot(&user))
        }
        "WP_User::__call" => {
            let store = MockUserStore::from_input(input)?;
            let id_arg = make_construct_arg(input.get("id_arg").ok_or("missing id_arg")?)?;
            let mut user = WpUserObject::construct(&store, id_arg, Value::String(Vec::new()), 0);
            let method = input.get("method").and_then(Json::as_str).ok_or("method")?;
            let args: Vec<Value> = input
                .get("args")
                .and_then(Json::as_array)
                .map(|a| a.iter().map(value_in).collect::<Result<Vec<_>, _>>())
                .transpose()?
                .unwrap_or_default();
            let ret = user.magic_call(&mut ctx, &store, method, &args);
            Ok(json!({
                "return": value_out(&ret),
                "user": user_snapshot(&user),
            }))
        }
        "WP_User::_init_caps" => {
            let store = MockUserStore::from_input(input)?;
            let id_arg = make_construct_arg(input.get("id_arg").ok_or("missing id_arg")?)?;
            let mut user = WpUserObject::construct(&store, id_arg, Value::String(Vec::new()), 0);
            let cap_key = input.get("cap_key").and_then(Json::as_str).unwrap_or("");
            user.init_caps(&mut ctx, &store, cap_key);
            Ok(user_snapshot(&user))
        }
        "WP_User::for_blog" => {
            let store = MockUserStore::from_input(input)?;
            let id_arg = make_construct_arg(input.get("id_arg").ok_or("missing id_arg")?)?;
            let mut user = WpUserObject::construct(&store, id_arg, Value::String(Vec::new()), 0);
            let blog_id = input.get("arg_blog_id").and_then(Json::as_i64).unwrap_or(0);
            user.for_blog(&mut ctx, &store, blog_id);
            Ok(user_snapshot(&user))
        }
        "WP_User::for_site" => {
            let store = MockUserStore::from_input(input)?;
            let id_arg = make_construct_arg(input.get("id_arg").ok_or("missing id_arg")?)?;
            let mut user = WpUserObject::construct(&store, id_arg, Value::String(Vec::new()), 0);
            let site_id = input.get("arg_site_id").and_then(Json::as_i64).unwrap_or(0);
            user.for_site(&store, site_id);
            Ok(user_snapshot(&user))
        }
        "WP_User::get_caps_data" => {
            let store = MockUserStore::from_input(input)?;
            let id_arg = make_construct_arg(input.get("id_arg").ok_or("missing id_arg")?)?;
            let mut user = WpUserObject::construct(&store, id_arg, Value::String(Vec::new()), 0);
            if let Some(ck) = input.get("cap_key").and_then(Json::as_str) {
                user.cap_key = ck.to_string();
            }
            let caps = user.get_caps_data(&store);
            Ok(value_out(&Value::Array(caps)))
        }
        "WP_User::get_site_id" => {
            let store = MockUserStore::from_input(input)?;
            let id_arg = make_construct_arg(input.get("id_arg").ok_or("missing id_arg")?)?;
            let site_id = input.get("site_id").and_then(Json::as_i64).unwrap_or(0);
            let mut user =
                WpUserObject::construct(&store, id_arg, Value::String(Vec::new()), site_id);
            if let Some(new_site) = input.get("switch_site").and_then(Json::as_i64) {
                user.for_site(&store, new_site);
            }
            Ok(json!(user.get_site_id()))
        }
        "WP_User::level_reduction" => {
            let max_level = input.get("max").and_then(Json::as_i64).unwrap_or(0);
            let item = hex_bytes(input.get("item").ok_or("missing item")?)?;
            Ok(json!(WpUserObject::level_reduction(max_level, &item)))
        }
        "WP_Rewrite::__construct" => {
            let structure = hex_bytes(input.get("structure").ok_or("missing structure")?)?;
            let rw = RewriteState::new(&structure);
            Ok(json!({
                "permalink_structure": hex_out(&rw.permalink_structure),
                "front": hex_out(&rw.front),
                "root": hex_out(&rw.root),
                "use_trailing_slashes": rw.use_trailing_slashes,
                "use_verbose_page_rules": rw.use_verbose_page_rules,
                "using_permalinks": rw.using_permalinks(),
                "using_index_permalinks": rw.using_index_permalinks(),
            }))
        }
        "WP_Rewrite::iis7_url_rewrite_rules" => {
            let structure = hex_bytes(input.get("structure").ok_or("missing structure")?)?;
            let home = hex_bytes(input.get("home").ok_or("missing home")?)?;
            let add_parent = input
                .get("add_parent_tags")
                .and_then(Json::as_bool)
                .unwrap_or(false);
            if let Some(suffix) = input.get("filter_suffix")
                && !suffix.is_null()
            {
                let extra = hex_bytes(suffix)?;
                ctx.hooks().add(
                    "iis7_url_rewrite_rules",
                    "test_iis7",
                    10,
                    Callback {
                        function: Arc::new(move |_, args| {
                            let mut s =
                                args.first().map(Value::to_string_bytes).unwrap_or_default();
                            s.extend_from_slice(&extra);
                            Value::String(s)
                        }),
                        accepted_args: 1,
                    },
                );
            }
            let rw = RewriteState::new(&structure);
            let out = rw.iis7_url_rewrite_rules(&mut ctx, &home, add_parent);
            Ok(json!(hex_out(&out)))
        }
        "WP_Rewrite::set_permalink_structure" => {
            let initial = hex_bytes(input.get("initial").ok_or("initial")?)?;
            let next = hex_bytes(input.get("next").ok_or("next")?)?;
            let mut opts = RewriteOptions {
                permalink_structure: initial.clone(),
                ..Default::default()
            };
            let mut rw = RewriteState::new(&initial);
            let fired = Arc::new(AtomicUsize::new(0));
            type PermalinkChangeArgs = Option<(Vec<u8>, Vec<u8>)>;
            let last_args: Arc<std::sync::Mutex<PermalinkChangeArgs>> =
                Arc::new(std::sync::Mutex::new(None));
            let f2 = Arc::clone(&fired);
            let la2 = Arc::clone(&last_args);
            ctx.hooks().add(
                "permalink_structure_changed",
                "obs",
                10,
                Callback {
                    function: Arc::new(move |_, args| {
                        f2.fetch_add(1, Ordering::SeqCst);
                        let a = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        let b = args.get(1).map(Value::to_string_bytes).unwrap_or_default();
                        *la2.lock().unwrap() = Some((a, b));
                        Value::Null
                    }),
                    accepted_args: 2,
                },
            );
            rw.set_permalink_structure(&mut ctx, &mut opts, &next);
            let pair = last_args
                .lock()
                .unwrap()
                .as_ref()
                .map(|(a, b)| json!([hex_out(a), hex_out(b)]));
            Ok(json!({
                "option": hex_out(&opts.permalink_structure),
                "permalink_structure": hex_out(&rw.permalink_structure),
                "front": hex_out(&rw.front),
                "root": hex_out(&rw.root),
                "use_trailing_slashes": rw.use_trailing_slashes,
                "use_verbose_page_rules": rw.use_verbose_page_rules,
                "fired": fired.load(Ordering::SeqCst),
                "hook_args": pair,
            }))
        }
        "WP_Rewrite::set_category_base" => {
            let structure = hex_bytes(input.get("structure").ok_or("structure")?)?;
            let initial = hex_bytes(input.get("initial").ok_or("initial")?)?;
            let next = hex_bytes(input.get("next").ok_or("next")?)?;
            let mut opts = RewriteOptions {
                permalink_structure: structure.clone(),
                category_base: initial,
                ..Default::default()
            };
            let mut rw = RewriteState::new(&structure);
            rw.extra_rules.insert(
                Key::String(b"sentinel".to_vec()),
                Value::String(b"x".to_vec()),
            );
            rw.set_category_base(&mut opts, &next);
            Ok(json!({
                "option": hex_out(&opts.category_base),
                "reinitialized": rw.extra_rules.iter().next().is_none(),
            }))
        }
        "WP_Rewrite::set_tag_base" => {
            let structure = hex_bytes(input.get("structure").ok_or("structure")?)?;
            let initial = hex_bytes(input.get("initial").ok_or("initial")?)?;
            let next = hex_bytes(input.get("next").ok_or("next")?)?;
            let mut opts = RewriteOptions {
                permalink_structure: structure.clone(),
                tag_base: initial,
                ..Default::default()
            };
            let mut rw = RewriteState::new(&structure);
            rw.extra_rules.insert(
                Key::String(b"sentinel".to_vec()),
                Value::String(b"x".to_vec()),
            );
            rw.set_tag_base(&mut opts, &next);
            Ok(json!({
                "option": hex_out(&opts.tag_base),
                "reinitialized": rw.extra_rules.iter().next().is_none(),
            }))
        }
        "WP_Rewrite::refresh_rewrite_rules" => {
            let structure = hex_bytes(input.get("structure").ok_or("structure")?)?;
            let wp_loaded = input
                .get("wp_loaded")
                .and_then(Json::as_bool)
                .unwrap_or(true);
            let hard = input.get("hard").and_then(Json::as_bool).unwrap_or(true);
            let allow_hard = input
                .get("allow_hard")
                .and_then(Json::as_bool)
                .unwrap_or(true);
            if wp_loaded {
                wprs_hooks::do_action(&mut ctx, "wp_loaded", &[]);
            }
            let hard_filter_count = Arc::new(AtomicUsize::new(0));
            let hfc = Arc::clone(&hard_filter_count);
            ctx.hooks().add(
                "flush_rewrite_rules_hard",
                "obs_hard",
                10,
                Callback {
                    function: Arc::new(move |_, _| {
                        hfc.fetch_add(1, Ordering::SeqCst);
                        Value::Bool(allow_hard)
                    }),
                    accepted_args: 1,
                },
            );
            let dyn_filter_count = Arc::new(AtomicUsize::new(0));
            let dfc = Arc::clone(&dyn_filter_count);
            ctx.hooks().add(
                "wprs_book_rewrite_rules",
                "obs_dyn",
                10,
                Callback {
                    function: Arc::new(move |_, args| {
                        dfc.fetch_add(1, Ordering::SeqCst);
                        args.first()
                            .cloned()
                            .unwrap_or(Value::Array(PhpArray::new()))
                    }),
                    accepted_args: 1,
                },
            );
            let mut opts = RewriteOptions {
                permalink_structure: structure.clone(),
                ..Default::default()
            };
            let mut rw = RewriteState::new(&structure);
            let mut rules = PhpArray::new();
            if rw.using_permalinks() {
                rules.insert(
                    Key::String(b"book/([^/]+)/?$".to_vec()),
                    Value::String(b"index.php?wprs_book=$matches[1]".to_vec()),
                );
            }
            let permastructs = if rw.using_permalinks() {
                vec!["wprs_book".to_string()]
            } else {
                Vec::new()
            };
            let hard_ok = rw.refresh_rewrite_rules(&mut ctx, &mut opts, rules, &permastructs, hard);
            let deferred = !matches!(
                ctx.hooks()
                    .has("wp_loaded", Some("WP_Rewrite::flush_rules"), None),
                Value::Bool(false)
            );
            Ok(json!({
                "matches": hex_out(&rw.matches),
                "deferred": deferred,
                "saved_option": opts.rewrite_rules.is_some(),
                "has_rules": matches!(&rw.rules, Value::Array(a) if a.iter().next().is_some()),
                "dyn_filter_fired": dyn_filter_count.load(Ordering::SeqCst),
                "hard_filter_fired": hard_filter_count.load(Ordering::SeqCst),
                "hard_allowed": hard_ok,
            }))
        }
        "WP_Rewrite::page_uri_index" => {
            let rows_json = input
                .get("rows")
                .and_then(Json::as_array)
                .ok_or("missing rows")?;
            let mut rows = Vec::with_capacity(rows_json.len());
            for r in rows_json {
                rows.push(PageUriRow {
                    id: r.get("ID").and_then(Json::as_i64).unwrap_or(0),
                    post_name: hex_bytes(r.get("post_name").ok_or("post_name")?)?,
                    post_parent: r.get("post_parent").and_then(Json::as_i64).unwrap_or(0),
                    post_type: r
                        .get("post_type")
                        .and_then(Json::as_str)
                        .unwrap_or("page")
                        .to_string(),
                    post_status: r
                        .get("post_status")
                        .and_then(Json::as_str)
                        .unwrap_or("publish")
                        .to_string(),
                });
            }
            let (pages, atts) = RewriteState::page_uri_index(&rows);
            let p_out: Vec<Json> = pages
                .into_iter()
                .map(|(u, id)| json!([hex_out(&u), id]))
                .collect();
            let a_out: Vec<Json> = atts
                .into_iter()
                .map(|(u, id)| json!([hex_out(&u), id]))
                .collect();
            Ok(json!([p_out, a_out]))
        }
        other => Err(format!("unknown user/rewrite vector {other}")),
    }
}
