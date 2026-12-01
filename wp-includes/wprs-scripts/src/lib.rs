#![forbid(unsafe_code)]
//! Script and style dependency output: wp-includes/class-wp-dependencies.php,
//! class-wp-scripts.php, class-wp-styles.php and the script-loader.php
//! printing functions (script_concat_settings, print_admin_styles,
//! print_late_styles, print_head_scripts, print_footer_scripts,
//! _print_scripts, _print_styles, wp_get_script_tag and
//! wp_get_inline_script_tag).
//!
//! The registries hold only the ported subset of wp_default_scripts and
//! wp_default_styles ([`defaults`]). Enqueueing any other handle, loading
//! strategies, conditional or alternate items, inline styles, script
//! translations and non-concatenated style tags are refused explicitly.
pub mod class_wp_editor_compat;
#[path = "script_loader/defaults.rs"]
pub mod defaults;
pub mod deps;
pub mod functions;
#[path = "script_loader/functions.rs"]
pub mod loader_functions;
#[path = "wp_script_modules/registry.rs"]
pub mod module_registry;
#[path = "wp_script_modules/defaults.rs"]
pub mod modules;
pub mod script_loader_compat;
pub mod script_modules_api;

use std::collections::HashMap;
use std::fmt;
use wprs_formatting::{escaping::EscapeContext, url::UrlContext};
use wprs_hooks::{apply_filters, do_action};
use wprs_html::tag_processor::{AttributeValue, TagProcessor};
use wprs_options::OptionsContext;
use wprs_php::{Key, PhpArray, Value};

pub trait ScriptsContext: EscapeContext + UrlContext + OptionsContext {}
impl<T: EscapeContext + UrlContext + OptionsContext> ScriptsContext for T {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptError(pub String);
impl fmt::Display for ScriptError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Script loader behavior is not implemented: {}", self.0)
    }
}
impl std::error::Error for ScriptError {}

fn unsupported<T>(part: impl Into<String>) -> Result<T, ScriptError> {
    Err(ScriptError(part.into()))
}

fn text(value: &str) -> Value {
    Value::String(value.as_bytes().to_vec())
}

fn string(value: Value, what: &str) -> Result<String, ScriptError> {
    match value {
        Value::String(bytes) => String::from_utf8(bytes)
            .map_err(|_| ScriptError(format!("non-UTF-8 {what} filter results"))),
        Value::Null | Value::Bool(false) => Ok(String::new()),
        _ => unsupported(format!("non-string {what} filter results")),
    }
}

/// A registered item's `$ver`: false (the default version), null or a string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ver {
    Default,
    Null,
    Text(String),
}

