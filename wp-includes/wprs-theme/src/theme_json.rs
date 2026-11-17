//! Version 3 theme.json resolution for the bundled block theme. Inputs are
//! compiled JSON sources; neither resolution nor builds read or execute PHP.
use crate::ThemeError;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex, OnceLock};
use wprs_blocks::registry;

pub fn constants() -> Value {
    serde_json::from_str(include_str!("../data/theme-json-constants.json")).expect("pinned schema")
}

pub(crate) fn replace(target: &mut Value, source: &Value) {
    match (target, source) {
        (Value::Object(target), Value::Object(source)) => {
            for (key, value) in source {
                replace(target.entry(key).or_insert(Value::Null), value);
            }
        }
        // PHP array_replace_recursive replaces numeric array entries too.
        (Value::Array(target), Value::Array(source)) => {
            for (i, value) in source.iter().enumerate() {
                if let Some(previous) = target.get_mut(i) {
                    replace(previous, value);
                } else {
                    target.push(value.clone());
                }
            }
        }
        (target, source) => *target = source.clone(),
    }
}

fn set(tree: &mut Value, path: &[&str], value: Value) {
    if let Some((key, rest)) = path.split_first() {
        if !tree.is_object() {
            *tree = json!({});
        }
        set(
            tree.as_object_mut()
                .unwrap()
                .entry(*key)
                .or_insert(Value::Null),
            rest,
            value,
        );
    } else {
        *tree = value;
    }
}

fn get<'a>(tree: &'a Value, path: &[&str]) -> &'a Value {
    path.iter().fold(tree, |value, key| &value[*key])
}

