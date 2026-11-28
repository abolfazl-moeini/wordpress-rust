//! Differential vectors for the post.php field readers and sanitizers
//! (`sanitize_post_field`, `sanitize_post`, `get_post_field`, `get_post_status`,
//! `get_post_type`, `get_post_mime_type`, `wp_get_post_parent_id`).

use super::{decode_hex, hex_bytes, php_array_in, value_in};
use crate::url_vectors::transport;
use serde_json::{Value as Json, json};
use std::{collections::HashMap, sync::Arc};
use wprs_formatting::{entities::EntityTables, escaping::EscapeContext, utf8::Utf8Context};
use wprs_hooks::{Callback, HookContext, Hooks, apply_filters};
use wprs_model::post_api::PostStatusRegistry;
use wprs_model::post_attachments::{
    AttachmentContext, get_attached_file, wp_attachment_is, wp_get_attachment_caption,
    wp_get_attachment_metadata, wp_get_attachment_url, wp_get_original_image_url,
};
use wprs_model::post_cache::{clean_attachment_cache, update_post_cache};
use wprs_model::post_read::{
    PostApiContext, get_enclosed, get_page_uri, get_post_ancestors, get_post_custom_keys,
    get_post_custom_values, get_post_field, get_post_mime_type, get_post_status, get_post_type,
    get_pung, get_to_ping, is_post_publicly_viewable, new_wp_post, sanitize_post,
    sanitize_post_field, wp_get_post_parent_id, wp_post_from_row, wp_transition_post_status,
};
use wprs_php::{Key, PhpArray, Value};

#[derive(Debug)]
struct VecErr;
impl std::fmt::Display for VecErr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("vector context error")
    }
}
impl std::error::Error for VecErr {}

#[derive(Default)]
struct FieldCtx {
    hooks: Hooks<Self>,
    entities: EntityTables,
    protocols: wprs_formatting::protocols::ProtocolState,
    utf8_cache: Option<bool>,
    posts: HashMap<i64, PhpArray>,
    trash_status: HashMap<i64, Value>,
    meta: HashMap<(i64, Vec<u8>), Value>,
    meta_all: HashMap<i64, PhpArray>,
    calls: Vec<Json>,
    upload: PhpArray,
    global: Option<Value>,
    rich: bool,
}

impl HookContext for FieldCtx {
    fn hooks(&mut self) -> &mut Hooks<Self> {
        &mut self.hooks
    }
}

impl Utf8Context for FieldCtx {
    type Error = VecErr;
    fn cached_utf8_charset(&mut self) -> &mut Option<bool> {
        &mut self.utf8_cache
    }
    fn blog_charset(&mut self) -> Result<Value, Self::Error> {
        Ok(Value::String(b"UTF-8".to_vec()))
    }
}

impl wprs_formatting::protocols::ProtocolContext for FieldCtx {
    fn protocol_state(&mut self) -> &mut wprs_formatting::protocols::ProtocolState {
        &mut self.protocols
    }
}

impl wprs_formatting::url::UrlContext for FieldCtx {
    fn url_entity_tables(&self) -> &EntityTables {
        &self.entities
    }
}

impl EscapeContext for FieldCtx {
    fn entity_tables(&self) -> &EntityTables {
        &self.entities
    }
}

impl PostApiContext for FieldCtx {
    fn user_can_richedit(&mut self) -> bool {
        let rich = Value::Bool(self.rich);
        apply_filters(self, "user_can_richedit", rich, &[]).to_bool()
    }
    fn get_post_instance(&mut self, id: i64) -> Option<Value> {
        if id <= 0 {
            return None;
        }
        let row = self.posts.get(&id)?.clone();
        wp_post_from_row(self, &row).ok()
    }
    fn get_post_meta_single(&mut self, id: i64, key: &[u8]) -> Value {
        if let Some(value) = self.meta.get(&(id, key.to_vec())) {
            return value.clone();
        }
        if key == b"_wp_trash_meta_status" {
            return self
                .trash_status
                .get(&id)
                .cloned()
                .unwrap_or(Value::String(Vec::new()));
        }
        Value::String(Vec::new())
    }
    fn get_post_meta_all(&mut self, id: i64) -> PhpArray {
        self.meta_all.get(&id).cloned().unwrap_or_default()
    }
    fn global_post(&mut self) -> Option<Value> {
        self.global.clone()
    }
}

