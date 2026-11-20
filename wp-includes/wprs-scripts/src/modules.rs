//! WP_Script_Modules (wp-includes/class-wp-script-modules.php): the default
//! script module registrations (generated from the pinned reference by
//! `harness/php/script-module-registry.php`), the import map with classic
//! scripts' module dependencies, enqueued module tags and preloads.
use crate::{Dependencies, ScriptError, ScriptsContext, unsupported};
use std::sync::OnceLock;

pub struct Module {
    pub id: String,
    pub src: String,
    pub version: Option<String>,
    /// (id, import type).
    pub dependencies: Vec<(String, String)>,
    pub in_footer: bool,
    pub fetchpriority: &'static str,
}

pub fn registry() -> &'static [Module] {
    static DATA: OnceLock<Vec<Module>> = OnceLock::new();
    DATA.get_or_init(|| {
        let document: serde_json::Value =
            serde_json::from_str(include_str!("../data/script-modules.json"))
                .expect("pinned script module registry");
        document["modules"]
            .as_array()
            .expect("modules")
            .iter()
            .map(|m| Module {
                id: m["id"].as_str().expect("id").into(),
                src: m["src"].as_str().expect("src").into(),
                version: m["version"].as_str().map(Into::into),
                in_footer: m["in_footer"].as_bool().expect("in_footer"),
                fetchpriority: match m["fetchpriority"].as_str() {
                    Some("low") => "low",
                    Some("auto") => "auto",
                    Some("high") => "high",
                    _ => panic!("unsupported fetchpriority in the pinned registry"),
                },
                dependencies: m["dependencies"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|d| {
                        (
                            d["id"].as_str().unwrap_or_default().into(),
                            d["import"].as_str().unwrap_or_default().into(),
                        )
                    })
                    .collect(),
            })
            .collect()
    })
}

pub fn get(id: &str) -> Option<&'static Module> {
    registry().iter().find(|m| m.id == id)
}

/// The script modules enqueued for one request.
#[derive(Debug, Clone, Default)]
pub struct ScriptModules {
    pub queue: Vec<String>,
    done: Vec<String>,
}

impl ScriptModules {
    /// wp_enqueue_script_module( $id ) for a registered module.
    pub fn enqueue(&mut self, id: &str) -> Result<(), ScriptError> {
        if get(id).is_none() {
            return unsupported(format!("enqueueing the unregistered script module {id}"));
        }
        if !self.queue.iter().any(|q| q == id) {
            self.queue.push(id.into());
        }
        Ok(())
    }
}

/// WP_Script_Modules::get_src.
fn src<C: ScriptsContext>(ctx: &mut C, id: &str, site: &str) -> Result<String, ScriptError> {
    if ctx
        .hooks()
        .has("script_module_loader_src", None, None)
        .to_bool()
    {
        return unsupported("script_module_loader_src callbacks");
    }
    let Some(module) = get(id) else {
        return Ok(String::new());
    };
    let src = module.src.replace("{{site_url}}", site);
    if src.is_empty() {
        return Ok(src);
    }
    Ok(match &module.version {
        Some(version) => {
            let separator = if src.contains('?') { '&' } else { '?' };
            format!("{src}{separator}ver={version}")
        }
        None => src,
    })
}

/// WP_Script_Modules::get_dependencies (breadth-first, by import types).
fn dependencies(ids: &[String], types: &[&str]) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    let mut queue: std::collections::VecDeque<String> = ids.iter().cloned().collect();
    while let Some(id) = queue.pop_front() {
        let Some(module) = get(&id) else { continue };
        for (dependency, import) in &module.dependencies {
            if !all.contains(dependency)
                && types.contains(&import.as_str())
                && get(dependency).is_some()
            {
                all.push(dependency.clone());
                queue.push_back(dependency.clone());
            }
        }
    }
    all
}