/// Every JSON file under the bundled theme's styles/ directory, in the
/// ksort()ed path order WP_Theme_JSON_Resolver::get_style_variations uses.
pub fn style_variation_files() -> &'static [(&'static str, &'static str)] {
    &[
        (
            "styles/01-evening.json",
            include_str!("../../../wp-content/themes/twentytwentyfive/styles/01-evening.json"),
        ),
        (
            "styles/02-noon.json",
            include_str!("../../../wp-content/themes/twentytwentyfive/styles/02-noon.json"),
        ),
        (
            "styles/03-dusk.json",
            include_str!("../../../wp-content/themes/twentytwentyfive/styles/03-dusk.json"),
        ),
        (
            "styles/04-afternoon.json",
            include_str!("../../../wp-content/themes/twentytwentyfive/styles/04-afternoon.json"),
        ),
        (
            "styles/05-twilight.json",
            include_str!("../../../wp-content/themes/twentytwentyfive/styles/05-twilight.json"),
        ),
        (
            "styles/06-morning.json",
            include_str!("../../../wp-content/themes/twentytwentyfive/styles/06-morning.json"),
        ),
        (
            "styles/07-sunrise.json",
            include_str!("../../../wp-content/themes/twentytwentyfive/styles/07-sunrise.json"),
        ),
        (
            "styles/08-midnight.json",
            include_str!("../../../wp-content/themes/twentytwentyfive/styles/08-midnight.json"),
        ),
        (
            "styles/blocks/01-display.json",
            include_str!(
                "../../../wp-content/themes/twentytwentyfive/styles/blocks/01-display.json"
            ),
        ),
        (
            "styles/blocks/02-subtitle.json",
            include_str!(
                "../../../wp-content/themes/twentytwentyfive/styles/blocks/02-subtitle.json"
            ),
        ),
        (
            "styles/blocks/03-annotation.json",
            include_str!(
                "../../../wp-content/themes/twentytwentyfive/styles/blocks/03-annotation.json"
            ),
        ),
        (
            "styles/blocks/post-terms-1.json",
            include_str!(
                "../../../wp-content/themes/twentytwentyfive/styles/blocks/post-terms-1.json"
            ),
        ),
        (
            "styles/colors/01-evening.json",
            include_str!(
                "../../../wp-content/themes/twentytwentyfive/styles/colors/01-evening.json"
            ),
        ),
        (
            "styles/colors/02-noon.json",
            include_str!("../../../wp-content/themes/twentytwentyfive/styles/colors/02-noon.json"),
        ),
        (
            "styles/colors/03-dusk.json",
            include_str!("../../../wp-content/themes/twentytwentyfive/styles/colors/03-dusk.json"),
        ),
        (
            "styles/colors/04-afternoon.json",
            include_str!(
                "../../../wp-content/themes/twentytwentyfive/styles/colors/04-afternoon.json"
            ),
        ),
        (
            "styles/colors/05-twilight.json",
            include_str!(
                "../../../wp-content/themes/twentytwentyfive/styles/colors/05-twilight.json"
            ),
        ),
        (
            "styles/colors/06-morning.json",
            include_str!(
                "../../../wp-content/themes/twentytwentyfive/styles/colors/06-morning.json"
            ),
        ),
        (
            "styles/colors/07-sunrise.json",
            include_str!(
                "../../../wp-content/themes/twentytwentyfive/styles/colors/07-sunrise.json"
            ),
        ),
        (
            "styles/colors/08-midnight.json",
            include_str!(
                "../../../wp-content/themes/twentytwentyfive/styles/colors/08-midnight.json"
            ),
        ),
        (
            "styles/sections/section-1.json",
            include_str!(
                "../../../wp-content/themes/twentytwentyfive/styles/sections/section-1.json"
            ),
        ),
        (
            "styles/sections/section-2.json",
            include_str!(
                "../../../wp-content/themes/twentytwentyfive/styles/sections/section-2.json"
            ),
        ),
        (
            "styles/sections/section-3.json",
            include_str!(
                "../../../wp-content/themes/twentytwentyfive/styles/sections/section-3.json"
            ),
        ),
        (
            "styles/sections/section-4.json",
            include_str!(
                "../../../wp-content/themes/twentytwentyfive/styles/sections/section-4.json"
            ),
        ),
        (
            "styles/sections/section-5.json",
            include_str!(
                "../../../wp-content/themes/twentytwentyfive/styles/sections/section-5.json"
            ),
        ),
        (
            "styles/typography/typography-preset-1.json",
            include_str!(
                "../../../wp-content/themes/twentytwentyfive/styles/typography/typography-preset-1.json"
            ),
        ),
        (
            "styles/typography/typography-preset-2.json",
            include_str!(
                "../../../wp-content/themes/twentytwentyfive/styles/typography/typography-preset-2.json"
            ),
        ),
        (
            "styles/typography/typography-preset-3.json",
            include_str!(
                "../../../wp-content/themes/twentytwentyfive/styles/typography/typography-preset-3.json"
            ),
        ),
        (
            "styles/typography/typography-preset-4.json",
            include_str!(
                "../../../wp-content/themes/twentytwentyfive/styles/typography/typography-preset-4.json"
            ),
        ),
        (
            "styles/typography/typography-preset-5.json",
            include_str!(
                "../../../wp-content/themes/twentytwentyfive/styles/typography/typography-preset-5.json"
            ),
        ),
        (
            "styles/typography/typography-preset-6.json",
            include_str!(
                "../../../wp-content/themes/twentytwentyfive/styles/typography/typography-preset-6.json"
            ),
        ),
        (
            "styles/typography/typography-preset-7.json",
            include_str!(
                "../../../wp-content/themes/twentytwentyfive/styles/typography/typography-preset-7.json"
            ),
        ),
    ]
}

fn partials() -> Vec<Value> {
    [
        include_str!("../../../wp-content/themes/twentytwentyfive/styles/blocks/01-display.json"),
        include_str!("../../../wp-content/themes/twentytwentyfive/styles/blocks/02-subtitle.json"),
        include_str!(
            "../../../wp-content/themes/twentytwentyfive/styles/blocks/03-annotation.json"
        ),
        include_str!("../../../wp-content/themes/twentytwentyfive/styles/blocks/post-terms-1.json"),
        include_str!("../../../wp-content/themes/twentytwentyfive/styles/sections/section-1.json"),
        include_str!("../../../wp-content/themes/twentytwentyfive/styles/sections/section-2.json"),
        include_str!("../../../wp-content/themes/twentytwentyfive/styles/sections/section-3.json"),
        include_str!("../../../wp-content/themes/twentytwentyfive/styles/sections/section-4.json"),
        include_str!("../../../wp-content/themes/twentytwentyfive/styles/sections/section-5.json"),
    ]
    .into_iter()
    .map(|source| serde_json::from_str(source).expect("pinned variation"))
    .collect()
}

