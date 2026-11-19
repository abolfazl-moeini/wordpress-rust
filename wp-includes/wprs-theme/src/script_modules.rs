//! class-wp-script-modules.php for the front end of block themes: the
//! modules registered by script-modules.php::wp_default_script_modules()
//! from the pinned wp-includes/assets/script-modules-packages.php, the
//! request's queue, and print_import_map, print_head_enqueued_script_modules,
//! print_script_module_preloads (wp_head) and print_enqueued_script_modules
//! (wp_footer). Modules registered any other way are not ported.
use crate::{ThemeContext, ThemeError};
use std::sync::OnceLock;
use wprs_html::tag_processor::{AttributeValue, TagProcessor};

const PACKAGES: &str =
    include_str!("../../../reference/wordpress/wp-includes/assets/script-modules-packages.php");

fn unsupported<T>(what: &str) -> Result<T, ThemeError> {
    Err(ThemeError::Unsupported(what.into()))
}

#[derive(Debug)]
pub struct Module {
    pub id: String,
    /// Path under wp-includes/js/dist/script-modules/, minified.
    pub file: String,
    pub version: String,
    /// ( id, static import ).
    pub deps: Vec<(String, bool)>,
    pub fetchpriority: &'static str,
    pub in_footer: bool,
    /// WP_Interactivity_API::add_client_navigation_support_to_script_module.
    pub client_navigation: bool,
}

/// The PHP array file as wp_default_script_modules() reads it.
fn parse() -> Vec<Module> {
    let quoted = |line: &str| -> Option<String> {
        let start = line.find('\'')? + 1;
        let end = start + line[start..].find('\'')?;
        Some(line[start..end].to_string())
    };
    let mut modules: Vec<Module> = Vec::new();
    let mut pending_id: Option<String> = None;
    for line in PACKAGES.lines() {
        let depth = line.len() - line.trim_start_matches('\t').len();
        let text = line.trim();
        if depth == 1 && text.ends_with("=> array(") {
            let Some(file) = quoted(text) else { continue };
            // '@wordpress/' . preg_replace( '~(?:/index)?(?:\.min)?\.js$~D', '', $file ).
            let stem = file.strip_suffix(".js").unwrap_or(&file);
            let stem = stem.strip_suffix(".min").unwrap_or(stem);
            let stem = stem.strip_suffix("/index").unwrap_or(stem);
            let id = format!("@wordpress/{stem}");
            let low = id.starts_with("@wordpress/interactivity")
                || id.starts_with("@wordpress/block-library")
                || id == "@wordpress/a11y";
            // vips/ and the video-conversion worker are always minified;
            // every other file takes the .min suffix (SCRIPT_DEBUG off).
            let file = if file.ends_with(".min.js") {
                file.clone()
            } else {
                file.replace(".js", ".min.js")
            };
            modules.push(Module {
                client_navigation: id.starts_with("@wordpress/block-library"),
                id,
                file,
                version: String::new(),
                deps: Vec::new(),
                fetchpriority: if low { "low" } else { "auto" },
                in_footer: low,
            });
            continue;
        }
        let Some(module) = modules.last_mut() else {
            continue;
        };
        if text.starts_with("'version' =>") && depth == 2 {
            module.version = quoted(&text["'version' =>".len()..]).unwrap_or_default();
        } else if text.starts_with("'id' =>") {
            pending_id = quoted(&text["'id' =>".len()..]);
        } else if text.starts_with("'import' =>") {
            if let Some(id) = pending_id.take() {
                let kind = quoted(&text["'import' =>".len()..]).unwrap_or_default();
                module.deps.push((id, kind == "static"));
            }
        }
    }
    modules
}

pub fn registered() -> &'static [Module] {
    static MODULES: OnceLock<Vec<Module>> = OnceLock::new();
    MODULES.get_or_init(parse)
}

fn get(id: &str) -> Option<&'static Module> {
    registered().iter().find(|m| m.id == id)
}

/// wp_enqueue_script_module( $id ) for a registered module.
pub fn enqueue<C: ThemeContext>(ctx: &mut C, id: &str) {
    let queue = &mut ctx.theme_state().script_modules;
    if !queue.iter().any(|q| q == id) {
        queue.push(id.to_string());
    }
}

