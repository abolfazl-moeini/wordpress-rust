//! Differential vector replay for:
//! - `wp-includes/rest-api/search/` (`WP_REST_Search_Handler`, `WP_REST_Post_Search_Handler`,
//!   `WP_REST_Term_Search_Handler`, `WP_REST_Post_Format_Search_Handler`)
//! - `wp-includes/rest-api/endpoints/class-wp-rest-search-controller.php` (`WP_REST_Search_Controller`)
//! - `wp-includes/rest-api/endpoints/class-wp-rest-sidebars-controller.php` (`WP_REST_Sidebars_Controller`)

use serde_json::{Map, Value as Json};
use std::sync::{Arc, Mutex};
use wprs_formatting::entities::EntityTables;
use wprs_formatting::escaping::EscapeContext;
use wprs_formatting::kses::{KsesContext, KsesState};
use wprs_formatting::protocols::{ProtocolContext, ProtocolState};
use wprs_formatting::url::UrlContext;
use wprs_formatting::utf8::Utf8Context;
use wprs_hooks::{Callback, HookContext, Hooks, apply_filters};
use wprs_model::rest_schema::RestTypeInfo;
use wprs_model::widgets_api::{
    WidgetRegistry, wp_get_sidebars_widgets, wp_map_sidebars_widgets,
    wp_remove_unregistered_widgets, wp_set_sidebars_widgets,
};
use wprs_php::{Key, PhpArray, Value};
use wprs_rest::request::WpRestRequest;
use wprs_rest::response::WpRestResponse;
use wprs_rest::search_controller::{
    RestOutcome, RestSearchContext, SearchHandler, SearchHandlerInput, SearchPostRecord,
    SearchTermRecord, WpRestCustomSearchHandler, WpRestPostFormatSearchHandler,
    WpRestPostSearchHandler, WpRestSearchController, WpRestSearchHandler, WpRestTermSearchHandler,
};
use wprs_rest::server_registry::RestServerRegistry;
use wprs_rest::sidebars_controller::{
    RestSidebarsContext, WpRestSidebarsController, pack_response, unpack_response,
};

fn key(name: &str) -> Key {
    Key::from_bytes(name.as_bytes().to_vec())
}

fn text(s: &str) -> Value {
    Value::String(s.as_bytes().to_vec())
}

fn json_to_value(v: &Json) -> Value {
    match v {
        Json::Null => Value::Null,
        Json::Bool(b) => Value::Bool(*b),
        Json::Number(n) => {
            if let Some(i) = n.as_i64() {
                Value::Int(i)
            } else {
                Value::Float(n.as_f64().unwrap_or(0.0))
            }
        }
        Json::String(s) => Value::String(s.as_bytes().to_vec()),
        Json::Array(items) => {
            let mut arr = PhpArray::new();
            for (i, item) in items.iter().enumerate() {
                arr.insert(Key::Int(i as i64), json_to_value(item));
            }
            Value::Array(arr)
        }
        Json::Object(map) => {
            let mut arr = PhpArray::new();
            for (k, val) in map {
                arr.insert(Key::from_bytes(k.as_bytes().to_vec()), json_to_value(val));
            }
            Value::Array(arr)
        }
    }
}

fn json_to_array(v: &Json) -> PhpArray {
    match json_to_value(v) {
        Value::Array(a) => a,
        _ => PhpArray::new(),
    }
}

fn response_to_wire_value(resp: &WpRestResponse) -> Value {
    let mut inner = PhpArray::new();
    inner.insert(key("data"), resp.get_data().clone());
    inner.insert(key("status"), Value::Int(resp.get_status()));
    inner.insert(key("headers"), resp.get_headers().clone());
    inner.insert(key("links"), Value::Array(resp.get_links().clone()));
    let mut wrap = PhpArray::new();
    wrap.insert(key("__rest_response"), Value::Array(inner));
    Value::Array(wrap)
}

fn outcome_to_wire_value(out: RestOutcome) -> Value {
    match out {
        RestOutcome::Response(resp) => response_to_wire_value(&resp),
        RestOutcome::Error(err) => err,
    }
}

fn wire_json(value: &Value) -> Json {
    match value {
        Value::Null => Json::Null,
        Value::Bool(b) => Json::Bool(*b),
        Value::Int(n) => Json::Number((*n).into()),
        Value::Float(f) => {
            let mut m = Map::new();
            let num = serde_json::Number::from_f64(*f)
                .map(Json::Number)
                .unwrap_or(Json::Null);
            m.insert("float".into(), num);
            Json::Object(m)
        }
        Value::String(bytes) => {
            let mut hex = String::with_capacity(bytes.len() * 2);
            for b in bytes {
                use std::fmt::Write;
                let _ = write!(&mut hex, "{b:02x}");
            }
            let mut m = Map::new();
            m.insert("bytes".into(), Json::String(hex));
            Json::Object(m)
        }
        Value::Array(arr) => {
            let entries: Vec<Json> = arr
                .iter()
                .map(|(k, v)| {
                    let kv = match k {
                        Key::Int(n) => Value::Int(*n),
                        Key::String(b) => Value::String(b.clone()),
                    };
                    Json::Array(vec![wire_json(&kv), wire_json(v)])
                })
                .collect();
            let mut m = Map::new();
            m.insert("array".into(), Json::Array(entries));
            Json::Object(m)
        }
        Value::Object { class, properties } if class == "WP_Error" => {
            let mut err = PhpArray::new();
            err.insert(
                key("code"),
                properties
                    .get_bytes(b"code")
                    .cloned()
                    .unwrap_or_else(|| text("")),
            );
            err.insert(
                key("message"),
                properties
                    .get_bytes(b"message")
                    .cloned()
                    .unwrap_or_else(|| text("")),
            );
            err.insert(
                key("data"),
                properties
                    .get_bytes(b"data")
                    .cloned()
                    .unwrap_or(Value::Null),
            );
            let mut wrap = PhpArray::new();
            wrap.insert(key("__wp_error"), Value::Array(err));
            wire_json(&Value::Array(wrap))
        }
        Value::Object { class, .. } => {
            let mut inner = PhpArray::new();
            inner.insert(key("__instance"), text(class));
            wire_json(&Value::Array(inner))
        }
    }
}

#[derive(Debug)]
struct VecErr;
impl std::fmt::Display for VecErr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("rest search/sidebars vector error")
    }
}

#[derive(Clone, Debug)]
struct FixturePostType {
    name: Vec<u8>,
    public: bool,
    show_in_rest: bool,
    rest_base: Vec<u8>,
    supports_title: bool,
}

#[derive(Clone, Debug)]
struct FixtureTaxonomy {
    name: Vec<u8>,
    public: bool,
    show_in_rest: bool,
    rest_base: Vec<u8>,
}

#[derive(Clone, Debug)]
struct FixturePost {
    id: i64,
    post_type: Vec<u8>,
    post_title: Vec<u8>,
    post_content: Vec<u8>,
    post_name: Vec<u8>,
    post_password: Vec<u8>,
    post_date: Vec<u8>,
}

#[derive(Clone, Debug)]
struct FixtureTerm {
    term_id: i64,
    taxonomy: Vec<u8>,
    name: Vec<u8>,
    slug: Vec<u8>,
}

struct RssCtx {
    hooks: Hooks<Self>,
    utf8: Option<bool>,
    entities: EntityTables,
    protocols: ProtocolState,
    kses: KsesState<VecErr>,
    post_types: Vec<FixturePostType>,
    taxonomies: Vec<FixtureTaxonomy>,
    posts: Vec<FixturePost>,
    terms: Vec<FixtureTerm>,
    post_formats: Vec<Vec<u8>>,
    additional_fields: PhpArray,
    widget_registry: WidgetRegistry,
    user_id: i64,
    block_theme: bool,
}