fn variation_names(block: &str) -> Vec<String> {
    let mut names: Vec<String> = registry::metadata(block)
        .and_then(|v| v["styles"].as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(|v| v["name"].as_str().map(str::to_owned))
        .collect();
    for partial in partials() {
        if partial["blockTypes"]
            .as_array()
            .is_some_and(|blocks| blocks.iter().any(|b| b == block))
        {
            names.push(partial["slug"].as_str().unwrap().to_owned());
        }
    }
    names
}

fn style_schema(c: &Value, input: &Value, block: Option<&str>, nested: bool) -> Value {
    let base = &c["VALID_STYLES"];
    let mut schema = base.clone();
    if let Some(elements) = input["elements"].as_object() {
        for element in elements
            .keys()
            .filter(|name| c["ELEMENTS"].get(*name).is_some())
        {
            let mut element_schema = base.clone();
            if let Some(pseudos) = c["VALID_ELEMENT_PSEUDO_SELECTORS"][element].as_array() {
                for pseudo in pseudos {
                    element_schema[pseudo.as_str().unwrap()] = base.clone();
                }
            }
            set(&mut schema, &["elements", element], element_schema);
        }
    }
    if let Some(block) = block {
        if let Some(pseudos) = c["VALID_BLOCK_PSEUDO_SELECTORS"][block].as_array() {
            for pseudo in pseudos {
                schema[pseudo.as_str().unwrap()] = base.clone();
            }
        }
        if let Some(states) = c["VALID_BLOCK_CUSTOM_STATES"][block].as_array() {
            let state_schema = schema.clone();
            for state in states {
                schema[state.as_str().unwrap()] = state_schema.clone();
            }
        }
        if !nested && let Some(variations) = input["variations"].as_object() {
            let valid = variation_names(block);
            for (name, styles) in variations.iter().filter(|(name, _)| valid.contains(name)) {
                let variation = style_schema(c, styles, Some(block), true);
                set(&mut schema, &["variations", name], variation);
            }
        }
    }
    if let Some(blocks) = input["blocks"].as_object() {
        for (name, styles) in blocks
            .iter()
            .filter(|(name, _)| registry::get_registered(name.as_bytes()).is_some())
        {
            let child = style_schema(c, styles, Some(name), nested);
            set(&mut schema, &["blocks", name], child);
        }
    }
    schema
}

fn prune(tree: &mut Value, schema: &Value) {
    if let Some(map) = tree.as_object_mut() {
        map.retain(|key, value| {
            let Some(rule) = schema.get(key) else {
                return false;
            };
            if rule.is_boolean() {
                return value.is_boolean();
            }
            if rule.is_object() || rule.is_array() {
                if !value.is_object() && !value.is_array() {
                    return false;
                }
                if let Some(items) = value.as_array_mut() {
                    if let Some(item_rule) = rule.get(0).or_else(|| rule.get("0")) {
                        for item in items {
                            prune(item, item_rule);
                        }
                    }
                } else {
                    prune(value, rule);
                    if value.as_object().is_some_and(|v| v.is_empty()) {
                        return false;
                    }
                }
            }
            true
        });
    }
}

fn css_variables(tree: &mut Value) {
    match tree {
        Value::String(text) if text.starts_with("var:") => {
            *text = format!("var(--wp--{})", text[4..].replace('|', "--"));
        }
        Value::Object(map) => map.values_mut().for_each(css_variables),
        Value::Array(items) => items.iter_mut().for_each(css_variables),
        _ => (),
    }
}

fn setting_nodes(tree: &Value) -> Vec<Vec<String>> {
    if tree.get("settings").is_none() {
        return Vec::new();
    }
    let mut nodes = vec![vec!["settings".into()]];
    if let Some(blocks) = tree["settings"]["blocks"].as_object() {
        nodes.extend(
            blocks
                .keys()
                .map(|b| vec!["settings".into(), "blocks".into(), b.clone()]),
        );
    }
    nodes
}

fn normalize(mut tree: Value, origin: &str, c: &Value) -> Result<Value, ThemeError> {
    if tree["version"] != 3 {
        return Err(ThemeError::Unsupported(
            "theme.json schema migration before version 3".into(),
        ));
    }
    if !tree["settings"]["viewport"].is_null() {
        return Err(ThemeError::Unsupported(
            "theme.json viewport settings".into(),
        ));
    }
    if let Some(shared) = tree
        .pointer("/styles/variations")
        .and_then(Value::as_object)
        .cloned()
    {
        for block in registry::all() {
            for name in variation_names(block.name) {
                if let Some(styles) = shared.get(&name) {
                    let mut styles = styles.clone();
                    if let Some(local) =
                        tree["styles"]["blocks"][block.name]["variations"].get(&name)
                    {
                        replace(&mut styles, local);
                    }
                    set(
                        &mut tree,
                        &["styles", "blocks", block.name, "variations", &name],
                        styles,
                    );
                }
            }
        }
        tree["styles"].as_object_mut().unwrap().remove("variations");
    }
    tree.as_object_mut().unwrap().retain(|key, _| {
        c["VALID_TOP_LEVEL_KEYS"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == key)
    });
    let mut settings = c["VALID_SETTINGS"].clone();
    for block in registry::all() {
        settings["blocks"][block.name] = c["VALID_SETTINGS"].clone();
    }
    let font_schema = &c["FONT_FAMILY_SCHEMA"];
    let mut family = json!({"default":font_schema,"blocks":font_schema,"theme":font_schema,"custom":font_schema});
    // A numeric schema entry permits the unwrapped font family list as well.
    family["0"] = font_schema[0].clone();
    settings["typography"]["fontFamilies"] = family;
    for (key, schema) in [
        ("styles", style_schema(c, &tree["styles"], None, false)),
        ("settings", settings),
    ] {
        if let Some(subtree) = tree.get_mut(key) {
            if !subtree.is_object() && !subtree.is_array() {
                tree.as_object_mut().unwrap().remove(key);
                continue;
            }
            prune(subtree, &schema);
            css_variables(subtree);
        }
    }
    for node in setting_nodes(&tree) {
        let path: Vec<&str> = node.iter().map(String::as_str).collect();
        let mut settings = get(&tree, &path).clone();
        if settings["appearanceTools"] == true {
            for opt in c["APPEARANCE_TOOLS_OPT_INS"].as_array().unwrap() {
                let opt: Vec<&str> = opt
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v.as_str().unwrap())
                    .collect();
                // A present null is an explicit opt-out and must survive.
                if settings.pointer(&format!("/{}", opt.join("/"))).is_none() {
                    set(&mut settings, &opt, json!(true));
                }
            }
            settings.as_object_mut().unwrap().remove("appearanceTools");
        }
        for preset in c["PRESETS_METADATA"].as_array().unwrap() {
            let preset_path: Vec<&str> = preset["path"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_str().unwrap())
                .collect();
            let value = get(&settings, &preset_path).clone();
            if value.is_array() {
                set(&mut settings, &preset_path, json!({origin:value}));
            }
        }
        set(&mut tree, &path, settings);
    }
    if let Some(scale) = tree.pointer("/settings/spacing/spacingScale").cloned()
        && !c["VALID_ORIGINS"]
            .as_array()
            .unwrap()
            .iter()
            .any(|o| scale.get(o.as_str().unwrap()).is_some())
    {
        set(
            &mut tree,
            &["settings", "spacing", "spacingScale"],
            json!({origin:scale}),
        );
    }
    if let Some(scale) = tree.pointer(&format!("/settings/spacing/spacingScale/{origin}")) {
        let sizes = spacing_sizes(scale)?;
        if sizes.as_array().is_some_and(|v| !v.is_empty()) {
            // The resolver's merge will combine these with explicit sizes.
            let mut generated =
                json!({"version":3,"settings":{"spacing":{"spacingScale":{origin:scale}}}});
            set(
                &mut generated,
                &["settings", "spacing", "spacingSizes", origin],
                tree["settings"]["spacing"]["spacingSizes"][origin].clone(),
            );
            merge(&mut tree, &generated, c)?;
        }
    }
    Ok(tree)
}