/// get_dependencies(): breadth first, registered dependencies only.
fn dependencies(ids: &[String], static_only: bool) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    let mut queue: std::collections::VecDeque<String> = ids.iter().cloned().collect();
    while let Some(id) = queue.pop_front() {
        let Some(module) = get(&id) else { continue };
        for (dep, is_static) in &module.deps {
            if (*is_static || !static_only) && !all.contains(dep) && get(dep).is_some() {
                all.push(dep.clone());
                queue.push_back(dep.clone());
            }
        }
    }
    all
}

/// The import map's module ids for a queue.
pub fn import_ids(queue: &[String]) -> Vec<String> {
    dependencies(queue, false)
}

/// get_sorted_dependencies(): each id after its dependencies; ids with
/// missing dependencies are left out.
fn sorted(ids: &[String], static_only: bool) -> Vec<String> {
    fn visit(id: &str, static_only: bool, out: &mut Vec<String>) -> bool {
        if out.iter().any(|o| o == id) {
            return true;
        }
        let Some(module) = get(id) else { return false };
        let deps: Vec<&String> = module
            .deps
            .iter()
            .filter(|(_, s)| *s || !static_only)
            .map(|(d, _)| d)
            .collect();
        if deps.iter().any(|d| get(d).is_none()) {
            return false;
        }
        for dep in deps {
            if !visit(dep, static_only, out) {
                return false;
            }
        }
        out.push(id.to_string());
        true
    }
    let mut out = Vec::new();
    for id in ids {
        visit(id, static_only, &mut out);
    }
    out
}

/// get_recursive_dependents().
fn recursive_dependents(id: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut queue = std::collections::VecDeque::from([id.to_string()]);
    let mut processed: Vec<String> = Vec::new();
    while let Some(current) = queue.pop_front() {
        if get(&current).is_none() || processed.contains(&current) {
            continue;
        }
        processed.push(current.clone());
        for module in registered() {
            if module.deps.iter().any(|(d, _)| *d == current) && !out.contains(&module.id) {
                out.push(module.id.clone());
                queue.push_back(module.id.clone());
            }
        }
    }
    out
}

/// get_highest_fetchpriority() over auto < low < high.
fn highest(ids: &[String]) -> &'static str {
    let rank = |p: &str| match p {
        "auto" => 0,
        "low" => 1,
        _ => 2,
    };
    let mut best = "auto";
    for id in ids {
        if let Some(m) = get(id)
            && rank(m.fetchpriority) > rank(best)
        {
            best = m.fetchpriority;
        }
    }
    best
}

fn src<C: ThemeContext>(ctx: &mut C, module: &Module) -> Result<Vec<u8>, ThemeError> {
    let path = format!(
        "wp-includes/js/dist/script-modules/{}?ver={}",
        module.file, module.version
    );
    crate::page::site_url_pub(ctx, &path)
}

fn json_string(s: &[u8], out: &mut Vec<u8>) -> Result<(), ThemeError> {
    if !s.is_ascii() {
        return unsupported("non-ASCII import map URL");
    }
    out.push(b'"');
    for &c in s {
        match c {
            b'"' => out.extend(b"\\\""),
            b'\\' => out.extend(b"\\\\"),
            b'<' => out.extend(b"\\u003C"),
            b'>' => out.extend(b"\\u003E"),
            c if c < 0x20 => out.extend(format!("\\u{c:04x}").as_bytes()),
            c => out.push(c),
        }
    }
    out.push(b'"');
    Ok(())
}