/// WP_Script_Modules::get_sorted_dependencies.
fn sorted(ids: &[String], types: &[&str]) -> Vec<String> {
    fn visit(id: &str, types: &[&str], sorted: &mut Vec<String>) -> bool {
        if sorted.iter().any(|s| s == id) {
            return true;
        }
        let Some(module) = get(id) else { return false };
        let deps: Vec<&String> = module
            .dependencies
            .iter()
            .filter(|(_, import)| types.contains(&import.as_str()))
            .map(|(d, _)| d)
            .collect();
        if deps.iter().any(|d| get(d).is_none()) {
            return false;
        }
        for dep in deps {
            if !visit(dep, types, sorted) {
                return false;
            }
        }
        sorted.push(id.into());
        true
    }
    let mut out = Vec::new();
    for id in ids {
        visit(id, types, &mut out);
    }
    out
}

/// print_import_map (admin_print_footer_scripts, 9).
pub fn print_import_map<C: ScriptsContext>(
    ctx: &mut C,
    modules: &ScriptModules,
    scripts: &Dependencies,
    site: &str,
) -> Result<Vec<u8>, ScriptError> {
    let mut handles = scripts.import_map_handles();
    let mut processed: Vec<String> = Vec::new();
    let mut classic: Vec<String> = Vec::new();
    while let Some(handle) = handles.pop() {
        if processed.contains(&handle) {
            continue;
        }
        let Some(item) = scripts.get(&handle) else {
            continue;
        };
        processed.push(handle.clone());
        for id in &item.module_dependencies {
            if get(id).is_none() {
                return unsupported(format!("unregistered module dependency {id}"));
            }
            classic.push(id.clone());
        }
        for dep in &item.deps {
            if !processed.contains(dep) {
                handles.push(dep.clone());
            }
        }
    }
    let mut start = modules.queue.clone();
    start.extend(classic.iter().cloned());
    let mut ids: Vec<String> = Vec::new();
    for id in classic
        .into_iter()
        .chain(dependencies(&start, &["static", "dynamic"]))
    {
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    let mut imports = Vec::new();
    for id in ids {
        let src = src(ctx, &id, site)?;
        if !src.is_empty() {
            imports.push(format!("{}:{}", json_string(&id), json_string(&src)));
        }
    }
    if imports.is_empty() {
        return Ok(Vec::new());
    }
    Ok(format!(
        "<script id=\"wp-importmap\" type=\"importmap\">\n{{\"imports\":{{{}}}}}\n</script>\n",
        imports.join(",")
    )
    .into_bytes())
}

/// wp_json_encode( $string, JSON_HEX_TAG | JSON_UNESCAPED_SLASHES ) for the
/// ASCII module IDs and URLs.
fn json_string(value: &str) -> String {
    let mut out = String::from("\"");
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '<' => out.push_str("\\u003C"),
            '>' => out.push_str("\\u003E"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// print_enqueued_script_modules, then print_script_module_preloads.
pub fn print_enqueued<C: ScriptsContext>(
    ctx: &mut C,
    modules: &mut ScriptModules,
    site: &str,
) -> Result<Vec<u8>, ScriptError> {
    let mut out = Vec::new();
    for id in sorted(&modules.queue, &["static", "dynamic"]) {
        if modules.done.contains(&id) || !modules.queue.contains(&id) {
            continue;
        }
        modules.done.push(id.clone());
        let src = src(ctx, &id, site)?;
        if src.is_empty() {
            continue;
        }
        // Core modules all use the 'auto' fetch priority.
        let attributes = vec![
            (
                "type".to_string(),
                wprs_php::Value::String(b"module".to_vec()),
            ),
            ("src".to_string(), wprs_php::Value::String(src.into_bytes())),
            (
                "id".to_string(),
                wprs_php::Value::String(format!("{id}-js-module").into_bytes()),
            ),
        ];
        out.extend(crate::wp_get_script_tag(ctx, attributes)?);
    }
    for id in sorted(&modules.queue, &["static"]) {
        if modules.queue.contains(&id) {
            continue;
        }
        return unsupported(format!("script module preloads ({id})"));
    }
    Ok(out)
}