fn merge(target: &mut Value, source: &Value, c: &Value) -> Result<(), ThemeError> {
    replace(target, source);
    let mut incoming = source.clone();
    let mut scale = json!({});
    for origin in c["VALID_ORIGINS"].as_array().unwrap() {
        let origin = origin.as_str().unwrap();
        let path = ["settings", "spacing", "spacingScale", origin];
        if !get(target, &path).is_null() {
            replace(&mut scale, get(target, &path));
        }
        if !get(source, &path).is_null() {
            let mut sizes = spacing_sizes(&scale)?.as_array().unwrap().clone();
            let explicit = source["settings"]["spacing"]["spacingSizes"][origin].as_array();
            if let Some(explicit) = explicit {
                for item in explicit {
                    if let Some(previous) = sizes.iter_mut().find(|v| v["slug"] == item["slug"]) {
                        *previous = item.clone();
                    } else {
                        sizes.push(item.clone());
                    }
                }
            }
            if !sizes.is_empty() {
                sizes.sort_by(|a, b| {
                    let slug = |v: &Value| {
                        v["slug"]
                            .as_str()
                            .and_then(|s| s.parse::<f64>().ok())
                            .unwrap_or(0.0)
                    };
                    slug(a).total_cmp(&slug(b))
                });
            }
            set(
                &mut incoming,
                &["settings", "spacing", "spacingSizes", origin],
                json!(sizes),
            );
        }
    }
    for node in setting_nodes(&incoming) {
        let node: Vec<&str> = node.iter().map(String::as_str).collect();
        let mut units = node.clone();
        units.extend(["spacing", "units"]);
        if !get(&incoming, &units).is_null() {
            set(target, &units, get(&incoming, &units).clone());
        }
        for preset in c["PRESETS_METADATA"].as_array().unwrap() {
            let tail: Vec<&str> = preset["path"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_str().unwrap())
                .collect();
            let mut base = node.clone();
            base.extend(&tail);
            for origin in c["VALID_ORIGINS"].as_array().unwrap() {
                let origin = origin.as_str().unwrap();
                let mut path = base.clone();
                path.push(origin);
                if get(&incoming, &path).is_null() {
                    continue;
                }
                let mut content = get(&incoming, &path).clone();
                if origin == "theme" {
                    let mut global_default = vec!["settings"];
                    global_default.extend(&tail);
                    global_default.push("default");
                    let mut local_default = base.clone();
                    local_default.push("default");
                    let defaults: Vec<Value> =
                        [get(target, &global_default), get(target, &local_default)]
                            .into_iter()
                            .filter_map(Value::as_array)
                            .flatten()
                            .cloned()
                            .collect();
                    if let Some(items) = content.as_array_mut() {
                        if preset["use_default_names"] == true {
                            for item in items.iter_mut() {
                                if item.get("name").is_none()
                                    && let Some(default) =
                                        defaults.iter().find(|v| v["slug"] == item["slug"])
                                {
                                    item["name"] = default["name"].clone();
                                }
                            }
                        }
                        let prevent = if let Some(tail) = preset["prevent_override"].as_array() {
                            let tail: Vec<&str> =
                                tail.iter().map(|v| v.as_str().unwrap()).collect();
                            let mut local = node.clone();
                            local.extend(&tail);
                            let mut global = vec!["settings"];
                            global.extend(&tail);
                            let value = if get(target, &local).is_null() {
                                get(target, &global)
                            } else {
                                get(target, &local)
                            };
                            *value == true
                        } else {
                            preset["prevent_override"] == true
                        };
                        if prevent {
                            items
                                .retain(|item| !defaults.iter().any(|v| v["slug"] == item["slug"]));
                        }
                    }
                }
                set(target, &path, content);
            }
        }
    }
    // Background image objects define one image and replace the earlier source.
    fn backgrounds(target: &mut Value, source: &Value) {
        if let Some(image) = source.pointer("/background/backgroundImage")
            && !image.is_null()
        {
            set(target, &["background", "backgroundImage"], image.clone());
        }
        if let Some(blocks) = source["blocks"].as_object() {
            for (name, styles) in blocks {
                backgrounds(&mut target["blocks"][name], styles);
            }
        }
    }
    if let Some(styles) = incoming.get("styles") {
        backgrounds(&mut target["styles"], styles);
    }
    Ok(())
}

