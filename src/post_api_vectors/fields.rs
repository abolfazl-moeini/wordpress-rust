//! Differential vectors for the post.php field readers and sanitizers
//! (`sanitize_post_field`, `sanitize_post`, `get_post_field`, `get_post_status`,
//! `get_post_type`, `get_post_mime_type`, `wp_get_post_parent_id`).

use super::{decode_hex, hex_bytes, php_array_in, value_in};
use crate::url_vectors::transport;
use serde_json::Value as Json;
use std::{collections::HashMap, sync::Arc};
use wprs_formatting::{entities::EntityTables, escaping::EscapeContext, utf8::Utf8Context};
use wprs_hooks::{Callback, HookContext, Hooks, apply_filters};
use wprs_model::post_attachments::{
    AttachmentContext, get_attached_file, wp_attachment_is, wp_get_attachment_caption,
    wp_get_attachment_metadata,
};
use wprs_model::post_read::{
    PostApiContext, get_post_field, get_post_mime_type, get_post_status, get_post_type,
    new_wp_post, sanitize_post, sanitize_post_field, wp_get_post_parent_id, wp_post_from_row,
};
use wprs_php::{PhpArray, Value};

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
    utf8_cache: Option<bool>,
    posts: HashMap<i64, PhpArray>,
    trash_status: HashMap<i64, Value>,
    meta: HashMap<(i64, Vec<u8>), Value>,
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
    fn global_post(&mut self) -> Option<Value> {
        self.global.clone()
    }
}

impl AttachmentContext for FieldCtx {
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
        if let Some(status) = post.get("trash_status").and_then(Json::as_str) {
            ctx.trash_status
                .insert(id, Value::String(decode_hex(status)?));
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
        "wp_get_attachment_metadata" => {
            let id = input.get("id").and_then(Json::as_i64).unwrap_or(0);
            let unfiltered = input
                .get("unfiltered")
                .and_then(Json::as_bool)
                .unwrap_or(false);
            wp_get_attachment_metadata(&mut ctx, id, unfiltered)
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