impl RssCtx {
    fn new() -> Self {
        Self {
            hooks: Hooks::new(Arc::new(wprs_hooks::Registry::default())),
            utf8: None,
            entities: EntityTables::default(),
            protocols: ProtocolState::default(),
            kses: KsesState::default(),
            post_types: vec![
                FixturePostType {
                    name: b"post".to_vec(),
                    public: true,
                    show_in_rest: true,
                    rest_base: b"posts".to_vec(),
                    supports_title: true,
                },
                FixturePostType {
                    name: b"page".to_vec(),
                    public: true,
                    show_in_rest: true,
                    rest_base: b"pages".to_vec(),
                    supports_title: true,
                },
                FixturePostType {
                    name: b"attachment".to_vec(),
                    public: true,
                    show_in_rest: true,
                    rest_base: b"media".to_vec(),
                    supports_title: true,
                },
            ],
            taxonomies: vec![
                FixtureTaxonomy {
                    name: b"category".to_vec(),
                    public: true,
                    show_in_rest: true,
                    rest_base: b"categories".to_vec(),
                },
                FixtureTaxonomy {
                    name: b"post_tag".to_vec(),
                    public: true,
                    show_in_rest: true,
                    rest_base: b"tags".to_vec(),
                },
            ],
            posts: Vec::new(),
            terms: Vec::new(),
            post_formats: Vec::new(),
            additional_fields: PhpArray::new(),
            widget_registry: WidgetRegistry::default(),
            user_id: 0,
            block_theme: true,
        }
    }
}

impl HookContext for RssCtx {
    fn hooks(&mut self) -> &mut Hooks<Self> {
        &mut self.hooks
    }
}

impl Utf8Context for RssCtx {
    type Error = VecErr;
    fn cached_utf8_charset(&mut self) -> &mut Option<bool> {
        &mut self.utf8
    }
    fn blog_charset(&mut self) -> Result<Value, Self::Error> {
        Ok(Value::String(b"UTF-8".to_vec()))
    }
}

impl EscapeContext for RssCtx {
    fn entity_tables(&self) -> &EntityTables {
        &self.entities
    }
}

impl ProtocolContext for RssCtx {
    fn protocol_state(&mut self) -> &mut ProtocolState {
        &mut self.protocols
    }
}

impl UrlContext for RssCtx {
    fn url_entity_tables(&self) -> &EntityTables {
        &self.entities
    }
}

impl KsesContext for RssCtx {
    fn kses_state(&mut self) -> &mut KsesState<Self::Error> {
        &mut self.kses
    }
}

fn contains_ci(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() {
        return true;
    }
    let h = haystack.to_ascii_lowercase();
    let n = needle.to_ascii_lowercase();
    h.windows(n.len()).any(|w| w == n.as_slice())
}

fn value_to_int_list(v: Option<&Value>) -> Vec<i64> {
    match v {
        Some(Value::Array(a)) => a.iter().map(|(_, x)| x.to_int()).collect(),
        Some(Value::Int(n)) => vec![*n],
        _ => Vec::new(),
    }
}

fn value_to_byte_list(v: Option<&Value>) -> Vec<Vec<u8>> {
    match v {
        Some(Value::Array(a)) => a.iter().map(|(_, x)| x.to_string_bytes()).collect(),
        Some(Value::String(s)) => vec![s.clone()],
        _ => Vec::new(),
    }
}

impl RestSearchContext for RssCtx {
    fn get_public_rest_post_types(&self) -> Vec<Vec<u8>> {
        self.post_types
            .iter()
            .filter(|pt| pt.public && pt.show_in_rest)
            .map(|pt| pt.name.clone())
            .collect()
    }

    fn get_public_rest_taxonomies(&self) -> Vec<Vec<u8>> {
        self.taxonomies
            .iter()
            .filter(|tx| tx.public && tx.show_in_rest)
            .map(|tx| tx.name.clone())
            .collect()
    }

    fn search_query_posts(&mut self, query_args: &PhpArray) -> (Vec<i64>, i64) {
        let post_types = value_to_byte_list(query_args.get_bytes(b"post_type"));
        let search = query_args
            .get_bytes(b"s")
            .map(Value::to_string_bytes)
            .unwrap_or_default();
        let include = value_to_int_list(query_args.get_bytes(b"post__in"));
        // In WP_Query, post__in takes precedence over post__not_in.
        let exclude = if include.is_empty() {
            value_to_int_list(query_args.get_bytes(b"post__not_in"))
        } else {
            Vec::new()
        };
        let paged = query_args
            .get_bytes(b"paged")
            .map_or(1, Value::to_int)
            .max(1);
        let per_page = query_args
            .get_bytes(b"posts_per_page")
            .map_or(10, Value::to_int);

        let mut matched: Vec<&FixturePost> = self
            .posts
            .iter()
            .filter(|p| {
                if !post_types.is_empty() && !post_types.contains(&p.post_type) {
                    return false;
                }
                if !include.is_empty() && !include.contains(&p.id) {
                    return false;
                }
                if !exclude.is_empty() && exclude.contains(&p.id) {
                    return false;
                }
                if !search.is_empty() {
                    // WP_Query excludes password-protected posts from search for logged-out users.
                    if !p.post_password.is_empty() {
                        return false;
                    }
                    if !contains_ci(&p.post_title, &search)
                        && !contains_ci(&p.post_content, &search)
                    {
                        return false;
                    }
                }
                true
            })
            .collect();

        matched.sort_by(|a, b| b.post_date.cmp(&a.post_date).then_with(|| b.id.cmp(&a.id)));
        let raw_total = matched.len() as i64;
        let offset = ((paged - 1) * per_page).max(0) as usize;
        let ids: Vec<i64> = matched
            .into_iter()
            .skip(offset)
            .take(per_page.max(0) as usize)
            .map(|p| p.id)
            .collect();
        // WP_Query::set_found_posts() skips setting found_posts when $this->posts is empty.
        let total = if ids.is_empty() { 0 } else { raw_total };
        (ids, total)
    }

    fn get_search_post(&self, id: i64) -> Option<SearchPostRecord> {
        self.posts
            .iter()
            .find(|p| p.id == id)
            .map(|p| SearchPostRecord {
                id: p.id,
                post_type: p.post_type.clone(),
            })
    }

    fn post_type_supports_title(&self, post_type: &[u8]) -> bool {
        self.post_types
            .iter()
            .find(|pt| pt.name.as_slice() == post_type)
            .is_some_and(|pt| pt.supports_title)
    }

    fn get_the_title_for_search(&mut self, post_id: i64) -> Vec<u8> {
        let Some(p) = self.posts.iter().find(|p| p.id == post_id).cloned() else {
            return Vec::new();
        };
        let mut title = p.post_title;
        if !p.post_password.is_empty() {
            let fmt = apply_filters(
                self,
                "protected_title_format",
                text("Protected: %s"),
                &[Value::Object {
                    class: "WP_Post".into(),
                    properties: PhpArray::new(),
                }],
            )
            .to_string_bytes();
            if let Some(pos) = fmt.windows(2).position(|w| w == b"%s") {
                let mut out = Vec::new();
                out.extend_from_slice(&fmt[..pos]);
                out.extend_from_slice(&title);
                out.extend_from_slice(&fmt[pos + 2..]);
                title = out;
            }
        }
        title
    }