/// Resolve the source layers separately as well as the final hierarchy. This
/// makes the input to stylesheet generation inspectable by the native harness.
fn bundled() -> Result<Value, ThemeError> {
    let c = constants();
    let mut core = normalize(
        serde_json::from_str(include_str!("../../theme.json")).expect("pinned core theme.json"),
        "default",
        &c,
    )?;
    let scale = &core["settings"]["spacing"]["spacingScale"]["default"];
    let sizes = spacing_sizes(scale)?;
    set(
        &mut core,
        &["settings", "spacing", "spacingSizes", "default"],
        sizes,
    );
    let mut blocks = json!({"version":3});
    for block in registry::registration_order() {
        let metadata = registry::metadata(block.name).unwrap_or(Value::Null);
        if let Some(style) = metadata.pointer("/supports/__experimentalStyle") {
            set(
                &mut blocks,
                &["styles", "blocks", block.name],
                style.clone(),
            );
        }
        if metadata
            .pointer("/supports/spacing/blockGap/__experimentalDefault")
            .is_some()
            && blocks["styles"]["blocks"][block.name]["spacing"]
                .get("blockGap")
                .is_none()
        {
            set(
                &mut blocks,
                &["styles", "blocks", block.name, "spacing", "blockGap"],
                Value::Null,
            );
        }
    }
    let blocks = normalize(blocks, "blocks", &c)?;
    let mut theme: Value = serde_json::from_str(include_str!(
        "../../../wp-content/themes/twentytwentyfive/theme.json"
    ))
    .expect("pinned theme.json");
    for partial in partials() {
        let slug = partial["slug"].as_str().unwrap();
        let mut styles = partial["styles"].clone();
        for block in partial["blockTypes"].as_array().unwrap() {
            let block = block.as_str().unwrap();
            if let Some(shared) = theme.pointer(&format!("/styles/variations/{slug}")) {
                replace(&mut styles, shared);
            }
            if let Some(local) = theme["styles"]["blocks"][block]["variations"].get(slug) {
                replace(&mut styles, local);
            }
            set(
                &mut theme,
                &["styles", "blocks", block, "variations", slug],
                styles.clone(),
            );
        }
    }
    let theme = normalize(theme, "theme", &c)?;
    let mut supported = normalize(
        json!({"version":3,"settings":{"color":{"custom":true,"customGradient":true},"typography":{"customFontSize":true,"lineHeight":false},"spacing":{"units":false,"padding":false}}}),
        "theme",
        &c,
    )?;
    merge(&mut supported, &theme, &c)?;
    let mut merged = core.clone();
    for layer in [&blocks, &supported] {
        merge(&mut merged, layer, &c)?;
    }
    Ok(json!({"core":core,"blocks":blocks,"theme":supported,"merged":merged}))
}

