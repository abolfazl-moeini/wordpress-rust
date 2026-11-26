//! Remaining functions from `wp-includes/blocks.php`:
//! - `get_block_asset_url`
//! - `register_block_script_module_id`
//! - `register_block_script_handle`
//! - `register_block_style_handle`
//! - `wp_register_block_types_from_metadata_collection`
//! - `apply_block_hooks_to_content_from_post_object`
//! - `update_ignored_hooked_blocks_postmeta`
//! - `insert_hooked_blocks_into_rest_response`
//! - `_wp_apply_block_content_filters`
//! - `_wp_enqueue_auto_register_blocks`

use crate::block_functions::{
    extract_serialized_parent_block, generate_block_asset_handle, remove_block_asset_path_prefix,
    remove_serialized_parent_block,
};
use crate::block_objects::{BlockMetadataRegistry, wp_register_block_metadata_collection};
use crate::hooked_blocks::{HookCallback, apply_block_hooks_to_content};
use crate::parser::parse_blocks;
use crate::registries::{DoingItWrong, DynamicBlockTypeRegistry};
use crate::render::{get_comment_delimited_block_content, has_blocks};
use std::collections::HashSet;
use std::path::Path;
use std::sync::Arc;
use wprs_hooks::{Callback, HookContext, apply_filters};
use wprs_php::{Key, PhpArray, Value};

fn key(s: &str) -> Key {
    Key::from_bytes(s.as_bytes().to_vec())
}

fn php_empty(v: &Value) -> bool {
    match v {
        Value::Array(a) => a.is_empty(),
        Value::Object { .. } => false,
        other => !other.to_bool(),
    }
}

fn normalize_path(path: &str) -> String {
    let mut s = path.replace('\\', "/");
    while s.contains("//") {
        s = s.replace("//", "/");
    }
    s
}

fn trailing_slash(s: &str) -> String {
    let trimmed = s.trim_end_matches('/');
    format!("{trimmed}/")
}

/// Environment paths and URL resolvers for `get_block_asset_url`.
pub struct BlockAssetEnv {
    pub wpinc_path_norm: String,
    pub template_path_norm: String,
    pub stylesheet_path_norm: String,
    pub is_child_theme: bool,
    pub includes_url_base: String,
    pub theme_uri_base: String,
    pub plugins_dir_norm: String,
    pub plugins_url_base: String,
}

impl BlockAssetEnv {
    fn includes_url(&self, rel: &str) -> String {
        let base = self.includes_url_base.trim_end_matches('/');
        let rel = rel.trim_start_matches('/');
        if rel.is_empty() {
            format!("{base}/")
        } else {
            format!("{base}/{rel}")
        }
    }

    fn theme_file_uri(&self, rel: &str) -> String {
        let base = self.theme_uri_base.trim_end_matches('/');
        let rel = rel.trim_start_matches('/');
        if rel.is_empty() {
            base.to_string()
        } else {
            format!("{base}/{rel}")
        }
    }

    fn plugins_url(&self, path: &str) -> String {
        let norm = normalize_path(path);
        let pdir = self.plugins_dir_norm.trim_end_matches('/');
        let base = self.plugins_url_base.trim_end_matches('/');
        let rel = if !pdir.is_empty() && norm.starts_with(pdir) {
            norm[pdir.len()..].trim_start_matches('/')
        } else {
            norm.trim_start_matches('/')
        };
        if rel.is_empty() {
            base.to_string()
        } else {
            format!("{base}/{rel}")
        }
    }
}

/// `get_block_asset_url( $path )`
pub fn get_block_asset_url(path: &str, env: &BlockAssetEnv) -> Option<String> {
    if path.is_empty() || path == "0" {
        return None;
    }
    if !env.wpinc_path_norm.is_empty() && path.starts_with(&env.wpinc_path_norm) {
        let rel = path.replace(&env.wpinc_path_norm, "");
        return Some(env.includes_url(&rel));
    }
    if !env.template_path_norm.is_empty()
        && path.starts_with(&trailing_slash(&env.template_path_norm))
    {
        let rel = path.replace(&env.template_path_norm, "");
        return Some(env.theme_file_uri(&rel));
    }
    if env.is_child_theme
        && !env.stylesheet_path_norm.is_empty()
        && path.starts_with(&trailing_slash(&env.stylesheet_path_norm))
    {
        let rel = path.replace(&env.stylesheet_path_norm, "");
        return Some(env.theme_file_uri(&rel));
    }
    Some(env.plugins_url(path))
}