impl AttachmentContext for FieldCtx {
    fn set_front_end_url_scheme(&mut self, url: Vec<u8>) -> Vec<u8> {
        // The oracle runs without TLS or a wp-admin screen.
        url
    }
    fn wp_get_upload_dir(&mut self) -> PhpArray {
        self.upload.clone()
    }
    fn allowed_mime_types(&mut self) -> Vec<(String, String)> {
        wprs_media::mime::allowed_mime_types(false)
            .into_iter()
            .map(|(ext, mime)| (ext.to_owned(), mime.to_owned()))
            .collect()
    }
}

/// `{"obj": {"class", "props"}}` becomes a `WP_Post` or `stdClass` value.
fn post_arg(v: &Json) -> Result<Value, String> {
    if let Some(obj) = v.get("obj") {
        let class = obj
            .get("class")
            .and_then(Json::as_str)
            .unwrap_or("stdClass");
        let props = php_array_in(obj.get("props").ok_or("missing props")?)?;
        return Ok(if class == "WP_Post" {
            new_wp_post(&props)
        } else {
            Value::Object {
                class: "stdClass".to_owned(),
                properties: props,
            }
        });
    }
    value_in(v)
}

fn trace_names(ctx: &mut FieldCtx, input: &Json) -> Result<(), String> {
    for name in input
        .get("trace")
        .and_then(Json::as_array)
        .into_iter()
        .flatten()
    {
        let name_bytes = hex_bytes(name)?;
        let hook = String::from_utf8_lossy(&name_bytes).into_owned();
        let tag = name_bytes.clone();
        ctx.hooks.add(
            &hook,
            "trace",
            10,
            Callback {
                function: Arc::new(move |_, args| {
                    let mut out = args.first().map(Value::to_string_bytes).unwrap_or_default();
                    out.push(b'[');
                    out.extend_from_slice(&tag);
                    out.push(b':');
                    for (i, extra) in args.iter().skip(1).enumerate() {
                        if i > 0 {
                            out.push(b':');
                        }
                        match extra {
                            Value::Object { .. } => out.extend_from_slice(b"obj"),
                            other => out.extend_from_slice(&other.to_string_bytes()),
                        }
                    }
                    out.push(b']');
                    Value::String(out)
                }),
                accepted_args: 3,
            },
        );
    }
    Ok(())
}

fn build_ctx(input: &Json) -> Result<FieldCtx, String> {
    let mut ctx = FieldCtx {
        rich: input.get("rich").and_then(Json::as_bool).unwrap_or(false),
        ..FieldCtx::default()
    };
    trace_names(&mut ctx, input)?;
    for post in input
        .get("posts")
        .and_then(Json::as_array)
        .into_iter()
        .flatten()
    {
        let id = post.get("id").and_then(Json::as_i64).ok_or("missing id")?;
        ctx.posts
            .insert(id, php_array_in(post.get("row").ok_or("missing row")?)?);
        for entry in post
            .get("meta")
            .and_then(Json::as_array)
            .into_iter()
            .flatten()
        {
            let key = hex_bytes(&entry[0])?;
            ctx.meta.insert((id, key), value_in(&entry[1])?);
        }
        for entry in post
            .get("meta_all")
            .and_then(Json::as_array)
            .into_iter()
            .flatten()
        {
            let key = Key::from_bytes(hex_bytes(&entry[0])?);
            let mut values = PhpArray::new();
            for (i, v) in entry[1].as_array().into_iter().flatten().enumerate() {
                values.insert(Key::Int(i as i64), value_in(v)?);
            }
            ctx.meta_all
                .entry(id)
                .or_default()
                .insert(key, Value::Array(values));
        }
        if let Some(status) = post.get("trash_status").and_then(Json::as_str) {
            ctx.trash_status
                .insert(id, Value::String(decode_hex(status)?));
        }
    }
    for (hook, field) in [
        ("is_post_type_viewable", "type_filter"),
        ("is_post_status_viewable", "status_filter"),
    ] {
        if let Some(answer) = input.get(field).and_then(Json::as_bool) {
            ctx.hooks.add(
                hook,
                "answer",
                10,
                Callback {
                    function: Arc::new(move |_, _| Value::Bool(answer)),
                    accepted_args: 1,
                },
            );
        }
    }
    if let Some(upload) = input.get("upload") {
        ctx.upload = php_array_in(upload)?;
    }
    if input.get("ext_mode").and_then(Json::as_str) == Some("extend") {
        for hook in ["wp_audio_extensions", "wp_video_extensions"] {
            ctx.hooks.add(
                hook,
                "ext",
                10,
                Callback {
                    function: Arc::new(|_, args| {
                        let mut list = match args.first() {
                            Some(Value::Array(list)) => list.clone(),
                            _ => PhpArray::new(),
                        };
                        let next = list.iter().count() as i64;
                        list.insert(wprs_php::Key::Int(next), Value::String(b"zzz".to_vec()));
                        Value::Array(list)
                    }),
                    accepted_args: 1,
                },
            );
        }
    }
    if let Some(mode) = input.get("meta_mode").and_then(Json::as_str) {
        let mode = mode.to_owned();
        ctx.hooks.add(
            "wp_get_attachment_metadata",
            "mode",
            10,
            Callback {
                function: Arc::new(move |_, args| {
                    let data = args.first().cloned().unwrap_or(Value::Null);
                    match mode.as_str() {
                        "scalar" => Value::String(b"x".to_vec()),
                        "badsizes" => match data {
                            Value::Array(mut list) => {
                                list.insert(
                                    wprs_php::Key::from_bytes(b"sizes".to_vec()),
                                    Value::String(b"x".to_vec()),
                                );
                                Value::Array(list)
                            }
                            other => other,
                        },
                        _ => match data {
                            Value::Array(mut list) => {
                                list.insert(
                                    wprs_php::Key::from_bytes(b"extra".to_vec()),
                                    Value::Int(1),
                                );
                                Value::Array(list)
                            }
                            other => other,
                        },
                    }
                }),
                accepted_args: 2,
            },
        );
    }
    if let Some(global) = input.get("global").filter(|g| !g.is_null()) {
        ctx.global = Some(post_arg(global)?);
    }
    Ok(ctx)
}