fn bundled_data() -> &'static Value {
    static BUNDLED: OnceLock<Value> = OnceLock::new();
    BUNDLED.get_or_init(|| bundled().expect("pinned theme sources resolve"))
}

/// Resolve all origins for the differential theme.json API.
pub fn resolve(user: Value) -> Result<Value, ThemeError> {
    let mut result = bundled_data().clone();
    let c = constants();
    let user = normalize(
        if user.is_null() {
            json!({"version":3})
        } else {
            user
        },
        "custom",
        &c,
    )?;
    merge(&mut result["merged"], &user, &c)?;
    result["user"] = user;
    Ok(result)
}

/// A single retained revision bounds memory as styles are edited. Callers read
/// the published user data on each request, so updates and deletions select a
/// different entry without relying on the lifetime of a database row cache.
#[derive(Default)]
struct MergedCache(Option<(String, Arc<Value>)>);

impl MergedCache {
    fn resolve(&mut self, user: Value) -> Result<Arc<Value>, ThemeError> {
        // Object order can affect generated CSS. Value equality ignores that
        // order, so compare the ordered JSON representation instead.
        let input = serde_json::to_string(&user).expect("theme.json value serializes");
        if let Some((key, merged)) = &self.0
            && key == &input
        {
            return Ok(Arc::clone(merged));
        }
        // Resolve only the merged origin; cloning the other bundled origins
        // here would allocate trees which front-end rendering never reads.
        let mut merged = bundled_data()["merged"].clone();
        let c = constants();
        let normalized = normalize(
            if user.is_null() {
                json!({"version": 3})
            } else {
                user.clone()
            },
            "custom",
            &c,
        )?;
        merge(&mut merged, &normalized, &c)?;
        let merged = Arc::new(merged);
        self.0 = Some((input, Arc::clone(&merged)));
        Ok(merged)
    }
}