fn substr_replace_js_with_asset_php(module_path: &str) -> String {
    let bytes = module_path.as_bytes();
    let keep = bytes.len().saturating_sub(3);
    let mut out = String::from_utf8_lossy(&bytes[..keep]).into_owned();
    out.push_str(".asset.php");
    out
}

fn realpath_norm(p: &str) -> String {
    match std::fs::canonicalize(p) {
        Ok(canon) => normalize_path(&canon.to_string_lossy()),
        Err(_) => String::new(),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RegisteredScriptModule {
    pub id: String,
    pub src: Option<String>,
    pub deps: Value,
    pub version: Value,
    pub args: PhpArray,
    pub client_navigation: bool,
}

/// `register_block_script_module_id( $metadata, $field_name, $index = 0 )`
pub fn register_block_script_module_id<F>(
    metadata: &PhpArray,
    field_name: &str,
    index: i64,
    env: &BlockAssetEnv,
    mut load_asset: F,
) -> (Option<String>, Option<RegisteredScriptModule>)
where
    F: FnMut(&str) -> PhpArray,
{
    let Some(field_val) = metadata.get(&key(field_name)) else {
        return (None, None);
    };
    if php_empty(field_val) {
        return (None, None);
    }
    let module_id_val = match field_val {
        Value::Array(arr) => match arr.get(&Key::Int(index)) {
            Some(v) if !php_empty(v) => v.to_string_bytes(),
            _ => return (None, None),
        },
        other => other.to_string_bytes(),
    };
    let module_path = remove_block_asset_path_prefix(&module_id_val);
    if module_id_val == module_path {
        return (
            Some(String::from_utf8_lossy(&module_id_val).into_owned()),
            None,
        );
    }
    let file_str = metadata
        .get(&key("file"))
        .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
        .unwrap_or_default();
    let dir = Path::new(&file_str)
        .parent()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    let module_path_str = String::from_utf8_lossy(&module_path).into_owned();
    let asset_raw = format!("{dir}/{}", substr_replace_js_with_asset_php(&module_path_str));
    let block_name = metadata
        .get(&key("name"))
        .map_or_else(Vec::new, Value::to_string_bytes);
    let Some(gen_id_bytes) = generate_block_asset_handle(&block_name, field_name.as_bytes(), index)
    else {
        return (None, None);
    };
    let gen_id = String::from_utf8_lossy(&gen_id_bytes).into_owned();
    let asset_path = realpath_norm(&asset_raw);
    let module_path_norm = realpath_norm(&format!("{dir}/{module_path_str}"));
    let module_uri = get_block_asset_url(&module_path_norm, env);
    let module_asset = if !asset_path.is_empty() {
        load_asset(&asset_path)
    } else {
        PhpArray::new()
    };
    let deps = module_asset
        .get(&key("dependencies"))
        .cloned()
        .unwrap_or_else(|| Value::Array(PhpArray::new()));
    let block_version = metadata
        .get(&key("version"))
        .cloned()
        .unwrap_or(Value::Bool(false));
    let version = module_asset
        .get(&key("version"))
        .cloned()
        .unwrap_or(block_version);

    let (is_interactive, supports_client_nav) = match metadata.get(&key("supports")) {
        Some(Value::Array(sup)) => match sup.get(&key("interactivity")) {
            Some(Value::Bool(true)) => (true, true),
            Some(Value::Array(ia)) => (
                ia.get(&key("interactive")) == Some(&Value::Bool(true)),
                ia.get(&key("clientNavigation")) == Some(&Value::Bool(true)),
            ),
            _ => (false, false),
        },
        _ => (false, false),
    };
    let mut args = PhpArray::new();
    if is_interactive {
        args.insert(key("fetchpriority"), Value::String(b"low".to_vec()));
        args.insert(key("in_footer"), Value::Bool(true));
    }
    let reg = RegisteredScriptModule {
        id: gen_id.clone(),
        src: module_uri,
        deps,
        version,
        args,
        client_navigation: is_interactive && supports_client_nav,
    };
    (Some(gen_id), Some(reg))
}

#[derive(Debug, Clone, PartialEq)]
pub struct RegisteredBlockScript {
    pub handle: String,
    pub src: Option<String>,
    pub deps: Value,
    pub version: Value,
    pub args: PhpArray,
    pub translations_domain: Option<String>,
}

/// `register_block_script_handle( $metadata, $field_name, $index = 0 )`
pub fn register_block_script_handle<F>(
    metadata: &PhpArray,
    field_name: &str,
    index: i64,
    env: &BlockAssetEnv,
    already_registered: &HashSet<String>,
    mut load_asset: F,
) -> (Option<String>, Option<RegisteredBlockScript>)
where
    F: FnMut(&str) -> PhpArray,
{
    let Some(field_val) = metadata.get(&key(field_name)) else {
        return (None, None);
    };
    if php_empty(field_val) {
        return (None, None);
    }
    let handle_or_path = match field_val {
        Value::Array(arr) => match arr.get(&Key::Int(index)) {
            Some(v) if !php_empty(v) => v.to_string_bytes(),
            _ => return (None, None),
        },
        other => other.to_string_bytes(),
    };
    let script_path = remove_block_asset_path_prefix(&handle_or_path);
    if handle_or_path == script_path {
        return (
            Some(String::from_utf8_lossy(&handle_or_path).into_owned()),
            None,
        );
    }
    let file_str = metadata
        .get(&key("file"))
        .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
        .unwrap_or_default();
    let dir = Path::new(&file_str)
        .parent()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    let script_path_str = String::from_utf8_lossy(&script_path).into_owned();
    let asset_raw = format!("{dir}/{}", substr_replace_js_with_asset_php(&script_path_str));
    let asset_path = realpath_norm(&asset_raw);
    let script_asset = if !asset_path.is_empty() {
        load_asset(&asset_path)
    } else {
        PhpArray::new()
    };
    let block_name = metadata
        .get(&key("name"))
        .map_or_else(Vec::new, Value::to_string_bytes);
    let script_handle = if let Some(h) = script_asset.get(&key("handle"))
        && *h != Value::Null
    {
        String::from_utf8_lossy(&h.to_string_bytes()).into_owned()
    } else {
        let Some(gen_h) = generate_block_asset_handle(&block_name, field_name.as_bytes(), index)
        else {
            return (None, None);
        };
        String::from_utf8_lossy(&gen_h).into_owned()
    };
    if already_registered.contains(&script_handle) {
        return (Some(script_handle), None);
    }
    let script_path_norm = realpath_norm(&format!("{dir}/{script_path_str}"));
    let script_uri = get_block_asset_url(&script_path_norm, env);
    let deps = script_asset
        .get(&key("dependencies"))
        .cloned()
        .unwrap_or_else(|| Value::Array(PhpArray::new()));
    let block_version = metadata
        .get(&key("version"))
        .cloned()
        .unwrap_or(Value::Bool(false));
    let version = script_asset
        .get(&key("version"))
        .cloned()
        .unwrap_or(block_version);
    let mut args = PhpArray::new();
    if field_name == "viewScript" && script_uri.is_some() {
        args.insert(key("strategy"), Value::String(b"defer".to_vec()));
    }
    let has_i18n_dep = match &deps {
        Value::Array(a) => a
            .iter()
            .any(|(_, v)| *v == Value::String(b"wp-i18n".to_vec())),
        _ => false,
    };
    let translations_domain = metadata
        .get(&key("textdomain"))
        .filter(|v| !php_empty(v) && has_i18n_dep)
        .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned());

    let reg = RegisteredBlockScript {
        handle: script_handle.clone(),
        src: script_uri,
        deps,
        version,
        args,
        translations_domain,
    };
    (Some(script_handle), Some(reg))
}

#[derive(Debug, Clone, PartialEq)]
pub struct RegisteredBlockStyle {
    pub handle: String,
    pub src: Option<String>,
    pub version: Value,
    pub path: Option<String>,
    pub rtl_replace: bool,
    pub suffix: Option<String>,
}

/// `register_block_style_handle( $metadata, $field_name, $index = 0 )`
#[allow(clippy::too_many_arguments)]
pub fn register_block_style_handle(
    metadata: &PhpArray,
    field_name: &str,
    index: i64,
    env: &BlockAssetEnv,
    already_registered: &HashSet<String>,
    load_separate_core_assets: bool,
    script_debug: bool,
    is_rtl: bool,
) -> (Option<String>, Option<RegisteredBlockStyle>) {
    let Some(field_val) = metadata.get(&key(field_name)) else {
        return (None, None);
    };
    if php_empty(field_val) {
        return (None, None);
    }
    let style_handle = match field_val {
        Value::Array(arr) => match arr.get(&Key::Int(index)) {
            Some(v) if !php_empty(v) => v.to_string_bytes(),
            _ => return (None, None),
        },
        other => other.to_string_bytes(),
    };
    let block_name = metadata
        .get(&key("name"))
        .map_or_else(Vec::new, Value::to_string_bytes);
    let Some(gen_name_bytes) =
        generate_block_asset_handle(&block_name, field_name.as_bytes(), index)
    else {
        return (None, None);
    };
    let style_handle_name = String::from_utf8_lossy(&gen_name_bytes).into_owned();
    if already_registered.contains(&style_handle_name) {
        return (Some(style_handle_name), None);
    }

    let file_str = metadata
        .get(&key("file"))
        .filter(|v| **v != Value::Null)
        .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned());
    let is_core_block = file_str
        .as_deref()
        .is_some_and(|f| !env.wpinc_path_norm.is_empty() && f.starts_with(&env.wpinc_path_norm));
    if is_core_block && !load_separate_core_assets {
        return (None, None);
    }
    let style_path_bytes = remove_block_asset_path_prefix(&style_handle);
    let is_style_handle = style_handle == style_path_bytes;
    if is_core_block && !is_style_handle {
        return (None, None);
    }
    if is_style_handle && !(is_core_block && index == 0) {
        return (
            Some(String::from_utf8_lossy(&style_handle).into_owned()),
            None,
        );
    }

    let suffix = if script_debug { "" } else { ".min" };
    let style_path_str = if is_core_block {
        if field_name == "editorStyle" {
            format!("editor{suffix}.css")
        } else {
            format!("style{suffix}.css")
        }
    } else {
        String::from_utf8_lossy(&style_path_bytes).into_owned()
    };
    let dir = file_str
        .as_deref()
        .and_then(|f| Path::new(f).parent())
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    let style_path_norm = realpath_norm(&format!("{dir}/{style_path_str}"));
    let style_uri = get_block_asset_url(&style_path_norm, env);

    let block_version = if !is_core_block {
        metadata
            .get(&key("version"))
            .filter(|v| **v != Value::Null)
            .cloned()
            .unwrap_or(Value::Bool(false))
    } else {
        Value::Bool(false)
    };
    let version = if !style_path_norm.is_empty() && script_debug {
        std::fs::metadata(&style_path_norm)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(block_version, |d| Value::Int(d.as_secs() as i64))
    } else {
        block_version
    };

    let mut path_data = None;
    let mut rtl_replace = false;
    let mut suffix_data = None;
    if style_uri.is_some() {
        path_data = Some(style_path_norm.clone());
        let rtl_file = if is_core_block {
            style_path_norm.replace(&format!("{suffix}.css"), &format!("-rtl{suffix}.css"))
        } else {
            style_path_norm.replace(".css", "-rtl.css")
        };
        if is_rtl && Path::new(&rtl_file).exists() {
            rtl_replace = true;
            suffix_data = Some(suffix.to_string());
            path_data = Some(rtl_file);
        }
    }

    let reg = RegisteredBlockStyle {
        handle: style_handle_name.clone(),
        src: style_uri,
        version,
        path: path_data,
        rtl_replace,
        suffix: suffix_data,
    };
    (Some(style_handle_name), Some(reg))
}