    fn get_permalink_for_search(&mut self, post_id: i64) -> Vec<u8> {
        let Some(p) = self.posts.iter().find(|p| p.id == post_id) else {
            return Vec::new();
        };
        if p.post_type == b"post" {
            format!("https://example.test/?p={}", p.id).into_bytes()
        } else if p.post_type == b"page" {
            format!("https://example.test/?page_id={}", p.id).into_bytes()
        } else {
            format!(
                "https://example.test/?{}={}",
                String::from_utf8_lossy(&p.post_type),
                String::from_utf8_lossy(&p.post_name)
            )
            .into_bytes()
        }
    }

    fn rest_type_info_for_post_type(&self, post_type: &[u8]) -> Option<RestTypeInfo> {
        let pt = self
            .post_types
            .iter()
            .find(|pt| pt.name.as_slice() == post_type)?;
        Some(RestTypeInfo {
            name: pt.name.clone(),
            show_in_rest: pt.show_in_rest,
            rest_namespace: text("wp/v2"),
            rest_base: Value::String(pt.rest_base.clone()),
        })
    }

    fn search_query_terms(&mut self, query_args: &PhpArray) -> (Vec<i64>, Value) {
        let taxonomies = value_to_byte_list(query_args.get_bytes(b"taxonomy"));
        let search = query_args
            .get_bytes(b"search")
            .map(Value::to_string_bytes)
            .unwrap_or_default();
        let include = value_to_int_list(query_args.get_bytes(b"include"));
        let exclude = if include.is_empty() {
            value_to_int_list(query_args.get_bytes(b"exclude"))
        } else {
            Vec::new()
        };
        let offset = query_args
            .get_bytes(b"offset")
            .map_or(0, Value::to_int)
            .max(0) as usize;
        let number = query_args
            .get_bytes(b"number")
            .map_or(0, Value::to_int)
            .max(0) as usize;

        let mut matched: Vec<&FixtureTerm> = self
            .terms
            .iter()
            .filter(|t| {
                if !taxonomies.is_empty() && !taxonomies.contains(&t.taxonomy) {
                    return false;
                }
                if !include.is_empty() && !include.contains(&t.term_id) {
                    return false;
                }
                if !exclude.is_empty() && exclude.contains(&t.term_id) {
                    return false;
                }
                if !search.is_empty()
                    && !contains_ci(&t.name, &search)
                    && !contains_ci(&t.slug, &search)
                {
                    return false;
                }
                true
            })
            .collect();

        matched.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.term_id.cmp(&b.term_id)));
        let count = matched.len();
        let ids: Vec<i64> = if number > 0 {
            matched
                .into_iter()
                .skip(offset)
                .take(number)
                .map(|t| t.term_id)
                .collect()
        } else {
            matched
                .into_iter()
                .skip(offset)
                .map(|t| t.term_id)
                .collect()
        };
        // wp_count_terms returns a numeric string when > 0, and '0' (falsy -> 0) when 0.
        let total = if count == 0 {
            Value::Int(0)
        } else {
            Value::String(count.to_string().into_bytes())
        };
        (ids, total)
    }

    fn get_search_term(&self, id: i64) -> Option<SearchTermRecord> {
        self.terms
            .iter()
            .find(|t| t.term_id == id)
            .map(|t| SearchTermRecord {
                term_id: t.term_id,
                name: t.name.clone(),
                taxonomy: t.taxonomy.clone(),
            })
    }

    fn get_term_link_for_search(&mut self, id: i64) -> Vec<u8> {
        let Some(t) = self.terms.iter().find(|t| t.term_id == id) else {
            return Vec::new();
        };
        if t.taxonomy == b"category" {
            format!("https://example.test/?cat={}", t.term_id).into_bytes()
        } else if t.taxonomy == b"post_tag" {
            format!(
                "https://example.test/?tag={}",
                String::from_utf8_lossy(&t.slug)
            )
            .into_bytes()
        } else {
            format!(
                "https://example.test/?{}={}",
                String::from_utf8_lossy(&t.taxonomy),
                String::from_utf8_lossy(&t.slug)
            )
            .into_bytes()
        }
    }

    fn rest_type_info_for_taxonomy(&self, taxonomy: &[u8]) -> Option<RestTypeInfo> {
        let tx = self
            .taxonomies
            .iter()
            .find(|tx| tx.name.as_slice() == taxonomy)?;
        Some(RestTypeInfo {
            name: tx.name.clone(),
            show_in_rest: tx.show_in_rest,
            rest_namespace: text("wp/v2"),
            rest_base: Value::String(tx.rest_base.clone()),
        })
    }

    fn get_post_format_strings(&self) -> Vec<(Vec<u8>, Vec<u8>)> {
        vec![
            (b"standard".to_vec(), b"Standard".to_vec()),
            (b"aside".to_vec(), b"Aside".to_vec()),
            (b"chat".to_vec(), b"Chat".to_vec()),
            (b"gallery".to_vec(), b"Gallery".to_vec()),
            (b"link".to_vec(), b"Link".to_vec()),
            (b"image".to_vec(), b"Image".to_vec()),
            (b"quote".to_vec(), b"Quote".to_vec()),
            (b"status".to_vec(), b"Status".to_vec()),
            (b"video".to_vec(), b"Video".to_vec()),
            (b"audio".to_vec(), b"Audio".to_vec()),
        ]
    }

    fn get_post_format_link(&mut self, slug: &[u8]) -> Option<Vec<u8>> {
        if self.post_formats.iter().any(|s| s.as_slice() == slug) {
            Some(
                format!(
                    "https://example.test/?post_format={}",
                    String::from_utf8_lossy(slug)
                )
                .into_bytes(),
            )
        } else {
            None
        }
    }

    fn rest_url_for_search(&mut self, path: &[u8]) -> Vec<u8> {
        let trimmed = path.strip_prefix(b"/").unwrap_or(path);
        [
            b"https://example.test/index.php?rest_route=/".as_slice(),
            trimmed,
        ]
        .concat()
    }

    fn additional_fields(&self) -> &PhpArray {
        &self.additional_fields
    }

    fn invoke_additional_field_get(
        &mut self,
        _callback: &Value,
        object: &PhpArray,
        _field_name: &[u8],
        _request: &WpRestRequest,
        object_type: &Value,
    ) -> Value {
        let id = object
            .get_bytes(b"id")
            .map(Value::to_string_bytes)
            .unwrap_or_else(|| b"none".to_vec());
        let mut out = b"extra:".to_vec();
        out.extend_from_slice(&object_type.to_string_bytes());
        out.push(b':');
        out.extend_from_slice(&id);
        Value::String(out)
    }
}

impl RestSidebarsContext for RssCtx {
    fn widget_registry(&self) -> &WidgetRegistry {
        &self.widget_registry
    }

    fn widget_registry_mut(&mut self) -> &mut WidgetRegistry {
        &mut self.widget_registry
    }

    fn run_retrieve_widgets(&mut self) {
        let allowed: Vec<Value> = self
            .widget_registry
            .widgets
            .iter()
            .map(|(k, _)| match k {
                Key::Int(n) => Value::Int(*n),
                Key::String(s) => Value::String(s.clone()),
            })
            .collect();
        let sw = match &self.widget_registry.sidebars_widgets_option {
            Value::Array(a) => a.clone(),
            _ => PhpArray::new(),
        };
        let cleaned = wp_remove_unregistered_widgets(&self.widget_registry, &sw, &allowed);
        let mapped =
            wp_map_sidebars_widgets(&self.widget_registry, &Value::Array(cleaned), &Value::Null);
        wp_set_sidebars_widgets(&mut self.widget_registry, &mapped);
    }