/// _WP_Dependency with the extra data the ported paths use.
#[derive(Debug, Clone)]
pub struct Dependency {
    pub handle: String,
    /// `$src`; None is `false` (an alias of its dependencies).
    pub src: Option<String>,
    pub deps: Vec<String>,
    pub ver: Ver,
    /// Scripts registered with `$args === 1` (the footer group).
    pub footer: bool,
    /// `extra['data']` from WP_Scripts::localize.
    pub data: Option<String>,
    pub before: Vec<String>,
    pub after: Vec<String>,
    pub textdomain: Option<String>,
    /// A style registered with `$src === true` ('colors'): the URL the
    /// style_loader_src filter produced for it (empty when it returned false).
    pub bool_src: Option<String>,
    /// A style's `$args` (media); None is 'all'.
    pub media: Option<String>,
    /// `extra['module_dependencies']`: the script module IDs it imports.
    pub module_dependencies: Vec<String>,
}
impl Dependency {
    pub fn new(handle: &str, src: Option<&str>, deps: &[&str], ver: Ver, footer: bool) -> Self {
        Self {
            handle: handle.into(),
            src: src.map(Into::into),
            deps: deps.iter().map(|d| (*d).to_string()).collect(),
            ver,
            footer,
            data: None,
            before: Vec::new(),
            after: Vec::new(),
            textdomain: None,
            bool_src: None,
            media: None,
            module_dependencies: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Scripts,
    Styles,
}

/// A localized value: scalars are entity-decoded strings; nested arrays are
/// encoded as given.
#[derive(Debug, Clone)]
pub enum L10n {
    Text(String),
    Map(Vec<(String, L10n)>),
}

/// WP_Scripts / WP_Styles state for one request.
#[derive(Debug, Clone)]
pub struct Dependencies {
    pub kind: Kind,
    registered: Vec<Dependency>,
    pub queue: Vec<String>,
    to_do: Vec<String>,
    pub done: Vec<String>,
    groups: HashMap<String, i64>,
    in_footer: Vec<String>,
    pub base_url: String,
    pub content_url: String,
    pub default_version: String,
    pub default_dirs: Vec<String>,
    pub text_direction: String,
    pub locale: String,
    pub languages_dir: Option<std::path::PathBuf>,
    do_concat: bool,
    print_code: String,
    concat: String,
    print_html: String,
}

impl Dependencies {
    pub fn new(kind: Kind, base_url: &str, default_version: &str, default_dirs: &[&str]) -> Self {
        Self {
            kind,
            registered: Vec::new(),
            queue: Vec::new(),
            to_do: Vec::new(),
            done: Vec::new(),
            groups: HashMap::new(),
            in_footer: Vec::new(),
            base_url: base_url.into(),
            content_url: String::new(),
            default_version: default_version.into(),
            default_dirs: default_dirs.iter().map(|d| (*d).to_string()).collect(),
            text_direction: "ltr".into(),
            locale: String::new(),
            languages_dir: None,
            do_concat: false,
            print_code: String::new(),
            concat: String::new(),
            print_html: String::new(),
        }
    }

    pub fn get(&self, handle: &str) -> Option<&Dependency> {
        self.registered.iter().find(|d| d.handle == handle)
    }
    fn get_mut(&mut self, handle: &str) -> Option<&mut Dependency> {
        self.registered.iter_mut().find(|d| d.handle == handle)
    }

    /// WP_Dependencies::add.
    pub fn add(&mut self, dependency: Dependency) -> bool {
        if self.get(&dependency.handle).is_some() {
            return false;
        }
        self.registered.push(dependency);
        true
    }

    /// WP_Dependencies::enqueue for a registered (ported) handle without arguments.
    pub fn enqueue(&mut self, handle: &str) -> Result<(), ScriptError> {
        if handle.contains('?') {
            return unsupported("enqueued handles with query arguments");
        }
        if self.get(handle).is_none() {
            return unsupported(format!("enqueueing the unported handle {handle}"));
        }
        if !self.queue.iter().any(|h| h == handle) {
            self.queue.push(handle.into());
        }
        Ok(())
    }

    /// WP_Scripts::add_inline_script.
    pub fn add_inline_script(&mut self, handle: &str, data: &str, after: bool) -> bool {
        if data.is_empty() {
            return false;
        }
        match self.get_mut(handle) {
            Some(d) if after => d.after.push(data.into()),
            Some(d) => d.before.push(data.into()),
            None => return false,
        }
        true
    }

    /// WP_Scripts::localize with data already encoded the way
    /// wp_json_encode( $l10n, JSON_HEX_TAG | JSON_UNESCAPED_SLASHES ) does.
    pub fn localize_raw(&mut self, handle: &str, object_name: &str, json: &str) -> bool {
        let handle = if handle == "jquery" {
            "jquery-core"
        } else {
            handle
        };
        let mut script = format!("var {object_name} = {json};");
        let Some(d) = self.get_mut(handle) else {
            return false;
        };
        if let Some(data) = d.data.as_ref().filter(|d| !d.is_empty()) {
            script = format!("{data}\n{script}");
        }
        d.data = Some(script);
        true
    }

    /// add_data( $handle, 'data', "$data\n$script" ) after a localization.
    pub fn append_data(&mut self, handle: &str, script: &str) {
        if let Some(d) = self.get_mut(handle) {
            d.data = Some(match d.data.take().filter(|d| !d.is_empty()) {
                Some(data) => format!("{data}\n{script}"),
                None => script.into(),
            });
        }
    }

    /// WP_Styles::add_inline_style.
    pub fn add_inline_style(&mut self, handle: &str, code: &str) -> bool {
        if code.is_empty() {
            return false;
        }
        match self.get_mut(handle) {
            Some(d) => {
                d.after.push(code.into());
                true
            }
            None => false,
        }
    }

    /// `array_merge( $queue, $to_do, $done )` as get_import_map walks it.
    pub fn import_map_handles(&self) -> Vec<String> {
        let mut handles = self.queue.clone();
        handles.extend(self.to_do.iter().cloned());
        handles.extend(self.done.iter().cloned());
        handles
    }

    /// Appends a dependency to a registered item (`->deps[] = $dep`).
    pub fn add_dependency(&mut self, handle: &str, dep: &str) {
        if let Some(d) = self.get_mut(handle) {
            d.deps.push(dep.into());
        }
    }

    /// Removes a dependency from a registered item.
    pub fn remove_dependency(&mut self, handle: &str, dep: &str) {
        if let Some(d) = self.get_mut(handle) {
            d.deps.retain(|existing| existing != dep);
        }
    }

    /// The URL the style_loader_src filter produced for a `$src === true` item.
    pub fn set_bool_src(&mut self, handle: &str, url: String) {
        if let Some(d) = self.get_mut(handle) {
            d.bool_src = Some(url);
        }
    }

    /// The registered handles reachable from `handles` through dependencies,
    /// the set WP_Script_Modules::get_import_map walks.
    pub fn closure(&self, handles: &[String]) -> Vec<String> {
        let mut seen: Vec<String> = Vec::new();
        let mut stack: Vec<String> = handles.to_vec();
        stack.extend(self.done.iter().cloned());
        while let Some(handle) = stack.pop() {
            if seen.contains(&handle) {
                continue;
            }
            let Some(d) = self.get(&handle) else {
                continue;
            };
            stack.extend(d.deps.iter().cloned());
            seen.push(handle);
        }
        seen
    }

    /// The registered items, in registration order.
    pub fn registered(&self) -> &[Dependency] {
        &self.registered
    }

    /// WP_Scripts::set_translations with the default domain.
    pub fn set_translations(&mut self, handle: &str) -> bool {
        let Some(d) = self.get_mut(handle) else {
            return false;
        };
        if !d.deps.iter().any(|dep| dep == "wp-i18n") {
            d.deps.push("wp-i18n".into());
        }
        d.textdomain = Some("default".into());
        true
    }

    /// WP_Scripts::localize for array data.
    pub fn localize(
        &mut self,
        handle: &str,
        object_name: &str,
        l10n: Vec<(String, L10n)>,
    ) -> Result<bool, ScriptError> {
        let handle = if handle == "jquery" {
            "jquery-core"
        } else {
            handle
        };
        let mut json = String::from("{");
        for (i, (key, value)) in l10n.iter().enumerate() {
            if key == "l10n_print_after" {
                return unsupported("l10n_print_after localization");
            }
            if i > 0 {
                json.push(',');
            }
            json.push_str(&json_string(key));
            json.push(':');
            match value {
                L10n::Text(s) => json.push_str(&json_string(&html_entity_decode(s)?)),
                L10n::Map(_) => json.push_str(&json_value(value)),
            }
        }
        json.push('}');
        let mut script = format!("var {object_name} = {json};");
        let Some(d) = self.get_mut(handle) else {
            return Ok(false);
        };
        if let Some(data) = d.data.as_ref().filter(|d| !d.is_empty()) {
            script = format!("{data}\n{script}");
        }
        d.data = Some(script);
        Ok(true)
    }

    /// Replace an existing `localize` payload for `handle`.
    pub fn replace_localize(
        &mut self,
        handle: &str,
        object_name: &str,
        l10n: Vec<(String, L10n)>,
    ) -> Result<bool, ScriptError> {
        if let Some(d) = self.get_mut(handle) {
            d.data = None;
        }
        self.localize(handle, object_name, l10n)
    }

    /// Replace the inline script list (`before` or `after`) for `handle`.
    pub fn replace_inline_script(&mut self, handle: &str, data: &str, after: bool) -> bool {
        let Some(d) = self.get_mut(handle) else {
            return false;
        };
        let target = if after { &mut d.after } else { &mut d.before };
        target.clear();
        target.push(data.into());
        true
    }

    fn in_default_dir(&self, src: &str) -> bool {
        if self.default_dirs.is_empty() {
            return true;
        }
        if self.kind == Kind::Scripts && src.starts_with("/wp-includes/js/l10n") {
            return false;
        }
        self.default_dirs
            .iter()
            .any(|dir| src.starts_with(dir.as_str()))
    }

    /// WP_Dependencies::set_group, with WP_Scripts' calculated group.
    fn set_group(&mut self, handle: &str, group: Option<i64>) -> bool {
        let group = match self.kind {
            Kind::Scripts => {
                let mut calculated = i64::from(self.get(handle).is_some_and(|d| d.footer));
                if let Some(group) = group
                    && calculated > group
                {
                    calculated = group;
                }
                calculated
            }
            Kind::Styles => group.unwrap_or(0),
        };
        if self.groups.get(handle).is_some_and(|g| *g <= group) {
            return false;
        }
        self.groups.insert(handle.into(), group);
        true
    }

    /// WP_Dependencies::all_deps.
    fn all_deps_inner(
        &mut self,
        handles: &[String],
        recursion: bool,
        group: Option<i64>,
    ) -> Result<bool, ScriptError> {
        if handles.is_empty() {
            return Ok(false);
        }
        for handle in handles {
            if handle.contains('?') {
                return unsupported("dependency handles with query arguments");
            }
            let queued = self.to_do.contains(handle);
            if self.done.contains(handle) {
                continue;
            }
            let moved = self.set_group(handle, group);
            let new_group = self.groups[handle.as_str()];
            if queued && !moved {
                continue;
            }
            let Some(dependency) = self.get(handle) else {
                // The registry is a ported subset: an unknown handle may be a
                // real core item, so its absence cannot be reproduced.
                return unsupported(format!("dependency on the unported handle {handle}"));
            };
            let deps = dependency.deps.clone();
            if let Some(missing) = deps.iter().find(|d| self.get(d).is_none()) {
                return unsupported(format!("dependency on the unported handle {missing}"));
            }
            if !deps.is_empty() && !self.all_deps_inner(&deps, true, Some(new_group))? {
                if recursion {
                    return Ok(false);
                }
                continue;
            }
            if queued {
                continue;
            }
            self.to_do.push(handle.clone());
        }
        Ok(true)
    }

    /// WP_Scripts::all_deps / WP_Styles::all_deps at the top level.
    fn all_deps<C: ScriptsContext>(
        &mut self,
        ctx: &mut C,
        handles: &[String],
    ) -> Result<(), ScriptError> {
        self.all_deps_inner(handles, false, None)?;
        let hook = match self.kind {
            Kind::Scripts => "print_scripts_array",
            Kind::Styles => "print_styles_array",
        };
        let mut array = PhpArray::new();
        for (i, handle) in self.to_do.iter().enumerate() {
            array.insert(Key::Int(i as i64), text(handle));
        }
        let filtered = apply_filters(ctx, hook, Value::Array(array), &[]);
        let Value::Array(filtered) = filtered else {
            return unsupported(format!("non-array {hook} filter results"));
        };
        self.to_do = filtered
            .iter()
            .map(|(_, v)| string(v.clone(), hook))
            .collect::<Result<_, _>>()?;
        Ok(())
    }

    /// WP_Dependencies::do_items.
    fn do_items<C: ScriptsContext>(
        &mut self,
        ctx: &mut C,
        group: Option<i64>,
        settings: &ConcatSettings,
        out: &mut Vec<u8>,
    ) -> Result<(), ScriptError> {
        let handles = self.queue.clone();
        self.all_deps(ctx, &handles)?;
        for handle in self.to_do.clone() {
            if !self.done.contains(&handle) && self.get(&handle).is_some() {
                let printed = match self.kind {
                    Kind::Scripts => self.do_script(ctx, &handle, group, settings, out)?,
                    Kind::Styles => self.do_style(ctx, &handle, out)?,
                };
                if printed {
                    self.done.push(handle.clone());
                }
                if let Some(at) = self.to_do.iter().position(|h| *h == handle) {
                    self.to_do.remove(at);
                }
            }
        }
        Ok(())
    }

    /// WP_Scripts::reset / WP_Styles::reset. WP_Styles::reset() keeps
    /// print_code: a later concatenated print repeats the inline styles.
    fn reset(&mut self) {
        self.do_concat = false;
        if matches!(self.kind, Kind::Scripts) {
            self.print_code.clear();
        }
        self.concat.clear();
        self.print_html.clear();
    }

    /// WP_Scripts::get_inline_script_data.
    fn inline_script_data(&self, handle: &str, after: bool) -> String {
        let Some(d) = self.get(handle) else {
            return String::new();
        };
        let data = if after { &d.after } else { &d.before };
        if data.is_empty() {
            return String::new();
        }
        let position = if after { "after" } else { "before" };
        let mut parts = data.clone();
        parts.push(format!(
            "//# sourceURL={}",
            rawurlencode(&format!("{handle}-js-{position}"))
        ));
        parts.join("\n").trim_matches('\n').to_string()
    }

    /// WP_Scripts::get_inline_script_tag.
    fn inline_script_tag<C: ScriptsContext>(
        &self,
        ctx: &mut C,
        handle: &str,
        after: bool,
    ) -> Result<Vec<u8>, ScriptError> {
        let js = self.inline_script_data(handle, after);
        if js.is_empty() {
            return Ok(Vec::new());
        }
        let position = if after { "after" } else { "before" };
        wp_get_inline_script_tag(
            ctx,
            &js,
            vec![("id".into(), text(&format!("{handle}-js-{position}")))],
        )
    }

    /// WP_Scripts::print_extra_script.
    fn extra_script<C: ScriptsContext>(
        &self,
        ctx: &mut C,
        handle: &str,
        display: bool,
        out: &mut Vec<u8>,
    ) -> Result<Option<String>, ScriptError> {
        let Some(mut output) = self.get(handle).and_then(|d| d.data.clone()) else {
            return Ok(None);
        };
        if output.is_empty() {
            return Ok(None);
        }
        if !self.do_concat {
            output.push_str(&format!(
                "\n//# sourceURL={}",
                rawurlencode(&format!("{handle}-js-extra"))
            ));
        }
        if display {
            out.extend(wp_get_inline_script_tag(
                ctx,
                &output,
                vec![("id".into(), text(&format!("{handle}-js-extra")))],
            )?);
        }
        Ok(Some(output))
    }

    /// WP_Scripts::do_item.
    fn do_script<C: ScriptsContext>(
        &mut self,
        ctx: &mut C,
        handle: &str,
        group: Option<i64>,
        settings: &ConcatSettings,
        out: &mut Vec<u8>,
    ) -> Result<bool, ScriptError> {
        let item_group = self.groups.get(handle).copied().unwrap_or(0);
        if group == Some(0) && item_group > 0 {
            self.in_footer.push(handle.into());
            return Ok(false);
        }
        if group.is_none() {
            self.in_footer.retain(|h| h != handle);
        }
        let obj = self.get(handle).cloned().expect("registered handle");
        let before = self.inline_script_tag(ctx, handle, false)?;
        let after = self.inline_script_tag(ctx, handle, true)?;
        let translations_stop_concat = obj.textdomain.is_some();
        // WP_Scripts::print_translations: load_script_textdomain finds no
        // JSON translation files for the default en_US locale.
        if self.do_concat {
            let filtered = apply_filters(
                ctx,
                "script_loader_src",
                obj.src.as_deref().map_or(Value::Bool(false), text),
                &[text(handle)],
            );
            let filtered_string = match &filtered {
                Value::String(_) => Some(string(filtered.clone(), "script_loader_src")?),
                _ => None,
            };
            let filtered_text = filtered_string.clone().unwrap_or_default();
            if filtered_string.is_some()
                && self.in_default_dir(&filtered_text)
                && (!before.is_empty() || !after.is_empty() || translations_stop_concat)
            {
                self.do_concat = false;
                // Print the so-far concatenated scripts to keep their order.
                self.print_scripts(ctx, settings, out)?;
                self.reset();
            } else if self.in_default_dir(&filtered_text) {
                if let Some(code) = self.extra_script(ctx, handle, false, out)? {
                    self.print_code.push_str(&code);
                }
                self.concat.push_str(&format!("{handle},"));
                return Ok(true);
            }
        }
        self.extra_script(ctx, handle, true, out)?;
        let translations_tag = self.print_translations_tag(ctx, handle, &obj)?;
        if !translations_tag.is_empty() {
            if self.do_concat {
                self.print_html
                    .push_str(&String::from_utf8_lossy(&translations_tag));
            } else {
                out.extend_from_slice(&translations_tag);
            }
        }
        let inline_tag = [before.as_slice(), &after].concat();
        let Some(mut src) = obj.src.clone().filter(|s| !s.is_empty()) else {
            if !inline_tag.is_empty() {
                if self.do_concat {
                    self.print_html
                        .push_str(&String::from_utf8_lossy(&inline_tag));
                } else {
                    out.extend(inline_tag);
                }
            }
            return Ok(true);
        };
        let absolute = src.starts_with("//")
            || src.starts_with("http://")
            || src.starts_with("https://")
            || (!self.content_url.is_empty() && src.starts_with(self.content_url.as_str()));
        if !absolute {
            src = format!("{}{}", self.base_url, src);
        }
        let ver_to_add = match &obj.ver {
            Ver::Default => self.default_version.clone(),
            Ver::Null => String::new(),
            Ver::Text(v) if v.is_empty() => self.default_version.clone(),
            Ver::Text(v) => v.clone(),
        };
        if !ver_to_add.is_empty() {
            let fragment = src.find('#').map(|at| src.split_off(at));
            src.push(if src.contains('?') { '&' } else { '?' });
            src.push_str("ver=");
            src.push_str(&rawurlencode(&ver_to_add));
            if let Some(fragment) = fragment {
                src.push_str(&fragment);
            }
        }
        let filtered = apply_filters(ctx, "script_loader_src", text(&src), &[text(handle)]);
        let src = wprs_formatting::url::esc_url_raw(ctx, filtered, Value::Null)
            .map_err(|e| ScriptError(e.to_string()))?;
        let src = string(src, "esc_url_raw")?;
        if src.is_empty() {
            return Ok(true);
        }
        let tag = wp_get_script_tag(
            ctx,
            vec![
                ("src".into(), text(&src)),
                ("id".into(), text(&format!("{handle}-js"))),
            ],
        )?;
        let tag = [before, tag, after].concat();
        let tag = string(
            apply_filters(
                ctx,
                "script_loader_tag",
                Value::String(tag),
                &[text(handle), text(&src)],
            ),
            "script_loader_tag",
        )?;
        if self.do_concat {
            self.print_html.push_str(&tag);
        } else {
            out.extend(tag.into_bytes());
        }
        Ok(true)
    }

    /// `WP_Scripts::print_translations()` for JED JSON files in `languages_dir`.
    fn print_translations_tag<C: ScriptsContext>(
        &self,
        ctx: &mut C,
        handle: &str,
        obj: &Dependency,
    ) -> Result<Vec<u8>, ScriptError> {
        let Some(domain) = obj.textdomain.as_deref().filter(|d| !d.is_empty()) else {
            return Ok(Vec::new());
        };
        if self.locale.is_empty() || self.locale == "en_US" {
            return Ok(Vec::new());
        }
        let Some(lang_dir) = &self.languages_dir else {
            return Ok(Vec::new());
        };
        let Some(raw_src) = obj.src.as_deref().filter(|s| !s.is_empty()) else {
            return Ok(Vec::new());
        };
        let stripped = raw_src
            .strip_prefix(self.base_url.as_str())
            .unwrap_or(raw_src);
        let relative = stripped.trim_start_matches('/');
        let unmin = relative
            .strip_suffix(".min.js")
            .map(|stem| format!("{stem}.js"))
            .unwrap_or_else(|| relative.to_owned());
        let file_base = if domain == "default" {
            self.locale.clone()
        } else {
            format!("{domain}-{}", self.locale)
        };
        let handle_path = lang_dir.join(format!("{file_base}-{handle}.json"));
        let md5_hex = wprs_php::functions::md5_hex(unmin.as_bytes());
        let md5_path = lang_dir.join(format!("{file_base}-{md5_hex}.json"));
        let json_translations = std::fs::read_to_string(&handle_path)
            .or_else(|_| std::fs::read_to_string(&md5_path))
            .ok();
        let Some(json_translations) = json_translations else {
            return Ok(Vec::new());
        };
        let source_url = rawurlencode(&format!("{handle}-js-translations"));
        let js = format!(
            "( function( domain, translations ) {{\n\tvar localeData = translations.locale_data[ domain ] || translations.locale_data.messages;\n\tlocaleData[\"\"].domain = domain;\n\twp.i18n.setLocaleData( localeData, domain );\n}} )( \"{domain}\", {json_translations} );\n//# sourceURL={source_url}"
        );
        wp_get_inline_script_tag(
            ctx,
            &js,
            vec![("id".into(), text(&format!("{handle}-js-translations")))],
        )
    }

    /// WP_Styles::print_inline_style( $handle, false ).
    fn inline_style(&self, handle: &str) -> Option<String> {
        let d = self.get(handle)?;
        if d.after.is_empty() {
            return None;
        }
        let mut output = d.after.clone();
        if !self.do_concat {
            output.push(format!(
                "/*# sourceURL={} */",
                rawurlencode(&format!("{handle}-inline-css"))
            ));
        }
        Some(output.join("\n"))
    }

    /// WP_Styles::do_item.
    fn do_style<C: ScriptsContext>(
        &mut self,
        ctx: &mut C,
        handle: &str,
        out: &mut Vec<u8>,
    ) -> Result<bool, ScriptError> {
        let obj = self.get(handle).cloned().expect("registered handle");
        let inline_style = self.inline_style(handle);
        let inline_style_tag = match &inline_style {
            Some(css) => {
                if css.to_ascii_lowercase().contains("</style") {
                    return unsupported("inline styles containing a style closer");
                }
                format!("<style id=\"{handle}-inline-css\">\n{css}\n</style>\n")
            }
            None => String::new(),
        };
        if self.do_concat
            && obj.bool_src.is_none()
            && let Some(src) = obj.src.as_ref().filter(|src| self.in_default_dir(src))
        {
            let _ = src;
            self.concat.push_str(&format!("{handle},"));
            if let Some(css) = inline_style {
                self.print_code.push_str(&css);
            }
            return Ok(true);
        }
        let href = match (&obj.bool_src, &obj.src) {
            (Some(url), _) => url.clone(),
            (None, Some(src)) if !src.is_empty() => {
                let mut src = src.clone();
                let absolute = src.starts_with("//")
                    || src.starts_with("http://")
                    || src.starts_with("https://")
                    || (!self.content_url.is_empty() && src.starts_with(self.content_url.as_str()));
                if !absolute {
                    src = format!("{}{}", self.base_url, src);
                }
                let ver_to_add = match &obj.ver {
                    Ver::Default => self.default_version.clone(),
                    Ver::Null => String::new(),
                    Ver::Text(v) if v.is_empty() => self.default_version.clone(),
                    Ver::Text(v) => v.clone(),
                };
                if !ver_to_add.is_empty() {
                    let fragment = src.find('#').map(|at| src.split_off(at));
                    src.push(if src.contains('?') { '&' } else { '?' });
                    src.push_str("ver=");
                    src.push_str(&rawurlencode(&ver_to_add));
                    if let Some(fragment) = fragment {
                        src.push_str(&fragment);
                    }
                }
                let filtered = apply_filters(ctx, "style_loader_src", text(&src), &[text(handle)]);
                string(filtered, "style_loader_src")?
            }
            _ => {
                if !inline_style_tag.is_empty() {
                    if self.do_concat {
                        self.print_html.push_str(&inline_style_tag);
                    } else {
                        out.extend(inline_style_tag.as_bytes());
                    }
                }
                return Ok(true);
            }
        };
        let href = wprs_formatting::url::esc_url(ctx, text(&href), Value::Null, text("display"))
            .map_err(|e| ScriptError(e.to_string()))?;
        let href = string(href, "esc_url")?;
        if href.is_empty() {
            return Ok(true);
        }
        if self.text_direction == "rtl" {
            return unsupported("right-to-left style link tags");
        }
        let media = obj.media.clone().unwrap_or_else(|| "all".into());
        let attr = |ctx: &mut C, value: &str| -> Result<String, ScriptError> {
            let escaped = wprs_formatting::escaping::esc_attr(ctx, value.as_bytes()).map_err(
                |e| match e {
                    wprs_formatting::escaping::EscapeError::Unsupported(part) => {
                        ScriptError(part.into())
                    }
                    wprs_formatting::escaping::EscapeError::Context(_) => {
                        ScriptError("esc_attr option lookup".into())
                    }
                },
            )?;
            string(escaped, "esc_attr")
        };
        let tag = format!(
            "<link rel='stylesheet' id='{}-css' href='{href}' media='{}' />\n",
            attr(ctx, handle)?,
            attr(ctx, &media)?
        );
        let tag = string(
            apply_filters(
                ctx,
                "style_loader_tag",
                text(&tag),
                &[text(handle), text(&href), text(&media)],
            ),
            "style_loader_tag",
        )?;
        if self.do_concat {
            self.print_html.push_str(&tag);
            self.print_html.push_str(&inline_style_tag);
        } else {
            out.extend(tag.as_bytes());
            out.extend(inline_style_tag.as_bytes());
        }
        Ok(true)
    }

    /// _print_scripts.
    fn print_scripts<C: ScriptsContext>(
        &mut self,
        ctx: &mut C,
        settings: &ConcatSettings,
        out: &mut Vec<u8>,
    ) -> Result<(), ScriptError> {
        let zip = u8::from(settings.compress_scripts);
        let concat = self.concat.trim_matches([',', ' ']).to_string();
        if !concat.is_empty() {
            if !self.print_code.is_empty() {
                let code = format!(
                    "{}\n//# sourceURL={}",
                    self.print_code,
                    rawurlencode(&format!("js-inline-concat-{concat}"))
                );
                out.extend(wp_get_inline_script_tag(ctx, &code, Vec::new())?);
            }
            let src = format!(
                "{}/wp-admin/load-scripts.php?c={zip}{}&ver={}",
                self.base_url,
                chunks(&concat),
                self.default_version
            );
            out.extend(wp_get_script_tag(ctx, vec![("src".into(), text(&src))])?);
        }
        out.extend(self.print_html.as_bytes());
        Ok(())
    }

    /// _print_styles.
    fn print_styles<C: ScriptsContext>(
        &mut self,
        ctx: &mut C,
        settings: &ConcatSettings,
        out: &mut Vec<u8>,
    ) -> Result<(), ScriptError> {
        let zip = u8::from(settings.compress_css);
        let concat = self.concat.trim_matches([',', ' ']).to_string();
        if !concat.is_empty() {
            let href = format!(
                "{}/wp-admin/load-styles.php?c={zip}&dir={}{}&ver={}",
                self.base_url,
                self.text_direction,
                chunks(&concat),
                self.default_version
            );
            let href =
                wprs_formatting::escaping::esc_attr(ctx, href.as_bytes()).map_err(|e| match e {
                    wprs_formatting::escaping::EscapeError::Unsupported(part) => {
                        ScriptError(part.into())
                    }
                    wprs_formatting::escaping::EscapeError::Context(_) => {
                        ScriptError("esc_attr option lookup".into())
                    }
                })?;
            out.extend(b"<link rel='stylesheet' href='");
            out.extend(string(href, "attribute_escape")?.into_bytes());
            out.extend(b"' media='all' />\n");
            if !self.print_code.is_empty() {
                if self.print_code.to_ascii_lowercase().contains("</style") {
                    return unsupported("inline styles containing a style closer");
                }
                out.extend(
                    format!(
                        "<style>\n{}\n/*# sourceURL={} */\n</style>\n",
                        self.print_code,
                        rawurlencode(&format!("css-inline-concat-{concat}"))
                    )
                    .as_bytes(),
                );
            }
        }
        out.extend(self.print_html.as_bytes());
        Ok(())
    }
}

/// `str_split( $concat, 128 )` joined as load[chunk_N] query arguments.
fn chunks(concat: &str) -> String {
    concat
        .as_bytes()
        .chunks(128)
        .enumerate()
        .map(|(key, chunk)| format!("&load%5Bchunk_{key}%5D={}", String::from_utf8_lossy(chunk)))
        .collect()
}

pub fn rawurlencode(value: &str) -> String {
    String::from_utf8_lossy(&wprs_formatting::query_arg::rawurlencode(value.as_bytes()))
        .into_owned()
}

/// html_entity_decode( $value, ENT_QUOTES, 'UTF-8' ) (HTML 4.01 table):
/// numeric references and the named entities core strings use; other
/// named references refuse.
pub fn html_entity_decode(value: &str) -> Result<String, ScriptError> {
    if !value.contains('&') {
        return Ok(value.into());
    }
    const NAMED: &[(&str, char)] = &[
        ("amp", '&'),
        ("lt", '<'),
        ("gt", '>'),
        ("quot", '"'),
        ("nbsp", '\u{a0}'),
        ("hellip", '\u{2026}'),
        ("ndash", '\u{2013}'),
        ("mdash", '\u{2014}'),
        ("lsquo", '\u{2018}'),
        ("rsquo", '\u{2019}'),
        ("ldquo", '\u{201c}'),
        ("rdquo", '\u{201d}'),
        ("laquo", '\u{ab}'),
        ("raquo", '\u{bb}'),
        ("larr", '\u{2190}'),
        ("rarr", '\u{2192}'),
        ("copy", '\u{a9}'),
        ("reg", '\u{ae}'),
        ("trade", '\u{2122}'),
    ];
    let mut out = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let Some(end) = rest[1..].find(';').map(|i| i + 1) else {
            out.push_str(rest);
            return Ok(out);
        };
        let name = &rest[1..end];
        let decoded = if let Some(number) = name.strip_prefix('#') {
            let code = match number.strip_prefix(['x', 'X']) {
                Some(hex) if !hex.is_empty() && hex.chars().all(|c| c.is_ascii_hexdigit()) => {
                    u32::from_str_radix(hex, 16).ok()
                }
                None if !number.is_empty() && number.chars().all(|c| c.is_ascii_digit()) => {
                    number.parse::<u32>().ok()
                }
                _ => None,
            };
            match code {
                // ENT_HTML401 decodes ' only through the numeric form.
                Some(code) if code != 0 && !(0x80..=0x9f).contains(&code) => {
                    match char::from_u32(code) {
                        Some(c) => Some(c),
                        None => return unsupported("numeric references outside Unicode scalars"),
                    }
                }
                Some(_) => return unsupported("numeric references to control code points"),
                None => None,
            }
        } else if name.chars().all(|c| c.is_ascii_alphanumeric()) && !name.is_empty() {
            match NAMED.iter().find(|(n, _)| *n == name) {
                Some((_, c)) => Some(*c),
                None => return unsupported("named entity decoding beyond the core table"),
            }
        } else {
            None
        };
        match decoded {
            Some(c) => {
                out.push(c);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    Ok(out)
}

/// json_encode string with JSON_HEX_TAG | JSON_UNESCAPED_SLASHES.
pub fn json_string(value: &str) -> String {
    let mut out = String::from("\"");
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '<' => out.push_str("\\u003C"),
            '>' => out.push_str("\\u003E"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c if c.is_ascii() => out.push(c),
            c => {
                let mut units = [0u16; 2];
                for unit in c.encode_utf16(&mut units) {
                    out.push_str(&format!("\\u{unit:04x}"));
                }
            }
        }
    }
    out.push('"');
    out
}

fn json_value(value: &L10n) -> String {
    match value {
        L10n::Text(s) => json_string(s),
        L10n::Map(entries) => {
            let body: Vec<String> = entries
                .iter()
                .map(|(k, v)| format!("{}:{}", json_string(k), json_value(v)))
                .collect();
            format!("{{{}}}", body.join(","))
        }
    }
}

fn attributes_value(attributes: &[(String, Value)]) -> Value {
    let mut array = PhpArray::new();
    for (name, value) in attributes {
        array.insert(Key::from_bytes(name.as_bytes().to_vec()), value.clone());
    }
    Value::Array(array)
}

/// Builds `<script …></script>` through the tag processor, as both
/// wp_get_script_tag and wp_get_inline_script_tag do.
fn script_tag<C: ScriptsContext>(
    ctx: &mut C,
    attributes: Value,
    hook: &str,
) -> Result<TagProcessor, ScriptError> {
    let Value::Array(attributes) = attributes else {
        return unsupported(format!("non-array {hook} filter results"));
    };
    let mut processor = TagProcessor::new(b"<script></script>".to_vec());
    processor.next_tag(None);
    for (key, value) in attributes.iter() {
        let name = match key {
            Key::String(name) => name.clone(),
            Key::Int(i) => i.to_string().into_bytes(),
        };
        if processor.get_attribute(&name).is_some() {
            continue;
        }
        let value = match value {
            Value::Null | Value::Bool(true) => AttributeValue::Bool(true),
            Value::Bool(false) => AttributeValue::Bool(false),
            Value::String(s) => AttributeValue::Text(s.clone()),
            _ => return unsupported("non-string script attribute values"),
        };
        wprs_formatting::html_api::set_attribute(ctx, &mut processor, &name, value)
            .map_err(|e| ScriptError(e.to_string()))?;
    }
    Ok(processor)
}

/// wp_get_script_tag.
pub fn wp_get_script_tag<C: ScriptsContext>(
    ctx: &mut C,
    attributes: Vec<(String, Value)>,
) -> Result<Vec<u8>, ScriptError> {
    let attributes = apply_filters(
        ctx,
        "wp_script_attributes",
        attributes_value(&attributes),
        &[],
    );
    let mut processor = script_tag(ctx, attributes, "wp_script_attributes")?;
    let mut html = processor.get_updated_html();
    html.push(b'\n');
    Ok(html)
}

/// wp_get_inline_script_tag( $data, $attributes ): the text goes in through
/// WP_HTML_Tag_Processor::set_modifiable_text(), which applies the script
/// type's escaping (and refuses data it cannot hold).
pub fn wp_get_inline_script_tag<C: ScriptsContext>(
    ctx: &mut C,
    data: &str,
    attributes: Vec<(String, Value)>,
) -> Result<Vec<u8>, ScriptError> {
    let data = format!("\n{}\n", data.trim_matches(['\n', '\r', ' ']));
    let attributes = apply_filters(
        ctx,
        "wp_inline_script_attributes",
        attributes_value(&attributes),
        &[text(&data)],
    );
    let mut processor = script_tag(ctx, attributes, "wp_inline_script_attributes")?;
    if !processor.set_modifiable_text(data.as_bytes()) {
        return Ok(Vec::new());
    }
    let mut html = processor.get_updated_html();
    html.push(b'\n');
    Ok(html)
}

/// wp_get_script_polyfill( $scripts, $tests ): `( test ) || document.write(
/// '<script src="..."></scr' + 'ipt>' );` for each registered handle.
pub fn wp_get_script_polyfill<C: ScriptsContext>(
    ctx: &mut C,
    scripts: &Dependencies,
    tests: &[(String, String)],
) -> Result<String, ScriptError> {
    let mut polyfill = String::new();
    for (test, handle) in tests {
        let Some(registered) = scripts.get(handle) else {
            continue;
        };
        let mut src = registered.src.clone().unwrap_or_default();
        let absolute = src.starts_with("//")
            || src.starts_with("http://")
            || src.starts_with("https://")
            || (!scripts.content_url.is_empty() && src.starts_with(scripts.content_url.as_str()));
        if !absolute {
            src = format!("{}{}", scripts.base_url, src);
        }
        // ! empty( $ver ): false, null, '' and '0' are empty.
        if let Ver::Text(ver) = &registered.ver
            && !ver.is_empty()
            && ver != "0"
        {
            let args = vec![(b"ver".to_vec(), text(ver))];
            let with_ver = wprs_formatting::query_arg::add_query_arg(ctx, &args, src.as_bytes())
                .map_err(|e| ScriptError(e.0.to_string()))?;
            src = String::from_utf8_lossy(&with_ver).into_owned();
        }
        let filtered = apply_filters(ctx, "script_loader_src", text(&src), &[text(handle)]);
        let escaped = wprs_formatting::url::esc_url(ctx, filtered, Value::Null, text("display"))
            .map_err(|e| ScriptError(e.to_string()))?;
        let escaped = string(escaped, "esc_url")?;
        if escaped.is_empty() {
            continue;
        }
        polyfill.push_str(&format!(
            "( {test} ) || document.write( '<script src=\"{escaped}\"></scr' + 'ipt>' );"
        ));
    }
    Ok(polyfill)
}

/// wp_remove_surrounding_empty_script_tags for well-formed input.
pub fn wp_remove_surrounding_empty_script_tags(contents: &str) -> Result<String, ScriptError> {
    let contents = contents.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B']);
    let (opener, closer) = ("<SCRIPT>", "</SCRIPT>");
    if contents.len() > opener.len() + closer.len()
        && contents[..opener.len()].eq_ignore_ascii_case(opener)
        && contents[contents.len() - closer.len()..].eq_ignore_ascii_case(closer)
    {
        return Ok(contents[opener.len()..contents.len() - closer.len()].into());
    }
    unsupported("wp_remove_surrounding_empty_script_tags misuse")
}

/// The `$concatenate_scripts`, `$compress_scripts` and `$compress_css` globals.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConcatSettings {
    pub concatenate_scripts: bool,
    pub compress_scripts: bool,
    pub compress_css: bool,
}

/// script_concat_settings. `concatenate` is the CONCATENATE_SCRIPTS default
/// after the is_admin()/did_action( 'login_init' ) and SCRIPT_DEBUG checks.
/// Output compression (zlib.output_compression) is never enabled by wprs.
pub fn script_concat_settings<C: ScriptsContext>(
    ctx: &mut C,
    concatenate: bool,
) -> Result<ConcatSettings, ScriptError> {
    let can_compress = wprs_options::site::get(ctx, "can_compress_scripts", Value::Bool(false))
        .map_err(|e| ScriptError(e.to_string()))?
        .to_bool();
    Ok(ConcatSettings {
        concatenate_scripts: concatenate,
        compress_scripts: can_compress,
        compress_css: can_compress,
    })
}

fn filter_true<C: ScriptsContext>(ctx: &mut C, hook: &str) -> bool {
    apply_filters(ctx, hook, Value::Bool(true), &[]).to_bool()
}

/// print_admin_styles.
pub fn print_admin_styles<C: ScriptsContext>(
    ctx: &mut C,
    styles: &mut Dependencies,
    settings: &ConcatSettings,
    out: &mut Vec<u8>,
) -> Result<(), ScriptError> {
    styles.do_concat = settings.concatenate_scripts;
    styles.do_items(ctx, None, settings, out)?;
    if filter_true(ctx, "print_admin_styles") {
        styles.print_styles(ctx, settings, out)?;
    }
    styles.reset();
    Ok(())
}

/// print_late_styles.
pub fn print_late_styles<C: ScriptsContext>(
    ctx: &mut C,
    styles: &mut Dependencies,
    settings: &ConcatSettings,
    out: &mut Vec<u8>,
) -> Result<(), ScriptError> {
    styles.do_concat = settings.concatenate_scripts;
    styles.do_items(ctx, Some(1), settings, out)?;
    if filter_true(ctx, "print_late_styles") {
        styles.print_styles(ctx, settings, out)?;
    }
    styles.reset();
    Ok(())
}

/// wp_print_head_scripts / print_head_scripts.
pub fn wp_print_head_scripts<C: ScriptsContext>(
    ctx: &mut C,
    scripts: &mut Dependencies,
    settings: &ConcatSettings,
    out: &mut Vec<u8>,
) -> Result<(), ScriptError> {
    if ctx.hooks().did_action("wp_print_scripts") == 0 {
        do_action(ctx, "wp_print_scripts", &[]);
    }
    scripts.do_concat = settings.concatenate_scripts;
    scripts.do_items(ctx, Some(0), settings, out)?;
    if filter_true(ctx, "print_head_scripts") {
        scripts.print_scripts(ctx, settings, out)?;
    }
    scripts.reset();
    Ok(())
}

/// print_footer_scripts.
pub fn print_footer_scripts<C: ScriptsContext>(
    ctx: &mut C,
    scripts: &mut Dependencies,
    settings: &ConcatSettings,
    out: &mut Vec<u8>,
) -> Result<(), ScriptError> {
    scripts.do_concat = settings.concatenate_scripts;
    scripts.do_items(ctx, Some(1), settings, out)?;
    if filter_true(ctx, "print_footer_scripts") {
        scripts.print_scripts(ctx, settings, out)?;
    }
    scripts.reset();
    Ok(())
}

/// wp_print_scripts( $handles ) / wp_print_styles( $handles ) with explicit
/// handles, outside the admin and login screens: the $concatenate_scripts
/// global is unset, so every group prints without concatenation.
pub fn print_handles<C: ScriptsContext>(
    ctx: &mut C,
    items: &mut Dependencies,
    handles: &[&str],
    out: &mut Vec<u8>,
) -> Result<(), ScriptError> {
    for handle in handles {
        items.enqueue(handle)?;
    }
    let settings = ConcatSettings {
        concatenate_scripts: false,
        compress_scripts: false,
        compress_css: false,
    };
    items.do_concat = false;
    items.do_items(ctx, None, &settings, out)
}

/// wp_print_footer_scripts: the wp_print_footer_scripts action, whose only
/// core callback is _wp_footer_scripts (late styles, then footer scripts).
pub fn wp_print_footer_scripts<C: ScriptsContext>(
    ctx: &mut C,
    scripts: &mut Dependencies,
    styles: &mut Dependencies,
    settings: &ConcatSettings,
    out: &mut Vec<u8>,
) -> Result<(), ScriptError> {
    if ctx
        .hooks()
        .has("wp_print_footer_scripts", None, None)
        .to_bool()
    {
        return unsupported("wp_print_footer_scripts callbacks");
    }
    print_late_styles(ctx, styles, settings, out)?;
    print_footer_scripts(ctx, scripts, settings, out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_strings_follow_php_flags() {
        assert_eq!(
            json_string("a/b<c>\"é"),
            "\"a/b\\u003Cc\\u003E\\\"\\u00e9\""
        );
    }

    #[test]
    fn empty_script_tags_are_removed() {
        assert_eq!(
            wp_remove_surrounding_empty_script_tags("\t<script>a</script>\n").unwrap(),
            "a"
        );
    }
}