pub(super) fn replay(function: &str, input: &Json) -> Result<Json, String> {
    let mut ctx = build_ctx(input)?;
    let context = |name: &str| hex_bytes(input.get(name).ok_or_else(|| format!("missing {name}"))?);
    let result = match function {
        "sanitize_post_field" => {
            let field = hex_bytes(input.get("field").ok_or("missing field")?)?;
            let value = value_in(input.get("value").ok_or("missing value")?)?;
            let post_id = value_in(input.get("post_id").ok_or("missing post_id")?)?;
            sanitize_post_field(&mut ctx, &field, value, &post_id, &context("context")?)
        }
        "sanitize_post" => {
            let fields = php_array_in(input.get("post").ok_or("missing post")?)?;
            let as_object = input
                .get("as_object")
                .and_then(Json::as_bool)
                .unwrap_or(false);
            let post = if as_object {
                if input.get("class").and_then(Json::as_str) == Some("WP_Post") {
                    new_wp_post(&fields)
                } else {
                    Value::Object {
                        class: "stdClass".to_owned(),
                        properties: fields,
                    }
                }
            } else {
                Value::Array(fields)
            };
            sanitize_post(&mut ctx, post, &context("context")?).map(|out| match out {
                Value::Object { properties, .. } => Value::Array(properties),
                other => other,
            })
        }
        "get_post_field" => {
            let field = hex_bytes(input.get("field").ok_or("missing field")?)?;
            let arg = post_arg(input.get("arg").ok_or("missing arg")?)?;
            get_post_field(&mut ctx, &field, &arg, &context("context")?)
        }
        "get_attached_file" => {
            let id = input.get("id").and_then(Json::as_i64).unwrap_or(0);
            let unfiltered = input
                .get("unfiltered")
                .and_then(Json::as_bool)
                .unwrap_or(false);
            Ok(get_attached_file(&mut ctx, id, unfiltered))
        }
        "wp_get_attachment_caption" => {
            let id = input.get("id").and_then(Json::as_i64).unwrap_or(0);
            wp_get_attachment_caption(&mut ctx, id)
        }
        "wp_get_attachment_url" => {
            let id = input.get("id").and_then(Json::as_i64).unwrap_or(0);
            wp_get_attachment_url(&mut ctx, id)
        }
        "wp_get_original_image_url" => {
            let id = input.get("id").and_then(Json::as_i64).unwrap_or(0);
            wp_get_original_image_url(&mut ctx, id)
        }
        "wp_get_attachment_metadata" => {
            let id = input.get("id").and_then(Json::as_i64).unwrap_or(0);
            let unfiltered = input
                .get("unfiltered")
                .and_then(Json::as_bool)
                .unwrap_or(false);
            wp_get_attachment_metadata(&mut ctx, id, unfiltered)
        }
        "get_post_custom_keys" => {
            let post_id = value_in(input.get("post_id").ok_or("missing post_id")?)?;
            get_post_custom_keys(&mut ctx, &post_id)
        }
        "get_post_custom_values" => {
            let key = value_in(input.get("key").ok_or("missing key")?)?;
            let post_id = value_in(input.get("post_id").ok_or("missing post_id")?)?;
            get_post_custom_values(&mut ctx, &key, &post_id)
        }
        "get_enclosed" => {
            let post_id = value_in(input.get("post_id").ok_or("missing post_id")?)?;
            get_enclosed(&mut ctx, &post_id)
        }
        "update_post_cache" => {
            let posts: Vec<Value> = input
                .get("objs")
                .and_then(Json::as_array)
                .into_iter()
                .flatten()
                .map(post_arg)
                .collect::<Result<_, _>>()?;
            let mut cache = wprs_cache::ObjectCache::new(false, 1);
            for pre in input
                .get("precache")
                .and_then(Json::as_array)
                .into_iter()
                .flatten()
            {
                let id = pre.get("id").and_then(Json::as_i64).ok_or("missing id")?;
                let mut props = PhpArray::new();
                props.insert(Key::from_bytes(b"ID".to_vec()), Value::Int(id));
                props.insert(
                    Key::from_bytes(b"post_title".to_vec()),
                    Value::String(hex_bytes(pre.get("title").ok_or("missing title")?)?),
                );
                props.insert(
                    Key::from_bytes(b"filter".to_vec()),
                    Value::String(b"raw".to_vec()),
                );
                let _ = cache.set(
                    &Value::Int(id),
                    Value::Object {
                        class: "stdClass".to_owned(),
                        properties: props,
                    },
                    b"posts",
                    0,
                );
            }
            update_post_cache(&mut ctx, &mut cache, &posts).map_err(|e| e.to_string())?;
            let mut out = Vec::new();
            for id in input
                .get("probe")
                .and_then(Json::as_array)
                .into_iter()
                .flatten()
                .filter_map(Json::as_i64)
            {
                let got = match cache.get(&Value::Int(id), b"posts", false) {
                    Ok(l) if l.found => match l.value {
                        Value::Object { properties, .. } => Value::Array(properties),
                        other => other,
                    },
                    _ => Value::Bool(false),
                };
                out.push(json!([id, transport(&got)]));
            }
            return Ok(Json::Array(out));
        }
        "clean_attachment_cache" => {
            let mut cache = wprs_cache::ObjectCache::new(false, 1);
            let prime: Vec<i64> = input
                .get("prime")
                .and_then(Json::as_array)
                .into_iter()
                .flatten()
                .filter_map(Json::as_i64)
                .collect();
            for id in &prime {
                let mut props = PhpArray::new();
                props.insert(Key::from_bytes(b"ID".to_vec()), Value::Int(*id));
                let _ = cache.set(
                    &Value::Int(*id),
                    Value::Object {
                        class: "stdClass".to_owned(),
                        properties: props,
                    },
                    b"posts",
                    0,
                );
                let mut meta = PhpArray::new();
                let mut values = PhpArray::new();
                values.insert(Key::Int(0), Value::String(b"v".to_vec()));
                meta.insert(Key::from_bytes(b"k".to_vec()), Value::Array(values));
                let _ = cache.set(&Value::Int(*id), Value::Array(meta), b"post_meta", 0);
            }
            let last_key = Value::String(b"last_changed".to_vec());
            let prev = b"prev-value".to_vec();
            let _ = cache.set(&last_key, Value::String(prev.clone()), b"terms", 0);
            ctx.hooks.add(
                "clean_attachment_cache",
                "obs",
                10,
                Callback {
                    function: Arc::new(|ctx: &mut FieldCtx, args| {
                        ctx.calls.push(transport(&Value::Array({
                            let mut list = PhpArray::new();
                            for (i, a) in args.iter().enumerate() {
                                list.insert(Key::Int(i as i64), a.clone());
                            }
                            list
                        })));
                        Value::Null
                    }),
                    accepted_args: 2,
                },
            );
            let id = value_in(input.get("id").ok_or("missing id")?)?;
            let suspend = input
                .get("suspend")
                .and_then(Json::as_bool)
                .unwrap_or(false);
            let clean_terms = input
                .get("clean_terms")
                .and_then(Json::as_bool)
                .unwrap_or(false);
            clean_attachment_cache(
                &mut ctx,
                &mut cache,
                &wprs_model::taxonomy_api::TaxonomyRegistry::with_core_defaults(),
                suspend,
                &id,
                clean_terms,
                b"0.50000000 1700000001".to_vec(),
            );
            let present = |cache: &mut wprs_cache::ObjectCache, group: &[u8]| -> Vec<bool> {
                prime
                    .iter()
                    .map(|id| matches!(cache.get(&Value::Int(*id), group, false), Ok(l) if l.found))
                    .collect()
            };
            let posts = present(&mut cache, b"posts");
            let metas = present(&mut cache, b"post_meta");
            let last = match cache.get(&last_key, b"terms", false) {
                Ok(l) if l.found => l.value.to_string_bytes(),
                _ => Vec::new(),
            };
            return Ok(json!({
                "posts": posts,
                "meta": metas,
                "fired": ctx.calls.last().cloned().unwrap_or(Json::Null),
                "last_changed_updated": last != prev,
            }));
        }
        "get_page_uri" => {
            let arg = post_arg(input.get("arg").ok_or("missing arg")?)?;
            get_page_uri(&mut ctx, &arg)
        }
        "get_post_ancestors" => {
            let arg = post_arg(input.get("arg").ok_or("missing arg")?)?;
            get_post_ancestors(&mut ctx, &arg)
        }
        "get_to_ping" => {
            let arg = post_arg(input.get("arg").ok_or("missing arg")?)?;
            get_to_ping(&mut ctx, &arg)
        }
        "get_pung" => {
            let arg = post_arg(input.get("arg").ok_or("missing arg")?)?;
            get_pung(&mut ctx, &arg)
        }
        "is_post_publicly_viewable" => {
            let arg = post_arg(input.get("arg").ok_or("missing arg")?)?;
            let registry = PostStatusRegistry::initial();
            is_post_publicly_viewable(&mut ctx, &registry, &arg).map(Value::Bool)
        }
        "wp_transition_post_status" => {
            let new = hex_bytes(input.get("new").ok_or("missing new")?)?;
            let old = hex_bytes(input.get("old").ok_or("missing old")?)?;
            let post = post_arg(input.get("post").ok_or("missing post")?)?;
            let post_type = match &post {
                Value::Object { properties, .. } => properties
                    .get_bytes(b"post_type")
                    .map(Value::to_string_bytes)
                    .unwrap_or_default(),
                _ => Vec::new(),
            };
            let lossy = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
            let names = [
                "transition_post_status".to_owned(),
                format!("{}_to_{}", lossy(&old), lossy(&new)),
                format!("{}_{}", lossy(&new), lossy(&post_type)),
            ];
            for name in names {
                let hook = name.clone();
                ctx.hooks.add(
                    &name,
                    "observe",
                    10,
                    Callback {
                        function: Arc::new(move |ctx: &mut FieldCtx, args| {
                            let shown: Vec<Json> = args
                                .iter()
                                .map(|a| match a {
                                    Value::Object { properties, .. } => json!({
                                        "post": transport(
                                            properties.get_bytes(b"ID").unwrap_or(&Value::Null)
                                        )
                                    }),
                                    other => transport(other),
                                })
                                .collect();
                            ctx.calls.push(json!({
                                "hook": hook.bytes().map(|b| format!("{b:02x}")).collect::<String>(),
                                "args": shown,
                            }));
                            Value::Null
                        }),
                        accepted_args: 3,
                    },
                );
            }
            wp_transition_post_status(&mut ctx, &PostStatusRegistry::initial(), &new, &old, &post);
            return Ok(json!({ "calls": ctx.calls }));
        }
        "wp_attachment_is" => {
            let kind = hex_bytes(input.get("type").ok_or("missing type")?)?;
            let arg = post_arg(input.get("arg").ok_or("missing arg")?)?;
            wp_attachment_is(&mut ctx, &kind, &arg).map(Value::Bool)
        }
        _ => {
            let arg = post_arg(input.get("arg").ok_or("missing arg")?)?;
            match function {
                "get_post_status" => get_post_status(&mut ctx, &arg),
                "get_post_type" => get_post_type(&mut ctx, &arg),
                "get_post_mime_type" => get_post_mime_type(&mut ctx, &arg),
                "wp_get_post_parent_id" => wp_get_post_parent_id(&mut ctx, &arg),
                other => return Err(format!("unknown post field vector {other}")),
            }
        }
    };
    let value = result.map_err(|e| e.to_string())?;
    Ok(transport(&value))
}