    fn current_user_can(&self, capability: &[u8]) -> bool {
        capability == b"edit_theme_options" && self.user_id == 1
    }

    fn is_user_logged_in(&self) -> bool {
        self.user_id != 0
    }

    fn is_block_theme(&self) -> bool {
        self.block_theme
    }

    fn rest_url_for_sidebars(&mut self, path: &[u8]) -> Vec<u8> {
        self.rest_url_for_search(path)
    }

    fn additional_fields(&self) -> &PhpArray {
        &self.additional_fields
    }

    fn invoke_additional_field_get(
        &mut self,
        callback: &Value,
        object: &PhpArray,
        field_name: &[u8],
        request: &WpRestRequest,
        object_type: &Value,
    ) -> Value {
        RestSearchContext::invoke_additional_field_get(
            self,
            callback,
            object,
            field_name,
            request,
            object_type,
        )
    }
}

fn load_fixtures(ctx: &mut RssCtx, input: &Json) {
    if let Some(pts) = input.get("extra_post_types").and_then(Json::as_array) {
        for pt in pts {
            let name = pt[0].as_str().unwrap_or("").as_bytes().to_vec();
            let args = &pt[1];
            let public = args.get("public").and_then(Json::as_bool).unwrap_or(false);
            let show_in_rest = args
                .get("show_in_rest")
                .and_then(Json::as_bool)
                .unwrap_or(false);
            let supports_title = args
                .get("supports")
                .and_then(Json::as_array)
                .is_none_or(|s| s.iter().any(|x| x.as_str() == Some("title")));
            ctx.post_types.push(FixturePostType {
                rest_base: name.clone(),
                name,
                public,
                show_in_rest,
                supports_title,
            });
        }
    }
    if let Some(txs) = input.get("extra_taxonomies").and_then(Json::as_array) {
        for tx in txs {
            let name = tx[0].as_str().unwrap_or("").as_bytes().to_vec();
            let args = &tx[1];
            let public = args.get("public").and_then(Json::as_bool).unwrap_or(false);
            let show_in_rest = args
                .get("show_in_rest")
                .and_then(Json::as_bool)
                .unwrap_or(false);
            ctx.taxonomies.push(FixtureTaxonomy {
                rest_base: name.clone(),
                name,
                public,
                show_in_rest,
            });
        }
    }
    if let Some(posts) = input.get("posts").and_then(Json::as_array) {
        for p in posts {
            let title = p
                .get("post_title")
                .and_then(Json::as_str)
                .unwrap_or("")
                .as_bytes()
                .to_vec();
            let content = p
                .get("post_content")
                .and_then(Json::as_str)
                .map(|s| s.as_bytes().to_vec())
                .unwrap_or_else(|| title.clone());
            ctx.posts.push(FixturePost {
                id: p.get("id").and_then(Json::as_i64).unwrap_or(0),
                post_type: p
                    .get("post_type")
                    .and_then(Json::as_str)
                    .unwrap_or("post")
                    .as_bytes()
                    .to_vec(),
                post_title: title,
                post_content: content,
                post_name: p
                    .get("post_name")
                    .and_then(Json::as_str)
                    .unwrap_or("")
                    .as_bytes()
                    .to_vec(),
                post_password: p
                    .get("post_password")
                    .and_then(Json::as_str)
                    .unwrap_or("")
                    .as_bytes()
                    .to_vec(),
                post_date: p
                    .get("post_date")
                    .and_then(Json::as_str)
                    .unwrap_or("2026-01-01 00:00:00")
                    .as_bytes()
                    .to_vec(),
            });
        }
    }
    if let Some(terms) = input.get("terms").and_then(Json::as_array) {
        for t in terms {
            ctx.terms.push(FixtureTerm {
                term_id: t.get("term_id").and_then(Json::as_i64).unwrap_or(0),
                taxonomy: t
                    .get("taxonomy")
                    .and_then(Json::as_str)
                    .unwrap_or("category")
                    .as_bytes()
                    .to_vec(),
                name: t
                    .get("name")
                    .and_then(Json::as_str)
                    .unwrap_or("")
                    .as_bytes()
                    .to_vec(),
                slug: t
                    .get("slug")
                    .and_then(Json::as_str)
                    .unwrap_or("")
                    .as_bytes()
                    .to_vec(),
            });
        }
    }
    if let Some(fmts) = input.get("post_formats").and_then(Json::as_array) {
        for f in fmts {
            if let Some(s) = f.as_str() {
                ctx.post_formats.push(s.as_bytes().to_vec());
            }
        }
    }
}

fn reset_sidebars(ctx: &mut RssCtx, input: &Json) {
    let mut reg = WidgetRegistry::default();
    if let Some(sidebars) = input.get("sidebars").and_then(Json::as_array) {
        for sb in sidebars {
            let sb_arr = json_to_array(sb);
            let id = sb.get("id").and_then(Json::as_str).unwrap_or("");
            reg.sidebars.insert(key(id), Value::Array(sb_arr));
        }
    }
    if let Some(widgets) = input.get("registered_widgets").and_then(Json::as_array) {
        for w in widgets {
            if let Some(wid) = w.as_str() {
                let mut w_arr = PhpArray::new();
                w_arr.insert(key("id"), text(wid));
                w_arr.insert(key("name"), text(wid));
                reg.widgets.insert(key(wid), Value::Array(w_arr));
            }
        }
    }
    if let Some(sw) = input.get("sidebars_widgets") {
        let sw_val = json_to_value(sw);
        reg.sidebars_widgets_cache = sw_val.clone();
        reg.sidebars_widgets_option = sw_val;
    }
    ctx.widget_registry = reg;
}

fn make_search_ctrl(ctx: &mut RssCtx) -> WpRestSearchController {
    let h_post = SearchHandler::Post(WpRestPostSearchHandler::new(ctx));
    let h_term = SearchHandler::Term(WpRestTermSearchHandler::new(ctx));
    let h_fmt = SearchHandler::PostFormat(WpRestPostFormatSearchHandler::new());
    WpRestSearchController::new(
        ctx,
        vec![
            SearchHandlerInput::Valid(h_post),
            SearchHandlerInput::Valid(h_term),
            SearchHandlerInput::Valid(h_fmt),
        ],
    )
}

fn make_fields_vec(v: &Json) -> Vec<Vec<u8>> {
    v.as_array()
        .map(|a| {
            a.iter()
                .map(|x| x.as_str().unwrap_or("").as_bytes().to_vec())
                .collect()
        })
        .unwrap_or_default()
}