/// `wp_register_block_types_from_metadata_collection( $path, $manifest = '' )`
pub fn wp_register_block_types_from_metadata_collection<C, F, R>(
    ctx: &mut C,
    meta_reg: &mut BlockMetadataRegistry,
    path: &[u8],
    manifest: &[u8],
    default_roots: &[Vec<u8>],
    load_manifest: F,
    mut register_from_file: R,
    notices: &mut Vec<DoingItWrong>,
) where
    C: HookContext,
    F: FnMut(&[u8]) -> Option<PhpArray>,
    R: FnMut(&[u8]),
{
    if !manifest.is_empty() && manifest != b"0" {
        wp_register_block_metadata_collection(
            ctx,
            meta_reg,
            path,
            manifest,
            default_roots,
            load_manifest,
            notices,
        );
    }
    let files = meta_reg.get_collection_block_metadata_files(path, notices);
    for (_, file) in files.iter() {
        register_from_file(&file.to_string_bytes());
    }
}

/// `apply_block_hooks_to_content_from_post_object( $content, $post = null, $callback = 'insert_hooked_blocks', &$ignored_hooked_blocks_at_root = null )`
#[allow(clippy::too_many_arguments)]
pub fn apply_block_hooks_to_content_from_post_object<C: HookContext + 'static>(
    ctx: &mut C,
    content: &[u8],
    post: Option<&PhpArray>,
    ignored_meta_json: Option<&str>,
    callback: HookCallback,
    stylesheet: &[u8],
    mut ignored_at_root: Option<&mut Vec<String>>,
) -> Result<Vec<u8>, crate::RenderError> {
    let Some(post_arr) = post else {
        return apply_block_hooks_to_content(ctx, content, &Value::Null, callback, stylesheet);
    };

    let (wrapped_classic, original_content, inner_content) = if !has_blocks(content) {
        let wrapped = get_comment_delimited_block_content(
            Some(b"core/freeform"),
            &PhpArray::new(),
            content,
        );
        (Some(wrapped.clone()), Some(content.to_vec()), wrapped)
    } else {
        (None, None, content.to_vec())
    };

    let mut attributes = PhpArray::new();
    if let Some(json_str) = ignored_meta_json
        && !json_str.is_empty()
        && json_str != "0"
        && let Ok(parsed) = serde_json::from_str::<serde_json::Value>(json_str)
    {
        let mut meta = PhpArray::new();
        meta.insert(key("ignoredHookedBlocks"), Value::from_json(parsed));
        attributes.insert(key("metadata"), Value::Array(meta));
    }

    let post_type = post_arr
        .get(&key("post_type"))
        .map_or_else(Vec::new, Value::to_string_bytes);
    let wrapper_block_type: &'static [u8] = match post_type.as_slice() {
        b"wp_navigation" => b"core/navigation",
        b"wp_block" => b"core/block",
        _ => b"core/post-content",
    };

    let wrapped_content = get_comment_delimited_block_content(
        Some(wrapper_block_type),
        &attributes,
        &inner_content,
    );

    let wrapper_cmp = wrapper_block_type.to_vec();
    let suppress_id = "wprs_suppress_wrapper_before_after";
    ctx.hooks().add(
        "hooked_block_types",
        suppress_id,
        i64::MAX,
        Callback {
            accepted_args: 3,
            function: Arc::new(move |_, args| {
                let rel = args
                    .get(1)
                    .map_or_else(Vec::new, Value::to_string_bytes);
                let anchor = args
                    .get(2)
                    .map_or_else(Vec::new, Value::to_string_bytes);
                if anchor == wrapper_cmp && (rel == b"before" || rel == b"after") {
                    return Value::Array(PhpArray::new());
                }
                args.first().cloned().unwrap_or(Value::Null)
            }),
        },
    );
    let post_val = Value::Array(post_arr.clone());
    let result = apply_block_hooks_to_content(ctx, &wrapped_content, &post_val, callback, stylesheet);
    ctx.hooks()
        .remove("hooked_block_types", suppress_id, i64::MAX);
    let mut out = result?;

    if let Some(ref mut out_ignored) = ignored_at_root {
        let wrapper_markup = extract_serialized_parent_block(&out);
        let parsed = parse_blocks(&wrapper_markup);
        if let Some(first) = parsed.first()
            && let Value::Array(attrs) = &first.attrs
            && let Some(Value::Array(meta)) = attrs.get(&key("metadata"))
            && let Some(Value::Array(ign)) = meta.get(&key("ignoredHookedBlocks"))
            && !ign.is_empty()
        {
            out_ignored.clear();
            for (_, v) in ign.iter() {
                out_ignored.push(String::from_utf8_lossy(&v.to_string_bytes()).into_owned());
            }
        }
    }

    out = remove_serialized_parent_block(&out);

    if let (Some(classic), Some(orig)) = (wrapped_classic, original_content) {
        out = replace_bytes(&out, &classic, &orig);
    }

    Ok(out)
}