pub(crate) fn resolve_merged(user: Value) -> Result<Arc<Value>, ThemeError> {
    static CACHE: Mutex<MergedCache> = Mutex::new(MergedCache(None));
    CACHE.lock().expect("merged theme.json cache").resolve(user)
}

fn spacing_sizes(scale: &Value) -> Result<Value, ThemeError> {
    let number = |key: &str| scale[key].as_f64();
    let (Some(steps), Some(medium), Some(increment), Some(unit), Some(operator)) = (
        number("steps"),
        number("mediumStep"),
        number("increment"),
        scale["unit"].as_str(),
        scale["operator"].as_str(),
    ) else {
        return Ok(json!([]));
    };
    if steps == 0.0 || !matches!(operator, "+" | "*") {
        return Ok(json!([]));
    }
    if !(0.0..=100.0).contains(&steps)
        || (operator == "*" && increment <= 0.0)
        || !unit.chars().all(|c| c.is_ascii_alphanumeric() || c == '%')
    {
        return Err(ThemeError::Unsupported(
            "theme.json spacing scale range or unit".into(),
        ));
    }
    let middle = (steps / 2.0).round() as i32;
    let size = |name: String, slug: i32, value: f64| json!({"name":name,"slug":slug.to_string(),"size":format!("{}{unit}",(value * 100.0).round() / 100.0)});
    let mut sizes = Vec::new();
    let mut current = medium;
    let mut remainder = 0;
    for i in 0..(middle - 1).min(4) {
        current = if operator == "+" {
            current - increment
        } else if increment > 1.0 {
            current / increment
        } else {
            current * increment
        };
        if current <= 0.0 {
            remainder = middle - 1 - i;
            break;
        }
        sizes.push(size(
            if i == 0 {
                "Small".into()
            } else if i == 1 {
                "X-Small".into()
            } else {
                format!("{i}X-Small")
            },
            40 - i * 10,
            current,
        ));
    }
    sizes.reverse();
    sizes.push(size("Medium".into(), 50, medium));
    current = medium;
    for i in 0..(steps - f64::from(middle) + f64::from(remainder)).ceil() as i32 {
        current = if operator == "+" {
            current + increment
        } else if increment >= 1.0 {
            current * increment
        } else {
            current / increment
        };
        sizes.push(size(
            if i == 0 {
                "Large".into()
            } else if i == 1 {
                "X-Large".into()
            } else {
                format!("{i}X-Large")
            },
            60 + i * 10,
            current,
        ));
    }
    Ok(json!(sizes))
}

#[cfg(test)]
mod cache_tests {
    use super::*;

    #[test]
    fn merged_cache_tracks_edits_deletion_and_rejected_updates() {
        let mut cache = MergedCache::default();
        let original = cache.resolve(Value::Null).unwrap();
        assert_eq!(*original, resolve(Value::Null).unwrap()["merged"]);
        assert!(Arc::ptr_eq(&original, &cache.resolve(Value::Null).unwrap()));

        for color in ["#123456", "#abcdef"] {
            let user = json!({"version": 3, "styles": {"color": {"text": color}}});
            let edited = cache.resolve(user.clone()).unwrap();
            assert_eq!(*edited, resolve(user.clone()).unwrap()["merged"]);
            assert_eq!(edited["styles"]["color"]["text"], color);
            assert!(Arc::ptr_eq(&edited, &cache.resolve(user.clone()).unwrap()));
            assert!(cache.resolve(json!({"version": 2})).is_err());
            // Rejected edits must not replace the last valid cache entry.
            assert!(Arc::ptr_eq(&edited, &cache.resolve(user).unwrap()));
        }
        assert_eq!(*cache.resolve(Value::Null).unwrap(), *original);

        let first: Value = serde_json::from_str(
            r##"{"version":3,"settings":{"custom":{"first":"a","second":"b"}}}"##,
        )
        .unwrap();
        let reordered: Value = serde_json::from_str(
            r##"{"version":3,"settings":{"custom":{"second":"b","first":"a"}}}"##,
        )
        .unwrap();
        let first = cache.resolve(first).unwrap();
        let second = cache.resolve(reordered.clone()).unwrap();
        assert!(!Arc::ptr_eq(&first, &second));
        assert_eq!(
            serde_json::to_string(&*second).unwrap(),
            serde_json::to_string(&resolve(reordered).unwrap()["merged"]).unwrap()
        );
    }
}