pub fn evaluate(function: &str, input: Json) -> Result<Json, Box<dyn std::error::Error>> {
    let mut ctx = RssCtx::new();
    load_fixtures(&mut ctx, &input);

    let dep_log: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(Vec::new()));
    let diw_log: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(Vec::new()));
    {
        let log_clone = Arc::clone(&dep_log);
        ctx.hooks().add(
            "deprecated_function_run",
            "wprs_dep_log",
            10,
            Callback {
                accepted_args: 3,
                function: Arc::new(move |_, args| {
                    let mut entry = PhpArray::new();
                    for (i, a) in args.iter().take(3).enumerate() {
                        entry.insert(Key::Int(i as i64), a.clone());
                    }
                    log_clone.lock().unwrap().push(Value::Array(entry));
                    Value::Null
                }),
            },
        );
    }
    {
        let log_clone = Arc::clone(&diw_log);
        ctx.hooks().add(
            "doing_it_wrong_run",
            "wprs_diw_log",
            10,
            Callback {
                accepted_args: 3,
                function: Arc::new(move |_, args| {
                    let mut entry = PhpArray::new();
                    for (i, a) in args.iter().take(3).enumerate() {
                        entry.insert(Key::Int(i as i64), a.clone());
                    }
                    log_clone.lock().unwrap().push(Value::Array(entry));
                    Value::Null
                }),
            },
        );
    }

    let ops = input
        .get("ops")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default();
    let mut out = PhpArray::new();

    if function == "WP_REST_Search_Handler::search_items" {
        for (idx, op) in ops.iter().enumerate() {
            let m = op[0].as_str().unwrap_or("");
            let val = match m {
                "custom_handler_info" => {
                    let ty = op[1].as_str().unwrap_or("").as_bytes().to_vec();
                    let subs = make_fields_vec(&op[2]);
                    let mut h = WpRestCustomSearchHandler::new(ty.clone(), subs.clone());
                    let mut ids_arr = PhpArray::new();
                    ids_arr.insert(Key::Int(0), Value::Int(7));
                    let mut sr = PhpArray::new();
                    sr.insert(key("ids"), Value::Array(ids_arr));
                    sr.insert(key("total"), Value::Int(1));
                    h.search_result = sr;

                    let mut item = PhpArray::new();
                    item.insert(key("id"), Value::Int(7));
                    item.insert(key("title"), text("Custom 7"));
                    item.insert(key("url"), text("https://example.test/custom/7"));
                    item.insert(key("type"), Value::String(ty));
                    item.insert(
                        key("subtype"),
                        Value::String(subs.first().cloned().unwrap_or_default()),
                    );
                    h.items.push((Value::Int(7), item));

                    let mut self_l = PhpArray::new();
                    self_l.insert(key("href"), text("https://example.test/custom/7"));
                    let mut links = PhpArray::new();
                    links.insert(key("self"), Value::Array(self_l));
                    h.links.push((Value::Int(7), links));

                    let mut req = WpRestRequest::new(
                        b"GET",
                        text("/wp/v2/search"),
                        Value::Array(PhpArray::new()),
                    );
                    let mut res = PhpArray::new();
                    res.insert(key("type"), Value::String(h.get_type().to_vec()));
                    res.insert(key("subtypes"), Value::Array(h.get_subtypes().clone()));
                    res.insert(
                        key("search"),
                        Value::Array(h.search_items(&mut ctx, &mut req)),
                    );
                    res.insert(
                        key("item"),
                        Value::Array(h.prepare_item(
                            &mut ctx,
                            &Value::Int(7),
                            &[b"id".to_vec(), b"title".to_vec(), b"type".to_vec()],
                        )),
                    );
                    res.insert(
                        key("links"),
                        Value::Array(h.prepare_item_links(&mut ctx, &Value::Int(7))),
                    );
                    Value::Array(res)
                }
                "post_handler_info" => {
                    let h = WpRestPostSearchHandler::new(&ctx);
                    let mut res = PhpArray::new();
                    res.insert(key("type"), Value::String(h.get_type().to_vec()));
                    res.insert(key("subtypes"), Value::Array(h.get_subtypes().clone()));
                    Value::Array(res)
                }
                "post_protected_title_format" => {
                    let h = WpRestPostSearchHandler::new(&ctx);
                    Value::String(h.protected_title_format())
                }
                "post_search_items" => {
                    let h = WpRestPostSearchHandler::new(&ctx);
                    let mut req = WpRestRequest::new(
                        b"GET",
                        text("/wp/v2/search"),
                        Value::Array(PhpArray::new()),
                    );
                    if let Some(map) = op[1].as_object() {
                        for (k, v) in map {
                            req.set_param(&mut ctx, &text(k), &json_to_value(v));
                        }
                    }
                    let hook_log: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(Vec::new()));
                    let with_hook = op[2].as_bool().unwrap_or(false);
                    if with_hook {
                        let lc = Arc::clone(&hook_log);
                        ctx.hooks().add(
                            "rest_post_search_query",
                            "wprs_psq",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(move |_, args| {
                                    let mut qa = match args.first() {
                                        Some(Value::Array(a)) => a.clone(),
                                        _ => PhpArray::new(),
                                    };
                                    lc.lock().unwrap().push(Value::Array(qa.clone()));
                                    let mut excl = PhpArray::new();
                                    excl.insert(Key::Int(0), Value::Int(91002));
                                    qa.insert(key("post__not_in"), Value::Array(excl));
                                    Value::Array(qa)
                                }),
                            },
                        );
                    }
                    let sr = h.search_items(&mut ctx, &mut req);
                    if with_hook {
                        ctx.hooks().remove("rest_post_search_query", "wprs_psq", 10);
                    }
                    let mut hl = PhpArray::new();
                    for (i, item) in hook_log.lock().unwrap().iter().enumerate() {
                        hl.insert(Key::Int(i as i64), item.clone());
                    }
                    let mut res = PhpArray::new();
                    res.insert(key("result"), Value::Array(sr));
                    res.insert(key("hook_log"), Value::Array(hl));
                    Value::Array(res)
                }
                "post_prepare_item" => {
                    let h = WpRestPostSearchHandler::new(&ctx);
                    let id = json_to_value(&op[1]);
                    let fields = make_fields_vec(&op[2]);
                    Value::Array(h.prepare_item(&mut ctx, &id, &fields))
                }
                "post_prepare_item_links" => {
                    let h = WpRestPostSearchHandler::new(&ctx);
                    let id = json_to_value(&op[1]);
                    Value::Array(h.prepare_item_links(&mut ctx, &id))
                }
                "post_detect_rest_item_route" => {
                    dep_log.lock().unwrap().clear();
                    let h = WpRestPostSearchHandler::new(&ctx);
                    let pid = op[1].as_i64().unwrap_or(0);
                    let post = ctx.get_search_post(pid).unwrap();
                    let route = h.detect_rest_item_route(&mut ctx, &post);
                    let mut dl = PhpArray::new();
                    for (i, item) in dep_log.lock().unwrap().iter().enumerate() {
                        dl.insert(Key::Int(i as i64), item.clone());
                    }
                    let mut res = PhpArray::new();
                    res.insert(key("route"), route);
                    res.insert(key("deprecated"), Value::Array(dl));
                    Value::Array(res)
                }
                "term_handler_info" => {
                    let h = WpRestTermSearchHandler::new(&ctx);
                    let mut res = PhpArray::new();
                    res.insert(key("type"), Value::String(h.get_type().to_vec()));
                    res.insert(key("subtypes"), Value::Array(h.get_subtypes().clone()));
                    Value::Array(res)
                }
                "term_search_items" => {
                    let h = WpRestTermSearchHandler::new(&ctx);
                    let mut req = WpRestRequest::new(
                        b"GET",
                        text("/wp/v2/search"),
                        Value::Array(PhpArray::new()),
                    );
                    if let Some(map) = op[1].as_object() {
                        for (k, v) in map {
                            req.set_param(&mut ctx, &text(k), &json_to_value(v));
                        }
                    }
                    let hook_log: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(Vec::new()));
                    let with_hook = op[2].as_bool().unwrap_or(false);
                    if with_hook {
                        let lc = Arc::clone(&hook_log);
                        ctx.hooks().add(
                            "rest_term_search_query",
                            "wprs_tsq",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(move |_, args| {
                                    let mut qa = match args.first() {
                                        Some(Value::Array(a)) => a.clone(),
                                        _ => PhpArray::new(),
                                    };
                                    lc.lock().unwrap().push(Value::Array(qa.clone()));
                                    let mut excl = PhpArray::new();
                                    excl.insert(Key::Int(0), Value::Int(91202));
                                    qa.insert(key("exclude"), Value::Array(excl));
                                    Value::Array(qa)
                                }),
                            },
                        );
                    }
                    let sr = h.search_items(&mut ctx, &mut req);
                    if with_hook {
                        ctx.hooks().remove("rest_term_search_query", "wprs_tsq", 10);
                    }
                    let mut hl = PhpArray::new();
                    for (i, item) in hook_log.lock().unwrap().iter().enumerate() {
                        hl.insert(Key::Int(i as i64), item.clone());
                    }
                    let mut res = PhpArray::new();
                    res.insert(key("result"), Value::Array(sr));
                    res.insert(key("hook_log"), Value::Array(hl));
                    Value::Array(res)
                }
                "term_prepare_item" => {
                    let h = WpRestTermSearchHandler::new(&ctx);
                    let id = json_to_value(&op[1]);
                    let fields = make_fields_vec(&op[2]);
                    Value::Array(h.prepare_item(&mut ctx, &id, &fields))
                }
                "term_prepare_item_links" => {
                    let h = WpRestTermSearchHandler::new(&ctx);
                    let id = json_to_value(&op[1]);
                    Value::Array(h.prepare_item_links(&mut ctx, &id))
                }
                "format_handler_info" => {
                    let h = WpRestPostFormatSearchHandler::new();
                    let mut res = PhpArray::new();
                    res.insert(key("type"), Value::String(h.get_type().to_vec()));
                    res.insert(key("subtypes"), Value::Array(h.get_subtypes().clone()));
                    Value::Array(res)
                }
                "format_search_items" => {
                    let h = WpRestPostFormatSearchHandler::new();
                    let mut req = WpRestRequest::new(
                        b"GET",
                        text("/wp/v2/search"),
                        Value::Array(PhpArray::new()),
                    );
                    if let Some(map) = op[1].as_object() {
                        for (k, v) in map {
                            req.set_param(&mut ctx, &text(k), &json_to_value(v));
                        }
                    }
                    let hook_log: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(Vec::new()));
                    let with_hook = op[2].as_bool().unwrap_or(false);
                    if with_hook {
                        let lc = Arc::clone(&hook_log);
                        ctx.hooks().add(
                            "rest_post_format_search_query",
                            "wprs_fsq",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(move |_, args| {
                                    let mut qa = match args.first() {
                                        Some(Value::Array(a)) => a.clone(),
                                        _ => PhpArray::new(),
                                    };
                                    lc.lock().unwrap().push(Value::Array(qa.clone()));
                                    qa.insert(key("search"), text("aside"));
                                    Value::Array(qa)
                                }),
                            },
                        );
                    }
                    let sr = h.search_items(&mut ctx, &mut req);
                    if with_hook {
                        ctx.hooks()
                            .remove("rest_post_format_search_query", "wprs_fsq", 10);
                    }
                    let mut hl = PhpArray::new();
                    for (i, item) in hook_log.lock().unwrap().iter().enumerate() {
                        hl.insert(Key::Int(i as i64), item.clone());
                    }
                    let mut res = PhpArray::new();
                    res.insert(key("result"), Value::Array(sr));
                    res.insert(key("hook_log"), Value::Array(hl));
                    Value::Array(res)
                }
                "format_prepare_item" => {
                    let h = WpRestPostFormatSearchHandler::new();
                    let id = json_to_value(&op[1]);
                    let fields = make_fields_vec(&op[2]);
                    Value::Array(h.prepare_item(&mut ctx, &id, &fields))
                }
                "format_prepare_item_links" => {
                    let h = WpRestPostFormatSearchHandler::new();
                    let id = json_to_value(&op[1]);
                    Value::Array(h.prepare_item_links(&mut ctx, &id))
                }
                other => return Err(format!("unknown op {other}").into()),
            };
            out.insert(Key::Int(idx as i64), val);
        }
    } else if function == "WP_REST_Search_Controller::get_item_schema" {
        let add_fields = input
            .get("additional_fields")
            .map(json_to_array)
            .unwrap_or_default();

        for (idx, op) in ops.iter().enumerate() {
            let m = op[0].as_str().unwrap_or("");
            let val = match m {
                "construct_with_invalid" => {
                    diw_log.lock().unwrap().clear();
                    let h_post = SearchHandler::Post(WpRestPostSearchHandler::new(&ctx));
                    let mut ctrl = WpRestSearchController::new(
                        &mut ctx,
                        vec![
                            SearchHandlerInput::Valid(h_post),
                            SearchHandlerInput::Invalid,
                            SearchHandlerInput::Invalid,
                        ],
                    );
                    let schema = ctrl.get_item_schema(&ctx);
                    let types = schema
                        .get_bytes(b"properties")
                        .and_then(|v| match v {
                            Value::Array(p) => p.get_bytes(b"type"),
                            _ => None,
                        })
                        .and_then(|v| match v {
                            Value::Array(t) => t.get_bytes(b"enum").cloned(),
                            _ => None,
                        })
                        .unwrap_or(Value::Null);
                    let mut dl = PhpArray::new();
                    for (i, item) in diw_log.lock().unwrap().iter().enumerate() {
                        dl.insert(Key::Int(i as i64), item.clone());
                    }
                    let mut res = PhpArray::new();
                    res.insert(key("schema_types"), types);
                    res.insert(key("doing_it_wrong"), Value::Array(dl));
                    Value::Array(res)
                }
                "register_routes" => {
                    ctx.additional_fields = PhpArray::new();
                    let mut srv = RestServerRegistry::new(&mut ctx);
                    let mut ctrl = make_search_ctrl(&mut ctx);
                    ctrl.register_routes(&mut ctx, &mut srv);
                    Value::Array(srv.get_routes(&mut ctx, &text("wp/v2")))
                }
                "get_items_permission_check" => {
                    let ctrl = make_search_ctrl(&mut ctx);
                    let req = WpRestRequest::new(
                        b"GET",
                        text("/wp/v2/search"),
                        Value::Array(PhpArray::new()),
                    );
                    ctrl.get_items_permission_check(&req)
                }
                "get_item_schema" => {
                    ctx.additional_fields = if op[1].as_bool().unwrap_or(false) {
                        add_fields.clone()
                    } else {
                        PhpArray::new()
                    };
                    let mut ctrl = make_search_ctrl(&mut ctx);
                    Value::Array(ctrl.get_item_schema(&ctx))
                }
                "get_public_item_schema" => {
                    ctx.additional_fields = if op[1].as_bool().unwrap_or(false) {
                        add_fields.clone()
                    } else {
                        PhpArray::new()
                    };
                    let mut ctrl = make_search_ctrl(&mut ctx);
                    let _ = ctrl.get_item_schema(&ctx);
                    Value::Array(ctrl.base.get_public_item_schema(&ctx.additional_fields))
                }
                "get_collection_params" => {
                    ctx.additional_fields = PhpArray::new();
                    let mut ctrl = make_search_ctrl(&mut ctx);
                    Value::Array(ctrl.get_collection_params(&ctx))
                }
                "get_search_handler" => {
                    let ctrl = make_search_ctrl(&mut ctx);
                    let mut req = WpRestRequest::new(
                        b"GET",
                        text("/wp/v2/search"),
                        Value::Array(PhpArray::new()),
                    );
                    if !op[1].is_null() {
                        req.set_param(&mut ctx, &text("type"), &json_to_value(&op[1]));
                    }
                    match ctrl.get_search_handler(&mut ctx, &mut req) {
                        Ok(h) => {
                            let class = match h {
                                SearchHandler::Post(_) => "WP_REST_Post_Search_Handler",
                                SearchHandler::Term(_) => "WP_REST_Term_Search_Handler",
                                SearchHandler::PostFormat(_) => {
                                    "WP_REST_Post_Format_Search_Handler"
                                }
                                SearchHandler::Custom(_) => "Wprs_Custom_Search_Handler",
                            };
                            Value::Object {
                                class: class.into(),
                                properties: PhpArray::new(),
                            }
                        }
                        Err(e) => e,
                    }
                }
                "sanitize_subtypes" => {
                    ctx.additional_fields = PhpArray::new();
                    let mut ctrl = make_search_ctrl(&mut ctx);
                    let mut attrs = PhpArray::new();
                    attrs.insert(key("args"), Value::Array(ctrl.get_collection_params(&ctx)));
                    let mut req =
                        WpRestRequest::new(b"GET", text("/wp/v2/search"), Value::Array(attrs));
                    req.set_param(&mut ctx, &text("type"), &json_to_value(&op[2]));
                    let sub_val = json_to_value(&op[1]);
                    ctrl.sanitize_subtypes(&mut ctx, &sub_val, &mut req, b"subtype")
                }
                "prepare_item_for_response" => {
                    ctx.additional_fields = if op[3].as_bool().unwrap_or(false) {
                        add_fields.clone()
                    } else {
                        PhpArray::new()
                    };
                    let mut ctrl = make_search_ctrl(&mut ctx);
                    let mut req = WpRestRequest::new(
                        b"GET",
                        text("/wp/v2/search"),
                        Value::Array(PhpArray::new()),
                    );
                    if let Some(map) = op[2].as_object() {
                        for (k, v) in map {
                            req.set_param(&mut ctx, &text(k), &json_to_value(v));
                        }
                    }
                    let resp =
                        ctrl.prepare_item_for_response(&mut ctx, &json_to_value(&op[1]), &mut req);
                    response_to_wire_value(&resp)
                }
                "get_items" => {
                    ctx.additional_fields = PhpArray::new();
                    let mut ctrl = make_search_ctrl(&mut ctx);
                    let method = op[1].as_str().unwrap_or("GET").as_bytes();
                    let mut req = WpRestRequest::new(
                        method,
                        text("/wp/v2/search"),
                        Value::Array(PhpArray::new()),
                    );
                    req.set_query_params(json_to_value(&op[2]));
                    outcome_to_wire_value(ctrl.get_items(&mut ctx, &mut req))
                }
                "get_items_bad_handler" => {
                    let mut bad =
                        WpRestCustomSearchHandler::new(b"broken".to_vec(), vec![b"b".to_vec()]);
                    let mut sr = PhpArray::new();
                    sr.insert(key("ids"), text("not-an-array"));
                    bad.search_result = sr;
                    let mut ctrl = WpRestSearchController::new(
                        &mut ctx,
                        vec![SearchHandlerInput::Valid(SearchHandler::Custom(bad))],
                    );
                    let mut req = WpRestRequest::new(
                        b"GET",
                        text("/wp/v2/search"),
                        Value::Array(PhpArray::new()),
                    );
                    req.set_param(&mut ctx, &text("type"), &text("broken"));
                    req.set_param(&mut ctx, &text("page"), &Value::Int(1));
                    req.set_param(&mut ctx, &text("per_page"), &Value::Int(10));
                    outcome_to_wire_value(ctrl.get_items(&mut ctx, &mut req))
                }
                other => return Err(format!("unknown op {other}").into()),
            };
            out.insert(Key::Int(idx as i64), val);
        }
    } else if function == "WP_REST_Sidebars_Controller::get_items" {
        let add_fields = input
            .get("additional_fields")
            .map(json_to_array)
            .unwrap_or_default();
        reset_sidebars(&mut ctx, &input);

        for (idx, op) in ops.iter().enumerate() {
            let m = op[0].as_str().unwrap_or("");
            let val = match m {
                "controller_meta" => {
                    let ctrl = WpRestSidebarsController::new();
                    let mut res = PhpArray::new();
                    res.insert(key("class"), text("WP_REST_Sidebars_Controller"));
                    res.insert(
                        key("widgets_retrieved"),
                        Value::Bool(ctrl.widgets_retrieved()),
                    );
                    Value::Array(res)
                }
                "register_routes" => {
                    ctx.additional_fields = PhpArray::new();
                    let mut srv = RestServerRegistry::new(&mut ctx);
                    let mut ctrl = WpRestSidebarsController::new();
                    ctrl.register_routes(&mut ctx, &mut srv);
                    Value::Array(srv.get_routes(&mut ctx, &text("wp/v2")))
                }
                "get_item_schema" => {
                    ctx.additional_fields = if op[1].as_bool().unwrap_or(false) {
                        add_fields.clone()
                    } else {
                        PhpArray::new()
                    };
                    let mut ctrl = WpRestSidebarsController::new();
                    Value::Array(ctrl.get_item_schema(&ctx))
                }
                "check_read_permission" => {
                    let ctrl = WpRestSidebarsController::new();
                    let sb = json_to_array(&op[1]);
                    Value::Bool(ctrl.check_read_permission(&sb))
                }
                "get_sidebar" => {
                    let ctrl = WpRestSidebarsController::new();
                    ctrl.get_sidebar(&ctx, &json_to_value(&op[1]))
                        .unwrap_or(Value::Null)
                }
                "retrieve_widgets_once" => {
                    let mut ctrl = WpRestSidebarsController::new();
                    let before = ctrl.widgets_retrieved();
                    ctrl.retrieve_widgets(&mut ctx);
                    let after1 = ctrl.widgets_retrieved();
                    ctrl.retrieve_widgets(&mut ctx);
                    let after2 = ctrl.widgets_retrieved();
                    let mut res = PhpArray::new();
                    res.insert(Key::Int(0), Value::Bool(before));
                    res.insert(Key::Int(1), Value::Bool(after1));
                    res.insert(Key::Int(2), Value::Bool(after2));
                    Value::Array(res)
                }
                "set_user" => {
                    ctx.user_id = op[1].as_i64().unwrap_or(0);
                    let mut res = PhpArray::new();
                    res.insert(key("user_id"), Value::Int(ctx.user_id));
                    res.insert(key("logged_in"), Value::Bool(ctx.user_id != 0));
                    Value::Array(res)
                }
                "do_permissions_check" => {
                    let ctrl = WpRestSidebarsController::new();
                    ctrl.do_permissions_check(&ctx)
                }
                "update_item_permissions_check" => {
                    let ctrl = WpRestSidebarsController::new();
                    let req = WpRestRequest::new(
                        b"PUT",
                        text("/wp/v2/sidebars/sidebar-1"),
                        Value::Array(PhpArray::new()),
                    );
                    ctrl.update_item_permissions_check(&ctx, &req)
                }
                "get_item_permissions_check" => {
                    reset_sidebars(&mut ctx, &input);
                    let mut ctrl = WpRestSidebarsController::new();
                    let id_str = op[1].as_str().unwrap_or("");
                    let mut req = WpRestRequest::new(
                        b"GET",
                        text(&format!("/wp/v2/sidebars/{id_str}")),
                        Value::Array(PhpArray::new()),
                    );
                    req.set_param(&mut ctx, &text("id"), &text(id_str));
                    ctrl.get_item_permissions_check(&mut ctx, &mut req)
                }
                "get_items_permissions_check" => {
                    reset_sidebars(&mut ctx, &input);
                    if !op[1].as_bool().unwrap_or(false)
                        && let Some(Value::Array(sb)) = ctx
                            .widget_registry
                            .sidebars
                            .get(&key("sidebar-pub"))
                            .cloned()
                    {
                        let mut sb = sb;
                        sb.insert(key("show_in_rest"), Value::Bool(false));
                        ctx.widget_registry
                            .sidebars
                            .insert(key("sidebar-pub"), Value::Array(sb));
                    }
                    let mut ctrl = WpRestSidebarsController::new();
                    let req = WpRestRequest::new(
                        b"GET",
                        text("/wp/v2/sidebars"),
                        Value::Array(PhpArray::new()),
                    );
                    ctrl.get_items_permissions_check(&mut ctx, &req)
                }
                "get_items" => {
                    reset_sidebars(&mut ctx, &input);
                    ctx.block_theme = op[2].as_bool().unwrap_or(true);
                    ctx.additional_fields = PhpArray::new();
                    let mut ctrl = WpRestSidebarsController::new();
                    let method = op[1].as_str().unwrap_or("GET").as_bytes();
                    let mut req = WpRestRequest::new(
                        method,
                        text("/wp/v2/sidebars"),
                        Value::Array(PhpArray::new()),
                    );
                    if let Some(map) = op[3].as_object() {
                        for (k, v) in map {
                            req.set_param(&mut ctx, &text(k), &json_to_value(v));
                        }
                    }
                    let resp = ctrl.get_items(&mut ctx, &mut req);
                    response_to_wire_value(&resp)
                }
                "get_item" => {
                    reset_sidebars(&mut ctx, &input);
                    ctx.block_theme = op[2].as_bool().unwrap_or(true);
                    let method = op[1].as_str().unwrap_or("GET").as_bytes();
                    let id_str = op[3].as_str().unwrap_or("");
                    let mut add_extra = false;
                    let mut req = WpRestRequest::new(
                        method,
                        text(&format!("/wp/v2/sidebars/{id_str}")),
                        Value::Array(PhpArray::new()),
                    );
                    req.set_param(&mut ctx, &text("id"), &text(id_str));
                    if let Some(map) = op[4].as_object() {
                        for (k, v) in map {
                            if k == "add_extra" {
                                add_extra = v.as_bool().unwrap_or(false);
                            } else {
                                req.set_param(&mut ctx, &text(k), &json_to_value(v));
                            }
                        }
                    }
                    ctx.additional_fields = if add_extra {
                        add_fields.clone()
                    } else {
                        PhpArray::new()
                    };
                    let mut ctrl = WpRestSidebarsController::new();
                    outcome_to_wire_value(ctrl.get_item(&mut ctx, &mut req))
                }
                "prepare_links" => {
                    let ctrl = WpRestSidebarsController::new();
                    let sb = json_to_array(&op[1]);
                    Value::Array(ctrl.prepare_links(&mut ctx, &sb))
                }
                "prepare_item_with_filter" => {
                    reset_sidebars(&mut ctx, &input);
                    ctx.block_theme = true;
                    ctx.additional_fields = PhpArray::new();
                    let hook_log: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(Vec::new()));
                    let lc = Arc::clone(&hook_log);
                    ctx.hooks().add(
                        "rest_prepare_sidebar",
                        "wprs_rps",
                        10,
                        Callback {
                            accepted_args: 3,
                            function: Arc::new(move |_, args| {
                                let resp_val = args.first().cloned().unwrap_or(Value::Null);
                                let raw_id = match args.get(1) {
                                    Some(Value::Array(raw)) => {
                                        raw.get_bytes(b"id").cloned().unwrap_or(Value::Null)
                                    }
                                    _ => Value::Null,
                                };
                                lc.lock().unwrap().push(raw_id);
                                let fallback = WpRestResponse::new(
                                    Value::Null,
                                    &Value::Int(200),
                                    Value::Array(PhpArray::new()),
                                );
                                let mut resp = unpack_response(resp_val, fallback);
                                resp.header(&text("X-Wprs-Sidebar"), &text("filtered"), true);
                                pack_response(&resp)
                            }),
                        },
                    );
                    let mut ctrl = WpRestSidebarsController::new();
                    let method = op[1].as_str().unwrap_or("GET").as_bytes();
                    let id_str = op[2].as_str().unwrap_or("");
                    let mut req = WpRestRequest::new(
                        method,
                        text(&format!("/wp/v2/sidebars/{id_str}")),
                        Value::Array(PhpArray::new()),
                    );
                    let raw = match ctrl.get_sidebar(&ctx, &text(id_str)) {
                        Some(Value::Array(s)) => s,
                        _ => PhpArray::new(),
                    };
                    let resp = ctrl.prepare_item_for_response(&mut ctx, &raw, &mut req);
                    ctx.hooks().remove("rest_prepare_sidebar", "wprs_rps", 10);
                    let mut hl = PhpArray::new();
                    for (i, item) in hook_log.lock().unwrap().iter().enumerate() {
                        hl.insert(Key::Int(i as i64), item.clone());
                    }
                    let mut res = PhpArray::new();
                    res.insert(key("response"), response_to_wire_value(&resp));
                    res.insert(key("hook_log"), Value::Array(hl));
                    Value::Array(res)
                }
                "update_item" => {
                    ctx.block_theme = op[3].as_bool().unwrap_or(true);
                    ctx.additional_fields = PhpArray::new();
                    let hook_log: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(Vec::new()));
                    let lc = Arc::clone(&hook_log);
                    ctx.hooks().add(
                        "rest_save_sidebar",
                        "wprs_rss",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(move |_, args| {
                                let sb_id = match args.first() {
                                    Some(Value::Array(sb)) => {
                                        sb.get_bytes(b"id").cloned().unwrap_or(Value::Null)
                                    }
                                    _ => Value::Null,
                                };
                                let req_ctx = match args.get(1) {
                                    Some(Value::Object { properties, .. }) => properties
                                        .get_bytes(b"context")
                                        .cloned()
                                        .unwrap_or(Value::Null),
                                    _ => Value::Null,
                                };
                                let mut entry = PhpArray::new();
                                entry.insert(key("id"), sb_id);
                                entry.insert(key("context"), req_ctx);
                                lc.lock().unwrap().push(Value::Array(entry));
                                Value::Null
                            }),
                        },
                    );
                    let mut ctrl = WpRestSidebarsController::new();
                    let id_str = op[1].as_str().unwrap_or("");
                    let mut req = WpRestRequest::new(
                        b"PUT",
                        text(&format!("/wp/v2/sidebars/{id_str}")),
                        Value::Array(PhpArray::new()),
                    );
                    req.set_param(&mut ctx, &text("id"), &text(id_str));
                    if !op[2].is_null() {
                        req.set_param(&mut ctx, &text("widgets"), &json_to_value(&op[2]));
                    }
                    let resp = ctrl.update_item(&mut ctx, &mut req);
                    ctx.hooks().remove("rest_save_sidebar", "wprs_rss", 10);
                    let mut reg = ctx.widget_registry.clone();
                    let saved = wp_get_sidebars_widgets(&mut ctx, &mut reg);
                    ctx.widget_registry = reg;
                    let mut hl = PhpArray::new();
                    for (i, item) in hook_log.lock().unwrap().iter().enumerate() {
                        hl.insert(Key::Int(i as i64), item.clone());
                    }
                    let mut res = PhpArray::new();
                    res.insert(key("response"), response_to_wire_value(&resp));
                    res.insert(key("saved_sidebars_widgets"), saved);
                    res.insert(key("hook_log"), Value::Array(hl));
                    Value::Array(res)
                }
                other => return Err(format!("unknown op {other}").into()),
            };
            out.insert(Key::Int(idx as i64), val);
        }
    } else {
        return Err(format!("unknown function {function}").into());
    }

    Ok(wire_json(&Value::Array(out)))
}