fn replace_bytes(haystack: &[u8], needle: &[u8], replacement: &[u8]) -> Vec<u8> {
    if needle.is_empty() {
        return haystack.to_vec();
    }
    let mut out = Vec::with_capacity(haystack.len());
    let mut i = 0;
    while i < haystack.len() {
        if haystack[i..].starts_with(needle) {
            out.extend_from_slice(replacement);
            i += needle.len();
        } else {
            out.push(haystack[i]);
            i += 1;
        }
    }
    out
}

/// `update_ignored_hooked_blocks_postmeta( $post )`
pub fn update_ignored_hooked_blocks_postmeta<C: HookContext + 'static>(
    ctx: &mut C,
    post: &mut PhpArray,
    existing_ignored_meta: Option<&str>,
    stylesheet: &[u8],
) -> Result<(), crate::RenderError> {
    let post_id = post.get(&key("ID")).map_or(0, Value::to_int);
    if post_id == 0 {
        return Ok(());
    }
    let Some(post_content_val) = post.get(&key("post_content")).cloned() else {
        return Ok(());
    };
    if post_content_val == Value::Null {
        return Ok(());
    }
    let Some(post_type_val) = post.get(&key("post_type")).cloned() else {
        return Ok(());
    };
    if post_type_val == Value::Null {
        return Ok(());
    }

    let mut attributes = PhpArray::new();
    if let Some(json_str) = existing_ignored_meta
        && !json_str.is_empty()
        && json_str != "0"
        && let Ok(parsed) = serde_json::from_str::<serde_json::Value>(json_str)
    {
        let mut meta = PhpArray::new();
        meta.insert(key("ignoredHookedBlocks"), Value::from_json(parsed));
        attributes.insert(key("metadata"), Value::Array(meta));
    }

    let post_type = post_type_val.to_string_bytes();
    let wrapper_block_type: &'static [u8] = match post_type.as_slice() {
        b"wp_navigation" => b"core/navigation",
        b"wp_block" => b"core/block",
        _ => b"core/post-content",
    };

    let markup = get_comment_delimited_block_content(
        Some(wrapper_block_type),
        &attributes,
        &post_content_val.to_string_bytes(),
    );
    let context = Value::Array(post.clone());
    let serialized = apply_block_hooks_to_content(
        ctx,
        &markup,
        &context,
        HookCallback::SetIgnoredMetadata,
        stylesheet,
    )?;
    let parsed = parse_blocks(&serialized);
    let mut ignored: Vec<String> = Vec::new();
    if let Some(root) = parsed.first()
        && let Value::Array(attrs) = &root.attrs
        && let Some(Value::Array(meta)) = attrs.get(&key("metadata"))
        && let Some(Value::Array(ign)) = meta.get(&key("ignoredHookedBlocks"))
    {
        for (_, v) in ign.iter() {
            ignored.push(String::from_utf8_lossy(&v.to_string_bytes()).into_owned());
        }
    }

    if !ignored.is_empty() {
        if let Some(existing) = existing_ignored_meta
            && !existing.is_empty()
            && existing != "0"
            && let Ok(serde_json::Value::Array(arr)) =
                serde_json::from_str::<serde_json::Value>(existing)
        {
            for item in arr {
                if let Some(s) = item.as_str()
                    && !ignored.iter().any(|x| x == s)
                {
                    ignored.push(s.to_string());
                }
            }
        }
        // Deduplicate preserving first-seen order like PHP array_unique
        let mut deduped = Vec::new();
        for s in ignored {
            if !deduped.contains(&s) {
                deduped.push(s);
            }
        }
        let encoded = serde_json::to_string(&deduped).unwrap_or_else(|_| "[]".to_string());
        let mut meta_input = match post.get(&key("meta_input")).cloned() {
            Some(Value::Array(a)) => a,
            _ => PhpArray::new(),
        };
        meta_input.insert(
            key("_wp_ignored_hooked_blocks"),
            Value::String(encoded.into_bytes()),
        );
        post.insert(key("meta_input"), Value::Array(meta_input));
    }

    let inner = remove_serialized_parent_block(&serialized);
    post.insert(key("post_content"), Value::String(inner));
    Ok(())
}