/// The wp_head output: import map, head modules (none of the registered
/// modules print in the head while their dependencies are in the footer),
/// then the static-dependency preloads.
pub fn head<C: ThemeContext>(ctx: &mut C) -> Result<Vec<u8>, ThemeError> {
    let queue = ctx.theme_state().script_modules.clone();
    if queue.is_empty() {
        return Ok(Vec::new());
    }
    for hook in [
        "script_module_loader_src",
        "wp_script_attributes",
        "wp_inline_script_attributes",
    ] {
        if ctx.hooks().has(hook, None, None).to_bool() {
            return unsupported(&format!("{hook} callbacks for script modules"));
        }
    }
    let mut out = Vec::new();
    // print_import_map: the queue's dependencies (static and dynamic).
    let imports = dependencies(&queue, false);
    if imports.iter().any(|id| id == "@wordpress/a11y")
        || queue.iter().any(|id| id == "@wordpress/a11y")
    {
        return unsupported("print_a11y_script_module_html");
    }
    if !imports.is_empty() {
        let mut json = b"{\"imports\":{".to_vec();
        for (i, id) in imports.iter().enumerate() {
            if i > 0 {
                json.push(b',');
            }
            json_string(id.as_bytes(), &mut json)?;
            json.push(b':');
            let module = get(id).expect("registered");
            json_string(&src(ctx, module)?, &mut json)?;
        }
        json.extend(b"}}");
        out.extend(b"<script id=\"wp-importmap\" type=\"importmap\">\n");
        out.extend(json);
        out.extend(b"\n</script>\n");
    }
    // print_head_enqueued_script_modules.
    for id in sorted(&queue, false) {
        if get(&id).is_some_and(|m| !m.in_footer) {
            return unsupported("script modules printed in the head");
        }
    }
    // print_script_module_preloads.
    for id in sorted(&queue, true) {
        if queue.contains(&id) {
            continue;
        }
        let module = get(&id).expect("registered");
        let raw = src(ctx, module)?;
        let href = wprs_feeds::content::esc_url(ctx, &raw)?;
        let dependents: Vec<String> = recursive_dependents(&id)
            .into_iter()
            .filter(|d| queue.contains(d))
            .collect();
        let priority = highest(&dependents);
        out.extend(b"<link rel=\"modulepreload\" href=\"");
        out.extend(href);
        out.extend(b"\" id=\"");
        out.extend(wprs_feeds::content::esc_attr(
            ctx,
            format!("{id}-js-modulepreload").as_bytes(),
        )?);
        out.push(b'"');
        if priority != "auto" {
            out.extend(format!(" fetchpriority=\"{priority}\"").as_bytes());
        }
        if priority != module.fetchpriority && module.fetchpriority != "auto" {
            out.extend(format!(" data-wp-fetchpriority=\"{}\"", module.fetchpriority).as_bytes());
        }
        out.extend(b">\n");
    }
    Ok(out)
}

/// print_enqueued_script_modules at wp_footer.
pub fn footer<C: ThemeContext>(ctx: &mut C) -> Result<Vec<u8>, ThemeError> {
    let queue = ctx.theme_state().script_modules.clone();
    let mut out = Vec::new();
    for id in sorted(&queue, false) {
        if !queue.contains(&id) {
            continue;
        }
        let module = get(&id).expect("registered");
        let src = src(ctx, module)?;
        let dependents: Vec<String> = recursive_dependents(&id)
            .into_iter()
            .filter(|d| queue.contains(d))
            .chain(std::iter::once(id.clone()))
            .collect();
        let priority = highest(&dependents);
        // wp_get_script_tag: attributes set in array order on '<script>'.
        let mut tag = TagProcessor::new(b"<script></script>".to_vec());
        tag.next_tag(None);
        tag.set_attribute(b"type", AttributeValue::Text(b"module".to_vec()));
        tag.set_attribute(b"src", AttributeValue::Text(src));
        tag.set_attribute(
            b"id",
            AttributeValue::Text(format!("{id}-js-module").into_bytes()),
        );
        if priority != "auto" {
            tag.set_attribute(
                b"fetchpriority",
                AttributeValue::Text(priority.as_bytes().to_vec()),
            );
        }
        if priority != module.fetchpriority {
            tag.set_attribute(
                b"data-wp-fetchpriority",
                AttributeValue::Text(module.fetchpriority.as_bytes().to_vec()),
            );
        }
        if module.client_navigation {
            tag.set_attribute(
                b"data-wp-router-options",
                AttributeValue::Text(b"{\"loadOnClientNavigation\":true}".to_vec()),
            );
        }
        out.extend(tag.get_updated_html());
        out.push(b'\n');
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_navigation_view() {
        let nav = get("@wordpress/block-library/navigation/view").unwrap();
        assert_eq!(nav.file, "block-library/navigation/view.min.js");
        assert_eq!(nav.version, "1bf28ded04f9f188bdcb");
        assert_eq!(
            nav.deps,
            vec![("@wordpress/interactivity".to_string(), true)]
        );
        assert_eq!(nav.fetchpriority, "low");
        let interactivity = get("@wordpress/interactivity").unwrap();
        assert_eq!(interactivity.file, "interactivity/index.min.js");
        assert_eq!(interactivity.version, "6a43cba92ed701f32cd9");
    }
}