/// `insert_hooked_blocks_into_rest_response( $response, $post )`
pub fn insert_hooked_blocks_into_rest_response<C: HookContext + 'static>(
    ctx: &mut C,
    response_data: &mut PhpArray,
    post: &PhpArray,
    ignored_meta_json: Option<&str>,
    stylesheet: &[u8],
) -> Result<(), crate::RenderError> {
    let raw = match response_data.get(&key("content")) {
        Some(Value::Array(c)) => match c.get(&key("raw")) {
            Some(v) if !php_empty(v) => v.to_string_bytes(),
            _ => return Ok(()),
        },
        _ => return Ok(()),
    };

    let mut ignored_at_root = Vec::new();
    let new_raw = apply_block_hooks_to_content_from_post_object(
        ctx,
        &raw,
        Some(post),
        ignored_meta_json,
        HookCallback::InsertAndSetIgnoredMetadata,
        stylesheet,
        Some(&mut ignored_at_root),
    )?;

    if let Some(Value::Array(content_arr)) = response_data.get_mut(&key("content")) {
        content_arr.insert(key("raw"), Value::String(new_raw.clone()));
    }

    if !ignored_at_root.is_empty() {
        let encoded = serde_json::to_string(&ignored_at_root).unwrap_or_else(|_| "[]".to_string());
        let mut meta = match response_data.get(&key("meta")).cloned() {
            Some(Value::Array(a)) => a,
            _ => PhpArray::new(),
        };
        meta.insert(
            key("_wp_ignored_hooked_blocks"),
            Value::String(encoded.into_bytes()),
        );
        response_data.insert(key("meta"), Value::Array(meta));
    }

    let has_rendered = match response_data.get(&key("content")) {
        Some(Value::Array(c)) => c.get(&key("rendered")).is_some_and(|v| !php_empty(v)),
        _ => false,
    };
    if !has_rendered {
        return Ok(());
    }

    let rendered = apply_filters(ctx, "the_content", Value::String(new_raw), &[]);
    if let Some(Value::Array(content_arr)) = response_data.get_mut(&key("content")) {
        content_arr.insert(key("rendered"), rendered);
    }
    Ok(())
}

/// `_wp_apply_block_content_filters( $content, $context = '', &$seen_ids = null, $id = null )`
#[allow(clippy::too_many_arguments)]
pub fn wp_apply_block_content_filters<F1, F2, F3, F4, F5, F6, F7>(
    content: &[u8],
    context: &[u8],
    mut seen_ids: Option<&mut HashSet<i64>>,
    id: Option<i64>,
    mut shortcode_unautop: F1,
    mut do_shortcode: F2,
    mut do_blocks: F3,
    mut wptexturize: F4,
    mut convert_smilies: F5,
    mut filter_content_tags: F6,
    mut autoembed: F7,
) -> Vec<u8>
where
    F1: FnMut(&[u8]) -> Vec<u8>,
    F2: FnMut(&[u8]) -> Vec<u8>,
    F3: FnMut(&[u8], &Option<&mut HashSet<i64>>) -> Vec<u8>,
    F4: FnMut(&[u8]) -> Vec<u8>,
    F5: FnMut(&[u8]) -> Vec<u8>,
    F6: FnMut(&[u8], &[u8]) -> Vec<u8>,
    F7: FnMut(&[u8]) -> Vec<u8>,
{
    let mut s = shortcode_unautop(content);
    s = do_shortcode(&s);
    if let (Some(seen), Some(id_val)) = (seen_ids.as_deref_mut(), id) {
        seen.insert(id_val);
    }
    s = do_blocks(&s, &seen_ids);
    if let (Some(seen), Some(id_val)) = (seen_ids, id) {
        seen.remove(&id_val);
    }
    s = wptexturize(&s);
    s = convert_smilies(&s);
    s = filter_content_tags(&s, context);
    autoembed(&s)
}

/// `_wp_enqueue_auto_register_blocks()`
/// Returns the inline script to attach to `'wp-block-library'` (`'before'`), or `None` if empty.
pub fn wp_enqueue_auto_register_blocks(reg: &DynamicBlockTypeRegistry) -> Option<Vec<u8>> {
    let mut names: Vec<String> = Vec::new();
    for (name, bt) in reg.get_all_registered() {
        let auto_reg = match bt.props.get(&key("supports")) {
            Some(Value::Array(sup)) => sup
                .get(&key("autoRegister"))
                .is_some_and(|v| !php_empty(v)),
            _ => false,
        };
        let has_cb = bt
            .props
            .get(&key("render_callback"))
            .is_some_and(|v| !php_empty(v));
        if auto_reg && has_cb {
            names.push(String::from_utf8_lossy(name).into_owned());
        }
    }
    if names.is_empty() {
        return None;
    }
    let json = serde_json::to_string(&names).unwrap_or_else(|_| "[]".to_string());
    Some(format!("window.__unstableAutoRegisterBlocks = {json};").into_bytes())
}
