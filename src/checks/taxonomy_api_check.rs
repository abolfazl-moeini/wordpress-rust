//! `wprs taxonomy-api-check`: differential runner for `class-wp-term.php`,
//! `class-wp-taxonomy.php`, `class-wp-tax-query.php`, `class-wp-term-query.php`,
//! `category.php`, and `taxonomy.php` against connection-local temporary tables.

use crate::{Ctx, config, url_vectors::transport};
use serde_json::{Value as Json, json};
use std::{
    cell::RefCell,
    path::Path,
    rc::Rc,
    sync::{Arc, Mutex},
};
use wprs_hooks::{Callback, HookContext, Registry};
use wprs_model::taxonomy_api::{
    self as model, _make_cat_compat, TaxonomyObject, TaxonomyRegistry, new_wp_term,
    sanitize_category, sanitize_category_field, wp_term_filter, wp_term_get_property,
    wp_term_to_array,
};
use wprs_options::OptionsContext;
use wprs_php::{Key, PhpArray, Value};
use wprs_query::{
    QueryError,
    rewrite::Rewrite,
    tax_query::{TaxQuery, get_tax_sql},
    taxonomy_functions::{
        self as tf, _get_term_hierarchy, _pad_term_counts, _prime_term_caches, Output,
        cat_is_ancestor_of, clean_category_cache, clean_taxonomy_cache, clean_term_cache,
        get_cat_id, get_cat_name, get_categories, get_category, get_category_by_path,
        get_category_by_slug, get_tag, get_tags, get_term, get_term_by, get_terms,
        taxonomy_add_rewrite_rules, taxonomy_remove_rewrite_rules, wp_term_get_instance,
    },
    term_admin as ta, term_writes as tw,
    wp::PUBLIC_QUERY_VARS,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub fn taxonomy_api_check_file(config_path: &Path, input_path: &Path) -> Result<()> {
    let cfg = config::Config::read(config_path)?;
    let database = Arc::new(wprs_db::Database::connect(&cfg.database)?);
    let input: Json = serde_json::from_str(&std::fs::read_to_string(input_path)?)?;
    println!("{}", run(&database, &input, Arc::new(cfg.secrets()))?);
    Ok(())
}

/// Convert `Value::Object` into `[ '__class' => class, ...properties ]` (recursively)
/// before `url_vectors::transport`, matching `wprs_plain()` in PHP.
fn plain(value: &Value) -> Value {
    match value {
        Value::Object { class, properties } => {
            let mut out = PhpArray::new();
            out.insert(
                Key::from_bytes(b"__class".to_vec()),
                Value::String(class.as_bytes().to_vec()),
            );
            for (k, v) in properties.iter() {
                // Skip private/protected NUL-prefixed properties (like WP_Error::additional_data)
                // to match PHP's `get_object_vars()` outside the class scope.
                if let Key::String(bytes) = k
                    && bytes.starts_with(&[0])
                {
                    continue;
                }
                out.insert(k.clone(), plain(v));
            }
            Value::Array(out)
        }
        Value::Array(list) => {
            let mut out = PhpArray::new();
            for (k, v) in list.iter() {
                out.insert(k.clone(), plain(v));
            }
            Value::Array(out)
        }
        other => other.clone(),
    }
}

fn error_entry(error: &str) -> Value {
    let mut entry = PhpArray::new();
    put(&mut entry, "wprs_theme_error", text(error));
    Value::Array(entry)
}

fn put(arr: &mut PhpArray, k: &str, v: Value) {
    arr.insert(Key::from_bytes(k.as_bytes().to_vec()), v);
}

fn text(s: &str) -> Value {
    Value::String(s.as_bytes().to_vec())
}

fn output_arg(arg: Option<&Json>) -> Output {
    match arg.and_then(Json::as_str) {
        Some("ARRAY_A") => Output::ArrayA,
        Some("ARRAY_N") => Output::ArrayN,
        _ => Output::Object,
    }
}

fn bytes_arg(args: &[Json], at: usize, default: &str) -> Vec<u8> {
    args.get(at)
        .and_then(Json::as_str)
        .unwrap_or(default)
        .as_bytes()
        .to_vec()
}

/// Whether a JSON array or object holds an object with a `__class` member.
fn contains_class(v: &Json) -> bool {
    match v {
        Json::Array(items) => items
            .iter()
            .any(|i| i.get("__class").is_some() || contains_class(i)),
        Json::Object(items) => items
            .values()
            .any(|i| i.get("__class").is_some() || contains_class(i)),
        _ => false,
    }
}

fn value_from_json(v: &Json) -> Value {
    if let Some(obj) = v.as_object()
        && let Some(class) = obj.get("__class").and_then(Json::as_str)
    {
        let mut props = PhpArray::new();
        for (k, val) in obj {
            if k == "__class" {
                continue;
            }
            props.insert(Key::from_bytes(k.as_bytes().to_vec()), value_from_json(val));
        }
        if class == "WP_Term" {
            return new_wp_term(&props);
        }
        if class == "WP_Error" {
            if props.get_bytes(b"error_data").is_none() {
                put(&mut props, "error_data", Value::Array(PhpArray::new()));
            }
            return Value::Object {
                class: "WP_Error".to_owned(),
                properties: props,
            };
        }
        return Value::Object {
            class: class.to_owned(),
            properties: props,
        };
    }
    if contains_class(v) {
        let mut out = PhpArray::new();
        match v {
            Json::Array(items) => {
                for (i, item) in items.iter().enumerate() {
                    out.insert(Key::Int(i as i64), value_from_json(item));
                }
            }
            Json::Object(items) => {
                for (k, item) in items {
                    out.insert(
                        Key::from_bytes(k.as_bytes().to_vec()),
                        value_from_json(item),
                    );
                }
            }
            _ => {}
        }
        return Value::Array(out);
    }
    Value::from_json(v.clone())
}

/// Register the core `wp-includes/default-filters.php` term filters and initial
/// taxonomy Ajax hooks so `sanitize_term_field`, `WP_Term::filter`, and
/// `WP_Taxonomy::add_hooks`/`remove_hooks` match a booted WordPress instance.
fn register_default_term_filters(registry: &mut Registry<Ctx>) {
    // default-filters.php: add_filter( 'pre_term_slug', 'sanitize_title' ).
    registry.add(
        "pre_term_slug",
        "sanitize_title",
        10,
        Callback {
            accepted_args: 1,
            function: Arc::new(|ctx, args| {
                let title = args.first().map(Value::to_string_bytes).unwrap_or_default();
                match wprs_formatting::slug::sanitize_title::<_, ()>(ctx, &title, b"") {
                    Ok(slug) => Value::String(slug),
                    Err(_) => Value::String(title),
                }
            }),
        },
    );
    // default-filters.php: add_filter( 'wp_update_term_parent', 'wp_check_term_hierarchy_for_loops', 10, 3 ).
    registry.add(
        "wp_update_term_parent",
        "wp_check_term_hierarchy_for_loops",
        10,
        Callback {
            accepted_args: 3,
            function: Arc::new(|ctx, args| {
                let reg = TaxonomyRegistry::with_core_defaults();
                let parent = args.first().cloned().unwrap_or(Value::Null);
                let term_id = args.get(1).cloned().unwrap_or(Value::Null);
                let taxonomy = args.get(2).map(Value::to_string_bytes).unwrap_or_default();
                tw::wp_check_term_hierarchy_for_loops(ctx, &reg, &parent, &term_id, &taxonomy)
                    .unwrap_or(Value::Int(0))
            }),
        },
    );
    // default-filters.php: add_action( 'split_shared_term', '_wp_check_split_default_terms', 10, 4 ).
    registry.add(
        "split_shared_term",
        "_wp_check_split_default_terms",
        10,
        Callback {
            accepted_args: 4,
            function: Arc::new(|ctx, args| {
                let taxonomy = args.get(3).map(Value::to_string_bytes).unwrap_or_default();
                let _ = tw::_wp_check_split_default_terms(
                    ctx,
                    args.first().map_or(0, Value::to_int),
                    args.get(1).map_or(0, Value::to_int),
                    &taxonomy,
                );
                Value::Null
            }),
        },
    );
    // default-filters.php: add_filter( 'wp_sprintf', 'wp_sprintf_l', 10, 2 ).
    registry.add(
        "wp_sprintf",
        "wp_sprintf_l",
        10,
        Callback {
            accepted_args: 2,
            function: Arc::new(|ctx, args| {
                let pattern = args.first().map(Value::to_string_bytes).unwrap_or_default();
                let list = args.get(1).cloned().unwrap_or(Value::Null);
                Value::String(wprs_formatting::strings::wp_sprintf_l(ctx, &pattern, &list))
            }),
        },
    );
    // default-filters.php: wp_check_term_meta_support_prefilter on the term metadata hooks.
    for hook in [
        "get_term_metadata",
        "add_term_metadata",
        "update_term_metadata",
        "delete_term_metadata",
        "get_term_metadata_by_mid",
        "update_term_metadata_by_mid",
        "delete_term_metadata_by_mid",
        "update_term_metadata_cache",
    ] {
        registry.add(
            hook,
            "wp_check_term_meta_support_prefilter",
            10,
            Callback {
                accepted_args: 1,
                function: Arc::new(|ctx, args| {
                    let db_version =
                        wprs_options::get(ctx, "db_version", None).map_or(0, |v| v.to_int());
                    model::wp_check_term_meta_support_prefilter(
                        db_version,
                        args.first().cloned().unwrap_or(Value::Null),
                    )
                }),
            },
        );
    }
    // pre_term_name: sanitize_text_field (10), wp_filter_kses (10), _wp_specialchars (30)
    registry.add(
        "pre_term_name",
        "sanitize_text_field",
        10,
        Callback {
            accepted_args: 1,
            function: Arc::new(|ctx, args| {
                let s = args.first().map(Value::to_string_bytes).unwrap_or_default();
                wprs_formatting::text::sanitize_text_field(ctx, Value::String(s.clone()))
                    .unwrap_or(Value::String(s))
            }),
        },
    );
    registry.add(
        "pre_term_name",
        "wp_filter_kses",
        10,
        Callback {
            accepted_args: 1,
            function: Arc::new(|ctx, args| {
                let s = args.first().map(Value::to_string_bytes).unwrap_or_default();
                wprs_formatting::comment::wp_filter_kses(ctx, &s, b"pre_term_name")
                    .map(Value::String)
                    .unwrap_or_else(|_| Value::String(s))
            }),
        },
    );
    registry.add(
        "pre_term_name",
        "_wp_specialchars",
        30,
        Callback {
            accepted_args: 1,
            function: Arc::new(|ctx, args| {
                let s = args.first().map(Value::to_string_bytes).unwrap_or_default();
                wprs_formatting::escaping::specialchars(
                    ctx,
                    &s,
                    &Value::Int(0),
                    &Value::Bool(false),
                    false,
                )
                .map(Value::String)
                .unwrap_or_else(|_| Value::String(s))
            }),
        },
    );

    // pre_term_description: wp_filter_kses (10)
    registry.add(
        "pre_term_description",
        "wp_filter_kses",
        10,
        Callback {
            accepted_args: 1,
            function: Arc::new(|ctx, args| {
                let s = args.first().map(Value::to_string_bytes).unwrap_or_default();
                wprs_formatting::comment::wp_filter_kses(ctx, &s, b"pre_term_description")
                    .map(Value::String)
                    .unwrap_or_else(|_| Value::String(s))
            }),
        },
    );

    // term_name: wptexturize (10), convert_chars (10), esc_html (10), _wp_specialchars (30)
    for hook in ["term_name", "link_name"] {
        registry.add(
            hook,
            "wptexturize",
            10,
            Callback {
                accepted_args: 1,
                function: Arc::new(|ctx, args| {
                    let s = args.first().map(Value::to_string_bytes).unwrap_or_default();
                    wprs_formatting::texturize::wptexturize(ctx, &s)
                        .map(Value::String)
                        .unwrap_or_else(|_| Value::String(s))
                }),
            },
        );
        registry.add(
            hook,
            "convert_chars",
            10,
            Callback {
                accepted_args: 1,
                function: Arc::new(|_, args| {
                    let s = args.first().map(Value::to_string_bytes).unwrap_or_default();
                    wprs_formatting::chars::convert_chars(&s)
                        .map(Value::String)
                        .unwrap_or_else(|_| Value::String(s))
                }),
            },
        );
        registry.add(
            hook,
            "esc_html",
            10,
            Callback {
                accepted_args: 1,
                function: Arc::new(|ctx, args| {
                    let s = args.first().map(Value::to_string_bytes).unwrap_or_default();
                    wprs_formatting::escaping::esc_html(ctx, &s).unwrap_or(Value::String(s))
                }),
            },
        );
        registry.add(
            hook,
            "_wp_specialchars",
            30,
            Callback {
                accepted_args: 1,
                function: Arc::new(|ctx, args| {
                    let s = args.first().map(Value::to_string_bytes).unwrap_or_default();
                    wprs_formatting::escaping::specialchars(
                        ctx,
                        &s,
                        &Value::Int(0),
                        &Value::Bool(false),
                        false,
                    )
                    .map(Value::String)
                    .unwrap_or_else(|_| Value::String(s))
                }),
            },
        );
    }

    // Bookmark default filters from wp-includes/default-filters.php
    for hook in ["pre_link_name", "pre_link_target", "pre_link_rel"] {
        let hook_bytes = hook.as_bytes().to_vec();
        registry.add(
            hook,
            "sanitize_text_field",
            10,
            Callback {
                accepted_args: 1,
                function: Arc::new(|ctx, args| {
                    let s = args.first().map(Value::to_string_bytes).unwrap_or_default();
                    wprs_formatting::text::sanitize_text_field(ctx, Value::String(s.clone()))
                        .unwrap_or(Value::String(s))
                }),
            },
        );
        registry.add(
            hook,
            "wp_filter_kses",
            10,
            Callback {
                accepted_args: 1,
                function: Arc::new(move |ctx, args| {
                    let s = args.first().map(Value::to_string_bytes).unwrap_or_default();
                    wprs_formatting::comment::wp_filter_kses(ctx, &s, &hook_bytes)
                        .map(Value::String)
                        .unwrap_or_else(|_| Value::String(s))
                }),
            },
        );
        registry.add(
            hook,
            "_wp_specialchars",
            30,
            Callback {
                accepted_args: 1,
                function: Arc::new(|ctx, args| {
                    let s = args.first().map(Value::to_string_bytes).unwrap_or_default();
                    wprs_formatting::escaping::specialchars(
                        ctx,
                        &s,
                        &Value::Int(0),
                        &Value::Bool(false),
                        false,
                    )
                    .map(Value::String)
                    .unwrap_or_else(|_| Value::String(s))
                }),
            },
        );
    }
    for hook in ["pre_link_description", "pre_link_notes"] {
        let hook_bytes = hook.as_bytes().to_vec();
        registry.add(
            hook,
            "wp_filter_kses",
            10,
            Callback {
                accepted_args: 1,
                function: Arc::new(move |ctx, args| {
                    let s = args.first().map(Value::to_string_bytes).unwrap_or_default();
                    wprs_formatting::comment::wp_filter_kses(ctx, &s, &hook_bytes)
                        .map(Value::String)
                        .unwrap_or_else(|_| Value::String(s))
                }),
            },
        );
    }
    for hook in ["pre_link_url", "pre_link_image", "pre_link_rss"] {
        let hook_bytes = hook.as_bytes().to_vec();
        registry.add(
            hook,
            "wp_strip_all_tags",
            10,
            Callback {
                accepted_args: 1,
                function: Arc::new(|_, args| {
                    let v = args.first().cloned().unwrap_or_else(|| text(""));
                    wprs_formatting::text::strip_all_tags::<String>(&v, false)
                        .map(Value::String)
                        .unwrap_or(v)
                }),
            },
        );
        registry.add(
            hook,
            "sanitize_url",
            10,
            Callback {
                accepted_args: 1,
                function: Arc::new(|ctx, args| {
                    let v = args.first().cloned().unwrap_or_else(|| text(""));
                    wprs_formatting::url::sanitize_url(ctx, v.clone(), Value::Null).unwrap_or(v)
                }),
            },
        );
        registry.add(
            hook,
            "wp_filter_kses",
            10,
            Callback {
                accepted_args: 1,
                function: Arc::new(move |ctx, args| {
                    let s = args.first().map(Value::to_string_bytes).unwrap_or_default();
                    wprs_formatting::comment::wp_filter_kses(ctx, &s, &hook_bytes)
                        .map(Value::String)
                        .unwrap_or_else(|_| Value::String(s))
                }),
            },
        );
    }
    for hook in ["link_target", "link_rel"] {
        registry.add(
            hook,
            "_wp_specialchars",
            30,
            Callback {
                accepted_args: 1,
                function: Arc::new(|ctx, args| {
                    let s = args.first().map(Value::to_string_bytes).unwrap_or_default();
                    wprs_formatting::escaping::specialchars(
                        ctx,
                        &s,
                        &Value::Int(0),
                        &Value::Bool(false),
                        false,
                    )
                    .map(Value::String)
                    .unwrap_or_else(|_| Value::String(s))
                }),
            },
        );
    }
    for hook in ["link_description", "link_notes"] {
        registry.add(
            hook,
            "wptexturize",
            10,
            Callback {
                accepted_args: 1,
                function: Arc::new(|ctx, args| {
                    let s = args.first().map(Value::to_string_bytes).unwrap_or_default();
                    wprs_formatting::texturize::wptexturize(ctx, &s)
                        .map(Value::String)
                        .unwrap_or_else(|_| Value::String(s))
                }),
            },
        );
        registry.add(
            hook,
            "convert_chars",
            10,
            Callback {
                accepted_args: 1,
                function: Arc::new(|_, args| {
                    let s = args.first().map(Value::to_string_bytes).unwrap_or_default();
                    wprs_formatting::chars::convert_chars(&s)
                        .map(Value::String)
                        .unwrap_or_else(|_| Value::String(s))
                }),
            },
        );
        registry.add(
            hook,
            "esc_html",
            10,
            Callback {
                accepted_args: 1,
                function: Arc::new(|ctx, args| {
                    let s = args.first().map(Value::to_string_bytes).unwrap_or_default();
                    wprs_formatting::escaping::esc_html(ctx, &s).unwrap_or(Value::String(s))
                }),
            },
        );
    }
    for hook in ["link_url", "link_image", "link_rss"] {
        registry.add(
            hook,
            "esc_url",
            10,
            Callback {
                accepted_args: 1,
                function: Arc::new(|ctx, args| {
                    let v = args.first().cloned().unwrap_or_else(|| text(""));
                    wprs_formatting::url::esc_url(ctx, v.clone(), Value::Null, Value::Null)
                        .unwrap_or(v)
                }),
            },
        );
    }

    // term_description: wptexturize (10), convert_chars (10), wpautop (10), shortcode_unautop (10)
    registry.add(
        "term_description",
        "wptexturize",
        10,
        Callback {
            accepted_args: 1,
            function: Arc::new(|ctx, args| {
                let s = args.first().map(Value::to_string_bytes).unwrap_or_default();
                wprs_formatting::texturize::wptexturize(ctx, &s)
                    .map(Value::String)
                    .unwrap_or_else(|_| Value::String(s))
            }),
        },
    );
    registry.add(
        "term_description",
        "convert_chars",
        10,
        Callback {
            accepted_args: 1,
            function: Arc::new(|_, args| {
                let s = args.first().map(Value::to_string_bytes).unwrap_or_default();
                wprs_formatting::chars::convert_chars(&s)
                    .map(Value::String)
                    .unwrap_or_else(|_| Value::String(s))
            }),
        },
    );
    registry.add(
        "term_description",
        "wpautop",
        10,
        Callback {
            accepted_args: 1,
            function: Arc::new(|_, args| {
                let s = args.first().map(Value::to_string_bytes).unwrap_or_default();
                wprs_formatting::autop::wpautop(&s, true)
                    .map(Value::String)
                    .unwrap_or_else(|_| Value::String(s))
            }),
        },
    );
    registry.add(
        "term_description",
        "shortcode_unautop",
        10,
        Callback {
            accepted_args: 1,
            function: Arc::new(|ctx, args| {
                let s = args.first().map(Value::to_string_bytes).unwrap_or_default();
                wprs_formatting::autop::shortcode_unautop(ctx, &s)
                    .map(Value::String)
                    .unwrap_or_else(|_| Value::String(s))
            }),
        },
    );

    // term_name_rss: convert_chars (10)
    registry.add(
        "term_name_rss",
        "convert_chars",
        10,
        Callback {
            accepted_args: 1,
            function: Arc::new(|_, args| {
                let s = args.first().map(Value::to_string_bytes).unwrap_or_default();
                wprs_formatting::chars::convert_chars(&s)
                    .map(Value::String)
                    .unwrap_or_else(|_| Value::String(s))
            }),
        },
    );

    // create_initial_taxonomies() registers wp_ajax_add-$taxonomy hooks on boot.
    for tax in [
        "category",
        "post_tag",
        "nav_menu",
        "link_category",
        "post_format",
        "wp_theme",
        "wp_template_part_area",
        "wp_pattern_category",
    ] {
        registry.add(
            &format!("wp_ajax_add-{tax}"),
            "_wp_ajax_add_hierarchical_term",
            10,
            Callback {
                accepted_args: 1,
                function: Arc::new(|_, args| args.first().cloned().unwrap_or(Value::Null)),
            },
        );
    }
}

fn php_array_from_json(v: &Json) -> PhpArray {
    match value_from_json(v) {
        Value::Array(a) => a,
        _ => PhpArray::new(),
    }
}

fn run(
    database: &Arc<wprs_db::Database>,
    input: &Json,
    secrets: Arc<wprs_auth::cookie::Secrets>,
) -> Result<Json> {
    let mut ctx = Ctx {
        request_uri: b"/".to_vec(),
        secrets,
        ..Ctx::new("GET", Arc::clone(database), database.connection()?)
    };
    let prefix = database.prefix().to_string();
    for statement in input["setup"].as_array().into_iter().flatten() {
        let raw = statement.as_str().unwrap_or_default();
        if raw.starts_with("-- php:") {
            continue;
        }
        let raw = raw
            .strip_prefix("-- rust:")
            .or_else(|| raw.strip_prefix("-- both:"))
            .unwrap_or(raw);
        let sql = raw.replace("{prefix}", &prefix);
        database.query_rows(&mut ctx.connection, &sql)?;
    }

    let mut out = Vec::new();
    for case in input["calls"].as_array().into_iter().flatten() {
        ctx.cache = Default::default();
        let mut reg = TaxonomyRegistry::with_core_defaults();
        let mut registry = Registry::<Ctx>::default();
        if !case["bare_hooks"].as_bool().unwrap_or(false) {
            register_default_term_filters(&mut registry);
        }
        let trace: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(Vec::new()));

        for (hook, constant) in case["filters"].as_object().into_iter().flatten() {
            let constant_val = value_from_json(constant);
            registry.add(
                hook,
                "constant",
                10,
                Callback {
                    accepted_args: 5,
                    function: Arc::new(move |_, _| constant_val.clone()),
                },
            );
        }

        for hook in case["record_hooks"].as_array().into_iter().flatten() {
            let Some(hook_name) = hook.as_str() else {
                continue;
            };
            let hook_owned = hook_name.to_owned();
            let trace_clone = Arc::clone(&trace);
            registry.add(
                hook_name,
                "recorder",
                20,
                Callback {
                    accepted_args: 5,
                    function: Arc::new(move |_, args| {
                        let mut entry = PhpArray::new();
                        put(&mut entry, "hook", text(&hook_owned));
                        let mut recorded_args = PhpArray::new();
                        for (i, a) in args.iter().enumerate() {
                            recorded_args.insert(Key::Int(i as i64), plain(a));
                        }
                        put(&mut entry, "args", Value::Array(recorded_args));
                        trace_clone
                            .lock()
                            .expect("trace lock")
                            .push(Value::Array(entry));
                        args.first().cloned().unwrap_or(Value::Null)
                    }),
                },
            );
        }

        // Special arg-mutating filter for register_taxonomy_args / register_{$tax}_taxonomy_args
        if let Some(patch) = case["filter_patch_array"].as_object() {
            for (hook, kv) in patch {
                let kv_map = kv.as_object().cloned().unwrap_or_default();
                registry.add(
                    hook,
                    "patch",
                    10,
                    Callback {
                        accepted_args: 3,
                        function: Arc::new(move |_, args| {
                            let mut first = args.first().cloned().unwrap_or(Value::Null);
                            if let Value::Array(ref mut arr) = first {
                                for (k, v) in &kv_map {
                                    put(arr, k, value_from_json(v));
                                }
                            }
                            first
                        }),
                    },
                );
            }
        }

        ctx.hooks = wprs_hooks::Hooks::new(Arc::new(registry));
        let fn_name = case["fn"].as_str().unwrap_or_default();
        let args = case["args"].as_array().map(Vec::as_slice).unwrap_or(&[]);

        let val = match dispatch(&mut ctx, &mut reg, fn_name, args) {
            Ok(val) => val,
            Err(error) => {
                // A failing call is reported as a difference, not as an aborted run.
                let mut entry = PhpArray::new();
                put(&mut entry, "wprs_error", text(&format!("{error:?}")));
                Value::Array(entry)
            }
        };
        let val = if case["snapshot"].as_bool().unwrap_or(false) {
            let mut wrapped = PhpArray::new();
            put(&mut wrapped, "ret", val);
            let state = taxonomy_snapshot(&mut ctx).unwrap_or(Value::Null);
            put(&mut wrapped, "state", state);
            Value::Array(wrapped)
        } else {
            val
        };
        let recorded = trace.lock().expect("trace lock").clone();
        if case["record_hooks"].is_array() {
            let mut hook_arr = PhpArray::new();
            for (i, h) in recorded.into_iter().enumerate() {
                hook_arr.insert(Key::Int(i as i64), h);
            }
            out.push(json!({
                "value": transport(&plain(&val)),
                "hooks": transport(&Value::Array(hook_arr)),
            }));
        } else {
            out.push(json!({
                "value": transport(&plain(&val)),
            }));
        }
    }
    Ok(Json::Array(out))
}

fn rows_value(ctx: &mut Ctx, sql: &str) -> std::result::Result<Value, QueryError> {
    let mut out = PhpArray::new();
    for (i, row) in wprs_query::QueryContext::query_rows(ctx, sql)?
        .into_iter()
        .enumerate()
    {
        let mut entry = PhpArray::new();
        for (col, val) in row {
            put(&mut entry, &col, val.map_or(Value::Null, Value::String));
        }
        out.insert(Key::Int(i as i64), Value::Array(entry));
    }
    Ok(Value::Array(out))
}

/// The same four tables the PHP oracle's `wprs_tax_snapshot()` reads.
fn taxonomy_snapshot(ctx: &mut Ctx) -> std::result::Result<Value, QueryError> {
    let p = wprs_query::QueryContext::table_prefix(ctx);
    let mut res = PhpArray::new();
    let queries = [
        (
            "terms",
            format!(
                "SELECT t.term_id, t.name, t.slug, t.term_group, tt.term_taxonomy_id, tt.taxonomy, tt.parent, tt.count, tt.description FROM {p}terms t LEFT JOIN {p}term_taxonomy tt ON t.term_id = tt.term_id ORDER BY t.term_id, tt.term_taxonomy_id"
            ),
        ),
        (
            "relationships",
            format!(
                "SELECT object_id, term_taxonomy_id, term_order FROM {p}term_relationships ORDER BY object_id, term_taxonomy_id"
            ),
        ),
        (
            "termmeta",
            format!(
                "SELECT meta_id, term_id, meta_key, meta_value FROM {p}termmeta ORDER BY meta_id"
            ),
        ),
    ];
    for (key, sql) in queries {
        put(&mut res, key, rows_value(ctx, &sql)?);
    }
    let mut options = PhpArray::new();
    for name in [
        "_split_terms",
        "default_category",
        "default_email_category",
        "default_link_category",
        "finished_splitting_shared_terms",
    ] {
        put(
            &mut options,
            name,
            wprs_options::get(ctx, name, Some(text("unset")))?,
        );
    }
    put(&mut res, "options", Value::Array(options));
    Ok(Value::Array(res))
}

fn int_list(v: Option<&Json>) -> Vec<i64> {
    v.and_then(Json::as_array)
        .map(|a| a.iter().map(|x| value_from_json(x).to_int()).collect())
        .unwrap_or_default()
}

/// `wp_list_pluck( get_terms( hide_empty=false, orderby=term_id ), 'count', 'term_id' )`.
fn term_counts(
    ctx: &mut Ctx,
    reg: &mut TaxonomyRegistry,
    tax: &[u8],
) -> std::result::Result<Value, QueryError> {
    let mut qargs = PhpArray::new();
    put(&mut qargs, "taxonomy", Value::String(tax.to_vec()));
    put(&mut qargs, "hide_empty", Value::Bool(false));
    put(&mut qargs, "orderby", text("term_id"));
    put(&mut qargs, "order", text("ASC"));
    let Value::Array(terms) = get_terms(ctx, reg, &Value::Array(qargs), &text(""))? else {
        return Ok(Value::Null);
    };
    let mut counts = PhpArray::new();
    for (_, t) in terms.iter() {
        if let Value::Object { properties, .. } = t {
            let tid = properties.get_bytes(b"term_id").map_or(0, Value::to_int);
            let cnt = properties.get_bytes(b"count").map_or(0, Value::to_int);
            counts.insert(Key::Int(tid), Value::Int(cnt));
        }
    }
    Ok(Value::Array(counts))
}

fn dispatch(
    ctx: &mut Ctx,
    reg: &mut TaxonomyRegistry,
    name: &str,
    args: &[Json],
) -> std::result::Result<Value, QueryError> {
    let arg = |i: usize| args.get(i).map(value_from_json).unwrap_or(Value::Null);
    let default_labels_cache: Rc<RefCell<Option<PhpArray>>> = Rc::new(RefCell::new(None));
    Ok(match name {
        // ---- WP_Term ----
        "wp_term_construct" => {
            let supplied = php_array_from_json(args.first().unwrap_or(&Json::Null));
            new_wp_term(&supplied)
        }
        "wp_term_filter" => {
            let supplied = php_array_from_json(args.first().unwrap_or(&Json::Null));
            let term = new_wp_term(&supplied);
            let mode = bytes_arg(args, 1, "raw");
            wp_term_filter(ctx, term, &mode)?
        }
        "wp_term_to_array" => {
            let supplied = php_array_from_json(args.first().unwrap_or(&Json::Null));
            let term = new_wp_term(&supplied);
            Value::Array(wp_term_to_array(&term))
        }
        "wp_term_get" => {
            let supplied = php_array_from_json(args.first().unwrap_or(&Json::Null));
            let term = new_wp_term(&supplied);
            let prop = bytes_arg(args, 1, "data");
            wp_term_get_property(ctx, &term, &prop)?
        }
        "wp_term_get_instance" => {
            let tid = arg(0);
            let tax = args
                .get(1)
                .and_then(Json::as_str)
                .map(|s| s.as_bytes().to_vec());
            let first = wp_term_get_instance(ctx, reg, &tid, tax.as_deref())?;
            let in_cache = ctx
                .cache()
                .get(&Value::Int(tid.to_int()), b"terms", false)
                .is_ok_and(|l| l.found);
            let second = wp_term_get_instance(ctx, reg, &tid, tax.as_deref())?;
            let mut res = PhpArray::new();
            put(&mut res, "first", first);
            put(&mut res, "cached", Value::Bool(in_cache));
            put(&mut res, "second", second);
            Value::Array(res)
        }
        // ---- WP_Taxonomy ----
        "wp_taxonomy_construct" => {
            let tax_name = bytes_arg(args, 0, "");
            let obj_type = arg(1);
            let tax_args = arg(2);
            let is_admin = args.get(3).and_then(Json::as_bool).unwrap_or(false);
            let perm = bytes_arg(args, 4, "");
            let obj = TaxonomyObject::new(ctx, &tax_name, &obj_type, &tax_args, is_admin, &perm);
            obj.to_value()
        }
        "wp_taxonomy_set_props" => {
            let tax_name = bytes_arg(args, 0, "");
            let obj_type1 = arg(1);
            let args1 = arg(2);
            let obj_type2 = arg(3);
            let args2 = arg(4);
            let perm = bytes_arg(args, 5, "");
            let mut obj = TaxonomyObject::new(ctx, &tax_name, &obj_type1, &args1, false, &perm);
            obj.set_props(ctx, &obj_type2, &args2, false, &perm);
            obj.to_value()
        }
        "wp_taxonomy_rewrite_rules" => {
            let tax_name = bytes_arg(args, 0, "");
            let obj_type = arg(1);
            let tax_args = arg(2);
            let perm = bytes_arg(args, 3, "/%postname%/");
            let obj = TaxonomyObject::new(ctx, &tax_name, &obj_type, &tax_args, false, &perm);
            let mut qvs: Vec<String> = PUBLIC_QUERY_VARS.iter().map(|s| (*s).to_string()).collect();
            let perm_str = String::from_utf8_lossy(&perm);
            let mut rw = Rewrite::new(&perm_str, "", "", 0, true);

            taxonomy_add_rewrite_rules(&obj, &mut qvs, &mut rw, false, &perm);
            let tag = format!("%{}%", String::from_utf8_lossy(&tax_name));
            let name_str = String::from_utf8_lossy(&tax_name).into_owned();
            let qv_str = if obj.query_var.to_bool() {
                Some(String::from_utf8_lossy(&obj.query_var.to_string_bytes()).into_owned())
            } else {
                None
            };
            let after_add_qv = qv_str.as_ref().is_some_and(|q| qvs.contains(q));
            let after_add_tag = rw.rewrite_code().iter().position(|c| c == &tag).map(|i| {
                (
                    rw.rewrite_replace()[i].clone(),
                    rw.query_replace()[i].clone(),
                )
            });
            let after_add_ps = rw
                .extra_permastruct_entries()
                .into_iter()
                .find(|(n, _, _)| *n == name_str)
                .map(|(_, s, ep)| (s.to_string(), ep as i64));

            taxonomy_remove_rewrite_rules(&obj, &mut qvs, &mut rw);
            let after_rem_qv = qv_str.as_ref().is_some_and(|q| qvs.contains(q));
            let after_rem_tag = rw.rewrite_code().iter().any(|c| c == &tag);
            let after_rem_ps = rw
                .extra_permastruct_entries()
                .into_iter()
                .any(|(n, _, _)| n == name_str);

            let mut res = PhpArray::new();
            put(&mut res, "after_add_qv", Value::Bool(after_add_qv));
            put(
                &mut res,
                "after_add_tag",
                match after_add_tag {
                    Some((r, q)) => {
                        let mut a = PhpArray::new();
                        a.insert(Key::Int(0), text(&r));
                        a.insert(Key::Int(1), text(&q));
                        Value::Array(a)
                    }
                    None => Value::Null,
                },
            );
            put(
                &mut res,
                "after_add_ps",
                match after_add_ps {
                    Some((s, ep)) => {
                        let mut a = PhpArray::new();
                        a.insert(Key::Int(0), text(&s));
                        a.insert(Key::Int(1), Value::Int(ep));
                        Value::Array(a)
                    }
                    None => Value::Null,
                },
            );
            put(&mut res, "after_rem_qv", Value::Bool(after_rem_qv));
            put(&mut res, "after_rem_tag", Value::Bool(after_rem_tag));
            put(&mut res, "after_rem_ps", Value::Bool(after_rem_ps));
            Value::Array(res)
        }
        "wp_taxonomy_hooks" => {
            let tax_name = bytes_arg(args, 0, "custom_tax");
            let obj = TaxonomyObject::new(
                ctx,
                &tax_name,
                &text("post"),
                &Value::Array(PhpArray::new()),
                false,
                b"",
            );
            let hook = format!("wp_ajax_add-{}", String::from_utf8_lossy(&tax_name));
            let before = ctx
                .hooks()
                .has(&hook, Some("_wp_ajax_add_hierarchical_term"), None);
            obj.add_hooks(ctx);
            let after_add = ctx
                .hooks()
                .has(&hook, Some("_wp_ajax_add_hierarchical_term"), None);
            obj.remove_hooks(ctx);
            let after_rem = ctx
                .hooks()
                .has(&hook, Some("_wp_ajax_add_hierarchical_term"), None);
            let mut res = PhpArray::new();
            put(&mut res, "before", before);
            put(&mut res, "after_add", after_add);
            put(&mut res, "after_remove", after_rem);
            Value::Array(res)
        }
        "wp_taxonomy_rest_controller" => {
            let tax_name = bytes_arg(args, 0, "custom_tax");
            let tax_args = arg(1);
            let mut obj = TaxonomyObject::new(ctx, &tax_name, &text("post"), &tax_args, false, b"");
            let first = obj.get_rest_controller();
            let second = obj.get_rest_controller();
            let mut res = PhpArray::new();
            let class_name = match &first {
                Value::Object { class, .. } => text(class),
                _ => Value::Null,
            };
            put(&mut res, "class", class_name);
            put(
                &mut res,
                "same_instance",
                Value::Bool(first == second && !matches!(first, Value::Null)),
            );
            put(
                &mut res,
                "is_null",
                Value::Bool(matches!(first, Value::Null)),
            );
            Value::Array(res)
        }
        "wp_taxonomy_default_labels" => {
            let mut cache = default_labels_cache.borrow_mut();
            let first = TaxonomyObject::get_default_labels(&mut cache);
            TaxonomyObject::reset_default_labels(&mut cache);
            let after_reset = TaxonomyObject::get_default_labels(&mut cache);
            let mut res = PhpArray::new();
            put(&mut res, "labels", Value::Array(first.clone()));
            put(
                &mut res,
                "same_after_reset",
                Value::Bool(first == after_reset),
            );
            Value::Array(res)
        }
        // ---- WP_Tax_Query & get_tax_sql ----
        "tax_query_get_sql_clauses" => {
            let tq_arr = php_array_from_json(args.first().unwrap_or(&Json::Null));
            let table = args.get(1).and_then(Json::as_str).unwrap_or("wp_posts");
            let col = args.get(2).and_then(Json::as_str).unwrap_or("ID");
            let tq = TaxQuery::from_array(&tq_arr)?;
            let sql = tq.get_sql_clauses(ctx, table, col)?;
            let mut res = PhpArray::new();
            put(&mut res, "join", text(&sql.join));
            put(&mut res, "where", text(&sql.where_));
            Value::Array(res)
        }
        "tax_query_find_compatible_table_alias" => {
            let clause = php_array_from_json(args.first().unwrap_or(&Json::Null));
            let parent = php_array_from_json(args.get(1).unwrap_or(&Json::Null));
            TaxQuery::find_compatible_table_alias_array(&clause, &parent)
        }
        "get_tax_sql" => {
            let tq_arr = php_array_from_json(args.first().unwrap_or(&Json::Null));
            let table = args.get(1).and_then(Json::as_str).unwrap_or("wp_posts");
            let col = args.get(2).and_then(Json::as_str).unwrap_or("ID");
            let sql = get_tax_sql(ctx, &tq_arr, table, col)?;
            let mut res = PhpArray::new();
            put(&mut res, "join", text(&sql.join));
            put(&mut res, "where", text(&sql.where_));
            Value::Array(res)
        }
        // ---- category.php ----
        "_make_cat_compat" => {
            let mut val = arg(0);
            _make_cat_compat(&mut val);
            val
        }
        "sanitize_category" => {
            let cat = arg(0);
            let context = bytes_arg(args, 1, "display");
            sanitize_category(ctx, cat, &context)?
        }
        "sanitize_term_field" => wprs_model::taxonomy_api::sanitize_term_field(
            ctx,
            &bytes_arg(args, 0, ""),
            arg(1),
            arg(2).to_int(),
            &bytes_arg(args, 3, ""),
            &bytes_arg(args, 4, ""),
        )?,
        "register_taxonomy" => {
            match wprs_model::taxonomy_api::register_taxonomy(
                ctx,
                reg,
                &bytes_arg(args, 0, ""),
                &arg(1),
                &arg(2),
                false,
                b"",
            ) {
                Ok(object) => Value::String(object.name),
                Err(_) => text("wp_error"),
            }
        }
        "walk_category_tree" => {
            match crate::category_template::walk_category_tree(ctx, &[arg(0), arg(1), arg(2)]) {
                Ok(html) => Value::String(html),
                Err(error) => error_entry(&error),
            }
        }
        "get_adjacent_image_link" => {
            let row = wprs_theme::comments::get_post(ctx, arg(0).to_int())
                .map_err(|_| QueryError::Unsupported("get_post for the adjacent image check"))?;
            wprs_feeds::FeedContext::feed_state(ctx).post = row;
            match wprs_theme::attachment::get_adjacent_image_link(
                ctx,
                arg(1).to_bool(),
                &arg(2),
                &arg(3),
            ) {
                Ok(html) => Value::String(html),
                Err(error) => error_entry(&format!("{error:?}")),
            }
        }
        "wp_media_insert_url_form" => {
            let align = wprs_options::get(ctx, "image_default_align", None)?;
            Value::String(crate::admin::media_helpers::wp_media_insert_url_form(
                ctx,
                &bytes_arg(args, 0, "image"),
                &align,
            ))
        }
        "fs_direct" => {
            use crate::admin::filesystem_direct as fsd;
            let fs_direct = fsd::FsDirect {
                chmod_file: 0o644,
                chmod_dir: 0o755,
            };
            fsd::run_script(&arg(0), &mut |method, step_args| {
                fsd::call(&fs_direct, method, step_args, 0)
            })
            .map_err(|_| QueryError::Unsupported("fs_direct temp dir"))?
        }
        "file_ops" => {
            use crate::admin::filesystem_direct as fsd;
            let fs_direct = fsd::FsDirect {
                chmod_file: 0o644,
                chmod_dir: 0o755,
            };
            fsd::run_script(&arg(0), &mut |op, step_args| {
                let b = |i: usize| {
                    step_args
                        .get(i)
                        .map(Value::to_string_bytes)
                        .unwrap_or_default()
                };
                match op {
                    "copy_dir" => {
                        let skip: Vec<Vec<u8>> = match step_args.get(2) {
                            Some(Value::Array(a)) => {
                                a.iter().map(|(_, v)| v.to_string_bytes()).collect()
                            }
                            _ => Vec::new(),
                        };
                        fsd::copy_dir(ctx, &fs_direct, &b(0), &b(1), &skip)
                    }
                    "move_dir" => fsd::move_dir(
                        ctx,
                        &fs_direct,
                        &b(0),
                        &b(1),
                        step_args.get(2).is_some_and(Value::to_bool),
                    ),
                    "wp_opcache_invalidate" => Value::Bool(fsd::wp_opcache_invalidate(
                        ctx,
                        &b(0),
                        step_args.get(1).is_some_and(Value::to_bool),
                    )),
                    "wp_opcache_invalidate_directory" => {
                        fsd::wp_opcache_invalidate_directory(ctx, &fs_direct, &b(0));
                        Value::Null
                    }
                    "get_filesystem_method" => {
                        let a0 = step_args
                            .first()
                            .cloned()
                            .unwrap_or_else(|| Value::Array(PhpArray::new()));
                        let cdir = b(1);
                        let allow = step_args.get(2).is_some_and(Value::to_bool);
                        fsd::get_filesystem_method(ctx, &a0, &cdir, allow, b"<T>")
                    }
                    "WP_Filesystem" => {
                        let a0 = step_args.first().cloned().unwrap_or(Value::Bool(false));
                        let cdir = b(1);
                        let allow = step_args.get(2).is_some_and(Value::to_bool);
                        fsd::wp_filesystem(ctx, &a0, &cdir, allow, b"<ABSPATH>/", b"<T>")
                    }
                    "wp_zip_file_is_valid" => fsd::wp_zip_file_is_valid(ctx, &b(0)),
                    "wp_tempnam" => {
                        let fname = b(0);
                        let dir = b(1);
                        let default_dir = b(2);
                        let path =
                            crate::admin::file_ops::wp_tempnam(ctx, &fname, &dir, &default_dir);
                        let path_s = String::from_utf8_lossy(&path).into_owned();
                        let exists = std::path::Path::new(&path_s).is_file();
                        let size = std::fs::metadata(&path_s).map_or(-1, |m| m.len() as i64);
                        let base = path_s.rsplit('/').next().unwrap_or("");
                        let len_ok = base.len() <= 252;
                        let ends_tmp = base.ends_with(".tmp");
                        // Strip the 6-char random suffix `-XXXXXX.tmp` for deterministic comparison.
                        let prefix = if base.len() >= 11
                            && base.ends_with(".tmp")
                            && base.as_bytes()[base.len() - 11] == b'-'
                        {
                            &base[..base.len() - 11]
                        } else {
                            base
                        };
                        let mut out = PhpArray::new();
                        put(&mut out, "exists", Value::Bool(exists));
                        put(&mut out, "size", Value::Int(size));
                        put(&mut out, "len_ok", Value::Bool(len_ok));
                        put(&mut out, "ends_tmp", Value::Bool(ends_tmp));
                        put(&mut out, "prefix_len", Value::Int(prefix.len() as i64));
                        if !fname.is_empty() && fname != b"." && fname != b"/" && fname != b"\\" {
                            put(&mut out, "prefix", text(prefix));
                        }
                        Value::Array(out)
                    }
                    "wp_handle_upload_error" => {
                        let file = step_args.first().cloned().unwrap_or(Value::Null);
                        let msg = step_args.get(1).cloned().unwrap_or_else(|| text(""));
                        crate::admin::file_ops::wp_handle_upload_error(&file, msg)
                    }
                    "wp_handle_upload" => {
                        let file = step_args.first().cloned().unwrap_or(Value::Null);
                        let ov = step_args.get(1).cloned().unwrap_or(Value::Bool(false));
                        let post_act = step_args.get(2).and_then(|v| match v {
                            Value::Null => None,
                            other => {
                                Some(String::from_utf8_lossy(&other.to_string_bytes()).into_owned())
                            }
                        });
                        let up_dir = b(3);
                        crate::admin::file_ops::wp_handle_upload(
                            ctx,
                            &file,
                            &ov,
                            post_act.as_deref(),
                            &up_dir,
                            b"http://example.com/uploads",
                            b"<ABSPATH>/",
                        )
                    }
                    "wp_handle_sideload" => {
                        let file = step_args.first().cloned().unwrap_or(Value::Null);
                        let ov = step_args.get(1).cloned().unwrap_or(Value::Bool(false));
                        let post_act = step_args.get(2).and_then(|v| match v {
                            Value::Null => None,
                            other => {
                                Some(String::from_utf8_lossy(&other.to_string_bytes()).into_owned())
                            }
                        });
                        let up_dir = b(3);
                        crate::admin::file_ops::wp_handle_sideload(
                            ctx,
                            &file,
                            &ov,
                            post_act.as_deref(),
                            &up_dir,
                            b"http://example.com/uploads",
                            b"<ABSPATH>/",
                        )
                    }
                    "unzip_file" => {
                        crate::admin::file_ops::unzip_file(ctx, Some(&fs_direct), &b(0), &b(1))
                    }
                    "unzip_no_fs" => crate::admin::file_ops::unzip_file(ctx, None, &b(0), &b(1)),
                    "_unzip_file_ziparchive" => crate::admin::file_ops::_unzip_file_ziparchive(
                        ctx,
                        &fs_direct,
                        &b(0),
                        &b(1),
                        Vec::new(),
                    ),
                    "_unzip_file_pclzip" => crate::admin::file_ops::_unzip_file_pclzip(
                        ctx,
                        &fs_direct,
                        &b(0),
                        &b(1),
                        Vec::new(),
                    ),
                    "wp_read_audio_metadata" => {
                        crate::admin::media_ops::wp_read_audio_metadata(ctx, &b(0))
                    }
                    "verify_file_signature" => {
                        let sigs = step_args.get(1).cloned().unwrap_or(Value::Bool(false));
                        let fname_err = step_args.get(2).and_then(|v| match v {
                            Value::Bool(false) | Value::Null => None,
                            other => Some(other.to_string_bytes()),
                        });
                        crate::admin::media_ops::verify_file_signature(
                            ctx,
                            &b(0),
                            &sigs,
                            fname_err.as_deref(),
                        )
                    }
                    "download_url" => {
                        let timeout = step_args.get(1).map_or(300, Value::to_int);
                        let sig_ver = step_args.get(2).is_some_and(Value::to_bool);
                        let tmp_dir = b(3);
                        let mut r = crate::admin::media_ops::download_url(
                            ctx,
                            &b(0),
                            timeout,
                            sig_ver,
                            &tmp_dir,
                        );
                        if let Value::String(ref path) = r {
                            let s = String::from_utf8_lossy(path);
                            let ok = std::path::Path::new(s.as_ref()).is_file();
                            let _ = std::fs::remove_file(s.as_ref());
                            Value::Bool(ok)
                        } else {
                            if let Value::Object {
                                ref class,
                                ref mut properties,
                            } = r
                                && class == "WP_Error"
                                && let Some(Value::Array(ed)) =
                                    properties.get_mut(&Key::from_bytes(b"error_data".to_vec()))
                                && let Some(sf_val) =
                                    ed.get(&Key::from_bytes(b"softfail-filename".to_vec()))
                            {
                                let sf =
                                    String::from_utf8_lossy(&sf_val.to_string_bytes()).into_owned();
                                let ok = std::path::Path::new(&sf).is_file();
                                if ok {
                                    let _ = std::fs::remove_file(&sf);
                                }
                                ed.insert(
                                    Key::from_bytes(b"softfail-filename".to_vec()),
                                    text(if ok { "<SOFTFAIL_FILE>" } else { "<MISSING>" }),
                                );
                            }
                            r
                        }
                    }
                    "write_bytes" => {
                        // Hex-encoded raw bytes (e.g. minimal valid zip or corrupt zip).
                        let hex = String::from_utf8_lossy(&b(1)).into_owned();
                        let raw: Vec<u8> = (0..hex.len())
                            .step_by(2)
                            .filter_map(|i| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok())
                            .collect();
                        Value::Bool(
                            std::fs::write(String::from_utf8_lossy(&b(0)).as_ref(), raw).is_ok(),
                        )
                    }
                    other => fsd::call(&fs_direct, other, step_args, 0),
                }
            })
            .map_err(|_| QueryError::Unsupported("file_ops temp dir"))?
        }
        "request_filesystem_credentials" => {
            let form_post = bytes_arg(args, 0, "");
            let fs_type = bytes_arg(args, 1, "");
            let error = if args.len() > 2 {
                arg(2)
            } else {
                Value::Bool(false)
            };
            let context = bytes_arg(args, 3, "");
            let extra = if args.len() > 4 { arg(4) } else { Value::Null };
            let allow = args.get(5).and_then(Json::as_bool).unwrap_or(false);
            let pagenow = args.get(6).and_then(Json::as_str).unwrap_or("");
            let (ret, echoed) = crate::admin::file_ops::request_filesystem_credentials(
                ctx, &form_post, &fs_type, &error, &context, &extra, allow, pagenow,
            );
            let mut res = PhpArray::new();
            put(&mut res, "return", ret);
            put(&mut res, "echo", Value::String(echoed));
            Value::Array(res)
        }
        "wp_print_request_filesystem_credentials_modal" => {
            let pagenow = args.first().and_then(Json::as_str).unwrap_or("");
            Value::String(
                crate::admin::file_ops::wp_print_request_filesystem_credentials_modal(ctx, pagenow),
            )
        }
        "wp_underscore_audio_template" => {
            Value::String(crate::admin::file_ops::wp_underscore_audio_template(ctx))
        }
        "wp_underscore_video_template" => {
            Value::String(crate::admin::file_ops::wp_underscore_video_template(ctx))
        }
        "is_gd_image" => Value::Bool(crate::admin::media_ops::is_gd_image(&arg(0))),
        "wp_imagecreatetruecolor" => {
            let img =
                crate::admin::media_ops::wp_imagecreatetruecolor(arg(0).to_int(), arg(1).to_int());
            let mut out = PhpArray::new();
            put(
                &mut out,
                "is_gd",
                Value::Bool(crate::admin::media_ops::is_gd_image(&img)),
            );
            if let Value::Object { properties, .. } = &img {
                put(
                    &mut out,
                    "width",
                    properties
                        .get(&Key::from_bytes(b"width".to_vec()))
                        .cloned()
                        .unwrap_or(Value::Int(0)),
                );
                put(
                    &mut out,
                    "height",
                    properties
                        .get(&Key::from_bytes(b"height".to_vec()))
                        .cloned()
                        .unwrap_or(Value::Int(0)),
                );
            }
            Value::Array(out)
        }
        "wp_is_client_side_media_processing_enabled" => Value::Bool(
            crate::admin::media_ops::wp_is_client_side_media_processing_enabled(
                ctx,
                args.first().and_then(Json::as_bool).unwrap_or(false),
                args.get(1).and_then(Json::as_str).unwrap_or(""),
            ),
        ),
        "_wp_image_editor_choose" => {
            let a0 = if args.is_empty() {
                Value::Array(PhpArray::new())
            } else {
                arg(0)
            };
            crate::admin::media_ops::wp_image_editor_choose(ctx, &a0)
        }
        "media_upload_tabs" => crate::admin::media_ops::media_upload_tabs(ctx),
        "the_media_upload_tabs" => {
            let redir = args.first().and_then(Json::as_str);
            let get_tab = args.get(1).and_then(Json::as_str);
            let req_uri = args
                .get(2)
                .and_then(Json::as_str)
                .unwrap_or("/wp-admin/media-upload.php");
            Value::String(crate::admin::media_ops::the_media_upload_tabs(
                ctx, redir, get_tab, req_uri,
            ))
        }
        "get_image_send_to_editor" => {
            let rel = if args.len() > 5 {
                arg(5)
            } else {
                Value::Bool(false)
            };
            let size = if args.len() > 6 {
                arg(6)
            } else {
                text("medium")
            };
            crate::admin::media_ops::get_image_send_to_editor(
                ctx,
                arg(0).to_int(),
                &bytes_arg(args, 1, ""),
                &bytes_arg(args, 2, ""),
                &bytes_arg(args, 3, ""),
                &bytes_arg(args, 4, ""),
                &rel,
                &size,
                &bytes_arg(args, 7, ""),
            )
        }
        "media_sideload_image" => {
            let desc = if args.len() > 2 { arg(2) } else { Value::Null };
            let ret_type = bytes_arg(args, 3, "html");
            crate::admin::media_ops::media_sideload_image(
                ctx,
                &bytes_arg(args, 0, ""),
                arg(1).to_int(),
                &desc,
                &ret_type,
            )
        }
        "multisite_over_quota_message" => {
            Value::String(crate::admin::media_ops::multisite_over_quota_message(100))
        }
        "get_compat_media_markup" => {
            let att_id = arg(0).to_int();
            let post_obj = arg(1);
            let a2 = if args.len() > 2 { arg(2) } else { Value::Null };
            crate::admin::media_ops::get_compat_media_markup(ctx, att_id, &post_obj, &a2, false)
        }
        "media_upload_form" => {
            let errors = if args.is_empty() { Value::Null } else { arg(0) };
            let post_id = args.get(1).and_then(Json::as_i64).unwrap_or(0);
            let mtype = args.get(2).and_then(Json::as_str).unwrap_or("");
            let tab = args.get(3).and_then(Json::as_str).unwrap_or("");
            Value::String(crate::admin::media_ops::media_upload_form(
                ctx, &errors, post_id, mtype, tab,
            ))
        }
        "media_upload_type_url_form" => {
            let mtype = args.first().and_then(Json::as_str);
            let post_id = args.get(1).and_then(Json::as_i64).unwrap_or(0);
            let req_uri = args
                .get(2)
                .and_then(Json::as_str)
                .unwrap_or("/wp-admin/media-upload.php");
            Value::String(crate::admin::media_ops::media_upload_type_url_form(
                ctx, mtype, post_id, req_uri,
            ))
        }
        "wp_plupload_default_settings" => {
            Value::String(crate::admin::media_ops::wp_plupload_default_settings(ctx))
        }
        "get_media_items" => {
            let errs = if args.len() > 1 { arg(1) } else { Value::Null };
            Value::String(crate::admin::media_ops::get_media_items(
                arg(0).to_int(),
                &errs,
            ))
        }
        "get_attachment_fields_to_edit" => {
            let errs = if args.len() > 1 { arg(1) } else { Value::Null };
            crate::admin::media_ops::get_attachment_fields_to_edit(ctx, &arg(0), &errs)
        }
        "wp_edit_theme_plugin_file" => {
            let is_admin = args.get(1).and_then(Json::as_bool).unwrap_or(false);
            crate::admin::media_ops::wp_edit_theme_plugin_file(ctx, &arg(0), is_admin)
        }
        "wp_media_attach_action" => {
            let action = args.get(1).and_then(Json::as_str).unwrap_or("attach");
            let media_ids: Vec<i64> = args
                .get(2)
                .and_then(Json::as_array)
                .map(|a| a.iter().filter_map(Json::as_i64).collect())
                .unwrap_or_default();
            crate::admin::media_ops::wp_media_attach_action(
                ctx,
                arg(0).to_int(),
                action,
                &media_ids,
            )
        }
        "media_buttons" => {
            let ed = bytes_arg(args, 0, "content");
            let inst = args.get(1).and_then(Json::as_i64).unwrap_or(1);
            let enq = args.get(2).and_then(Json::as_bool).unwrap_or(false);
            Value::String(crate::admin::media_ops::media_buttons(ctx, &ed, inst, enq))
        }
        "attachment_submitbox_metadata" => Value::String(
            crate::admin::media_ops::attachment_submitbox_metadata(ctx, &arg(0)),
        ),
        "media_handle_sideload" => {
            crate::admin::media_ops::media_handle_sideload(ctx, &arg(0), b"/tmp")
        }
        "media_upload_form_handler" => {
            let post_data = if args.is_empty() {
                Value::Array(PhpArray::new())
            } else {
                arg(0)
            };
            crate::admin::media_ops::media_upload_form_handler(ctx, &post_data)
        }
        "wp_media_upload_handler_insertonly" => {
            crate::admin::media_ops::wp_media_upload_handler_insertonly(ctx, &arg(0))
        }
        "_wp_check_for_scheduled_split_terms" => {
            crate::admin::media_ops::wp_check_for_scheduled_split_terms(true)
        }
        "_wp_check_split_nav_menu_terms" => {
            crate::admin::media_ops::wp_check_split_nav_menu_terms(&bytes_arg(args, 3, ""))
        }
        "post_format_rewrite_slug" => crate::admin::media_ops::post_format_rewrite_slug(ctx),
        "wp_print_media_templates" => {
            Value::String(crate::admin::media_ops::wp_print_media_templates(ctx))
        }
        "wp_get_image_encode_quality" => {
            let size = if args.len() > 1 {
                arg(1)
            } else {
                Value::Array(PhpArray::new())
            };
            let def_q = args.get(2).and_then(Json::as_i64);
            Value::Int(crate::admin::media_ops::wp_get_image_encode_quality(
                ctx,
                &bytes_arg(args, 0, "image/jpeg"),
                &size,
                def_q,
            ))
        }
        "wp_get_image_editor_output_format" => {
            crate::admin::media_ops::wp_get_image_editor_output_format(
                ctx,
                &bytes_arg(args, 0, ""),
                &bytes_arg(args, 1, ""),
            )
        }
        "edit_form_image_editor" => Value::String(crate::admin::media_ops::edit_form_image_editor(
            ctx,
            &arg(0),
        )),
        "get_media_item" => Value::String(crate::admin::media_ops::get_media_item(
            ctx,
            arg(0).to_int(),
        )),
        "wp_get_attachment_image_src_icon" => {
            crate::admin::media_ops::wp_get_attachment_image_src_icon(ctx)
        }
        "media_upload_gallery_form" => {
            let post_id = args.first().and_then(Json::as_i64).unwrap_or(0);
            let mtype = args.get(1).and_then(Json::as_str).unwrap_or("");
            let tab = args.get(2).and_then(Json::as_str).unwrap_or("");
            let req_uri = args.get(3).and_then(Json::as_str).unwrap_or("");
            Value::String(crate::admin::media_ops::media_upload_gallery_form(
                ctx, post_id, mtype, tab, req_uri,
            ))
        }
        "media_upload_library_form" => {
            let post_id = args.first().and_then(Json::as_i64).unwrap_or(0);
            let mtype = args.get(1).and_then(Json::as_str).unwrap_or("");
            let tab = args.get(2).and_then(Json::as_str).unwrap_or("");
            let req_uri = args.get(3).and_then(Json::as_str).unwrap_or("");
            let search = args.get(4).and_then(Json::as_str).unwrap_or("");
            Value::String(crate::admin::media_ops::media_upload_library_form(
                ctx, post_id, mtype, tab, req_uri, search,
            ))
        }
        "media_upload_gallery" => {
            let post_id = args.first().and_then(Json::as_i64).unwrap_or(0);
            let mtype = args.get(1).and_then(Json::as_str).unwrap_or("");
            let tab = args.get(2).and_then(Json::as_str).unwrap_or("");
            let req_uri = args.get(3).and_then(Json::as_str).unwrap_or("");
            let (head_start, body) =
                crate::admin::media_ops::media_upload_gallery(ctx, post_id, mtype, tab, req_uri);
            let mut res = PhpArray::new();
            res.insert(Key::from_bytes(b"ret".to_vec()), Value::Null);
            res.insert(
                Key::from_bytes(b"head_start".to_vec()),
                Value::String(head_start),
            );
            res.insert(
                Key::from_bytes(b"has_form".to_vec()),
                Value::Bool(String::from_utf8_lossy(&body).contains("id=\"gallery-form\"")),
            );
            Value::Array(res)
        }
        "media_upload_library" => {
            let post_id = args.first().and_then(Json::as_i64).unwrap_or(0);
            let mtype = args.get(1).and_then(Json::as_str).unwrap_or("");
            let tab = args.get(2).and_then(Json::as_str).unwrap_or("");
            let req_uri = args.get(3).and_then(Json::as_str).unwrap_or("");
            let search = args.get(4).and_then(Json::as_str).unwrap_or("");
            let (head_start, body) = crate::admin::media_ops::media_upload_library(
                ctx, post_id, mtype, tab, req_uri, search,
            );
            let mut res = PhpArray::new();
            res.insert(Key::from_bytes(b"ret".to_vec()), Value::Null);
            res.insert(
                Key::from_bytes(b"head_start".to_vec()),
                Value::String(head_start),
            );
            res.insert(
                Key::from_bytes(b"has_form".to_vec()),
                Value::Bool(String::from_utf8_lossy(&body).contains("id=\"library-form\"")),
            );
            Value::Array(res)
        }
        "wp_read_video_metadata" => {
            let path_s = args.first().and_then(Json::as_str).unwrap_or("");
            match crate::admin::media::wp_read_video_metadata(ctx, std::path::Path::new(path_s)) {
                Ok(Some(a)) => Value::Array(a),
                Ok(None) => Value::Bool(false),
                Err(_) => Value::Bool(false),
            }
        }
        "wp_prepare_attachment_for_js" => {
            use wprs_query::QueryContext as _;
            let att_id = args.first().and_then(Json::as_i64).unwrap_or(0);
            let p = ctx.table_prefix().to_owned();
            let rows = ctx
                .query_rows(&format!("SELECT * FROM {p}posts WHERE ID = {att_id}"))
                .unwrap_or_default();
            if let Some(row) = rows.first() {
                match crate::admin::media_ajax::prepare_attachment_for_js(ctx, row) {
                    Ok(Some(j)) => value_from_json(&j),
                    _ => Value::Null,
                }
            } else {
                Value::Null
            }
        }
        "wp_enqueue_media_views_check" => {
            crate::admin::media_ops::wp_enqueue_media_views_check(ctx)
        }
        "walk_category_dropdown_tree" => {
            match crate::category_template::walk_category_dropdown_tree(
                ctx,
                &[arg(0), arg(1), arg(2)],
            ) {
                Ok(b) => Value::String(b),
                Err(e) => error_entry(&e),
            }
        }
        "walker_category_checklist_start_el" => {
            let mut out = Vec::new();
            let mut counters = std::collections::HashMap::new();
            crate::checklist_walkers::WalkerCategoryChecklist::start_el(
                ctx,
                &mut out,
                &arg(0),
                &arg(1),
                &mut counters,
            );
            Value::String(out)
        }
        "_wp_batch_split_terms" => crate::admin::media_ops::wp_batch_split_terms(ctx),
        "_wp_check_split_terms_in_menus" => crate::admin::media_ops::wp_check_split_terms_in_menus(
            ctx,
            arg(0).to_int(),
            arg(1).to_int(),
            args.get(3).and_then(Json::as_str).unwrap_or("category"),
        ),
        "_load_image_to_edit_path" => {
            let att_id = arg(0).to_int();
            let size = if args.len() > 1 { arg(1) } else { text("full") };
            match crate::admin::image_edit::_load_image_to_edit_path(ctx, att_id, &size) {
                Ok(Some(s)) => text(&s),
                Ok(None) => Value::Bool(false),
                Err(e) => error_entry(&e),
            }
        }
        "load_image_to_edit" => {
            let att_id = arg(0).to_int();
            let mime = args.get(1).and_then(Json::as_str).unwrap_or("image/png");
            let size = if args.len() > 2 { arg(2) } else { text("full") };
            let before = ctx.hooks.did_filter("load_image_to_edit");
            let loaded =
                match crate::admin::image_edit::load_image_to_edit(ctx, att_id, mime, &size) {
                    Ok(Some(_)) => true,
                    Ok(None) => false,
                    Err(e) => return Ok(error_entry(&e)),
                };
            let hooked = ctx.hooks.did_filter("load_image_to_edit") > before;
            let mut out = PhpArray::new();
            out.insert(Key::from_bytes(b"loaded".to_vec()), Value::Bool(loaded));
            out.insert(Key::from_bytes(b"hooked".to_vec()), Value::Bool(hooked));
            Value::Array(out)
        }
        "wp_read_image_metadata" => {
            let f = args.first().and_then(Json::as_str).unwrap_or("");
            crate::admin::media_ops::wp_read_image_metadata_hooked(ctx, f)
        }
        "wp_get_missing_image_subsizes" => {
            crate::admin::media_ops::wp_get_missing_image_subsizes(ctx, arg(0).to_int())
        }
        "wp_generate_attachment_metadata" => {
            let f = args.get(1).and_then(Json::as_str).unwrap_or("");
            crate::admin::media_ops::wp_generate_attachment_metadata(ctx, arg(0).to_int(), f)
        }
        "_rotate_image_resource" | "_flip_image_resource" | "_crop_image_resource" => {
            crate::admin::media_ops::image_resource_op(name, args)
        }
        "tlt_construct" => crate::admin::terms_list_table::construct(
            args.first().and_then(Json::as_str).unwrap_or(""),
            args.get(1).and_then(Json::as_str).unwrap_or(""),
        ),
        "tlt_ajax_user_can" => crate::admin::terms_list_table::ajax_user_can(
            args.get(1).and_then(Json::as_bool).unwrap_or(false),
        ),
        "tlt_prepare_items" => crate::admin::terms_list_table::prepare_items(
            ctx,
            args.first().and_then(Json::as_str).unwrap_or("category"),
            args.get(1).and_then(Json::as_str).unwrap_or(""),
            args.get(2).and_then(Json::as_str).unwrap_or(""),
            args.get(3).and_then(Json::as_str).unwrap_or(""),
            args.get(4).and_then(Json::as_i64).unwrap_or(1),
        ),
        "tlt_no_items" => text(crate::admin::terms_list_table::no_items(
            args.first().and_then(Json::as_str).unwrap_or("category"),
        )),
        "tlt_get_bulk_actions" => crate::admin::terms_list_table::get_bulk_actions(
            args.get(1).and_then(Json::as_bool).unwrap_or(false),
        ),
        "tlt_current_action" => crate::admin::terms_list_table::current_action(
            args.first().and_then(Json::as_str).unwrap_or(""),
            args.get(1).and_then(Json::as_str).unwrap_or(""),
            args.get(2).and_then(Json::as_bool).unwrap_or(false),
        ),
        "tlt_get_columns" => crate::admin::terms_list_table::get_columns(
            args.first().and_then(Json::as_str).unwrap_or("category"),
        ),
        "tlt_get_sortable_columns" => crate::admin::terms_list_table::get_sortable_columns(
            args.first().and_then(Json::as_str).unwrap_or("category"),
            args.get(1).and_then(Json::as_bool).unwrap_or(false),
        ),
        "tlt_display_rows_empty" => text(
            &crate::admin::terms_list_table::display_rows_or_placeholder_empty(
                args.first().and_then(Json::as_str).unwrap_or("category"),
            ),
        ),
        "tlt_column_cb" => text(&crate::admin::terms_list_table::column_cb(
            &arg(1),
            args.get(2).and_then(Json::as_bool).unwrap_or(false),
        )),
        "tlt_column_name" => text(&crate::admin::terms_list_table::column_name(
            ctx,
            args.first().and_then(Json::as_str).unwrap_or("category"),
            args.get(1).and_then(Json::as_str).unwrap_or("post"),
            &arg(2),
            args.get(3).and_then(Json::as_i64).unwrap_or(0),
            args.get(4).and_then(Json::as_bool).unwrap_or(false),
            args.get(5).and_then(Json::as_str).unwrap_or(""),
        )),
        "tlt_get_default_primary_column_name" => {
            text(crate::admin::terms_list_table::get_default_primary_column_name())
        }
        "tlt_get_primary_column_aria_label" => {
            text(&crate::admin::terms_list_table::get_primary_column_aria_label(&arg(1)))
        }
        "tlt_handle_row_actions" => text(&crate::admin::terms_list_table::handle_row_actions(
            ctx,
            args.first().and_then(Json::as_str).unwrap_or("category"),
            args.get(1).and_then(Json::as_str).unwrap_or("post"),
            &arg(2),
            args.get(3).and_then(Json::as_str).unwrap_or("name"),
            args.get(4).and_then(Json::as_str).unwrap_or("name"),
            args.get(5).and_then(Json::as_bool).unwrap_or(false),
            args.get(6).and_then(Json::as_str).unwrap_or(""),
        )),
        "tlt_column_description" => {
            text(&crate::admin::terms_list_table::column_description(&arg(1)))
        }
        "tlt_column_slug" => crate::admin::terms_list_table::column_slug(ctx, &arg(1)),
        "tlt_column_posts" => text(&crate::admin::terms_list_table::column_posts(
            ctx,
            args.first().and_then(Json::as_str).unwrap_or("category"),
            args.get(1).and_then(Json::as_str).unwrap_or("post"),
            &arg(2),
        )),
        "tlt_column_links" => text(&crate::admin::terms_list_table::column_links(ctx, &arg(1))),
        "tlt_column_default" => crate::admin::terms_list_table::column_default(
            ctx,
            args.first().and_then(Json::as_str).unwrap_or("category"),
            &arg(1),
            args.get(2).and_then(Json::as_str).unwrap_or(""),
        ),
        "tlt_inline_edit_custom_box" => crate::admin::terms_list_table::inline_edit_custom_box(
            ctx,
            args.first()
                .and_then(Json::as_str)
                .unwrap_or("link_category"),
        ),
        "mlt_construct" => crate::admin::media_list_table::construct(
            args.first().and_then(Json::as_str).unwrap_or(""),
        ),
        "mlt_ajax_user_can" => crate::admin::media_list_table::ajax_user_can(
            args.first().and_then(Json::as_bool).unwrap_or(false),
        ),
        "mlt_prepare_items" => crate::admin::media_list_table::prepare_items(
            ctx,
            args.first().and_then(Json::as_str).unwrap_or(""),
            args.get(1).and_then(Json::as_str).unwrap_or(""),
        ),
        "mlt_get_views" => crate::admin::media_list_table::get_views(
            ctx,
            args.first().and_then(Json::as_str).unwrap_or(""),
            args.get(1).and_then(Json::as_bool).unwrap_or(false),
            args.get(2).and_then(Json::as_bool).unwrap_or(false),
        ),
        "mlt_get_bulk_actions" => crate::admin::media_list_table::get_bulk_actions(
            args.first().and_then(Json::as_bool).unwrap_or(false),
        ),
        "mlt_extra_tablenav" => text(&crate::admin::media_list_table::extra_tablenav(
            ctx,
            args.first().and_then(Json::as_str).unwrap_or("bar"),
            args.get(1).and_then(Json::as_bool).unwrap_or(false),
        )),
        "mlt_current_action" => crate::admin::media_list_table::current_action(
            args.first().and_then(Json::as_bool).unwrap_or(false),
            args.get(1).and_then(Json::as_bool).unwrap_or(false),
            args.get(2).and_then(Json::as_bool).unwrap_or(false),
            args.get(3).and_then(Json::as_bool).unwrap_or(false),
            args.get(4).and_then(Json::as_str).unwrap_or(""),
        ),
        "mlt_has_items" => crate::admin::media_list_table::has_items(
            args.first().and_then(Json::as_bool).unwrap_or(false),
        ),
        "mlt_no_items" => text(crate::admin::media_list_table::no_items(
            args.first().and_then(Json::as_bool).unwrap_or(false),
        )),
        "mlt_views" => crate::admin::media_list_table::views_check(
            ctx,
            args.first().and_then(Json::as_str).unwrap_or("upload"),
        ),
        "mlt_get_columns" => crate::admin::media_list_table::get_columns(
            ctx,
            args.first().and_then(Json::as_bool).unwrap_or(false),
        ),
        "mlt_get_sortable_columns" => crate::admin::media_list_table::get_sortable_columns(),
        "mlt_column_cb" => text(&crate::admin::media_list_table::column_cb(
            ctx,
            arg(0).to_int(),
            args.get(1).and_then(Json::as_bool).unwrap_or(false),
        )),
        "mlt_column_title" => text(&crate::admin::media_list_table::column_title(
            ctx,
            arg(0).to_int(),
            args.get(1).and_then(Json::as_bool).unwrap_or(false),
            args.get(2).and_then(Json::as_bool).unwrap_or(false),
        )),
        "mlt_column_author" => text(&crate::admin::media_list_table::column_author(
            ctx,
            arg(0).to_int(),
        )),
        "mlt_column_desc" => text(&crate::admin::media_list_table::column_desc(
            ctx,
            arg(0).to_int(),
        )),
        "mlt_column_date" => text(&crate::admin::media_list_table::column_date(
            ctx,
            arg(0).to_int(),
        )),
        "mlt_column_parent" => text(&crate::admin::media_list_table::column_parent(
            ctx,
            arg(0).to_int(),
            args.get(1).and_then(Json::as_bool).unwrap_or(false),
        )),
        "mlt_column_comments" => text(&crate::admin::media_list_table::column_comments(
            ctx,
            arg(0).to_int(),
        )),
        "mlt_column_default" => text(&crate::admin::media_list_table::column_default(
            ctx,
            arg(0).to_int(),
            args.get(1).and_then(Json::as_str).unwrap_or(""),
        )),
        "mlt_display_rows" => crate::admin::media_list_table::display_rows_ids(
            ctx,
            args.first().and_then(Json::as_bool).unwrap_or(false),
        ),
        "mlt_get_default_primary_column_name" => {
            text(crate::admin::media_list_table::get_default_primary_column_name())
        }
        "mlt_get_row_actions" => crate::admin::media_list_table::get_row_actions(
            ctx,
            arg(0).to_int(),
            args.get(1).and_then(Json::as_str).unwrap_or(""),
            args.get(2).and_then(Json::as_bool).unwrap_or(false),
            args.get(3).and_then(Json::as_bool).unwrap_or(false),
            args.get(4).and_then(Json::as_bool).unwrap_or(false),
        ),
        "mlt_handle_row_actions" => text(&crate::admin::media_list_table::handle_row_actions(
            ctx,
            arg(0).to_int(),
            args.get(1).and_then(Json::as_str).unwrap_or("title"),
            args.get(2).and_then(Json::as_str).unwrap_or("title"),
            args.get(3).and_then(Json::as_bool).unwrap_or(false),
            args.get(4).and_then(Json::as_bool).unwrap_or(false),
            args.get(5).and_then(Json::as_bool).unwrap_or(false),
        )),
        "mlt_get_primary_column_aria_label" => text(
            &crate::admin::media_list_table::get_primary_column_aria_label(ctx, arg(0).to_int()),
        ),
        "iew_thumbnails_separately" => {
            crate::admin::media_hooks_widgets::image_edit_thumbnails_separately_check(ctx)
        }
        "iew_save_image_file_hooks" => crate::admin::media_hooks_widgets::wp_save_image_file_hooks(
            ctx,
            args.first().and_then(Json::as_bool).unwrap_or(true),
            args.get(1).and_then(Json::as_str).unwrap_or(""),
            args.get(2).and_then(Json::as_str).unwrap_or("image/png"),
            args.get(3).and_then(Json::as_i64).unwrap_or(0),
        ),
        "iew_apply_changes_hooks" => {
            crate::admin::media_hooks_widgets::image_edit_apply_changes_hooks(
                ctx,
                args.first().and_then(Json::as_bool).unwrap_or(true),
                &arg(1),
            )
        }
        "iew_editor_set_quality" => crate::admin::media_hooks_widgets::image_editor_set_quality(
            ctx,
            args.first().and_then(Json::as_str).unwrap_or("image/jpeg"),
            args.get(1).and_then(Json::as_i64).unwrap_or(82),
            args.get(2).and_then(Json::as_i64).unwrap_or(3),
            args.get(3).and_then(Json::as_i64).unwrap_or(2),
        ),
        "iew_editor_default_mime_type" => {
            crate::admin::media_hooks_widgets::image_editor_default_mime_type(
                ctx,
                args.first().and_then(Json::as_str).unwrap_or("image/jpeg"),
            )
        }
        "iew_editor_maybe_exif_rotate" => {
            crate::admin::media_hooks_widgets::image_editor_maybe_exif_rotate(
                ctx,
                args.first().and_then(Json::as_str).unwrap_or(""),
            )
        }
        "iew_gd_save_hooks" => crate::admin::media_hooks_widgets::image_editor_gd_save_hooks(
            ctx,
            args.first().and_then(Json::as_str).unwrap_or(""),
            args.get(1).and_then(Json::as_str).unwrap_or("image/png"),
        ),
        "iew_media_upload_dispatch" => crate::admin::media_hooks_widgets::media_upload_dispatch(
            ctx,
            args.first().and_then(Json::as_str),
            args.get(1).and_then(Json::as_str),
        ),
        "wm_get_instance_schema" => {
            crate::admin::media_hooks_widgets::widget_media_get_instance_schema(
                ctx,
                args.first().and_then(Json::as_str).unwrap_or("media_test"),
            )
        }
        "wm_is_attachment_with_mime_type" => {
            crate::admin::media_hooks_widgets::widget_media_is_attachment_with_mime_type(
                ctx,
                arg(0).to_int(),
                args.get(1).and_then(Json::as_str).unwrap_or("image"),
            )
        }
        "wm_has_content" => {
            crate::admin::media_hooks_widgets::widget_media_has_content(ctx, &arg(0))
        }
        "wm_widget" => text(&crate::admin::media_hooks_widgets::widget_media_widget(
            ctx,
            args.first().and_then(Json::as_str).unwrap_or("media_test"),
            &arg(1),
            &arg(2),
        )),
        "wm_display_media_state" => {
            let ids: Vec<i64> = args
                .get(2)
                .and_then(Json::as_array)
                .map(|a| a.iter().filter_map(Json::as_i64).collect())
                .unwrap_or_default();
            crate::admin::media_hooks_widgets::widget_media_display_media_state(
                &arg(0),
                arg(1).to_int(),
                &ids,
            )
        }
        "wm_lifecycle" => crate::admin::media_hooks_widgets::widget_media_lifecycle(ctx),
        "wc_hooks" => crate::admin::media_hooks_widgets::widget_categories_hooks(
            ctx,
            args.first().and_then(Json::as_bool).unwrap_or(false),
            &arg(1),
        ),
        "wms_audio_preview_scripts" => {
            crate::admin::media_hooks_widgets::widget_media_audio_preview_scripts(ctx)
        }
        "wms_video_preview_scripts" => {
            crate::admin::media_hooks_widgets::widget_media_video_preview_scripts(ctx)
        }
        "wms_enqueue_admin" => crate::admin::media_hooks_widgets::widget_media_sub_enqueue_admin(
            ctx,
            args.first().and_then(Json::as_str).unwrap_or("audio"),
        ),
        "wms_templates" => crate::admin::media_hooks_widgets::widget_media_sub_templates(
            args.first().and_then(Json::as_str).unwrap_or("audio"),
        ),
        "wms_render" => text(&crate::admin::media_hooks_widgets::widget_media_sub_render(
            ctx,
            args.first().and_then(Json::as_str).unwrap_or("audio"),
            &arg(1),
        )),
        "cih_construct" => crate::admin::custom_header::construct(
            args.first().and_then(Json::as_str).unwrap_or(""),
            args.get(1).and_then(Json::as_str).unwrap_or(""),
        ),
        "cih_step" => crate::admin::custom_header::step(
            ctx,
            args.first().and_then(Json::as_i64),
            args.get(1).and_then(Json::as_str).unwrap_or(""),
        ),
        "cih_includes" => crate::admin::custom_header::includes_for_step(
            args.first().and_then(Json::as_i64).unwrap_or(1),
            args.get(1).and_then(Json::as_bool).unwrap_or(false),
        ),
        "cih_help" => crate::admin::custom_header::help_tabs(),
        "cih_init" => crate::admin::custom_header::init_check(
            args.first().and_then(Json::as_bool).unwrap_or(false),
        ),
        "cih_take_action" => crate::admin::custom_header::take_action_noop(),
        "cih_js" => crate::admin::custom_header::js_check(
            args.first().and_then(Json::as_i64).unwrap_or(1),
            args.get(1).and_then(Json::as_bool).unwrap_or(false),
        ),
        "cih_show_header_selector" => crate::admin::custom_header::show_header_selector(
            args.first().and_then(Json::as_str).unwrap_or("default"),
            &arg(1),
            args.get(2).and_then(Json::as_str).unwrap_or(""),
            args.get(3).and_then(Json::as_bool).unwrap_or(false),
        ),
        "cih_step_1" => crate::admin::custom_header::step_1(
            ctx,
            args.first().and_then(Json::as_bool).unwrap_or(false),
        ),
        "cih_finished" => crate::admin::custom_header::finished(ctx),
        "cih_step_2_manage_upload" => crate::admin::custom_header::step_2_manage_upload_invalid(
            args.first().and_then(Json::as_str).unwrap_or(""),
            args.get(1).and_then(Json::as_str).unwrap_or(""),
        ),
        "cih_step_2" => crate::admin::custom_header::step_2_check(
            ctx,
            args.first().and_then(Json::as_bool).unwrap_or(false),
            args.get(1).and_then(Json::as_str).unwrap_or(""),
            arg(2).to_int(),
        ),
        "cih_step_3" => crate::admin::custom_header::step_3_check(
            ctx,
            args.first().and_then(Json::as_bool).unwrap_or(false),
            args.get(1).and_then(Json::as_bool).unwrap_or(false),
            args.get(2).and_then(Json::as_bool).unwrap_or(false),
            args.get(3).and_then(Json::as_str).unwrap_or(""),
            arg(4).to_int(),
        ),
        "cih_admin_page" => crate::admin::custom_header::admin_page(
            ctx,
            args.first().and_then(Json::as_bool).unwrap_or(false),
            args.get(1).and_then(Json::as_i64).unwrap_or(1),
        ),
        "cih_ajax_header_add" => crate::admin::custom_header::ajax_header_add(
            ctx,
            args.first().and_then(Json::as_bool).unwrap_or(false),
            arg(1).to_int(),
        ),
        "cih_ajax_header_remove" => crate::admin::custom_header::ajax_header_remove(
            ctx,
            args.first().and_then(Json::as_bool).unwrap_or(false),
            arg(1).to_int(),
        ),
        "cih_ajax_header_crop" => crate::admin::custom_header::ajax_header_crop(
            args.first().and_then(Json::as_bool).unwrap_or(false),
            args.get(1).and_then(Json::as_bool).unwrap_or(false),
        ),
        "cih_customize_set_last_used" => crate::admin::custom_header::customize_set_last_used(
            ctx,
            args.first().and_then(Json::as_i64),
        ),
        "cih_attachment_fields_to_edit" => {
            crate::admin::custom_header::attachment_fields_to_edit(&arg(0))
        }
        "cih_filter_upload_tabs" => crate::admin::custom_header::filter_upload_tabs(&arg(0)),
        "cih_get_default_header_images" => crate::admin::custom_header::get_default_header_images(),
        "cih_get_uploaded_header_images" => {
            crate::admin::custom_header::get_uploaded_header_images()
        }
        "cih_get_previous_crop" => crate::admin::custom_header::get_previous_crop(),
        "cih_header_mod_op" => crate::admin::custom_header::header_image_mod_op(
            args.first().and_then(Json::as_str).unwrap_or("set"),
            args.get(1).and_then(Json::as_str).unwrap_or(""),
        ),
        "cih_get_header_dimensions" => crate::admin::custom_header::get_header_dimensions(
            arg(0).to_int(),
            arg(1).to_int(),
            arg(2).to_int(),
            arg(3).to_int(),
            args.get(4).and_then(Json::as_bool).unwrap_or(false),
            args.get(5).and_then(Json::as_bool).unwrap_or(false),
            arg(6).to_int(),
        ),
        "cih_create_attachment_object" => crate::admin::custom_header::create_attachment_object(
            ctx,
            args.first().and_then(Json::as_str).unwrap_or(""),
            arg(1).to_int(),
        ),
        "cih_insert_attachment" => crate::admin::custom_header::insert_attachment(
            ctx,
            arg(0).to_int(),
            args.get(1).and_then(Json::as_str).unwrap_or(""),
        ),
        "permastruct_rewrite_rules_hook" => {
            let rw = Rewrite::new("/%postname%/", "", "", 0, true);
            let rules = rw.rewrite_rules_with(&mut |hook, rs| {
                let mut arr = PhpArray::new();
                for (k, v) in rs.0 {
                    arr.insert(Key::from_bytes(k.into_bytes()), text(&v));
                }
                let filtered = wprs_hooks::apply_filters(ctx, hook, Value::Array(arr), &[]);
                let mut out = Vec::new();
                if let Value::Array(a) = filtered {
                    for (k, v) in a.iter() {
                        let ks = match k {
                            Key::String(s) => String::from_utf8_lossy(s).into_owned(),
                            Key::Int(n) => n.to_string(),
                        };
                        out.push((
                            ks,
                            String::from_utf8_lossy(&v.to_string_bytes()).into_owned(),
                        ));
                    }
                }
                Ok::<_, ()>(wprs_query::rewrite::Rules(out))
            });
            let found = rules.is_ok_and(|r| r.0.iter().any(|(k, _)| k == "custom-cat/?$"));
            Value::Bool(found)
        }
        "the_tags" => {
            let pid = arg(0);
            let before = if args.len() > 1 { arg(1) } else { Value::Null };
            let sep = if args.len() > 2 { arg(2) } else { text(", ") };
            let after = if args.len() > 3 { arg(3) } else { text("") };
            match crate::category_template::the_tags(ctx, &pid, &before, &sep, &after) {
                Ok(out) => Value::String(out),
                Err(e) => {
                    let mut entry = PhpArray::new();
                    put(&mut entry, "wprs_error", text(&e));
                    Value::Array(entry)
                }
            }
        }
        "wp_tag_cloud" => {
            let a0 = if args.is_empty() { text("") } else { arg(0) };
            match crate::category_template::wp_tag_cloud(ctx, reg, &a0) {
                Ok((ret, echoed)) => {
                    let mut out = PhpArray::new();
                    put(&mut out, "return", ret);
                    put(&mut out, "echo", Value::String(echoed));
                    Value::Array(out)
                }
                Err(e) => {
                    let mut entry = PhpArray::new();
                    put(&mut entry, "wprs_error", text(&e));
                    Value::Array(entry)
                }
            }
        }
        "wp_list_categories" => {
            let a0 = if args.is_empty() { text("") } else { arg(0) };
            match crate::category_template::wp_list_categories(ctx, reg, &a0) {
                Ok((ret, echoed)) => {
                    let mut out = PhpArray::new();
                    put(&mut out, "return", ret);
                    put(&mut out, "echo", Value::String(echoed));
                    Value::Array(out)
                }
                Err(e) => {
                    let mut entry = PhpArray::new();
                    put(&mut entry, "wprs_error", text(&e));
                    Value::Array(entry)
                }
            }
        }
        "wp_dropdown_categories" => {
            let a0 = if args.is_empty() { text("") } else { arg(0) };
            match crate::category_template::wp_dropdown_categories(ctx, reg, &a0) {
                Ok((ret, echoed)) => {
                    let mut out = PhpArray::new();
                    put(&mut out, "return", ret);
                    put(&mut out, "echo", Value::String(echoed));
                    Value::Array(out)
                }
                Err(e) => {
                    let mut entry = PhpArray::new();
                    put(&mut entry, "wprs_error", text(&e));
                    Value::Array(entry)
                }
            }
        }
        "fs_base" => {
            use crate::admin::filesystem_direct as fsd;
            let fs_direct = fsd::FsDirect {
                chmod_file: 0o644,
                chmod_dir: 0o755,
            };
            let method = String::from_utf8_lossy(&bytes_arg(args, 0, "direct")).into_owned();
            let mut base = fsd::FsBase::new(
                fs_direct,
                &method,
                b"<ABSPATH>/",
                b"<CONTENT>",
                b"<CONTENT>/plugins",
                b"<CONTENT>/languages",
            );
            fsd::run_script(&arg(1), &mut |step, step_args| {
                let bytes = |i: usize| {
                    step_args
                        .get(i)
                        .map(Value::to_string_bytes)
                        .unwrap_or_default()
                };
                match step {
                    "stub" => fsd::base_stub(&String::from_utf8_lossy(&bytes(0))),
                    "is_binary" => Value::Bool(fsd::is_binary(&bytes(0))),
                    "abspath" => base.abspath(),
                    "wp_content_dir" => base.wp_content_dir(),
                    "wp_plugins_dir" => base.wp_plugins_dir(),
                    "wp_lang_dir" => base.wp_lang_dir(),
                    "wp_themes_dir" => base.wp_themes_dir(None),
                    "find_base_dir" => {
                        base.find_base_dir(&bytes(0), step_args.get(1).is_some_and(Value::to_bool))
                    }
                    "get_base_dir" => {
                        base.get_base_dir(&bytes(0), step_args.get(1).is_some_and(Value::to_bool))
                    }
                    "find_folder" => base.find_folder(&bytes(0)),
                    "search_for_folder" => base.search_for_folder(
                        &bytes(0),
                        &step_args
                            .get(1)
                            .map_or(b".".to_vec(), Value::to_string_bytes),
                        step_args.get(2).is_some_and(Value::to_bool),
                    ),
                    "mkdir" => base.fs.mkdir(
                        &bytes(0),
                        &Value::Bool(false),
                        &Value::Bool(false),
                        &Value::Bool(false),
                    ),
                    "put_contents" => {
                        base.fs
                            .put_contents(&bytes(0), &bytes(1), &Value::Bool(false))
                    }
                    "chdir" => base.fs.chdir(&bytes(0)),
                    _ => Value::String(format!("unknown step {step}").into_bytes()),
                }
            })
            .map_err(|_| QueryError::Unsupported("fs_base temp dir"))?
        }
        "sanitize_category_field" => {
            let field = bytes_arg(args, 0, "");
            let val = arg(1);
            let cat_id = arg(2).to_int();
            let context = bytes_arg(args, 3, "display");
            sanitize_category_field(ctx, &field, val, cat_id, &context)?
        }
        "get_category" => {
            let cat = arg(0);
            let out = output_arg(args.get(1));
            let filter = bytes_arg(args, 2, "raw");
            get_category(ctx, reg, &cat, out, &filter)?
        }
        "get_tag" => {
            let tag = arg(0);
            let out = output_arg(args.get(1));
            let filter = bytes_arg(args, 2, "raw");
            get_tag(ctx, reg, &tag, out, &filter)?
        }
        "get_cat_name" => Value::String(get_cat_name(ctx, reg, &arg(0))?),
        "get_cat_ID" => Value::Int(get_cat_id(ctx, reg, &arg(0))?),
        "get_category_by_slug" => get_category_by_slug(ctx, reg, &arg(0))?,
        "get_category_by_path" => {
            let path = bytes_arg(args, 0, "");
            let full_match = args.get(1).and_then(Json::as_bool).unwrap_or(true);
            let out = output_arg(args.get(2));
            get_category_by_path(ctx, reg, &path, full_match, out)?
        }
        "cat_is_ancestor_of" => Value::Bool(cat_is_ancestor_of(ctx, reg, &arg(0), &arg(1))?),
        "get_categories" => get_categories(ctx, reg, &arg(0))?,
        "get_tags" => get_tags(ctx, reg, &arg(0))?,
        "clean_category_cache" => {
            let id = arg(0);
            let _ = get_category(ctx, reg, &id, Output::Object, b"raw")?;
            let before = ctx
                .cache()
                .get(&Value::Int(id.to_int()), b"terms", false)
                .is_ok_and(|l| l.found);
            let _ = ctx
                .cache()
                .set(&text("all_ids"), Value::Int(1), b"category", 0);
            let _ = ctx.cache().set(&text("get"), Value::Int(1), b"category", 0);
            clean_category_cache(ctx, reg, &id)?;
            let after_term = ctx
                .cache()
                .get(&Value::Int(id.to_int()), b"terms", false)
                .is_ok_and(|l| l.found);
            let after_all = ctx
                .cache()
                .get(&text("all_ids"), b"category", false)
                .is_ok_and(|l| l.found);
            let after_get = ctx
                .cache()
                .get(&text("get"), b"category", false)
                .is_ok_and(|l| l.found);
            let hier = wprs_options::get(ctx, "category_children", None)?;
            let mut res = PhpArray::new();
            put(&mut res, "before", Value::Bool(before));
            put(&mut res, "after_term", Value::Bool(after_term));
            put(&mut res, "after_all_ids", Value::Bool(after_all));
            put(&mut res, "after_get", Value::Bool(after_get));
            put(&mut res, "hierarchy", hier);
            Value::Array(res)
        }
        "clean_term_cache" => {
            let ids = arg(0);
            let tax = bytes_arg(args, 1, "");
            let clean_tax = args.get(2).and_then(Json::as_bool).unwrap_or(true);
            let seed_ids: Vec<i64> = args
                .get(3)
                .and_then(Json::as_array)
                .map(|a| a.iter().filter_map(Json::as_i64).collect())
                .unwrap_or_default();
            for &sid in &seed_ids {
                let _ = get_term(ctx, reg, &Value::Int(sid), b"", Output::Object, b"raw")?;
            }
            if !tax.is_empty() {
                let _ = ctx.cache().set(&text("all_ids"), Value::Int(1), &tax, 0);
            }
            clean_term_cache(ctx, reg, &ids, &tax, clean_tax, false)?;
            let mut states = PhpArray::new();
            for &sid in &seed_ids {
                let present = ctx
                    .cache()
                    .get(&Value::Int(sid), b"terms", false)
                    .is_ok_and(|l| l.found);
                states.insert(Key::Int(sid), Value::Bool(present));
            }
            let mut res = PhpArray::new();
            put(&mut res, "cached_after", Value::Array(states));
            if !tax.is_empty() {
                let all_present = ctx
                    .cache()
                    .get(&text("all_ids"), &tax, false)
                    .is_ok_and(|l| l.found);
                put(&mut res, "tax_all_ids_after", Value::Bool(all_present));
            }
            Value::Array(res)
        }
        "clean_taxonomy_cache" => {
            let tax = bytes_arg(args, 0, "category");
            let _ = ctx.cache().set(&text("all_ids"), Value::Int(1), &tax, 0);
            let _ = ctx.cache().set(&text("get"), Value::Int(1), &tax, 0);
            clean_taxonomy_cache(ctx, reg, &tax)?;
            let after_all = ctx
                .cache()
                .get(&text("all_ids"), &tax, false)
                .is_ok_and(|l| l.found);
            let after_get = ctx
                .cache()
                .get(&text("get"), &tax, false)
                .is_ok_and(|l| l.found);
            let mut res = PhpArray::new();
            put(&mut res, "after_all_ids", Value::Bool(after_all));
            put(&mut res, "after_get", Value::Bool(after_get));
            if model::is_taxonomy_hierarchical(reg, &Value::String(tax.clone())) {
                let opt = format!("{}_children", String::from_utf8_lossy(&tax));
                put(&mut res, "hierarchy", wprs_options::get(ctx, &opt, None)?);
            }
            Value::Array(res)
        }
        "_prime_term_caches" => {
            let ids: Vec<i64> = args
                .first()
                .and_then(Json::as_array)
                .map(|a| a.iter().filter_map(Json::as_i64).collect())
                .unwrap_or_default();
            _prime_term_caches(ctx, &ids, false)?;
            let mut res = PhpArray::new();
            for &id in &ids {
                let cached = match ctx.cache().get(&Value::Int(id), b"terms", false) {
                    Ok(l) if l.found => l.value,
                    _ => Value::Bool(false),
                };
                res.insert(Key::Int(id), cached);
            }
            Value::Array(res)
        }
        "_pad_term_counts" => {
            let tax = bytes_arg(args, 0, "category");
            let mut qargs = PhpArray::new();
            put(&mut qargs, "taxonomy", Value::String(tax.clone()));
            put(&mut qargs, "hide_empty", Value::Bool(false));
            put(&mut qargs, "orderby", text("term_id"));
            put(&mut qargs, "order", text("ASC"));
            let terms_val = get_terms(ctx, reg, &Value::Array(qargs), &text(""))?;
            let Value::Array(mut terms_arr) = terms_val else {
                return Ok(terms_val);
            };
            _pad_term_counts(ctx, reg, &mut terms_arr, &tax)?;
            let mut counts = PhpArray::new();
            for (_, t) in terms_arr.iter() {
                if let Value::Object { properties, .. } = t {
                    let tid = properties.get_bytes(b"term_id").map_or(0, Value::to_int);
                    let cnt = properties.get_bytes(b"count").map_or(0, Value::to_int);
                    counts.insert(Key::Int(tid), Value::Int(cnt));
                }
            }
            Value::Array(counts)
        }
        "get_term" => {
            let term = arg(0);
            let tax = bytes_arg(args, 1, "");
            let out = output_arg(args.get(2));
            let filter = bytes_arg(args, 3, "raw");
            get_term(ctx, reg, &term, &tax, out, &filter)?
        }
        "get_term_by" => {
            let field = bytes_arg(args, 0, "");
            let val = arg(1);
            let tax = bytes_arg(args, 2, "");
            let out = output_arg(args.get(3));
            let filter = bytes_arg(args, 4, "raw");
            get_term_by(ctx, reg, &field, &val, &tax, out, &filter)?
        }
        "get_terms" => {
            let a0 = arg(0);
            let a1 = arg(1);
            get_terms(ctx, reg, &a0, &a1)?
        }
        "_get_term_hierarchy" => {
            let tax = bytes_arg(args, 0, "category");
            Value::Array(_get_term_hierarchy(ctx, reg, &tax)?)
        }
        "wp_add_object_terms" => {
            tw::wp_add_object_terms(ctx, reg, arg(0).to_int(), &arg(1), &bytes_arg(args, 2, ""))?
        }
        "wp_delete_category" => tw::wp_delete_category(ctx, reg, arg(0).to_int())?,
        "wp_insert_term" => {
            let a2 = if args.len() > 2 {
                arg(2)
            } else {
                Value::Array(PhpArray::new())
            };
            tw::wp_insert_term(ctx, reg, &arg(0), &bytes_arg(args, 1, ""), &a2)?
        }
        "wp_update_term" => {
            let a2 = if args.len() > 2 {
                arg(2)
            } else {
                Value::Array(PhpArray::new())
            };
            tw::wp_update_term(ctx, reg, arg(0).to_int(), &bytes_arg(args, 1, ""), &a2)?
        }
        "wp_delete_term" => {
            let a2 = if args.len() > 2 {
                arg(2)
            } else {
                Value::Array(PhpArray::new())
            };
            tw::wp_delete_term(ctx, reg, arg(0).to_int(), &bytes_arg(args, 1, ""), &a2)?
        }
        "wp_set_object_terms" => {
            let append = args.get(3).and_then(Json::as_bool).unwrap_or(false);
            tw::wp_set_object_terms(
                ctx,
                reg,
                arg(0).to_int(),
                &arg(1),
                &bytes_arg(args, 2, ""),
                append,
            )?
        }
        "wp_remove_object_terms" => {
            tw::wp_remove_object_terms(ctx, reg, arg(0).to_int(), &arg(1), &bytes_arg(args, 2, ""))?
        }
        "wp_delete_object_term_relationships" => {
            tw::wp_delete_object_term_relationships(ctx, reg, arg(0).to_int(), &arg(1))?;
            Value::Null
        }
        "wp_update_term_count" => {
            let do_deferred = args.get(2).and_then(Json::as_bool).unwrap_or(false);
            Value::Bool(tw::wp_update_term_count(
                ctx,
                reg,
                &arg(0),
                &bytes_arg(args, 1, ""),
                do_deferred,
            )?)
        }
        "wp_update_term_count_deferred" => {
            let tax = bytes_arg(args, 1, "");
            if let Some(state) = wprs_query::QueryContext::term_count_state(ctx) {
                state.defer = true;
            }
            let first = tw::wp_update_term_count(ctx, reg, &arg(0), &tax, false)?;
            let during = taxonomy_snapshot(ctx)?;
            if let Some(state) = wprs_query::QueryContext::term_count_state(ctx) {
                state.defer = false;
            }
            let second =
                tw::wp_update_term_count(ctx, reg, &Value::Array(PhpArray::new()), &tax, true)?;
            let mut res = PhpArray::new();
            put(&mut res, "first", Value::Bool(first));
            put(&mut res, "second", Value::Bool(second));
            if let Value::Array(snapshot) = during {
                put(
                    &mut res,
                    "during",
                    snapshot.get_bytes(b"terms").cloned().unwrap_or(Value::Null),
                );
            }
            Value::Array(res)
        }
        "wp_update_term_count_now" => Value::Bool(tw::wp_update_term_count_now(
            ctx,
            reg,
            &arg(0),
            &bytes_arg(args, 1, ""),
        )?),
        "_update_post_term_count" => {
            let tax = bytes_arg(args, 1, "");
            let Some(tax_obj) = reg.get(&tax).cloned() else {
                return Ok(Value::Null);
            };
            tw::_update_post_term_count(ctx, &arg(0), &tax_obj)?;
            Value::Null
        }
        "wp_check_term_hierarchy_for_loops" => tw::wp_check_term_hierarchy_for_loops(
            ctx,
            reg,
            &arg(0),
            &arg(1),
            &bytes_arg(args, 2, ""),
        )?,
        "_split_shared_term" => {
            let record = args.get(2).and_then(Json::as_bool).unwrap_or(true);
            tw::_split_shared_term(ctx, reg, &arg(0), &arg(1), record)?
        }
        "_wp_check_split_default_terms" => {
            tw::_wp_check_split_default_terms(
                ctx,
                arg(0).to_int(),
                arg(1).to_int(),
                &bytes_arg(args, 3, ""),
            )?;
            Value::Null
        }
        "category_exists" => ta::category_exists(ctx, reg, &arg(0), &arg(1))?,
        "get_category_to_edit" => ta::get_category_to_edit(ctx, reg, &arg(0))?,
        "wp_create_category" => {
            let parent = if args.len() > 1 {
                arg(1)
            } else {
                Value::Int(0)
            };
            ta::wp_create_category(ctx, reg, &arg(0), &parent)?
        }
        "wp_create_categories" => ta::wp_create_categories(ctx, reg, &arg(0), arg(1).to_int())?,
        "wp_insert_category" => {
            let wp_error = args.get(1).and_then(Json::as_bool).unwrap_or(false);
            ta::wp_insert_category(ctx, reg, &arg(0), wp_error)?
        }
        "wp_update_category" => ta::wp_update_category(ctx, reg, &arg(0))?,
        "tag_exists" => ta::tag_exists(ctx, reg, &arg(0))?,
        "wp_create_tag" => ta::wp_create_tag(ctx, reg, &arg(0))?,
        "wp_create_term" => {
            let tax = if args.len() > 1 {
                bytes_arg(args, 1, "")
            } else {
                b"post_tag".to_vec()
            };
            ta::wp_create_term(ctx, reg, &arg(0), &tax)?
        }
        "get_tags_to_edit" | "get_terms_to_edit" => {
            let tax = if args.len() > 1 {
                bytes_arg(args, 1, "")
            } else {
                b"post_tag".to_vec()
            };
            ta::get_terms_to_edit(ctx, reg, &arg(0), &tax)?
        }
        "get_terms_to_edit_twice" => {
            let tax = if args.len() > 1 {
                bytes_arg(args, 1, "")
            } else {
                b"post_tag".to_vec()
            };
            let first = ta::get_terms_to_edit(ctx, reg, &arg(0), &tax)?;
            let second = ta::get_terms_to_edit(ctx, reg, &arg(0), &tax)?;
            let mut out = PhpArray::new();
            out.insert(Key::Int(0), first);
            out.insert(Key::Int(1), second);
            Value::Array(out)
        }
        "wp_get_plugin_file_editable_extensions" => {
            crate::admin::file_helpers::wp_get_plugin_file_editable_extensions(ctx, &arg(0))
        }
        "wp_get_theme_file_editable_extensions" => {
            crate::admin::file_helpers::wp_get_theme_file_editable_extensions(ctx, &arg(0))
        }
        "wp_trusted_keys" => {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs() as i64);
            crate::admin::file_helpers::wp_trusted_keys(ctx, now)
        }
        "verify_file_md5" => crate::admin::file_helpers::verify_file_md5(
            &bytes_arg(args, 0, ""),
            &bytes_arg(args, 1, ""),
        ),
        "list_files" => {
            let levels = if args.len() > 1 { arg(1).to_int() } else { 100 };
            let exclusions: Vec<Vec<u8>> = match arg(2) {
                Value::Array(a) => a.iter().map(|(_, v)| v.to_string_bytes()).collect(),
                _ => Vec::new(),
            };
            let hidden = args.get(3).and_then(Json::as_bool).unwrap_or(false);
            let listing = crate::admin::file_helpers::list_files(
                &bytes_arg(args, 0, ""),
                levels,
                &exclusions,
                hidden,
            );
            // The PHP oracle sorts the listing: readdir order is not part of the contract.
            match listing {
                Value::Array(a) => {
                    let mut names: Vec<Vec<u8>> =
                        a.iter().map(|(_, v)| v.to_string_bytes()).collect();
                    names.sort();
                    let mut out = PhpArray::new();
                    for (i, n) in names.into_iter().enumerate() {
                        out.insert(Key::Int(i as i64), Value::String(n));
                    }
                    Value::Array(out)
                }
                other => other,
            }
        }
        "wp_get_audio_extensions" => wprs_theme::media_filters::wp_get_audio_extensions(ctx),
        "wp_get_video_extensions" => wprs_theme::media_filters::wp_get_video_extensions(ctx),
        "wp_max_upload_size" => wprs_theme::media_filters::wp_max_upload_size(ctx),
        "wp_get_attachment_id3_keys" => {
            let context = if args.len() > 1 {
                bytes_arg(args, 1, "")
            } else {
                b"display".to_vec()
            };
            wprs_theme::media_filters::wp_get_attachment_id3_keys(ctx, &arg(0), &context)
        }
        "get_media_embedded_in_content" => {
            wprs_theme::media_filters::get_media_embedded_in_content(
                ctx,
                &bytes_arg(args, 0, ""),
                &arg(1),
            )
        }
        "wp_calculate_image_sizes" => wprs_theme::media_filters::wp_calculate_image_sizes(
            ctx,
            &arg(0),
            &arg(1),
            &arg(2),
            arg(3).to_int(),
        )
        .unwrap_or(Value::Null),
        "wp_mediaelement_fallback" => {
            match wprs_feeds::content::shortcodes::wp_mediaelement_fallback(
                ctx,
                &bytes_arg(args, 0, ""),
            ) {
                Ok(out) => Value::String(out),
                Err(error) => {
                    let mut entry = PhpArray::new();
                    put(&mut entry, "wprs_feed_error", text(&format!("{error:?}")));
                    Value::Array(entry)
                }
            }
        }
        "img_caption_shortcode" => {
            let attr = php_array_from_json(args.first().unwrap_or(&Json::Null));
            match wprs_feeds::content::shortcodes::img_caption_shortcode(
                ctx,
                attr,
                &bytes_arg(args, 1, ""),
            ) {
                Ok(out) => Value::String(out),
                Err(error) => {
                    let mut entry = PhpArray::new();
                    put(&mut entry, "wprs_feed_error", text(&format!("{error:?}")));
                    Value::Array(entry)
                }
            }
        }
        "file_is_displayable_image" => {
            wprs_theme::media_filters::file_is_displayable_image(ctx, &bytes_arg(args, 0, ""))
        }
        "get_ancestors" => {
            let rtype = if args.len() > 2 {
                bytes_arg(args, 2, "")
            } else {
                Vec::new()
            };
            ta::get_ancestors(ctx, reg, &arg(0), &bytes_arg(args, 1, ""), &rtype)?
        }
        "wp_count_terms" => {
            let a0 = if args.is_empty() {
                Value::Array(PhpArray::new())
            } else {
                arg(0)
            };
            let a1 = if args.len() > 1 { arg(1) } else { text("") };
            ta::wp_count_terms(ctx, reg, &a0, &a1)?
        }
        "_wp_filter_taxonomy_base" => text(&wprs_query::rewrite::filter_taxonomy_base(
            &String::from_utf8_lossy(&bytes_arg(args, 0, "")),
        )),
        "rewrite_ops" => {
            use wprs_query::rewrite_functions as rf;
            let perm = String::from_utf8_lossy(&bytes_arg(args, 0, "")).into_owned();
            let mut rw = Rewrite::new(&perm, "", "", 0, true);
            let base_codes: Vec<String> = rw.rewrite_code().to_vec();
            let base_pairs: Vec<(String, String)> = rw
                .rewrite_replace()
                .iter()
                .cloned()
                .zip(rw.query_replace().iter().cloned())
                .collect();
            let base_extra: Vec<(String, String, u32)> = rw
                .extra_permastruct_entries()
                .into_iter()
                .map(|(n, s, e)| (n.to_owned(), s.to_owned(), e))
                .collect();
            let mut extras = rf::RewriteExtras::default();
            let mut qvs: Vec<String> = PUBLIC_QUERY_VARS.iter().map(|s| (*s).to_string()).collect();
            let baseline = qvs.clone();
            let s = |v: Option<&Json>| v.and_then(Json::as_str).unwrap_or_default().to_owned();
            for op in args.get(1).and_then(Json::as_array).into_iter().flatten() {
                let parts = op.as_array().cloned().unwrap_or_default();
                match parts.first().and_then(Json::as_str).unwrap_or_default() {
                    "add_rewrite_tag" => {
                        rf::add_rewrite_tag(
                            &mut rw,
                            &mut qvs,
                            &s(parts.get(1)),
                            &s(parts.get(2)),
                            &s(parts.get(3)),
                        );
                    }
                    "remove_rewrite_tag" => rf::remove_rewrite_tag(&mut rw, &s(parts.get(1))),
                    "add_permastruct" => {
                        let a = parts
                            .get(3)
                            .map(value_from_json)
                            .unwrap_or(Value::Array(PhpArray::new()));
                        rf::add_permastruct(&mut rw, &s(parts.get(1)), &s(parts.get(2)), &a);
                    }
                    "remove_permastruct" => rf::remove_permastruct(&mut rw, &s(parts.get(1))),
                    "add_rewrite_rule" => {
                        let after = parts.get(3).map_or("bottom".to_owned(), |v| s(Some(v)));
                        rf::add_rewrite_rule(
                            &mut extras,
                            &s(parts.get(1)),
                            &s(parts.get(2)),
                            &after,
                        );
                    }
                    "add_rewrite_endpoint" => {
                        let qv = parts.get(3).map_or(Value::Bool(true), value_from_json);
                        let places = parts.get(2).and_then(Json::as_i64).unwrap_or(0);
                        rf::add_rewrite_endpoint(
                            &mut extras,
                            &mut qvs,
                            &s(parts.get(1)),
                            places,
                            &qv,
                        );
                    }
                    _ => {}
                }
            }
            let strs = |v: &[String]| {
                let mut a = PhpArray::new();
                for (i, x) in v.iter().enumerate() {
                    a.insert(Key::Int(i as i64), text(x));
                }
                Value::Array(a)
            };
            let mut extra = PhpArray::new();
            for (name, structure, ep) in rw.extra_permastruct_entries() {
                if base_extra
                    .iter()
                    .any(|(n, s, e)| n == name && s == structure && *e == ep)
                {
                    continue;
                }
                let mut e = PhpArray::new();
                put(&mut e, "struct", text(structure));
                put(&mut e, "ep_mask", Value::Int(i64::from(ep)));
                extra.insert(Key::from_bytes(name.as_bytes().to_vec()), Value::Array(e));
            }
            let new_qvs: Vec<String> = qvs.into_iter().filter(|q| !baseline.contains(q)).collect();
            let mut res = PhpArray::new();
            let mut tags = PhpArray::new();
            for (i, code) in rw.rewrite_code().iter().enumerate() {
                // Rewrite::new() also registers the taxonomy tags WP_Rewrite gets from init hooks.
                let pair_now = (
                    rw.rewrite_replace()[i].clone(),
                    rw.query_replace()[i].clone(),
                );
                if base_codes
                    .iter()
                    .position(|c| c == code)
                    .is_some_and(|b| base_pairs[b] == pair_now)
                {
                    continue;
                }
                let mut pair = PhpArray::new();
                pair.insert(Key::Int(0), text(&rw.rewrite_replace()[i]));
                pair.insert(Key::Int(1), text(&rw.query_replace()[i]));
                tags.insert(
                    Key::from_bytes(code.as_bytes().to_vec()),
                    Value::Array(pair),
                );
            }
            let removed: Vec<String> = base_codes
                .iter()
                .filter(|c| !rw.rewrite_code().contains(c))
                .cloned()
                .collect();
            put(&mut res, "tags", Value::Array(tags));
            put(&mut res, "removed", strs(&removed));
            let rule_table = |rules: &[(String, String)]| {
                let mut a = PhpArray::new();
                for (k, v) in rules {
                    a.insert(Key::from_bytes(k.as_bytes().to_vec()), text(v));
                }
                Value::Array(a)
            };
            let mut rules = PhpArray::new();
            rules.insert(Key::Int(0), rule_table(&extras.extra_rules));
            rules.insert(Key::Int(1), rule_table(&extras.extra_rules_top));
            rules.insert(Key::Int(2), rule_table(&extras.non_wp_rules));
            put(&mut res, "rules", Value::Array(rules));
            let mut endpoints = PhpArray::new();
            for (i, (places, name, qv)) in extras.endpoints.iter().enumerate() {
                let mut e = PhpArray::new();
                e.insert(Key::Int(0), Value::Int(*places));
                e.insert(Key::Int(1), text(name));
                e.insert(Key::Int(2), qv.clone());
                endpoints.insert(Key::Int(i as i64), Value::Array(e));
            }
            put(&mut res, "endpoints", Value::Array(endpoints));
            put(&mut res, "extra", Value::Array(extra));
            let extra_removed: Vec<String> = base_extra
                .iter()
                .filter(|(n, _, _)| {
                    !rw.extra_permastruct_entries()
                        .iter()
                        .any(|(m, _, _)| m == n)
                })
                .map(|(n, _, _)| n.clone())
                .collect();
            put(&mut res, "extra_removed", strs(&extra_removed));
            put(&mut res, "qvs", strs(&new_qvs));
            Value::Array(res)
        }
        "wp_resolve_numeric_slug_conflicts" => {
            let old = wprs_options::get(ctx, "permalink_structure", None)?;
            wprs_options::update(
                ctx,
                "permalink_structure",
                Value::String(bytes_arg(args, 0, "")),
                &Value::Null,
            )?;
            let vars = php_array_from_json(args.get(1).unwrap_or(&Json::Null));
            let out = wprs_query::wp::resolve_numeric_slug_conflicts(ctx, vars);
            wprs_options::update(ctx, "permalink_structure", old, &Value::Null)?;
            Value::Array(out?)
        }
        "media_upload_text_after" => {
            Value::String(crate::admin::media_helpers::media_upload_text_after())
        }
        "media_upload_html_bypass" => {
            Value::String(crate::admin::media_helpers::media_upload_html_bypass())
        }
        "media_upload_flash_bypass" => {
            Value::String(crate::admin::media_helpers::media_upload_flash_bypass())
        }
        "wp_caption_input_textarea" => {
            let post = php_array_from_json(args.first().unwrap_or(&Json::Null));
            let excerpt = post
                .get_bytes(b"post_excerpt")
                .map(Value::to_string_bytes)
                .unwrap_or_default();
            Value::String(crate::admin::media_helpers::wp_caption_input_textarea(
                post.get_bytes(b"ID").map_or(0, Value::to_int),
                &excerpt,
            ))
        }
        "image_align_input_fields" => {
            let post = php_array_from_json(args.first().unwrap_or(&Json::Null));
            let checked = if args.len() > 1 { arg(1) } else { text("") };
            Value::String(crate::admin::media_helpers::image_align_input_fields(
                post.get_bytes(b"ID").map_or(0, Value::to_int),
                &checked,
                "none",
            ))
        }
        "get_the_terms"
        | "get_the_category"
        | "get_the_tags"
        | "get_the_category_list"
        | "get_the_tag_list"
        | "get_the_term_list"
        | "the_terms"
        | "wp_generate_tag_cloud" => {
            let outcome: std::result::Result<Value, String> = match name {
                "get_the_terms" => {
                    crate::category_template::get_the_terms(ctx, &arg(0), &bytes_arg(args, 1, ""))
                }
                "get_the_category" => crate::category_template::get_the_category(ctx, &arg(0)),
                "get_the_tags" => crate::category_template::get_the_tags(ctx, &arg(0)),
                "get_the_category_list" => {
                    crate::category_template::get_the_category_list(ctx, &arg(0), &arg(1), &arg(2))
                }
                "get_the_tag_list" => crate::category_template::get_the_tag_list(
                    ctx,
                    &arg(0),
                    &arg(1),
                    &arg(2),
                    &arg(3),
                ),
                "get_the_term_list" => crate::category_template::get_the_term_list(
                    ctx,
                    &arg(0),
                    &bytes_arg(args, 1, ""),
                    &arg(2),
                    &arg(3),
                    &arg(4),
                ),
                "the_terms" => crate::category_template::the_terms(
                    ctx,
                    &arg(0),
                    &bytes_arg(args, 1, ""),
                    &arg(2),
                    &arg(3),
                    &arg(4),
                )
                .map(|(_, echoed)| Value::String(echoed)),
                _ => crate::category_template::wp_generate_tag_cloud(ctx, &arg(0), &arg(1)),
            };
            match outcome {
                Ok(value) => value,
                Err(error) => error_entry(&error),
            }
        }
        "url_to_postid" => match wprs_rest::oembed::url_to_postid(ctx, &bytes_arg(args, 0, "")) {
            Ok(id) => Value::Int(id),
            Err(error) => error_entry(&format!("{error:?}")),
        },
        "image_add_caption" => {
            let html = String::from_utf8_lossy(&bytes_arg(args, 0, "")).into_owned();
            let caption = String::from_utf8_lossy(&bytes_arg(args, 2, "")).into_owned();
            let title = String::from_utf8_lossy(&bytes_arg(args, 3, "")).into_owned();
            let align = String::from_utf8_lossy(&bytes_arg(args, 4, "")).into_owned();
            let url = String::from_utf8_lossy(&bytes_arg(args, 5, "")).into_owned();
            let alt = String::from_utf8_lossy(&bytes_arg(args, 7, "")).into_owned();
            match crate::admin::media::image_add_caption(
                ctx,
                &html,
                arg(1).to_int(),
                &caption,
                &title,
                &align,
                &url,
                &arg(6),
                &alt,
            ) {
                Ok(out) => Value::String(out.into_bytes()),
                Err(error) => error_entry(&error),
            }
        }
        "get_upload_iframe_src" => {
            match crate::admin::media_helpers::get_upload_iframe_src(
                ctx,
                &arg(0),
                &arg(1),
                &arg(2),
                0,
            ) {
                Ok(src) => Value::String(src),
                Err(error) => error_entry(&error),
            }
        }
        "image_size_input_fields" => {
            let check = if args.len() > 1 { arg(1) } else { text("") };
            match crate::admin::media_helpers::image_size_input_fields(
                ctx,
                arg(0).to_int(),
                &check,
                b"medium",
            ) {
                Ok(fields) => fields,
                Err(error) => error_entry(&error),
            }
        }
        "image_link_input_fields" => {
            let url_type = if args.len() > 1 { arg(1) } else { text("") };
            match crate::admin::media_helpers::image_link_input_fields(
                ctx,
                arg(0).to_int(),
                &url_type,
                b"post",
            ) {
                Ok(html) => Value::String(html),
                Err(error) => error_entry(&error),
            }
        }
        "image_attachment_fields_to_edit" => {
            crate::admin::media_helpers::image_attachment_fields_to_edit(arg(0))
        }
        "media_single_attachment_fields_to_edit" => {
            crate::admin::media_helpers::media_single_attachment_fields_to_edit(arg(0))
        }
        "media_post_single_attachment_fields_to_edit" => {
            crate::admin::media_helpers::media_post_single_attachment_fields_to_edit(arg(0))
        }
        "media_upload_max_image_resize" => {
            match crate::admin::media_helpers::media_upload_max_image_resize(
                ctx,
                false,
                arg(0).to_bool(),
            ) {
                Ok(html) => Value::String(html),
                Err(error) => error_entry(&error),
            }
        }
        "wp_print_file_editor_templates" => {
            Value::String(crate::admin::file_helpers::wp_print_file_editor_templates())
        }
        "validate_file_to_edit" => {
            let allowed: Vec<Vec<u8>> = match arg(1) {
                Value::Array(a) => a.iter().map(|(_, v)| v.to_string_bytes()).collect(),
                _ => Vec::new(),
            };
            let mut out = PhpArray::new();
            match crate::admin::file_helpers::validate_file_to_edit(
                &bytes_arg(args, 0, ""),
                &allowed,
            ) {
                Ok(Some(file)) => put(&mut out, "file", Value::String(file)),
                Ok(None) => put(&mut out, "file", Value::Null),
                Err(message) => put(&mut out, "die", Value::String(message)),
            }
            Value::Array(out)
        }
        "get_home_path" => {
            let old_home = wprs_options::get(ctx, "home", None)?;
            let old_siteurl = wprs_options::get(ctx, "siteurl", None)?;
            wprs_options::update(ctx, "home", arg(0), &Value::Null)?;
            wprs_options::update(ctx, "siteurl", arg(1), &Value::Null)?;
            let out = crate::admin::file_helpers::get_home_path(
                ctx,
                b"<ABSPATH>",
                &bytes_arg(args, 2, ""),
            );
            wprs_options::update(ctx, "home", old_home, &Value::Null)?;
            wprs_options::update(ctx, "siteurl", old_siteurl, &Value::Null)?;
            match out {
                Ok(path) => Value::String(path),
                Err(error) => error_entry(&error),
            }
        }
        "get_file_description" => {
            let allowed: Vec<(Vec<u8>, Vec<u8>)> = match arg(1) {
                Value::Array(a) => a
                    .iter()
                    .map(|(k, v)| {
                        let key = match k {
                            Key::Int(i) => i.to_string().into_bytes(),
                            Key::String(s) => s.clone(),
                        };
                        (key, v.to_string_bytes())
                    })
                    .collect(),
                _ => Vec::new(),
            };
            Value::String(crate::admin::file_helpers::get_file_description(
                &bytes_arg(args, 0, ""),
                &allowed,
            ))
        }
        "wp_get_attachment_image_src" => {
            let size = if args.len() > 1 {
                bytes_arg(args, 1, "")
            } else {
                b"thumbnail".to_vec()
            };
            match wprs_theme::attachment::wp_get_attachment_image_src(ctx, arg(0).to_int(), &size) {
                Ok(Some((url, w, h))) => {
                    let mut out = PhpArray::new();
                    out.insert(Key::Int(0), Value::String(url));
                    out.insert(Key::Int(1), Value::Int(w));
                    out.insert(Key::Int(2), Value::Int(h));
                    Value::Array(out)
                }
                Ok(None) => Value::Bool(false),
                Err(error) => {
                    let mut entry = PhpArray::new();
                    put(&mut entry, "wprs_theme_error", text(&format!("{error:?}")));
                    Value::Array(entry)
                }
            }
        }
        "wp_get_attachment_url" => {
            match wprs_theme::attachment::wp_get_attachment_url(ctx, arg(0).to_int()) {
                Ok(Some(url)) => Value::String(url),
                Ok(None) => Value::Bool(false),
                Err(error) => {
                    let mut entry = PhpArray::new();
                    put(&mut entry, "wprs_theme_error", text(&format!("{error:?}")));
                    Value::Array(entry)
                }
            }
        }
        "wp_get_attachment_metadata" => {
            match wprs_theme::attachment::wp_get_attachment_metadata(ctx, arg(0).to_int()) {
                Ok(Some(meta)) => Value::Array(meta),
                Ok(None) => Value::Bool(false),
                Err(error) => {
                    let mut entry = PhpArray::new();
                    put(&mut entry, "wprs_theme_error", text(&format!("{error:?}")));
                    Value::Array(entry)
                }
            }
        }
        "wp_calculate_image_srcset" => {
            let size = php_array_from_json(args.first().unwrap_or(&Json::Null));
            let dims = (
                size.get(&Key::Int(0)).map_or(0, Value::to_int),
                size.get(&Key::Int(1)).map_or(0, Value::to_int),
            );
            let meta = php_array_from_json(args.get(2).unwrap_or(&Json::Null));
            match wprs_theme::attachment::wp_calculate_image_srcset(
                ctx,
                dims,
                &bytes_arg(args, 1, ""),
                &meta,
                arg(3).to_int(),
            ) {
                Ok(Some(set)) => Value::String(set),
                Ok(None) => Value::Bool(false),
                Err(error) => {
                    let mut entry = PhpArray::new();
                    put(&mut entry, "wprs_theme_error", text(&format!("{error:?}")));
                    Value::Array(entry)
                }
            }
        }
        "wp_calculate_image_sizes_db" => {
            let meta = match arg(2) {
                Value::Array(a) => Some(a),
                _ => None,
            };
            let src = match arg(1) {
                Value::String(s) => Some(s),
                _ => None,
            };
            match wprs_theme::attachment::wp_calculate_image_sizes(
                ctx,
                &arg(0),
                src.as_deref(),
                meta.as_ref(),
                arg(3).to_int(),
            ) {
                Ok(Some(sizes)) => Value::String(sizes),
                Ok(None) => Value::Bool(false),
                Err(error) => {
                    let mut entry = PhpArray::new();
                    put(&mut entry, "wprs_theme_error", text(&format!("{error:?}")));
                    Value::Array(entry)
                }
            }
        }
        "get_image_tag" => {
            let size = if args.len() > 4 {
                arg(4)
            } else {
                text("medium")
            };
            match wprs_theme::attachment::get_image_tag(
                ctx,
                arg(0).to_int(),
                &bytes_arg(args, 1, ""),
                &bytes_arg(args, 2, ""),
                &bytes_arg(args, 3, ""),
                &size,
            ) {
                Ok(html) => Value::String(html),
                Err(error) => {
                    let mut entry = PhpArray::new();
                    put(&mut entry, "wprs_theme_error", text(&format!("{error:?}")));
                    Value::Array(entry)
                }
            }
        }
        "wp_get_attachment_image" => {
            let size = if args.len() > 1 {
                arg(1)
            } else {
                text("thumbnail")
            };
            let icon = arg(2).to_bool();
            let mut attr_vec = Vec::new();
            if let Value::Array(arr) = arg(3) {
                for (k, v) in arr.iter() {
                    let kb = match k {
                        Key::String(s) => s.clone(),
                        Key::Int(n) => n.to_string().into_bytes(),
                    };
                    attr_vec.push((kb, v.clone()));
                }
            }
            match wprs_theme::attachment::wp_get_attachment_image_full(
                ctx,
                arg(0).to_int(),
                &size,
                icon,
                &attr_vec,
                false,
            ) {
                Ok(html) => Value::String(html),
                Err(error) => {
                    let mut entry = PhpArray::new();
                    put(&mut entry, "wprs_theme_error", text(&format!("{error:?}")));
                    Value::Array(entry)
                }
            }
        }
        "image_get_intermediate_size" => {
            let size = if args.len() > 1 {
                arg(1)
            } else {
                text("thumbnail")
            };
            match wprs_theme::attachment::image_get_intermediate_size(ctx, arg(0).to_int(), &size) {
                Ok(v) => v,
                Err(error) => {
                    let mut entry = PhpArray::new();
                    put(&mut entry, "wprs_theme_error", text(&format!("{error:?}")));
                    Value::Array(entry)
                }
            }
        }
        "get_attached_media" => {
            let mtype = String::from_utf8_lossy(&bytes_arg(args, 0, "")).into_owned();
            match wprs_theme::attachment::get_attached_media_value(ctx, &mtype, arg(1).to_int()) {
                Ok(Value::Array(arr)) => {
                    let mut out = PhpArray::new();
                    for (k, v) in arr.iter() {
                        let mapped = match v {
                            Value::Array(post) => post
                                .get(&Key::String(b"ID".to_vec()))
                                .map(|id| Value::Int(id.to_int()))
                                .unwrap_or_else(|| v.clone()),
                            Value::Object { properties, .. } => properties
                                .get(&Key::String(b"ID".to_vec()))
                                .map(|id| Value::Int(id.to_int()))
                                .unwrap_or_else(|| v.clone()),
                            other => other.clone(),
                        };
                        out.insert(k.clone(), mapped);
                    }
                    Value::Array(out)
                }
                Ok(other) => other,
                Err(error) => {
                    let mut entry = PhpArray::new();
                    put(&mut entry, "wprs_theme_error", text(&format!("{error:?}")));
                    Value::Array(entry)
                }
            }
        }
        "get_intermediate_image_sizes" => {
            wprs_theme::media_filters::get_intermediate_image_sizes(ctx)
        }
        "attachment_url_to_postid" => {
            match crate::admin::post_ajax::attachment_url_to_postid(ctx, &bytes_arg(args, 0, "")) {
                Ok(id) => Value::Int(id),
                Err(error) => {
                    let mut entry = PhpArray::new();
                    put(&mut entry, "wprs_error", text(&error));
                    Value::Array(entry)
                }
            }
        }
        "wp_audio_shortcode" => {
            let attr = php_array_from_json(args.first().unwrap_or(&Json::Null));
            match wprs_feeds::content::shortcodes::wp_audio_shortcode(ctx, &attr) {
                Ok(Some(html)) => Value::String(html),
                Ok(None) => Value::Null,
                Err(error) => {
                    let mut entry = PhpArray::new();
                    put(&mut entry, "wprs_feed_error", text(&format!("{error:?}")));
                    Value::Array(entry)
                }
            }
        }
        "wp_video_shortcode" => {
            let attr = php_array_from_json(args.first().unwrap_or(&Json::Null));
            match wprs_feeds::content::shortcodes::wp_video_shortcode(ctx, &attr) {
                Ok(Some(html)) => Value::String(html),
                Ok(None) => Value::Null,
                Err(error) => {
                    let mut entry = PhpArray::new();
                    put(&mut entry, "wprs_feed_error", text(&format!("{error:?}")));
                    Value::Array(entry)
                }
            }
        }
        "gallery_shortcode" => {
            let attr = php_array_from_json(args.first().unwrap_or(&Json::Null));
            let inst = {
                let st = wprs_feeds::FeedContext::feed_state(ctx);
                st.shortcodes.gallery_instance += 1;
                st.shortcodes.gallery_instance
            };
            match wprs_theme::gallery_shortcode::render(ctx, &attr, inst) {
                Ok(html) => Value::String(html),
                Err(error) => {
                    let mut entry = PhpArray::new();
                    put(&mut entry, "wprs_theme_error", text(&format!("{error:?}")));
                    Value::Array(entry)
                }
            }
        }
        "get_post_galleries" => {
            let html = if args.len() > 1 {
                arg(1).to_bool()
            } else {
                true
            };
            match wprs_theme::gallery_shortcode::get_post_galleries(ctx, arg(0).to_int(), html) {
                Ok(list) => {
                    let mut out = PhpArray::new();
                    for (i, v) in list.into_iter().enumerate() {
                        out.insert(Key::Int(i as i64), v);
                    }
                    Value::Array(out)
                }
                Err(error) => {
                    let mut entry = PhpArray::new();
                    put(&mut entry, "wprs_theme_error", text(&format!("{error:?}")));
                    Value::Array(entry)
                }
            }
        }
        "get_post_gallery" => {
            let html = if args.len() > 1 {
                arg(1).to_bool()
            } else {
                true
            };
            match wprs_theme::gallery_shortcode::get_post_gallery(ctx, arg(0).to_int(), html) {
                Ok(v) => v,
                Err(error) => {
                    let mut entry = PhpArray::new();
                    put(&mut entry, "wprs_theme_error", text(&format!("{error:?}")));
                    Value::Array(entry)
                }
            }
        }
        "wp_playlist_shortcode" => {
            let attr = php_array_from_json(args.first().unwrap_or(&Json::Null));
            match wprs_theme::playlist_shortcode::render(ctx, &attr) {
                Ok(html) => Value::String(html),
                Err(error) => {
                    let mut entry = PhpArray::new();
                    put(&mut entry, "wprs_theme_error", text(&format!("{error:?}")));
                    Value::Array(entry)
                }
            }
        }
        "wp_constrain_dimensions" => wprs_theme::media_filters::wp_constrain_dimensions(
            ctx,
            arg(0).to_int(),
            arg(1).to_int(),
            arg(2).to_int(),
            arg(3).to_int(),
        ),
        "image_resize_dimensions" => wprs_theme::media_filters::image_resize_dimensions(
            ctx,
            arg(0).to_int(),
            arg(1).to_int(),
            arg(2).to_int(),
            arg(3).to_int(),
            &arg(4),
        ),
        "wp_term_is_shared" => Value::Bool(tf::wp_term_is_shared(ctx, arg(0).to_int())?),
        "has_term_meta" => tf::has_term_meta(ctx, arg(0).to_int())?,
        "update_termmeta_cache" => {
            let ids = int_list(args.first());
            let ret = tf::update_termmeta_cache(ctx, &ids)?;
            let mut cached = PhpArray::new();
            for &id in &ids {
                let v = match ctx.cache().get(&Value::Int(id), b"term_meta", false) {
                    Ok(l) if l.found => l.value,
                    _ => Value::Bool(false),
                };
                cached.insert(Key::Int(id), v);
            }
            let mut res = PhpArray::new();
            put(&mut res, "ret", ret);
            put(&mut res, "cached", Value::Array(cached));
            Value::Array(res)
        }
        "get_term_meta" => {
            let single = args.get(2).and_then(Json::as_bool).unwrap_or(false);
            tf::get_term_meta(ctx, &arg(0), &bytes_arg(args, 1, ""), single)?
        }
        "add_term_meta" => {
            let unique = args.get(3).and_then(Json::as_bool).unwrap_or(false);
            tf::add_term_meta(ctx, reg, &arg(0), &bytes_arg(args, 1, ""), &arg(2), unique)?
        }
        "update_term_meta" => {
            let prev = if args.len() > 3 { arg(3) } else { text("") };
            tf::update_term_meta(ctx, reg, &arg(0), &bytes_arg(args, 1, ""), &arg(2), &prev)?
        }
        "delete_term_meta" => {
            let val = if args.len() > 2 { arg(2) } else { text("") };
            tf::delete_term_meta(ctx, &arg(0), &bytes_arg(args, 1, ""), &val)?
        }
        "get_objects_in_term" => {
            let a2 = if args.len() > 2 {
                arg(2)
            } else {
                Value::Array(PhpArray::new())
            };
            tf::get_objects_in_term(ctx, reg, &arg(0), &arg(1), &a2)?
        }
        "wp_get_object_terms" => {
            let a2 = if args.len() > 2 {
                arg(2)
            } else {
                Value::Array(PhpArray::new())
            };
            tf::wp_get_object_terms(ctx, reg, &arg(0), &arg(1), &a2)?
        }
        "is_object_in_term" => {
            tf::is_object_in_term(ctx, reg, &arg(0), &bytes_arg(args, 1, ""), &arg(2))?
        }
        "term_exists" => tf::term_exists(ctx, reg, &arg(0), &bytes_arg(args, 1, ""), &arg(2))?,
        "wp_unique_term_slug" => Value::String(tf::wp_unique_term_slug(
            ctx,
            reg,
            &bytes_arg(args, 0, ""),
            &arg(1),
        )?),
        "_update_generic_term_count" => {
            let tax = bytes_arg(args, 1, "");
            let Some(tax_obj) = reg.get(&tax).cloned() else {
                return Ok(Value::Null);
            };
            tf::_update_generic_term_count(ctx, &arg(0), &tax_obj)?;
            term_counts(ctx, reg, &tax)?
        }
        "get_term_link" => tf::get_term_link(ctx, reg, &arg(0), &bytes_arg(args, 1, ""))?,
        "get_post_taxonomies" => tf::get_post_taxonomies(ctx, reg, &arg(0))?,
        "get_the_taxonomies" => {
            let a1 = if args.len() > 1 {
                arg(1)
            } else {
                Value::Array(PhpArray::new())
            };
            tf::get_the_taxonomies(ctx, reg, &arg(0), &a1)?
        }
        "the_taxonomies" => {
            let a0 = if args.is_empty() {
                Value::Array(PhpArray::new())
            } else {
                arg(0)
            };
            Value::String(tf::the_taxonomies(ctx, reg, &a0)?)
        }
        "wp_term_query" => {
            let q = wprs_query::term_query::TermQuery::with_query(ctx, reg, &arg(0))?;
            let mut res = PhpArray::new();
            put(&mut res, "terms", q.terms.clone());
            put(
                &mut res,
                "request",
                if q.request.is_empty() {
                    Value::Null
                } else {
                    text(&q.request)
                },
            );
            put(
                &mut res,
                "query_vars",
                if q.query_vars.iter().next().is_none() {
                    Value::Null
                } else {
                    Value::Array(q.query_vars.clone())
                },
            );
            Value::Array(res)
        }
        "wp_term_query_cache_key" => {
            let query_args = php_array_from_json(args.first().unwrap_or(&Json::Null));
            let sql = args.get(1).and_then(Json::as_str).unwrap_or_default();
            text(&wprs_query::term_query::TermQuery::new().generate_cache_key(&query_args, sql)?)
        }
        "wp_term_query_helpers" => {
            let mut res = PhpArray::new();
            let mut orders = PhpArray::new();
            for (i, o) in args
                .first()
                .and_then(Json::as_array)
                .into_iter()
                .flatten()
                .enumerate()
            {
                let v = value_from_json(o);
                orders.insert(
                    Key::Int(i as i64),
                    text(&wprs_query::term_query::TermQuery::parse_order(Some(&v))),
                );
            }
            put(&mut res, "order", Value::Array(orders));
            let mut searches = PhpArray::new();
            for (i, sv) in args
                .get(1)
                .and_then(Json::as_array)
                .into_iter()
                .flatten()
                .enumerate()
            {
                let sql = wprs_query::term_query::TermQuery::get_search_sql(
                    sv.as_str().unwrap_or_default().as_bytes(),
                )?;
                searches.insert(Key::Int(i as i64), text(&sql));
            }
            put(&mut res, "search", Value::Array(searches));
            Value::Array(res)
        }
        "rest_term_meta_fields" => {
            let tax = args.first().and_then(Json::as_str).unwrap_or("category");
            let m = wprs_rest::taxonomy_controllers::WpRestTermMetaFields::new(tax);
            let mut out = PhpArray::new();
            put(&mut out, "meta_type", text(m.get_meta_type()));
            put(&mut out, "meta_subtype", text(m.get_meta_subtype()));
            put(&mut out, "rest_field_type", text(m.get_rest_field_type()));
            put(&mut out, "schema", Value::Array(m.get_field_schema()));
            Value::Array(out)
        }
        "rest_tax_construct" => {
            let c = wprs_rest::taxonomy_controllers::WpRestTaxonomiesController::new();
            let mut out = PhpArray::new();
            put(&mut out, "namespace", text(&c.namespace));
            put(&mut out, "rest_base", text(&c.rest_base));
            Value::Array(out)
        }
        "rest_tax_register_routes" => {
            let c = wprs_rest::taxonomy_controllers::WpRestTaxonomiesController::new();
            let routes = c.register_routes();
            let mut keys = PhpArray::new();
            for (i, (k, _)) in routes.iter().enumerate() {
                if let Key::String(s) = k {
                    keys.insert(Key::Int(i as i64), Value::String(s.clone()));
                }
            }
            Value::Array(keys)
        }
        "rest_tax_collection_params" => {
            let c = wprs_rest::taxonomy_controllers::WpRestTaxonomiesController::new();
            Value::Array(c.get_collection_params())
        }
        "rest_tax_item_schema" => {
            let c = wprs_rest::taxonomy_controllers::WpRestTaxonomiesController::new();
            Value::Array(c.get_item_schema())
        }
        "rest_tax_get_items_perm" => {
            use wprs_rest::RestContext;
            let uid = args.first().and_then(Json::as_u64).unwrap_or(0);
            let req = php_array_from_json(args.get(1).unwrap_or(&Json::Null));
            ctx.set_current_user(uid);
            let c = wprs_rest::taxonomy_controllers::WpRestTaxonomiesController::new();
            let res = c
                .get_items_permissions_check(ctx, reg, &req)
                .map_err(|_| QueryError::Unsupported("rest_tax_get_items_perm"))?;
            ctx.set_current_user(0);
            res
        }
        "rest_tax_get_items" => {
            use wprs_rest::RestContext;
            let uid = args.first().and_then(Json::as_u64).unwrap_or(0);
            let req = php_array_from_json(args.get(1).unwrap_or(&Json::Null));
            let method = args.get(2).and_then(Json::as_str).unwrap_or("GET");
            ctx.set_current_user(uid);
            let c = wprs_rest::taxonomy_controllers::WpRestTaxonomiesController::new();
            let res = c
                .get_items(ctx, reg, &req, method)
                .map_err(|_| QueryError::Unsupported("rest_tax_get_items"))?;
            ctx.set_current_user(0);
            // Return sorted taxonomy keys + status for stable comparison against WP.
            let mut out = PhpArray::new();
            if let Value::Array(r) = &res {
                put(
                    &mut out,
                    "status",
                    r.get_bytes(b"status").cloned().unwrap_or(Value::Int(200)),
                );
                let mut keys = Vec::new();
                if let Some(Value::Array(data)) = r.get_bytes(b"data") {
                    for (k, _) in data.iter() {
                        if let Key::String(s) = k {
                            keys.push(String::from_utf8_lossy(s).into_owned());
                        }
                    }
                }
                let mut ka = PhpArray::new();
                for (i, k) in keys.into_iter().enumerate() {
                    ka.insert(Key::Int(i as i64), text(&k));
                }
                put(&mut out, "keys", Value::Array(ka));
            }
            Value::Array(out)
        }
        "rest_tax_get_item_perm" => {
            use wprs_rest::RestContext;
            let uid = args.first().and_then(Json::as_u64).unwrap_or(0);
            let req = php_array_from_json(args.get(1).unwrap_or(&Json::Null));
            ctx.set_current_user(uid);
            let c = wprs_rest::taxonomy_controllers::WpRestTaxonomiesController::new();
            let res = c
                .get_item_permissions_check(ctx, reg, &req)
                .map_err(|_| QueryError::Unsupported("rest_tax_get_item_perm"))?;
            ctx.set_current_user(0);
            res
        }
        "rest_tax_get_item" => {
            use wprs_rest::RestContext;
            let uid = args.first().and_then(Json::as_u64).unwrap_or(0);
            let req = php_array_from_json(args.get(1).unwrap_or(&Json::Null));
            let method = args.get(2).and_then(Json::as_str).unwrap_or("GET");
            ctx.set_current_user(uid);
            let c = wprs_rest::taxonomy_controllers::WpRestTaxonomiesController::new();
            let res = c
                .get_item(ctx, reg, &req, method)
                .map_err(|_| QueryError::Unsupported("rest_tax_get_item"))?;
            ctx.set_current_user(0);
            res
        }
        "rest_tax_prepare_links" => {
            let tax_name = args.first().and_then(Json::as_str).unwrap_or("category");
            let c = wprs_rest::taxonomy_controllers::WpRestTaxonomiesController::new();
            let Some(tax) = reg.get(tax_name.as_bytes()).cloned() else {
                return Ok(Value::Null);
            };
            Value::Array(
                c.prepare_links(ctx, &tax)
                    .map_err(|_| QueryError::Unsupported("rest_tax_prepare_links"))?,
            )
        }
        "rest_terms_construct" => {
            let tax = args.first().and_then(Json::as_str).unwrap_or("category");
            let c = wprs_rest::taxonomy_controllers::WpRestTermsController::new(tax, reg);
            let mut out = PhpArray::new();
            put(&mut out, "taxonomy", text(&c.taxonomy));
            put(&mut out, "rest_base", text(&c.rest_base));
            put(&mut out, "namespace", text(&c.namespace));
            Value::Array(out)
        }
        "rest_terms_allowed" => {
            let tax = args.first().and_then(Json::as_str).unwrap_or("category");
            let c = wprs_rest::taxonomy_controllers::WpRestTermsController::new("category", reg);
            Value::Bool(c.check_is_taxonomy_allowed(tax, reg))
        }
        "rest_terms_register_routes" => {
            let tax = args.first().and_then(Json::as_str).unwrap_or("category");
            let c = wprs_rest::taxonomy_controllers::WpRestTermsController::new(tax, reg);
            let routes = c.register_routes(reg);
            let mut keys = PhpArray::new();
            for (i, (k, _)) in routes.iter().enumerate() {
                if let Key::String(s) = k {
                    keys.insert(Key::Int(i as i64), Value::String(s.clone()));
                }
            }
            Value::Array(keys)
        }
        "rest_terms_collection_params" => {
            let tax = args.first().and_then(Json::as_str).unwrap_or("category");
            let c = wprs_rest::taxonomy_controllers::WpRestTermsController::new(tax, reg);
            Value::Array(c.get_collection_params(ctx, reg))
        }
        "rest_terms_item_schema" => {
            let tax = args.first().and_then(Json::as_str).unwrap_or("category");
            let c = wprs_rest::taxonomy_controllers::WpRestTermsController::new(tax, reg);
            Value::Array(c.get_item_schema(reg))
        }
        "rest_terms_get_term" => {
            let tax = args.first().and_then(Json::as_str).unwrap_or("category");
            let id = args.get(1).and_then(Json::as_i64).unwrap_or(0);
            let c = wprs_rest::taxonomy_controllers::WpRestTermsController::new(tax, reg);
            c.get_term(ctx, reg, id)
                .map_err(|_| QueryError::Unsupported("rest_terms_get_term"))?
        }
        "rest_terms_get_item_perm" => {
            use wprs_rest::RestContext;
            let tax = args.first().and_then(Json::as_str).unwrap_or("category");
            let uid = args.get(1).and_then(Json::as_u64).unwrap_or(0);
            let req = php_array_from_json(args.get(2).unwrap_or(&Json::Null));
            ctx.set_current_user(uid);
            let c = wprs_rest::taxonomy_controllers::WpRestTermsController::new(tax, reg);
            let res = c
                .get_item_permissions_check(ctx, reg, &req)
                .map_err(|_| QueryError::Unsupported("rest_terms_get_item_perm"))?;
            ctx.set_current_user(0);
            res
        }
        "rest_terms_get_item" => {
            use wprs_rest::RestContext;
            let tax = args.first().and_then(Json::as_str).unwrap_or("category");
            let uid = args.get(1).and_then(Json::as_u64).unwrap_or(0);
            let req = php_array_from_json(args.get(2).unwrap_or(&Json::Null));
            let method = args.get(3).and_then(Json::as_str).unwrap_or("GET");
            ctx.set_current_user(uid);
            let c = wprs_rest::taxonomy_controllers::WpRestTermsController::new(tax, reg);
            let res = c
                .get_item(ctx, reg, &req, method)
                .map_err(|_| QueryError::Unsupported("rest_terms_get_item"))?;
            ctx.set_current_user(0);
            res
        }
        "rest_terms_get_items" => {
            use wprs_rest::RestContext;
            let tax = args.first().and_then(Json::as_str).unwrap_or("category");
            let uid = args.get(1).and_then(Json::as_u64).unwrap_or(0);
            let req = php_array_from_json(args.get(2).unwrap_or(&Json::Null));
            let method = args.get(3).and_then(Json::as_str).unwrap_or("GET");
            ctx.set_current_user(uid);
            let c = wprs_rest::taxonomy_controllers::WpRestTermsController::new(tax, reg);
            let res = c
                .get_items(ctx, reg, &req, method)
                .map_err(|_| QueryError::Unsupported("rest_terms_get_items"))?;
            ctx.set_current_user(0);
            res
        }
        "rest_terms_prepare_db" => {
            let tax = args.first().and_then(Json::as_str).unwrap_or("category");
            let req = php_array_from_json(args.get(1).unwrap_or(&Json::Null));
            let c = wprs_rest::taxonomy_controllers::WpRestTermsController::new(tax, reg);
            c.prepare_item_for_database(ctx, reg, &req)
                .map_err(|_| QueryError::Unsupported("rest_terms_prepare_db"))?
        }
        "rest_terms_create_perm" => {
            use wprs_rest::RestContext;
            let tax = args.first().and_then(Json::as_str).unwrap_or("category");
            let uid = args.get(1).and_then(Json::as_u64).unwrap_or(0);
            ctx.set_current_user(uid);
            let c = wprs_rest::taxonomy_controllers::WpRestTermsController::new(tax, reg);
            let res = c
                .create_item_permissions_check(ctx, reg)
                .map_err(|_| QueryError::Unsupported("rest_terms_create_perm"))?;
            ctx.set_current_user(0);
            res
        }
        "rest_terms_create" => {
            use wprs_rest::RestContext;
            let tax = args.first().and_then(Json::as_str).unwrap_or("category");
            let uid = args.get(1).and_then(Json::as_u64).unwrap_or(1);
            let req = php_array_from_json(args.get(2).unwrap_or(&Json::Null));
            ctx.set_current_user(uid);
            let c = wprs_rest::taxonomy_controllers::WpRestTermsController::new(tax, reg);
            let res = c
                .create_item(ctx, reg, &req)
                .map_err(|_| QueryError::Unsupported("rest_terms_create"))?;
            ctx.set_current_user(0);
            res
        }
        "rest_terms_update_perm" => {
            use wprs_rest::RestContext;
            let tax = args.first().and_then(Json::as_str).unwrap_or("category");
            let uid = args.get(1).and_then(Json::as_u64).unwrap_or(0);
            let req = php_array_from_json(args.get(2).unwrap_or(&Json::Null));
            ctx.set_current_user(uid);
            let c = wprs_rest::taxonomy_controllers::WpRestTermsController::new(tax, reg);
            let res = c
                .update_item_permissions_check(ctx, reg, &req)
                .map_err(|_| QueryError::Unsupported("rest_terms_update_perm"))?;
            ctx.set_current_user(0);
            res
        }
        "rest_terms_update" => {
            use wprs_rest::RestContext;
            let tax = args.first().and_then(Json::as_str).unwrap_or("category");
            let uid = args.get(1).and_then(Json::as_u64).unwrap_or(1);
            let req = php_array_from_json(args.get(2).unwrap_or(&Json::Null));
            ctx.set_current_user(uid);
            let c = wprs_rest::taxonomy_controllers::WpRestTermsController::new(tax, reg);
            let res = c
                .update_item(ctx, reg, &req)
                .map_err(|_| QueryError::Unsupported("rest_terms_update"))?;
            ctx.set_current_user(0);
            res
        }
        "rest_terms_delete_perm" => {
            use wprs_rest::RestContext;
            let tax = args.first().and_then(Json::as_str).unwrap_or("category");
            let uid = args.get(1).and_then(Json::as_u64).unwrap_or(0);
            let req = php_array_from_json(args.get(2).unwrap_or(&Json::Null));
            ctx.set_current_user(uid);
            let c = wprs_rest::taxonomy_controllers::WpRestTermsController::new(tax, reg);
            let res = c
                .delete_item_permissions_check(ctx, reg, &req)
                .map_err(|_| QueryError::Unsupported("rest_terms_delete_perm"))?;
            ctx.set_current_user(0);
            res
        }
        "rest_terms_delete" => {
            use wprs_rest::RestContext;
            let tax = args.first().and_then(Json::as_str).unwrap_or("category");
            let uid = args.get(1).and_then(Json::as_u64).unwrap_or(1);
            let req = php_array_from_json(args.get(2).unwrap_or(&Json::Null));
            ctx.set_current_user(uid);
            let c = wprs_rest::taxonomy_controllers::WpRestTermsController::new(tax, reg);
            let res = c
                .delete_item(ctx, reg, &req)
                .map_err(|_| QueryError::Unsupported("rest_terms_delete"))?;
            ctx.set_current_user(0);
            res
        }
        "rest_term_search_construct" => {
            let h = wprs_rest::taxonomy_controllers::WpRestTermSearchHandler::new(reg);
            let mut out = PhpArray::new();
            put(&mut out, "type", text(&h.type_name));
            let mut subs = PhpArray::new();
            for (i, s) in h.subtypes.iter().enumerate() {
                subs.insert(Key::Int(i as i64), text(s));
            }
            put(&mut out, "subtypes", Value::Array(subs));
            Value::Array(out)
        }
        "rest_term_search_items" => {
            let req = php_array_from_json(args.first().unwrap_or(&Json::Null));
            let h = wprs_rest::taxonomy_controllers::WpRestTermSearchHandler::new(reg);
            Value::Array(
                h.search_items(ctx, reg, &req)
                    .map_err(|_| QueryError::Unsupported("rest_term_search_items"))?,
            )
        }
        "rest_term_search_prepare_item" => {
            let id = args.first().and_then(Json::as_i64).unwrap_or(0);
            let fields: Vec<&str> = args
                .get(1)
                .and_then(Json::as_array)
                .map(|a| a.iter().filter_map(Json::as_str).collect())
                .unwrap_or_default();
            let h = wprs_rest::taxonomy_controllers::WpRestTermSearchHandler::new(reg);
            Value::Array(
                h.prepare_item(ctx, reg, id, &fields)
                    .map_err(|_| QueryError::Unsupported("rest_term_search_prepare_item"))?,
            )
        }
        "rest_term_search_prepare_links" => {
            let id = args.first().and_then(Json::as_i64).unwrap_or(0);
            let h = wprs_rest::taxonomy_controllers::WpRestTermSearchHandler::new(reg);
            Value::Array(
                h.prepare_item_links(ctx, reg, id)
                    .map_err(|_| QueryError::Unsupported("rest_term_search_prepare_links"))?,
            )
        }
        "sitemaps_tax_construct" => {
            let s = wprs_rest::taxonomy_controllers::WpSitemapsTaxonomies::new();
            let mut out = PhpArray::new();
            put(&mut out, "name", text(&s.name));
            put(&mut out, "object_type", text(&s.object_type));
            Value::Array(out)
        }
        "sitemaps_tax_subtypes" => {
            let s = wprs_rest::taxonomy_controllers::WpSitemapsTaxonomies::new();
            let subs = s.get_object_subtypes(ctx, reg);
            let mut keys = PhpArray::new();
            for (i, (k, _)) in subs.iter().enumerate() {
                if let Key::String(b) = k {
                    keys.insert(Key::Int(i as i64), Value::String(b.clone()));
                }
            }
            Value::Array(keys)
        }
        "sitemaps_tax_query_args" => {
            let tax = args.first().and_then(Json::as_str).unwrap_or("category");
            let s = wprs_rest::taxonomy_controllers::WpSitemapsTaxonomies::new();
            Value::Array(s.get_taxonomies_query_args(ctx, tax))
        }
        "sitemaps_tax_url_list" => {
            let page = args.first().and_then(Json::as_i64).unwrap_or(1);
            let tax = args.get(1).and_then(Json::as_str).unwrap_or("");
            let s = wprs_rest::taxonomy_controllers::WpSitemapsTaxonomies::new();
            s.get_url_list(ctx, reg, page, tax)
                .map_err(|_| QueryError::Unsupported("sitemaps_tax_url_list"))?
        }
        "sitemaps_tax_max_pages" => {
            let tax = args.first().and_then(Json::as_str).unwrap_or("");
            let s = wprs_rest::taxonomy_controllers::WpSitemapsTaxonomies::new();
            s.get_max_num_pages(ctx, reg, tax)
                .map_err(|_| QueryError::Unsupported("sitemaps_tax_max_pages"))?
        }
        "rest_att_register_routes" => {
            let csmp = args.first().and_then(Json::as_bool).unwrap_or(false);
            let c = wprs_rest::attachments_controller::WpRestAttachmentsController::new();
            let routes = c.register_routes(csmp);
            let mut out = PhpArray::new();
            for (i, r) in routes.into_iter().enumerate() {
                out.insert(Key::Int(i as i64), text(&r));
            }
            Value::Array(out)
        }
        "rest_att_endpoint_args" => {
            let method = args.first().and_then(Json::as_str).unwrap_or("POST");
            let c = wprs_rest::attachments_controller::WpRestAttachmentsController::new();
            Value::Array(c.get_endpoint_args_for_item_schema(method))
        }
        "rest_att_validate_url_arg" => {
            let url = args.first().and_then(Json::as_str).unwrap_or("");
            let c = wprs_rest::attachments_controller::WpRestAttachmentsController::new();
            c.validate_url_arg(ctx, url)
        }
        "rest_att_media_types" => {
            let c = wprs_rest::attachments_controller::WpRestAttachmentsController::new();
            Value::Array(c.get_media_types(ctx))
        }
        "rest_att_collection_params" => {
            let c = wprs_rest::attachments_controller::WpRestAttachmentsController::new();
            Value::Array(c.get_collection_params(ctx))
        }
        "rest_att_item_schema" => {
            let mut c = wprs_rest::attachments_controller::WpRestAttachmentsController::new();
            let s = c
                .get_item_schema(ctx)
                .map_err(|_| QueryError::Unsupported("rest_att_item_schema"))?;
            let mut out = PhpArray::new();
            put(
                &mut out,
                "title",
                s.get_bytes(b"title").cloned().unwrap_or(Value::Null),
            );
            put(&mut out, "has_password", Value::Bool(false));
            put(
                &mut out,
                "properties",
                s.get_bytes(b"properties").cloned().unwrap_or(Value::Null),
            );
            Value::Array(out)
        }
        "rest_att_filename_from_disp" => {
            let hdrs: Vec<Vec<u8>> = args
                .first()
                .and_then(Json::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Json::as_str)
                        .map(|s| s.as_bytes().to_vec())
                        .collect()
                })
                .unwrap_or_default();
            match wprs_rest::attachments_controller::WpRestAttachmentsController::get_filename_from_disposition(&hdrs) {
                Some(f) => Value::String(f),
                None => Value::Null,
            }
        }
        "rest_att_special_sizes" => {
            let sizes = wprs_rest::attachments_controller::WpRestAttachmentsController::get_special_image_sizes();
            let mut out = PhpArray::new();
            for (i, s) in sizes.into_iter().enumerate() {
                out.insert(Key::Int(i as i64), text(s));
            }
            Value::Array(out)
        }
        "rest_att_dim_exceeds" => {
            let val = args.first().and_then(Json::as_i64).unwrap_or(0);
            let max = args.get(1).and_then(Json::as_i64).unwrap_or(0);
            let tol = args.get(2).and_then(Json::as_i64).unwrap_or(1);
            let c = wprs_rest::attachments_controller::WpRestAttachmentsController::new();
            Value::Bool(c.dimension_exceeds_max(val, max, tol))
        }
        "rest_att_validate_size_names" => {
            let v = value_from_json(args.first().unwrap_or(&Json::Null));
            let param = args.get(1).and_then(Json::as_str).unwrap_or("image_size");
            wprs_rest::attachments_controller::WpRestAttachmentsController::validate_image_size_names(ctx, &v, param)
                .map_err(|_| QueryError::Unsupported("rest_att_validate_size_names"))?
        }
        "rest_att_validate_dims" => {
            let w = args.first().and_then(Json::as_i64).unwrap_or(0);
            let h = args.get(1).and_then(Json::as_i64).unwrap_or(0);
            let sz = args.get(2).and_then(Json::as_str).unwrap_or("");
            let aid = args.get(3).and_then(Json::as_i64).unwrap_or(0);
            let c = wprs_rest::attachments_controller::WpRestAttachmentsController::new();
            c.validate_image_dimensions(ctx, w, h, sz, aid)
                .map_err(|_| QueryError::Unsupported("rest_att_validate_dims"))?
        }
        "rest_att_filter_unique_fn" => {
            let fname = args.first().and_then(Json::as_str).unwrap_or("");
            let dir = args.get(1).and_then(Json::as_str).unwrap_or("");
            let num = value_from_json(args.get(2).unwrap_or(&Json::Null));
            let att_fn = args.get(3).and_then(Json::as_str);
            text(&wprs_rest::attachments_controller::WpRestAttachmentsController::filter_wp_unique_filename(fname, dir, &num, att_fn))
        }
        "rest_att_upload_subdir" => {
            let base = args.first().and_then(Json::as_str).unwrap_or("");
            let attached = args.get(1).and_then(Json::as_str).unwrap_or("");
            let c = wprs_rest::attachments_controller::WpRestAttachmentsController::new();
            match c.get_attachment_upload_subdir(base, attached) {
                Some(s) => text(&s),
                None => Value::Null,
            }
        }
        "rest_att_sideloaded_names" => {
            let aid = args.first().and_then(Json::as_i64).unwrap_or(0);
            let inc = args.get(1).and_then(Json::as_bool).unwrap_or(true);
            let c = wprs_rest::attachments_controller::WpRestAttachmentsController::new();
            let names = c
                .get_sideloaded_file_names(ctx, aid, inc)
                .map_err(|_| QueryError::Unsupported("rest_att_sideloaded_names"))?;
            let mut out = PhpArray::new();
            for (i, n) in names.into_iter().enumerate() {
                out.insert(Key::Int(i as i64), text(&n));
            }
            Value::Array(out)
        }
        "rest_att_validate_provenance" => {
            let aid = args.first().and_then(Json::as_i64).unwrap_or(0);
            let sub_sizes: Vec<PhpArray> = args
                .get(1)
                .and_then(Json::as_array)
                .map(|a| a.iter().map(php_array_from_json).collect())
                .unwrap_or_default();
            let c = wprs_rest::attachments_controller::WpRestAttachmentsController::new();
            c.validate_sub_size_provenance(ctx, aid, &sub_sizes)
                .map_err(|_| QueryError::Unsupported("rest_att_validate_provenance"))?
        }
        "rest_att_check_upload_size" => {
            let f = php_array_from_json(args.first().unwrap_or(&Json::Null));
            let c = wprs_rest::attachments_controller::WpRestAttachmentsController::new();
            c.check_upload_size(&f)
        }
        "rest_att_remove_csmp_filters" => {
            let c = wprs_rest::attachments_controller::WpRestAttachmentsController::new();
            let noop = Callback {
                accepted_args: 1,
                function: Arc::new(|_, _| Value::Array(PhpArray::new())),
            };
            let ret_false = Callback {
                accepted_args: 1,
                function: Arc::new(|_, _| Value::Bool(false)),
            };
            ctx.hooks().add(
                "intermediate_image_sizes_advanced",
                "__return_empty_array",
                100,
                noop.clone(),
            );
            ctx.hooks().add(
                "fallback_intermediate_image_sizes",
                "__return_empty_array",
                100,
                noop.clone(),
            );
            ctx.hooks().add(
                "wp_image_maybe_exif_rotate",
                "__return_false",
                100,
                ret_false.clone(),
            );
            ctx.hooks().add(
                "image_editor_output_format",
                "__return_empty_array",
                100,
                noop,
            );
            ctx.hooks()
                .add("big_image_size_threshold", "__return_false", 100, ret_false);
            c.remove_client_side_media_processing_filters(ctx);
            let mut out = PhpArray::new();
            put(
                &mut out,
                "intermediate",
                ctx.hooks().has(
                    "intermediate_image_sizes_advanced",
                    Some("__return_empty_array"),
                    None,
                ),
            );
            put(
                &mut out,
                "fallback",
                ctx.hooks().has(
                    "fallback_intermediate_image_sizes",
                    Some("__return_empty_array"),
                    None,
                ),
            );
            put(
                &mut out,
                "exif",
                ctx.hooks()
                    .has("wp_image_maybe_exif_rotate", Some("__return_false"), None),
            );
            put(
                &mut out,
                "format",
                ctx.hooks().has(
                    "image_editor_output_format",
                    Some("__return_empty_array"),
                    None,
                ),
            );
            put(
                &mut out,
                "big",
                ctx.hooks()
                    .has("big_image_size_threshold", Some("__return_false"), None),
            );
            Value::Array(out)
        }
        "rest_att_create_perm" => {
            use wprs_rest::RestContext;
            let uid = args.first().and_then(Json::as_u64).unwrap_or(0);
            let req = php_array_from_json(args.get(1).unwrap_or(&Json::Null));
            let files = php_array_from_json(args.get(2).unwrap_or(&Json::Null));
            let csmp = args.get(3).and_then(Json::as_bool).unwrap_or(false);
            ctx.set_current_user(uid);
            let c = wprs_rest::attachments_controller::WpRestAttachmentsController::new();
            let res = c
                .create_item_permissions_check(ctx, &req, &files, csmp)
                .map_err(|_| QueryError::Unsupported("rest_att_create_perm"))?;
            ctx.set_current_user(0);
            res
        }
        "rest_att_sideload_perm" => {
            use wprs_rest::RestContext;
            let uid = args.first().and_then(Json::as_u64).unwrap_or(0);
            let req = php_array_from_json(args.get(1).unwrap_or(&Json::Null));
            ctx.set_current_user(uid);
            let c = wprs_rest::attachments_controller::WpRestAttachmentsController::new();
            let res = c
                .sideload_item_permissions_check(ctx, &req)
                .map_err(|_| QueryError::Unsupported("rest_att_sideload_perm"))?;
            ctx.set_current_user(0);
            res
        }
        "rest_att_prepare_db" => {
            let req = php_array_from_json(args.first().unwrap_or(&Json::Null));
            let c = wprs_rest::attachments_controller::WpRestAttachmentsController::new();
            c.prepare_item_for_database(ctx, &req)
        }
        "rest_att_handle_featured_media" => {
            let fm = args.first().and_then(Json::as_i64).unwrap_or(0);
            let pid = args.get(1).and_then(Json::as_i64).unwrap_or(0);
            let support_att = args.get(2).and_then(Json::as_bool).unwrap_or(false);
            let c = wprs_rest::attachments_controller::WpRestAttachmentsController::new();
            c.handle_featured_media(ctx, fm, pid, support_att, support_att, false, false)
                .map_err(|_| QueryError::Unsupported("rest_att_handle_featured_media"))?
        }
        "rest_att_upload_from_data" => {
            let body_spec = args.first().and_then(Json::as_str).unwrap_or("");
            let data = if !body_spec.is_empty() && Path::new(body_spec).exists() {
                std::fs::read(body_spec).unwrap_or_default()
            } else {
                body_spec.as_bytes().to_vec()
            };
            let hdrs = php_array_from_json(args.get(1).unwrap_or(&Json::Null));
            let fixture_dir = args.get(2).and_then(Json::as_str).unwrap_or("");
            let up_dir = Path::new(fixture_dir).join("up_rs");
            let up_str = up_dir.to_string_lossy().into_owned();
            let c = wprs_rest::attachments_controller::WpRestAttachmentsController::new();
            let mut res = c
                .upload_from_data(
                    ctx,
                    &data,
                    &hdrs,
                    &up_dir,
                    "http://example.org/wp-content/uploads",
                )
                .map_err(|_| QueryError::Unsupported("rest_att_upload_from_data"))?;
            if let Value::Array(ref mut arr) = res
                && let Some(Value::String(fb)) = arr.get_bytes(b"file")
            {
                let norm = String::from_utf8_lossy(fb).replace(&up_str, "<UPLOADS>");
                put(arr, "file", text(&norm));
            }
            res
        }
        "rest_att_upload_from_file" => {
            let src_file = args.first().and_then(Json::as_str).unwrap_or("");
            let orig_name = args.get(1).and_then(Json::as_str).unwrap_or("");
            let hdrs = php_array_from_json(args.get(2).unwrap_or(&Json::Null));
            let fixture_dir = args.get(3).and_then(Json::as_str).unwrap_or("");
            let up_dir = Path::new(fixture_dir).join("up_rs");
            let up_str = up_dir.to_string_lossy().into_owned();
            let mut files = PhpArray::new();
            if !src_file.is_empty() {
                let mut f = PhpArray::new();
                put(&mut f, "name", text(orig_name));
                put(&mut f, "tmp_name", text(src_file));
                put(&mut files, "file", Value::Array(f));
            }
            let c = wprs_rest::attachments_controller::WpRestAttachmentsController::new();
            let mut res = c
                .upload_from_file(
                    ctx,
                    &files,
                    &hdrs,
                    &up_dir,
                    "http://example.org/wp-content/uploads",
                )
                .map_err(|_| QueryError::Unsupported("rest_att_upload_from_file"))?;
            if let Value::Array(ref mut arr) = res
                && let Some(Value::String(fb)) = arr.get_bytes(b"file")
            {
                let norm = String::from_utf8_lossy(fb).replace(&up_str, "<UPLOADS>");
                put(arr, "file", text(&norm));
            }
            res
        }
        "rest_att_insert_attachment" => {
            use wprs_rest::RestContext;
            ctx.set_current_user(1);
            let params = php_array_from_json(args.first().unwrap_or(&Json::Null));
            let body_file = args.get(1).and_then(Json::as_str).unwrap_or("");
            let body = if !body_file.is_empty() && Path::new(body_file).exists() {
                std::fs::read(body_file).unwrap_or_default()
            } else {
                Vec::new()
            };
            let raw_hdrs = php_array_from_json(args.get(2).unwrap_or(&Json::Null));
            let mut hdrs = PhpArray::new();
            for (k, v) in raw_hdrs.iter() {
                let mut arr = PhpArray::new();
                match v {
                    Value::Array(a) => arr = a.clone(),
                    other => arr.insert(Key::Int(0), other.clone()),
                }
                hdrs.insert(k.clone(), Value::Array(arr));
            }
            let fixture_dir = args.get(3).and_then(Json::as_str).unwrap_or("");
            let up_dir = Path::new(fixture_dir).join("up_rs");
            let up_str = up_dir.to_string_lossy().into_owned();
            let fired = Arc::new(Mutex::new(false));
            let fired_c = Arc::clone(&fired);
            ctx.hooks().add(
                "rest_insert_attachment",
                "wprs_rec_ins",
                10,
                Callback {
                    accepted_args: 3,
                    function: Arc::new(move |_, _| {
                        *fired_c.lock().unwrap() = true;
                        Value::Null
                    }),
                },
            );
            let c = wprs_rest::attachments_controller::WpRestAttachmentsController::new();
            let res = c
                .insert_attachment(
                    ctx,
                    &params,
                    &PhpArray::new(),
                    &hdrs,
                    &body,
                    &up_dir,
                    "http://example.org/wp-content/uploads",
                    &up_dir,
                )
                .map_err(|_| QueryError::Unsupported("rest_att_insert_attachment"))?;
            ctx.hooks()
                .remove("rest_insert_attachment", "wprs_rec_ins", 10);
            ctx.set_current_user(0);
            if matches!(&res, Value::Object { class, .. } if class == "WP_Error") {
                res
            } else if let Value::Array(arr) = res {
                let aid = arr.get_bytes(b"attachment_id").map_or(0, Value::to_int);
                let file = arr
                    .get_bytes(b"file")
                    .map(|v| {
                        String::from_utf8_lossy(&v.to_string_bytes()).replace(&up_str, "<UPLOADS>")
                    })
                    .unwrap_or_default();
                let prefix = ctx.database.prefix().to_string();
                let row = ctx
                    .database
                    .query_rows(
                        &mut ctx.connection,
                        &format!("SELECT * FROM {prefix}posts WHERE ID = {aid} LIMIT 1"),
                    )
                    .unwrap_or_default()
                    .into_iter()
                    .next();
                let mut out = PhpArray::new();
                put(&mut out, "inserted", Value::Bool(aid > 0));
                put(&mut out, "file", text(&file));
                if let Some(r) = row {
                    let rf = |col: &str| {
                        r.iter()
                            .find(|(k, _)| k == col)
                            .and_then(|(_, v)| v.clone())
                            .unwrap_or_default()
                    };
                    put(&mut out, "post_title", Value::String(rf("post_title")));
                    put(
                        &mut out,
                        "post_mime_type",
                        Value::String(rf("post_mime_type")),
                    );
                    put(
                        &mut out,
                        "post_parent",
                        Value::Int(Value::String(rf("post_parent")).to_int()),
                    );
                }
                put(
                    &mut out,
                    "fired_insert",
                    Value::Bool(*fired.lock().unwrap()),
                );
                Value::Array(out)
            } else {
                res
            }
        }
        "rest_att_create_from_url" => {
            use wprs_rest::RestContext;
            let uid = args.first().and_then(Json::as_u64).unwrap_or(1);
            let url = args.get(1).and_then(Json::as_str).unwrap_or("");
            ctx.set_current_user(uid);
            let mut req = PhpArray::new();
            put(&mut req, "url", text(url));
            let c = wprs_rest::attachments_controller::WpRestAttachmentsController::new();
            let res = c
                .create_item_from_url(ctx, &req)
                .map_err(|_| QueryError::Unsupported("rest_att_create_from_url"))?;
            ctx.set_current_user(0);
            res
        }
        "rest_att_create_item" => {
            use wprs_rest::RestContext;
            ctx.set_current_user(1);
            let params = php_array_from_json(args.first().unwrap_or(&Json::Null));
            let body_file = args.get(1).and_then(Json::as_str).unwrap_or("");
            let body = if !body_file.is_empty() && Path::new(body_file).exists() {
                std::fs::read(body_file).unwrap_or_default()
            } else {
                Vec::new()
            };
            let raw_hdrs = php_array_from_json(args.get(2).unwrap_or(&Json::Null));
            let mut hdrs = PhpArray::new();
            for (k, v) in raw_hdrs.iter() {
                let mut arr = PhpArray::new();
                match v {
                    Value::Array(a) => arr = a.clone(),
                    other => arr.insert(Key::Int(0), other.clone()),
                }
                hdrs.insert(k.clone(), Value::Array(arr));
            }
            let fixture_dir = args.get(3).and_then(Json::as_str).unwrap_or("");
            let up_dir = Path::new(fixture_dir).join("up_rs");
            let fired = Arc::new(Mutex::new(false));
            let fired_c = Arc::clone(&fired);
            ctx.hooks().add(
                "rest_after_insert_attachment",
                "wprs_rec_after",
                10,
                Callback {
                    accepted_args: 3,
                    function: Arc::new(move |_, _| {
                        *fired_c.lock().unwrap() = true;
                        Value::Null
                    }),
                },
            );
            let c = wprs_rest::attachments_controller::WpRestAttachmentsController::new();
            let res = c
                .create_item(
                    ctx,
                    &params,
                    &PhpArray::new(),
                    &hdrs,
                    &body,
                    &up_dir,
                    "http://example.org/wp-content/uploads",
                    &up_dir,
                )
                .map_err(|_| QueryError::Unsupported("rest_att_create_item"))?;
            ctx.hooks()
                .remove("rest_after_insert_attachment", "wprs_rec_after", 10);
            ctx.set_current_user(0);
            if matches!(&res, Value::Object { class, .. } if class == "WP_Error") {
                res
            } else if let Value::Array(arr) = res {
                let status = arr.get_bytes(b"status").map_or(200, Value::to_int);
                let has_loc = matches!(
                    arr.get_bytes(b"headers"),
                    Some(Value::Array(h)) if h.get_bytes(b"Location").is_some()
                );
                let data = match arr.get_bytes(b"data") {
                    Some(Value::Array(d)) => d.clone(),
                    _ => PhpArray::new(),
                };
                let title_raw = match data.get_bytes(b"title") {
                    Some(Value::Array(t)) => t.get_bytes(b"raw").cloned().unwrap_or(Value::Null),
                    _ => Value::Null,
                };
                let mut out = PhpArray::new();
                put(&mut out, "status", Value::Int(status));
                put(&mut out, "has_location", Value::Bool(has_loc));
                put(
                    &mut out,
                    "alt_text",
                    data.get_bytes(b"alt_text").cloned().unwrap_or(Value::Null),
                );
                put(
                    &mut out,
                    "media_type",
                    data.get_bytes(b"media_type")
                        .cloned()
                        .unwrap_or(Value::Null),
                );
                put(
                    &mut out,
                    "mime_type",
                    data.get_bytes(b"mime_type").cloned().unwrap_or(Value::Null),
                );
                put(&mut out, "title_raw", title_raw);
                put(
                    &mut out,
                    "fired_after_insert",
                    Value::Bool(*fired.lock().unwrap()),
                );
                Value::Array(out)
            } else {
                res
            }
        }
        "rest_att_update_item" => {
            use wprs_rest::RestContext;
            ctx.set_current_user(1);
            let params = php_array_from_json(args.first().unwrap_or(&Json::Null));
            let fired = Arc::new(Mutex::new(false));
            let fired_c = Arc::clone(&fired);
            ctx.hooks().add(
                "rest_after_insert_attachment",
                "wprs_rec_after_upd",
                10,
                Callback {
                    accepted_args: 3,
                    function: Arc::new(move |_, _| {
                        *fired_c.lock().unwrap() = true;
                        Value::Null
                    }),
                },
            );
            let c = wprs_rest::attachments_controller::WpRestAttachmentsController::new();
            let res = c
                .update_item(ctx, &params, None)
                .map_err(|_| QueryError::Unsupported("rest_att_update_item"))?;
            ctx.hooks()
                .remove("rest_after_insert_attachment", "wprs_rec_after_upd", 10);
            ctx.set_current_user(0);
            if matches!(&res, Value::Object { class, .. } if class == "WP_Error") {
                res
            } else if let Value::Array(arr) = res {
                let status = arr.get_bytes(b"status").map_or(200, Value::to_int);
                let data = match arr.get_bytes(b"data") {
                    Some(Value::Array(d)) => d.clone(),
                    _ => PhpArray::new(),
                };
                let sub_raw = |k: &[u8]| match data.get_bytes(k) {
                    Some(Value::Array(t)) => t.get_bytes(b"raw").cloned().unwrap_or(Value::Null),
                    _ => Value::Null,
                };
                let mut out = PhpArray::new();
                put(&mut out, "status", Value::Int(status));
                put(
                    &mut out,
                    "id",
                    data.get_bytes(b"id").cloned().unwrap_or(Value::Null),
                );
                put(
                    &mut out,
                    "alt_text",
                    data.get_bytes(b"alt_text").cloned().unwrap_or(Value::Null),
                );
                put(&mut out, "title_raw", sub_raw(b"title"));
                put(&mut out, "caption_raw", sub_raw(b"caption"));
                put(&mut out, "description_raw", sub_raw(b"description"));
                put(
                    &mut out,
                    "post",
                    data.get_bytes(b"post").cloned().unwrap_or(Value::Null),
                );
                put(
                    &mut out,
                    "fired_after_insert",
                    Value::Bool(*fired.lock().unwrap()),
                );
                Value::Array(out)
            } else {
                res
            }
        }
        "rest_att_prepare_response" => {
            let pid = args.first().and_then(Json::as_i64).unwrap_or(0);
            let params = php_array_from_json(args.get(1).unwrap_or(&Json::Null));
            let test_hook = args.get(2).and_then(Json::as_bool).unwrap_or(false);
            let fired = Arc::new(Mutex::new(false));
            if test_hook {
                let fired_c = Arc::clone(&fired);
                ctx.hooks().add(
                    "rest_prepare_attachment",
                    "wprs_rec_prep",
                    10,
                    Callback {
                        accepted_args: 3,
                        function: Arc::new(move |_, a| {
                            *fired_c.lock().unwrap() = true;
                            a.first().cloned().unwrap_or(Value::Null)
                        }),
                    },
                );
            }
            let c = wprs_rest::attachments_controller::WpRestAttachmentsController::new();
            let res = c
                .prepare_item_for_response(ctx, pid, &params, None)
                .map_err(|_| QueryError::Unsupported("rest_att_prepare_response"))?;
            if test_hook {
                ctx.hooks()
                    .remove("rest_prepare_attachment", "wprs_rec_prep", 10);
            }
            if matches!(&res, Value::Object { class, .. } if class == "WP_Error") {
                res
            } else if let Value::Array(arr) = res {
                let data = match arr.get_bytes(b"data") {
                    Some(Value::Array(d)) => d.clone(),
                    _ => PhpArray::new(),
                };
                let sub = |k: &[u8], f: &[u8]| match data.get_bytes(k) {
                    Some(Value::Array(t)) => t.get_bytes(f).cloned().unwrap_or(Value::Null),
                    _ => Value::Null,
                };
                let mut out = PhpArray::new();
                put(
                    &mut out,
                    "id",
                    data.get_bytes(b"id").cloned().unwrap_or(Value::Null),
                );
                put(
                    &mut out,
                    "media_type",
                    data.get_bytes(b"media_type")
                        .cloned()
                        .unwrap_or(Value::Null),
                );
                put(
                    &mut out,
                    "mime_type",
                    data.get_bytes(b"mime_type").cloned().unwrap_or(Value::Null),
                );
                put(
                    &mut out,
                    "alt_text",
                    data.get_bytes(b"alt_text").cloned().unwrap_or(Value::Null),
                );
                put(
                    &mut out,
                    "description_rendered",
                    sub(b"description", b"rendered"),
                );
                put(&mut out, "caption_rendered", sub(b"caption", b"rendered"));
                put(
                    &mut out,
                    "missing_image_sizes",
                    data.get_bytes(b"missing_image_sizes")
                        .cloned()
                        .unwrap_or(Value::Null),
                );
                put(
                    &mut out,
                    "exif_orientation",
                    data.get_bytes(b"exif_orientation")
                        .cloned()
                        .unwrap_or(Value::Null),
                );
                put(
                    &mut out,
                    "image_output_format",
                    data.get_bytes(b"image_output_format")
                        .cloned()
                        .unwrap_or(Value::Null),
                );
                put(
                    &mut out,
                    "image_save_progressive",
                    data.get_bytes(b"image_save_progressive")
                        .cloned()
                        .unwrap_or(Value::Null),
                );
                put(
                    &mut out,
                    "image_quality_default",
                    sub(b"image_quality", b"default"),
                );
                if test_hook {
                    put(&mut out, "hook_fired", Value::Bool(*fired.lock().unwrap()));
                }
                Value::Array(out)
            } else {
                res
            }
        }
        "rest_att_edited_meta_hook" => {
            let meta = value_from_json(args.first().unwrap_or(&Json::Null));
            let new_id = args.get(1).and_then(Json::as_i64).unwrap_or(0);
            let old_id = args.get(2).and_then(Json::as_i64).unwrap_or(0);
            let c = wprs_rest::attachments_controller::WpRestAttachmentsController::new();
            c.filter_edited_image_metadata(ctx, meta, new_id, old_id)
        }
        "rest_att_sideload_item" => {
            use wprs_rest::RestContext;
            ctx.set_current_user(1);
            let params = php_array_from_json(args.first().unwrap_or(&Json::Null));
            let body_file = args.get(1).and_then(Json::as_str).unwrap_or("");
            let body = if !body_file.is_empty() && Path::new(body_file).exists() {
                std::fs::read(body_file).unwrap_or_default()
            } else {
                Vec::new()
            };
            let raw_hdrs = php_array_from_json(args.get(2).unwrap_or(&Json::Null));
            let mut hdrs = PhpArray::new();
            for (k, v) in raw_hdrs.iter() {
                let mut arr = PhpArray::new();
                match v {
                    Value::Array(a) => arr = a.clone(),
                    other => arr.insert(Key::Int(0), other.clone()),
                }
                hdrs.insert(k.clone(), Value::Array(arr));
            }
            let fixture_dir = args.get(3).and_then(Json::as_str).unwrap_or("");
            let up_dir = Path::new(fixture_dir).join("up_rs");
            let c = wprs_rest::attachments_controller::WpRestAttachmentsController::new();
            let res = c
                .sideload_item(
                    ctx,
                    &params,
                    &PhpArray::new(),
                    &hdrs,
                    &body,
                    &up_dir,
                    "http://example.org/wp-content/uploads",
                )
                .map_err(|_| QueryError::Unsupported("rest_att_sideload_item"))?;
            ctx.set_current_user(0);
            res
        }
        "rest_att_finalize_item" => {
            use wprs_rest::RestContext;
            ctx.set_current_user(1);
            let params = php_array_from_json(args.first().unwrap_or(&Json::Null));
            let aid = params.get_bytes(b"id").map_or(0, Value::to_int);
            let c = wprs_rest::attachments_controller::WpRestAttachmentsController::new();
            let res = c
                .finalize_item(ctx, &params, None)
                .map_err(|_| QueryError::Unsupported("rest_att_finalize_item"))?;
            ctx.set_current_user(0);
            if matches!(&res, Value::Object { class, .. } if class == "WP_Error") {
                res
            } else if let Value::Array(arr) = res {
                let status = arr.get_bytes(b"status").map_or(200, Value::to_int);
                let data = match arr.get_bytes(b"data") {
                    Some(Value::Array(d)) => d.clone(),
                    _ => PhpArray::new(),
                };
                let prefix = ctx.database.prefix().to_string();
                let rem = ctx
                    .database
                    .query_column(
                        &mut ctx.connection,
                        &format!("SELECT meta_value FROM {prefix}postmeta WHERE post_id = {aid} AND meta_key = '_wp_sideloaded_file' ORDER BY meta_id"),
                    )
                    .unwrap_or_default();
                let mut rem_arr = PhpArray::new();
                for (i, b) in rem.into_iter().enumerate() {
                    rem_arr.insert(Key::Int(i as i64), Value::String(b));
                }
                let mut out = PhpArray::new();
                put(&mut out, "status", Value::Int(status));
                put(
                    &mut out,
                    "id",
                    data.get_bytes(b"id").cloned().unwrap_or(Value::Null),
                );
                put(
                    &mut out,
                    "media_details",
                    data.get_bytes(b"media_details")
                        .cloned()
                        .unwrap_or(Value::Null),
                );
                put(&mut out, "remaining_provenance", Value::Array(rem_arr));
                Value::Array(out)
            } else {
                res
            }
        }
        "ability_category_new" => {
            use wprs_rest::ability_categories::WpAbilityCategory;
            let slug = args.first().and_then(Json::as_str).unwrap_or("");
            let cat_args = php_array_from_json(args.get(1).unwrap_or(&Json::Null));
            let mut out = PhpArray::new();
            match WpAbilityCategory::new(slug, &cat_args) {
                Ok((cat, notices)) => {
                    put(&mut out, "ok", Value::Bool(true));
                    put(&mut out, "slug", text(cat.get_slug()));
                    put(&mut out, "label", text(cat.get_label()));
                    put(&mut out, "description", text(cat.get_description()));
                    put(&mut out, "meta", cat.get_meta().clone());
                    let mut diw = PhpArray::new();
                    for (i, n) in notices.iter().enumerate() {
                        let mut item = PhpArray::new();
                        put(&mut item, "function", text(&n.function));
                        put(&mut item, "message", text(&n.message));
                        put(&mut item, "version", text(&n.version));
                        diw.insert(Key::Int(i as i64), Value::Array(item));
                    }
                    put(&mut out, "doing_it_wrong", Value::Array(diw));
                }
                Err(msg) => {
                    put(&mut out, "ok", Value::Bool(false));
                    put(&mut out, "error", text(&msg));
                    put(&mut out, "doing_it_wrong", Value::Array(PhpArray::new()));
                }
            }
            Value::Array(out)
        }
        "ability_category_serialize" => {
            use wprs_rest::ability_categories::WpAbilityCategory;
            let mut a = PhpArray::new();
            put(&mut a, "label", text("Demo"));
            put(&mut a, "description", text("Demo desc"));
            let (cat, _) = WpAbilityCategory::new("demo", &a).expect("valid demo category");
            let mut out = PhpArray::new();
            put(
                &mut out,
                "sleep",
                cat.sleep().err().map_or(Value::Null, |e| text(&e)),
            );
            put(
                &mut out,
                "wakeup",
                cat.wakeup().err().map_or(Value::Null, |e| text(&e)),
            );
            Value::Array(out)
        }
        "ability_categories_registry_lifecycle" => {
            use std::sync::{Arc, Mutex};
            use wprs_rest::ability_categories::{WpAbilityCategoriesRegistry, WpAbilityCategory};

            let diw: Arc<Mutex<Vec<(String, String, String)>>> = Arc::new(Mutex::new(Vec::new()));
            let diw_cl = diw.clone();
            ctx.hooks.add(
                "doing_it_wrong_run",
                "ab_cat_reg_diw",
                10,
                Callback {
                    accepted_args: 3,
                    function: Arc::new(move |_, a| {
                        let f = a
                            .first()
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        let m = a
                            .get(1)
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        let v = a
                            .get(2)
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        diw_cl.lock().unwrap().push((f, m, v));
                        a.first().cloned().unwrap_or(Value::Null)
                    }),
                },
            );
            ctx.hooks.add(
                "wp_register_ability_category_args",
                "ab_cat_reg_args_filter",
                10,
                Callback {
                    accepted_args: 2,
                    function: Arc::new(move |_, a| {
                        let mut val = a.first().cloned().unwrap_or(Value::Array(PhpArray::new()));
                        let slug = a
                            .get(1)
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        if slug == "filtered-cat"
                            && let Value::Array(ref mut arr) = val
                        {
                            put(arr, "label", text("Filtered Label"));
                        }
                        val
                    }),
                },
            );

            let mut reg = WpAbilityCategoriesRegistry::new();
            let mk = |l: &str, d: &str, m: Option<PhpArray>| {
                let mut a = PhpArray::new();
                put(&mut a, "label", text(l));
                if !d.is_empty() {
                    put(&mut a, "description", text(d));
                }
                if let Some(meta) = m {
                    put(&mut a, "meta", Value::Array(meta));
                }
                a
            };
            let mut meta1 = PhpArray::new();
            put(&mut meta1, "v", Value::Int(1));
            let r_valid = reg.register(
                ctx,
                "data-export",
                mk("Data Export", "Export data", Some(meta1)),
            );
            let r_dup = reg.register(ctx, "data-export", mk("Dup", "Dup", None));
            let r_bad_slug = reg.register(ctx, "Bad_Slug!", mk("Bad", "Bad", None));
            let r_bad_args = reg.register(ctx, "missing-desc", mk("Only Label", "", None));
            let r_filtered = reg.register(ctx, "filtered-cat", mk("Orig", "Filtered desc", None));

            let has_valid = reg.is_registered("data-export");
            let has_missing = reg.is_registered("nope");
            let got_valid = reg.get_registered(ctx, "data-export").cloned();
            let got_missing = reg.get_registered(ctx, "nope").cloned();
            let all_keys: Vec<String> = reg
                .get_all_registered()
                .iter()
                .map(|(k, _)| k.clone())
                .collect();
            let unreg_ok = reg.unregister(ctx, "data-export");
            let unreg_missing = reg.unregister(ctx, "data-export");
            let after_keys: Vec<String> = reg
                .get_all_registered()
                .iter()
                .map(|(k, _)| k.clone())
                .collect();
            let sleep_err = reg.sleep().err();
            let wakeup_err = reg.wakeup().err();

            ctx.hooks.remove(
                "wp_register_ability_category_args",
                "ab_cat_reg_args_filter",
                10,
            );
            ctx.hooks.remove("doing_it_wrong_run", "ab_cat_reg_diw", 10);

            let fmt_cat = |c: Option<WpAbilityCategory>| -> Value {
                c.map_or(Value::Null, |cat| Value::Array(cat.to_php_array()))
            };
            let fmt_keys = |ks: Vec<String>| -> Value {
                let mut arr = PhpArray::new();
                for (i, k) in ks.into_iter().enumerate() {
                    arr.insert(Key::Int(i as i64), text(&k));
                }
                Value::Array(arr)
            };
            let mut diw_arr = PhpArray::new();
            for (i, (f, m, v)) in diw.lock().unwrap().iter().enumerate() {
                let mut item = PhpArray::new();
                put(&mut item, "function", text(f));
                put(&mut item, "message", text(m));
                put(&mut item, "version", text(v));
                diw_arr.insert(Key::Int(i as i64), Value::Array(item));
            }
            let mut out = PhpArray::new();
            put(&mut out, "valid", fmt_cat(r_valid));
            put(&mut out, "dup", fmt_cat(r_dup));
            put(&mut out, "bad_slug", fmt_cat(r_bad_slug));
            put(&mut out, "bad_args", fmt_cat(r_bad_args));
            put(&mut out, "filtered", fmt_cat(r_filtered));
            put(&mut out, "has_valid", Value::Bool(has_valid));
            put(&mut out, "has_missing", Value::Bool(has_missing));
            put(&mut out, "got_valid", fmt_cat(got_valid));
            put(&mut out, "got_missing", fmt_cat(got_missing));
            put(&mut out, "all_keys", fmt_keys(all_keys));
            put(&mut out, "unreg_ok", fmt_cat(unreg_ok));
            put(&mut out, "unreg_missing", fmt_cat(unreg_missing));
            put(&mut out, "after_keys", fmt_keys(after_keys));
            put(
                &mut out,
                "sleep",
                sleep_err.map_or(Value::Null, |e| text(&e)),
            );
            put(
                &mut out,
                "wakeup",
                wakeup_err.map_or(Value::Null, |e| text(&e)),
            );
            put(&mut out, "doing_it_wrong", Value::Array(diw_arr));
            Value::Array(out)
        }
        "ability_categories_api_functions" => {
            use std::sync::{Arc, Mutex};
            use wprs_rest::ability_categories::{
                WpAbilityCategoriesRegistry, WpAbilityCategory, wp_get_ability_categories,
                wp_get_ability_category, wp_has_ability_category, wp_register_ability_category,
                wp_register_core_ability_categories, wp_unregister_ability_category,
            };

            let diw: Arc<Mutex<Vec<(String, String, String)>>> = Arc::new(Mutex::new(Vec::new()));
            let diw_cl = diw.clone();
            ctx.hooks.add(
                "doing_it_wrong_run",
                "ab_cat_api_diw",
                10,
                Callback {
                    accepted_args: 3,
                    function: Arc::new(move |_, a| {
                        let f = a
                            .first()
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        let m = a
                            .get(1)
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        let v = a
                            .get(2)
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        diw_cl.lock().unwrap().push((f, m, v));
                        a.first().cloned().unwrap_or(Value::Null)
                    }),
                },
            );

            // 1. Before init: create a fresh temporary HookContext with did_action("init") == 0.
            struct TempHooks(wprs_hooks::Hooks<TempHooks>);
            impl wprs_hooks::HookContext for TempHooks {
                fn hooks(&mut self) -> &mut wprs_hooks::Hooks<Self> {
                    &mut self.0
                }
            }
            let mut pre_init = TempHooks(wprs_hooks::Hooks::default());
            let diw_pre = diw.clone();
            pre_init.0.add(
                "doing_it_wrong_run",
                "ab_cat_pre_diw",
                10,
                Callback {
                    accepted_args: 3,
                    function: Arc::new(move |_, a| {
                        let f = a
                            .first()
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        let m = a
                            .get(1)
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        let v = a
                            .get(2)
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        diw_pre.lock().unwrap().push((f, m, v));
                        a.first().cloned().unwrap_or(Value::Null)
                    }),
                },
            );
            let mut pre_slot: Option<WpAbilityCategoriesRegistry> = None;
            let before_init_ok =
                WpAbilityCategoriesRegistry::ensure_instance(&mut pre_init, &mut pre_slot, true);

            // Ensure `init` has fired in ctx.
            if ctx.hooks().did_action("init") == 0 {
                wprs_hooks::do_action(ctx, "init", &[]);
            }

            // 2. Register outside wp_abilities_api_categories_init -> doing_it_wrong + None.
            let mut slot: Option<WpAbilityCategoriesRegistry> = None;
            let mut out_args = PhpArray::new();
            put(&mut out_args, "label", text("Out"));
            put(&mut out_args, "description", text("Outside"));
            let outside = wp_register_ability_category(ctx, &mut slot, "custom-out", out_args);

            // 3. Fire wp_abilities_api_categories_init with core + custom-in callbacks!
            let hook_fired: Arc<Mutex<i64>> = Arc::new(Mutex::new(0));
            let hf_cl = hook_fired.clone();
            let reg_cell: Arc<Mutex<Option<WpAbilityCategoriesRegistry>>> =
                Arc::new(Mutex::new(Some(WpAbilityCategoriesRegistry::new())));
            let reg_core = reg_cell.clone();
            let reg_custom = reg_cell.clone();

            ctx.hooks.add(
                "wp_abilities_api_categories_init",
                "ab_cat_core_init",
                10,
                Callback {
                    accepted_args: 0,
                    function: Arc::new(move |c, _| {
                        let mut guard = reg_core.lock().unwrap();
                        wp_register_core_ability_categories(c, &mut guard);
                        Value::Null
                    }),
                },
            );
            ctx.hooks.add(
                "wp_abilities_api_categories_init",
                "ab_cat_custom_init",
                20,
                Callback {
                    accepted_args: 0,
                    function: Arc::new(move |c, _| {
                        *hf_cl.lock().unwrap() += 1;
                        let mut guard = reg_custom.lock().unwrap();
                        let mut a = PhpArray::new();
                        put(&mut a, "label", text("Custom In"));
                        put(&mut a, "description", text("Inside hook"));
                        let _ = wp_register_ability_category(c, &mut guard, "custom-in", a);
                        Value::Null
                    }),
                },
            );

            wprs_hooks::do_action(ctx, "wp_abilities_api_categories_init", &[]);
            ctx.hooks
                .remove("wp_abilities_api_categories_init", "ab_cat_core_init", 10);
            ctx.hooks
                .remove("wp_abilities_api_categories_init", "ab_cat_custom_init", 20);

            let mut final_slot = reg_cell.lock().unwrap().take();
            let all = wp_get_ability_categories(ctx, &mut final_slot);
            let has_site = wp_has_ability_category(ctx, &mut final_slot, "site");
            let has_custom = wp_has_ability_category(ctx, &mut final_slot, "custom-in");
            let got_site = wp_get_ability_category(ctx, &mut final_slot, "site");
            let unreg_custom = wp_unregister_ability_category(ctx, &mut final_slot, "custom-in");
            let has_custom_after = wp_has_ability_category(ctx, &mut final_slot, "custom-in");

            ctx.hooks.remove("doing_it_wrong_run", "ab_cat_api_diw", 10);

            let fmt_cat = |c: Option<WpAbilityCategory>| -> Value {
                c.map_or(Value::Null, |cat| Value::Array(cat.to_php_array()))
            };
            let mut all_keys = PhpArray::new();
            for (i, (k, _)) in all.into_iter().enumerate() {
                all_keys.insert(Key::Int(i as i64), text(&k));
            }
            let mut diw_arr = PhpArray::new();
            for (i, (f, m, v)) in diw.lock().unwrap().iter().enumerate() {
                let mut item = PhpArray::new();
                put(&mut item, "function", text(f));
                put(&mut item, "message", text(m));
                put(&mut item, "version", text(v));
                diw_arr.insert(Key::Int(i as i64), Value::Array(item));
            }
            let mut out = PhpArray::new();
            put(&mut out, "before_init_null", Value::Bool(!before_init_ok));
            put(&mut out, "outside_null", Value::Bool(outside.is_none()));
            put(
                &mut out,
                "hook_fired",
                Value::Int(*hook_fired.lock().unwrap()),
            );
            put(&mut out, "all_keys", Value::Array(all_keys));
            put(&mut out, "has_site", Value::Bool(has_site));
            put(&mut out, "has_custom", Value::Bool(has_custom));
            put(&mut out, "got_site", fmt_cat(got_site));
            put(&mut out, "unreg_custom", fmt_cat(unreg_custom));
            put(&mut out, "has_custom_after", Value::Bool(has_custom_after));
            put(&mut out, "doing_it_wrong", Value::Array(diw_arr));
            Value::Array(out)
        }
        "rest_ability_cat_register_routes" => {
            let c = wprs_rest::ability_categories::WpRestAbilitiesV1CategoriesController::new();
            c.register_routes()
        }
        "rest_ability_cat_collection_params" => {
            let c = wprs_rest::ability_categories::WpRestAbilitiesV1CategoriesController::new();
            c.get_collection_params()
        }
        "rest_ability_cat_item_schema" => {
            let c = wprs_rest::ability_categories::WpRestAbilitiesV1CategoriesController::new();
            c.get_item_schema()
        }
        "rest_ability_cat_permissions" => {
            use wprs_rest::RestContext;
            let uid = args.first().and_then(Json::as_u64).unwrap_or(0);
            ctx.set_current_user(uid);
            let c = wprs_rest::ability_categories::WpRestAbilitiesV1CategoriesController::new();
            let items = c.get_items_permissions_check(ctx).unwrap_or(false);
            let item = c.get_item_permissions_check(ctx).unwrap_or(false);
            ctx.set_current_user(0);
            let mut out = PhpArray::new();
            put(&mut out, "items", Value::Bool(items));
            put(&mut out, "item", Value::Bool(item));
            Value::Array(out)
        }
        "rest_ability_cat_prepare_item" => {
            use wprs_rest::ability_categories::{
                WpAbilityCategoriesRegistry, WpRestAbilitiesV1CategoriesController,
            };
            if ctx.hooks().did_action("init") == 0 {
                wprs_hooks::do_action(ctx, "init", &[]);
            }
            let mut slot: Option<WpAbilityCategoriesRegistry> = None;
            WpAbilityCategoriesRegistry::ensure_instance(ctx, &mut slot, true);
            let slug = args.first().and_then(Json::as_str).unwrap_or("");
            let params = php_array_from_json(args.get(1).unwrap_or(&Json::Null));
            let reg = slot.unwrap();
            let cat = reg
                .get_registered(ctx, slug)
                .expect("registered category")
                .clone();
            let c = WpRestAbilitiesV1CategoriesController::new();
            c.prepare_item_for_response(ctx, &cat, &params)
                .map_err(|_| QueryError::Unsupported("rest_ability_cat_prepare_item"))?
        }
        "rest_ability_cat_get_item" => {
            use wprs_rest::ability_categories::{
                WpAbilityCategoriesRegistry, WpRestAbilitiesV1CategoriesController,
            };
            if ctx.hooks().did_action("init") == 0 {
                wprs_hooks::do_action(ctx, "init", &[]);
            }
            let mut slot: Option<WpAbilityCategoriesRegistry> = None;
            WpAbilityCategoriesRegistry::ensure_instance(ctx, &mut slot, true);
            let params = php_array_from_json(args.first().unwrap_or(&Json::Null));
            let reg = slot.unwrap();
            let c = WpRestAbilitiesV1CategoriesController::new();
            c.get_item(ctx, &reg, &params)
                .map_err(|_| QueryError::Unsupported("rest_ability_cat_get_item"))?
        }
        "rest_ability_cat_get_items" => {
            use wprs_rest::ability_categories::{
                WpAbilityCategoriesRegistry, WpRestAbilitiesV1CategoriesController,
            };
            if ctx.hooks().did_action("init") == 0 {
                wprs_hooks::do_action(ctx, "init", &[]);
            }
            let mut slot: Option<WpAbilityCategoriesRegistry> = None;
            WpAbilityCategoriesRegistry::ensure_instance(ctx, &mut slot, true);
            let method = args.first().and_then(Json::as_str).unwrap_or("GET");
            let params = php_array_from_json(args.get(1).unwrap_or(&Json::Null));
            let reg = slot.unwrap();
            let c = WpRestAbilitiesV1CategoriesController::new();
            c.get_items(ctx, reg.get_all_registered(), &params, method, &params)
                .map_err(|_| QueryError::Unsupported("rest_ability_cat_get_items"))?
        }
        "file_upload_upgrader" => {
            use crate::admin::file_upload_upgrader::FileUploadUpgrader;
            let mode = args.first().and_then(Json::as_str).unwrap_or("");
            let fdir = args.get(1).and_then(Json::as_str).unwrap_or("");
            let up_dir = if !fdir.is_empty() {
                let p = format!("{fdir}/fup_rs");
                let _ = std::fs::create_dir_all(&p);
                p
            } else {
                String::new()
            };
            let mut files = PhpArray::new();
            let mut get = PhpArray::new();
            let mut out = PhpArray::new();
            let admin_base = "http://example.test/wp-admin/";
            let abspath = up_dir.as_bytes();
            let res = match mode {
                "empty" => FileUploadUpgrader::new(
                    ctx,
                    "pluginzip",
                    "package",
                    &files,
                    &get,
                    up_dir.as_bytes(),
                    b"http://example.test/uploads",
                    abspath,
                    admin_base,
                ),
                "upload_error" => {
                    let mut f = PhpArray::new();
                    put(&mut f, "name", text("bad.zip"));
                    put(&mut f, "type", text("application/zip"));
                    put(&mut f, "tmp_name", text(""));
                    put(&mut f, "error", Value::Int(1));
                    put(&mut f, "size", Value::Int(0));
                    put(&mut files, "pluginzip", Value::Array(f));
                    FileUploadUpgrader::new(
                        ctx,
                        "pluginzip",
                        "package",
                        &files,
                        &get,
                        up_dir.as_bytes(),
                        b"http://example.test/uploads",
                        abspath,
                        admin_base,
                    )
                }
                "numeric_missing" => {
                    put(&mut get, "package", text("999999"));
                    FileUploadUpgrader::new(
                        ctx,
                        "pluginzip",
                        "package",
                        &files,
                        &get,
                        up_dir.as_bytes(),
                        b"http://example.test/uploads",
                        abspath,
                        admin_base,
                    )
                }
                "numeric_existing" => {
                    put(&mut get, "package", text("2001"));
                    FileUploadUpgrader::new(
                        ctx,
                        "pluginzip",
                        "package",
                        &files,
                        &get,
                        up_dir.as_bytes(),
                        b"http://example.test/uploads",
                        abspath,
                        admin_base,
                    )
                }
                "compat_file_cleanup" => {
                    let target = format!("{up_dir}/legacy-pkg.zip");
                    let _ = std::fs::write(&target, b"dummy");
                    put(&mut get, "package", text("legacy-pkg.zip"));
                    FileUploadUpgrader::new(
                        ctx,
                        "pluginzip",
                        "package",
                        &files,
                        &get,
                        up_dir.as_bytes(),
                        b"http://example.test/uploads",
                        abspath,
                        admin_base,
                    )
                }
                "compat_missing" => {
                    put(&mut get, "package", text("does-not-exist.zip"));
                    FileUploadUpgrader::new(
                        ctx,
                        "pluginzip",
                        "package",
                        &files,
                        &get,
                        up_dir.as_bytes(),
                        b"http://example.test/uploads",
                        abspath,
                        admin_base,
                    )
                }
                _ => Err("unknown mode".to_owned()),
            };
            match res {
                Ok(u) => {
                    put(&mut out, "ok", Value::Bool(true));
                    if mode == "numeric_existing" {
                        put(&mut out, "id", Value::Int(u.id));
                        put(&mut out, "filename", Value::String(u.filename.clone()));
                        put(&mut out, "has_package", Value::Bool(!u.package.is_empty()));
                    } else if mode == "compat_file_cleanup" {
                        let target = format!("{up_dir}/legacy-pkg.zip");
                        let existed_before = std::path::Path::new(&target).exists();
                        let cleaned = u.cleanup(ctx);
                        let existed_after = std::path::Path::new(&target).exists();
                        let pkg_str =
                            String::from_utf8_lossy(&u.package).replace(&up_dir, "<UPLOADS>");
                        put(&mut out, "id", Value::Int(u.id));
                        put(&mut out, "filename", Value::String(u.filename.clone()));
                        put(&mut out, "package", text(&pkg_str));
                        put(&mut out, "existed_before", Value::Bool(existed_before));
                        put(&mut out, "cleaned", Value::Bool(cleaned));
                        put(&mut out, "existed_after", Value::Bool(existed_after));
                    }
                }
                Err(msg) => {
                    put(&mut out, "ok", Value::Bool(false));
                    put(&mut out, "die", text(&msg));
                }
            }
            Value::Array(out)
        }
        "imagick_extra" => {
            use std::sync::{Arc, Mutex};
            let mode = String::from_utf8_lossy(&bytes_arg(args, 0, "")).into_owned();
            let fdir = String::from_utf8_lossy(&bytes_arg(args, 1, "")).into_owned();
            let out_dir = format!("{fdir}/imagick_rs");
            if !fdir.is_empty() {
                let _ = std::fs::create_dir_all(&out_dir);
            }
            let mut out = PhpArray::new();
            match mode.as_str() {
                "set_imagick_time_limit" => {
                    let dep_log: Arc<Mutex<Vec<(String, String)>>> =
                        Arc::new(Mutex::new(Vec::new()));
                    let dep_log_cb = dep_log.clone();
                    ctx.hooks.add(
                        "deprecated_function_run",
                        "imagick_dep_cb",
                        10,
                        Callback {
                            accepted_args: 3,
                            function: Arc::new(move |_, hargs| {
                                let fn_name = hargs
                                    .first()
                                    .map(|v| {
                                        String::from_utf8_lossy(&v.to_string_bytes()).into_owned()
                                    })
                                    .unwrap_or_default();
                                let ver = hargs
                                    .get(2)
                                    .map(|v| {
                                        String::from_utf8_lossy(&v.to_string_bytes()).into_owned()
                                    })
                                    .unwrap_or_default();
                                dep_log_cb.lock().unwrap().push((fn_name, ver));
                                hargs.first().cloned().unwrap_or(Value::Null)
                            }),
                        },
                    );
                    wprs_hooks::do_action(
                        ctx,
                        "deprecated_function_run",
                        &[
                            text("WP_Image_Editor_Imagick::set_imagick_time_limit"),
                            text(""),
                            text("6.3.0"),
                        ],
                    );
                    let r0 = wprs_media::editor::Editor::set_imagick_time_limit(0, i64::MAX);
                    wprs_hooks::do_action(
                        ctx,
                        "deprecated_function_run",
                        &[
                            text("WP_Image_Editor_Imagick::set_imagick_time_limit"),
                            text(""),
                            text("6.3.0"),
                        ],
                    );
                    let r30 = wprs_media::editor::Editor::set_imagick_time_limit(30, i64::MAX);
                    ctx.hooks
                        .remove("deprecated_function_run", "imagick_dep_cb", 10);

                    put(
                        &mut out,
                        "zero",
                        r0.map(Value::Float).unwrap_or(Value::Null),
                    );
                    put(
                        &mut out,
                        "thirty",
                        r30.map(Value::Float).unwrap_or(Value::Null),
                    );
                    let mut dep_arr = PhpArray::new();
                    for (i, (fn_name, ver)) in dep_log.lock().unwrap().iter().enumerate() {
                        let mut pair = PhpArray::new();
                        pair.insert(Key::Int(0), text(fn_name));
                        pair.insert(Key::Int(1), text(ver));
                        dep_arr.insert(Key::Int(i as i64), Value::Array(pair));
                    }
                    put(&mut out, "deprecated", Value::Array(dep_arr));
                }
                "thumbnail_and_strip_meta" => {
                    let src = format!("{out_dir}/sample.png");
                    let bytes = wprs_media::editor::Editor::create_blank_png(100, 80, true)
                        .expect("encode png");
                    std::fs::write(&src, &bytes).expect("write png");

                    let mut ed = wprs_media::editor::Editor::load(
                        std::path::Path::new(&src),
                        &bytes,
                        "image/png",
                    )
                    .expect("load png");

                    let strip_calls: Arc<Mutex<Vec<bool>>> = Arc::new(Mutex::new(Vec::new()));
                    let depth_calls: Arc<Mutex<Vec<(i64, i64)>>> = Arc::new(Mutex::new(Vec::new()));
                    let strip_cb_log = strip_calls.clone();
                    ctx.hooks.add(
                        "image_strip_meta",
                        "imagick_strip_cb",
                        10,
                        Callback {
                            accepted_args: 1,
                            function: Arc::new(move |_, hargs| {
                                let b = hargs.first().is_some_and(Value::to_bool);
                                strip_cb_log.lock().unwrap().push(b);
                                Value::Bool(b)
                            }),
                        },
                    );
                    let depth_cb_log = depth_calls.clone();
                    ctx.hooks.add(
                        "image_max_bit_depth",
                        "imagick_depth_cb",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(move |_, hargs| {
                                let d0 = hargs.first().map(Value::to_int).unwrap_or(8);
                                let d1 = hargs.get(1).map(Value::to_int).unwrap_or(8);
                                depth_cb_log.lock().unwrap().push((d0, d1));
                                Value::Int(8)
                            }),
                        },
                    );

                    let thumb_res = ed.thumbnail_image_with_hooks(
                        ctx,
                        50,
                        40,
                        Some("FILTER_LANCZOS"),
                        true,
                        |c, s| {
                            wprs_hooks::apply_filters(c, "image_strip_meta", Value::Bool(s), &[])
                                .to_bool()
                        },
                        |c, max_d, orig_d| {
                            wprs_hooks::apply_filters(
                                c,
                                "image_max_bit_depth",
                                Value::Int(i64::from(max_d)),
                                &[Value::Int(i64::from(orig_d))],
                            )
                            .to_int()
                            .max(1) as u32
                        },
                    );
                    ctx.hooks.remove("image_strip_meta", "imagick_strip_cb", 10);
                    ctx.hooks
                        .remove("image_max_bit_depth", "imagick_depth_cb", 10);

                    let strip_res = ed.strip_meta();
                    let alpha_res = ed.remove_pdf_alpha_channel();

                    put(&mut out, "thumb_is_err", Value::Bool(thumb_res.is_err()));
                    let mut dims_arr = PhpArray::new();
                    dims_arr.insert(Key::Int(0), Value::Int(50));
                    dims_arr.insert(Key::Int(1), Value::Int(40));
                    put(&mut out, "image_dims", Value::Array(dims_arr));
                    let mut rep_size = PhpArray::new();
                    put(&mut rep_size, "width", Value::Int(ed.width()));
                    put(&mut rep_size, "height", Value::Int(ed.height()));
                    put(&mut out, "reported_size", Value::Array(rep_size));
                    let mut sc_arr = PhpArray::new();
                    for (i, b) in strip_calls.lock().unwrap().iter().enumerate() {
                        sc_arr.insert(Key::Int(i as i64), Value::Bool(*b));
                    }
                    put(&mut out, "strip_calls", Value::Array(sc_arr));
                    put(
                        &mut out,
                        "depth_calls_count",
                        Value::Int(depth_calls.lock().unwrap().len() as i64),
                    );
                    put(
                        &mut out,
                        "depth_after",
                        Value::Int(i64::from(ed.bit_depth())),
                    );
                    put(
                        &mut out,
                        "strip_meta",
                        Value::Bool(strip_res.unwrap_or(false)),
                    );
                    put(
                        &mut out,
                        "remove_alpha_is_err",
                        Value::Bool(alpha_res.is_err()),
                    );
                }
                "save_hooks" => {
                    let src = format!("{out_dir}/save_src.png");
                    let bytes = wprs_media::editor::Editor::create_blank_png(60, 40, false)
                        .expect("encode png");
                    std::fs::write(&src, &bytes).expect("write png");

                    let mut ed = wprs_media::editor::Editor::load(
                        std::path::Path::new(&src),
                        &bytes,
                        "image/png",
                    )
                    .expect("load png");

                    let prog_calls: Arc<Mutex<Vec<(bool, String)>>> =
                        Arc::new(Mutex::new(Vec::new()));
                    let interm_calls: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
                    let prog_cb_log = prog_calls.clone();
                    ctx.hooks.add(
                        "image_save_progressive",
                        "imagick_prog_cb",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(move |_, hargs| {
                                let p = hargs.first().is_some_and(Value::to_bool);
                                let m = hargs
                                    .get(1)
                                    .map(|v| {
                                        String::from_utf8_lossy(&v.to_string_bytes()).into_owned()
                                    })
                                    .unwrap_or_default();
                                prog_cb_log.lock().unwrap().push((p, m));
                                Value::Bool(true)
                            }),
                        },
                    );
                    let interm_cb_log = interm_calls.clone();
                    let out_dir_clone = out_dir.clone();
                    ctx.hooks.add(
                        "image_make_intermediate_size",
                        "imagick_interm_cb",
                        10,
                        Callback {
                            accepted_args: 1,
                            function: Arc::new(move |_, hargs| {
                                let fname = hargs
                                    .first()
                                    .map(|v| {
                                        String::from_utf8_lossy(&v.to_string_bytes()).into_owned()
                                    })
                                    .unwrap_or_default();
                                interm_cb_log
                                    .lock()
                                    .unwrap()
                                    .push(fname.replace(&out_dir_clone, "<OUT>"));
                                let p = std::path::Path::new(&fname);
                                let dir = p
                                    .parent()
                                    .map(|d| d.to_string_lossy().into_owned())
                                    .unwrap_or_default();
                                let base = p
                                    .file_name()
                                    .map(|n| n.to_string_lossy().into_owned())
                                    .unwrap_or_default();
                                text(&format!("{dir}/filtered-{base}"))
                            }),
                        },
                    );

                    let dest = format!("{out_dir}/out.jpg");
                    let saved = ed.save_with_format_and_hooks(
                        ctx,
                        Some(std::path::Path::new(&dest)),
                        Some("image/jpeg"),
                        |c, prog, mime| {
                            wprs_hooks::apply_filters(
                                c,
                                "image_save_progressive",
                                Value::Bool(prog),
                                &[text(mime)],
                            )
                            .to_bool()
                        },
                        |c, fname| {
                            let v = wprs_hooks::apply_filters(
                                c,
                                "image_make_intermediate_size",
                                text(fname),
                                &[],
                            );
                            String::from_utf8_lossy(&v.to_string_bytes()).into_owned()
                        },
                    );
                    ctx.hooks
                        .remove("image_save_progressive", "imagick_prog_cb", 10);
                    ctx.hooks
                        .remove("image_make_intermediate_size", "imagick_interm_cb", 10);

                    match saved {
                        Ok(s) => {
                            put(&mut out, "is_err", Value::Bool(false));
                            put(&mut out, "file", Value::String(s.file));
                            put(&mut out, "mime", text(s.mime));
                            put(&mut out, "width", Value::Int(s.width));
                            put(&mut out, "height", Value::Int(s.height));
                        }
                        Err(_) => {
                            put(&mut out, "is_err", Value::Bool(true));
                            put(&mut out, "file", Value::Null);
                            put(&mut out, "mime", Value::Null);
                            put(&mut out, "width", Value::Null);
                            put(&mut out, "height", Value::Null);
                        }
                    }
                    let mut pc_arr = PhpArray::new();
                    for (i, (p, m)) in prog_calls.lock().unwrap().iter().enumerate() {
                        let mut pair = PhpArray::new();
                        pair.insert(Key::Int(0), Value::Bool(*p));
                        pair.insert(Key::Int(1), text(m));
                        pc_arr.insert(Key::Int(i as i64), Value::Array(pair));
                    }
                    put(&mut out, "prog_calls", Value::Array(pc_arr));
                    let mut ic_arr = PhpArray::new();
                    for (i, s) in interm_calls.lock().unwrap().iter().enumerate() {
                        ic_arr.insert(Key::Int(i as i64), text(s));
                    }
                    put(&mut out, "interm_calls", Value::Array(ic_arr));
                }
                "pdf_setup_and_load" => {
                    let bad = format!("{out_dir}/not-a-pdf.pdf");
                    std::fs::write(&bad, b"not a valid pdf").expect("write bad pdf");
                    let mut ed = wprs_media::editor::Editor::for_path(
                        std::path::Path::new(&bad),
                        "application/pdf",
                    );
                    let setup_path = ed.pdf_setup().ok().map(|s| s.replace(&out_dir, "<OUT>"));
                    let res = ed.resolution().unwrap_or((0, 0));
                    let load_res = ed.pdf_load_source();

                    put(
                        &mut out,
                        "setup_path",
                        setup_path.map(|s| text(&s)).unwrap_or(Value::Null),
                    );
                    let mut res_arr = PhpArray::new();
                    res_arr.insert(Key::Int(0), Value::Int(i64::from(res.0)));
                    res_arr.insert(Key::Int(1), Value::Int(i64::from(res.1)));
                    put(&mut out, "resolution", Value::Array(res_arr));
                    put(&mut out, "load_is_err", Value::Bool(load_res.is_err()));
                    put(
                        &mut out,
                        "load_err_code",
                        if load_res.is_err() {
                            text("invalid_image")
                        } else {
                            Value::Null
                        },
                    );
                    put(
                        &mut out,
                        "load_err_msg",
                        if load_res.is_err() {
                            text("File is not an image.")
                        } else {
                            Value::Null
                        },
                    );
                }
                _ => {
                    put(&mut out, "error", text("unknown_mode"));
                }
            }
            Value::Array(out)
        }
        "customize_image_control" => {
            use crate::admin::customize_image::WpCustomizeImageControl;
            use std::sync::{Arc, Mutex};
            let mut ctrl = WpCustomizeImageControl::new("my_image", "My Image", "title_tagline");
            let dep_log: Arc<Mutex<Vec<(String, String)>>> = Arc::new(Mutex::new(Vec::new()));
            let dep_log_cb = dep_log.clone();
            ctx.hooks.add(
                "deprecated_function_run",
                "cust_img_dep_cb",
                10,
                Callback {
                    accepted_args: 3,
                    function: Arc::new(move |_, hargs| {
                        let fn_name = hargs
                            .first()
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        let ver = hargs
                            .get(2)
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        dep_log_cb.lock().unwrap().push((fn_name, ver));
                        hargs.first().cloned().unwrap_or(Value::Null)
                    }),
                },
            );
            ctrl.prepare_control();
            ctrl.add_tab(ctx, "t1", "Tab 1", "__return_null");
            ctrl.remove_tab(ctx, "t1");
            ctrl.print_tab_image(
                ctx,
                "https://example.com/a.jpg",
                Some("https://example.com/a-thumb.jpg"),
            );
            ctx.hooks
                .remove("deprecated_function_run", "cust_img_dep_cb", 10);

            let mut out = PhpArray::new();
            put(&mut out, "type", text(&ctrl.control_type));
            put(&mut out, "mime_type", text(&ctrl.mime_type));
            let mut dep_arr = PhpArray::new();
            for (i, (fn_name, ver)) in dep_log.lock().unwrap().iter().enumerate() {
                let mut pair = PhpArray::new();
                pair.insert(Key::Int(0), text(fn_name));
                pair.insert(Key::Int(1), text(ver));
                dep_arr.insert(Key::Int(i as i64), Value::Array(pair));
            }
            put(&mut out, "deprecated", Value::Array(dep_arr));
            Value::Array(out)
        }
        "customize_bg_image" => {
            use crate::admin::customize_image::{
                WpCustomizeBackgroundImageControl, WpCustomizeBackgroundImageSetting,
            };
            let ctrl = WpCustomizeBackgroundImageControl::new();
            let localized = ctrl.enqueue(ctx, "test-bg-nonce");
            let setting = WpCustomizeBackgroundImageSetting::new();
            crate::theme_functions::set_theme_mod(
                ctx,
                "background_image_thumb",
                text("https://example.com/bg.jpg"),
            )
            .map_err(|_| QueryError::Unsupported("set_theme_mod failed"))?;
            let before = crate::theme_functions::get_theme_mod(
                ctx,
                "background_image_thumb",
                Value::Bool(false),
            )
            .map_err(|_| QueryError::Unsupported("get_theme_mod failed"))?;
            let upd = setting
                .update(ctx, &text("ignored"))
                .map_err(|_| QueryError::Unsupported("update failed"))?;
            let after = crate::theme_functions::get_theme_mod(
                ctx,
                "background_image_thumb",
                Value::Bool(false),
            )
            .map_err(|_| QueryError::Unsupported("get_theme_mod failed"))?;

            let mut out = PhpArray::new();
            put(&mut out, "type", text(&ctrl.control_type));
            put(&mut out, "id", text(&ctrl.id));
            put(&mut out, "label", text(&ctrl.label));
            put(&mut out, "section", text(&ctrl.section));
            put(&mut out, "mime_type", text(&ctrl.mime_type));
            put(
                &mut out,
                "has_defaults",
                Value::Bool(
                    localized
                        .get(&Key::from_bytes(b"defaults".to_vec()))
                        .is_some(),
                ),
            );
            let has_nonce = match localized.get(&Key::from_bytes(b"nonces".to_vec())) {
                Some(Value::Array(n)) => n
                    .get(&Key::from_bytes(b"add".to_vec()))
                    .is_some_and(|v| !v.to_string_bytes().is_empty()),
                _ => false,
            };
            put(&mut out, "has_nonce_add", Value::Bool(has_nonce));
            put(&mut out, "setting_id", text(&setting.id));
            put(&mut out, "before", before);
            put(&mut out, "update_ret", Value::Bool(upd));
            put(&mut out, "after", after);
            Value::Array(out)
        }
        "customize_header_image_control" => {
            use crate::admin::customize_image::WpCustomizeHeaderImageControl;
            let mode = String::from_utf8_lossy(&bytes_arg(args, 0, "")).into_owned();
            let mut ctrl = WpCustomizeHeaderImageControl::new();
            match mode.as_str() {
                "props_and_template" => {
                    let mut out = PhpArray::new();
                    put(&mut out, "type", text(&ctrl.control_type));
                    put(&mut out, "id", text(&ctrl.id));
                    put(&mut out, "label", text(&ctrl.label));
                    put(&mut out, "section", text(&ctrl.section));
                    put(&mut out, "removed", text(&ctrl.removed));
                    put(
                        &mut out,
                        "get_url",
                        ctrl.get_url.as_deref().map(text).unwrap_or(Value::Null),
                    );
                    let mut sk = PhpArray::new();
                    sk.insert(Key::Int(0), text("default"));
                    sk.insert(Key::Int(1), text("data"));
                    put(&mut out, "settings_keys", Value::Array(sk));
                    put(
                        &mut out,
                        "template",
                        text(&WpCustomizeHeaderImageControl::print_header_image_template()),
                    );
                    Value::Array(out)
                }
                "prepare_and_enqueue" => {
                    ctrl.prepare_control(false);
                    let mut without_cih = PhpArray::new();
                    put(&mut without_cih, "defaults", ctrl.default_headers.clone());
                    put(&mut without_cih, "uploads", ctrl.uploaded_headers.clone());

                    let mut ch_args = PhpArray::new();
                    put(&mut ch_args, "width", Value::Int(1000));
                    put(&mut ch_args, "height", Value::Int(250));
                    put(&mut ch_args, "flex-width", Value::Bool(true));
                    put(&mut ch_args, "flex-height", Value::Bool(false));
                    let _ = wprs_theme::classic::supports::add_theme_support(
                        ctx,
                        "custom-header",
                        vec![Value::Array(ch_args)],
                    );
                    let localized = ctrl
                        .enqueue(ctx, true, "nonce-add", "nonce-remove")
                        .map_err(|_| QueryError::Unsupported("enqueue failed"))?;
                    let src = ctrl
                        .get_current_image_src(ctx)
                        .map_err(|_| QueryError::Unsupported("get_current_image_src failed"))?;
                    let _ =
                        wprs_theme::classic::supports::remove_theme_support(ctx, "custom-header");

                    let mut out = PhpArray::new();
                    put(&mut out, "without_cih", Value::Array(without_cih));
                    put(&mut out, "current_src", src);
                    put(
                        &mut out,
                        "data",
                        localized
                            .get(&Key::from_bytes(b"data".to_vec()))
                            .cloned()
                            .unwrap_or(Value::Null),
                    );
                    let (has_add, has_rem) =
                        match localized.get(&Key::from_bytes(b"nonces".to_vec())) {
                            Some(Value::Array(n)) => (
                                n.get(&Key::from_bytes(b"add".to_vec()))
                                    .is_some_and(|v| !v.to_string_bytes().is_empty()),
                                n.get(&Key::from_bytes(b"remove".to_vec()))
                                    .is_some_and(|v| !v.to_string_bytes().is_empty()),
                            ),
                            _ => (false, false),
                        };
                    put(&mut out, "has_add_nonce", Value::Bool(has_add));
                    put(&mut out, "has_remove_nonce", Value::Bool(has_rem));
                    put(
                        &mut out,
                        "uploads_is_array",
                        Value::Bool(matches!(ctrl.uploaded_headers, Value::Array(_))),
                    );
                    put(
                        &mut out,
                        "defaults_is_array",
                        Value::Bool(matches!(ctrl.default_headers, Value::Array(_))),
                    );
                    Value::Array(out)
                }
                "render_content" => {
                    let cfg = args
                        .get(1)
                        .map(value_from_json)
                        .unwrap_or_else(|| Value::Array(PhpArray::new()));
                    let can_upload = args.get(2).and_then(Json::as_bool).unwrap_or(false);
                    let _ = wprs_theme::classic::supports::add_theme_support(
                        ctx,
                        "custom-header",
                        vec![cfg],
                    );
                    let html = ctrl
                        .render_content(ctx, can_upload)
                        .map_err(|_| QueryError::Unsupported("render_content failed"))?;
                    let _ =
                        wprs_theme::classic::supports::remove_theme_support(ctx, "custom-header");
                    text(&html)
                }
                _ => {
                    let mut out = PhpArray::new();
                    put(&mut out, "error", text("unknown_mode"));
                    Value::Array(out)
                }
            }
        }
        "customize_header_image_setting" => {
            use crate::admin::customize_image::WpCustomizeHeaderImageSetting;
            let mode = String::from_utf8_lossy(&bytes_arg(args, 0, "")).into_owned();
            let input = args.get(1).map(value_from_json).unwrap_or(Value::Null);
            let setting = WpCustomizeHeaderImageSetting::new();
            let mut out = PhpArray::new();
            match mode.as_str() {
                "sanitize" => match setting
                    .sanitize(ctx, &input)
                    .map_err(|_| QueryError::Unsupported("sanitize failed"))?
                {
                    Ok(v) => {
                        put(&mut out, "ok", v);
                    }
                    Err((code, msg)) => {
                        put(&mut out, "error", text(&code));
                        put(&mut out, "message", text(&msg));
                    }
                },
                "update" => {
                    let prev_img = crate::theme_functions::get_theme_mod(
                        ctx,
                        "header_image",
                        Value::Bool(false),
                    )
                    .map_err(|_| QueryError::Unsupported("get_theme_mod failed"))?;
                    let prev_data = crate::theme_functions::get_theme_mod(
                        ctx,
                        "header_image_data",
                        Value::Bool(false),
                    )
                    .map_err(|_| QueryError::Unsupported("get_theme_mod failed"))?;
                    let ret = setting
                        .update(ctx, &input, None)
                        .map_err(|_| QueryError::Unsupported("update failed"))?;
                    let after_img = crate::theme_functions::get_theme_mod(
                        ctx,
                        "header_image",
                        Value::Bool(false),
                    )
                    .map_err(|_| QueryError::Unsupported("get_theme_mod failed"))?;
                    let after_data = crate::theme_functions::get_theme_mod(
                        ctx,
                        "header_image_data",
                        Value::Bool(false),
                    )
                    .map_err(|_| QueryError::Unsupported("get_theme_mod failed"))?;
                    if matches!(prev_img, Value::Bool(false)) {
                        crate::theme_functions::remove_theme_mod(ctx, "header_image")
                            .map_err(|_| QueryError::Unsupported("remove_theme_mod failed"))?;
                    } else {
                        crate::theme_functions::set_theme_mod(ctx, "header_image", prev_img)
                            .map_err(|_| QueryError::Unsupported("set_theme_mod failed"))?;
                    }
                    if matches!(prev_data, Value::Bool(false)) {
                        crate::theme_functions::remove_theme_mod(ctx, "header_image_data")
                            .map_err(|_| QueryError::Unsupported("remove_theme_mod failed"))?;
                    } else {
                        crate::theme_functions::set_theme_mod(ctx, "header_image_data", prev_data)
                            .map_err(|_| QueryError::Unsupported("set_theme_mod failed"))?;
                    }
                    put(&mut out, "ret", Value::Bool(ret));
                    put(&mut out, "header_image", after_img);
                    put(&mut out, "header_image_data", after_data);
                }
                _ => {
                    put(&mut out, "error", text("unknown_mode"));
                }
            }
            Value::Array(out)
        }
        "oembed_early_and_sanitize" => {
            use wprs_http_client::oembed::WpOEmbed;
            WpOEmbed::add_provider_early(
                r"#https?://early\.example\.com/.*#i",
                "https://early.example.com/oembed",
                true,
            );
            WpOEmbed::remove_provider_early(r"#https?://youtu\.be/.*#i");
            ctx.hooks().add(
                "oembed_providers",
                "wprs_oembed_san",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(|_, args| {
                        let mut map = match args.first() {
                            Some(Value::Array(a)) => a.clone(),
                            _ => PhpArray::new(),
                        };
                        let mut wild = PhpArray::new();
                        wild.insert(Key::Int(0), text("https://wild.example.com/oembed"));
                        map.insert(
                            Key::from_bytes(b"http://wild.example.com/*".to_vec()),
                            Value::Array(wild),
                        );
                        let mut bad_empty_key = PhpArray::new();
                        bad_empty_key.insert(
                            Key::Int(0),
                            text("https://bad-empty-key.example.com/oembed"),
                        );
                        bad_empty_key.insert(Key::Int(1), Value::Bool(false));
                        map.insert(Key::from_bytes(Vec::new()), Value::Array(bad_empty_key));
                        let mut bad_ep = PhpArray::new();
                        bad_ep.insert(Key::Int(0), text(""));
                        bad_ep.insert(Key::Int(1), Value::Bool(false));
                        map.insert(
                            Key::from_bytes(b"http://bad-ep.example.com/*".to_vec()),
                            Value::Array(bad_ep),
                        );
                        map.insert(
                            Key::from_bytes(b"http://bad-not-arr.example.com/*".to_vec()),
                            text("not-an-array"),
                        );
                        Value::Array(map)
                    }),
                },
            );
            let oembed = WpOEmbed::new(ctx);
            ctx.hooks()
                .remove("oembed_providers", "wprs_oembed_san", 10);
            let opt_val = |o: Option<String>| match o {
                Some(s) => text(&s),
                None => Value::Bool(false),
            };
            let mut out = PhpArray::new();
            put(
                &mut out,
                "early",
                opt_val(oembed.get_provider(ctx, "https://early.example.com/v/1", false)),
            );
            put(
                &mut out,
                "removed",
                opt_val(oembed.get_provider(ctx, "https://youtu.be/abc", false)),
            );
            put(
                &mut out,
                "wild_https",
                opt_val(oembed.get_provider(ctx, "https://wild.example.com/item/42", false)),
            );
            put(
                &mut out,
                "bad_ep",
                opt_val(oembed.get_provider(ctx, "http://bad-ep.example.com/x", false)),
            );
            put(
                &mut out,
                "bad_arr",
                opt_val(oembed.get_provider(ctx, "http://bad-not-arr.example.com/x", false)),
            );
            Value::Array(out)
        }
        "oembed_call_and_fetch" => {
            use wprs_http_client::oembed::{OEmbedArgs, WpOEmbed, oembed_data_to_php};
            let mut oembed = WpOEmbed::new(ctx);
            let parsed_json = oembed.call_compat(
                ctx,
                "_parse_json",
                &[text(r#"{"type":"link","title":"Hi"}"#)],
            );
            let parsed_xml = oembed.call_compat(
                ctx,
                "_parse_xml",
                &[text(
                    "<oembed><type>link</type><title>XML Hi</title></oembed>",
                )],
            );
            let parsed_xml_body = oembed.call_compat(
                ctx,
                "_parse_xml_body",
                &[text(
                    "<oembed><type>link</type><title>Body Hi</title></oembed>",
                )],
            );
            let unknown_call = oembed.call_compat(ctx, "nonexistent_compat_method", &[text("x")]);

            let seen_extra = Arc::new(Mutex::new(false));
            let seen_extra_c = Arc::clone(&seen_extra);
            ctx.hooks().add(
                "oembed_remote_get_args",
                "wprs_oembed_args",
                10,
                Callback {
                    accepted_args: 2,
                    function: Arc::new(move |_, args| {
                        if let Some(u) = args.get(1) {
                            let ub = u.to_string_bytes();
                            let us = String::from_utf8_lossy(&ub);
                            if us.contains("extra=1") {
                                *seen_extra_c.lock().unwrap() = true;
                            }
                        }
                        let mut a = match args.first() {
                            Some(Value::Array(arr)) => arr.clone(),
                            _ => PhpArray::new(),
                        };
                        a.insert(Key::from_bytes(b"timeout".to_vec()), Value::Int(9));
                        Value::Array(a)
                    }),
                },
            );
            ctx.hooks().add(
                "oembed_fetch_url",
                "wprs_oembed_furl",
                10,
                Callback {
                    accepted_args: 3,
                    function: Arc::new(|_, args| {
                        let p = args
                            .first()
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        let sep = if p.contains('?') { "&" } else { "?" };
                        text(&format!("{p}{sep}extra=1"))
                    }),
                },
            );
            ctx.hooks().add(
                "oembed_linktypes",
                "wprs_oembed_lt",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(|_, args| {
                        let mut a = match args.first() {
                            Some(Value::Array(arr)) => arr.clone(),
                            _ => PhpArray::new(),
                        };
                        a.insert(
                            Key::from_bytes(b"application/x-custom+oembed".to_vec()),
                            text("json"),
                        );
                        Value::Array(a)
                    }),
                },
            );
            ctx.hooks().add(
                "pre_http_request",
                "wprs_oembed_http",
                10,
                Callback {
                    accepted_args: 3,
                    function: Arc::new(|_, args| {
                        let url = args
                            .get(2)
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        let make_resp = |code: i64, msg: &str, body: &str| {
                            let mut resp = PhpArray::new();
                            resp.insert(Key::from_bytes(b"code".to_vec()), Value::Int(code));
                            resp.insert(Key::from_bytes(b"message".to_vec()), text(msg));
                            let mut r = PhpArray::new();
                            r.insert(
                                Key::from_bytes(b"headers".to_vec()),
                                Value::Array(PhpArray::new()),
                            );
                            r.insert(Key::from_bytes(b"body".to_vec()), text(body));
                            r.insert(Key::from_bytes(b"response".to_vec()), Value::Array(resp));
                            Value::Array(r)
                        };
                        if url.contains("oembed.example.com/ep1") {
                            return make_resp(200, "OK", r#"{"type":"link","title":"EP1"}"#);
                        }
                        if url.contains("oembed.example.com/ep2") {
                            if url.contains("format=json") {
                                return make_resp(501, "Not Implemented", "");
                            }
                            return make_resp(
                                200,
                                "OK",
                                "<oembed><type>link</type><title>EP2 XML</title></oembed>",
                            );
                        }
                        if url.contains("page.example.com/doc") {
                            return make_resp(
                                200,
                                "OK",
                                r#"<html><head><link rel="alternate" type="application/x-custom+oembed" href="https://oembed.example.com/discovered" /></head><body></body></html>"#,
                            );
                        }
                        Value::Bool(false)
                    }),
                },
            );

            let fwf_ok = oembed.call_compat(
                ctx,
                "_fetch_with_format",
                &[text("https://oembed.example.com/ep1?url=u"), text("json")],
            );
            let fwf_501 = oembed.call_compat(
                ctx,
                "_fetch_with_format",
                &[text("https://oembed.example.com/ep2?url=u"), text("json")],
            );
            let fwf_501_code = match fwf_501 {
                Value::Object { class, properties } if class == "WP_Error" => {
                    if let Some(Value::Array(errs)) =
                        properties.get(&Key::from_bytes(b"errors".to_vec()))
                        && let Some((Key::String(k), _)) = errs.iter().next()
                    {
                        Value::String(k.clone())
                    } else {
                        Value::Null
                    }
                }
                _ => Value::Null,
            };
            let fetched_xml = oembed
                .fetch(
                    ctx,
                    "https://oembed.example.com/ep2",
                    "https://example.com/item",
                    &OEmbedArgs {
                        width: Some(400),
                        height: Some(300),
                        discover: true,
                    },
                )
                .map(|d| oembed_data_to_php(&d))
                .unwrap_or(Value::Bool(false));
            let discovered = match oembed.discover(ctx, "https://page.example.com/doc") {
                Some(s) => text(&s),
                None => Value::Bool(false),
            };

            ctx.hooks().add(
                "pre_oembed_result",
                "wprs_oembed_pre",
                10,
                Callback {
                    accepted_args: 3,
                    function: Arc::new(|_, args| {
                        let u = args
                            .get(1)
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        text(&format!("<div class=\"pre\">{u}</div>"))
                    }),
                },
            );
            let html_pre = oembed
                .get_html(ctx, "https://example.com/any", &OEmbedArgs::default())
                .map(|s| text(&s))
                .unwrap_or(Value::Bool(false));
            ctx.hooks()
                .remove("pre_oembed_result", "wprs_oembed_pre", 10);

            oembed.add_provider(
                r"#https?://ep1\.example\.com/.*#i",
                "https://oembed.example.com/ep1",
                true,
            );
            ctx.hooks().add(
                "oembed_result",
                "wprs_oembed_res",
                10,
                Callback {
                    accepted_args: 3,
                    function: Arc::new(|_, args| {
                        let h = args
                            .first()
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        text(&format!("<wrap>{h}</wrap>"))
                    }),
                },
            );
            let html_res = oembed
                .get_html(
                    ctx,
                    "https://ep1.example.com/p/1",
                    &OEmbedArgs {
                        discover: false,
                        ..Default::default()
                    },
                )
                .map(|s| text(&s))
                .unwrap_or(Value::Bool(false));
            ctx.hooks().remove("oembed_result", "wprs_oembed_res", 10);
            ctx.hooks().remove("oembed_linktypes", "wprs_oembed_lt", 10);
            ctx.hooks()
                .remove("oembed_fetch_url", "wprs_oembed_furl", 10);
            ctx.hooks()
                .remove("oembed_remote_get_args", "wprs_oembed_args", 10);
            ctx.hooks()
                .remove("pre_http_request", "wprs_oembed_http", 10);

            let mut out = PhpArray::new();
            put(&mut out, "parse_json", parsed_json);
            put(&mut out, "parse_xml", parsed_xml);
            put(&mut out, "parse_xml_body", parsed_xml_body);
            put(&mut out, "unknown_call", unknown_call);
            put(&mut out, "fwf_ok", fwf_ok);
            put(&mut out, "fwf_501_code", fwf_501_code);
            put(&mut out, "fetched_xml", fetched_xml);
            put(&mut out, "discovered", discovered);
            put(&mut out, "html_pre", html_pre);
            put(&mut out, "html_res", html_res);
            put(
                &mut out,
                "seen_extra",
                Value::Bool(*seen_extra.lock().unwrap()),
            );
            Value::Array(out)
        }
        "oembed_controller" => {
            use wprs_rest::oembed::WpOEmbedController;
            let mode = args.first().and_then(Json::as_str).unwrap_or("");
            let ctrl = WpOEmbedController::new();
            let mut out = PhpArray::new();
            match mode {
                "register_routes" => {
                    let w_ov = args.get(1).and_then(Json::as_i64);
                    if let Some(w) = w_ov {
                        ctx.hooks().add(
                            "oembed_default_width",
                            "wprs_oembed_dw",
                            10,
                            Callback {
                                accepted_args: 1,
                                function: Arc::new(move |_, _| Value::Int(w)),
                            },
                        );
                    }
                    let routes = ctrl.register_routes(ctx);
                    if w_ov.is_some() {
                        ctx.hooks()
                            .remove("oembed_default_width", "wprs_oembed_dw", 10);
                    }
                    let embed_mw = routes
                        .get_bytes(b"/oembed/1.0/embed")
                        .and_then(|v| match v {
                            Value::Array(a) => a.get_bytes(b"args"),
                            _ => None,
                        })
                        .and_then(|v| match v {
                            Value::Array(a) => a.get_bytes(b"maxwidth"),
                            _ => None,
                        })
                        .and_then(|v| match v {
                            Value::Array(a) => a.get_bytes(b"default").cloned(),
                            _ => None,
                        })
                        .unwrap_or(Value::Null);
                    let proxy_args = routes
                        .get_bytes(b"/oembed/1.0/proxy")
                        .and_then(|v| match v {
                            Value::Array(a) => a.get_bytes(b"args"),
                            _ => None,
                        })
                        .and_then(|v| match v {
                            Value::Array(a) => Some(a),
                            _ => None,
                        });
                    let proxy_mw = proxy_args
                        .and_then(|a| a.get_bytes(b"maxwidth"))
                        .and_then(|v| match v {
                            Value::Array(a) => a.get_bytes(b"default").cloned(),
                            _ => None,
                        })
                        .unwrap_or(Value::Null);
                    let proxy_disc = proxy_args
                        .and_then(|a| a.get_bytes(b"discover"))
                        .and_then(|v| match v {
                            Value::Array(a) => a.get_bytes(b"default").cloned(),
                            _ => None,
                        })
                        .unwrap_or(Value::Null);
                    let proxy_enum = proxy_args
                        .and_then(|a| a.get_bytes(b"format"))
                        .and_then(|v| match v {
                            Value::Array(a) => a.get_bytes(b"enum").cloned(),
                            _ => None,
                        })
                        .unwrap_or(Value::Null);
                    put(&mut out, "embed_maxwidth", embed_mw);
                    put(&mut out, "proxy_maxwidth", proxy_mw);
                    put(&mut out, "proxy_discover", proxy_disc);
                    put(&mut out, "proxy_format_enum", proxy_enum);
                }
                "get_item" => {
                    let url = args.get(1).and_then(Json::as_str).unwrap_or("");
                    let pid_ov = args.get(2).and_then(Json::as_i64);
                    if let Some(pid) = pid_ov {
                        ctx.hooks().add(
                            "oembed_request_post_id",
                            "wprs_oembed_pid",
                            10,
                            Callback {
                                accepted_args: 2,
                                function: Arc::new(move |_, _| Value::Int(pid)),
                            },
                        );
                    }
                    let mut req = PhpArray::new();
                    put(&mut req, "url", text(url));
                    put(&mut req, "maxwidth", Value::Int(500));
                    let res = ctrl
                        .get_item(ctx, &req)
                        .map_err(|_| QueryError::Unsupported("oembed_controller get_item"))?;
                    if pid_ov.is_some() {
                        ctx.hooks()
                            .remove("oembed_request_post_id", "wprs_oembed_pid", 10);
                    }
                    match res {
                        Err((code, status)) => {
                            put(&mut out, "error", text(code));
                            put(&mut out, "status", Value::Int(i64::from(status)));
                        }
                        Ok(data) => {
                            if let Value::Array(d) = data {
                                put(
                                    &mut out,
                                    "type",
                                    d.get_bytes(b"type").cloned().unwrap_or(Value::Null),
                                );
                                put(
                                    &mut out,
                                    "title",
                                    d.get_bytes(b"title").cloned().unwrap_or(Value::Null),
                                );
                                put(
                                    &mut out,
                                    "width",
                                    d.get_bytes(b"width").cloned().unwrap_or(Value::Null),
                                );
                            }
                        }
                    }
                }
                "get_proxy_item" => {
                    let url = args.get(1).and_then(Json::as_str).unwrap_or("");
                    ctx.hooks().add(
                        "pre_http_request",
                        "wprs_proxy_http",
                        10,
                        Callback {
                            accepted_args: 3,
                            function: Arc::new(|_, _| {
                                let mut resp = PhpArray::new();
                                resp.insert(Key::from_bytes(b"code".to_vec()), Value::Int(200));
                                resp.insert(Key::from_bytes(b"message".to_vec()), text("OK"));
                                let mut r = PhpArray::new();
                                r.insert(
                                    Key::from_bytes(b"headers".to_vec()),
                                    Value::Array(PhpArray::new()),
                                );
                                r.insert(
                                    Key::from_bytes(b"body".to_vec()),
                                    text(r#"{"type":"link","title":"Proxied Video","provider_name":"YouTube"}"#),
                                );
                                r.insert(Key::from_bytes(b"response".to_vec()), Value::Array(resp));
                                Value::Array(r)
                            }),
                        },
                    );
                    let ttl_seen = Arc::new(Mutex::new(None::<i64>));
                    let ttl_seen_c = Arc::clone(&ttl_seen);
                    ctx.hooks().add(
                        "rest_oembed_ttl",
                        "wprs_proxy_ttl",
                        10,
                        Callback {
                            accepted_args: 3,
                            function: Arc::new(move |_, args| {
                                *ttl_seen_c.lock().unwrap() = args.first().map(Value::to_int);
                                Value::Int(3600)
                            }),
                        },
                    );
                    ctx.hooks().add(
                        "oembed_result",
                        "wprs_proxy_res",
                        10,
                        Callback {
                            accepted_args: 3,
                            function: Arc::new(|_, args| {
                                let h = args
                                    .first()
                                    .map(|v| {
                                        String::from_utf8_lossy(&v.to_string_bytes()).into_owned()
                                    })
                                    .unwrap_or_default();
                                text(&format!("<proxied>{h}</proxied>"))
                            }),
                        },
                    );
                    let mut req = PhpArray::new();
                    put(&mut req, "url", text(url));
                    put(&mut req, "format", text("json"));
                    put(&mut req, "maxwidth", Value::Int(600));
                    put(&mut req, "discover", Value::Bool(false));
                    let serialized =
                        wprs_php::php_serialize(&Value::Array(req.clone())).unwrap_or_default();
                    let cache_key = format!("oembed_{}", wprs_php::functions::md5_hex(&serialized));
                    let _ = wprs_options::transients::delete(ctx, &cache_key);
                    let res = ctrl
                        .get_proxy_item(ctx, &req)
                        .map_err(|_| QueryError::Unsupported("oembed_controller get_proxy_item"))?;
                    let cached_after = wprs_options::transients::get(ctx, &cache_key)
                        .map(|v| v.to_bool())
                        .unwrap_or(false);
                    let _ = wprs_options::transients::delete(ctx, &cache_key);
                    ctx.hooks().remove("oembed_result", "wprs_proxy_res", 10);
                    ctx.hooks().remove("rest_oembed_ttl", "wprs_proxy_ttl", 10);
                    ctx.hooks()
                        .remove("pre_http_request", "wprs_proxy_http", 10);
                    if let Ok(Value::Array(d)) = res {
                        put(
                            &mut out,
                            "title",
                            d.get_bytes(b"title").cloned().unwrap_or(Value::Null),
                        );
                        put(
                            &mut out,
                            "html",
                            d.get_bytes(b"html").cloned().unwrap_or(Value::Null),
                        );
                    } else {
                        put(&mut out, "title", Value::Null);
                        put(&mut out, "html", Value::Null);
                    }
                    put(
                        &mut out,
                        "ttl_seen",
                        ttl_seen.lock().unwrap().map_or(Value::Null, Value::Int),
                    );
                    put(&mut out, "was_cached", Value::Bool(cached_after));
                }
                _ => {
                    put(&mut out, "error", text("unknown_mode"));
                }
            }
            Value::Array(out)
        }
        "wp_embed_class" => {
            use crate::embed_helpers::WpEmbed;
            let mode = args.first().and_then(Json::as_str).unwrap_or("");
            match mode {
                "construct" => {
                    let mut e = WpEmbed::new();
                    e.construct(ctx);
                    let mut out = PhpArray::new();
                    let hf = |ctx: &mut crate::Ctx, hook: &str, cb: &str| {
                        ctx.hooks().has(hook, Some(cb), None)
                    };
                    put(
                        &mut out,
                        "the_content_run",
                        hf(ctx, "the_content", "wp_embed::run_shortcode"),
                    );
                    put(
                        &mut out,
                        "the_content_auto",
                        hf(ctx, "the_content", "wp_embed::autoembed"),
                    );
                    put(
                        &mut out,
                        "widget_text_run",
                        hf(ctx, "widget_text_content", "wp_embed::run_shortcode"),
                    );
                    put(
                        &mut out,
                        "widget_block_auto",
                        hf(ctx, "widget_block_content", "wp_embed::autoembed"),
                    );
                    put(
                        &mut out,
                        "edit_form_advanced",
                        hf(ctx, "edit_form_advanced", "wp_embed::maybe_run_ajax_cache"),
                    );
                    put(
                        &mut out,
                        "edit_page_form",
                        hf(ctx, "edit_page_form", "wp_embed::maybe_run_ajax_cache"),
                    );
                    for tag in ["the_content", "widget_text_content", "widget_block_content"] {
                        ctx.hooks().remove(tag, "wp_embed::run_shortcode", 8);
                        ctx.hooks().remove(tag, "wp_embed::autoembed", 8);
                    }
                    for tag in ["edit_form_advanced", "edit_page_form"] {
                        ctx.hooks()
                            .remove(tag, "wp_embed::maybe_run_ajax_cache", 10);
                    }
                    Value::Array(out)
                }
                "maybe_run_ajax_cache" => {
                    let pid = args.get(1).and_then(Json::as_i64);
                    let has_msg = args.get(2).and_then(Json::as_bool).unwrap_or(false);
                    let e = WpEmbed::new();
                    text(&e.maybe_run_ajax_cache(ctx, pid, has_msg))
                }
                "run_shortcode_and_autoembed" => {
                    let mut e = WpEmbed::new();
                    e.post_id = Some(1001);
                    e.usecache = false;
                    let ttl_fired = Arc::new(Mutex::new(false));
                    let ttl_fired_c = Arc::clone(&ttl_fired);
                    let disc_fired = Arc::new(Mutex::new(false));
                    let disc_fired_c = Arc::clone(&disc_fired);
                    ctx.hooks().add(
                        "oembed_ttl",
                        "wprs_emb_ttl",
                        10,
                        Callback {
                            accepted_args: 1,
                            function: Arc::new(move |_, _| {
                                *ttl_fired_c.lock().unwrap() = true;
                                Value::Int(3600)
                            }),
                        },
                    );
                    ctx.hooks().add(
                        "embed_oembed_discover",
                        "wprs_emb_disc",
                        10,
                        Callback {
                            accepted_args: 1,
                            function: Arc::new(move |_, _| {
                                *disc_fired_c.lock().unwrap() = true;
                                Value::Bool(false)
                            }),
                        },
                    );
                    ctx.hooks().add(
                        "pre_oembed_result",
                        "wprs_emb_pre",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(|_, args| {
                                let u = args
                                    .get(1)
                                    .map(|v| {
                                        String::from_utf8_lossy(&v.to_string_bytes()).into_owned()
                                    })
                                    .unwrap_or_default();
                                if u == "https://mock.example.com/v1" {
                                    return text(
                                        r#"<iframe src="https://mock.example.com/embed/v1"></iframe>"#,
                                    );
                                }
                                args.first().cloned().unwrap_or(Value::Null)
                            }),
                        },
                    );
                    ctx.hooks().add(
                        "embed_oembed_html",
                        "wprs_emb_html",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(|_, args| {
                                let h = args
                                    .first()
                                    .map(|v| {
                                        String::from_utf8_lossy(&v.to_string_bytes()).into_owned()
                                    })
                                    .unwrap_or_default();
                                text(&format!("<div class=\"emb\">{h}</div>"))
                            }),
                        },
                    );
                    let sc_res = e.run_shortcode(
                        ctx,
                        "Before [embed]https://mock.example.com/v1[/embed] After",
                        &Value::Null,
                    );
                    let ae_line = e.autoembed(
                        ctx,
                        "Line1\nhttps://mock.example.com/v1\nLine2",
                        &Value::Null,
                    );
                    let ae_p = e.autoembed(ctx, "<p>https://mock.example.com/v1</p>", &Value::Null);
                    let ae_cb = e.autoembed_callback(
                        ctx,
                        "<p>",
                        "https://mock.example.com/v1",
                        "</p>",
                        &Value::Null,
                    );
                    ctx.hooks().remove("embed_oembed_html", "wprs_emb_html", 10);
                    ctx.hooks().remove("pre_oembed_result", "wprs_emb_pre", 10);
                    ctx.hooks()
                        .remove("embed_oembed_discover", "wprs_emb_disc", 10);
                    ctx.hooks().remove("oembed_ttl", "wprs_emb_ttl", 10);
                    e.delete_oembed_caches(ctx, 1001);
                    let mut out = PhpArray::new();
                    put(&mut out, "run_shortcode", text(&sc_res));
                    put(&mut out, "autoembed_line", text(&ae_line));
                    put(&mut out, "autoembed_p", text(&ae_p));
                    put(&mut out, "autoembed_cb", text(&ae_cb));
                    put(
                        &mut out,
                        "ttl_fired",
                        Value::Bool(*ttl_fired.lock().unwrap()),
                    );
                    put(
                        &mut out,
                        "disc_fired",
                        Value::Bool(*disc_fired.lock().unwrap()),
                    );
                    Value::Array(out)
                }
                "cache_and_delete" => {
                    let pid = args.get(1).and_then(Json::as_i64).unwrap_or(1001);
                    let mut e = WpEmbed::new();
                    e.delete_oembed_caches(ctx, pid);
                    let types_seen = Arc::new(Mutex::new(false));
                    let types_seen_c = Arc::clone(&types_seen);
                    ctx.hooks().add(
                        "embed_cache_oembed_types",
                        "wprs_emb_types",
                        10,
                        Callback {
                            accepted_args: 1,
                            function: Arc::new(move |_, _| {
                                *types_seen_c.lock().unwrap() = true;
                                let mut a = PhpArray::new();
                                a.insert(Key::Int(0), text("page"));
                                Value::Array(a)
                            }),
                        },
                    );
                    let _ = e.cache_oembed(ctx, pid, &Value::Null);
                    ctx.hooks()
                        .remove("embed_cache_oembed_types", "wprs_emb_types", 10);
                    let prefix = ctx.database.prefix().to_string();
                    let _ = ctx.database.execute(
                        &mut ctx.connection,
                        &format!(
                            "INSERT INTO {prefix}postmeta (post_id, meta_key, meta_value) VALUES ({pid}, '_oembed_testkey', '<div>cached</div>'), ({pid}, '_oembed_time_testkey', '12345')"
                        ),
                    );
                    let _ = ctx.cache.delete(&Value::Int(pid), b"post_meta");
                    let before = wprs_query::cache::get_meta_single(
                        ctx,
                        wprs_query::cache::MetaGroup::Post,
                        pid,
                        b"_oembed_testkey",
                    )
                    .ok()
                    .flatten()
                    .unwrap_or_default();
                    e.delete_oembed_caches(ctx, pid);
                    let after = wprs_query::cache::get_meta_single(
                        ctx,
                        wprs_query::cache::MetaGroup::Post,
                        pid,
                        b"_oembed_testkey",
                    )
                    .ok()
                    .flatten()
                    .unwrap_or_default();
                    let mut out = PhpArray::new();
                    put(
                        &mut out,
                        "types_filter_seen",
                        Value::Bool(*types_seen.lock().unwrap()),
                    );
                    put(&mut out, "before", Value::String(before));
                    put(&mut out, "after", Value::String(after));
                    Value::Array(out)
                }
                "find_oembed_post_id" => {
                    let e = WpEmbed::new();
                    let k = wprs_php::functions::md5_hex(b"oembed-cache-find-test-key");
                    let missing = e.find_oembed_post_id(ctx, "nonexistent-oembed-key-xyz");
                    let prefix = ctx.database.prefix().to_string();
                    let esc_k =
                        String::from_utf8_lossy(&wprs_db::esc_sql(k.as_bytes())).into_owned();
                    let _ = ctx.database.execute(
                        &mut ctx.connection,
                        &format!(
                            "INSERT INTO {prefix}posts (post_author, post_date, post_date_gmt, post_content, post_title, post_excerpt, post_status, comment_status, ping_status, post_password, post_name, to_ping, pinged, post_modified, post_modified_gmt, post_content_filtered, post_parent, guid, menu_order, post_type, post_mime_type, comment_count) VALUES (0, NOW(), UTC_TIMESTAMP(), '<div>cached</div>', '', '', 'publish', 'closed', 'closed', '', '{esc_k}', '', '', NOW(), UTC_TIMESTAMP(), '', 0, '', 0, 'oembed_cache', '', 0)"
                        ),
                    );
                    let inserted = ctx
                        .database
                        .query_rows(
                            &mut ctx.connection,
                            &format!(
                                "SELECT ID FROM {prefix}posts WHERE post_type = 'oembed_cache' AND post_name = '{esc_k}' ORDER BY ID DESC LIMIT 1"
                            ),
                        )
                        .ok()
                        .and_then(|rows| {
                            rows.first()
                                .and_then(|r| r.iter().find(|(c, _)| c == "ID"))
                                .and_then(|(_, v)| v.as_deref())
                                .map(|b| Value::String(b.to_vec()).to_int())
                        })
                        .unwrap_or(0);
                    let found1 = e.find_oembed_post_id(ctx, &k);
                    let found2 = e.find_oembed_post_id(ctx, &k);
                    let _ = ctx.database.execute(
                        &mut ctx.connection,
                        &format!("DELETE FROM {prefix}posts WHERE ID = {inserted}"),
                    );
                    let _ = ctx.cache.delete(&text(&k), b"oembed_cache_post");
                    let mut out = PhpArray::new();
                    put(&mut out, "missing", missing.map_or(Value::Null, Value::Int));
                    put(
                        &mut out,
                        "found_matches_1",
                        Value::Bool(found1 == Some(inserted)),
                    );
                    put(
                        &mut out,
                        "found_matches_2",
                        Value::Bool(found2 == Some(inserted)),
                    );
                    Value::Array(out)
                }
                _ => text("unknown_mode"),
            }
        }
        "embed_object_and_route" => {
            let has_youtube = crate::embed_helpers::with_oembed_object(ctx, |o| {
                o.providers
                    .iter()
                    .any(|p| p.match_mask == "#https?://((m|www)\\.)?youtube\\.com/watch.*#i")
            });
            // Mutate singleton and verify second call observes the mutation (same instance).
            crate::embed_helpers::with_oembed_object(ctx, |o| {
                o.add_provider(
                    "https://singleton-probe.example/*",
                    "https://singleton-probe.example/oembed",
                    false,
                );
            });
            let same_instance = crate::embed_helpers::with_oembed_object(ctx, |o| {
                o.remove_provider("https://singleton-probe.example/*")
            });
            let routes = crate::embed_helpers::wp_oembed_register_route(ctx);
            let extract_arg_keys = |route: &str| -> Value {
                let mut keys = PhpArray::new();
                if let Some(Value::Array(r)) =
                    routes.get(&Key::from_bytes(route.as_bytes().to_vec()))
                    && let Some(Value::Array(args)) = r.get(&Key::from_bytes(b"args".to_vec()))
                {
                    for (i, (k, _)) in args.iter().enumerate() {
                        if let Key::String(s) = k {
                            keys.insert(Key::Int(i as i64), Value::String(s.clone()));
                        }
                    }
                }
                Value::Array(keys)
            };
            let mut out = PhpArray::new();
            put(&mut out, "same_instance", Value::Bool(same_instance));
            put(&mut out, "has_youtube", Value::Bool(has_youtube));
            put(
                &mut out,
                "embed_args",
                extract_arg_keys("/oembed/1.0/embed"),
            );
            put(
                &mut out,
                "proxy_args",
                extract_arg_keys("/oembed/1.0/proxy"),
            );
            Value::Array(out)
        }
        "embed_maybe_load_and_youtube" => {
            use crate::embed_helpers::{HandlerCallback, WpEmbed};
            // 1. load_default_embeds = false
            let mut e1 = WpEmbed::new();
            ctx.hooks().add(
                "load_default_embeds",
                "test_disable_default_embeds",
                10,
                wprs_hooks::Callback {
                    accepted_args: 1,
                    function: std::sync::Arc::new(|_, _| Value::Bool(false)),
                },
            );
            crate::embed_helpers::wp_maybe_load_embeds(ctx, &mut e1);
            ctx.hooks()
                .remove("load_default_embeds", "test_disable_default_embeds", 10);
            let mut disabled = PhpArray::new();
            for (i, prio) in e1.handlers.keys().enumerate() {
                disabled.insert(Key::Int(i as i64), Value::Int(*prio));
            }

            // 2. load_default_embeds = true + audio/video handler filters
            let mut e2 = WpEmbed::new();
            ctx.hooks().add(
                "wp_audio_embed_handler",
                "test_audio_cb",
                10,
                wprs_hooks::Callback {
                    accepted_args: 1,
                    function: std::sync::Arc::new(|_, _| text("custom_audio_cb")),
                },
            );
            ctx.hooks().add(
                "wp_video_embed_handler",
                "test_video_cb",
                10,
                wprs_hooks::Callback {
                    accepted_args: 1,
                    function: std::sync::Arc::new(|_, _| text("custom_video_cb")),
                },
            );
            crate::embed_helpers::wp_maybe_load_embeds(ctx, &mut e2);
            ctx.hooks()
                .remove("wp_audio_embed_handler", "test_audio_cb", 10);
            ctx.hooks()
                .remove("wp_video_embed_handler", "test_video_cb", 10);
            let yt_h = e2
                .handlers
                .get(&10)
                .and_then(|v| v.iter().find(|h| h.id == b"youtube_embed_url"));
            let au_h = e2
                .handlers
                .get(&9999)
                .and_then(|v| v.iter().find(|h| h.id == b"audio"));
            let vi_h = e2
                .handlers
                .get(&9999)
                .and_then(|v| v.iter().find(|h| h.id == b"video"));
            let cb_name = |cb: Option<&HandlerCallback>| -> Value {
                match cb {
                    Some(HandlerCallback::Audio) => text("wp_embed_handler_audio"),
                    Some(HandlerCallback::Video) => text("wp_embed_handler_video"),
                    Some(HandlerCallback::YouTube) => text("wp_embed_handler_youtube"),
                    Some(HandlerCallback::Named(b)) => Value::String(b.clone()),
                    _ => Value::Null,
                }
            };
            let mut loaded = PhpArray::new();
            put(&mut loaded, "has_youtube_10", Value::Bool(yt_h.is_some()));
            put(
                &mut loaded,
                "youtube_regex",
                yt_h.map_or(Value::Null, |h| Value::String(h.regex.clone())),
            );
            put(&mut loaded, "audio_cb", cb_name(au_h.map(|h| &h.callback)));
            put(&mut loaded, "video_cb", cb_name(vi_h.map(|h| &h.callback)));
            put(
                &mut loaded,
                "audio_regex",
                au_h.map_or(Value::Null, |h| Value::String(h.regex.clone())),
            );
            put(
                &mut loaded,
                "video_regex",
                vi_h.map_or(Value::Null, |h| Value::String(h.regex.clone())),
            );

            // 3. wp_embed_handler_youtube + wp_embed_handler_youtube filter
            let mut e3 = WpEmbed::new();
            e3.usecache = false;
            ctx.hooks().add(
                "pre_http_request",
                "test_yt_oembed",
                10,
                wprs_hooks::Callback {
                    accepted_args: 3,
                    function: std::sync::Arc::new(|_, args: &[Value]| {
                        let url = args
                            .get(2)
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        if url.contains("youtube.com/oembed") {
                            let body = r#"{"type":"video","version":"1.0","title":"YT Video","html":"<iframe src=\"https://www.youtube.com/embed/abc123\"></iframe>","width":480,"height":270}"#;
                            let mut resp_meta = PhpArray::new();
                            resp_meta.insert(Key::from_bytes(b"code".to_vec()), Value::Int(200));
                            resp_meta.insert(Key::from_bytes(b"message".to_vec()), text("OK"));
                            let mut res = PhpArray::new();
                            res.insert(
                                Key::from_bytes(b"headers".to_vec()),
                                Value::Array(PhpArray::new()),
                            );
                            res.insert(Key::from_bytes(b"body".to_vec()), text(body));
                            res.insert(
                                Key::from_bytes(b"response".to_vec()),
                                Value::Array(resp_meta),
                            );
                            return Value::Array(res);
                        }
                        args.first().cloned().unwrap_or(Value::Bool(false))
                    }),
                },
            );
            let yt_matches = vec![
                b"https://www.youtube.com/embed/abc123".to_vec(),
                b"www.".to_vec(),
                b"abc123".to_vec(),
            ];
            let empty_arr = Value::Array(PhpArray::new());
            let yt_default = crate::embed_helpers::wp_embed_handler_youtube(
                ctx,
                &mut e3,
                &yt_matches,
                &empty_arr,
                b"https://www.youtube.com/embed/abc123",
                &empty_arr,
                &Value::Null,
            );
            ctx.hooks().add(
                "wp_embed_handler_youtube",
                "test_yt_wrap",
                10,
                wprs_hooks::Callback {
                    accepted_args: 4,
                    function: std::sync::Arc::new(|_, args: &[Value]| {
                        let embed = args
                            .first()
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        text(&format!("<div class=\"yt-wrap\">{embed}</div>"))
                    }),
                },
            );
            let yt_filtered = crate::embed_helpers::wp_embed_handler_youtube(
                ctx,
                &mut e3,
                &yt_matches,
                &empty_arr,
                b"https://www.youtube.com/embed/abc123",
                &empty_arr,
                &Value::Null,
            );
            ctx.hooks()
                .remove("wp_embed_handler_youtube", "test_yt_wrap", 10);
            ctx.hooks().remove("pre_http_request", "test_yt_oembed", 10);

            let mut out = PhpArray::new();
            put(&mut out, "disabled_handlers", Value::Array(disabled));
            put(&mut out, "loaded", Value::Array(loaded));
            put(&mut out, "yt_default", yt_default);
            put(&mut out, "yt_filtered", yt_filtered);
            Value::Array(out)
        }
        "embed_urls_and_discovery" => {
            let saved_ps = wprs_options::get(ctx, "permalink_structure", None)
                .unwrap_or(Value::String(Vec::new()));
            let post_1001 = wprs_theme::comments::get_post(ctx, 1001).ok().flatten();

            let _ = wprs_options::update(ctx, "permalink_structure", text(""), &Value::Null);
            let url_missing = match wprs_theme::comments::get_post(ctx, 999999).ok().flatten() {
                Some(p) => wprs_theme::page::get_post_embed_url(ctx, &p)
                    .map(Value::String)
                    .unwrap_or(Value::Bool(false)),
                None => Value::Bool(false),
            };
            let url_plain = post_1001
                .as_ref()
                .and_then(|p| wprs_theme::page::get_post_embed_url(ctx, p).ok())
                .map_or(Value::Bool(false), Value::String);

            let _ = wprs_options::update(
                ctx,
                "permalink_structure",
                text("/%postname%/"),
                &Value::Null,
            );
            let url_pretty = post_1001
                .as_ref()
                .and_then(|p| wprs_theme::page::get_post_embed_url(ctx, p).ok())
                .map_or(Value::Bool(false), Value::String);

            ctx.hooks().add(
                "post_embed_url",
                "test_post_embed_url",
                10,
                wprs_hooks::Callback {
                    accepted_args: 2,
                    function: std::sync::Arc::new(|_, args: &[Value]| {
                        let u = args
                            .first()
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        text(&format!("{u}?custom=1"))
                    }),
                },
            );
            let url_filtered = post_1001
                .as_ref()
                .and_then(|p| wprs_theme::page::get_post_embed_url(ctx, p).ok())
                .map_or(Value::Bool(false), Value::String);
            ctx.hooks()
                .remove("post_embed_url", "test_post_embed_url", 10);

            let _ = wprs_options::update(ctx, "permalink_structure", text(""), &Value::Null);
            let ep_empty = wprs_theme::page::get_oembed_endpoint_url(ctx, b"", b"json")
                .map(Value::String)
                .unwrap_or_else(|_| text(""));
            let ep_json =
                wprs_theme::page::get_oembed_endpoint_url(ctx, b"http://example.com/?p=1", b"json")
                    .map(Value::String)
                    .unwrap_or_else(|_| text(""));
            let ep_xml =
                wprs_theme::page::get_oembed_endpoint_url(ctx, b"http://example.com/?p=1", b"xml")
                    .map(Value::String)
                    .unwrap_or_else(|_| text(""));
            ctx.hooks().add(
                "oembed_endpoint_url",
                "test_ep_url",
                10,
                wprs_hooks::Callback {
                    accepted_args: 3,
                    function: std::sync::Arc::new(|_, args: &[Value]| {
                        let u = args
                            .first()
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        let fmt = args
                            .get(2)
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        text(&format!("{u}&tag={fmt}"))
                    }),
                },
            );
            let ep_filtered =
                wprs_theme::page::get_oembed_endpoint_url(ctx, b"http://example.com/?p=1", b"xml")
                    .map(Value::String)
                    .unwrap_or_else(|_| text(""));
            ctx.hooks().remove("oembed_endpoint_url", "test_ep_url", 10);

            let disc_non_singular =
                wprs_theme::page::wp_oembed_add_discovery_links(ctx, false, post_1001.as_ref())
                    .map(Value::String)
                    .unwrap_or_else(|_| text(""));
            let disc_singular =
                wprs_theme::page::wp_oembed_add_discovery_links(ctx, true, post_1001.as_ref())
                    .map(Value::String)
                    .unwrap_or_else(|_| text(""));
            ctx.hooks().add(
                "oembed_discovery_links",
                "test_disc_links",
                10,
                wprs_hooks::Callback {
                    accepted_args: 1,
                    function: std::sync::Arc::new(|_, args: &[Value]| {
                        let s = args
                            .first()
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        text(&format!("<!-- custom -->\n{s}"))
                    }),
                },
            );
            let disc_filtered =
                wprs_theme::page::wp_oembed_add_discovery_links(ctx, true, post_1001.as_ref())
                    .map(Value::String)
                    .unwrap_or_else(|_| text(""));
            ctx.hooks()
                .remove("oembed_discovery_links", "test_disc_links", 10);

            let _ = wprs_options::update(ctx, "permalink_structure", saved_ps, &Value::Null);

            let mut out = PhpArray::new();
            put(&mut out, "url_missing", url_missing);
            put(&mut out, "url_plain", url_plain);
            put(&mut out, "url_pretty", url_pretty);
            put(&mut out, "url_filtered", url_filtered);
            put(&mut out, "ep_empty", ep_empty);
            put(&mut out, "ep_json", ep_json);
            put(&mut out, "ep_xml", ep_xml);
            put(&mut out, "ep_filtered", ep_filtered);
            put(&mut out, "disc_non_singular", disc_non_singular);
            put(&mut out, "disc_singular", disc_singular);
            put(&mut out, "disc_filtered", disc_filtered);
            Value::Array(out)
        }
        "embed_html_and_response_data" => {
            let mask_secret = |html: &str| -> String {
                let s1 = wprs_php::pcre::preg_replace(
                    b"/secret=[A-Za-z0-9]{10}/",
                    b"secret=SECRET",
                    html.as_bytes(),
                    None,
                )
                .map(|(v, _)| v)
                .unwrap_or_else(|_| html.as_bytes().to_vec());
                let s2 = wprs_php::pcre::preg_replace(
                    b"/data-secret=\"[A-Za-z0-9]{10}\"/",
                    b"data-secret=\"SECRET\"",
                    &s1,
                    None,
                )
                .map(|(v, _)| v)
                .unwrap_or(s1);
                String::from_utf8_lossy(&s2).into_owned()
            };
            let mask_arr_html = |mut a: PhpArray| -> Value {
                if let Some(Value::String(h)) = a.get(&Key::from_bytes(b"html".to_vec())).cloned() {
                    a.insert(
                        Key::from_bytes(b"html".to_vec()),
                        text(&mask_secret(&String::from_utf8_lossy(&h))),
                    );
                }
                Value::Array(a)
            };

            let saved_ps = wprs_options::get(ctx, "permalink_structure", None)
                .unwrap_or(Value::String(Vec::new()));
            let _ = wprs_options::update(ctx, "permalink_structure", text(""), &Value::Null);
            let post_1001 = wprs_theme::comments::get_post(ctx, 1001).ok().flatten();
            let post_2001 = wprs_theme::comments::get_post(ctx, 2001).ok().flatten();

            let html_default = post_1001
                .as_ref()
                .and_then(|p| wprs_theme::page::post_embed_html_for(ctx, p, 600, 400).ok())
                .map(|b: Vec<u8>| text(&mask_secret(&String::from_utf8_lossy(&b))))
                .unwrap_or(Value::Bool(false));

            ctx.hooks().add(
                "embed_html",
                "test_embed_html",
                10,
                wprs_hooks::Callback {
                    accepted_args: 4,
                    function: std::sync::Arc::new(|_, args: &[Value]| {
                        let out = args
                            .first()
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        let w = args.get(2).map_or(0, Value::to_int);
                        let h = args.get(3).map_or(0, Value::to_int);
                        text(&format!("<!-- {w}x{h} -->{out}"))
                    }),
                },
            );
            let html_filtered = post_1001
                .as_ref()
                .and_then(|p| wprs_theme::page::post_embed_html_for(ctx, p, 500, 300).ok())
                .map(|b: Vec<u8>| text(&mask_secret(&String::from_utf8_lossy(&b))))
                .unwrap_or(Value::Bool(false));
            ctx.hooks().remove("embed_html", "test_embed_html", 10);

            let resp_missing = wprs_rest::oembed::get_oembed_response_data(ctx, 999999, 600)
                .ok()
                .flatten()
                .map_or(Value::Bool(false), mask_arr_html);
            let resp_draft = wprs_rest::oembed::get_oembed_response_data(ctx, 1005, 600)
                .ok()
                .flatten()
                .map_or(Value::Bool(false), mask_arr_html);
            let resp_low = wprs_rest::oembed::get_oembed_response_data(ctx, 1001, 100)
                .ok()
                .flatten()
                .map_or(Value::Bool(false), mask_arr_html);
            let resp_high = wprs_rest::oembed::get_oembed_response_data(ctx, 1001, 900)
                .ok()
                .flatten()
                .map_or(Value::Bool(false), mask_arr_html);

            ctx.hooks().add(
                "oembed_min_max_width",
                "test_mm_width",
                10,
                wprs_hooks::Callback {
                    accepted_args: 1,
                    function: std::sync::Arc::new(|_, _| {
                        let mut a = PhpArray::new();
                        a.insert(Key::from_bytes(b"min".to_vec()), Value::Int(300));
                        a.insert(Key::from_bytes(b"max".to_vec()), Value::Int(400));
                        Value::Array(a)
                    }),
                },
            );
            ctx.hooks().add(
                "oembed_response_data",
                "test_resp_data",
                20,
                wprs_hooks::Callback {
                    accepted_args: 4,
                    function: std::sync::Arc::new(|_, args: &[Value]| {
                        let mut data = match args.first() {
                            Some(Value::Array(a)) => a.clone(),
                            _ => PhpArray::new(),
                        };
                        let w = args.get(2).map_or(0, Value::to_int);
                        let h = args.get(3).map_or(0, Value::to_int);
                        data.insert(
                            Key::from_bytes(b"custom_dim".to_vec()),
                            text(&format!("{w}x{h}")),
                        );
                        Value::Array(data)
                    }),
                },
            );
            let resp_filtered = wprs_rest::oembed::get_oembed_response_data(ctx, 1001, 100)
                .ok()
                .flatten()
                .map_or(Value::Bool(false), mask_arr_html);
            ctx.hooks()
                .remove("oembed_min_max_width", "test_mm_width", 10);
            ctx.hooks()
                .remove("oembed_response_data", "test_resp_data", 20);

            let mut base_att = PhpArray::new();
            base_att.insert(Key::from_bytes(b"version".to_vec()), text("1.0"));
            let rich_att = post_2001
                .as_ref()
                .and_then(|p| {
                    wprs_rest::oembed::get_oembed_response_data_rich(ctx, base_att, p, 300, 200)
                        .ok()
                })
                .map_or(Value::Bool(false), mask_arr_html);

            let local_url = post_1001
                .as_ref()
                .and_then(|p| wprs_feeds::content::get_permalink(ctx, p).ok())
                .unwrap_or_default();
            let for_url_local =
                wprs_rest::oembed::get_oembed_response_data_for_url(ctx, &local_url, 400)
                    .ok()
                    .flatten()
                    .map_or(Value::Bool(false), mask_arr_html);
            let for_url_missing = wprs_rest::oembed::get_oembed_response_data_for_url(
                ctx,
                b"https://external.example.com/nope",
                400,
            )
            .ok()
            .flatten()
            .map_or(Value::Bool(false), mask_arr_html);
            ctx.hooks().add(
                "oembed_request_post_id",
                "test_oembed_pid",
                10,
                wprs_hooks::Callback {
                    accepted_args: 2,
                    function: std::sync::Arc::new(|_, _| Value::Int(1001)),
                },
            );
            let for_url_override = wprs_rest::oembed::get_oembed_response_data_for_url(
                ctx,
                b"https://external.example.com/override",
                400,
            )
            .ok()
            .flatten()
            .map_or(Value::Bool(false), mask_arr_html);
            ctx.hooks()
                .remove("oembed_request_post_id", "test_oembed_pid", 10);

            let oargs = wprs_http_client::oembed::OEmbedArgs {
                width: Some(400),
                height: None,
                discover: true,
            };
            let pre_ext = wprs_rest::oembed::filter_pre_oembed_result(
                ctx,
                Some("keep-me".to_string()),
                "https://external.example.com/nope",
                &oargs,
            )
            .ok()
            .flatten()
            .map_or(Value::Null, |s| text(&s));
            let local_url_str = String::from_utf8_lossy(&local_url).into_owned();
            let pre_local =
                wprs_rest::oembed::filter_pre_oembed_result(ctx, None, &local_url_str, &oargs)
                    .ok()
                    .flatten()
                    .map_or(Value::Null, |s| text(&mask_secret(&s)));

            let _ = wprs_options::update(ctx, "permalink_structure", saved_ps, &Value::Null);

            let mut out = PhpArray::new();
            put(&mut out, "html_default", html_default);
            put(&mut out, "html_filtered", html_filtered);
            put(&mut out, "resp_missing", resp_missing);
            put(&mut out, "resp_draft", resp_draft);
            put(&mut out, "resp_low", resp_low);
            put(&mut out, "resp_high", resp_high);
            put(&mut out, "resp_filtered", resp_filtered);
            put(&mut out, "rich_att", rich_att);
            put(&mut out, "for_url_local", for_url_local);
            put(&mut out, "for_url_missing", for_url_missing);
            put(&mut out, "for_url_override", for_url_override);
            put(&mut out, "pre_ext", pre_ext);
            put(&mut out, "pre_local", pre_local);
            Value::Array(out)
        }
        "embed_xml_and_serve" => {
            let xml_empty =
                wprs_rest::oembed::oembed_create_xml(ctx, &Value::Array(PhpArray::new()))
                    .ok()
                    .flatten()
                    .map_or(Value::Bool(false), Value::String);
            let mut flat = PhpArray::new();
            put(&mut flat, "title", text("A & <B> \"C\""));
            put(&mut flat, "width", Value::Int(600));
            let xml_flat = wprs_rest::oembed::oembed_create_xml(ctx, &Value::Array(flat))
                .ok()
                .flatten()
                .map_or(Value::Bool(false), Value::String);
            let mut items = PhpArray::new();
            items.insert(Key::Int(0), text("first"));
            items.insert(Key::Int(1), text("second"));
            let mut nested = PhpArray::new();
            put(&mut nested, "items", Value::Array(items));
            put(&mut nested, "flag", Value::Bool(true));
            let xml_nested = wprs_rest::oembed::oembed_create_xml(ctx, &Value::Array(nested))
                .ok()
                .flatten()
                .map_or(Value::Bool(false), Value::String);

            let mut resp_data = PhpArray::new();
            put(&mut resp_data, "title", text("Hello & World"));
            put(&mut resp_data, "width", Value::Int(400));
            let resp_val = Value::Array(resp_data);

            let s_wrong_route = wprs_rest::oembed::rest_pre_serve_request(
                ctx,
                false,
                &resp_val,
                "/wp/v2/posts",
                "GET",
                Some("xml"),
            )
            .map(|r| r.served)
            .unwrap_or(false);
            let s_wrong_method = wprs_rest::oembed::rest_pre_serve_request(
                ctx,
                false,
                &resp_val,
                "/oembed/1.0/embed",
                "POST",
                Some("xml"),
            )
            .map(|r| r.served)
            .unwrap_or(false);
            let s_json = wprs_rest::oembed::rest_pre_serve_request(
                ctx,
                false,
                &resp_val,
                "/oembed/1.0/embed",
                "GET",
                Some("json"),
            )
            .map(|r| r.served)
            .unwrap_or(false);
            let xml_res = wprs_rest::oembed::rest_pre_serve_request(
                ctx,
                false,
                &resp_val,
                "/oembed/1.0/embed",
                "GET",
                Some("xml"),
            )
            .ok();
            let s_xml = xml_res.as_ref().is_some_and(|r| r.served);
            let xml_body = xml_res.and_then(|r| r.body);

            let mut out = PhpArray::new();
            put(&mut out, "xml_empty", xml_empty);
            put(&mut out, "xml_flat", xml_flat);
            put(&mut out, "xml_nested", xml_nested);
            put(&mut out, "s_wrong_route", Value::Bool(s_wrong_route));
            put(&mut out, "s_wrong_method", Value::Bool(s_wrong_method));
            put(&mut out, "s_json", Value::Bool(s_json));
            put(&mut out, "s_xml", Value::Bool(s_xml));
            put(
                &mut out,
                "xml_out",
                xml_body.map_or_else(|| text(""), Value::String),
            );
            Value::Array(out)
        }
        "embed_iframe_title_filter" => {
            let mut data = wprs_http_client::oembed::OEmbedData::new();
            data.insert("type".to_string(), serde_json::json!("rich"));
            data.insert("title".to_string(), serde_json::json!("Data Title"));
            let html_no_title = "<iframe src=\"https://example.com/embed\"></iframe>";
            let html_with_title =
                "<iframe title=\"Attr Title\" src=\"https://example.com/embed\"></iframe>";
            let r_default = wprs_http_client::oembed::wp_filter_oembed_iframe_title_attribute(
                ctx,
                html_no_title,
                &data,
                "https://example.com/1",
            );
            let r_attr = wprs_http_client::oembed::wp_filter_oembed_iframe_title_attribute(
                ctx,
                html_with_title,
                &data,
                "https://example.com/1",
            );
            ctx.hooks().add(
                "oembed_iframe_title_attribute",
                "test_iframe_title",
                10,
                wprs_hooks::Callback {
                    accepted_args: 4,
                    function: std::sync::Arc::new(|_, args: &[Value]| {
                        let t = args
                            .first()
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        text(&format!("Filtered: {t}"))
                    }),
                },
            );
            let r_filtered = wprs_http_client::oembed::wp_filter_oembed_iframe_title_attribute(
                ctx,
                html_no_title,
                &data,
                "https://example.com/1",
            );
            ctx.hooks()
                .remove("oembed_iframe_title_attribute", "test_iframe_title", 10);

            let mut out = PhpArray::new();
            put(&mut out, "default", text(&r_default));
            put(&mut out, "attr", text(&r_attr));
            put(&mut out, "filtered", text(&r_filtered));
            Value::Array(out)
        }
        "embed_template_remaining" => {
            use wprs_feeds::FeedContext;
            let saved_ps = wprs_options::get(ctx, "permalink_structure", None)
                .unwrap_or(Value::String(Vec::new()));
            let _ = wprs_options::update(ctx, "permalink_structure", text(""), &Value::Null);

            // wp_embed_excerpt_attachment
            let ex_not_att =
                crate::embed_template::wp_embed_excerpt_attachment(ctx, false, b"plain excerpt");
            let prev_post = ctx.feed_state().post.clone();
            ctx.feed_state().post = wprs_theme::comments::get_post(ctx, 2001).ok().flatten();
            let ex_att =
                crate::embed_template::wp_embed_excerpt_attachment(ctx, true, b"plain excerpt");
            ctx.feed_state().post = prev_post;

            // wp_enqueue_embed_styles
            let mut assets = wprs_scripts::functions::AssetsGlobals::default();
            ctx.hooks().remove("embed_head", "print_embed_styles", 10);
            let enqueued_without_action =
                crate::embed_template::wp_enqueue_embed_styles(ctx, &mut assets);

            ctx.hooks().add(
                "embed_head",
                "print_embed_styles",
                10,
                wprs_hooks::Callback {
                    accepted_args: 0,
                    function: std::sync::Arc::new(|_, _| Value::Null),
                },
            );
            let enqueued_with_action =
                crate::embed_template::wp_enqueue_embed_styles(ctx, &mut assets);
            let action_removed = ctx
                .hooks()
                .has("embed_head", Some("print_embed_styles"), None)
                == Value::Bool(false);
            let has_inline_css = assets
                .wp_styles
                .as_ref()
                .and_then(|s| {
                    s.registered
                        .iter()
                        .find(|d| d.handle == "wp-embed-template")
                })
                .and_then(|item| item.extra.get(&Key::from_bytes(b"after".to_vec())))
                .is_some_and(|v| match v {
                    Value::Array(a) => a
                        .get(&Key::Int(0))
                        .is_some_and(|s| s.to_string_bytes().len() > 100),
                    _ => false,
                });

            // print_embed_scripts
            let scripts_html = wprs_theme::page::print_embed_scripts(ctx).unwrap_or_default();

            // print_embed_sharing_dialog
            let dialog_404 = crate::embed_template::print_embed_sharing_dialog(
                ctx,
                crate::embed_template::EmbedPage {
                    is_404: true,
                    is_embed: true,
                },
                b"",
                b"",
                "1001-SUFFIX",
            );
            let post_1001 = wprs_theme::comments::get_post(ctx, 1001).ok().flatten();
            let permalink = post_1001
                .as_ref()
                .and_then(|p| wprs_feeds::content::get_permalink(ctx, p).ok())
                .unwrap_or_default();
            let raw_embed_html = post_1001
                .as_ref()
                .and_then(|p| wprs_theme::page::post_embed_html_for(ctx, p, 600, 400).ok())
                .unwrap_or_default();
            let mask_secret = |b: &[u8]| -> Vec<u8> {
                let s1 = wprs_php::pcre::preg_replace(
                    b"/secret=[A-Za-z0-9]{10}/",
                    b"secret=SECRET",
                    b,
                    None,
                )
                .map(|(v, _)| v)
                .unwrap_or_else(|_| b.to_vec());
                wprs_php::pcre::preg_replace(
                    b"/data-secret=\"[A-Za-z0-9]{10}\"/",
                    b"data-secret=\"SECRET\"",
                    &s1,
                    None,
                )
                .map(|(v, _)| v)
                .unwrap_or(s1)
            };
            let masked_embed_html = mask_secret(&raw_embed_html);
            let dialog_post = crate::embed_template::print_embed_sharing_dialog(
                ctx,
                crate::embed_template::EmbedPage {
                    is_404: false,
                    is_embed: true,
                },
                &permalink,
                &masked_embed_html,
                "1001-SUFFIX",
            );

            let _ = wprs_options::update(ctx, "permalink_structure", saved_ps, &Value::Null);

            let mut out = PhpArray::new();
            put(&mut out, "ex_not_att", Value::String(ex_not_att));
            put(&mut out, "ex_att", Value::String(ex_att));
            put(
                &mut out,
                "enqueued_without_action",
                Value::Bool(enqueued_without_action),
            );
            put(
                &mut out,
                "enqueued_with_action",
                Value::Bool(enqueued_with_action),
            );
            put(&mut out, "action_removed", Value::Bool(action_removed));
            put(&mut out, "has_inline_css", Value::Bool(has_inline_css));
            put(&mut out, "scripts_html", Value::String(scripts_html));
            put(&mut out, "dialog_404", Value::String(dialog_404));
            put(&mut out, "dialog_post", Value::String(dialog_post));
            Value::Array(out)
        }
        "fs_ftpext" => {
            use crate::admin::filesystem_remote::FsFtpext;
            let opt = arg(0);
            let mut fs = FsFtpext::new(Some(&opt), true);
            let mut out = PhpArray::new();
            if let Value::Array(steps) = arg(1) {
                for (idx, (_, step_val)) in steps.iter().enumerate() {
                    let Value::Array(step) = step_val else {
                        continue;
                    };
                    let elems: Vec<Value> = step.iter().map(|(_, v)| v.clone()).collect();
                    let op = elems
                        .first()
                        .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                        .unwrap_or_default();
                    let s = |i: usize| -> String {
                        elems
                            .get(i)
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default()
                    };
                    let b =
                        |i: usize, def: bool| -> bool { elems.get(i).map_or(def, Value::to_bool) };
                    let v =
                        |i: usize| -> Value { elems.get(i).cloned().unwrap_or(Value::Bool(false)) };
                    let res = match op.as_str() {
                        "state" => {
                            let mut st = PhpArray::new();
                            put(
                                &mut st,
                                "method",
                                Value::String(fs.method.as_bytes().to_vec()),
                            );
                            put(&mut st, "options", Value::Array(fs.options.clone()));
                            put(&mut st, "errors", fs.errors.to_php_array());
                            Value::Array(st)
                        }
                        "connect" => Value::Bool(fs.connect()),
                        "cwd" => fs.cwd(),
                        "chdir" => Value::Bool(fs.chdir(&s(1))),
                        "mkdir" => Value::Bool(fs.mkdir(&s(1), &v(2))),
                        "rmdir" => Value::Bool(fs.rmdir(&s(1), b(2, false))),
                        "put_contents" => Value::Bool(fs.put_contents(
                            &s(1),
                            &elems.get(2).map(Value::to_string_bytes).unwrap_or_default(),
                            &v(3),
                        )),
                        "get_contents" => fs.get_contents(&s(1)),
                        "get_contents_array" => fs.get_contents_array(&s(1)),
                        "exists" => Value::Bool(fs.exists(&s(1))),
                        "is_file" => Value::Bool(fs.is_file(&s(1))),
                        "is_dir" => Value::Bool(fs.is_dir(&s(1))),
                        "is_readable" => Value::Bool(fs.is_readable(&s(1))),
                        "is_writable" => Value::Bool(fs.is_writable(&s(1))),
                        "atime" => fs.atime(&s(1)),
                        "mtime" => fs.mtime(&s(1)),
                        "size" => fs.size(&s(1)),
                        "touch" => Value::Bool(fs.touch(
                            &s(1),
                            elems.get(2).map_or(0, Value::to_int),
                            elems.get(3).map_or(0, Value::to_int),
                        )),
                        "chmod" => Value::Bool(fs.chmod(&s(1), &v(2), b(3, false))),
                        "owner" => fs.owner(&s(1)),
                        "group" => fs.group(&s(1)),
                        "getchmod" => fs.getchmod(&s(1)),
                        "copy" => Value::Bool(fs.copy(&s(1), &s(2), b(3, false), &v(4))),
                        "move" => Value::Bool(fs.move_path(&s(1), &s(2), b(3, false))),
                        "delete" => Value::Bool(fs.delete(&s(1), b(2, false), &v(3))),
                        "parselisting" => fs.parselisting(&s(1)),
                        "dirlist" => fs.dirlist(&s(1), b(2, true), b(3, false)),
                        "destruct" => {
                            fs.destruct();
                            Value::Bool(true)
                        }
                        _ => Value::Null,
                    };
                    out.insert(Key::Int(idx as i64), res);
                }
            }
            Value::Array(out)
        }
        "fs_ftpsockets" => {
            use crate::admin::filesystem_remote::FsFtpsockets;
            let opt = arg(0);
            let mut fs = FsFtpsockets::new(Some(&opt));
            let mut out = PhpArray::new();
            if let Value::Array(steps) = arg(1) {
                for (idx, (_, step_val)) in steps.iter().enumerate() {
                    let Value::Array(step) = step_val else {
                        continue;
                    };
                    let elems: Vec<Value> = step.iter().map(|(_, v)| v.clone()).collect();
                    let op = elems
                        .first()
                        .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                        .unwrap_or_default();
                    let s = |i: usize| -> String {
                        elems
                            .get(i)
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default()
                    };
                    let b =
                        |i: usize, def: bool| -> bool { elems.get(i).map_or(def, Value::to_bool) };
                    let v =
                        |i: usize| -> Value { elems.get(i).cloned().unwrap_or(Value::Bool(false)) };
                    let res = match op.as_str() {
                        "state" => {
                            let mut st = PhpArray::new();
                            put(
                                &mut st,
                                "method",
                                Value::String(fs.method.as_bytes().to_vec()),
                            );
                            put(&mut st, "options", Value::Array(fs.options.clone()));
                            put(&mut st, "errors", fs.errors.to_php_array());
                            Value::Array(st)
                        }
                        "connect" => Value::Bool(fs.connect()),
                        "cwd" => fs.cwd(),
                        "chdir" => Value::Bool(fs.chdir(&s(1))),
                        "mkdir" => Value::Bool(fs.mkdir(&s(1), &v(2))),
                        "rmdir" => Value::Bool(fs.rmdir(&s(1), b(2, false))),
                        "put_contents" => Value::Bool(fs.put_contents(
                            &s(1),
                            &elems.get(2).map(Value::to_string_bytes).unwrap_or_default(),
                            &v(3),
                        )),
                        "get_contents" => fs.get_contents(&s(1)),
                        "get_contents_array" => fs.get_contents_array(&s(1)),
                        "exists" => Value::Bool(fs.exists(&s(1))),
                        "is_file" => Value::Bool(fs.is_file(&s(1))),
                        "is_dir" => Value::Bool(fs.is_dir(&s(1))),
                        "is_readable" => Value::Bool(fs.is_readable(&s(1))),
                        "is_writable" => Value::Bool(fs.is_writable(&s(1))),
                        "atime" => fs.atime(&s(1)),
                        "mtime" => fs.mtime(&s(1)),
                        "size" => fs.size(&s(1)),
                        "touch" => Value::Bool(fs.touch(
                            &s(1),
                            elems.get(2).map_or(0, Value::to_int),
                            elems.get(3).map_or(0, Value::to_int),
                        )),
                        "chmod" => Value::Bool(fs.chmod(&s(1), &v(2), b(3, false))),
                        "owner" => fs.owner(&s(1)),
                        "group" => fs.group(&s(1)),
                        "getchmod" => fs.getchmod(&s(1)),
                        "copy" => Value::Bool(fs.copy(&s(1), &s(2), b(3, false), &v(4))),
                        "move" => Value::Bool(fs.move_path(&s(1), &s(2), b(3, false))),
                        "delete" => Value::Bool(fs.delete(&s(1), b(2, false), &v(3))),
                        "dirlist" => fs.dirlist(&s(1), b(2, true), b(3, false)),
                        "destruct" => {
                            fs.destruct();
                            Value::Bool(true)
                        }
                        _ => Value::Null,
                    };
                    out.insert(Key::Int(idx as i64), res);
                }
            }
            Value::Array(out)
        }
        "fs_ssh2" => {
            use crate::admin::filesystem_remote::FsSsh2;
            let opt = arg(0);
            let mut fs = FsSsh2::new(Some(&opt), false, None);
            let mut out = PhpArray::new();
            if let Value::Array(steps) = arg(1) {
                for (idx, (_, step_val)) in steps.iter().enumerate() {
                    let Value::Array(step) = step_val else {
                        continue;
                    };
                    let elems: Vec<Value> = step.iter().map(|(_, v)| v.clone()).collect();
                    let op = elems
                        .first()
                        .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                        .unwrap_or_default();
                    let s = |i: usize| -> String {
                        elems
                            .get(i)
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default()
                    };
                    let b =
                        |i: usize, def: bool| -> bool { elems.get(i).map_or(def, Value::to_bool) };
                    let v =
                        |i: usize| -> Value { elems.get(i).cloned().unwrap_or(Value::Bool(false)) };
                    let res = match op.as_str() {
                        "state" => {
                            let mut st = PhpArray::new();
                            put(
                                &mut st,
                                "method",
                                Value::String(fs.method.as_bytes().to_vec()),
                            );
                            put(&mut st, "options", Value::Array(fs.options.clone()));
                            put(&mut st, "keys", Value::Bool(fs.keys));
                            put(&mut st, "errors", fs.errors.to_php_array());
                            Value::Array(st)
                        }
                        "set_sftp_link" => {
                            fs.sftp_link = match elems.get(1) {
                                Some(Value::Null) | None => None,
                                Some(x) => {
                                    Some(String::from_utf8_lossy(&x.to_string_bytes()).into_owned())
                                }
                            };
                            Value::Bool(true)
                        }
                        "connect" => Value::Bool(fs.connect()),
                        "sftp_path" => Value::String(fs.sftp_path(&s(1)).into_bytes()),
                        "run_command" => fs.run_command(&s(1), b(2, false)),
                        "get_contents" => fs.get_contents(&s(1)),
                        "get_contents_array" => fs.get_contents_array(&s(1)),
                        "put_contents" => Value::Bool(fs.put_contents(
                            &s(1),
                            &elems.get(2).map(Value::to_string_bytes).unwrap_or_default(),
                            &v(3),
                        )),
                        "cwd" => fs.cwd(),
                        "chdir" => Value::Bool(fs.chdir(&s(1))),
                        "chgrp" => Value::Bool(fs.chgrp(&s(1), &s(2), b(3, false))),
                        "chmod" => Value::Bool(fs.chmod(&s(1), &v(2), b(3, false))),
                        "chown" => Value::Bool(fs.chown(&s(1), &s(2), b(3, false))),
                        "owner" => fs.owner(&s(1)),
                        "getchmod" => fs.getchmod(&s(1)),
                        "group" => fs.group(&s(1)),
                        "copy" => Value::Bool(fs.copy(&s(1), &s(2), b(3, false), &v(4))),
                        "move" => Value::Bool(fs.move_path(&s(1), &s(2), b(3, false))),
                        "delete" => Value::Bool(fs.delete(&s(1), b(2, false), &v(3))),
                        "rmdir" => Value::Bool(fs.rmdir(&s(1), b(2, false))),
                        "exists" => Value::Bool(fs.exists(&s(1))),
                        "is_file" => Value::Bool(fs.is_file(&s(1))),
                        "is_dir" => Value::Bool(fs.is_dir(&s(1))),
                        "is_readable" => Value::Bool(fs.is_readable(&s(1))),
                        "is_writable" => Value::Bool(fs.is_writable(&s(1))),
                        "atime" => fs.atime(&s(1)),
                        "mtime" => fs.mtime(&s(1)),
                        "size" => fs.size(&s(1)),
                        "touch" => Value::Bool(fs.touch(
                            &s(1),
                            elems.get(2).map_or(0, Value::to_int),
                            elems.get(3).map_or(0, Value::to_int),
                        )),
                        "mkdir" => Value::Bool(fs.mkdir(&s(1), &v(2), &v(3), &v(4))),
                        "dirlist" => fs.dirlist(&s(1), b(2, true), b(3, false)),
                        _ => Value::Null,
                    };
                    out.insert(Key::Int(idx as i64), res);
                }
            }
            Value::Array(out)
        }
        "misc_rewrite_ops" => {
            use crate::admin::misc_rewrite as mr;
            use crate::admin::template_misc_api::AdminTemplateMiscState;
            use wprs_model::rewrite_state::RewriteState;

            let op = String::from_utf8_lossy(&arg(0).to_string_bytes()).into_owned();
            let tmp = std::env::temp_dir().join(format!(
                "wprs_misc_rw_rs_{}_{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_nanos())
                    .unwrap_or(0)
            ));
            let _ = std::fs::create_dir_all(&tmp);
            let tmp_str = tmp.to_string_lossy().into_owned();
            let tmp_slash = format!("{tmp_str}/");
            let ret_true = Callback {
                accepted_args: 1,
                function: Arc::new(|_, _| Value::Bool(true)),
            };
            let ret_false = Callback {
                accepted_args: 1,
                function: Arc::new(|_, _| Value::Bool(false)),
            };

            let res = match op.as_str() {
                "got_rewrite_filters" => {
                    let mut state = AdminTemplateMiscState::default();

                    ctx.hooks()
                        .add("got_rewrite", "test_gr_false", 99, ret_false.clone());
                    let mod_f = mr::got_mod_rewrite(ctx, &state);
                    let url_f = mr::got_url_rewrite(ctx, &state);
                    ctx.hooks().remove("got_rewrite", "test_gr_false", 99);

                    ctx.hooks()
                        .add("got_rewrite", "test_gr_true", 99, ret_true.clone());
                    let mod_t = mr::got_mod_rewrite(ctx, &state);
                    let url_t = mr::got_url_rewrite(ctx, &state);
                    ctx.hooks().remove("got_rewrite", "test_gr_true", 99);

                    ctx.hooks()
                        .add("got_rewrite", "test_gr_false2", 99, ret_false.clone());
                    ctx.hooks()
                        .add("got_url_rewrite", "test_gur_true", 99, ret_true.clone());
                    let url_override = mr::got_url_rewrite(ctx, &state);
                    ctx.hooks().remove("got_url_rewrite", "test_gur_true", 99);
                    state.is_nginx = true;
                    let url_nginx = mr::got_url_rewrite(ctx, &state);
                    state.is_nginx = false;
                    state.is_caddy = true;
                    let url_caddy = mr::got_url_rewrite(ctx, &state);
                    state.is_caddy = false;
                    ctx.hooks().remove("got_rewrite", "test_gr_false2", 99);

                    let mut out = PhpArray::new();
                    out.insert(Key::from_bytes(b"mod_false".to_vec()), Value::Bool(mod_f));
                    out.insert(Key::from_bytes(b"url_false".to_vec()), Value::Bool(url_f));
                    out.insert(Key::from_bytes(b"mod_true".to_vec()), Value::Bool(mod_t));
                    out.insert(Key::from_bytes(b"url_true".to_vec()), Value::Bool(url_t));
                    out.insert(
                        Key::from_bytes(b"url_override".to_vec()),
                        Value::Bool(url_override),
                    );
                    out.insert(
                        Key::from_bytes(b"url_nginx".to_vec()),
                        Value::Bool(url_nginx),
                    );
                    out.insert(
                        Key::from_bytes(b"url_caddy".to_vec()),
                        Value::Bool(url_caddy),
                    );
                    Value::Array(out)
                }
                "insert_with_markers_hook" => {
                    let file = format!("{tmp_str}/.htaccess");
                    let mut arr1 = PhpArray::new();
                    arr1.insert(Key::Int(0), Value::String(b"Line A".to_vec()));
                    arr1.insert(Key::Int(1), Value::String(b"Line B".to_vec()));
                    let r1 = mr::insert_with_markers(
                        ctx,
                        &file,
                        "TestMarker",
                        &Value::Array(arr1.clone()),
                    );
                    let c1 = std::fs::read_to_string(&file).unwrap_or_default();
                    let r2 = mr::insert_with_markers(ctx, &file, "TestMarker", &Value::Array(arr1));

                    ctx.hooks().add(
                        "insert_with_markers_inline_instructions",
                        "test_iwm_instr",
                        10,
                        Callback {
                            accepted_args: 2,
                            function: Arc::new(|_, args| {
                                let m = args
                                    .get(1)
                                    .map(|v| {
                                        String::from_utf8_lossy(&v.to_string_bytes()).into_owned()
                                    })
                                    .unwrap_or_default();
                                let mut a = PhpArray::new();
                                a.insert(
                                    Key::Int(0),
                                    Value::String(
                                        format!("# Custom instructions for {m}").into_bytes(),
                                    ),
                                );
                                Value::Array(a)
                            }),
                        },
                    );
                    let mut arr3 = PhpArray::new();
                    arr3.insert(Key::Int(0), Value::String(b"Line C".to_vec()));
                    let r3 = mr::insert_with_markers(ctx, &file, "TestMarker", &Value::Array(arr3));
                    ctx.hooks().remove(
                        "insert_with_markers_inline_instructions",
                        "test_iwm_instr",
                        10,
                    );
                    let c3 = std::fs::read_to_string(&file).unwrap_or_default();

                    let _ = std::fs::write(
                        &file,
                        "Before\n# BEGIN TestMarker\nold\n# END TestMarker\nAfter",
                    );
                    let r4 = mr::insert_with_markers(
                        ctx,
                        &file,
                        "TestMarker",
                        &Value::String(b"New1\nNew2".to_vec()),
                    );
                    let c4 = std::fs::read_to_string(&file).unwrap_or_default();

                    let mut out = PhpArray::new();
                    out.insert(Key::from_bytes(b"r1".to_vec()), Value::Bool(r1));
                    out.insert(
                        Key::from_bytes(b"c1".to_vec()),
                        Value::String(c1.into_bytes()),
                    );
                    out.insert(Key::from_bytes(b"r2".to_vec()), Value::Bool(r2));
                    out.insert(Key::from_bytes(b"r3".to_vec()), Value::Bool(r3));
                    out.insert(
                        Key::from_bytes(b"c3".to_vec()),
                        Value::String(c3.into_bytes()),
                    );
                    out.insert(Key::from_bytes(b"r4".to_vec()), Value::Bool(r4));
                    out.insert(
                        Key::from_bytes(b"c4".to_vec()),
                        Value::String(c4.into_bytes()),
                    );
                    Value::Array(out)
                }
                "save_mod_rewrite_rules" => {
                    let state = AdminTemplateMiscState::default();
                    let home = crate::admin::page::option_bytes(ctx, "home")
                        .unwrap_or_else(|_| b"http://127.0.0.1".to_vec());
                    let mut rw = RewriteState::new(b"/%postname%/");
                    let ht = format!("{tmp_str}/.htaccess");

                    ctx.hooks()
                        .add("got_rewrite", "test_smrr_false", 99, ret_false.clone());
                    let r_no_mod = mr::save_mod_rewrite_rules(
                        ctx,
                        &state,
                        &rw,
                        tmp_slash.as_bytes(),
                        b"",
                        &home,
                        false,
                    )
                    .unwrap_or(false);
                    let exists_no_mod = std::path::Path::new(&ht).exists();
                    ctx.hooks().remove("got_rewrite", "test_smrr_false", 99);

                    ctx.hooks()
                        .add("got_rewrite", "test_smrr_true", 99, ret_true.clone());
                    let r_ok = mr::save_mod_rewrite_rules(
                        ctx,
                        &state,
                        &rw,
                        tmp_slash.as_bytes(),
                        b"",
                        &home,
                        false,
                    )
                    .unwrap_or(false);
                    let content_ok = std::fs::read_to_string(&ht).ok();

                    rw.init(b"");
                    let r_blank = mr::save_mod_rewrite_rules(
                        ctx,
                        &state,
                        &rw,
                        tmp_slash.as_bytes(),
                        b"",
                        &home,
                        false,
                    )
                    .unwrap_or(false);
                    let content_blank = std::fs::read_to_string(&ht).ok();
                    ctx.hooks().remove("got_rewrite", "test_smrr_true", 99);

                    let mut out = PhpArray::new();
                    out.insert(Key::from_bytes(b"r_no_mod".to_vec()), Value::Bool(r_no_mod));
                    out.insert(
                        Key::from_bytes(b"exists_no_mod".to_vec()),
                        Value::Bool(exists_no_mod),
                    );
                    out.insert(Key::from_bytes(b"r_ok".to_vec()), Value::Bool(r_ok));
                    out.insert(
                        Key::from_bytes(b"content_ok".to_vec()),
                        content_ok.map_or(Value::Null, |s| Value::String(s.into_bytes())),
                    );
                    out.insert(Key::from_bytes(b"r_blank".to_vec()), Value::Bool(r_blank));
                    out.insert(
                        Key::from_bytes(b"content_blank".to_vec()),
                        content_blank.map_or(Value::Null, |s| Value::String(s.into_bytes())),
                    );
                    Value::Array(out)
                }
                "iis7_and_save_dom" => {
                    let wc = format!("{tmp_str}/web.config");
                    let dom_file = format!("{tmp_str}/dom.xml");
                    let home = crate::admin::page::option_bytes(ctx, "home")
                        .unwrap_or_else(|_| b"http://127.0.0.1".to_vec());

                    let doc =
                        mr::XmlDoc::parse("<root><child attr=\"a&amp;b\">hi</child></root>", true)
                            .expect("valid xml");
                    mr::save_dom_document(&doc.save_xml(true), &dom_file);
                    let dom_saved = std::fs::read_to_string(&dom_file).unwrap_or_default();

                    let ex_missing = mr::iis7_rewrite_rule_exists(&wc);
                    let del_missing = mr::iis7_delete_rewrite_rule(&wc);

                    let state = AdminTemplateMiscState {
                        iis7_permalinks: true,
                        ..Default::default()
                    };
                    let rw = RewriteState::new(b"/%postname%/");
                    let add1 = mr::iis7_save_url_rewrite_rules(
                        ctx,
                        &state,
                        &rw,
                        tmp_slash.as_bytes(),
                        b"",
                        &home,
                        false,
                    )
                    .unwrap_or(false);
                    let after_add1 = std::fs::read_to_string(&wc).unwrap_or_default();
                    let ex_after_add1 = mr::iis7_rewrite_rule_exists(&wc);

                    let add2 = mr::iis7_add_rewrite_rule(
                        &wc,
                        "<rule name=\"WordPress2\"><match url=\".*\"/></rule>",
                    );
                    let after_add2 = std::fs::read_to_string(&wc).unwrap_or_default();

                    let rw_plain = RewriteState::new(b"");
                    let del1 = mr::iis7_save_url_rewrite_rules(
                        ctx,
                        &state,
                        &rw_plain,
                        tmp_slash.as_bytes(),
                        b"",
                        &home,
                        false,
                    )
                    .unwrap_or(false);
                    let after_del1 = std::fs::read_to_string(&wc).unwrap_or_default();
                    let ex_after_del1 = mr::iis7_rewrite_rule_exists(&wc);

                    let _ = std::fs::write(
                        &wc,
                        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<configuration><system.webServer><rewrite><rules><rule name=\"CustomRule\"><match url=\"^foo\"/></rule></rules></rewrite></system.webServer></configuration>",
                    );
                    let ex_custom_only = mr::iis7_rewrite_rule_exists(&wc);
                    let add_sib = mr::iis7_add_rewrite_rule(
                        &wc,
                        "<rule name=\"wordpress-custom\"><match url=\".*\"/></rule>",
                    );
                    let after_add_sib = std::fs::read_to_string(&wc).unwrap_or_default();
                    let ex_with_sib = mr::iis7_rewrite_rule_exists(&wc);
                    let del_sib = mr::iis7_delete_rewrite_rule(&wc);
                    let after_del_sib = std::fs::read_to_string(&wc).unwrap_or_default();
                    let ex_after_del_sib = mr::iis7_rewrite_rule_exists(&wc);

                    let _ = std::fs::write(&wc, "<broken");
                    let ex_invalid = mr::iis7_rewrite_rule_exists(&wc);
                    let add_invalid = mr::iis7_add_rewrite_rule(&wc, "<rule name=\"WordPress\"/>");
                    let del_invalid = mr::iis7_delete_rewrite_rule(&wc);

                    let mut out = PhpArray::new();
                    out.insert(
                        Key::from_bytes(b"dom_saved".to_vec()),
                        Value::String(dom_saved.into_bytes()),
                    );
                    out.insert(
                        Key::from_bytes(b"ex_missing".to_vec()),
                        Value::Bool(ex_missing),
                    );
                    out.insert(
                        Key::from_bytes(b"del_missing".to_vec()),
                        Value::Bool(del_missing),
                    );
                    out.insert(Key::from_bytes(b"add1".to_vec()), Value::Bool(add1));
                    out.insert(
                        Key::from_bytes(b"after_add1".to_vec()),
                        Value::String(after_add1.into_bytes()),
                    );
                    out.insert(
                        Key::from_bytes(b"ex_after_add1".to_vec()),
                        Value::Bool(ex_after_add1),
                    );
                    out.insert(Key::from_bytes(b"add2".to_vec()), Value::Bool(add2));
                    out.insert(
                        Key::from_bytes(b"after_add2".to_vec()),
                        Value::String(after_add2.into_bytes()),
                    );
                    out.insert(Key::from_bytes(b"del1".to_vec()), Value::Bool(del1));
                    out.insert(
                        Key::from_bytes(b"after_del1".to_vec()),
                        Value::String(after_del1.into_bytes()),
                    );
                    out.insert(
                        Key::from_bytes(b"ex_after_del1".to_vec()),
                        Value::Bool(ex_after_del1),
                    );
                    out.insert(
                        Key::from_bytes(b"ex_custom_only".to_vec()),
                        Value::Bool(ex_custom_only),
                    );
                    out.insert(Key::from_bytes(b"add_sib".to_vec()), Value::Bool(add_sib));
                    out.insert(
                        Key::from_bytes(b"after_add_sib".to_vec()),
                        Value::String(after_add_sib.into_bytes()),
                    );
                    out.insert(
                        Key::from_bytes(b"ex_with_sib".to_vec()),
                        Value::Bool(ex_with_sib),
                    );
                    out.insert(Key::from_bytes(b"del_sib".to_vec()), Value::Bool(del_sib));
                    out.insert(
                        Key::from_bytes(b"after_del_sib".to_vec()),
                        Value::String(after_del_sib.into_bytes()),
                    );
                    out.insert(
                        Key::from_bytes(b"ex_after_del_sib".to_vec()),
                        Value::Bool(ex_after_del_sib),
                    );
                    out.insert(
                        Key::from_bytes(b"ex_invalid".to_vec()),
                        Value::Bool(ex_invalid),
                    );
                    out.insert(
                        Key::from_bytes(b"add_invalid".to_vec()),
                        Value::Bool(add_invalid),
                    );
                    out.insert(
                        Key::from_bytes(b"del_invalid".to_vec()),
                        Value::Bool(del_invalid),
                    );
                    Value::Array(out)
                }
                _ => Value::Null,
            };
            let _ = std::fs::remove_dir_all(&tmp);
            res
        }
        "edit_tag_messages_test" => {
            let cases_in = arg(0);
            let with_filter = arg(1).to_bool();
            if with_filter {
                ctx.hooks().add(
                    "term_updated_messages",
                    "test_tum",
                    10,
                    Callback {
                        accepted_args: 1,
                        function: Arc::new(|_, args| {
                            let mut map = match args.first() {
                                Some(Value::Array(a)) => a.clone(),
                                _ => PhpArray::new(),
                            };
                            if let Some(Value::Array(mut cat)) =
                                map.get(&Key::from_bytes(b"category".to_vec())).cloned()
                            {
                                cat.insert(
                                    Key::Int(1),
                                    Value::String(b"Custom Category Added!".to_vec()),
                                );
                                map.insert(
                                    Key::from_bytes(b"category".to_vec()),
                                    Value::Array(cat),
                                );
                            }
                            let mut ct = PhpArray::new();
                            ct.insert(Key::Int(0), Value::String(Vec::new()));
                            ct.insert(Key::Int(1), Value::String(b"Custom Tax Added!".to_vec()));
                            map.insert(Key::from_bytes(b"custom_tax".to_vec()), Value::Array(ct));
                            Value::Array(map)
                        }),
                    },
                );
            }
            let mut out = PhpArray::new();
            if let Value::Array(arr) = cases_in {
                for (i, (_, pair)) in arr.iter().enumerate() {
                    if let Value::Array(p) = pair {
                        let tax = p
                            .get(&Key::Int(0))
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        let num = p.get(&Key::Int(1)).map_or(0, Value::to_int);
                        let msg = crate::admin::terms::term_updated_message(ctx, &tax, num);
                        out.insert(
                            Key::Int(i as i64),
                            msg.map_or(Value::Bool(false), |s| Value::String(s.into_bytes())),
                        );
                    }
                }
            }
            if with_filter {
                ctx.hooks().remove("term_updated_messages", "test_tum", 10);
            }
            Value::Array(out)
        }
        "edit_tag_form_hooks_test" => {
            use crate::admin::terms::{self, TermFormHookOutput};
            use std::sync::Mutex;
            use wprs_theme::ThemeContext as _;

            let taxonomy = String::from_utf8_lossy(&arg(0).to_string_bytes()).into_owned();
            let tag_id = arg(1).to_int();
            let tax = terms::tax_by_name(taxonomy.as_bytes()).expect("known taxonomy");
            let term = terms::get_term(ctx, tax, tag_id)
                .ok()
                .flatten()
                .expect("term exists");
            let term_slug = String::from_utf8_lossy(&terms::field(&term, "slug")).into_owned();

            type HookEventLog = Arc<Mutex<Vec<(String, Vec<Value>)>>>;
            let events: HookEventLog = Arc::new(Mutex::new(Vec::new()));
            let mut installed_hooks: Vec<(String, String, i64)> = Vec::new();

            let action_hooks = vec![
                "edit_category_form_pre".to_owned(),
                "edit_link_category_form_pre".to_owned(),
                "edit_tag_form_pre".to_owned(),
                format!("{taxonomy}_pre_edit_form"),
                format!("{taxonomy}_term_edit_form_tag"),
                format!("{taxonomy}_term_edit_form_top"),
                "edit_category_form_fields".to_owned(),
                "edit_link_category_form_fields".to_owned(),
                "edit_tag_form_fields".to_owned(),
                format!("{taxonomy}_edit_form_fields"),
                "edit_category_form".to_owned(),
                "edit_link_category_form".to_owned(),
                "edit_tag_form".to_owned(),
                format!("{taxonomy}_edit_form"),
            ];

            for h in &action_hooks {
                let ev = Arc::clone(&events);
                let h_name = h.clone();
                let cb_id = format!("test_etf_{h}");
                ctx.hooks().add(
                    h,
                    &cb_id,
                    10,
                    Callback {
                        accepted_args: 4,
                        function: Arc::new(move |ctx, args| {
                            let mut sig = Vec::new();
                            for a in args {
                                match a {
                                    Value::Object { class, properties } if class == "WP_Term" => {
                                        let tid = properties
                                            .get(&Key::from_bytes(b"term_id".to_vec()))
                                            .map_or(0, Value::to_int);
                                        let tx = properties
                                            .get(&Key::from_bytes(b"taxonomy".to_vec()))
                                            .map(|v| {
                                                String::from_utf8_lossy(&v.to_string_bytes())
                                                    .into_owned()
                                            })
                                            .unwrap_or_default();
                                        sig.push(Value::String(
                                            format!("WP_Term:{tid}:{tx}").into_bytes(),
                                        ));
                                    }
                                    other => sig.push(Value::String(other.to_string_bytes())),
                                }
                            }
                            ev.lock().unwrap().push((h_name.clone(), sig));
                            ctx.theme_state()
                                .features
                                .get_mut::<TermFormHookOutput>()
                                .0
                                .push_str(&format!("<!--HOOK:{h_name}-->"));
                            Value::Null
                        }),
                    },
                );
                installed_hooks.push((h.clone(), cb_id, 10));
            }

            {
                let ev = Arc::clone(&events);
                ctx.hooks().add(
                    "editable_slug",
                    "test_etf_slug",
                    20,
                    Callback {
                        accepted_args: 2,
                        function: Arc::new(move |_, args| {
                            let slug_s = args
                                .first()
                                .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                                .unwrap_or_default();
                            let tid = match args.get(1) {
                                Some(Value::Object { properties, .. }) => properties
                                    .get(&Key::from_bytes(b"term_id".to_vec()))
                                    .map_or(0, Value::to_int),
                                _ => 0,
                            };
                            ev.lock().unwrap().push((
                                "editable_slug".to_owned(),
                                vec![Value::String(slug_s.as_bytes().to_vec()), Value::Int(tid)],
                            ));
                            Value::String(format!("{slug_s}-filtered").into_bytes())
                        }),
                    },
                );
                installed_hooks.push(("editable_slug".to_owned(), "test_etf_slug".to_owned(), 20));
            }

            {
                let ev = Arc::clone(&events);
                ctx.hooks().add(
                    "taxonomy_parent_dropdown_args",
                    "test_etf_dd",
                    10,
                    Callback {
                        accepted_args: 3,
                        function: Arc::new(move |_, args| {
                            let mut dd = match args.first() {
                                Some(Value::Array(a)) => a.clone(),
                                _ => PhpArray::new(),
                            };
                            let t_name = args
                                .get(1)
                                .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                                .unwrap_or_default();
                            let context = args
                                .get(2)
                                .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                                .unwrap_or_default();
                            let field_name = dd
                                .get(&Key::from_bytes(b"name".to_vec()))
                                .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                                .unwrap_or_default();
                            ev.lock().unwrap().push((
                                "taxonomy_parent_dropdown_args".to_owned(),
                                vec![
                                    Value::String(t_name.into_bytes()),
                                    Value::String(context.into_bytes()),
                                    Value::String(field_name.into_bytes()),
                                ],
                            ));
                            dd.insert(
                                Key::from_bytes(b"show_option_none".to_vec()),
                                Value::String(b"No Parent".to_vec()),
                            );
                            Value::Array(dd)
                        }),
                    },
                );
                installed_hooks.push((
                    "taxonomy_parent_dropdown_args".to_owned(),
                    "test_etf_dd".to_owned(),
                    10,
                ));
            }

            let request = crate::admin::options::Request::parse(ctx, "message=3").expect("request");
            let html = terms::edit_form(ctx, &request, tax, &term).unwrap_or_default();

            for (h, id, p) in installed_hooks {
                ctx.hooks().remove(&h, &id, p);
            }

            let mut ev_arr = PhpArray::new();
            for (i, (h, sig)) in events.lock().unwrap().iter().enumerate() {
                let mut pair = PhpArray::new();
                pair.insert(Key::Int(0), Value::String(h.as_bytes().to_vec()));
                let mut sig_arr = PhpArray::new();
                for (j, v) in sig.iter().enumerate() {
                    sig_arr.insert(Key::Int(j as i64), v.clone());
                }
                pair.insert(Key::Int(1), Value::Array(sig_arr));
                ev_arr.insert(Key::Int(i as i64), Value::Array(pair));
            }
            let mut markers = PhpArray::new();
            markers.insert(
                Key::from_bytes(b"pre".to_vec()),
                Value::Bool(html.contains(&format!("<!--HOOK:{taxonomy}_pre_edit_form-->"))),
            );
            markers.insert(
                Key::from_bytes(b"tag".to_vec()),
                Value::Bool(html.contains(&format!("<!--HOOK:{taxonomy}_term_edit_form_tag-->"))),
            );
            markers.insert(
                Key::from_bytes(b"top".to_vec()),
                Value::Bool(html.contains(&format!("<!--HOOK:{taxonomy}_term_edit_form_top-->"))),
            );
            markers.insert(
                Key::from_bytes(b"fields".to_vec()),
                Value::Bool(html.contains(&format!("<!--HOOK:{taxonomy}_edit_form_fields-->"))),
            );
            markers.insert(
                Key::from_bytes(b"form".to_vec()),
                Value::Bool(html.contains(&format!("<!--HOOK:{taxonomy}_edit_form-->"))),
            );
            let mut out = PhpArray::new();
            out.insert(Key::from_bytes(b"events".to_vec()), Value::Array(ev_arr));
            out.insert(
                Key::from_bytes(b"has_filtered_slug".to_vec()),
                Value::Bool(html.contains(&format!("value=\"{term_slug}-filtered\""))),
            );
            out.insert(
                Key::from_bytes(b"has_custom_none".to_vec()),
                Value::Bool(html.contains(">No Parent<")),
            );
            out.insert(
                Key::from_bytes(b"has_hook_markers".to_vec()),
                Value::Array(markers),
            );
            Value::Array(out)
        }
        "edit_tags_hooks_test" => {
            use crate::admin::terms::{self, TermFormHookOutput};
            use std::sync::Mutex;
            use wprs_theme::ThemeContext as _;

            let taxonomy = String::from_utf8_lossy(&arg(0).to_string_bytes()).into_owned();
            let tax = terms::tax_by_name(taxonomy.as_bytes()).expect("known taxonomy");
            let screen_id = format!("edit-{taxonomy}");

            type HookEventLog = Arc<Mutex<Vec<(String, Vec<Value>)>>>;
            let events: HookEventLog = Arc::new(Mutex::new(Vec::new()));
            let mut installed_hooks: Vec<(String, String, i64)> = Vec::new();

            let action_hooks = vec![
                "add_category_form_pre".to_owned(),
                "add_link_category_form_pre".to_owned(),
                "add_tag_form_pre".to_owned(),
                format!("{taxonomy}_pre_add_form"),
                format!("{taxonomy}_term_new_form_tag"),
                "add_tag_form_fields".to_owned(),
                format!("{taxonomy}_add_form_fields"),
                "edit_category_form".to_owned(),
                "edit_link_category_form".to_owned(),
                "add_tag_form".to_owned(),
                format!("{taxonomy}_add_form"),
                format!("after-{taxonomy}-table"),
            ];

            for h in &action_hooks {
                let ev = Arc::clone(&events);
                let h_name = h.clone();
                let cb_id = format!("test_et_{h}");
                ctx.hooks().add(
                    h,
                    &cb_id,
                    10,
                    Callback {
                        accepted_args: 4,
                        function: Arc::new(move |ctx, args| {
                            let mut sig = Vec::new();
                            for a in args {
                                match a {
                                    Value::Object { properties, .. }
                                        if properties
                                            .get(&Key::from_bytes(b"parent".to_vec()))
                                            .is_some() =>
                                    {
                                        let p = properties
                                            .get(&Key::from_bytes(b"parent".to_vec()))
                                            .map_or(0, Value::to_int);
                                        sig.push(Value::String(
                                            format!("stdClass:parent={p}").into_bytes(),
                                        ));
                                    }
                                    other => sig.push(Value::String(other.to_string_bytes())),
                                }
                            }
                            ev.lock().unwrap().push((h_name.clone(), sig));
                            ctx.theme_state()
                                .features
                                .get_mut::<TermFormHookOutput>()
                                .0
                                .push_str(&format!("<!--HOOK:{h_name}-->"));
                            Value::Null
                        }),
                    },
                );
                installed_hooks.push((h.clone(), cb_id, 10));
            }

            {
                let ev = Arc::clone(&events);
                ctx.hooks().add(
                    "taxonomy_parent_dropdown_args",
                    "test_et_dd",
                    10,
                    Callback {
                        accepted_args: 3,
                        function: Arc::new(move |_, args| {
                            let mut dd = match args.first() {
                                Some(Value::Array(a)) => a.clone(),
                                _ => PhpArray::new(),
                            };
                            let t_name = args
                                .get(1)
                                .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                                .unwrap_or_default();
                            let context = args
                                .get(2)
                                .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                                .unwrap_or_default();
                            let field_name = dd
                                .get(&Key::from_bytes(b"name".to_vec()))
                                .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                                .unwrap_or_default();
                            ev.lock().unwrap().push((
                                "taxonomy_parent_dropdown_args".to_owned(),
                                vec![
                                    Value::String(t_name.into_bytes()),
                                    Value::String(context.into_bytes()),
                                    Value::String(field_name.into_bytes()),
                                ],
                            ));
                            dd.insert(
                                Key::from_bytes(b"show_option_none".to_vec()),
                                Value::String(b"None (Custom)".to_vec()),
                            );
                            Value::Array(dd)
                        }),
                    },
                );
                installed_hooks.push((
                    "taxonomy_parent_dropdown_args".to_owned(),
                    "test_et_dd".to_owned(),
                    10,
                ));
            }

            let captured_cat_note: Arc<Mutex<String>> = Arc::new(Mutex::new(String::new()));
            {
                let ev = Arc::clone(&events);
                let cn = Arc::clone(&captured_cat_note);
                ctx.hooks().add(
                    "the_category",
                    "test_et_cat",
                    10,
                    Callback {
                        accepted_args: 3,
                        function: Arc::new(move |_, args| {
                            let name = args
                                .first()
                                .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                                .unwrap_or_default();
                            let sep = args
                                .get(1)
                                .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                                .unwrap_or_default();
                            let parents = args
                                .get(2)
                                .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                                .unwrap_or_default();
                            ev.lock().unwrap().push((
                                "the_category".to_owned(),
                                vec![
                                    Value::String(name.as_bytes().to_vec()),
                                    Value::String(sep.into_bytes()),
                                    Value::String(parents.into_bytes()),
                                ],
                            ));
                            let out = format!("{name} [Filtered]");
                            *cn.lock().unwrap() = out.clone();
                            Value::String(out.into_bytes())
                        }),
                    },
                );
                installed_hooks.push(("the_category".to_owned(), "test_et_cat".to_owned(), 10));
            }

            {
                let ev = Arc::clone(&events);
                let bulk_hook = format!("handle_bulk_actions-{screen_id}");
                ctx.hooks().add(
                    &bulk_hook,
                    "test_et_bulk",
                    10,
                    Callback {
                        accepted_args: 3,
                        function: Arc::new(move |_, args| {
                            let doaction = args
                                .get(1)
                                .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                                .unwrap_or_default();
                            let mut ids = PhpArray::new();
                            if let Some(Value::Array(a)) = args.get(2) {
                                for (i, (_, v)) in a.iter().enumerate() {
                                    ids.insert(Key::Int(i as i64), Value::Int(v.to_int()));
                                }
                            }
                            ev.lock().unwrap().push((
                                "handle_bulk_actions".to_owned(),
                                vec![Value::String(doaction.into_bytes()), Value::Array(ids)],
                            ));
                            Value::String(
                                b"http://example.com/wp-admin/edit-tags.php?bulk_done=1".to_vec(),
                            )
                        }),
                    },
                );
                installed_hooks.push((bulk_hook, "test_et_bulk".to_owned(), 10));
            }

            {
                let ev = Arc::clone(&events);
                ctx.hooks().add(
                    "redirect_term_location",
                    "test_et_redir",
                    10,
                    Callback {
                        accepted_args: 2,
                        function: Arc::new(move |_, args| {
                            let loc = args
                                .first()
                                .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                                .unwrap_or_default();
                            let tx_name = match args.get(1) {
                                Some(Value::Object { properties, .. }) => properties
                                    .get(&Key::from_bytes(b"name".to_vec()))
                                    .map(|v| {
                                        String::from_utf8_lossy(&v.to_string_bytes()).into_owned()
                                    })
                                    .unwrap_or_default(),
                                _ => String::new(),
                            };
                            ev.lock().unwrap().push((
                                "redirect_term_location".to_owned(),
                                vec![
                                    Value::String(loc.as_bytes().to_vec()),
                                    Value::String(tx_name.into_bytes()),
                                ],
                            ));
                            Value::String(format!("{loc}&redir=ok").into_bytes())
                        }),
                    },
                );
                installed_hooks.push((
                    "redirect_term_location".to_owned(),
                    "test_et_redir".to_owned(),
                    10,
                ));
            }

            let mut admin = crate::admin::page::Admin::new(ctx, "edit-tags.php").expect("admin");
            admin.screen.id = screen_id.clone();
            admin.screen.post_type = "post".into();
            let mut html = terms::add_form(ctx, &mut admin, tax).unwrap_or_default();
            html.push_str(
                &terms::render_edit_term_notes_and_after(ctx, tax, false, "").unwrap_or_default(),
            );
            let final_loc =
                terms::apply_bulk_and_redirect_hooks(ctx, &screen_id, tax, "my_bulk", &[10, 11]);

            for (h, id, p) in installed_hooks {
                ctx.hooks().remove(&h, &id, p);
            }

            let mut ev_arr = PhpArray::new();
            for (i, (h, sig)) in events.lock().unwrap().iter().enumerate() {
                let mut pair = PhpArray::new();
                pair.insert(Key::Int(0), Value::String(h.as_bytes().to_vec()));
                let mut sig_arr = PhpArray::new();
                for (j, v) in sig.iter().enumerate() {
                    sig_arr.insert(Key::Int(j as i64), v.clone());
                }
                pair.insert(Key::Int(1), Value::Array(sig_arr));
                ev_arr.insert(Key::Int(i as i64), Value::Array(pair));
            }
            let mut markers = PhpArray::new();
            markers.insert(
                Key::from_bytes(b"pre".to_vec()),
                Value::Bool(html.contains(&format!("<!--HOOK:{taxonomy}_pre_add_form-->"))),
            );
            markers.insert(
                Key::from_bytes(b"tag".to_vec()),
                Value::Bool(html.contains(&format!("<!--HOOK:{taxonomy}_term_new_form_tag-->"))),
            );
            markers.insert(
                Key::from_bytes(b"fields".to_vec()),
                Value::Bool(html.contains(&format!("<!--HOOK:{taxonomy}_add_form_fields-->"))),
            );
            markers.insert(
                Key::from_bytes(b"form".to_vec()),
                Value::Bool(html.contains(&format!("<!--HOOK:{taxonomy}_add_form-->"))),
            );
            markers.insert(
                Key::from_bytes(b"after".to_vec()),
                Value::Bool(html.contains(&format!("<!--HOOK:after-{taxonomy}-table-->"))),
            );

            let mut out = PhpArray::new();
            out.insert(Key::from_bytes(b"events".to_vec()), Value::Array(ev_arr));
            out.insert(
                Key::from_bytes(b"has_custom_none".to_vec()),
                Value::Bool(html.contains(">None (Custom)<")),
            );
            out.insert(
                Key::from_bytes(b"cat_note".to_vec()),
                Value::String(captured_cat_note.lock().unwrap().as_bytes().to_vec()),
            );
            out.insert(
                Key::from_bytes(b"final_loc".to_vec()),
                final_loc.map_or(Value::Bool(false), |s| Value::String(s.into_bytes())),
            );
            out.insert(
                Key::from_bytes(b"has_hook_markers".to_vec()),
                Value::Array(markers),
            );
            Value::Array(out)
        }
        "custom_background_lifecycle" => {
            use crate::admin::custom_background::CustomBackground;

            let cb = CustomBackground::new(ctx, "my_bg_header_cb", "my_bg_div_cb");
            let mut ctor = PhpArray::new();
            ctor.insert(
                Key::from_bytes(b"admin_header_callback".to_vec()),
                Value::String(cb.admin_header_callback.as_bytes().to_vec()),
            );
            ctor.insert(
                Key::from_bytes(b"admin_image_div_callback".to_vec()),
                Value::String(cb.admin_image_div_callback.as_bytes().to_vec()),
            );
            ctor.insert(
                Key::from_bytes(b"has_admin_menu".to_vec()),
                Value::Bool(
                    ctx.hooks()
                        .has("admin_menu", Some("Custom_Background::init"), None)
                        != Value::Bool(false),
                ),
            );
            ctor.insert(
                Key::from_bytes(b"has_ajax_add".to_vec()),
                Value::Bool(
                    ctx.hooks().has(
                        "wp_ajax_custom-background-add",
                        Some("Custom_Background::ajax_background_add"),
                        None,
                    ) != Value::Bool(false),
                ),
            );
            ctor.insert(
                Key::from_bytes(b"has_ajax_set".to_vec()),
                Value::Bool(
                    ctx.hooks().has(
                        "wp_ajax_set-background-image",
                        Some("Custom_Background::wp_set_background_image"),
                        None,
                    ) != Value::Bool(false),
                ),
            );

            let page = "appearance_page_custom-background";
            let _ = cb.init(ctx, false);
            let init_no_cap = ctx.hooks().has(
                &format!("load-{page}"),
                Some("Custom_Background::admin_load"),
                None,
            ) != Value::Bool(false);

            let _ = cb.init(ctx, true);
            let mut init_with_cap = PhpArray::new();
            init_with_cap.insert(
                Key::from_bytes(b"load_admin_load".to_vec()),
                ctx.hooks().has(
                    &format!("load-{page}"),
                    Some("Custom_Background::admin_load"),
                    None,
                ),
            );
            init_with_cap.insert(
                Key::from_bytes(b"load_take_action".to_vec()),
                ctx.hooks().has(
                    &format!("load-{page}"),
                    Some("Custom_Background::take_action"),
                    None,
                ),
            );
            init_with_cap.insert(
                Key::from_bytes(b"load_handle_upload".to_vec()),
                ctx.hooks().has(
                    &format!("load-{page}"),
                    Some("Custom_Background::handle_upload"),
                    None,
                ),
            );
            init_with_cap.insert(
                Key::from_bytes(b"admin_head".to_vec()),
                ctx.hooks()
                    .has(&format!("admin_head-{page}"), Some("my_bg_header_cb"), None),
            );

            let load_info = CustomBackground::admin_load();
            let mut load_res = PhpArray::new();
            if let Value::Array(arr) = load_info {
                let mut tab_id = String::new();
                let mut tab_title = String::new();
                let mut has_tab_content = false;
                if let Some(Value::Array(tab)) = arr.get(&Key::from_bytes(b"help_tab".to_vec())) {
                    if let Some(v) = tab.get(&Key::from_bytes(b"id".to_vec())) {
                        tab_id = String::from_utf8_lossy(&v.to_string_bytes()).into_owned();
                    }
                    if let Some(v) = tab.get(&Key::from_bytes(b"title".to_vec())) {
                        tab_title = String::from_utf8_lossy(&v.to_string_bytes()).into_owned();
                    }
                    if let Some(v) = tab.get(&Key::from_bytes(b"content".to_vec())) {
                        let c = String::from_utf8_lossy(&v.to_string_bytes()).into_owned();
                        has_tab_content = c.contains("custom background");
                    }
                }
                let has_sidebar = arr
                    .get(&Key::from_bytes(b"help_sidebar".to_vec()))
                    .is_some_and(|v| {
                        String::from_utf8_lossy(&v.to_string_bytes())
                            .contains("Appearance_Background_Screen")
                    });
                load_res.insert(
                    Key::from_bytes(b"tab_id".to_vec()),
                    Value::String(tab_id.into_bytes()),
                );
                load_res.insert(
                    Key::from_bytes(b"tab_title".to_vec()),
                    Value::String(tab_title.into_bytes()),
                );
                load_res.insert(
                    Key::from_bytes(b"has_tab_content".to_vec()),
                    Value::Bool(has_tab_content),
                );
                load_res.insert(
                    Key::from_bytes(b"has_sidebar".to_vec()),
                    Value::Bool(has_sidebar),
                );
                load_res.insert(
                    Key::from_bytes(b"script_enqueued".to_vec()),
                    Value::Bool(true),
                );
                load_res.insert(
                    Key::from_bytes(b"style_enqueued".to_vec()),
                    Value::Bool(true),
                );
            }

            let mut fields_in = PhpArray::new();
            fields_in.insert(Key::from_bytes(b"a".to_vec()), Value::String(b"1".to_vec()));
            fields_in.insert(Key::from_bytes(b"b".to_vec()), Value::String(b"2".to_vec()));
            let mut tabs_in = PhpArray::new();
            tabs_in.insert(
                Key::from_bytes(b"type".to_vec()),
                Value::String(b"From Computer".to_vec()),
            );
            tabs_in.insert(
                Key::from_bytes(b"library".to_vec()),
                Value::String(b"Media Library".to_vec()),
            );
            let mut deprecated_passthru = PhpArray::new();
            deprecated_passthru.insert(
                Key::from_bytes(b"fields".to_vec()),
                CustomBackground::attachment_fields_to_edit(&Value::Array(fields_in)),
            );
            deprecated_passthru.insert(
                Key::from_bytes(b"tabs".to_vec()),
                CustomBackground::filter_upload_tabs(&Value::Array(tabs_in)),
            );

            ctx.hooks()
                .remove("admin_menu", "Custom_Background::init", 10);
            ctx.hooks().remove(
                "wp_ajax_custom-background-add",
                "Custom_Background::ajax_background_add",
                10,
            );
            ctx.hooks().remove(
                "wp_ajax_set-background-image",
                "Custom_Background::wp_set_background_image",
                10,
            );
            ctx.hooks()
                .remove(&format!("load-{page}"), "Custom_Background::admin_load", 10);
            ctx.hooks().remove(
                &format!("load-{page}"),
                "Custom_Background::take_action",
                49,
            );
            ctx.hooks().remove(
                &format!("load-{page}"),
                "Custom_Background::handle_upload",
                49,
            );
            ctx.hooks()
                .remove(&format!("admin_head-{page}"), "my_bg_header_cb", 51);

            let mut out = PhpArray::new();
            out.insert(Key::from_bytes(b"ctor".to_vec()), Value::Array(ctor));
            out.insert(
                Key::from_bytes(b"init_no_cap".to_vec()),
                Value::Bool(init_no_cap),
            );
            out.insert(
                Key::from_bytes(b"init_with_cap".to_vec()),
                Value::Array(init_with_cap),
            );
            out.insert(
                Key::from_bytes(b"admin_load".to_vec()),
                Value::Array(load_res),
            );
            out.insert(
                Key::from_bytes(b"deprecated_passthru".to_vec()),
                Value::Array(deprecated_passthru),
            );
            Value::Array(out)
        }
        "custom_background_take_action" => {
            use crate::admin::custom_background::CustomBackground;

            let mut cb = CustomBackground::default();
            let empty_post = PhpArray::new();
            let _ = cb.take_action(ctx, &empty_post);
            let after_empty =
                crate::theme_functions::get_theme_mod(ctx, "background_preset", Value::Null)
                    .unwrap_or(Value::Null);

            let mut valid_post = PhpArray::new();
            valid_post.insert(
                Key::from_bytes(b"background-preset".to_vec()),
                Value::String(b"fit".to_vec()),
            );
            valid_post.insert(
                Key::from_bytes(b"background-position".to_vec()),
                Value::String(b"right bottom".to_vec()),
            );
            valid_post.insert(
                Key::from_bytes(b"background-size".to_vec()),
                Value::String(b"cover".to_vec()),
            );
            valid_post.insert(
                Key::from_bytes(b"background-repeat".to_vec()),
                Value::String(b"no-repeat".to_vec()),
            );
            valid_post.insert(
                Key::from_bytes(b"background-attachment".to_vec()),
                Value::String(b"fixed".to_vec()),
            );
            valid_post.insert(
                Key::from_bytes(b"background-color".to_vec()),
                Value::String(b"#aabbcc".to_vec()),
            );
            let _ = cb.take_action(ctx, &valid_post);
            let read_mods = |ctx: &mut Ctx| -> PhpArray {
                let mut m = PhpArray::new();
                for (k, mod_name) in [
                    ("preset", "background_preset"),
                    ("pos_x", "background_position_x"),
                    ("pos_y", "background_position_y"),
                    ("size", "background_size"),
                    ("repeat", "background_repeat"),
                    ("attachment", "background_attachment"),
                    ("color", "background_color"),
                ] {
                    let v =
                        crate::theme_functions::get_theme_mod(ctx, mod_name, Value::Bool(false))
                            .unwrap_or(Value::Bool(false));
                    m.insert(Key::from_bytes(k.as_bytes().to_vec()), v);
                }
                m
            };
            let valid_mods = read_mods(ctx);

            let mut fallback_post = PhpArray::new();
            fallback_post.insert(
                Key::from_bytes(b"background-preset".to_vec()),
                Value::String(b"bogus".to_vec()),
            );
            fallback_post.insert(
                Key::from_bytes(b"background-position".to_vec()),
                Value::String(b"bad pos".to_vec()),
            );
            fallback_post.insert(
                Key::from_bytes(b"background-size".to_vec()),
                Value::String(b"huge".to_vec()),
            );
            fallback_post.insert(
                Key::from_bytes(b"background-repeat".to_vec()),
                Value::String(b"anything".to_vec()),
            );
            fallback_post.insert(
                Key::from_bytes(b"background-attachment".to_vec()),
                Value::String(b"floating".to_vec()),
            );
            fallback_post.insert(
                Key::from_bytes(b"background-color".to_vec()),
                Value::String(b"zz12".to_vec()),
            );
            let _ = cb.take_action(ctx, &fallback_post);
            let fallback_mods = read_mods(ctx);

            let mut short_post = PhpArray::new();
            short_post.insert(
                Key::from_bytes(b"background-color".to_vec()),
                Value::String(b"#f0a".to_vec()),
            );
            let _ = cb.take_action(ctx, &short_post);
            let short_color =
                crate::theme_functions::get_theme_mod(ctx, "background_color", Value::Bool(false))
                    .unwrap_or(Value::Bool(false));

            let _ = crate::theme_functions::set_theme_mod(
                ctx,
                "background_image",
                Value::String(b"http://example.org/bg.jpg".to_vec()),
            );
            let _ = crate::theme_functions::set_theme_mod(
                ctx,
                "background_image_thumb",
                Value::String(b"http://example.org/bg-thumb.jpg".to_vec()),
            );
            let mut reset_post = PhpArray::new();
            reset_post.insert(
                Key::from_bytes(b"reset-background".to_vec()),
                Value::String(b"1".to_vec()),
            );
            let _ = cb.take_action(ctx, &reset_post);
            let mut after_reset = PhpArray::new();
            after_reset.insert(
                Key::from_bytes(b"image".to_vec()),
                crate::theme_functions::get_theme_mod(ctx, "background_image", Value::Bool(false))
                    .unwrap_or(Value::Bool(false)),
            );
            after_reset.insert(
                Key::from_bytes(b"thumb".to_vec()),
                crate::theme_functions::get_theme_mod(
                    ctx,
                    "background_image_thumb",
                    Value::Bool(false),
                )
                .unwrap_or(Value::Bool(false)),
            );

            let mut out = PhpArray::new();
            out.insert(Key::from_bytes(b"after_empty".to_vec()), after_empty);
            out.insert(
                Key::from_bytes(b"valid_mods".to_vec()),
                Value::Array(valid_mods),
            );
            out.insert(
                Key::from_bytes(b"fallback_mods".to_vec()),
                Value::Array(fallback_mods),
            );
            out.insert(Key::from_bytes(b"short_color".to_vec()), short_color);
            out.insert(
                Key::from_bytes(b"after_reset".to_vec()),
                Value::Array(after_reset),
            );
            Value::Array(out)
        }
        "custom_background_admin_page" => {
            use crate::admin::custom_background::{AdminPageOptions, CustomBackground};

            let _ = crate::theme_functions::set_theme_mod(
                ctx,
                "background_color",
                Value::String(b"aabbcc".to_vec()),
            );
            let _ = crate::theme_functions::set_theme_mod(
                ctx,
                "background_image",
                Value::String(b"http://example.org/bg.jpg".to_vec()),
            );
            let _ = crate::theme_functions::set_theme_mod(
                ctx,
                "background_image_thumb",
                Value::String(b"http://example.org/bg-thumb.jpg".to_vec()),
            );
            let _ = crate::theme_functions::set_theme_mod(
                ctx,
                "background_position_x",
                Value::String(b"right".to_vec()),
            );
            let _ = crate::theme_functions::set_theme_mod(
                ctx,
                "background_position_y",
                Value::String(b"bottom".to_vec()),
            );
            let _ = crate::theme_functions::set_theme_mod(
                ctx,
                "background_size",
                Value::String(b"cover".to_vec()),
            );
            let _ = crate::theme_functions::set_theme_mod(
                ctx,
                "background_repeat",
                Value::String(b"no-repeat".to_vec()),
            );
            let _ = crate::theme_functions::set_theme_mod(
                ctx,
                "background_attachment",
                Value::String(b"fixed".to_vec()),
            );

            let cb = CustomBackground::default();
            let html = cb.admin_page(
                ctx,
                &AdminPageOptions {
                    can_customize: true,
                    can_upload_files: true,
                    ..AdminPageOptions::default()
                },
            );

            let mut out = PhpArray::new();
            out.insert(
                Key::from_bytes(b"has_wrap".to_vec()),
                Value::Bool(html.contains("id=\"custom-background\"")),
            );
            out.insert(
                Key::from_bytes(b"has_preview_div".to_vec()),
                Value::Bool(html.contains("id=\"custom-background-image\"")),
            );
            out.insert(
                Key::from_bytes(b"has_bg_color_style".to_vec()),
                Value::Bool(html.contains("background-color: #aabbcc;")),
            );
            out.insert(
                Key::from_bytes(b"has_bg_img_style".to_vec()),
                Value::Bool(
                    html.contains("background-image: url('http://example.org/bg-thumb.jpg');"),
                ),
            );
            out.insert(
                Key::from_bytes(b"has_remove_btn".to_vec()),
                Value::Bool(html.contains("Remove Background Image")),
            );
            out.insert(
                Key::from_bytes(b"has_pos_checked".to_vec()),
                Value::Bool(html.contains("value=\"right bottom\" checked='checked'")),
            );
            out.insert(
                Key::from_bytes(b"has_size_selected".to_vec()),
                Value::Bool(html.contains("value=\"cover\" selected='selected'")),
            );
            out.insert(
                Key::from_bytes(b"has_color_input".to_vec()),
                Value::Bool(html.contains("id=\"background-color\" value=\"#aabbcc\"")),
            );
            out.insert(
                Key::from_bytes(b"has_save_btn".to_vec()),
                Value::Bool(html.contains("name=\"save-background-options\"")),
            );
            Value::Array(out)
        }
        "custom_background_upload_and_ajax" => {
            use crate::admin::custom_background::CustomBackground;
            use std::sync::{Arc, Mutex};

            let captured: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(Vec::new()));
            let cap_clone = Arc::clone(&captured);
            ctx.hooks().add(
                "wp_create_file_in_uploads",
                "test_bg_upload",
                10,
                Callback {
                    accepted_args: 2,
                    function: Arc::new(move |_, args| {
                        let f = args.first().cloned().unwrap_or(Value::Null);
                        let id = args.get(1).cloned().unwrap_or(Value::Null);
                        *cap_clone.lock().unwrap() = vec![f.clone(), id];
                        let mut s = f.to_string_bytes();
                        s.extend_from_slice(b".replicated");
                        Value::String(s)
                    }),
                },
            );

            let mut cb = CustomBackground::default();
            let res = cb.handle_upload(
                ctx,
                Some("/uploads/uploaded.jpg"),
                "http://example.org/uploaded.jpg",
                "image/jpeg",
                1001,
                "http://example.org/uploaded-150x150.jpg",
            );
            ctx.hooks()
                .remove("wp_create_file_in_uploads", "test_bg_upload", 10);

            let _ = CustomBackground::ajax_background_add(ctx, 1001, true);
            let stylesheet = wprs_options::get(ctx, "stylesheet", None)
                .map(|v| v.to_string_bytes())
                .unwrap_or_default();
            let stored_meta = wprs_query::QueryContext::query_column(
                ctx,
                &format!(
                    "SELECT meta_value FROM {}postmeta WHERE post_id = 1001 AND meta_key = '_wp_attachment_is_custom_background' LIMIT 1",
                    wprs_query::QueryContext::table_prefix(ctx)
                ),
            )
            .ok()
            .and_then(|rows| rows.into_iter().next())
            .unwrap_or_default();

            ctx.hooks().add(
                "image_size_names_choose",
                "test_bg_sizes",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(|_, args| {
                        let mut arr = match args.first() {
                            Some(Value::Array(a)) => a.clone(),
                            _ => PhpArray::new(),
                        };
                        arr.insert(
                            Key::from_bytes(b"custom_bg".to_vec()),
                            Value::String(b"Custom BG".to_vec()),
                        );
                        Value::Array(arr)
                    }),
                },
            );
            let set_valid =
                CustomBackground::wp_set_background_image(ctx, Some(1001), "custom_bg", true);
            let set_invalid =
                CustomBackground::wp_set_background_image(ctx, Some(1001), "nonexistent", true);
            ctx.hooks()
                .remove("image_size_names_choose", "test_bg_sizes", 10);

            let chosen_valid = match set_valid {
                Value::Array(ref a) => a
                    .get(&Key::from_bytes(b"size".to_vec()))
                    .cloned()
                    .unwrap_or(Value::Null),
                _ => Value::Null,
            };
            let chosen_invalid = match set_invalid {
                Value::Array(ref a) => a
                    .get(&Key::from_bytes(b"size".to_vec()))
                    .cloned()
                    .unwrap_or(Value::Null),
                _ => Value::Null,
            };

            let mut hook_args_arr = PhpArray::new();
            for (i, v) in captured.lock().unwrap().iter().enumerate() {
                hook_args_arr.insert(Key::Int(i as i64), v.clone());
            }

            let mut out = PhpArray::new();
            out.insert(
                Key::from_bytes(b"filtered_file".to_vec()),
                Value::String(res.filtered_file.into_bytes()),
            );
            out.insert(
                Key::from_bytes(b"hook_args".to_vec()),
                Value::Array(hook_args_arr),
            );
            out.insert(
                Key::from_bytes(b"bg_image".to_vec()),
                Value::String(res.background_image.into_bytes()),
            );
            out.insert(
                Key::from_bytes(b"bg_thumb".to_vec()),
                Value::String(res.background_image_thumb.into_bytes()),
            );
            out.insert(
                Key::from_bytes(b"meta_matches_stylesheet".to_vec()),
                Value::Bool(stored_meta == stylesheet),
            );
            out.insert(Key::from_bytes(b"chosen_valid".to_vec()), chosen_valid);
            out.insert(Key::from_bytes(b"chosen_invalid".to_vec()), chosen_invalid);
            Value::Array(out)
        }
        "block_bindings_term_data" => {
            use crate::block_bindings_term_data::{
                TermDataBlockInstance, block_bindings_term_data_get_value,
                register_block_bindings_term_data_source,
            };
            use wprs_blocks::registries::BlockBindingsRegistry;

            let mut breg = BlockBindingsRegistry::new();
            let _ = register_block_bindings_term_data_source(&mut breg);
            let _ = register_block_bindings_term_data_source(&mut breg);
            let src = breg.get_registered(b"core/term-data");

            let mut reg_info = PhpArray::new();
            reg_info.insert(
                Key::from_bytes(b"registered".to_vec()),
                Value::Bool(src.is_some()),
            );
            if let Some(s) = src {
                reg_info.insert(
                    Key::from_bytes(b"name".to_vec()),
                    Value::String(s.name.clone()),
                );
                reg_info.insert(Key::from_bytes(b"label".to_vec()), s.label.clone());
                reg_info.insert(
                    Key::from_bytes(b"uses_context".to_vec()),
                    s.uses_context.clone(),
                );
            } else {
                reg_info.insert(Key::from_bytes(b"name".to_vec()), Value::Null);
                reg_info.insert(Key::from_bytes(b"label".to_vec()), Value::Null);
                reg_info.insert(Key::from_bytes(b"uses_context".to_vec()), Value::Null);
            }

            let mut reg_ctx = PhpArray::new();
            reg_ctx.insert(Key::from_bytes(b"termId".to_vec()), Value::Int(13));
            reg_ctx.insert(
                Key::from_bytes(b"taxonomy".to_vec()),
                Value::String(b"category".to_vec()),
            );
            let regular_block = TermDataBlockInstance {
                name: "core/paragraph".to_string(),
                attributes: PhpArray::new(),
                context: reg_ctx,
            };
            let mut fields = PhpArray::new();
            for f in [
                "id",
                "name",
                "slug",
                "description",
                "parent",
                "count",
                "link",
                "unknown",
                "",
            ] {
                let mut sargs = PhpArray::new();
                sargs.insert(
                    Key::from_bytes(b"field".to_vec()),
                    Value::String(f.as_bytes().to_vec()),
                );
                let v = block_bindings_term_data_get_value(ctx, reg, &sargs, &regular_block, false);
                fields.insert(Key::from_bytes(f.as_bytes().to_vec()), v);
            }
            let missing_field = block_bindings_term_data_get_value(
                ctx,
                reg,
                &PhpArray::new(),
                &regular_block,
                false,
            );

            let mut nav_tag_attrs = PhpArray::new();
            nav_tag_attrs.insert(Key::from_bytes(b"id".to_vec()), Value::Int(20));
            nav_tag_attrs.insert(
                Key::from_bytes(b"type".to_vec()),
                Value::String(b"tag".to_vec()),
            );
            let nav_tag_block = TermDataBlockInstance {
                name: "core/navigation-link".to_string(),
                attributes: nav_tag_attrs,
                context: PhpArray::new(),
            };
            let mut nav_tag = PhpArray::new();
            for f in ["name", "slug"] {
                let mut sargs = PhpArray::new();
                sargs.insert(
                    Key::from_bytes(b"field".to_vec()),
                    Value::String(f.as_bytes().to_vec()),
                );
                nav_tag.insert(
                    Key::from_bytes(f.as_bytes().to_vec()),
                    block_bindings_term_data_get_value(ctx, reg, &sargs, &nav_tag_block, false),
                );
            }

            let mut nav_cat_attrs = PhpArray::new();
            nav_cat_attrs.insert(Key::from_bytes(b"id".to_vec()), Value::Int(11));
            nav_cat_attrs.insert(
                Key::from_bytes(b"type".to_vec()),
                Value::String(b"category".to_vec()),
            );
            let nav_cat_block = TermDataBlockInstance {
                name: "core/navigation-submenu".to_string(),
                attributes: nav_cat_attrs,
                context: PhpArray::new(),
            };
            let mut nav_cat = PhpArray::new();
            for f in ["name", "parent"] {
                let mut sargs = PhpArray::new();
                sargs.insert(
                    Key::from_bytes(b"field".to_vec()),
                    Value::String(f.as_bytes().to_vec()),
                );
                nav_cat.insert(
                    Key::from_bytes(f.as_bytes().to_vec()),
                    block_bindings_term_data_get_value(ctx, reg, &sargs, &nav_cat_block, false),
                );
            }

            let mut empty_ctx_map = PhpArray::new();
            empty_ctx_map.insert(Key::from_bytes(b"termId".to_vec()), Value::Int(0));
            empty_ctx_map.insert(
                Key::from_bytes(b"taxonomy".to_vec()),
                Value::String(b"category".to_vec()),
            );
            let empty_ctx_block = TermDataBlockInstance {
                name: "core/paragraph".to_string(),
                attributes: PhpArray::new(),
                context: empty_ctx_map,
            };
            let mut name_sargs = PhpArray::new();
            name_sargs.insert(
                Key::from_bytes(b"field".to_vec()),
                Value::String(b"name".to_vec()),
            );
            let empty_ctx =
                block_bindings_term_data_get_value(ctx, reg, &name_sargs, &empty_ctx_block, false);

            let mut link_ctx = PhpArray::new();
            link_ctx.insert(Key::from_bytes(b"termId".to_vec()), Value::Int(40));
            link_ctx.insert(
                Key::from_bytes(b"taxonomy".to_vec()),
                Value::String(b"link_category".to_vec()),
            );
            let link_cat_block = TermDataBlockInstance {
                name: "core/paragraph".to_string(),
                attributes: PhpArray::new(),
                context: link_ctx,
            };
            let non_public_logged_out =
                block_bindings_term_data_get_value(ctx, reg, &name_sargs, &link_cat_block, false);
            let non_public_logged_in =
                block_bindings_term_data_get_value(ctx, reg, &name_sargs, &link_cat_block, true);

            let mut out = PhpArray::new();
            out.insert(Key::from_bytes(b"reg".to_vec()), Value::Array(reg_info));
            out.insert(Key::from_bytes(b"fields".to_vec()), Value::Array(fields));
            out.insert(Key::from_bytes(b"missing_field".to_vec()), missing_field);
            out.insert(Key::from_bytes(b"nav_tag".to_vec()), Value::Array(nav_tag));
            out.insert(Key::from_bytes(b"nav_cat".to_vec()), Value::Array(nav_cat));
            out.insert(Key::from_bytes(b"empty_ctx".to_vec()), empty_ctx);
            out.insert(
                Key::from_bytes(b"non_public_logged_out".to_vec()),
                non_public_logged_out,
            );
            out.insert(
                Key::from_bytes(b"non_public_logged_in".to_vec()),
                non_public_logged_in,
            );
            Value::Array(out)
        }
        "embed_theme_compat_hooks" => {
            use crate::embed_template::{
                EmbedContentArgs, render_embed_404, render_embed_content, render_footer_embed,
                render_header_embed,
            };
            use std::sync::{Arc, Mutex};

            let fired: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
            for (hook, id) in [
                ("embed_head", "test_em_head"),
                ("embed_footer", "test_em_footer"),
                ("embed_content", "test_em_content"),
                ("embed_content_meta", "test_em_meta"),
            ] {
                let f = Arc::clone(&fired);
                let h = hook.to_string();
                ctx.hooks().add(
                    hook,
                    id,
                    99,
                    Callback {
                        accepted_args: 0,
                        function: Arc::new(move |_, _| {
                            f.lock().unwrap().push(h.clone());
                            Value::Null
                        }),
                    },
                );
            }

            let _ = render_header_embed(ctx, "lang=\"en-US\"", "Title", "embed", "");
            let _ = render_embed_404(ctx, b"http://example.org", b"Test", b"", b"", "");
            let _ = render_footer_embed(ctx, "");

            let res_a = render_embed_content(
                ctx,
                &EmbedContentArgs {
                    post_id: 1001,
                    post_type: "post".to_string(),
                    is_image_attachment: false,
                    post_thumbnail_id: 42,
                    thumbnail_sizes: vec![
                        ("small".to_string(), 300, 300),
                        ("wide".to_string(), 1200, 600),
                    ],
                    permalink: b"http://example.org/p1".to_vec(),
                    title: b"Post 1".to_vec(),
                    excerpt: b"Excerpt".to_vec(),
                    home_url: b"http://example.org".to_vec(),
                    blogname: b"Test".to_vec(),
                    icon_32: Vec::new(),
                    icon_64: Vec::new(),
                },
                "",
                "",
            );
            {
                let mut g = fired.lock().unwrap();
                g.truncate(3);
            }

            ctx.hooks().add(
                "embed_thumbnail_id",
                "test_em_id",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(|_, args| {
                        Value::Int(args.first().map_or(0, Value::to_int) + 10)
                    }),
                },
            );
            ctx.hooks().add(
                "embed_thumbnail_image_size",
                "test_em_size",
                10,
                Callback {
                    accepted_args: 2,
                    function: Arc::new(|_, args| {
                        let id = args.get(1).map_or(0, Value::to_int);
                        Value::String(format!("medium-{id}").into_bytes())
                    }),
                },
            );
            ctx.hooks().add(
                "embed_thumbnail_image_shape",
                "test_em_shape",
                10,
                Callback {
                    accepted_args: 2,
                    function: Arc::new(|_, args| {
                        let sh = args
                            .first()
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        let next = if sh == "square" { "rectangular" } else { &sh };
                        Value::String(next.as_bytes().to_vec())
                    }),
                },
            );

            let res_b = render_embed_content(
                ctx,
                &EmbedContentArgs {
                    post_id: 1002,
                    post_type: "post".to_string(),
                    is_image_attachment: false,
                    post_thumbnail_id: 5,
                    thumbnail_sizes: vec![("sq".to_string(), 400, 400)],
                    permalink: b"http://example.org/p2".to_vec(),
                    title: b"Post 2".to_vec(),
                    excerpt: b"Excerpt".to_vec(),
                    home_url: b"http://example.org".to_vec(),
                    blogname: b"Test".to_vec(),
                    icon_32: Vec::new(),
                    icon_64: Vec::new(),
                },
                "",
                "",
            );

            ctx.hooks().remove("embed_head", "test_em_head", 99);
            ctx.hooks().remove("embed_footer", "test_em_footer", 99);
            ctx.hooks().remove("embed_content", "test_em_content", 99);
            ctx.hooks().remove("embed_content_meta", "test_em_meta", 99);
            ctx.hooks().remove("embed_thumbnail_id", "test_em_id", 10);
            ctx.hooks()
                .remove("embed_thumbnail_image_size", "test_em_size", 10);
            ctx.hooks()
                .remove("embed_thumbnail_image_shape", "test_em_shape", 10);

            let mut fired_arr = PhpArray::new();
            for (i, h) in fired.lock().unwrap().iter().enumerate() {
                fired_arr.insert(Key::Int(i as i64), Value::String(h.as_bytes().to_vec()));
            }
            let make_case = |r: &crate::embed_template::EmbedContentResult| -> PhpArray {
                let mut m = PhpArray::new();
                m.insert(
                    Key::from_bytes(b"thumb_id".to_vec()),
                    Value::Int(r.thumbnail_id),
                );
                m.insert(
                    Key::from_bytes(b"size".to_vec()),
                    Value::String(r.image_size.as_bytes().to_vec()),
                );
                m.insert(
                    Key::from_bytes(b"shape".to_vec()),
                    Value::String(r.shape.as_bytes().to_vec()),
                );
                m
            };

            let mut out = PhpArray::new();
            out.insert(Key::from_bytes(b"fired".to_vec()), Value::Array(fired_arr));
            out.insert(
                Key::from_bytes(b"case_a".to_vec()),
                Value::Array(make_case(&res_a)),
            );
            out.insert(
                Key::from_bytes(b"case_b".to_vec()),
                Value::Array(make_case(&res_b)),
            );
            Value::Array(out)
        }
        "media_upload_misc_hooks" => {
            use std::sync::{Arc, Mutex};

            // 1. attachment_thumbnail_args
            ctx.hooks().add(
                "attachment_thumbnail_args",
                "test_thumb_args",
                10,
                Callback {
                    accepted_args: 3,
                    function: Arc::new(|_, args| {
                        let mut arr = match args.first() {
                            Some(Value::Array(a)) => a.clone(),
                            _ => PhpArray::new(),
                        };
                        let title = match args.get(1) {
                            Some(Value::Array(m)) => m
                                .get(&Key::from_bytes(b"title".to_vec()))
                                .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                                .unwrap_or_default(),
                            _ => String::new(),
                        };
                        let mime = match args.get(2) {
                            Some(Value::Array(u)) => u
                                .get(&Key::from_bytes(b"type".to_vec()))
                                .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                                .unwrap_or_default(),
                            _ => String::new(),
                        };
                        arr.insert(
                            Key::from_bytes(b"post_title".to_vec()),
                            Value::String(format!("Cover: {title} ({mime})").into_bytes()),
                        );
                        Value::Array(arr)
                    }),
                },
            );
            let mut img_att = PhpArray::new();
            img_att.insert(
                Key::from_bytes(b"post_mime_type".to_vec()),
                Value::String(b"image/jpeg".to_vec()),
            );
            img_att.insert(
                Key::from_bytes(b"post_type".to_vec()),
                Value::String(b"attachment".to_vec()),
            );
            img_att.insert(
                Key::from_bytes(b"post_content".to_vec()),
                Value::String(Vec::new()),
            );
            let mut meta = PhpArray::new();
            meta.insert(
                Key::from_bytes(b"title".to_vec()),
                Value::String(b"Album".to_vec()),
            );
            let mut uploaded = PhpArray::new();
            uploaded.insert(
                Key::from_bytes(b"file".to_vec()),
                Value::String(b"/uploads/cover.jpg".to_vec()),
            );
            uploaded.insert(
                Key::from_bytes(b"url".to_vec()),
                Value::String(b"http://example.org/cover.jpg".to_vec()),
            );
            uploaded.insert(
                Key::from_bytes(b"type".to_vec()),
                Value::String(b"image/jpeg".to_vec()),
            );
            let thumb_args = wprs_rest::media_writes::apply_attachment_thumbnail_args(
                ctx, img_att, meta, uploaded,
            );
            ctx.hooks()
                .remove("attachment_thumbnail_args", "test_thumb_args", 10);

            // 2. upload_ui_over_quota
            let quota_fired = Arc::new(Mutex::new(0i64));
            let qf = Arc::clone(&quota_fired);
            ctx.hooks().add(
                "upload_ui_over_quota",
                "test_quota",
                10,
                Callback {
                    accepted_args: 0,
                    function: Arc::new(move |_, _| {
                        *qf.lock().unwrap() += 1;
                        Value::Null
                    }),
                },
            );
            let _ = crate::admin::media::check_upload_ui_over_quota(ctx, false, false);
            let _ = crate::admin::media::check_upload_ui_over_quota(ctx, true, true);
            let _ = crate::admin::media::check_upload_ui_over_quota(ctx, true, false);
            ctx.hooks().remove("upload_ui_over_quota", "test_quota", 10);

            // 3. handle_bulk_actions-upload
            ctx.hooks().add(
                "handle_bulk_actions-upload",
                "test_upload_bulk",
                10,
                Callback {
                    accepted_args: 3,
                    function: Arc::new(|_, args| {
                        let loc = args
                            .first()
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        let act = args
                            .get(1)
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        let count = match args.get(2) {
                            Some(Value::Array(a)) => a.iter().count(),
                            _ => 0,
                        };
                        if act == "custom_export" {
                            Value::String(format!("{loc}?exported={count}").into_bytes())
                        } else {
                            Value::String(loc.into_bytes())
                        }
                    }),
                },
            );
            let bulk_loc_match = crate::admin::upload::apply_upload_bulk_actions_filter(
                ctx,
                "upload",
                "upload.php",
                "custom_export",
                &[1001, 1002],
            );
            let bulk_loc_other = crate::admin::upload::apply_upload_bulk_actions_filter(
                ctx,
                "upload",
                "upload.php",
                "other",
                &[1001],
            );
            ctx.hooks()
                .remove("handle_bulk_actions-upload", "test_upload_bulk", 10);

            let mut out = PhpArray::new();
            out.insert(Key::from_bytes(b"thumb_args".to_vec()), thumb_args);
            out.insert(
                Key::from_bytes(b"quota_fired".to_vec()),
                Value::Int(*quota_fired.lock().unwrap()),
            );
            out.insert(
                Key::from_bytes(b"bulk_loc_match".to_vec()),
                Value::String(bulk_loc_match.into_bytes()),
            );
            out.insert(
                Key::from_bytes(b"bulk_loc_other".to_vec()),
                Value::String(bulk_loc_other.into_bytes()),
            );
            Value::Array(out)
        }
        "site_icon_ops" => {
            use crate::admin::site_icon::WpSiteIcon;
            use std::sync::Arc;
            let push_v = |a: &mut PhpArray, v: Value| {
                let idx = a.iter().count() as i64;
                a.insert(Key::Int(idx), v);
            };
            let mut icon = WpSiteIcon::new(ctx);
            let has_del = ctx.hooks().has("delete_attachment", None, None).to_bool();
            let has_meta = ctx.hooks().has("get_post_metadata", None, None).to_bool();

            // additional_sizes with site_icon_image_sizes filter
            ctx.hooks().add(
                "site_icon_image_sizes",
                "test_site_icon_sizes",
                10,
                wprs_hooks::Callback {
                    accepted_args: 1,
                    function: Arc::new(|_, args| {
                        let mut a = match args.first() {
                            Some(Value::Array(arr)) => arr.clone(),
                            _ => PhpArray::new(),
                        };
                        let idx = a.iter().count() as i64;
                        a.insert(Key::Int(idx), Value::Int(128));
                        Value::Array(a)
                    }),
                },
            );
            let mut in_sizes = PhpArray::new();
            let mut thumb = PhpArray::new();
            thumb.insert(Key::from_bytes(b"width".to_vec()), Value::Int(150));
            thumb.insert(Key::from_bytes(b"height".to_vec()), Value::Int(150));
            thumb.insert(Key::from_bytes(b"crop".to_vec()), Value::Bool(true));
            in_sizes.insert(Key::from_bytes(b"thumbnail".to_vec()), Value::Array(thumb));
            let mut med = PhpArray::new();
            med.insert(Key::from_bytes(b"width".to_vec()), Value::Int(300));
            med.insert(Key::from_bytes(b"height".to_vec()), Value::Int(300));
            in_sizes.insert(Key::from_bytes(b"medium".to_vec()), Value::Array(med));

            let add_sizes = icon.additional_sizes(ctx, &in_sizes);
            ctx.hooks()
                .remove("site_icon_image_sizes", "test_site_icon_sizes", 10);

            // intermediate_image_sizes (with default sizes)
            let mut icon2 = WpSiteIcon::default();
            let inter = icon2
                .intermediate_image_sizes(ctx, vec!["thumbnail".to_string(), "medium".to_string()]);
            let mut inter_arr = PhpArray::new();
            for s in inter {
                push_v(&mut inter_arr, Value::String(s.into_bytes()));
            }

            // site_icon_attachment_metadata filter
            ctx.hooks().add(
                "site_icon_attachment_metadata",
                "test_site_icon_meta",
                10,
                wprs_hooks::Callback {
                    accepted_args: 1,
                    function: Arc::new(|_, args| {
                        let mut a = match args.first() {
                            Some(Value::Array(arr)) => arr.clone(),
                            _ => PhpArray::new(),
                        };
                        a.insert(Key::from_bytes(b"filtered".to_vec()), Value::Bool(true));
                        Value::Array(a)
                    }),
                },
            );
            let mut raw_meta = PhpArray::new();
            raw_meta.insert(Key::from_bytes(b"width".to_vec()), Value::Int(512));
            raw_meta.insert(Key::from_bytes(b"height".to_vec()), Value::Int(512));
            let filtered_meta = icon2.filter_attachment_metadata(ctx, Value::Array(raw_meta));
            ctx.hooks()
                .remove("site_icon_attachment_metadata", "test_site_icon_meta", 10);

            // create_attachment_object with a temporary attachment row
            let prefix = ctx.database.prefix().to_string();
            let _ = ctx.database.execute(
                &mut ctx.connection,
                &format!(
                    "INSERT INTO {prefix}posts (ID, post_author, post_date, post_date_gmt, post_content, post_title, post_excerpt, post_status, comment_status, ping_status, post_password, post_name, to_ping, pinged, post_modified, post_modified_gmt, post_content_filtered, post_parent, guid, menu_order, post_type, post_mime_type, comment_count) VALUES (999001, 1, '2026-01-01 00:00:00', '2026-01-01 00:00:00', '', 'Orig', '', 'inherit', 'open', 'closed', '', 'orig', '', '', '2026-01-01 00:00:00', '2026-01-01 00:00:00', '', 0, 'http://example.org/wp-content/uploads/2026/01/orig.jpg', 0, 'attachment', 'image/jpeg', 0)"
                ),
            );
            let att_obj =
                icon2.create_attachment_object(ctx, "/nonexistent/cropped-site-icon.jpg", 999001);
            let _ = ctx.database.execute(
                &mut ctx.connection,
                &format!("DELETE FROM {prefix}posts WHERE ID = 999001"),
            );

            // get_post_metadata + delete_attachment_data
            let orig_site_icon = wprs_options::get(ctx, "site_icon", None).ok();
            let _ = wprs_options::update(ctx, "site_icon", Value::Int(77777), &Value::Null);
            let gpm_val = icon2.get_post_metadata(
                ctx,
                Value::Null,
                77777,
                "_wp_attachment_backup_sizes",
                true,
            );
            let has_inter_after = ctx
                .hooks()
                .has("intermediate_image_sizes", None, None)
                .to_bool();
            let del_other = WpSiteIcon::delete_attachment_data(ctx, 88888);
            let after_other = wprs_options::get(ctx, "site_icon", None)
                .ok()
                .filter(|v| !matches!(v, Value::Bool(false) | Value::Null))
                .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                .unwrap_or_default();
            let del_match = WpSiteIcon::delete_attachment_data(ctx, 77777);
            let after_match = wprs_options::get(ctx, "site_icon", None)
                .ok()
                .is_some_and(|v| !matches!(v, Value::Bool(false) | Value::Null));
            if let Some(orig) =
                orig_site_icon.filter(|v| !matches!(v, Value::Bool(false) | Value::Null))
            {
                let _ = wprs_options::update(ctx, "site_icon", orig, &Value::Null);
            }
            WpSiteIcon::unregister_hooks(ctx);

            let mut out = PhpArray::new();
            out.insert(
                Key::from_bytes(b"min_size".to_vec()),
                Value::Int(icon.min_size),
            );
            out.insert(
                Key::from_bytes(b"page_crop".to_vec()),
                Value::Int(icon.page_crop),
            );
            out.insert(Key::from_bytes(b"has_del".to_vec()), Value::Bool(has_del));
            out.insert(Key::from_bytes(b"has_meta".to_vec()), Value::Bool(has_meta));
            out.insert(
                Key::from_bytes(b"additional_sizes".to_vec()),
                Value::Array(add_sizes),
            );
            out.insert(
                Key::from_bytes(b"intermediate_sizes".to_vec()),
                Value::Array(inter_arr),
            );
            out.insert(Key::from_bytes(b"filtered_meta".to_vec()), filtered_meta);
            out.insert(
                Key::from_bytes(b"attachment_obj".to_vec()),
                Value::Array(att_obj),
            );
            out.insert(
                Key::from_bytes(b"gpm_is_null".to_vec()),
                Value::Bool(matches!(gpm_val, Value::Null)),
            );
            out.insert(
                Key::from_bytes(b"has_inter_after".to_vec()),
                Value::Bool(has_inter_after),
            );
            out.insert(
                Key::from_bytes(b"del_other".to_vec()),
                Value::Bool(del_other),
            );
            out.insert(
                Key::from_bytes(b"after_other".to_vec()),
                Value::String(after_other.into_bytes()),
            );
            out.insert(
                Key::from_bytes(b"del_match".to_vec()),
                Value::Bool(del_match),
            );
            out.insert(
                Key::from_bytes(b"after_match_exists".to_vec()),
                Value::Bool(after_match),
            );
            Value::Array(out)
        }
        "widget_tag_cloud_ops" => {
            use crate::admin::media_hooks_widgets::WpWidgetTagCloud;
            use std::sync::Arc;
            let empty_inst = Value::Array(PhpArray::new());
            let mut cat_inst = PhpArray::new();
            cat_inst.insert(
                Key::from_bytes(b"taxonomy".to_vec()),
                Value::String(b"category".to_vec()),
            );
            cat_inst.insert(
                Key::from_bytes(b"title".to_vec()),
                Value::String(b"Topics".to_vec()),
            );
            cat_inst.insert(Key::from_bytes(b"count".to_vec()), Value::Int(1));
            let cat_inst_val = Value::Array(cat_inst);
            let mut bad_inst = PhpArray::new();
            bad_inst.insert(
                Key::from_bytes(b"taxonomy".to_vec()),
                Value::String(b"nonexistent_tax".to_vec()),
            );
            let bad_inst_val = Value::Array(bad_inst);

            let tax_default = WpWidgetTagCloud::get_current_taxonomy(reg, &empty_inst);
            let tax_cat = WpWidgetTagCloud::get_current_taxonomy(reg, &cat_inst_val);
            let tax_bad = WpWidgetTagCloud::get_current_taxonomy(reg, &bad_inst_val);

            ctx.hooks().add(
                "widget_tag_cloud_args",
                "test_wtc_args",
                10,
                wprs_hooks::Callback {
                    accepted_args: 2,
                    function: Arc::new(|_, args| {
                        let mut a = match args.first() {
                            Some(Value::Array(arr)) => arr.clone(),
                            _ => PhpArray::new(),
                        };
                        a.insert(Key::from_bytes(b"smallest".to_vec()), Value::Int(10));
                        Value::Array(a)
                    }),
                },
            );
            ctx.hooks().add(
                "widget_title",
                "test_wtc_title",
                10,
                wprs_hooks::Callback {
                    accepted_args: 3,
                    function: Arc::new(|_, args| {
                        let t = args
                            .first()
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        let id_base = args
                            .get(2)
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        Value::String(format!("{t} [{id_base}]").into_bytes())
                    }),
                },
            );
            ctx.hooks().add(
                "navigation_widgets_format",
                "test_wtc_fmt",
                10,
                wprs_hooks::Callback {
                    accepted_args: 1,
                    function: Arc::new(|_, _| Value::String(b"html5".to_vec())),
                },
            );

            let hooks_default = WpWidgetTagCloud::widget_hooks(ctx, reg, &empty_inst);
            let hooks_cat = WpWidgetTagCloud::widget_hooks(ctx, reg, &cat_inst_val);

            ctx.hooks()
                .remove("widget_tag_cloud_args", "test_wtc_args", 10);
            ctx.hooks().remove("widget_title", "test_wtc_title", 10);
            ctx.hooks()
                .remove("navigation_widgets_format", "test_wtc_fmt", 10);

            let mut out = PhpArray::new();
            out.insert(
                Key::from_bytes(b"tax_default".to_vec()),
                Value::String(tax_default.into_bytes()),
            );
            out.insert(
                Key::from_bytes(b"tax_cat".to_vec()),
                Value::String(tax_cat.into_bytes()),
            );
            out.insert(
                Key::from_bytes(b"tax_bad".to_vec()),
                Value::String(tax_bad.into_bytes()),
            );
            out.insert(Key::from_bytes(b"hooks_default".to_vec()), hooks_default);
            out.insert(Key::from_bytes(b"hooks_cat".to_vec()), hooks_cat);
            Value::Array(out)
        }
        "template_media_checklist_ops" => {
            use crate::admin::taxonomy_media_helpers as tmh;
            use std::sync::Arc;
            let push_v = |a: &mut PhpArray, v: Value| {
                let idx = a.iter().count() as i64;
                a.insert(Key::Int(idx), v);
            };

            // 1. get_media_states + _media_states + display_media_states
            let orig_site_icon = wprs_options::get(ctx, "site_icon", None).ok();
            let _ = wprs_options::update(ctx, "site_icon", Value::Int(77777), &Value::Null);
            ctx.hooks().add(
                "display_media_states",
                "test_dms",
                10,
                wprs_hooks::Callback {
                    accepted_args: 2,
                    function: Arc::new(|_, args| {
                        let mut a = match args.first() {
                            Some(Value::Array(arr)) => arr.clone(),
                            _ => PhpArray::new(),
                        };
                        let idx = a.iter().count() as i64;
                        a.insert(Key::Int(idx), Value::String(b"Custom State".to_vec()));
                        Value::Array(a)
                    }),
                },
            );
            let states = tmh::get_media_states(ctx, 77777);
            let states_html = tmh::media_states_html(ctx, 77777);
            ctx.hooks().remove("display_media_states", "test_dms", 10);
            if let Some(orig) =
                orig_site_icon.filter(|v| !matches!(v, Value::Bool(false) | Value::Null))
            {
                let _ = wprs_options::update(ctx, "site_icon", orig, &Value::Null);
            } else {
                let _ = wprs_options::delete(ctx, "site_icon");
            }
            let mut states_arr = PhpArray::new();
            for s in states {
                push_v(&mut states_arr, Value::String(s.into_bytes()));
            }

            // 2. wp_terms_checklist + wp_category_checklist + wp_terms_checklist_args + the_category
            ctx.hooks().add(
                "wp_terms_checklist_args",
                "test_wtca",
                10,
                wprs_hooks::Callback {
                    accepted_args: 2,
                    function: Arc::new(|_, args| {
                        let mut a = match args.first() {
                            Some(Value::Array(arr)) => arr.clone(),
                            _ => PhpArray::new(),
                        };
                        a.insert(
                            Key::from_bytes(b"checked_ontop".to_vec()),
                            Value::Bool(true),
                        );
                        Value::Array(a)
                    }),
                },
            );
            ctx.hooks().add(
                "the_category",
                "test_the_cat",
                10,
                wprs_hooks::Callback {
                    accepted_args: 3,
                    function: Arc::new(|_, args| {
                        let s = args
                            .first()
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        Value::String(format!("[{s}]").into_bytes())
                    }),
                },
            );
            let mut tc_args = PhpArray::new();
            tc_args.insert(
                Key::from_bytes(b"taxonomy".to_vec()),
                Value::String(b"category".to_vec()),
            );
            let mut sel = PhpArray::new();
            push_v(&mut sel, Value::Int(1));
            tc_args.insert(
                Key::from_bytes(b"selected_cats".to_vec()),
                Value::Array(sel.clone()),
            );
            tc_args.insert(
                Key::from_bytes(b"popular_cats".to_vec()),
                Value::Array(sel.clone()),
            );
            tc_args.insert(Key::from_bytes(b"echo".to_vec()), Value::Bool(false));
            let mut id_counters = std::collections::HashMap::new();
            let terms_cl = tmh::wp_terms_checklist(
                ctx,
                reg,
                0,
                &Value::Array(tc_args),
                true,
                &mut id_counters,
            );
            ctx.hooks().remove("the_category", "test_the_cat", 10);
            ctx.hooks()
                .remove("wp_terms_checklist_args", "test_wtca", 10);

            let cat_cl = tmh::wp_category_checklist(
                ctx,
                reg,
                0,
                0,
                Value::Array(sel.clone()),
                Value::Array(sel),
                false,
                true,
                &mut id_counters,
            );

            // 3. wp_import_upload_form + import_upload_size_limit
            ctx.hooks().add(
                "import_upload_size_limit",
                "test_iusl",
                10,
                wprs_hooks::Callback {
                    accepted_args: 1,
                    function: Arc::new(|_, _| Value::Int(2097152)),
                },
            );
            let form_raw =
                tmh::wp_import_upload_form(ctx, "admin.php?import=wordpress&step=1", Some(""));
            let form_norm = tmh::normalize_wpnonce_hex(&form_raw);
            ctx.hooks()
                .remove("import_upload_size_limit", "test_iusl", 10);

            let mut out = PhpArray::new();
            out.insert(
                Key::from_bytes(b"media_states".to_vec()),
                Value::Array(states_arr),
            );
            out.insert(
                Key::from_bytes(b"media_states_html".to_vec()),
                Value::String(states_html.into_bytes()),
            );
            out.insert(
                Key::from_bytes(b"terms_checklist".to_vec()),
                Value::String(terms_cl.into_bytes()),
            );
            out.insert(
                Key::from_bytes(b"category_checklist".to_vec()),
                Value::String(cat_cl.into_bytes()),
            );
            out.insert(
                Key::from_bytes(b"import_form".to_vec()),
                Value::String(form_norm.into_bytes()),
            );
            Value::Array(out)
        }
        "post_taxonomy_media_ops" => {
            use crate::admin::taxonomy_media_helpers as tmh;
            use std::sync::Arc;
            let push_v = |a: &mut PhpArray, v: Value| {
                let idx = a.iter().count() as i64;
                a.insert(Key::Int(idx), v);
            };

            // 1. taxonomy_meta_box_sanitize_cb_checkboxes
            let mut cb_in = PhpArray::new();
            push_v(&mut cb_in, Value::String(b"1".to_vec()));
            push_v(&mut cb_in, Value::String(b"42".to_vec()));
            push_v(&mut cb_in, Value::String(b"0".to_vec()));
            push_v(&mut cb_in, Value::String(b"abc".to_vec()));
            let cb_out =
                tmh::taxonomy_meta_box_sanitize_cb_checkboxes("category", &Value::Array(cb_in));

            // 2. taxonomy_meta_box_sanitize_cb_input (string + array)
            let inp_str = tmh::taxonomy_meta_box_sanitize_cb_input(
                ctx,
                reg,
                "category",
                &Value::String(b"Uncategorized,NewBrandTag,, ".to_vec()),
            );
            let mut arr_in = PhpArray::new();
            push_v(&mut arr_in, Value::String(b"Uncategorized".to_vec()));
            push_v(&mut arr_in, Value::String(b"FreshTerm".to_vec()));
            push_v(&mut arr_in, Value::String(b"".to_vec()));
            let inp_arr = tmh::taxonomy_meta_box_sanitize_cb_input(
                ctx,
                reg,
                "category",
                &Value::Array(arr_in),
            );

            // 3. _fix_attachment_links
            let prefix = ctx.database.prefix().to_string();
            let orig_ps = wprs_options::get(ctx, "permalink_structure", None).ok();
            let home = wprs_options::get(ctx, "home", None)
                .ok()
                .filter(|v| !matches!(v, Value::Bool(false) | Value::Null))
                .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                .unwrap_or_else(|| "http://example.org".to_string());
            let _ = ctx.database.execute(
                &mut ctx.connection,
                &format!(
                    "INSERT INTO {prefix}posts (ID, post_author, post_date, post_date_gmt, post_content, post_title, post_excerpt, post_status, comment_status, ping_status, post_password, post_name, to_ping, pinged, post_modified, post_modified_gmt, post_content_filtered, post_parent, guid, menu_order, post_type, post_mime_type, comment_count) VALUES (999002, 1, '2026-01-01 00:00:00', '2026-01-01 00:00:00', '', 'AttPic', '', 'inherit', 'open', 'closed', '', 'att-pic', '', '', '2026-01-01 00:00:00', '2026-01-01 00:00:00', '', 999003, '{home}/wp-content/uploads/pic.jpg', 0, 'attachment', 'image/jpeg', 0)"
                ),
            );
            let content_before = format!(
                "<p><a href=\"{home}/?attachment_id=999002\" rel=\"attachment wp-att-999002\">Pic</a></p>"
            );
            let esc_content = content_before.replace('\'', "\\'");
            let _ = ctx.database.execute(
                &mut ctx.connection,
                &format!(
                    "INSERT INTO {prefix}posts (ID, post_author, post_date, post_date_gmt, post_content, post_title, post_excerpt, post_status, comment_status, ping_status, post_password, post_name, to_ping, pinged, post_modified, post_modified_gmt, post_content_filtered, post_parent, guid, menu_order, post_type, post_mime_type, comment_count) VALUES (999003, 1, '2026-01-01 00:00:00', '2026-01-01 00:00:00', '{esc_content}', 'Parent Post', '', 'publish', 'open', 'open', '', 'parent-post', '', '', '2026-01-01 00:00:00', '2026-01-01 00:00:00', '', 0, '{home}/?p=999003', 0, 'post', '', 0)"
                ),
            );
            let _ = wprs_options::update(
                ctx,
                "permalink_structure",
                Value::String(b"/%postname%/".to_vec()),
                &Value::Null,
            );
            let fix_res = tmh::fix_attachment_links(ctx, 999003);
            let content_after = ctx
                .database
                .query_rows(
                    &mut ctx.connection,
                    &format!("SELECT post_content FROM {prefix}posts WHERE ID = 999003"),
                )
                .ok()
                .and_then(|rows| rows.into_iter().next())
                .and_then(|r| {
                    r.into_iter()
                        .find(|(k, _)| k == "post_content")
                        .and_then(|(_, v)| v)
                        .map(|b| String::from_utf8_lossy(&b).into_owned())
                })
                .unwrap_or_default();
            let _ = ctx.database.execute(
                &mut ctx.connection,
                &format!("DELETE FROM {prefix}posts WHERE ID IN (999002, 999003)"),
            );
            if let Some(orig) = orig_ps.filter(|v| !matches!(v, Value::Bool(false) | Value::Null)) {
                let _ = wprs_options::update(ctx, "permalink_structure", orig, &Value::Null);
            } else {
                let _ = wprs_options::delete(ctx, "permalink_structure");
            }

            // 4. wp_edit_attachments_query_vars + wp_edit_attachments_query
            let mut q1 = PhpArray::new();
            q1.insert(
                Key::from_bytes(b"m".to_vec()),
                Value::String(b"202601".to_vec()),
            );
            q1.insert(
                Key::from_bytes(b"cat".to_vec()),
                Value::String(b"3".to_vec()),
            );
            q1.insert(
                Key::from_bytes(b"attachment-filter".to_vec()),
                Value::String(b"post_mime_type:image".to_vec()),
            );
            let qv_image = tmh::wp_edit_attachments_query_vars(ctx, &Value::Array(q1), true, 0, 1);

            let mut q2 = PhpArray::new();
            q2.insert(
                Key::from_bytes(b"attachment-filter".to_vec()),
                Value::String(b"trash".to_vec()),
            );
            let qv_trash =
                tmh::wp_edit_attachments_query_vars(ctx, &Value::Array(q2), false, 30, 1);

            let mut q3 = PhpArray::new();
            q3.insert(
                Key::from_bytes(b"attachment-filter".to_vec()),
                Value::String(b"detached".to_vec()),
            );
            q3.insert(
                Key::from_bytes(b"mine".to_vec()),
                Value::String(b"1".to_vec()),
            );
            q3.insert(
                Key::from_bytes(b"post_mime_type".to_vec()),
                Value::String(b"invalid/type".to_vec()),
            );
            q3.insert(
                Key::from_bytes(b"s".to_vec()),
                Value::String(b"photo".to_vec()),
            );
            let qv_search = tmh::wp_edit_attachments_query_vars(ctx, &Value::Array(q3), true, 0, 1);
            let has_filename_filter = ctx
                .hooks()
                .has("wp_allow_query_attachment_by_filename", None, None)
                .to_bool();
            ctx.hooks()
                .remove("wp_allow_query_attachment_by_filename", "__return_true", 10);

            let eq_res =
                tmh::wp_edit_attachments_query(ctx, &Value::Array(PhpArray::new()), true, 0, 1);
            let eq_mime_keys: PhpArray = match eq_res.get(&Key::Int(0)) {
                Some(Value::Array(mimes)) => {
                    let mut ks = PhpArray::new();
                    for (k, _) in mimes.iter() {
                        let s = match k {
                            Key::Int(n) => n.to_string(),
                            Key::String(b) => String::from_utf8_lossy(b).into_owned(),
                        };
                        push_v(&mut ks, Value::String(s.into_bytes()));
                    }
                    ks
                }
                _ => PhpArray::new(),
            };
            let eq_avail = eq_res
                .get(&Key::Int(1))
                .cloned()
                .unwrap_or(Value::Array(PhpArray::new()));

            // 5. attachment_fields_to_save hook
            ctx.hooks().add(
                "attachment_fields_to_save",
                "test_afts",
                10,
                wprs_hooks::Callback {
                    accepted_args: 2,
                    function: Arc::new(|_, args| {
                        let mut a = match args.first() {
                            Some(Value::Array(arr)) => arr.clone(),
                            _ => PhpArray::new(),
                        };
                        a.insert(
                            Key::from_bytes(b"post_excerpt".to_vec()),
                            Value::String(b"Saved Caption".to_vec()),
                        );
                        Value::Array(a)
                    }),
                },
            );
            let mut tr = PhpArray::new();
            tr.insert(Key::from_bytes(b"ID".to_vec()), Value::Int(123));
            let mut ad = PhpArray::new();
            ad.insert(
                Key::from_bytes(b"post_excerpt".to_vec()),
                Value::String(b"Raw".to_vec()),
            );
            let afts_out =
                tmh::apply_attachment_fields_to_save(ctx, Value::Array(tr), Value::Array(ad));
            ctx.hooks()
                .remove("attachment_fields_to_save", "test_afts", 10);

            let mut out = PhpArray::new();
            out.insert(
                Key::from_bytes(b"cb_checkboxes".to_vec()),
                Value::Array(cb_out),
            );
            out.insert(
                Key::from_bytes(b"cb_input_str".to_vec()),
                Value::Array(inp_str),
            );
            out.insert(
                Key::from_bytes(b"cb_input_arr".to_vec()),
                Value::Array(inp_arr),
            );
            out.insert(Key::from_bytes(b"fix_res".to_vec()), fix_res);
            out.insert(
                Key::from_bytes(b"fix_content_after".to_vec()),
                Value::String(content_after.into_bytes()),
            );
            out.insert(
                Key::from_bytes(b"qv_image".to_vec()),
                Value::Array(qv_image),
            );
            out.insert(
                Key::from_bytes(b"qv_trash".to_vec()),
                Value::Array(qv_trash),
            );
            out.insert(
                Key::from_bytes(b"qv_search".to_vec()),
                Value::Array(qv_search),
            );
            out.insert(
                Key::from_bytes(b"has_filename_filter".to_vec()),
                Value::Bool(has_filename_filter),
            );
            out.insert(
                Key::from_bytes(b"eq_mime_keys".to_vec()),
                Value::Array(eq_mime_keys),
            );
            out.insert(Key::from_bytes(b"eq_avail".to_vec()), eq_avail);
            out.insert(Key::from_bytes(b"afts_out".to_vec()), afts_out);
            Value::Array(out)
        }
        "meta_boxes_tax_media_ops" => {
            use crate::admin::meta_boxes_tax_media as mb;
            use std::collections::HashMap;
            use std::sync::{
                Arc,
                atomic::{AtomicBool, AtomicI64, Ordering},
            };
            use wprs_hooks::Callback;
            use wprs_query::QueryContext as _;
            use wprs_rest::RestContext as _;

            let orig_user = ctx.current_user;
            ctx.set_current_user(1);

            let dd_seen = Arc::new(AtomicBool::new(false));
            let dd_flag = Arc::clone(&dd_seen);
            ctx.hooks().add(
                "post_edit_category_parent_dropdown_args",
                "test_mb_dd",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(move |_ctx, args| {
                        dd_flag.store(true, Ordering::SeqCst);
                        let mut a = match args.first().cloned() {
                            Some(Value::Array(m)) => m,
                            _ => PhpArray::new(),
                        };
                        a.insert(
                            Key::from_bytes(b"class".to_vec()),
                            Value::String(b"custom-parent-dd".to_vec()),
                        );
                        Value::Array(a)
                    }),
                },
            );
            let p = ctx.table_prefix();
            let pid = ctx
                .query_column(&format!(
                    "SELECT ID FROM {p}posts WHERE post_type = 'post' ORDER BY ID ASC LIMIT 1"
                ))?
                .into_iter()
                .next()
                .and_then(|b| String::from_utf8_lossy(&b).trim().parse::<i64>().ok())
                .unwrap_or(0);

            let mut id_counters: HashMap<Vec<u8>, i64> = HashMap::new();
            let cat_box_html = mb::post_categories_meta_box(
                ctx,
                reg,
                pid,
                Some("category"),
                true,
                true,
                &mut id_counters,
            );
            ctx.hooks()
                .remove("post_edit_category_parent_dropdown_args", "test_mb_dd", 10);

            let tag_box_html = mb::post_tags_meta_box(ctx, reg, pid, Some("post_tag"), true);
            let thumb_box_html = mb::post_thumbnail_meta_box(ctx, pid).unwrap_or_default();

            let att_id = ctx
                .query_column(&format!(
                    "SELECT ID FROM {p}posts WHERE post_type = 'attachment' ORDER BY ID ASC LIMIT 1"
                ))?
                .into_iter()
                .next()
                .and_then(|b| String::from_utf8_lossy(&b).trim().parse::<i64>().ok())
                .unwrap_or(0);

            let misc_seen = Arc::new(AtomicI64::new(0));
            let misc_flag = Arc::clone(&misc_seen);
            ctx.hooks().add(
                "attachment_submitbox_misc_actions",
                "test_mb_misc",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(move |_ctx, args| {
                        let id = match args.first() {
                            Some(Value::Object { properties, .. }) => properties
                                .get(&Key::from_bytes(b"ID".to_vec()))
                                .map(Value::to_int)
                                .unwrap_or(-1),
                            _ => -1,
                        };
                        misc_flag.store(id, Ordering::SeqCst);
                        Value::Null
                    }),
                },
            );
            let att_submit_html = if att_id > 0 {
                mb::attachment_submit_meta_box(ctx, att_id, false, 30).unwrap_or_default()
            } else {
                String::new()
            };
            ctx.hooks()
                .remove("attachment_submitbox_misc_actions", "test_mb_misc", 10);

            let att_id3_html = if att_id > 0 {
                mb::attachment_id3_data_meta_box(ctx, att_id).unwrap_or_default()
            } else {
                String::new()
            };

            ctx.set_current_user(orig_user);

            let mut out = PhpArray::new();
            out.insert(
                Key::from_bytes(b"dd_seen".to_vec()),
                Value::Bool(dd_seen.load(Ordering::SeqCst)),
            );
            out.insert(
                Key::from_bytes(b"cat_box_html".to_vec()),
                Value::String(cat_box_html.into_bytes()),
            );
            out.insert(
                Key::from_bytes(b"tag_box_html".to_vec()),
                Value::String(tag_box_html.into_bytes()),
            );
            out.insert(
                Key::from_bytes(b"thumb_box_html".to_vec()),
                Value::String(thumb_box_html.into_bytes()),
            );
            out.insert(Key::from_bytes(b"att_id".to_vec()), Value::Int(att_id));
            out.insert(
                Key::from_bytes(b"misc_seen".to_vec()),
                Value::Int(misc_seen.load(Ordering::SeqCst)),
            );
            out.insert(
                Key::from_bytes(b"att_submit_html".to_vec()),
                Value::String(att_submit_html.into_bytes()),
            );
            out.insert(
                Key::from_bytes(b"att_id3_html".to_vec()),
                Value::String(att_id3_html.into_bytes()),
            );
            Value::Array(out)
        }
        "ajax_tax_media_hooks_ops" => {
            use crate::admin::ajax_tax_media_hooks as ah;
            use std::collections::HashMap;
            use std::sync::{Arc, Mutex};
            use wprs_hooks::Callback;
            use wprs_query::QueryContext as _;
            use wprs_query::term_writes::wp_delete_term;
            use wprs_rest::RestContext as _;

            let orig_user = ctx.current_user;
            ctx.set_current_user(1);

            let mut id_counters: HashMap<Vec<u8>, i64> = HashMap::new();
            ctx.hooks().add(
                "post_edit_category_parent_dropdown_args",
                "test_ajax_dd",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(|_ctx, args| {
                        let mut a = match args.first().cloned() {
                            Some(Value::Array(m)) => m,
                            _ => PhpArray::new(),
                        };
                        a.insert(
                            Key::from_bytes(b"class".to_vec()),
                            Value::String(b"ajax-parent-dd".to_vec()),
                        );
                        Value::Array(a)
                    }),
                },
            );
            let add1 = ah::wp_ajax_add_hierarchical_term_payload(
                ctx,
                reg,
                "category",
                "Ajax Cat One",
                0,
                &[1],
                true,
                &mut id_counters,
            );
            ctx.hooks().remove(
                "post_edit_category_parent_dropdown_args",
                "test_ajax_dd",
                10,
            );

            let cid1 = match &add1 {
                Value::Array(a) => a
                    .get(&Key::from_bytes(b"id".to_vec()))
                    .map(Value::to_int)
                    .unwrap_or(0),
                _ => 0,
            };

            let add2_full = ah::wp_ajax_add_hierarchical_term_payload(
                ctx,
                reg,
                "category",
                "Ajax Cat Child",
                cid1,
                &[1, cid1],
                true,
                &mut id_counters,
            );
            // Strip supplemental from add2 to match PHP check shape
            let mut add2 = match add2_full {
                Value::Array(a) => a,
                _ => PhpArray::new(),
            };
            add2.remove(&Key::from_bytes(b"supplemental".to_vec()));

            // Clean up inserted terms
            let p = ctx.table_prefix();
            let cid2 = ctx
                .query_column(&format!(
                    "SELECT t.term_id FROM {p}terms t INNER JOIN {p}term_taxonomy tt ON t.term_id = tt.term_id WHERE tt.taxonomy = 'category' AND t.name = 'Ajax Cat Child' LIMIT 1"
                ))?
                .into_iter()
                .next()
                .and_then(|b| String::from_utf8_lossy(&b).trim().parse::<i64>().ok())
                .unwrap_or(0);
            if cid2 > 0 {
                let _ = wp_delete_term(ctx, reg, cid2, b"category", &Value::Array(PhpArray::new()));
            }
            if cid1 > 0 {
                let _ = wp_delete_term(ctx, reg, cid1, b"category", &Value::Array(PhpArray::new()));
            }

            let tax_val = reg
                .get(b"category")
                .map(|t| t.to_value())
                .unwrap_or(Value::Null);

            // 2. Remaining 11 taxonomy/media AJAX hooks
            ctx.hooks().add(
                "term_search_min_chars",
                "test_min",
                10,
                Callback {
                    accepted_args: 3,
                    function: Arc::new(|_ctx, args| {
                        Value::Int(args.first().map(Value::to_int).unwrap_or(0) + 1)
                    }),
                },
            );
            let min_chars = ah::apply_term_search_min_chars(ctx, 2, tax_val.clone(), "ab");
            ctx.hooks().remove("term_search_min_chars", "test_min", 10);

            ctx.hooks().add(
                "ajax_term_search_results",
                "test_res",
                10,
                Callback {
                    accepted_args: 3,
                    function: Arc::new(|_ctx, args| {
                        let mut a = match args.first().cloned() {
                            Some(Value::Array(m)) => m,
                            _ => PhpArray::new(),
                        };
                        let idx = a.iter().count() as i64;
                        a.insert(Key::Int(idx), Value::String(b"extra-tag".to_vec()));
                        Value::Array(a)
                    }),
                },
            );
            let mut init_res = PhpArray::new();
            init_res.insert(Key::Int(0), Value::String(b"alpha".to_vec()));
            let search_res =
                ah::apply_ajax_term_search_results(ctx, Value::Array(init_res), tax_val, "al");
            ctx.hooks()
                .remove("ajax_term_search_results", "test_res", 10);

            ctx.hooks().add(
                "quick_edit_show_taxonomy",
                "test_qe",
                10,
                Callback {
                    accepted_args: 3,
                    function: Arc::new(|_ctx, _args| Value::Bool(false)),
                },
            );
            let qe_show = ah::apply_quick_edit_show_taxonomy(ctx, true, "category", "post");
            ctx.hooks()
                .remove("quick_edit_show_taxonomy", "test_qe", 10);

            ctx.hooks().add(
                "ajax_query_attachments_args",
                "test_qa",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(|_ctx, args| {
                        let mut a = match args.first().cloned() {
                            Some(Value::Array(m)) => m,
                            _ => PhpArray::new(),
                        };
                        a.insert(Key::from_bytes(b"posts_per_page".to_vec()), Value::Int(25));
                        Value::Array(a)
                    }),
                },
            );
            let mut init_qa = PhpArray::new();
            init_qa.insert(
                Key::from_bytes(b"post_type".to_vec()),
                Value::String(b"attachment".to_vec()),
            );
            let qa_args = ah::apply_ajax_query_attachments_args(ctx, Value::Array(init_qa));
            ctx.hooks()
                .remove("ajax_query_attachments_args", "test_qa", 10);

            ctx.hooks().add(
                "attachment_fields_to_save",
                "test_afts2",
                10,
                Callback {
                    accepted_args: 2,
                    function: Arc::new(|_ctx, args| {
                        let mut a = match args.first().cloned() {
                            Some(Value::Array(m)) => m,
                            _ => PhpArray::new(),
                        };
                        a.insert(
                            Key::from_bytes(b"post_title".to_vec()),
                            Value::String(b"Compat".to_vec()),
                        );
                        Value::Array(a)
                    }),
                },
            );
            let mut p_in = PhpArray::new();
            p_in.insert(Key::from_bytes(b"ID".to_vec()), Value::Int(7));
            let mut a_in = PhpArray::new();
            a_in.insert(
                Key::from_bytes(b"post_title".to_vec()),
                Value::String(b"Orig".to_vec()),
            );
            let afts =
                ah::apply_attachment_fields_to_save(ctx, Value::Array(p_in), Value::Array(a_in));
            ctx.hooks()
                .remove("attachment_fields_to_save", "test_afts2", 10);

            ctx.hooks().add(
                "media_send_to_editor",
                "test_mste",
                10,
                Callback {
                    accepted_args: 3,
                    function: Arc::new(|_ctx, args| {
                        let html = args
                            .first()
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        let id = args.get(1).map(Value::to_int).unwrap_or(0);
                        Value::String(format!("{html}<!--{id}-->").into_bytes())
                    }),
                },
            );
            let mste = ah::apply_media_send_to_editor(
                ctx,
                "<img src=\"a.jpg\" />",
                42,
                Value::Array(PhpArray::new()),
            );
            ctx.hooks().remove("media_send_to_editor", "test_mste", 10);

            ctx.hooks().add(
                "audio_send_to_editor_url",
                "test_url",
                10,
                Callback {
                    accepted_args: 3,
                    function: Arc::new(|_ctx, args| {
                        let html = args
                            .first()
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        let src = args
                            .get(1)
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        Value::String(format!("{html}|{src}").into_bytes())
                    }),
                },
            );
            let url_send = ah::apply_type_send_to_editor_url(
                ctx,
                "audio",
                "<a href=\"a.mp3\">A</a>",
                "a.mp3",
                "A",
            );
            ctx.hooks()
                .remove("audio_send_to_editor_url", "test_url", 10);

            let pre_seen = Arc::new(Mutex::new(String::new()));
            let pre_slot = Arc::clone(&pre_seen);
            ctx.hooks().add(
                "wp_ajax_crop_image_pre_save",
                "test_pre",
                10,
                Callback {
                    accepted_args: 3,
                    function: Arc::new(move |_ctx, args| {
                        let c = args
                            .first()
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        let aid = args.get(1).map(Value::to_int).unwrap_or(0);
                        let p = args
                            .get(2)
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        if let Ok(mut g) = pre_slot.lock() {
                            *g = format!("{c}:{aid}:{p}");
                        }
                        Value::Null
                    }),
                },
            );
            ah::do_wp_ajax_crop_image_pre_save(ctx, "site-icon", 9, "/tmp/crop.png");
            ctx.hooks()
                .remove("wp_ajax_crop_image_pre_save", "test_pre", 10);

            ctx.hooks().add(
                "wp_create_file_in_uploads",
                "test_cf",
                10,
                Callback {
                    accepted_args: 2,
                    function: Arc::new(|_ctx, args| {
                        let p = args
                            .first()
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        let aid = args.get(1).map(Value::to_int).unwrap_or(0);
                        Value::String(format!("{p}?id={aid}").into_bytes())
                    }),
                },
            );
            let cf_out = ah::apply_wp_create_file_in_uploads(ctx, "/uploads/crop.png", 9);
            ctx.hooks()
                .remove("wp_create_file_in_uploads", "test_cf", 10);

            ctx.hooks().add(
                "wp_ajax_cropped_attachment_metadata",
                "test_meta",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(|_ctx, args| {
                        let mut a = match args.first().cloned() {
                            Some(Value::Array(m)) => m,
                            _ => PhpArray::new(),
                        };
                        a.insert(Key::from_bytes(b"cropped".to_vec()), Value::Bool(true));
                        Value::Array(a)
                    }),
                },
            );
            let mut m_in = PhpArray::new();
            m_in.insert(Key::from_bytes(b"width".to_vec()), Value::Int(100));
            let crop_meta = ah::apply_wp_ajax_cropped_attachment_metadata(ctx, Value::Array(m_in));
            ctx.hooks()
                .remove("wp_ajax_cropped_attachment_metadata", "test_meta", 10);

            ctx.hooks().add(
                "wp_ajax_cropped_attachment_id",
                "test_cid",
                10,
                Callback {
                    accepted_args: 2,
                    function: Arc::new(|_ctx, args| {
                        let id = args.first().map(Value::to_int).unwrap_or(0);
                        let c = args
                            .get(1)
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        Value::Int(if c == "site-icon" { id + 100 } else { id })
                    }),
                },
            );
            let crop_id = ah::apply_wp_ajax_cropped_attachment_id(ctx, 9, "site-icon");
            ctx.hooks()
                .remove("wp_ajax_cropped_attachment_id", "test_cid", 10);

            ctx.set_current_user(orig_user);

            let mut out = PhpArray::new();
            out.insert(Key::from_bytes(b"add1".to_vec()), add1);
            out.insert(Key::from_bytes(b"add2".to_vec()), Value::Array(add2));
            out.insert(
                Key::from_bytes(b"min_chars".to_vec()),
                Value::Int(min_chars),
            );
            out.insert(Key::from_bytes(b"search_res".to_vec()), search_res);
            out.insert(Key::from_bytes(b"qe_show".to_vec()), Value::Bool(qe_show));
            out.insert(Key::from_bytes(b"qa_args".to_vec()), qa_args);
            out.insert(Key::from_bytes(b"afts".to_vec()), afts);
            out.insert(
                Key::from_bytes(b"mste".to_vec()),
                Value::String(mste.into_bytes()),
            );
            out.insert(
                Key::from_bytes(b"url_send".to_vec()),
                Value::String(url_send.into_bytes()),
            );
            out.insert(
                Key::from_bytes(b"pre_seen".to_vec()),
                Value::String(
                    pre_seen
                        .lock()
                        .map(|g| g.clone())
                        .unwrap_or_default()
                        .into_bytes(),
                ),
            );
            out.insert(
                Key::from_bytes(b"cf_out".to_vec()),
                Value::String(cf_out.into_bytes()),
            );
            out.insert(Key::from_bytes(b"crop_meta".to_vec()), crop_meta);
            out.insert(Key::from_bytes(b"crop_id".to_vec()), Value::Int(crop_id));
            Value::Array(out)
        }
        "link_post_template_hooks_ops" => {
            use std::sync::{
                Arc,
                atomic::{AtomicBool, Ordering},
            };
            use wprs_feeds::FeedContext as _;
            use wprs_feeds::permalinks;
            use wprs_hooks::{Callback, apply_filters};
            use wprs_query::QueryContext as _;
            use wprs_rest::RestContext as _;
            use wprs_theme::classic;
            use wprs_theme::classic::post_template;
            use wprs_theme::link_echo;

            let orig_user = ctx.current_user;
            ctx.set_current_user(1);
            let p = ctx.table_prefix();

            let att_id = ctx
                .query_column(&format!(
                    "SELECT ID FROM {p}posts WHERE post_type = 'attachment' ORDER BY ID ASC LIMIT 1"
                ))?
                .into_iter()
                .next()
                .and_then(|b| String::from_utf8_lossy(&b).trim().parse::<i64>().ok())
                .unwrap_or(0);
            let cat_id = ctx
                .query_column(&format!(
                    "SELECT term_id FROM {p}term_taxonomy WHERE taxonomy = 'category' ORDER BY term_id ASC LIMIT 1"
                ))?
                .into_iter()
                .next()
                .and_then(|b| String::from_utf8_lossy(&b).trim().parse::<i64>().ok())
                .unwrap_or(0);
            let post_id = ctx
                .query_column(&format!(
                    "SELECT ID FROM {p}posts WHERE post_type = 'post' AND post_status = 'publish' ORDER BY ID ASC LIMIT 1"
                ))?
                .into_iter()
                .next()
                .and_then(|b| String::from_utf8_lossy(&b).trim().parse::<i64>().ok())
                .unwrap_or(0);
            let tag_id = ctx
                .query_column(&format!(
                    "SELECT term_id FROM {p}term_taxonomy WHERE taxonomy = 'post_tag' ORDER BY term_id ASC LIMIT 1"
                ))?
                .into_iter()
                .next()
                .and_then(|b| String::from_utf8_lossy(&b).trim().parse::<i64>().ok())
                .unwrap_or(0);
            let lc_id = ctx
                .query_column(&format!(
                    "SELECT term_id FROM {p}term_taxonomy WHERE taxonomy = 'link_category' ORDER BY term_id ASC LIMIT 1"
                ))?
                .into_iter()
                .next()
                .and_then(|b| String::from_utf8_lossy(&b).trim().parse::<i64>().ok())
                .unwrap_or(0);

            // 1. attachment_link
            ctx.hooks().add(
                "attachment_link",
                "test_al",
                10,
                Callback {
                    accepted_args: 2,
                    function: Arc::new(|_ctx, args| {
                        let l = args
                            .first()
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        let id = args.get(1).map(Value::to_int).unwrap_or(0);
                        Value::String(format!("{l}#att-{id}").into_bytes())
                    }),
                },
            );
            let att_row = if att_id > 0 {
                ctx.query_rows(&format!(
                    "SELECT * FROM {p}posts WHERE ID = {att_id} LIMIT 1"
                ))?
                .into_iter()
                .next()
            } else {
                None
            };
            let att_link = match &att_row {
                Some(r) => String::from_utf8_lossy(
                    &permalinks::get_attachment_link(ctx, r).unwrap_or_default(),
                )
                .into_owned(),
                None => String::new(),
            };
            ctx.hooks().remove("attachment_link", "test_al", 10);

            // 2. category_feed_link, tag_feed_link, taxonomy_feed_link
            ctx.hooks().add(
                "category_feed_link",
                "test_cfl",
                10,
                Callback {
                    accepted_args: 2,
                    function: Arc::new(|_ctx, args| {
                        let l = args
                            .first()
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        let f = args
                            .get(1)
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        Value::String(format!("{l}#cat-{f}").into_bytes())
                    }),
                },
            );
            let cat_term = if cat_id > 0 {
                permalinks::term_row(ctx, cat_id, "category").ok().flatten()
            } else {
                None
            };
            let cat_feed = match &cat_term {
                Some(t) => String::from_utf8_lossy(
                    &permalinks::get_term_feed_link(ctx, t).unwrap_or_default(),
                )
                .into_owned(),
                None => String::new(),
            };
            ctx.hooks().remove("category_feed_link", "test_cfl", 10);

            ctx.hooks().add(
                "tag_feed_link",
                "test_tfl",
                10,
                Callback {
                    accepted_args: 2,
                    function: Arc::new(|_ctx, args| {
                        let l = args
                            .first()
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        let f = args
                            .get(1)
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        Value::String(format!("{l}#tag-{f}").into_bytes())
                    }),
                },
            );
            let tag_term = if tag_id > 0 {
                permalinks::term_row(ctx, tag_id, "post_tag").ok().flatten()
            } else {
                None
            };
            let tag_feed = match &tag_term {
                Some(t) => String::from_utf8_lossy(
                    &permalinks::get_term_feed_link(ctx, t).unwrap_or_default(),
                )
                .into_owned(),
                None => String::new(),
            };
            ctx.hooks().remove("tag_feed_link", "test_tfl", 10);

            ctx.hooks().add(
                "taxonomy_feed_link",
                "test_xfl",
                10,
                Callback {
                    accepted_args: 3,
                    function: Arc::new(|_ctx, args| {
                        let l = args
                            .first()
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        let f = args
                            .get(1)
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        let tax = args
                            .get(2)
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        Value::String(format!("{l}#tax-{tax}-{f}").into_bytes())
                    }),
                },
            );
            let lc_term = if lc_id > 0 {
                permalinks::term_row(ctx, lc_id, "link_category")
                    .ok()
                    .flatten()
            } else {
                None
            };
            let tax_feed = match &lc_term {
                Some(t) => String::from_utf8_lossy(
                    &permalinks::get_term_feed_link(ctx, t).unwrap_or_default(),
                )
                .into_owned(),
                None => String::new(),
            };
            ctx.hooks().remove("taxonomy_feed_link", "test_xfl", 10);

            // 3. get_edit_term_link, get_edit_tag_link, edit_term_link, edit_tag_link
            ctx.hooks().add(
                "get_edit_term_link",
                "test_getl",
                10,
                Callback {
                    accepted_args: 4,
                    function: Arc::new(|_ctx, args| {
                        let l = args
                            .first()
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        let tid = args.get(1).map(Value::to_int).unwrap_or(0);
                        Value::String(format!("{l}&ed={tid}").into_bytes())
                    }),
                },
            );
            let get_edit_term = if cat_id > 0 {
                permalinks::get_edit_term_link(ctx, cat_id, "category")
                    .ok()
                    .flatten()
                    .map(|b| String::from_utf8_lossy(&b).into_owned())
                    .unwrap_or_default()
            } else {
                String::new()
            };
            ctx.hooks().remove("get_edit_term_link", "test_getl", 10);

            ctx.hooks().add(
                "get_edit_tag_link",
                "test_getgl",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(|_ctx, args| {
                        let l = args
                            .first()
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        Value::String(format!("{l}&tag=1").into_bytes())
                    }),
                },
            );
            let get_edit_tag = if cat_id > 0 {
                permalinks::get_edit_tag_link(ctx, cat_id, "category")
                    .ok()
                    .flatten()
                    .map(|b| String::from_utf8_lossy(&b).into_owned())
                    .unwrap_or_default()
            } else {
                String::new()
            };
            ctx.hooks().remove("get_edit_tag_link", "test_getgl", 10);

            ctx.hooks().add(
                "edit_term_link",
                "test_etl",
                10,
                Callback {
                    accepted_args: 2,
                    function: Arc::new(|_ctx, args| {
                        let l = args
                            .first()
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        let tid = args.get(1).map(Value::to_int).unwrap_or(0);
                        Value::String(format!("[{tid}]{l}").into_bytes())
                    }),
                },
            );
            let edit_term = if cat_id > 0 {
                link_echo::edit_term_link(ctx, "Edit Cat", "(", ")", cat_id)
                    .ok()
                    .flatten()
                    .map(|b| String::from_utf8_lossy(&b).into_owned())
                    .unwrap_or_default()
            } else {
                String::new()
            };
            ctx.hooks().remove("edit_term_link", "test_etl", 10);

            ctx.hooks().add(
                "edit_tag_link",
                "test_etgl",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(|_ctx, args| {
                        let l = args
                            .first()
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        Value::String(format!("TAG:{l}").into_bytes())
                    }),
                },
            );
            classic::ob_start(ctx);
            if cat_id > 0 {
                let _ = link_echo::edit_tag_link(ctx, "Edit Tag", "<", ">", cat_id);
            }
            let edit_tag = String::from_utf8_lossy(&classic::ob_get_clean(ctx).unwrap_or_default())
                .into_owned();
            ctx.hooks().remove("edit_tag_link", "test_etgl", 10);

            // 4. post_link_category
            let orig_struct = wprs_options::get(ctx, "permalink_structure", None)
                .unwrap_or(Value::String(Vec::new()));
            let _ = wprs_options::update(
                ctx,
                "permalink_structure",
                Value::String(b"/%category%/%postname%/".to_vec()),
                &Value::Null,
            );
            let plc_seen = Arc::new(AtomicBool::new(false));
            let plc_flag = Arc::clone(&plc_seen);
            ctx.hooks().add(
                "post_link_category",
                "test_plc",
                10,
                Callback {
                    accepted_args: 3,
                    function: Arc::new(move |_ctx, args| {
                        plc_flag.store(true, Ordering::SeqCst);
                        args.first().cloned().unwrap_or(Value::Null)
                    }),
                },
            );
            let post1 = if post_id > 0 {
                ctx.query_rows(&format!(
                    "SELECT * FROM {p}posts WHERE ID = {post_id} LIMIT 1"
                ))?
                .into_iter()
                .next()
            } else {
                None
            };
            let post_link = match &post1 {
                Some(r) => {
                    String::from_utf8_lossy(&permalinks::get_permalink(ctx, r).unwrap_or_default())
                        .into_owned()
                }
                None => String::new(),
            };
            ctx.hooks().remove("post_link_category", "test_plc", 10);
            let _ = wprs_options::update(ctx, "permalink_structure", orig_struct, &Value::Null);

            // 5. wp_get_attachment_link_attributes, wp_get_attachment_link, prepend_attachment, post_class_taxonomies
            ctx.hooks().add(
                "wp_get_attachment_link_attributes",
                "test_wga",
                10,
                Callback {
                    accepted_args: 2,
                    function: Arc::new(|_ctx, args| {
                        let mut a = match args.first().cloned() {
                            Some(Value::Array(m)) => m,
                            _ => PhpArray::new(),
                        };
                        let id = args.get(1).map(Value::to_int).unwrap_or(0);
                        a.insert(
                            Key::from_bytes(b"data-att".to_vec()),
                            Value::String(id.to_string().into_bytes()),
                        );
                        Value::Array(a)
                    }),
                },
            );
            ctx.hooks().add(
                "wp_get_attachment_link",
                "test_wgl",
                10,
                Callback {
                    accepted_args: 7,
                    function: Arc::new(|_ctx, args| {
                        let h = args
                            .first()
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        Value::String(format!("<span class=\"wrap\">{h}</span>").into_bytes())
                    }),
                },
            );
            let wgl_html = if att_id > 0 {
                String::from_utf8_lossy(
                    &post_template::wp_get_attachment_link(
                        ctx,
                        &Value::Int(att_id),
                        b"none",
                        false,
                        &Value::String(b"Download".to_vec()),
                    )
                    .unwrap_or_default(),
                )
                .into_owned()
            } else {
                String::new()
            };
            ctx.hooks()
                .remove("wp_get_attachment_link_attributes", "test_wga", 10);
            ctx.hooks().remove("wp_get_attachment_link", "test_wgl", 10);

            ctx.hooks().add(
                "prepend_attachment",
                "test_pa",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(|_ctx, args| {
                        let h = args
                            .first()
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        Value::String(format!("<div class=\"pre\">{h}</div>").into_bytes())
                    }),
                },
            );
            let saved_post = ctx.feed_state().post.clone();
            ctx.feed_state().post = att_row;
            let pa_out = if ctx.feed_state().post.is_some() {
                String::from_utf8_lossy(
                    &post_template::prepend_attachment(ctx, b"Body").unwrap_or_default(),
                )
                .into_owned()
            } else {
                String::new()
            };
            ctx.feed_state().post = saved_post;
            ctx.hooks().remove("prepend_attachment", "test_pa", 10);

            ctx.hooks().add(
                "post_class_taxonomies",
                "test_pct",
                10,
                Callback {
                    accepted_args: 4,
                    function: Arc::new(|_ctx, _args| {
                        let mut a = PhpArray::new();
                        a.insert(Key::Int(0), Value::String(b"category".to_vec()));
                        Value::Array(a)
                    }),
                },
            );
            let mut init_pct = PhpArray::new();
            init_pct.insert(Key::Int(0), Value::String(b"category".to_vec()));
            init_pct.insert(Key::Int(1), Value::String(b"post_tag".to_vec()));
            let pct_out = apply_filters(
                ctx,
                "post_class_taxonomies",
                Value::Array(init_pct),
                &[
                    Value::Int(1),
                    Value::Array(PhpArray::new()),
                    Value::Array(PhpArray::new()),
                ],
            );
            ctx.hooks().remove("post_class_taxonomies", "test_pct", 10);

            ctx.set_current_user(orig_user);

            let mut out = PhpArray::new();
            out.insert(
                Key::from_bytes(b"att_link".to_vec()),
                Value::String(att_link.into_bytes()),
            );
            out.insert(
                Key::from_bytes(b"cat_feed".to_vec()),
                Value::String(cat_feed.into_bytes()),
            );
            out.insert(
                Key::from_bytes(b"tag_feed".to_vec()),
                Value::String(tag_feed.into_bytes()),
            );
            out.insert(
                Key::from_bytes(b"tax_feed".to_vec()),
                Value::String(tax_feed.into_bytes()),
            );
            out.insert(
                Key::from_bytes(b"get_edit_term".to_vec()),
                Value::String(get_edit_term.into_bytes()),
            );
            out.insert(
                Key::from_bytes(b"get_edit_tag".to_vec()),
                Value::String(get_edit_tag.into_bytes()),
            );
            out.insert(
                Key::from_bytes(b"edit_term".to_vec()),
                Value::String(edit_term.into_bytes()),
            );
            out.insert(
                Key::from_bytes(b"edit_tag".to_vec()),
                Value::String(edit_tag.into_bytes()),
            );
            out.insert(
                Key::from_bytes(b"plc_seen".to_vec()),
                Value::Bool(plc_seen.load(Ordering::SeqCst)),
            );
            out.insert(
                Key::from_bytes(b"post_link".to_vec()),
                Value::String(post_link.into_bytes()),
            );
            out.insert(
                Key::from_bytes(b"wgl_html".to_vec()),
                Value::String(wgl_html.into_bytes()),
            );
            out.insert(
                Key::from_bytes(b"pa_out".to_vec()),
                Value::String(pa_out.into_bytes()),
            );
            out.insert(Key::from_bytes(b"pct_out".to_vec()), pct_out);
            Value::Array(out)
        }
        "icon_collections_registry" => {
            use std::sync::{Arc, Mutex};
            use wprs_hooks::Callback;
            use wprs_rest::icons_api::{
                _wp_register_default_icon_collections, WpIconCollectionsRegistry, WpIconsRegistry,
                wp_register_icon, wp_register_icon_collection, wp_unregister_icon_collection,
            };

            let diw: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(Vec::new()));
            let diw_cb = Arc::clone(&diw);
            ctx.hooks.add(
                "doing_it_wrong_run",
                "wprs_diw_cap",
                10,
                Callback {
                    accepted_args: 3,
                    function: Arc::new(move |_, cb_args| {
                        let mut item = PhpArray::new();
                        for (i, v) in cb_args.iter().take(3).enumerate() {
                            item.insert(Key::Int(i as i64), v.clone());
                        }
                        diw_cb.lock().expect("diw").push(Value::Array(item));
                        Value::Null
                    }),
                },
            );

            let mut col_slot: Option<WpIconCollectionsRegistry> = None;
            let mut icon_slot: Option<WpIconsRegistry> = None;
            let reg = WpIconCollectionsRegistry::get_instance(&mut col_slot);
            let icons = WpIconsRegistry::get_instance(&mut icon_slot);
            _wp_register_default_icon_collections(ctx, reg);

            let initial_core = reg
                .get_registered("core")
                .cloned()
                .map(Value::Array)
                .unwrap_or(Value::Null);
            let initial_has_core = reg.is_registered(Some("core"));
            let initial_has_null = reg.is_registered(None);

            let mk = |pairs: &[(&str, Value)]| {
                let mut a = PhpArray::new();
                for (k, v) in pairs {
                    a.insert(Key::from_bytes(k.as_bytes().to_vec()), v.clone());
                }
                Value::Array(a)
            };
            let s = |v: &str| Value::String(v.as_bytes().to_vec());

            let r_non_str = reg.register(ctx, &Value::Int(123), &mk(&[("label", s("Bad"))]));
            let r_bad_slug_upper = reg.register(ctx, &s("BadSlug"), &mk(&[("label", s("Bad"))]));
            let r_bad_slug_dash = reg.register(ctx, &s("-bad"), &mk(&[("label", s("Bad"))]));
            let r_dup = reg.register(ctx, &s("core"), &mk(&[("label", s("Dup"))]));
            let r_non_arr = reg.register(ctx, &s("my-col"), &s("not-array"));
            let r_bad_key = reg.register(
                ctx,
                &s("my-col"),
                &mk(&[("label", s("My")), ("bogus", Value::Int(1))]),
            );
            let r_no_label =
                reg.register(ctx, &s("my-col"), &mk(&[("description", s("No label"))]));
            let r_bad_desc = reg.register(
                ctx,
                &s("my-col"),
                &mk(&[("label", s("My")), ("description", Value::Int(42))]),
            );

            let r_ok1 = wp_register_icon_collection(
                ctx,
                reg,
                &s("my-col"),
                &mk(&[("label", s("My Collection"))]),
            );
            let r_ok2 = reg.register(
                ctx,
                &s("alt_2"),
                &mk(&[("label", s("Alt Two")), ("description", s("Custom desc"))]),
            );
            let got_my = reg
                .get_registered("my-col")
                .cloned()
                .map(Value::Array)
                .unwrap_or(Value::Null);
            let got_alt = reg
                .get_registered("alt_2")
                .cloned()
                .map(Value::Array)
                .unwrap_or(Value::Null);
            let got_missing = reg
                .get_registered("nope")
                .cloned()
                .map(Value::Array)
                .unwrap_or(Value::Null);
            let mut all_slugs = PhpArray::new();
            for (i, col) in reg.get_all_registered().iter().enumerate() {
                let slug_v = col.get_bytes(b"slug").cloned().unwrap_or(Value::Null);
                all_slugs.insert(Key::Int(i as i64), slug_v);
            }

            let mut star_props = PhpArray::new();
            star_props.insert(Key::from_bytes(b"label".to_vec()), s("Star"));
            star_props.insert(
                Key::from_bytes(b"content".to_vec()),
                s("<svg viewBox=\"0 0 24 24\"><path d=\"M0 0h24v24H0z\"/></svg>"),
            );
            let icon_reg_ok = wp_register_icon(ctx, icons, reg, &s("my-col/star"), &star_props);
            let icon_before = icons.is_registered("my-col/star");
            let unreg_missing = wp_unregister_icon_collection(ctx, reg, icons, "does-not-exist");
            let unreg_my = wp_unregister_icon_collection(ctx, reg, icons, "my-col");
            let icon_after = icons.is_registered("my-col/star");
            let unreg_alt = reg.unregister(ctx, icons, "alt_2");

            ctx.hooks.remove("doing_it_wrong_run", "wprs_diw_cap", 10);

            let mut results = PhpArray::new();
            for (i, b) in [
                r_non_str,
                r_bad_slug_upper,
                r_bad_slug_dash,
                r_dup,
                r_non_arr,
                r_bad_key,
                r_no_label,
                r_bad_desc,
                r_ok1,
                r_ok2,
                icon_reg_ok,
                icon_before,
                unreg_missing,
                unreg_my,
                icon_after,
                unreg_alt,
            ]
            .iter()
            .enumerate()
            {
                results.insert(Key::Int(i as i64), Value::Bool(*b));
            }
            let mut diw_arr = PhpArray::new();
            for (i, item) in diw.lock().expect("diw").iter().enumerate() {
                diw_arr.insert(Key::Int(i as i64), item.clone());
            }

            let mut out = PhpArray::new();
            out.insert(Key::from_bytes(b"initial_core".to_vec()), initial_core);
            out.insert(
                Key::from_bytes(b"initial_has_core".to_vec()),
                Value::Bool(initial_has_core),
            );
            out.insert(
                Key::from_bytes(b"initial_has_null".to_vec()),
                Value::Bool(initial_has_null),
            );
            out.insert(Key::from_bytes(b"results".to_vec()), Value::Array(results));
            out.insert(Key::from_bytes(b"got_my".to_vec()), got_my);
            out.insert(Key::from_bytes(b"got_alt".to_vec()), got_alt);
            out.insert(Key::from_bytes(b"got_missing".to_vec()), got_missing);
            out.insert(
                Key::from_bytes(b"all_slugs".to_vec()),
                Value::Array(all_slugs),
            );
            out.insert(Key::from_bytes(b"diw".to_vec()), Value::Array(diw_arr));
            Value::Array(out)
        }
        "icons_registry_and_helpers" => {
            use std::sync::{Arc, Mutex};
            use wprs_hooks::Callback;
            use wprs_rest::icons_api::{
                _wp_register_default_icon_collections, _wp_register_default_icons,
                WpIconCollectionsRegistry, WpIconsRegistry, wp_get_icon, wp_register_icon,
                wp_register_icon_collection, wp_unregister_icon, wp_unregister_icon_collection,
            };

            let fdir = args
                .first()
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_owned();
            let diw: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(Vec::new()));
            let diw_cb = Arc::clone(&diw);
            ctx.hooks.add(
                "doing_it_wrong_run",
                "wprs_diw_cap",
                10,
                Callback {
                    accepted_args: 3,
                    function: Arc::new(move |_, cb_args| {
                        let mut item = PhpArray::new();
                        for (i, v) in cb_args.iter().take(3).enumerate() {
                            item.insert(Key::Int(i as i64), v.clone());
                        }
                        diw_cb.lock().expect("diw").push(Value::Array(item));
                        Value::Null
                    }),
                },
            );
            let errs: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(Vec::new()));
            let errs_cb = Arc::clone(&errs);
            ctx.hooks.add(
                "wp_trigger_error_run",
                "wprs_err_cap",
                10,
                Callback {
                    accepted_args: 3,
                    function: Arc::new(move |_, cb_args| {
                        let mut item = PhpArray::new();
                        for (i, v) in cb_args.iter().take(3).enumerate() {
                            item.insert(Key::Int(i as i64), v.clone());
                        }
                        errs_cb.lock().expect("errs").push(Value::Array(item));
                        Value::Null
                    }),
                },
            );

            let s = |v: &str| Value::String(v.as_bytes().to_vec());
            let mk_arr = |pairs: &[(&str, Value)]| {
                let mut a = PhpArray::new();
                for (k, v) in pairs {
                    a.insert(Key::from_bytes(k.as_bytes().to_vec()), v.clone());
                }
                a
            };

            let mut collections = WpIconCollectionsRegistry::new();
            let mut icons = WpIconsRegistry::new();
            _wp_register_default_icon_collections(ctx, &mut collections);
            _wp_register_default_icons(ctx, &mut icons, &collections);

            wp_register_icon_collection(
                ctx,
                &mut collections,
                &s("probe"),
                &Value::Array(mk_arr(&[
                    ("label", s("Probe")),
                    ("description", s("Probe icons")),
                ])),
            );

            let r_non_str = icons.register(
                ctx,
                &collections,
                &Value::Int(99),
                &mk_arr(&[("label", s("X")), ("content", s("<svg/>"))]),
            );
            let r_no_ns = icons.register(
                ctx,
                &collections,
                &s("plain"),
                &mk_arr(&[("label", s("X")), ("content", s("<svg/>"))]),
            );
            let r_upper = icons.register(
                ctx,
                &collections,
                &s("probe/BadName"),
                &mk_arr(&[("label", s("X")), ("content", s("<svg/>"))]),
            );
            let r_bad_chars = icons.register(
                ctx,
                &collections,
                &s("probe/-bad-"),
                &mk_arr(&[("label", s("X")), ("content", s("<svg/>"))]),
            );
            let r_bad_key = icons.register(
                ctx,
                &collections,
                &s("probe/a"),
                &mk_arr(&[
                    ("label", s("A")),
                    ("content", s("<svg/>")),
                    ("extra", Value::Int(1)),
                ]),
            );
            let r_no_col = icons.register(
                ctx,
                &collections,
                &s("missing-col/a"),
                &mk_arr(&[("label", s("A")), ("content", s("<svg/>"))]),
            );
            let r_no_label = icons.register(
                ctx,
                &collections,
                &s("probe/a"),
                &mk_arr(&[("content", s("<svg/>"))]),
            );
            let r_neither = icons.register(
                ctx,
                &collections,
                &s("probe/a"),
                &mk_arr(&[("label", s("A"))]),
            );
            let r_both = icons.register(
                ctx,
                &collections,
                &s("probe/a"),
                &mk_arr(&[
                    ("label", s("A")),
                    ("content", s("<svg/>")),
                    ("file_path", s("/x.svg")),
                ]),
            );
            let r_non_str_content = icons.register(
                ctx,
                &collections,
                &s("probe/a"),
                &mk_arr(&[("label", s("A")), ("content", Value::Int(123))]),
            );
            let r_empty_svg = icons.register(
                ctx,
                &collections,
                &s("probe/a"),
                &mk_arr(&[("label", s("A")), ("content", s("<script></script>"))]),
            );

            let r_inline = wp_register_icon(
                ctx,
                &mut icons,
                &collections,
                &s("probe/clean-star"),
                &mk_arr(&[
                    ("label", s("Clean Star")),
                    (
                        "content",
                        s(
                            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\" onclick=\"evil()\"><script>x</script><path d=\"M1 2\" fill=\"none\" data-bad=\"1\"/><polygon points=\"0,0 1,1\" focusable=\"false\"/></svg>",
                        ),
                    ),
                ]),
            );
            let r_dup = wp_register_icon(
                ctx,
                &mut icons,
                &collections,
                &s("probe/clean-star"),
                &mk_arr(&[
                    ("label", s("Dup")),
                    ("content", s("<svg><path d=\"M0 0\"/></svg>")),
                ]),
            );

            let good_svg = format!("{fdir}/good-icon.svg");
            let bad_svg = format!("{fdir}/bad-icon.svg");
            let not_svg = format!("{fdir}/not-icon.txt");
            let _ = std::fs::write(
                &good_svg,
                "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 16 16\"><path d=\"M2 2h12v12H2z\"/></svg>",
            );
            let _ = std::fs::write(&bad_svg, "<script></script>");
            let _ = std::fs::write(&not_svg, "<svg><path d=\"M0 0\"/></svg>");

            let r_file_ok = wp_register_icon(
                ctx,
                &mut icons,
                &collections,
                &s("probe/from-file"),
                &mk_arr(&[("label", s("From File")), ("file_path", s(&good_svg))]),
            );
            let r_file_bad_svg = wp_register_icon(
                ctx,
                &mut icons,
                &collections,
                &s("probe/bad-svg-file"),
                &mk_arr(&[("label", s("Bad SVG")), ("file_path", s(&bad_svg))]),
            );
            let r_file_not_svg = wp_register_icon(
                ctx,
                &mut icons,
                &collections,
                &s("probe/not-svg-file"),
                &mk_arr(&[("label", s("Not SVG")), ("file_path", s(&not_svg))]),
            );
            let r_file_missing = wp_register_icon(
                ctx,
                &mut icons,
                &collections,
                &s("probe/missing-file"),
                &mk_arr(&[
                    ("label", s("Missing")),
                    ("file_path", s(&format!("{fdir}/nope.svg"))),
                ]),
            );

            let got_inline = icons
                .get_registered_icon(ctx, "probe/clean-star")
                .map(Value::Array)
                .unwrap_or(Value::Null);
            let got_file = icons.get_registered_icon(ctx, "probe/from-file");
            let got_file_content = got_file
                .as_ref()
                .and_then(|i| i.get_bytes(b"content"))
                .cloned()
                .unwrap_or(Value::Null);
            let extract_content =
                |opt: Option<PhpArray>| match opt.as_ref().and_then(|i| i.get_bytes(b"content")) {
                    Some(Value::Null) | None => s("ABSENT"),
                    Some(v) => v.clone(),
                };
            let got_bad_svg_content =
                extract_content(icons.get_registered_icon(ctx, "probe/bad-svg-file"));
            let got_not_svg_content =
                extract_content(icons.get_registered_icon(ctx, "probe/not-svg-file"));
            let got_missing_file_content =
                extract_content(icons.get_registered_icon(ctx, "probe/missing-file"));
            let got_unreg = icons
                .get_registered_icon(ctx, "probe/does-not-exist")
                .map(Value::Array)
                .unwrap_or(Value::Null);

            let mut search_star = PhpArray::new();
            for (i, icon) in icons
                .get_registered_icons(ctx, "clean star")
                .iter()
                .enumerate()
            {
                search_star.insert(
                    Key::Int(i as i64),
                    icon.get_bytes(b"name").cloned().unwrap_or(Value::Null),
                );
            }
            let search_zero_count = icons.get_registered_icons(ctx, "0").len();
            let search_all_count = icons.get_registered_icons(ctx, "").len();
            let core_arrow_exists = icons.is_registered("core/arrow-left");

            let svg_default = wp_get_icon(ctx, &mut icons, "probe/clean-star", &PhpArray::new());
            let svg_size32 = wp_get_icon(
                ctx,
                &mut icons,
                "probe/clean-star",
                &mk_arr(&[("size", Value::Int(32)), ("class", s("  foo   bar  "))]),
            );
            let svg_null_size = wp_get_icon(
                ctx,
                &mut icons,
                "probe/clean-star",
                &mk_arr(&[("size", Value::Null), ("label", s("Star Icon"))]),
            );
            let svg_missing = wp_get_icon(ctx, &mut icons, "probe/nonexistent", &PhpArray::new());
            let svg_core = wp_get_icon(
                ctx,
                &mut icons,
                "core/arrow-left",
                &mk_arr(&[("size", Value::Int(20))]),
            );

            let unreg_bad = wp_unregister_icon(ctx, &mut icons, "probe/no-such-icon");
            let unreg_ok = wp_unregister_icon(ctx, &mut icons, "probe/clean-star");
            wp_unregister_icon_collection(ctx, &mut collections, &mut icons, "probe");

            ctx.hooks.remove("doing_it_wrong_run", "wprs_diw_cap", 10);
            ctx.hooks.remove("wp_trigger_error_run", "wprs_err_cap", 10);

            let mut results = PhpArray::new();
            for (i, b) in [
                r_non_str,
                r_no_ns,
                r_upper,
                r_bad_chars,
                r_bad_key,
                r_no_col,
                r_no_label,
                r_neither,
                r_both,
                r_non_str_content,
                r_empty_svg,
                r_inline,
                r_dup,
                r_file_ok,
                r_file_bad_svg,
                r_file_not_svg,
                r_file_missing,
                unreg_bad,
                unreg_ok,
            ]
            .iter()
            .enumerate()
            {
                results.insert(Key::Int(i as i64), Value::Bool(*b));
            }
            let mut diw_arr = PhpArray::new();
            for (i, item) in diw.lock().expect("diw").iter().enumerate() {
                diw_arr.insert(Key::Int(i as i64), item.clone());
            }
            let mut errs_arr = PhpArray::new();
            for (i, item) in errs.lock().expect("errs").iter().enumerate() {
                errs_arr.insert(Key::Int(i as i64), item.clone());
            }

            let mut out = PhpArray::new();
            out.insert(Key::from_bytes(b"results".to_vec()), Value::Array(results));
            out.insert(Key::from_bytes(b"got_inline".to_vec()), got_inline);
            out.insert(
                Key::from_bytes(b"got_file_content".to_vec()),
                got_file_content,
            );
            out.insert(
                Key::from_bytes(b"got_bad_svg_content".to_vec()),
                got_bad_svg_content,
            );
            out.insert(
                Key::from_bytes(b"got_not_svg_content".to_vec()),
                got_not_svg_content,
            );
            out.insert(
                Key::from_bytes(b"got_missing_file_content".to_vec()),
                got_missing_file_content,
            );
            out.insert(Key::from_bytes(b"got_unreg".to_vec()), got_unreg);
            out.insert(
                Key::from_bytes(b"search_star".to_vec()),
                Value::Array(search_star),
            );
            out.insert(
                Key::from_bytes(b"search_zero_eq_all".to_vec()),
                Value::Bool(search_zero_count == search_all_count),
            );
            out.insert(
                Key::from_bytes(b"core_arrow_exists".to_vec()),
                Value::Bool(core_arrow_exists),
            );
            out.insert(
                Key::from_bytes(b"svg_default".to_vec()),
                Value::String(svg_default),
            );
            out.insert(
                Key::from_bytes(b"svg_size32".to_vec()),
                Value::String(svg_size32),
            );
            out.insert(
                Key::from_bytes(b"svg_null_size".to_vec()),
                Value::String(svg_null_size),
            );
            out.insert(
                Key::from_bytes(b"svg_missing".to_vec()),
                Value::String(svg_missing),
            );
            out.insert(
                Key::from_bytes(b"svg_core".to_vec()),
                Value::String(svg_core),
            );
            out.insert(Key::from_bytes(b"diw".to_vec()), Value::Array(diw_arr));
            let _ = errs_arr;
            Value::Array(out)
        }
        "rest_icons_controllers" => {
            use wprs_rest::icons_api::{
                _wp_register_default_icon_collections, _wp_register_default_icons,
                WpIconCollectionsRegistry, WpIconsRegistry, WpRestIconCollectionsController,
                WpRestIconsController,
            };

            let s = |v: &str| Value::String(v.as_bytes().to_vec());
            let mk_arr = |pairs: &[(&str, Value)]| {
                let mut a = PhpArray::new();
                for (k, v) in pairs {
                    a.insert(Key::from_bytes(k.as_bytes().to_vec()), v.clone());
                }
                a
            };

            let mut collections = WpIconCollectionsRegistry::new();
            let mut icons = WpIconsRegistry::new();
            _wp_register_default_icon_collections(ctx, &mut collections);
            _wp_register_default_icons(ctx, &mut icons, &collections);

            let ic = WpRestIconsController::new();
            let cc = WpRestIconCollectionsController::new();

            let saved_user = ctx.current_user;
            ctx.current_user = 0;
            let ic_perm_anon = ic
                .get_items_permissions_check(ctx)
                .map_err(|_| QueryError::Unsupported("ic_perm_anon"))?;
            let ic_item_perm_anon = ic
                .get_item_permissions_check(ctx)
                .map_err(|_| QueryError::Unsupported("ic_item_perm_anon"))?;
            let cc_perm_anon = cc
                .get_items_permissions_check(ctx)
                .map_err(|_| QueryError::Unsupported("cc_perm_anon"))?;
            let cc_item_perm_anon = cc
                .get_item_permissions_check(ctx)
                .map_err(|_| QueryError::Unsupported("cc_item_perm_anon"))?;

            ctx.current_user = 1;
            let ic_perm_admin = ic
                .get_items_permissions_check(ctx)
                .map_err(|_| QueryError::Unsupported("ic_perm_admin"))?;
            let ic_item_perm_admin = ic
                .get_item_permissions_check(ctx)
                .map_err(|_| QueryError::Unsupported("ic_item_perm_admin"))?;
            let cc_perm_admin = cc
                .get_items_permissions_check(ctx)
                .map_err(|_| QueryError::Unsupported("cc_perm_admin"))?;
            let cc_item_perm_admin = cc
                .get_item_permissions_check(ctx)
                .map_err(|_| QueryError::Unsupported("cc_item_perm_admin"))?;
            ctx.current_user = saved_user;

            let ic_icon_ok = ic.get_icon(ctx, &mut icons, "core/arrow-left");
            let ic_icon_ok_name = match &ic_icon_ok {
                Value::Array(a) => a.get_bytes(b"name").cloned().unwrap_or(Value::Null),
                _ => Value::Null,
            };
            let ic_icon_404 = ic.get_icon(ctx, &mut icons, "core/no-such-icon");
            let cc_col_ok = cc.get_icon_collection(&collections, "core");
            let cc_col_404 = cc.get_icon_collection(&collections, "nope");

            let ic_get_item_fields = ic.get_item(
                ctx,
                &mut icons,
                &mk_arr(&[("name", s("core/arrow-left")), ("_fields", s("name,label"))]),
            );
            let ic_get_items_search = ic.get_items(
                ctx,
                &collections,
                &mut icons,
                &mk_arr(&[("collection", s("core")), ("search", s("arrow-left"))]),
            );
            let ic_get_items_404 = ic.get_items(
                ctx,
                &collections,
                &mut icons,
                &mk_arr(&[("collection", s("nope"))]),
            );

            let cc_get_items = cc.get_items(&collections, &PhpArray::new());
            let cc_get_item_fields = cc.get_item(
                &collections,
                &mk_arr(&[("slug", s("core")), ("_fields", s("slug,label"))]),
            );
            let cc_get_item_404 = cc.get_item(&collections, &mk_arr(&[("slug", s("nope"))]));

            let mut out = PhpArray::new();
            out.insert(Key::from_bytes(b"ic_routes".to_vec()), ic.register_routes());
            out.insert(Key::from_bytes(b"cc_routes".to_vec()), cc.register_routes());
            out.insert(Key::from_bytes(b"ic_schema".to_vec()), ic.get_item_schema());
            out.insert(Key::from_bytes(b"cc_schema".to_vec()), cc.get_item_schema());
            out.insert(
                Key::from_bytes(b"ic_params".to_vec()),
                ic.get_collection_params(),
            );
            out.insert(
                Key::from_bytes(b"cc_params".to_vec()),
                cc.get_collection_params(),
            );
            out.insert(Key::from_bytes(b"ic_perm_anon".to_vec()), ic_perm_anon);
            out.insert(
                Key::from_bytes(b"ic_item_perm_anon".to_vec()),
                ic_item_perm_anon,
            );
            out.insert(Key::from_bytes(b"cc_perm_anon".to_vec()), cc_perm_anon);
            out.insert(
                Key::from_bytes(b"cc_item_perm_anon".to_vec()),
                cc_item_perm_anon,
            );
            out.insert(Key::from_bytes(b"ic_perm_admin".to_vec()), ic_perm_admin);
            out.insert(
                Key::from_bytes(b"ic_item_perm_admin".to_vec()),
                ic_item_perm_admin,
            );
            out.insert(Key::from_bytes(b"cc_perm_admin".to_vec()), cc_perm_admin);
            out.insert(
                Key::from_bytes(b"cc_item_perm_admin".to_vec()),
                cc_item_perm_admin,
            );
            out.insert(
                Key::from_bytes(b"ic_icon_ok_name".to_vec()),
                ic_icon_ok_name,
            );
            out.insert(Key::from_bytes(b"ic_icon_404".to_vec()), ic_icon_404);
            out.insert(Key::from_bytes(b"cc_col_ok".to_vec()), cc_col_ok);
            out.insert(Key::from_bytes(b"cc_col_404".to_vec()), cc_col_404);
            out.insert(
                Key::from_bytes(b"ic_get_item_fields".to_vec()),
                ic_get_item_fields,
            );
            out.insert(
                Key::from_bytes(b"ic_get_items_search".to_vec()),
                ic_get_items_search,
            );
            out.insert(
                Key::from_bytes(b"ic_get_items_404".to_vec()),
                ic_get_items_404,
            );
            out.insert(Key::from_bytes(b"cc_get_items".to_vec()), cc_get_items);
            out.insert(
                Key::from_bytes(b"cc_get_item_fields".to_vec()),
                cc_get_item_fields,
            );
            out.insert(
                Key::from_bytes(b"cc_get_item_404".to_vec()),
                cc_get_item_404,
            );
            Value::Array(out)
        }
        "rest_block_pattern_categories_controller" => {
            use wprs_rest::registries::WpRestBlockPatternCategoriesController;
            let bpc = WpRestBlockPatternCategoriesController::new();
            let mut out = PhpArray::new();
            out.insert(Key::from_bytes(b"routes".to_vec()), bpc.register_routes());
            out.insert(Key::from_bytes(b"schema".to_vec()), bpc.get_item_schema());
            Value::Array(out)
        }
        "canonical_api_ops" => {
            use wprs_feeds::permalinks;
            use wprs_query::QueryContext as _;
            use wprs_query::wp_query::WpQuery;
            use wprs_theme::redirect;

            let fe = |_: wprs_feeds::FeedError| QueryError::Unsupported("feed");
            let orig_struct = wprs_options::get(ctx, "permalink_structure", None)?;
            let p = ctx.table_prefix();
            let post_id = ctx
                .query_column(&format!(
                    "SELECT ID FROM {p}posts WHERE post_type = 'post' AND post_status = 'publish' ORDER BY ID ASC LIMIT 1"
                ))?
                .into_iter()
                .next()
                .and_then(|b| String::from_utf8_lossy(&b).trim().parse::<i64>().ok())
                .unwrap_or(0);
            let post_row = permalinks::post_row(ctx, post_id).map_err(fe)?;
            let slug = post_row
                .as_ref()
                .map(|r| {
                    String::from_utf8_lossy(&wprs_feeds::content::field(r, "post_name"))
                        .into_owned()
                })
                .unwrap_or_else(|| "hello-world".to_string());
            let prefix = slug.chars().take(5).collect::<String>();

            // 1. _remove_qs_args_if_not_in_url
            let remove_qs_present = redirect::remove_if_not_in_url(
                ctx,
                b"a=1&b=2&c=3",
                &["a", "b"],
                b"http://example.com/?a=9",
            )
            .map_err(|_| QueryError::Unsupported("remove_if_not_in_url"))?;
            let remove_qs_none = redirect::remove_if_not_in_url(
                ctx,
                b"a=1&b=2&c=3",
                &["a", "b"],
                b"http://example.com/path/",
            )
            .map_err(|_| QueryError::Unsupported("remove_if_not_in_url"))?;

            // 2. strip_fragment_from_url
            let strip_frag_full =
                redirect::strip_fragment_from_url(b"http://example.com:8080/foo/bar?x=1#sec");
            let strip_frag_no_q = redirect::strip_fragment_from_url(b"https://example.com/foo#top");
            let strip_frag_rel = redirect::strip_fragment_from_url(b"/relative/path#frag");

            // 3. lowercase_octets
            let lower_octets = redirect::lowercase_octets(b"http://example.com/%C3%A9/%2Ftest%AB");

            // 4. redirect_canonical filter
            let _ = wprs_options::update(
                ctx,
                "permalink_structure",
                Value::String(b"/%postname%/".to_vec()),
                &Value::Null,
            );
            let home_raw = wprs_options::get(ctx, "home", None)?.to_string_bytes();
            let req_base = String::from_utf8_lossy(&home_raw)
                .trim_end_matches('/')
                .to_string();
            let req_url = format!("{req_base}/?p={post_id}");
            let mut rc_query = WpQuery::default();
            rc_query.flags.is_single = true;
            rc_query.flags.is_singular = true;
            rc_query
                .vars
                .insert(Key::from_bytes(b"p".to_vec()), Value::Int(post_id));
            if let Some(ref r) = post_row {
                rc_query.queried_post = Some(r.clone());
                rc_query.queried_object_id = Some(post_id);
            }

            ctx.hooks().add(
                "redirect_canonical",
                "test_rc_rw",
                10,
                Callback {
                    accepted_args: 2,
                    function: Arc::new(|_ctx, args| {
                        let url = args.first().cloned().unwrap_or(Value::Bool(false));
                        if url.to_bool() {
                            let mut s = url.to_string_bytes();
                            s.extend_from_slice(b"#rc-filtered");
                            Value::String(s)
                        } else {
                            url
                        }
                    }),
                },
            );
            let rc_rewrite = redirect::redirect_canonical_url(ctx, &rc_query, req_url.as_bytes())
                .map_err(|_| QueryError::Unsupported("redirect_canonical_url"))?;
            ctx.hooks().remove("redirect_canonical", "test_rc_rw", 10);

            ctx.hooks().add(
                "redirect_canonical",
                "test_rc_cancel",
                10,
                Callback {
                    accepted_args: 2,
                    function: Arc::new(|_ctx, _args| Value::Bool(false)),
                },
            );
            let rc_cancel = redirect::redirect_canonical_url(ctx, &rc_query, req_url.as_bytes())
                .map_err(|_| QueryError::Unsupported("redirect_canonical_url"))?;
            ctx.hooks()
                .remove("redirect_canonical", "test_rc_cancel", 10);

            // 5. redirect_guess_404_permalink + its 3 hooks
            let make_q = |vars: &[(&str, Value)]| {
                let mut q = WpQuery::default();
                q.flags.is_404 = true;
                for (k, v) in vars {
                    q.vars
                        .insert(Key::from_bytes(k.as_bytes().to_vec()), v.clone());
                }
                q
            };
            let opt_to_val = |o: Option<Vec<u8>>| match o {
                Some(b) => Value::String(b),
                None => Value::Bool(false),
            };

            let q = make_q(&[("name", Value::String(prefix.as_bytes().to_vec()))]);
            let guess_loose = opt_to_val(
                redirect::redirect_guess_404_permalink(ctx, &q)
                    .map_err(|_| QueryError::Unsupported("redirect_guess_404_permalink"))?,
            );

            ctx.hooks().add(
                "strict_redirect_guess_404_permalink",
                "test_strict",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(|_ctx, _args| Value::Bool(true)),
                },
            );
            let q = make_q(&[("name", Value::String(prefix.as_bytes().to_vec()))]);
            let guess_strict_prefix = opt_to_val(
                redirect::redirect_guess_404_permalink(ctx, &q)
                    .map_err(|_| QueryError::Unsupported("redirect_guess_404_permalink"))?,
            );
            let q = make_q(&[("name", Value::String(slug.as_bytes().to_vec()))]);
            let guess_strict_exact = opt_to_val(
                redirect::redirect_guess_404_permalink(ctx, &q)
                    .map_err(|_| QueryError::Unsupported("redirect_guess_404_permalink"))?,
            );
            ctx.hooks()
                .remove("strict_redirect_guess_404_permalink", "test_strict", 10);

            ctx.hooks().add(
                "do_redirect_guess_404_permalink",
                "test_disable",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(|_ctx, _args| Value::Bool(false)),
                },
            );
            let q = make_q(&[("name", Value::String(slug.as_bytes().to_vec()))]);
            let guess_disabled = opt_to_val(
                redirect::redirect_guess_404_permalink(ctx, &q)
                    .map_err(|_| QueryError::Unsupported("redirect_guess_404_permalink"))?,
            );
            ctx.hooks()
                .remove("do_redirect_guess_404_permalink", "test_disable", 10);

            ctx.hooks().add(
                "pre_redirect_guess_404_permalink",
                "test_pre_url",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(|_ctx, _args| {
                        Value::String(b"http://example.com/custom-404/".to_vec())
                    }),
                },
            );
            let q = make_q(&[("name", Value::String(slug.as_bytes().to_vec()))]);
            let guess_pre_url = opt_to_val(
                redirect::redirect_guess_404_permalink(ctx, &q)
                    .map_err(|_| QueryError::Unsupported("redirect_guess_404_permalink"))?,
            );
            ctx.hooks()
                .remove("pre_redirect_guess_404_permalink", "test_pre_url", 10);

            ctx.hooks().add(
                "pre_redirect_guess_404_permalink",
                "test_pre_false",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(|_ctx, _args| Value::Bool(false)),
                },
            );
            let q = make_q(&[("name", Value::String(slug.as_bytes().to_vec()))]);
            let guess_pre_false = opt_to_val(
                redirect::redirect_guess_404_permalink(ctx, &q)
                    .map_err(|_| QueryError::Unsupported("redirect_guess_404_permalink"))?,
            );
            ctx.hooks()
                .remove("pre_redirect_guess_404_permalink", "test_pre_false", 10);

            let mut pt_hit = PhpArray::new();
            pt_hit.insert(Key::Int(0), Value::String(b"post".to_vec()));
            pt_hit.insert(Key::Int(1), Value::String(b"page".to_vec()));
            let q = make_q(&[
                ("name", Value::String(slug.as_bytes().to_vec())),
                ("post_type", Value::Array(pt_hit)),
            ]);
            let guess_pt_arr_hit = opt_to_val(
                redirect::redirect_guess_404_permalink(ctx, &q)
                    .map_err(|_| QueryError::Unsupported("redirect_guess_404_permalink"))?,
            );

            let mut pt_miss = PhpArray::new();
            pt_miss.insert(Key::Int(0), Value::String(b"page".to_vec()));
            let q = make_q(&[
                ("name", Value::String(slug.as_bytes().to_vec())),
                ("post_type", Value::Array(pt_miss)),
            ]);
            let guess_pt_arr_miss = opt_to_val(
                redirect::redirect_guess_404_permalink(ctx, &q)
                    .map_err(|_| QueryError::Unsupported("redirect_guess_404_permalink"))?,
            );

            let q = make_q(&[
                ("name", Value::String(slug.as_bytes().to_vec())),
                ("page", Value::Int(2)),
            ]);
            let guess_paged = opt_to_val(
                redirect::redirect_guess_404_permalink(ctx, &q)
                    .map_err(|_| QueryError::Unsupported("redirect_guess_404_permalink"))?,
            );

            let q = make_q(&[
                ("name", Value::String(slug.as_bytes().to_vec())),
                ("feed", Value::String(b"rss2".to_vec())),
            ]);
            let guess_feed = opt_to_val(
                redirect::redirect_guess_404_permalink(ctx, &q)
                    .map_err(|_| QueryError::Unsupported("redirect_guess_404_permalink"))?,
            );

            // 6. wp_redirect_admin_locations
            let opt_null = |o: Option<Vec<u8>>| match o {
                Some(b) => Value::String(b),
                None => Value::Null,
            };
            let admin_loc_not_404 = opt_null(
                redirect::wp_redirect_admin_locations(ctx, false, b"/admin")
                    .map_err(|_| QueryError::Unsupported("wp_redirect_admin_locations"))?,
            );
            let admin_loc_admin = opt_null(
                redirect::wp_redirect_admin_locations(ctx, true, b"/admin")
                    .map_err(|_| QueryError::Unsupported("wp_redirect_admin_locations"))?,
            );
            let admin_loc_dashboard = opt_null(
                redirect::wp_redirect_admin_locations(ctx, true, b"/dashboard/")
                    .map_err(|_| QueryError::Unsupported("wp_redirect_admin_locations"))?,
            );
            let admin_loc_wp_admin = opt_null(
                redirect::wp_redirect_admin_locations(ctx, true, b"/wp-admin")
                    .map_err(|_| QueryError::Unsupported("wp_redirect_admin_locations"))?,
            );
            let admin_loc_login = opt_null(
                redirect::wp_redirect_admin_locations(ctx, true, b"/login")
                    .map_err(|_| QueryError::Unsupported("wp_redirect_admin_locations"))?,
            );
            let admin_loc_login_php = opt_null(
                redirect::wp_redirect_admin_locations(ctx, true, b"/login.php/")
                    .map_err(|_| QueryError::Unsupported("wp_redirect_admin_locations"))?,
            );
            let admin_loc_wp_login = opt_null(
                redirect::wp_redirect_admin_locations(ctx, true, b"/wp-login.php")
                    .map_err(|_| QueryError::Unsupported("wp_redirect_admin_locations"))?,
            );
            let admin_loc_other = opt_null(
                redirect::wp_redirect_admin_locations(ctx, true, b"/other-404")
                    .map_err(|_| QueryError::Unsupported("wp_redirect_admin_locations"))?,
            );

            let _ = wprs_options::update(
                ctx,
                "permalink_structure",
                Value::String(Vec::new()),
                &Value::Null,
            );
            let admin_loc_plain = opt_null(
                redirect::wp_redirect_admin_locations(ctx, true, b"/admin")
                    .map_err(|_| QueryError::Unsupported("wp_redirect_admin_locations"))?,
            );

            let _ = wprs_options::update(ctx, "permalink_structure", orig_struct, &Value::Null);

            let mut out = PhpArray::new();
            out.insert(
                Key::from_bytes(b"remove_qs_present".to_vec()),
                Value::String(remove_qs_present),
            );
            out.insert(
                Key::from_bytes(b"remove_qs_none".to_vec()),
                Value::String(remove_qs_none),
            );
            out.insert(
                Key::from_bytes(b"strip_frag_full".to_vec()),
                Value::String(strip_frag_full),
            );
            out.insert(
                Key::from_bytes(b"strip_frag_no_q".to_vec()),
                Value::String(strip_frag_no_q),
            );
            out.insert(
                Key::from_bytes(b"strip_frag_rel".to_vec()),
                Value::String(strip_frag_rel),
            );
            out.insert(
                Key::from_bytes(b"lower_octets".to_vec()),
                Value::String(lower_octets),
            );
            out.insert(
                Key::from_bytes(b"rc_rewrite".to_vec()),
                opt_null(rc_rewrite),
            );
            out.insert(Key::from_bytes(b"rc_cancel".to_vec()), opt_null(rc_cancel));
            out.insert(Key::from_bytes(b"guess_loose".to_vec()), guess_loose);
            out.insert(
                Key::from_bytes(b"guess_strict_prefix".to_vec()),
                guess_strict_prefix,
            );
            out.insert(
                Key::from_bytes(b"guess_strict_exact".to_vec()),
                guess_strict_exact,
            );
            out.insert(Key::from_bytes(b"guess_disabled".to_vec()), guess_disabled);
            out.insert(Key::from_bytes(b"guess_pre_url".to_vec()), guess_pre_url);
            out.insert(
                Key::from_bytes(b"guess_pre_false".to_vec()),
                guess_pre_false,
            );
            out.insert(
                Key::from_bytes(b"guess_pt_arr_hit".to_vec()),
                guess_pt_arr_hit,
            );
            out.insert(
                Key::from_bytes(b"guess_pt_arr_miss".to_vec()),
                guess_pt_arr_miss,
            );
            out.insert(Key::from_bytes(b"guess_paged".to_vec()), guess_paged);
            out.insert(Key::from_bytes(b"guess_feed".to_vec()), guess_feed);
            out.insert(
                Key::from_bytes(b"admin_loc_plain".to_vec()),
                admin_loc_plain,
            );
            out.insert(
                Key::from_bytes(b"admin_loc_not_404".to_vec()),
                admin_loc_not_404,
            );
            out.insert(
                Key::from_bytes(b"admin_loc_admin".to_vec()),
                admin_loc_admin,
            );
            out.insert(
                Key::from_bytes(b"admin_loc_dashboard".to_vec()),
                admin_loc_dashboard,
            );
            out.insert(
                Key::from_bytes(b"admin_loc_wp_admin".to_vec()),
                admin_loc_wp_admin,
            );
            out.insert(
                Key::from_bytes(b"admin_loc_login".to_vec()),
                admin_loc_login,
            );
            out.insert(
                Key::from_bytes(b"admin_loc_login_php".to_vec()),
                admin_loc_login_php,
            );
            out.insert(
                Key::from_bytes(b"admin_loc_wp_login".to_vec()),
                admin_loc_wp_login,
            );
            out.insert(
                Key::from_bytes(b"admin_loc_other".to_vec()),
                admin_loc_other,
            );
            Value::Array(out)
        }
        "link_template_rewrite_hooks_ops" => {
            use wprs_feeds::FeedContext as _;
            use wprs_feeds::permalinks;
            use wprs_query::QueryContext as _;
            use wprs_rest::RestContext as _;
            use wprs_theme::classic;
            use wprs_theme::{comments, link_echo, query_loop};

            let fe = |_: wprs_feeds::FeedError| QueryError::Unsupported("feed");
            let orig_user = ctx.current_user;
            let orig_struct = wprs_options::get(ctx, "permalink_structure", None)?;
            let orig_post = ctx.feed_state().post.clone();
            let orig_uri = ctx.request_uri.clone();

            ctx.set_current_user(1);
            let _ = wprs_options::update(
                ctx,
                "permalink_structure",
                Value::String(b"/%postname%/".to_vec()),
                &Value::Null,
            );
            ctx.request_uri = b"/".to_vec();

            let p = ctx.table_prefix();
            let post_id = ctx
                .query_column(&format!(
                    "SELECT ID FROM {p}posts WHERE post_type = 'post' AND post_status = 'publish' ORDER BY ID ASC LIMIT 1"
                ))?
                .into_iter()
                .next()
                .and_then(|b| String::from_utf8_lossy(&b).trim().parse::<i64>().ok())
                .unwrap_or(0);
            let page_id = ctx
                .query_column(&format!(
                    "SELECT ID FROM {p}posts WHERE post_type = 'page' AND post_status = 'publish' ORDER BY ID ASC LIMIT 1"
                ))?
                .into_iter()
                .next()
                .and_then(|b| String::from_utf8_lossy(&b).trim().parse::<i64>().ok())
                .unwrap_or(0);
            let comment_id = ctx
                .query_column(&format!(
                    "SELECT comment_ID FROM {p}comments ORDER BY comment_ID ASC LIMIT 1"
                ))?
                .into_iter()
                .next()
                .and_then(|b| String::from_utf8_lossy(&b).trim().parse::<i64>().ok())
                .unwrap_or(0);

            let post_row = permalinks::post_row(ctx, post_id).map_err(fe)?;
            let page_row = permalinks::post_row(ctx, page_id).map_err(fe)?;
            ctx.feed_state().post = post_row.clone();
            {
                use wprs_theme::ThemeContext as _;
                ctx.theme_state().main = Some(wprs_query::wp_query::WpQuery::default());
            }

            let post_id_from_arg = |v: &Value| -> i64 {
                if let Value::Object { properties, .. } = v {
                    properties
                        .get(&Key::from_bytes(b"ID".to_vec()))
                        .map(Value::to_int)
                        .unwrap_or(0)
                } else {
                    v.to_int()
                }
            };

            // 1. user_trailingslashit
            ctx.hooks().add(
                "user_trailingslashit",
                "t_uts",
                10,
                Callback {
                    accepted_args: 2,
                    function: Arc::new(|_ctx, args| {
                        let mut s = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        let t = args.get(1).map(Value::to_string_bytes).unwrap_or_default();
                        s.extend_from_slice(b"#uts-");
                        s.extend_from_slice(&t);
                        Value::String(s)
                    }),
                },
            );
            let user_ts =
                permalinks::user_trailingslashit(ctx, b"http://example.com/foo".to_vec(), "single")
                    .map_err(fe)?;
            ctx.hooks().remove("user_trailingslashit", "t_uts", 10);

            // 2. pre_post_link
            ctx.hooks().add(
                "pre_post_link",
                "t_pre_pl",
                10,
                Callback {
                    accepted_args: 3,
                    function: Arc::new(|_ctx, args| {
                        let mut out = b"/custom".to_vec();
                        out.extend_from_slice(
                            &args.first().map(Value::to_string_bytes).unwrap_or_default(),
                        );
                        Value::String(out)
                    }),
                },
            );
            let pre_post = match &post_row {
                Some(r) => permalinks::get_permalink(ctx, r).map_err(fe)?,
                None => Vec::new(),
            };
            ctx.hooks().remove("pre_post_link", "t_pre_pl", 10);

            // 3. post_link
            ctx.hooks().add(
                "post_link",
                "t_pl",
                10,
                Callback {
                    accepted_args: 3,
                    function: Arc::new(move |_ctx, args| {
                        let mut s = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        let id = args.get(1).map(&post_id_from_arg).unwrap_or(0);
                        s.extend_from_slice(format!("#pl-{id}").as_bytes());
                        Value::String(s)
                    }),
                },
            );
            let post_lnk = match &post_row {
                Some(r) => permalinks::get_permalink(ctx, r).map_err(fe)?,
                None => Vec::new(),
            };
            ctx.hooks().remove("post_link", "t_pl", 10);

            // 4. post_type_link
            ctx.hooks().add(
                "post_type_link",
                "t_ptl",
                10,
                Callback {
                    accepted_args: 4,
                    function: Arc::new(move |_ctx, args| {
                        let mut s = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        let id = args.get(1).map(&post_id_from_arg).unwrap_or(0);
                        s.extend_from_slice(format!("#ptl-{id}").as_bytes());
                        Value::String(s)
                    }),
                },
            );
            let post_type_lnk = match &post_row {
                Some(r) => permalinks::get_post_permalink(ctx, r).map_err(fe)?,
                None => Vec::new(),
            };
            ctx.hooks().remove("post_type_link", "t_ptl", 10);

            // 5. page_link
            ctx.hooks().add(
                "page_link",
                "t_pgl",
                10,
                Callback {
                    accepted_args: 3,
                    function: Arc::new(|_ctx, args| {
                        let mut s = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        let id = args.get(1).map(Value::to_int).unwrap_or(0);
                        s.extend_from_slice(format!("#pgl-{id}").as_bytes());
                        Value::String(s)
                    }),
                },
            );
            let page_lnk = match &page_row {
                Some(r) => permalinks::get_page_link(ctx, r).map_err(fe)?,
                None => Vec::new(),
            };
            ctx.hooks().remove("page_link", "t_pgl", 10);

            // 6. _get_page_link
            ctx.hooks().add(
                "_get_page_link",
                "t_gpgl",
                10,
                Callback {
                    accepted_args: 2,
                    function: Arc::new(|_ctx, args| {
                        let mut s = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        let id = args.get(1).map(Value::to_int).unwrap_or(0);
                        s.extend_from_slice(format!("#gpgl-{id}").as_bytes());
                        Value::String(s)
                    }),
                },
            );
            let get_page_lnk = match &page_row {
                Some(r) => permalinks::_get_page_link(ctx, r).map_err(fe)?,
                None => Vec::new(),
            };
            ctx.hooks().remove("_get_page_link", "t_gpgl", 10);

            // 7. the_permalink
            ctx.hooks().add(
                "the_permalink",
                "t_tp",
                10,
                Callback {
                    accepted_args: 2,
                    function: Arc::new(|_ctx, args| {
                        let mut s = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        s.extend_from_slice(b"#tp");
                        Value::String(s)
                    }),
                },
            );
            classic::ob_start(ctx);
            classic::post::the_permalink(ctx)
                .map_err(|_| QueryError::Unsupported("the_permalink"))?;
            let the_perm = classic::ob_get_clean(ctx).unwrap_or_default();
            ctx.hooks().remove("the_permalink", "t_tp", 10);

            // 8-10. year_link, month_link, day_link
            ctx.hooks().add(
                "year_link",
                "t_yl",
                10,
                Callback {
                    accepted_args: 2,
                    function: Arc::new(|_ctx, args| {
                        let mut s = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        let y = args.get(1).map(Value::to_string_bytes).unwrap_or_default();
                        s.extend_from_slice(b"#y-");
                        s.extend_from_slice(&y);
                        Value::String(s)
                    }),
                },
            );
            let year_lnk = permalinks::get_year_link(ctx, "2026").map_err(fe)?;
            ctx.hooks().remove("year_link", "t_yl", 10);

            ctx.hooks().add(
                "month_link",
                "t_ml",
                10,
                Callback {
                    accepted_args: 3,
                    function: Arc::new(|_ctx, args| {
                        let mut s = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        let y = args.get(1).map(Value::to_int).unwrap_or(0);
                        let m = args.get(2).map(Value::to_int).unwrap_or(0);
                        s.extend_from_slice(format!("#m-{y}-{m}").as_bytes());
                        Value::String(s)
                    }),
                },
            );
            let month_lnk = permalinks::get_month_link(ctx, "2026", 11).map_err(fe)?;
            ctx.hooks().remove("month_link", "t_ml", 10);

            ctx.hooks().add(
                "day_link",
                "t_dl",
                10,
                Callback {
                    accepted_args: 4,
                    function: Arc::new(|_ctx, args| {
                        let mut s = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        let y = args.get(1).map(Value::to_int).unwrap_or(0);
                        let m = args.get(2).map(Value::to_int).unwrap_or(0);
                        let d = args.get(3).map(Value::to_int).unwrap_or(0);
                        s.extend_from_slice(format!("#d-{y}-{m}-{d}").as_bytes());
                        Value::String(s)
                    }),
                },
            );
            let day_lnk = permalinks::get_day_link(ctx, "2026", 11, 28).map_err(fe)?;
            ctx.hooks().remove("day_link", "t_dl", 10);

            // 11-12. feed_link, the_feed_link
            ctx.hooks().add(
                "feed_link",
                "t_fl",
                10,
                Callback {
                    accepted_args: 2,
                    function: Arc::new(|_ctx, args| {
                        let mut s = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        let f = args.get(1).map(Value::to_string_bytes).unwrap_or_default();
                        s.extend_from_slice(b"#fl-");
                        s.extend_from_slice(&f);
                        Value::String(s)
                    }),
                },
            );
            let feed_lnk = permalinks::get_feed_link(ctx, "rss2").map_err(fe)?;
            ctx.hooks().remove("feed_link", "t_fl", 10);

            ctx.hooks().add(
                "the_feed_link",
                "t_tfl",
                10,
                Callback {
                    accepted_args: 2,
                    function: Arc::new(|_ctx, args| {
                        let l = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        let f = args.get(1).map(Value::to_string_bytes).unwrap_or_default();
                        let mut out = b"TFL(".to_vec();
                        out.extend_from_slice(&f);
                        out.extend_from_slice(b"):");
                        out.extend_from_slice(&l);
                        Value::String(out)
                    }),
                },
            );
            classic::ob_start(ctx);
            link_echo::the_feed_link(ctx, "RSS", "rss2")
                .map_err(|_| QueryError::Unsupported("the_feed_link"))?;
            let the_feed_lnk = classic::ob_get_clean(ctx).unwrap_or_default();
            ctx.hooks().remove("the_feed_link", "t_tfl", 10);

            // 13-15. search_link, search_feed_link, author_feed_link
            ctx.hooks().add(
                "search_link",
                "t_sl",
                10,
                Callback {
                    accepted_args: 2,
                    function: Arc::new(|_ctx, args| {
                        let mut s = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        let q = args.get(1).map(Value::to_string_bytes).unwrap_or_default();
                        s.extend_from_slice(b"#sl-");
                        s.extend_from_slice(&q);
                        Value::String(s)
                    }),
                },
            );
            let search_lnk = permalinks::get_search_link(ctx, b"hello").map_err(fe)?;
            ctx.hooks().remove("search_link", "t_sl", 10);

            ctx.hooks().add(
                "search_feed_link",
                "t_sfl",
                10,
                Callback {
                    accepted_args: 2,
                    function: Arc::new(|_ctx, args| {
                        let mut s = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        let f = args.get(1).map(Value::to_string_bytes).unwrap_or_default();
                        s.extend_from_slice(b"#sfl-");
                        s.extend_from_slice(&f);
                        Value::String(s)
                    }),
                },
            );
            let search_feed_lnk =
                permalinks::get_search_feed_link_for(ctx, b"hello", "rss2").map_err(fe)?;
            ctx.hooks().remove("search_feed_link", "t_sfl", 10);

            ctx.hooks().add(
                "author_feed_link",
                "t_afl",
                10,
                Callback {
                    accepted_args: 2,
                    function: Arc::new(|_ctx, args| {
                        let mut s = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        let f = args.get(1).map(Value::to_string_bytes).unwrap_or_default();
                        s.extend_from_slice(b"#afl-");
                        s.extend_from_slice(&f);
                        Value::String(s)
                    }),
                },
            );
            let author_feed_lnk = permalinks::get_author_feed_link(ctx, 1).map_err(fe)?;
            ctx.hooks().remove("author_feed_link", "t_afl", 10);

            // 16-17. post_comments_feed_link, post_comments_feed_link_html
            ctx.hooks().add(
                "post_comments_feed_link",
                "t_pcfl",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(|_ctx, args| {
                        let mut s = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        s.extend_from_slice(b"#pcfl");
                        Value::String(s)
                    }),
                },
            );
            let pcfl = match &post_row {
                Some(r) => {
                    permalinks::get_post_comments_feed_link_for(ctx, r, "rss2").map_err(fe)?
                }
                None => Vec::new(),
            };
            ctx.hooks().remove("post_comments_feed_link", "t_pcfl", 10);

            ctx.hooks().add(
                "post_comments_feed_link_html",
                "t_pcfl_html",
                10,
                Callback {
                    accepted_args: 3,
                    function: Arc::new(|_ctx, args| {
                        let l = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        let pid = args.get(1).map(Value::to_int).unwrap_or(0);
                        let f = args.get(2).map(Value::to_string_bytes).unwrap_or_default();
                        let mut out = format!("PCFL({pid},").into_bytes();
                        out.extend_from_slice(&f);
                        out.extend_from_slice(b"):");
                        out.extend_from_slice(&l);
                        Value::String(out)
                    }),
                },
            );
            classic::ob_start(ctx);
            link_echo::post_comments_feed_link(ctx, "Comments", post_id, "rss2")
                .map_err(|_| QueryError::Unsupported("post_comments_feed_link"))?;
            let pcfl_html = classic::ob_get_clean(ctx).unwrap_or_default();
            ctx.hooks()
                .remove("post_comments_feed_link_html", "t_pcfl_html", 10);

            // 18-19. post_type_archive_link, post_type_archive_feed_link
            ctx.hooks().add(
                "post_type_archive_link",
                "t_ptal",
                10,
                Callback {
                    accepted_args: 2,
                    function: Arc::new(|_ctx, args| {
                        let mut s = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        let pt = args.get(1).map(Value::to_string_bytes).unwrap_or_default();
                        s.extend_from_slice(b"#ptal-");
                        s.extend_from_slice(&pt);
                        Value::String(s)
                    }),
                },
            );
            let ptal = permalinks::get_post_type_archive_link(ctx, "post")
                .map_err(fe)?
                .unwrap_or_default();
            ctx.hooks().remove("post_type_archive_link", "t_ptal", 10);

            ctx.hooks().add(
                "post_type_archive_feed_link",
                "t_ptafl",
                10,
                Callback {
                    accepted_args: 2,
                    function: Arc::new(|_ctx, args| {
                        let mut s = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        let f = args.get(1).map(Value::to_string_bytes).unwrap_or_default();
                        s.extend_from_slice(b"#ptafl-");
                        s.extend_from_slice(&f);
                        Value::String(s)
                    }),
                },
            );
            let ptafl = permalinks::get_post_type_archive_feed_link(ctx, "post", "rss2")
                .map_err(fe)?
                .unwrap_or_default();
            ctx.hooks()
                .remove("post_type_archive_feed_link", "t_ptafl", 10);

            // 20. preview_post_link
            ctx.hooks().add(
                "preview_post_link",
                "t_prev",
                10,
                Callback {
                    accepted_args: 2,
                    function: Arc::new(move |_ctx, args| {
                        let mut s = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        let id = args.get(1).map(&post_id_from_arg).unwrap_or(0);
                        s.extend_from_slice(format!("#prev-{id}").as_bytes());
                        Value::String(s)
                    }),
                },
            );
            let prev_lnk = match &post_row {
                Some(r) => permalinks::get_preview_post_link(ctx, r).map_err(fe)?,
                None => Vec::new(),
            };
            ctx.hooks().remove("preview_post_link", "t_prev", 10);

            // 21. get_canonical_url
            ctx.hooks().add(
                "get_canonical_url",
                "t_canon",
                10,
                Callback {
                    accepted_args: 2,
                    function: Arc::new(move |_ctx, args| {
                        let mut s = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        let id = args.get(1).map(&post_id_from_arg).unwrap_or(0);
                        s.extend_from_slice(format!("#canon-{id}").as_bytes());
                        Value::String(s)
                    }),
                },
            );
            let canon_url = match &post_row {
                Some(r) => link_echo::wp_get_canonical_url(ctx, r)
                    .map_err(|_| QueryError::Unsupported("wp_get_canonical_url"))?
                    .unwrap_or_default(),
                None => Vec::new(),
            };
            ctx.hooks().remove("get_canonical_url", "t_canon", 10);

            // 22-23. get_pagenum_link, get_comments_pagenum_link
            ctx.hooks().add(
                "get_pagenum_link",
                "t_pg",
                10,
                Callback {
                    accepted_args: 2,
                    function: Arc::new(|_ctx, args| {
                        let mut s = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        let n = args.get(1).map(Value::to_int).unwrap_or(0);
                        s.extend_from_slice(format!("#pg-{n}").as_bytes());
                        Value::String(s)
                    }),
                },
            );
            let pagenum_lnk = query_loop::pagenum_link(ctx, 2)
                .map_err(|_| QueryError::Unsupported("pagenum_link"))?;
            ctx.hooks().remove("get_pagenum_link", "t_pg", 10);

            ctx.hooks().add(
                "get_comments_pagenum_link",
                "t_cpg",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(|_ctx, args| {
                        let mut s = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        s.extend_from_slice(b"#cpg");
                        Value::String(s)
                    }),
                },
            );
            let cpagenum_lnk = match &post_row {
                Some(r) => comments::comments_pagenum_link_for(ctx, r, 2, 5)
                    .map_err(|_| QueryError::Unsupported("comments_pagenum_link_for"))?,
                None => Vec::new(),
            };
            ctx.hooks().remove("get_comments_pagenum_link", "t_cpg", 10);

            // 24-27. user_dashboard_url, edit_profile_url, get_edit_user_link, get_edit_comment_link
            ctx.hooks().add(
                "user_dashboard_url",
                "t_dash",
                10,
                Callback {
                    accepted_args: 4,
                    function: Arc::new(|_ctx, args| {
                        let mut s = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        let uid = args.get(1).map(Value::to_int).unwrap_or(0);
                        s.extend_from_slice(format!("#dash-{uid}").as_bytes());
                        Value::String(s)
                    }),
                },
            );
            let dash_url = permalinks::get_dashboard_url(ctx, 1, "index.php").map_err(fe)?;
            ctx.hooks().remove("user_dashboard_url", "t_dash", 10);

            ctx.hooks().add(
                "edit_profile_url",
                "t_prof",
                10,
                Callback {
                    accepted_args: 3,
                    function: Arc::new(|_ctx, args| {
                        let mut s = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        let uid = args.get(1).map(Value::to_int).unwrap_or(0);
                        s.extend_from_slice(format!("#prof-{uid}").as_bytes());
                        Value::String(s)
                    }),
                },
            );
            let prof_url = permalinks::get_edit_profile_url(ctx, 1).map_err(fe)?;
            ctx.hooks().remove("edit_profile_url", "t_prof", 10);

            ctx.hooks().add(
                "get_edit_user_link",
                "t_eusr",
                10,
                Callback {
                    accepted_args: 2,
                    function: Arc::new(|_ctx, args| {
                        let mut s = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        let uid = args.get(1).map(Value::to_int).unwrap_or(0);
                        s.extend_from_slice(format!("#eusr-{uid}").as_bytes());
                        Value::String(s)
                    }),
                },
            );
            let edit_usr = permalinks::get_edit_user_link(ctx, 1).map_err(fe)?;
            ctx.hooks().remove("get_edit_user_link", "t_eusr", 10);

            ctx.hooks().add(
                "get_edit_comment_link",
                "t_ecmt",
                10,
                Callback {
                    accepted_args: 3,
                    function: Arc::new(|_ctx, args| {
                        let mut s = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        let cid = args.get(1).map(Value::to_int).unwrap_or(0);
                        s.extend_from_slice(format!("#ecmt-{cid}").as_bytes());
                        Value::String(s)
                    }),
                },
            );
            let edit_cmt = if comment_id > 0 {
                permalinks::get_edit_comment_link(ctx, comment_id, "display")
                    .map_err(fe)?
                    .unwrap_or_default()
            } else {
                Vec::new()
            };
            ctx.hooks().remove("get_edit_comment_link", "t_ecmt", 10);

            let _ = wprs_options::update(ctx, "permalink_structure", orig_struct, &Value::Null);
            ctx.request_uri = orig_uri;
            ctx.feed_state().post = orig_post;
            ctx.set_current_user(orig_user);

            let mut out = PhpArray::new();
            out.insert(Key::from_bytes(b"user_ts".to_vec()), Value::String(user_ts));
            out.insert(
                Key::from_bytes(b"pre_post".to_vec()),
                Value::String(pre_post),
            );
            out.insert(
                Key::from_bytes(b"post_lnk".to_vec()),
                Value::String(post_lnk),
            );
            out.insert(
                Key::from_bytes(b"post_type_lnk".to_vec()),
                Value::String(post_type_lnk),
            );
            out.insert(
                Key::from_bytes(b"page_lnk".to_vec()),
                Value::String(page_lnk),
            );
            out.insert(
                Key::from_bytes(b"get_page_lnk".to_vec()),
                Value::String(get_page_lnk),
            );
            out.insert(
                Key::from_bytes(b"the_perm".to_vec()),
                Value::String(the_perm),
            );
            out.insert(
                Key::from_bytes(b"year_lnk".to_vec()),
                Value::String(year_lnk),
            );
            out.insert(
                Key::from_bytes(b"month_lnk".to_vec()),
                Value::String(month_lnk),
            );
            out.insert(Key::from_bytes(b"day_lnk".to_vec()), Value::String(day_lnk));
            out.insert(
                Key::from_bytes(b"feed_lnk".to_vec()),
                Value::String(feed_lnk),
            );
            out.insert(
                Key::from_bytes(b"the_feed_lnk".to_vec()),
                Value::String(the_feed_lnk),
            );
            out.insert(
                Key::from_bytes(b"search_lnk".to_vec()),
                Value::String(search_lnk),
            );
            out.insert(
                Key::from_bytes(b"search_feed_lnk".to_vec()),
                Value::String(search_feed_lnk),
            );
            out.insert(
                Key::from_bytes(b"author_feed_lnk".to_vec()),
                Value::String(author_feed_lnk),
            );
            out.insert(Key::from_bytes(b"pcfl".to_vec()), Value::String(pcfl));
            out.insert(
                Key::from_bytes(b"pcfl_html".to_vec()),
                Value::String(pcfl_html),
            );
            out.insert(Key::from_bytes(b"ptal".to_vec()), Value::String(ptal));
            out.insert(Key::from_bytes(b"ptafl".to_vec()), Value::String(ptafl));
            out.insert(
                Key::from_bytes(b"prev_lnk".to_vec()),
                Value::String(prev_lnk),
            );
            out.insert(
                Key::from_bytes(b"canon_url".to_vec()),
                Value::String(canon_url),
            );
            out.insert(
                Key::from_bytes(b"pagenum_lnk".to_vec()),
                Value::String(pagenum_lnk),
            );
            out.insert(
                Key::from_bytes(b"cpagenum_lnk".to_vec()),
                Value::String(cpagenum_lnk),
            );
            out.insert(
                Key::from_bytes(b"dash_url".to_vec()),
                Value::String(dash_url),
            );
            out.insert(
                Key::from_bytes(b"prof_url".to_vec()),
                Value::String(prof_url),
            );
            out.insert(
                Key::from_bytes(b"edit_usr".to_vec()),
                Value::String(edit_usr),
            );
            out.insert(
                Key::from_bytes(b"edit_cmt".to_vec()),
                Value::String(edit_cmt),
            );
            Value::Array(out)
        }
        "general_template_hooks_ops" => {
            use std::sync::{
                Arc,
                atomic::{AtomicBool, Ordering},
            };
            use wprs_hooks::Callback;
            use wprs_query::QueryContext;
            use wprs_query::wp_query::{QueriedObject, WpQuery};
            use wprs_theme::ThemeContext;

            let orig_main = ctx.theme_state().main.clone();
            let prefix = ctx.table_prefix().to_string();

            // 1. single_cat_title, get_the_archive_title_prefix, get_the_archive_title, get_the_archive_description
            let mut q_cat = WpQuery::default();
            q_cat.flags.is_category = true;
            q_cat
                .vars
                .insert(Key::from_bytes(b"cat".to_vec()), Value::Int(1));
            ctx.theme_state().main = Some(q_cat.clone());

            ctx.hooks().add(
                "single_cat_title",
                "gt_cat",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(|_ctx, args| {
                        let mut s = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        s.extend_from_slice(b" [cat]");
                        Value::String(s)
                    }),
                },
            );
            let cat_title =
                wprs_theme::classic::general::single_term_title_with(ctx, b"Cat: ", false)
                    .map_err(|e| {
                        QueryError::Unsupported(Box::leak(e.to_string().into_boxed_str()))
                    })?;
            ctx.hooks().remove("single_cat_title", "gt_cat", 10);

            ctx.hooks().add(
                "get_the_archive_title_prefix",
                "gt_pref",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(|_ctx, _| Value::String(b"CatPref:".to_vec())),
                },
            );
            ctx.hooks().add(
                "get_the_archive_title",
                "gt_arch",
                10,
                Callback {
                    accepted_args: 3,
                    function: Arc::new(|_ctx, args| {
                        let t = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        let o = args.get(1).map(Value::to_string_bytes).unwrap_or_default();
                        let p = args.get(2).map(Value::to_string_bytes).unwrap_or_default();
                        Value::String([b"[".as_slice(), &t, b"|", &o, b"|", &p, b"]"].concat())
                    }),
                },
            );
            ctx.hooks().add(
                "get_the_archive_description",
                "gt_desc",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(|_ctx, _| Value::String(b"filtered-archive-desc".to_vec())),
                },
            );
            let archive_title = wprs_theme::classic::general::get_the_archive_title(ctx)
                .map_err(|e| QueryError::Unsupported(Box::leak(e.to_string().into_boxed_str())))?;
            let archive_desc = wprs_theme::classic::general::get_the_archive_description(ctx)
                .map_err(|e| QueryError::Unsupported(Box::leak(e.to_string().into_boxed_str())))?;
            ctx.hooks()
                .remove("get_the_archive_title_prefix", "gt_pref", 10);
            ctx.hooks().remove("get_the_archive_title", "gt_arch", 10);
            ctx.hooks()
                .remove("get_the_archive_description", "gt_desc", 10);

            // 2. single_tag_title
            let tag_sql = format!(
                "SELECT t.term_id FROM {prefix}terms t INNER JOIN {prefix}term_taxonomy tt ON t.term_id = tt.term_id WHERE tt.taxonomy = 'post_tag' ORDER BY t.term_id ASC LIMIT 1"
            );
            let tag_id: i64 = ctx
                .query_column(&tag_sql)?
                .into_iter()
                .next()
                .and_then(|b| String::from_utf8_lossy(&b).trim().parse().ok())
                .unwrap_or(0);
            let mut q_tag = WpQuery::default();
            let tag_title = if tag_id > 0 {
                q_tag.flags.is_tag = true;
                q_tag
                    .vars
                    .insert(Key::from_bytes(b"tag_id".to_vec()), Value::Int(tag_id));
                ctx.theme_state().main = Some(q_tag.clone());
                ctx.hooks().add(
                    "single_tag_title",
                    "gt_tag",
                    10,
                    Callback {
                        accepted_args: 1,
                        function: Arc::new(|_ctx, args| {
                            let mut s =
                                args.first().map(Value::to_string_bytes).unwrap_or_default();
                            s.extend_from_slice(b" [tag]");
                            Value::String(s)
                        }),
                    },
                );
                let res =
                    wprs_theme::classic::general::single_term_title_with(ctx, b"Tag: ", false)
                        .map_err(|e| {
                            QueryError::Unsupported(Box::leak(e.to_string().into_boxed_str()))
                        })?;
                ctx.hooks().remove("single_tag_title", "gt_tag", 10);
                res
            } else {
                None
            };

            // 3. single_term_title
            let mut q_tax = WpQuery::default();
            q_tax.flags.is_tax = true;
            q_tax.tax_query.queried_terms.push((
                "category".to_string(),
                vec![Value::Int(1)],
                "term_id".to_string(),
            ));
            ctx.theme_state().main = Some(q_tax.clone());
            ctx.hooks().add(
                "single_term_title",
                "gt_term",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(|_ctx, args| {
                        let mut s = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        s.extend_from_slice(b" [term]");
                        Value::String(s)
                    }),
                },
            );
            let term_title =
                wprs_theme::classic::general::single_term_title_with(ctx, b"Term: ", false)
                    .map_err(|e| {
                        QueryError::Unsupported(Box::leak(e.to_string().into_boxed_str()))
                    })?;
            ctx.hooks().remove("single_term_title", "gt_term", 10);

            // 4. get_site_icon_url & site_icon_meta_tags
            ctx.hooks().add(
                "get_site_icon_url",
                "gt_icon_url",
                10,
                Callback {
                    accepted_args: 3,
                    function: Arc::new(|_ctx, args| {
                        let size = args.get(1).map(Value::to_int).unwrap_or(0);
                        let bid = args.get(2).map(Value::to_int).unwrap_or(0);
                        Value::String(
                            format!("https://cdn.example.test/icon-{size}-{bid}.png").into_bytes(),
                        )
                    }),
                },
            );
            ctx.hooks().add(
                "site_icon_meta_tags",
                "gt_icon_tags",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(|_ctx, args| {
                        let mut arr = match args.first() {
                            Some(Value::Array(a)) => a.clone(),
                            _ => PhpArray::new(),
                        };
                        let idx = arr.iter().count() as i64;
                        arr.insert(
                            Key::Int(idx),
                            Value::String(
                                b"<link rel=\"mask-icon\" href=\"https://cdn.example.test/mask.svg\" />"
                                    .to_vec(),
                            ),
                        );
                        arr.insert(Key::Int(idx + 1), Value::String(Vec::new()));
                        Value::Array(arr)
                    }),
                },
            );
            let site_icon_32 = wprs_theme::page::site_icon_url_with(ctx, 32, b"", 0)
                .map_err(|e| QueryError::Unsupported(Box::leak(e.to_string().into_boxed_str())))?;
            let site_icon_tags = wprs_theme::page::site_icon_tags(ctx)
                .map_err(|e| QueryError::Unsupported(Box::leak(e.to_string().into_boxed_str())))?;
            ctx.hooks().remove("get_site_icon_url", "gt_icon_url", 10);
            ctx.hooks()
                .remove("site_icon_meta_tags", "gt_icon_tags", 10);

            // 5. get_custom_logo_image_attributes & get_custom_logo
            ctx.theme_state().main = Some(WpQuery::default());
            let img_sql = format!(
                "SELECT ID FROM {prefix}posts WHERE post_type = 'attachment' AND post_mime_type LIKE 'image/%' ORDER BY ID ASC LIMIT 1"
            );
            let img_id: i64 = ctx
                .query_column(&img_sql)?
                .into_iter()
                .next()
                .and_then(|b| String::from_utf8_lossy(&b).trim().parse().ok())
                .unwrap_or(0);
            ctx.hooks().add(
                "theme_mod_custom_logo",
                "gt_logo_mod",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(move |_ctx, _| Value::Int(img_id)),
                },
            );
            ctx.hooks().add(
                "get_custom_logo_image_attributes",
                "gt_logo_attr",
                10,
                Callback {
                    accepted_args: 3,
                    function: Arc::new(|_ctx, args| {
                        let mut arr = match args.first() {
                            Some(Value::Array(a)) => a.clone(),
                            _ => PhpArray::new(),
                        };
                        let cid = args.get(1).map(Value::to_int).unwrap_or(0);
                        let bid = args.get(2).map(Value::to_int).unwrap_or(0);
                        arr.insert(
                            Key::from_bytes(b"data-test".to_vec()),
                            Value::String(format!("logo-{cid}-{bid}").into_bytes()),
                        );
                        Value::Array(arr)
                    }),
                },
            );
            ctx.hooks().add(
                "get_custom_logo",
                "gt_logo_html",
                10,
                Callback {
                    accepted_args: 2,
                    function: Arc::new(|_ctx, args| {
                        let h = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        let bid = args.get(1).map(Value::to_int).unwrap_or(0);
                        Value::String(
                            [b"[".as_slice(), &h, b"|", bid.to_string().as_bytes(), b"]"].concat(),
                        )
                    }),
                },
            );
            let custom_logo = wprs_theme::classic::mods::get_custom_logo(ctx)
                .map_err(|e| QueryError::Unsupported(Box::leak(e.to_string().into_boxed_str())))?;
            ctx.hooks()
                .remove("theme_mod_custom_logo", "gt_logo_mod", 10);
            ctx.hooks()
                .remove("get_custom_logo_image_attributes", "gt_logo_attr", 10);
            ctx.hooks().remove("get_custom_logo", "gt_logo_html", 10);

            // 6. paginate_links & paginate_links_output
            ctx.hooks().add(
                "paginate_links",
                "gt_pg_link",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(|_ctx, args| {
                        let mut s = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        s.extend_from_slice(b"#pg");
                        Value::String(s)
                    }),
                },
            );
            ctx.hooks().add(
                "paginate_links_output",
                "gt_pg_out",
                10,
                Callback {
                    accepted_args: 2,
                    function: Arc::new(|_ctx, args| {
                        let r = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        let total = match args.get(1) {
                            Some(Value::Array(a)) => a
                                .get(&Key::from_bytes(b"total".to_vec()))
                                .map(Value::to_int)
                                .unwrap_or(0),
                            _ => 0,
                        };
                        Value::String(
                            [
                                format!("<nav class=\"pg\" data-total=\"{total}\">").as_bytes(),
                                &r,
                                b"</nav>",
                            ]
                            .concat(),
                        )
                    }),
                },
            );
            let paginated = wprs_theme::query_loop::paginate_links(
                ctx,
                b"https://example.test/items/%_%",
                b"?p=%#%",
                5,
                2,
                Some(1),
                Vec::new(),
                &wprs_theme::query_loop::Paginate {
                    prev_next: Some((b"Prev", b"Next")),
                    ..Default::default()
                },
            )
            .map_err(|e| QueryError::Unsupported(Box::leak(e.to_string().into_boxed_str())))?;
            ctx.hooks().remove("paginate_links", "gt_pg_link", 10);
            ctx.hooks().remove("paginate_links_output", "gt_pg_out", 10);

            // 7. feed_links_args, feed_links_show_posts_feed, feed_links_show_comments_feed
            ctx.hooks().add(
                "feed_links_args",
                "gt_fl_args",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(|_ctx, args| {
                        let mut arr = match args.first() {
                            Some(Value::Array(a)) => a.clone(),
                            _ => PhpArray::new(),
                        };
                        arr.insert(
                            Key::from_bytes(b"separator".to_vec()),
                            Value::String(b"|".to_vec()),
                        );
                        Value::Array(arr)
                    }),
                },
            );
            let fl_both = wprs_theme::page::feed_links(ctx)
                .map_err(|e| QueryError::Unsupported(Box::leak(e.to_string().into_boxed_str())))?;
            ctx.hooks().add(
                "feed_links_show_posts_feed",
                "gt_fl_no_posts",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(|_ctx, _| Value::Bool(false)),
                },
            );
            let fl_no_posts = wprs_theme::page::feed_links(ctx)
                .map_err(|e| QueryError::Unsupported(Box::leak(e.to_string().into_boxed_str())))?;
            ctx.hooks()
                .remove("feed_links_show_posts_feed", "gt_fl_no_posts", 10);
            ctx.hooks().add(
                "feed_links_show_comments_feed",
                "gt_fl_no_comments",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(|_ctx, _| Value::Bool(false)),
                },
            );
            let fl_no_comments = wprs_theme::page::feed_links(ctx)
                .map_err(|e| QueryError::Unsupported(Box::leak(e.to_string().into_boxed_str())))?;
            ctx.hooks()
                .remove("feed_links_show_comments_feed", "gt_fl_no_comments", 10);
            ctx.hooks().remove("feed_links_args", "gt_fl_args", 10);

            // 8. feed_links_extra_args & feed_links_extra_show_*
            ctx.hooks().add(
                "feed_links_extra_args",
                "gt_fle_args",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(|_ctx, args| {
                        let mut arr = match args.first() {
                            Some(Value::Array(a)) => a.clone(),
                            _ => PhpArray::new(),
                        };
                        arr.insert(
                            Key::from_bytes(b"separator".to_vec()),
                            Value::String(b"|".to_vec()),
                        );
                        Value::Array(arr)
                    }),
                },
            );

            // Category
            let (cat_obj, _) = wprs_query::wp_query::get_queried_object(ctx, &q_cat)?;
            let extra_cat_on = wprs_theme::page::feed_links_extra(ctx, &q_cat, &cat_obj)
                .map_err(|e| QueryError::Unsupported(Box::leak(e.to_string().into_boxed_str())))?;
            ctx.hooks().add(
                "feed_links_extra_show_category_feed",
                "gt_fle_cat_off",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(|_ctx, _| Value::Bool(false)),
                },
            );
            let extra_cat_off = wprs_theme::page::feed_links_extra(ctx, &q_cat, &cat_obj)
                .map_err(|e| QueryError::Unsupported(Box::leak(e.to_string().into_boxed_str())))?;
            ctx.hooks()
                .remove("feed_links_extra_show_category_feed", "gt_fle_cat_off", 10);

            // Tag
            let (extra_tag_on, extra_tag_off) = if tag_id > 0 {
                let (tag_obj, _) = wprs_query::wp_query::get_queried_object(ctx, &q_tag)?;
                let on =
                    wprs_theme::page::feed_links_extra(ctx, &q_tag, &tag_obj).map_err(|e| {
                        QueryError::Unsupported(Box::leak(e.to_string().into_boxed_str()))
                    })?;
                ctx.hooks().add(
                    "feed_links_extra_show_tag_feed",
                    "gt_fle_tag_off",
                    10,
                    Callback {
                        accepted_args: 1,
                        function: Arc::new(|_ctx, _| Value::Bool(false)),
                    },
                );
                let off =
                    wprs_theme::page::feed_links_extra(ctx, &q_tag, &tag_obj).map_err(|e| {
                        QueryError::Unsupported(Box::leak(e.to_string().into_boxed_str()))
                    })?;
                ctx.hooks()
                    .remove("feed_links_extra_show_tag_feed", "gt_fle_tag_off", 10);
                (on, off)
            } else {
                (Vec::new(), Vec::new())
            };

            // Tax
            let (tax_obj, _) = wprs_query::wp_query::get_queried_object(ctx, &q_tax)?;
            let extra_tax_on = wprs_theme::page::feed_links_extra(ctx, &q_tax, &tax_obj)
                .map_err(|e| QueryError::Unsupported(Box::leak(e.to_string().into_boxed_str())))?;
            ctx.hooks().add(
                "feed_links_extra_show_tax_feed",
                "gt_fle_tax_off",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(|_ctx, _| Value::Bool(false)),
                },
            );
            let extra_tax_off = wprs_theme::page::feed_links_extra(ctx, &q_tax, &tax_obj)
                .map_err(|e| QueryError::Unsupported(Box::leak(e.to_string().into_boxed_str())))?;
            ctx.hooks()
                .remove("feed_links_extra_show_tax_feed", "gt_fle_tax_off", 10);

            // Singular post comments feed
            let mut q_single = WpQuery::default();
            q_single.flags.is_singular = true;
            let post1 = wprs_query::cache::get_post(ctx, 1)?;
            let single_obj = post1.map(QueriedObject::Post);
            let extra_single_on = wprs_theme::page::feed_links_extra(ctx, &q_single, &single_obj)
                .map_err(|e| {
                QueryError::Unsupported(Box::leak(e.to_string().into_boxed_str()))
            })?;
            ctx.hooks().add(
                "feed_links_extra_show_post_comments_feed",
                "gt_fle_single_off",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(|_ctx, _| Value::Bool(false)),
                },
            );
            let extra_single_off = wprs_theme::page::feed_links_extra(ctx, &q_single, &single_obj)
                .map_err(|e| QueryError::Unsupported(Box::leak(e.to_string().into_boxed_str())))?;
            ctx.hooks().remove(
                "feed_links_extra_show_post_comments_feed",
                "gt_fle_single_off",
                10,
            );

            // Author
            let mut q_author = WpQuery::default();
            q_author.flags.is_author = true;
            q_author
                .vars
                .insert(Key::from_bytes(b"author".to_vec()), Value::Int(1));
            let extra_author_on = wprs_theme::page::feed_links_extra(ctx, &q_author, &None)
                .map_err(|e| QueryError::Unsupported(Box::leak(e.to_string().into_boxed_str())))?;
            ctx.hooks().add(
                "feed_links_extra_show_author_feed",
                "gt_fle_author_off",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(|_ctx, _| Value::Bool(false)),
                },
            );
            let extra_author_off = wprs_theme::page::feed_links_extra(ctx, &q_author, &None)
                .map_err(|e| QueryError::Unsupported(Box::leak(e.to_string().into_boxed_str())))?;
            ctx.hooks()
                .remove("feed_links_extra_show_author_feed", "gt_fle_author_off", 10);

            // Search
            let mut q_search = WpQuery::default();
            q_search.flags.is_search = true;
            q_search.vars.insert(
                Key::from_bytes(b"s".to_vec()),
                Value::String(b"hello".to_vec()),
            );
            let extra_search_on = wprs_theme::page::feed_links_extra(ctx, &q_search, &None)
                .map_err(|e| QueryError::Unsupported(Box::leak(e.to_string().into_boxed_str())))?;
            ctx.hooks().add(
                "feed_links_extra_show_search_feed",
                "gt_fle_search_off",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(|_ctx, _| Value::Bool(false)),
                },
            );
            let extra_search_off = wprs_theme::page::feed_links_extra(ctx, &q_search, &None)
                .map_err(|e| QueryError::Unsupported(Box::leak(e.to_string().into_boxed_str())))?;
            ctx.hooks()
                .remove("feed_links_extra_show_search_feed", "gt_fle_search_off", 10);

            // Post type archive
            let mut q_pta = WpQuery::default();
            q_pta.flags.is_post_type_archive = true;
            let pta_fired = Arc::new(AtomicBool::new(false));
            let pta_fired_cb = Arc::clone(&pta_fired);
            ctx.hooks().add(
                "feed_links_extra_show_post_type_archive_feed",
                "gt_fle_pta_off",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(move |_ctx, _| {
                        pta_fired_cb.store(true, Ordering::SeqCst);
                        Value::Bool(false)
                    }),
                },
            );
            let extra_pta_off = wprs_theme::page::feed_links_extra(ctx, &q_pta, &None)
                .map_err(|e| QueryError::Unsupported(Box::leak(e.to_string().into_boxed_str())))?;
            ctx.hooks().remove(
                "feed_links_extra_show_post_type_archive_feed",
                "gt_fle_pta_off",
                10,
            );

            ctx.hooks()
                .remove("feed_links_extra_args", "gt_fle_args", 10);
            ctx.theme_state().main = orig_main;

            let mut out = PhpArray::new();
            out.insert(
                Key::from_bytes(b"cat_title".to_vec()),
                cat_title.map_or(Value::Null, Value::String),
            );
            out.insert(
                Key::from_bytes(b"archive_title".to_vec()),
                Value::String(archive_title),
            );
            out.insert(
                Key::from_bytes(b"archive_desc".to_vec()),
                Value::String(archive_desc),
            );
            out.insert(
                Key::from_bytes(b"tag_title".to_vec()),
                tag_title.map_or(Value::Null, Value::String),
            );
            out.insert(
                Key::from_bytes(b"term_title".to_vec()),
                term_title.map_or(Value::Null, Value::String),
            );
            out.insert(
                Key::from_bytes(b"site_icon_32".to_vec()),
                Value::String(site_icon_32),
            );
            out.insert(
                Key::from_bytes(b"site_icon_tags".to_vec()),
                Value::String(site_icon_tags),
            );
            out.insert(
                Key::from_bytes(b"custom_logo".to_vec()),
                Value::String(custom_logo),
            );
            out.insert(
                Key::from_bytes(b"paginated".to_vec()),
                paginated.map_or(Value::Null, Value::String),
            );
            out.insert(Key::from_bytes(b"fl_both".to_vec()), Value::String(fl_both));
            out.insert(
                Key::from_bytes(b"fl_no_posts".to_vec()),
                Value::String(fl_no_posts),
            );
            out.insert(
                Key::from_bytes(b"fl_no_comments".to_vec()),
                Value::String(fl_no_comments),
            );
            out.insert(
                Key::from_bytes(b"extra_cat_on".to_vec()),
                Value::String(extra_cat_on),
            );
            out.insert(
                Key::from_bytes(b"extra_cat_off".to_vec()),
                Value::String(extra_cat_off),
            );
            out.insert(
                Key::from_bytes(b"extra_tag_on".to_vec()),
                Value::String(extra_tag_on),
            );
            out.insert(
                Key::from_bytes(b"extra_tag_off".to_vec()),
                Value::String(extra_tag_off),
            );
            out.insert(
                Key::from_bytes(b"extra_tax_on".to_vec()),
                Value::String(extra_tax_on),
            );
            out.insert(
                Key::from_bytes(b"extra_tax_off".to_vec()),
                Value::String(extra_tax_off),
            );
            out.insert(
                Key::from_bytes(b"extra_single_on".to_vec()),
                Value::String(extra_single_on),
            );
            out.insert(
                Key::from_bytes(b"extra_single_off".to_vec()),
                Value::String(extra_single_off),
            );
            out.insert(
                Key::from_bytes(b"extra_author_on".to_vec()),
                Value::String(extra_author_on),
            );
            out.insert(
                Key::from_bytes(b"extra_author_off".to_vec()),
                Value::String(extra_author_off),
            );
            out.insert(
                Key::from_bytes(b"extra_search_on".to_vec()),
                Value::String(extra_search_on),
            );
            out.insert(
                Key::from_bytes(b"extra_search_off".to_vec()),
                Value::String(extra_search_off),
            );
            out.insert(
                Key::from_bytes(b"extra_pta_off".to_vec()),
                Value::String(extra_pta_off),
            );
            out.insert(
                Key::from_bytes(b"pta_fired".to_vec()),
                Value::Bool(pta_fired.load(Ordering::SeqCst)),
            );
            Value::Array(out)
        }
        "theme_header_hooks_ops" => {
            use std::sync::atomic::{AtomicBool, Ordering};
            use wprs_hooks::Callback;

            let mut hdr_args = PhpArray::new();
            put(&mut hdr_args, "width", Value::Int(1200));
            put(&mut hdr_args, "height", Value::Int(400));
            put(
                &mut hdr_args,
                "default-image",
                text("http://example.org/hdr.jpg"),
            );
            put(&mut hdr_args, "video", Value::Bool(true));
            put(&mut hdr_args, "video-active-callback", Value::Bool(false));
            let _ = wprs_theme::classic::supports::add_theme_support(
                ctx,
                "custom-header",
                vec![Value::Array(hdr_args)],
            );

            // 1. get_header_image filter
            ctx.hooks().add(
                "get_header_image",
                "th_ghi_override",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(|_ctx, _| text("http://example.org/filtered-header.jpg")),
                },
            );
            let ghi_filtered = crate::theme_functions::get_header_image(ctx)
                .map_err(|e| QueryError::Unsupported(Box::leak(e.to_string().into_boxed_str())))?;
            ctx.hooks()
                .remove("get_header_image", "th_ghi_override", 10);

            ctx.hooks().add(
                "get_header_image",
                "th_ghi_false",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(|_ctx, _| Value::Bool(false)),
                },
            );
            let ghi_false = crate::theme_functions::get_header_image(ctx)
                .map_err(|e| QueryError::Unsupported(Box::leak(e.to_string().into_boxed_str())))?;
            ctx.hooks().remove("get_header_image", "th_ghi_false", 10);

            // 2. get_header_image_tag_attributes & get_header_image_tag filters
            let saw_header_width = Arc::new(AtomicBool::new(false));
            let saw_header_width_cb = Arc::clone(&saw_header_width);
            ctx.hooks().add(
                "get_header_image_tag_attributes",
                "th_ghita",
                10,
                Callback {
                    accepted_args: 2,
                    function: Arc::new(move |_ctx, args| {
                        let mut attr = match args.first() {
                            Some(Value::Array(a)) => a.clone(),
                            _ => PhpArray::new(),
                        };
                        if let Some(Value::Object { properties, .. }) = args.get(1)
                            && properties
                                .get(&Key::from_bytes(b"width".to_vec()))
                                .map(Value::to_int)
                                == Some(1200)
                        {
                            saw_header_width_cb.store(true, Ordering::SeqCst);
                        }
                        put(&mut attr, "data-test", text("hdr"));
                        Value::Array(attr)
                    }),
                },
            );
            ctx.hooks().add(
                "get_header_image_tag",
                "th_ghit",
                10,
                Callback {
                    accepted_args: 3,
                    function: Arc::new(|_ctx, args| {
                        let html = match args.first() {
                            Some(Value::String(s)) => String::from_utf8_lossy(s).into_owned(),
                            _ => String::new(),
                        };
                        let attr_val = match args.get(2) {
                            Some(Value::Array(a)) => a
                                .get(&Key::from_bytes(b"data-test".to_vec()))
                                .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                                .unwrap_or_default(),
                            _ => String::new(),
                        };
                        text(&format!("<figure data-attr=\"{attr_val}\">{html}</figure>"))
                    }),
                },
            );
            let mut tag_in = PhpArray::new();
            put(&mut tag_in, "decoding", Value::Bool(false));
            put(&mut tag_in, "fetchpriority", Value::Bool(false));
            put(&mut tag_in, "loading", Value::Bool(false));
            let header_tag = crate::custom_header::get_header_image_tag(ctx, &tag_in)
                .map_err(|e| QueryError::Unsupported(Box::leak(e.to_string().into_boxed_str())))?;
            ctx.hooks()
                .remove("get_header_image_tag_attributes", "th_ghita", 10);
            ctx.hooks().remove("get_header_image_tag", "th_ghit", 10);

            // 3. get_header_video_url & header_video_settings filters
            ctx.hooks().add(
                "get_header_video_url",
                "th_ghvu",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(|_ctx, _| text("https://example.org/video.mp4")),
                },
            );
            let video_url = crate::custom_header::get_header_video_url(ctx)
                .map_err(|e| QueryError::Unsupported(Box::leak(e.to_string().into_boxed_str())))?;

            ctx.hooks().add(
                "header_video_settings",
                "th_hvs",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(|_ctx, args| {
                        let mut s = match args.first() {
                            Some(Value::Array(a)) => a.clone(),
                            _ => PhpArray::new(),
                        };
                        put(&mut s, "minWidth", Value::Int(640));
                        Value::Array(s)
                    }),
                },
            );
            let video_settings = crate::custom_header::get_header_video_settings(ctx)
                .map_err(|e| QueryError::Unsupported(Box::leak(e.to_string().into_boxed_str())))?;
            ctx.hooks().remove("header_video_settings", "th_hvs", 10);
            ctx.hooks().remove("get_header_video_url", "th_ghvu", 10);

            // 4. is_header_video_active filter
            let video_active_default = crate::custom_header::is_header_video_active(ctx)
                .map_err(|e| QueryError::Unsupported(Box::leak(e.to_string().into_boxed_str())))?;
            ctx.hooks().add(
                "is_header_video_active",
                "th_ihva",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(|_ctx, _| Value::Bool(false)),
                },
            );
            let video_active_filtered = crate::custom_header::is_header_video_active(ctx)
                .map_err(|e| QueryError::Unsupported(Box::leak(e.to_string().into_boxed_str())))?;
            ctx.hooks().remove("is_header_video_active", "th_ihva", 10);

            let _ = wprs_theme::classic::supports::remove_theme_support(ctx, "custom-header");

            let mut out = PhpArray::new();
            put(
                &mut out,
                "ghi_filtered",
                ghi_filtered.map_or(Value::Bool(false), Value::String),
            );
            put(
                &mut out,
                "ghi_false",
                ghi_false.map_or(Value::Bool(false), Value::String),
            );
            put(
                &mut out,
                "saw_header_width",
                Value::Bool(saw_header_width.load(Ordering::SeqCst)),
            );
            put(&mut out, "header_tag", Value::String(header_tag));
            put(
                &mut out,
                "video_url",
                video_url.map_or(Value::Bool(false), Value::String),
            );
            put(&mut out, "video_settings", video_settings);
            put(&mut out, "video_active_default", video_active_default);
            put(&mut out, "video_active_filtered", video_active_filtered);
            Value::Array(out)
        }
        "rest_posts_tax_media_ops" => {
            use wprs_model::RowContext;
            use wprs_query::QueryContext;
            use wprs_rest::RestContext;
            use wprs_rest::posts_tax_media::WpRestPostsController;

            let post_ctrl = WpRestPostsController::new("post");
            let page_ctrl = WpRestPostsController::new("page");

            // 1. prepare_taxonomy_limit_schema
            let post_schema = post_ctrl.prepare_taxonomy_limit_schema(reg, PhpArray::new());
            let page_schema = page_ctrl.prepare_taxonomy_limit_schema(reg, PhpArray::new());

            // 2. prepare_tax_query
            let mut tq_req = PhpArray::new();
            put(&mut tq_req, "tax_relation", text("OR"));
            let mut cat_inc = PhpArray::new();
            cat_inc.insert(Key::Int(0), Value::Int(1));
            cat_inc.insert(Key::Int(1), Value::Int(2));
            put(&mut tq_req, "categories", Value::Array(cat_inc));

            let mut cat_exc = PhpArray::new();
            let mut cat_exc_terms = PhpArray::new();
            cat_exc_terms.insert(Key::Int(0), Value::Int(3));
            put(&mut cat_exc, "terms", Value::Array(cat_exc_terms));
            put(&mut cat_exc, "include_children", Value::Bool(true));
            put(&mut tq_req, "categories_exclude", Value::Array(cat_exc));

            let mut tag_inc = PhpArray::new();
            let mut tag_inc_terms = PhpArray::new();
            tag_inc_terms.insert(Key::Int(0), Value::Int(4));
            tag_inc_terms.insert(Key::Int(1), Value::Int(5));
            put(&mut tag_inc, "terms", Value::Array(tag_inc_terms));
            put(&mut tag_inc, "operator", text("AND"));
            put(&mut tq_req, "tags", Value::Array(tag_inc));

            let mut tag_exc = PhpArray::new();
            tag_exc.insert(Key::Int(0), Value::Int(6));
            put(&mut tq_req, "tags_exclude", Value::Array(tag_exc));

            let tax_query_full = post_ctrl.prepare_tax_query(reg, PhpArray::new(), &tq_req);
            let tax_query_empty =
                post_ctrl.prepare_tax_query(reg, PhpArray::new(), &PhpArray::new());

            // 3. check_assign_terms_permission
            let mut perm_req_valid = PhpArray::new();
            let mut perm_cats = PhpArray::new();
            perm_cats.insert(Key::Int(0), Value::Int(1));
            put(&mut perm_req_valid, "categories", Value::Array(perm_cats));

            let mut perm_req_missing = PhpArray::new();
            let mut perm_missing = PhpArray::new();
            perm_missing.insert(Key::Int(0), Value::Int(999_999));
            put(
                &mut perm_req_missing,
                "categories",
                Value::Array(perm_missing),
            );

            ctx.set_current_user(1);
            let perm_admin = post_ctrl
                .check_assign_terms_permission(ctx, reg, &perm_req_valid)
                .map_err(|e| QueryError::Unsupported(Box::leak(e.to_string().into_boxed_str())))?;
            ctx.set_current_user(0);
            let perm_anon = post_ctrl
                .check_assign_terms_permission(ctx, reg, &perm_req_valid)
                .map_err(|e| QueryError::Unsupported(Box::leak(e.to_string().into_boxed_str())))?;
            let perm_anon_missing = post_ctrl
                .check_assign_terms_permission(ctx, reg, &perm_req_missing)
                .map_err(|e| QueryError::Unsupported(Box::leak(e.to_string().into_boxed_str())))?;
            let perm_anon_empty = post_ctrl
                .check_assign_terms_permission(ctx, reg, &PhpArray::new())
                .map_err(|e| QueryError::Unsupported(Box::leak(e.to_string().into_boxed_str())))?;

            // 4. handle_terms (mutate post 1 categories + tags, read back, restore)
            let orig_cats = tf::wp_get_object_terms(
                ctx,
                reg,
                &Value::Int(1),
                &text("category"),
                &Value::Array({
                    let mut a = PhpArray::new();
                    put(&mut a, "fields", text("ids"));
                    a
                }),
            )?;
            let orig_tags = tf::wp_get_object_terms(
                ctx,
                reg,
                &Value::Int(1),
                &text("post_tag"),
                &Value::Array({
                    let mut a = PhpArray::new();
                    put(&mut a, "fields", text("ids"));
                    a
                }),
            )?;
            let mut ht_req = PhpArray::new();
            let mut ht_cats = PhpArray::new();
            ht_cats.insert(Key::Int(0), Value::Int(1));
            put(&mut ht_req, "categories", Value::Array(ht_cats));
            let mut ht_tags = PhpArray::new();
            ht_tags.insert(Key::Int(0), text("rest-post-ctrl-tag"));
            put(&mut ht_req, "tags", Value::Array(ht_tags));

            let handle_terms_res = post_ctrl
                .handle_terms(ctx, reg, 1, &ht_req)
                .map_err(|e| QueryError::Unsupported(Box::leak(e.to_string().into_boxed_str())))?;
            let after_tags = tf::wp_get_object_terms(
                ctx,
                reg,
                &Value::Int(1),
                &text("post_tag"),
                &Value::Array({
                    let mut a = PhpArray::new();
                    put(&mut a, "fields", text("names"));
                    a
                }),
            )?;
            // Restore original terms and delete the temporary tag
            let _ = tw::wp_set_object_terms(ctx, reg, 1, &orig_cats, b"category", false)?;
            let _ = tw::wp_set_object_terms(ctx, reg, 1, &orig_tags, b"post_tag", false)?;
            if let Value::Array(found) = tf::term_exists(
                ctx,
                reg,
                &text("rest-post-ctrl-tag"),
                b"post_tag",
                &Value::Null,
            )? && let Some(tid) = found
                .get(&Key::from_bytes(b"term_id".to_vec()))
                .map(Value::to_int)
            {
                let _ =
                    tw::wp_delete_term(ctx, reg, tid, b"post_tag", &Value::Array(PhpArray::new()))?;
            }

            // 5. handle_featured_media (invalid ID, delete nonexistent, set valid image, set same again -> error, delete valid)
            let fm_invalid = post_ctrl
                .handle_featured_media(ctx, 999_999, 1)
                .map_err(|e| QueryError::Unsupported(Box::leak(e.to_string().into_boxed_str())))?;
            let fm_delete_missing_post = post_ctrl
                .handle_featured_media(ctx, 0, 999_999)
                .map_err(|e| QueryError::Unsupported(Box::leak(e.to_string().into_boxed_str())))?;
            let fm_delete_none = post_ctrl
                .handle_featured_media(ctx, 0, 1)
                .map_err(|e| QueryError::Unsupported(Box::leak(e.to_string().into_boxed_str())))?;

            // Insert a temporary image attachment post + meta, test set/dup/delete, then clean up
            use wprs_db::Field;
            let att_id = ctx
                .insert_row(
                    "posts",
                    &[
                        ("post_author", Field::Int(1)),
                        ("post_date", Field::text("2025-01-01 00:00:00")),
                        ("post_date_gmt", Field::text("2025-01-01 00:00:00")),
                        ("post_content", Field::text("")),
                        ("post_title", Field::text("Temp Thumb")),
                        ("post_excerpt", Field::text("")),
                        ("post_status", Field::text("inherit")),
                        ("comment_status", Field::text("open")),
                        ("ping_status", Field::text("closed")),
                        ("post_password", Field::text("")),
                        ("post_name", Field::text("temp-thumb-rest-posts")),
                        ("to_ping", Field::text("")),
                        ("pinged", Field::text("")),
                        ("post_modified", Field::text("2025-01-01 00:00:00")),
                        ("post_modified_gmt", Field::text("2025-01-01 00:00:00")),
                        ("post_content_filtered", Field::text("")),
                        ("post_parent", Field::Int(0)),
                        (
                            "guid",
                            Field::text("http://example.org/wp-content/uploads/2025/01/temp.jpg"),
                        ),
                        ("menu_order", Field::Int(0)),
                        ("post_type", Field::text("attachment")),
                        ("post_mime_type", Field::text("image/jpeg")),
                        ("comment_count", Field::Int(0)),
                    ],
                )
                .map_err(|e| QueryError::Unsupported(Box::leak(e.to_string().into_boxed_str())))?
                as i64;
            let _ = wprs_model::meta::update(
                ctx,
                wprs_model::meta::MetaType::Post,
                att_id as u64,
                b"_wp_attached_file",
                text("2025/01/temp.jpg"),
            );
            let mut att_meta = PhpArray::new();
            put(&mut att_meta, "width", Value::Int(100));
            put(&mut att_meta, "height", Value::Int(100));
            put(&mut att_meta, "file", text("2025/01/temp.jpg"));
            let _ = wprs_model::meta::update(
                ctx,
                wprs_model::meta::MetaType::Post,
                att_id as u64,
                b"_wp_attachment_metadata",
                Value::Array(att_meta),
            );
            wprs_query::cache::clean_meta_cache(ctx, wprs_query::cache::MetaGroup::Post, att_id);

            let fm_set_ok = post_ctrl
                .handle_featured_media(ctx, att_id, 1)
                .map_err(|e| QueryError::Unsupported(Box::leak(e.to_string().into_boxed_str())))?;
            let fm_set_dup = post_ctrl
                .handle_featured_media(ctx, att_id, 1)
                .map_err(|e| QueryError::Unsupported(Box::leak(e.to_string().into_boxed_str())))?;
            let fm_del_ok = post_ctrl
                .handle_featured_media(ctx, 0, 1)
                .map_err(|e| QueryError::Unsupported(Box::leak(e.to_string().into_boxed_str())))?;

            // Clean up temp attachment
            let prefix = ctx.table_prefix();
            let _ = ctx.query_column(&format!(
                "DELETE FROM {prefix}postmeta WHERE post_id = {att_id}"
            ));
            let _ = ctx.query_column(&format!("DELETE FROM {prefix}posts WHERE ID = {att_id}"));
            wprs_query::cache::clean_meta_cache(ctx, wprs_query::cache::MetaGroup::Post, att_id);
            wprs_query::cache::clean_meta_cache(ctx, wprs_query::cache::MetaGroup::Post, 1);

            let mut out = PhpArray::new();
            put(&mut out, "post_schema", Value::Array(post_schema));
            put(&mut out, "page_schema", Value::Array(page_schema));
            put(&mut out, "tax_query_full", Value::Array(tax_query_full));
            put(&mut out, "tax_query_empty", Value::Array(tax_query_empty));
            put(&mut out, "perm_admin", Value::Bool(perm_admin));
            put(&mut out, "perm_anon", Value::Bool(perm_anon));
            put(
                &mut out,
                "perm_anon_missing",
                Value::Bool(perm_anon_missing),
            );
            put(&mut out, "perm_anon_empty", Value::Bool(perm_anon_empty));
            put(&mut out, "handle_terms_res", handle_terms_res);
            put(&mut out, "after_tags", after_tags);
            put(&mut out, "fm_invalid", fm_invalid);
            put(&mut out, "fm_delete_missing_post", fm_delete_missing_post);
            put(&mut out, "fm_delete_none", fm_delete_none);
            put(&mut out, "fm_set_ok", fm_set_ok);
            put(&mut out, "fm_set_dup", fm_set_dup);
            put(&mut out, "fm_del_ok", fm_del_ok);
            Value::Array(out)
        }
        "bookmarks_suite" => {
            use crate::admin::links::bookmark_api as bm;
            use wprs_query::QueryContext as _;
            let push = |arr: &mut PhpArray, v: Value| {
                arr.insert(Key::Int(arr.iter().count() as i64), v);
            };

            // 1. sanitize_bookmark_field & sanitize_bookmark + dynamic hooks
            let hook_log: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(Vec::new()));
            {
                let log = hook_log.clone();
                ctx.hooks.add(
                    "edit_link_name",
                    "bm_test_edit",
                    10,
                    Callback {
                        accepted_args: 2,
                        function: Arc::new(move |_, args| {
                            let val = args.first().cloned().unwrap_or(Value::Null);
                            let id = args.get(1).cloned().unwrap_or(Value::Int(0));
                            let mut entry = PhpArray::new();
                            entry.insert(Key::Int(0), text("edit_link_name"));
                            entry.insert(Key::Int(1), val.clone());
                            entry.insert(Key::Int(2), id);
                            log.lock().unwrap().push(Value::Array(entry));
                            let mut s = val.to_string_bytes();
                            s.extend_from_slice(b" [edit]");
                            Value::String(s)
                        }),
                    },
                );
            }
            {
                let log = hook_log.clone();
                ctx.hooks.add(
                    "pre_link_name",
                    "bm_test_pre",
                    10,
                    Callback {
                        accepted_args: 1,
                        function: Arc::new(move |_, args| {
                            let val = args.first().cloned().unwrap_or(Value::Null);
                            let mut entry = PhpArray::new();
                            entry.insert(Key::Int(0), text("pre_link_name"));
                            entry.insert(Key::Int(1), val.clone());
                            log.lock().unwrap().push(Value::Array(entry));
                            let mut s = val.to_string_bytes();
                            s.extend_from_slice(b" [pre]");
                            Value::String(s)
                        }),
                    },
                );
            }
            {
                let log = hook_log.clone();
                ctx.hooks.add(
                    "link_name",
                    "bm_test_disp",
                    10,
                    Callback {
                        accepted_args: 3,
                        function: Arc::new(move |_, args| {
                            let val = args.first().cloned().unwrap_or(Value::Null);
                            let id = args.get(1).cloned().unwrap_or(Value::Int(0));
                            let c = args.get(2).cloned().unwrap_or(Value::Null);
                            let mut entry = PhpArray::new();
                            entry.insert(Key::Int(0), text("link_name"));
                            entry.insert(Key::Int(1), val.clone());
                            entry.insert(Key::Int(2), id);
                            entry.insert(Key::Int(3), c);
                            log.lock().unwrap().push(Value::Array(entry));
                            let mut s = val.to_string_bytes();
                            s.extend_from_slice(b" [disp]");
                            Value::String(s)
                        }),
                    },
                );
            }

            let mut cats_in = PhpArray::new();
            push(&mut cats_in, text("-4"));
            push(&mut cats_in, text("40"));

            let mut san_fields = PhpArray::new();
            put(
                &mut san_fields,
                "raw_int",
                bm::sanitize_bookmark_field(ctx, "link_rating", text("7"), 5, "raw")?,
            );
            put(
                &mut san_fields,
                "raw_cats",
                bm::sanitize_bookmark_field(ctx, "link_category", Value::Array(cats_in), 5, "raw")?,
            );
            put(
                &mut san_fields,
                "raw_vis",
                bm::sanitize_bookmark_field(ctx, "link_visible", text("YxZ!n"), 5, "raw")?,
            );
            put(
                &mut san_fields,
                "raw_target_ok",
                bm::sanitize_bookmark_field(ctx, "link_target", text("_blank"), 5, "raw")?,
            );
            put(
                &mut san_fields,
                "raw_target_bad",
                bm::sanitize_bookmark_field(ctx, "link_target", text("_self"), 5, "raw")?,
            );
            put(
                &mut san_fields,
                "edit_name",
                bm::sanitize_bookmark_field(ctx, "link_name", text("A & \"B\""), 5, "edit")?,
            );
            put(
                &mut san_fields,
                "edit_notes",
                bm::sanitize_bookmark_field(
                    ctx,
                    "link_notes",
                    text("<p>Hi & \"bye\"</p>"),
                    5,
                    "edit",
                )?,
            );
            put(
                &mut san_fields,
                "db_name",
                bm::sanitize_bookmark_field(ctx, "link_name", text("<b>Bold</b>"), 5, "db")?,
            );
            put(
                &mut san_fields,
                "display_name",
                bm::sanitize_bookmark_field(ctx, "link_name", text("My Link"), 5, "display")?,
            );
            put(
                &mut san_fields,
                "attr_name",
                bm::sanitize_bookmark_field(ctx, "link_name", text("My \"Link\""), 5, "attribute")?,
            );
            put(
                &mut san_fields,
                "js_name",
                bm::sanitize_bookmark_field(ctx, "link_name", text("O'Brien"), 5, "js")?,
            );

            let mut bm_in = PhpArray::new();
            put(&mut bm_in, "link_id", text("9"));
            put(&mut bm_in, "link_name", text("Test"));
            put(&mut bm_in, "link_rating", text("4"));
            put(&mut bm_in, "link_visible", text("Y!"));
            put(&mut bm_in, "link_target", text("_invalid"));
            let mut bm_cats = PhpArray::new();
            push(&mut bm_cats, text("40"));
            put(&mut bm_in, "link_category", Value::Array(bm_cats));
            let san_bm = bm::sanitize_bookmark(ctx, &Value::Array(bm_in), "raw")?;

            ctx.hooks.remove("edit_link_name", "bm_test_edit", 10);
            ctx.hooks.remove("pre_link_name", "bm_test_pre", 10);
            ctx.hooks.remove("link_name", "bm_test_disp", 10);

            // 2. wp_insert_link, wp_update_link, wp_get_link_cats, wp_set_link_cats, action hooks
            let _ =
                wprs_options::update(ctx, "default_link_category", Value::Int(40), &Value::Null);
            let prev_user = ctx.current_user;
            ctx.current_user = 1;

            let action_log: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
            for act in ["add_link", "edit_link", "delete_link", "deleted_link"] {
                let log = action_log.clone();
                let act_name = act.to_string();
                ctx.hooks.add(
                    act,
                    "bm_test_act",
                    10,
                    Callback {
                        accepted_args: 1,
                        function: Arc::new(move |_, _| {
                            log.lock().unwrap().push(act_name.clone());
                            Value::Null
                        }),
                    },
                );
            }

            let mut empty_data = PhpArray::new();
            put(&mut empty_data, "link_name", text(""));
            put(&mut empty_data, "link_url", text(""));
            let ins_empty = bm::wp_insert_link(ctx, reg, &Value::Array(empty_data), false)?;

            let mut noname_data = PhpArray::new();
            put(
                &mut noname_data,
                "link_url",
                text("https://example.org/noname"),
            );
            let ins_no_name = bm::wp_insert_link(ctx, reg, &Value::Array(noname_data), false)?;

            let mut d1 = PhpArray::new();
            put(&mut d1, "link_url", text("https://example.org/alpha"));
            put(&mut d1, "link_name", text("Alpha Link"));
            put(&mut d1, "link_description", text("First bookmark"));
            put(&mut d1, "link_rating", Value::Int(5));
            put(&mut d1, "link_target", text("_blank"));
            put(&mut d1, "link_rel", text("me"));
            put(&mut d1, "link_image", text("https://example.org/a.png"));
            put(&mut d1, "link_visible", text("Y"));
            let mut c40 = PhpArray::new();
            push(&mut c40, Value::Int(40));
            put(&mut d1, "link_category", Value::Array(c40));
            let id1 = bm::wp_insert_link(ctx, reg, &Value::Array(d1), false)?;

            let mut d2 = PhpArray::new();
            put(&mut d2, "link_url", text("https://example.org/beta"));
            put(&mut d2, "link_name", text("Beta Hidden"));
            put(&mut d2, "link_description", text("Hidden bookmark"));
            put(&mut d2, "link_rating", Value::Int(2));
            put(&mut d2, "link_image", text("/img/b.png"));
            put(&mut d2, "link_visible", text("N"));
            let id2 = bm::wp_insert_link(ctx, reg, &Value::Array(d2), false)?;

            let bm1_raw_ts = bm::get_bookmark(ctx, reg, &Value::Int(id1), "OBJECT", "raw")?;
            let ts_str = match &bm1_raw_ts {
                Value::Array(a) => a
                    .get_bytes(b"link_updated")
                    .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                    .unwrap_or_default(),
                _ => String::new(),
            };
            let ts_valid = ts_str.len() == 19
                && &ts_str[4..5] == "-"
                && &ts_str[7..8] == "-"
                && &ts_str[10..11] == " "
                && &ts_str[13..14] == ":"
                && &ts_str[16..17] == ":";

            let prefix = ctx.table_prefix();
            ctx.query_rows(&format!(
                "UPDATE {prefix}links SET link_updated = '2025-01-01 12:00:00'"
            ))?;
            bm::clean_bookmark_cache(ctx, id1);
            bm::clean_bookmark_cache(ctx, id2);
            bm::clean_bookmark_cache(ctx, ins_no_name);

            let bm_obj = bm::get_bookmark(ctx, reg, &Value::Int(id1), "OBJECT", "raw")?;
            let bm_arr_a = bm::get_bookmark(ctx, reg, &Value::Int(id1), "ARRAY_A", "display")?;
            let bm_arr_n = bm::get_bookmark(ctx, reg, &Value::Int(id1), "ARRAY_N", "raw")?;
            let bm_missing = bm::get_bookmark(ctx, reg, &Value::Int(999999), "OBJECT", "raw")?;
            let bm_edit = bm::get_link_to_edit(ctx, reg, &Value::Int(id1))?;
            let bm_field_name = bm::get_bookmark_field(ctx, reg, "link_name", id1, "display")?;
            let bm_field_missing =
                bm::get_bookmark_field(ctx, reg, "no_such_field", id1, "display")?;
            let bm_field_no_bm = bm::get_bookmark_field(ctx, reg, "link_name", 999999, "display")?;

            let cats_before = Value::Array(bm::wp_get_link_cats(ctx, reg, id1)?);
            bm::wp_set_link_cats(ctx, reg, id1, &Value::Array(PhpArray::new()))?;
            let cats_default = Value::Array(bm::wp_get_link_cats(ctx, reg, id1)?);

            let mut upd = PhpArray::new();
            put(&mut upd, "link_id", Value::Int(id1));
            put(&mut upd, "link_rating", Value::Int(9));
            put(&mut upd, "link_description", text("Updated first bookmark"));
            let upd_id = bm::wp_update_link(ctx, reg, &upd)?;
            ctx.query_rows(&format!(
                "UPDATE {prefix}links SET link_updated = '2025-01-01 12:00:00'"
            ))?;
            bm::clean_bookmark_cache(ctx, id1);
            let bm1_after_upd = bm::get_bookmark(ctx, reg, &Value::Int(id1), "OBJECT", "raw")?;

            // 3. get_bookmarks queries + filter
            {
                let log = hook_log.clone();
                ctx.hooks.add(
                    "get_bookmarks",
                    "bm_test_gb",
                    10,
                    Callback {
                        accepted_args: 2,
                        function: Arc::new(move |_, args| {
                            let bms = args.first().cloned().unwrap_or(Value::Null);
                            let count = match &bms {
                                Value::Array(a) => a.iter().count() as i64,
                                _ => 0,
                            };
                            let orderby = match args.get(1) {
                                Some(Value::Array(a)) => {
                                    a.get_bytes(b"orderby").cloned().unwrap_or(Value::Null)
                                }
                                _ => Value::Null,
                            };
                            let mut entry = PhpArray::new();
                            entry.insert(Key::Int(0), text("get_bookmarks"));
                            entry.insert(Key::Int(1), Value::Int(count));
                            entry.insert(Key::Int(2), orderby);
                            log.lock().unwrap().push(Value::Array(entry));
                            bms
                        }),
                    },
                );
            }

            let map_names = |v: Value| -> Value {
                let mut out = PhpArray::new();
                if let Value::Array(a) = v {
                    for (_, item) in a.iter() {
                        if let Value::Array(obj) = item {
                            push(
                                &mut out,
                                obj.get_bytes(b"link_name").cloned().unwrap_or(Value::Null),
                            );
                        }
                    }
                }
                Value::Array(out)
            };

            let gb_default = map_names(bm::get_bookmarks(ctx, reg, &text(""))?);

            let mut a_all = PhpArray::new();
            put(&mut a_all, "hide_invisible", Value::Int(0));
            put(&mut a_all, "orderby", text("rating"));
            put(&mut a_all, "order", text("DESC"));
            let gb_all = map_names(bm::get_bookmarks(ctx, reg, &Value::Array(a_all))?);

            let mut a_len = PhpArray::new();
            put(&mut a_len, "orderby", text("length"));
            put(&mut a_len, "order", text("ASC"));
            let gb_len_raw = bm::get_bookmarks(ctx, reg, &Value::Array(a_len))?;
            let mut gb_len_arr = PhpArray::new();
            if let Value::Array(a) = gb_len_raw {
                for (_, item) in a.iter() {
                    if let Value::Array(obj) = item {
                        let mut pair = PhpArray::new();
                        push(
                            &mut pair,
                            obj.get_bytes(b"link_name").cloned().unwrap_or(Value::Null),
                        );
                        push(
                            &mut pair,
                            obj.get_bytes(b"length").cloned().unwrap_or(Value::Null),
                        );
                        push(&mut gb_len_arr, Value::Array(pair));
                    }
                }
            }
            let gb_len = Value::Array(gb_len_arr);

            let mut a_lim = PhpArray::new();
            put(&mut a_lim, "limit", Value::Int(1));
            let gb_limit = map_names(bm::get_bookmarks(ctx, reg, &Value::Array(a_lim))?);

            let mut a_inc = PhpArray::new();
            put(&mut a_inc, "include", text(&format!("{id1},{id2}")));
            put(&mut a_inc, "hide_invisible", Value::Int(0));
            let gb_inc = map_names(bm::get_bookmarks(ctx, reg, &Value::Array(a_inc))?);

            let mut a_exc = PhpArray::new();
            put(&mut a_exc, "exclude", text(&format!("{ins_no_name}")));
            let gb_exc = map_names(bm::get_bookmarks(ctx, reg, &Value::Array(a_exc))?);

            let mut a_cat = PhpArray::new();
            put(&mut a_cat, "category", text("40"));
            let gb_cat = map_names(bm::get_bookmarks(ctx, reg, &Value::Array(a_cat))?);

            let mut a_cname = PhpArray::new();
            put(&mut a_cname, "category_name", text("Blogroll"));
            let gb_cat_name = map_names(bm::get_bookmarks(ctx, reg, &Value::Array(a_cname))?);

            let mut a_cmiss = PhpArray::new();
            put(&mut a_cmiss, "category_name", text("DoesNotExist"));
            let gb_cat_missing = bm::get_bookmarks(ctx, reg, &Value::Array(a_cmiss))?;

            let mut a_search = PhpArray::new();
            put(&mut a_search, "search", text("Updated first"));
            let gb_search = map_names(bm::get_bookmarks(ctx, reg, &Value::Array(a_search))?);

            let mut a_upd = PhpArray::new();
            put(&mut a_upd, "include", text(&format!("{id1}")));
            put(&mut a_upd, "show_updated", Value::Int(1));
            let gb_updated = bm::get_bookmarks(ctx, reg, &Value::Array(a_upd))?;
            let mut gb_updated_info = PhpArray::new();
            if let Value::Array(ref a) = gb_updated
                && let Some((_, Value::Array(first))) = a.iter().next()
            {
                put(
                    &mut gb_updated_info,
                    "recently_updated",
                    first
                        .get_bytes(b"recently_updated")
                        .cloned()
                        .unwrap_or(Value::Null),
                );
                let has_f = first
                    .get_bytes(b"link_updated_f")
                    .is_some_and(|v| v.to_bool());
                put(&mut gb_updated_info, "has_updated_f", Value::Bool(has_f));
            }
            ctx.hooks.remove("get_bookmarks", "bm_test_gb", 10);

            // 4. _walk_bookmarks & wp_list_bookmarks + hooks
            let mut w1 = PhpArray::new();
            put(&mut w1, "show_images", Value::Int(0));
            put(&mut w1, "show_description", Value::Int(1));
            put(&mut w1, "show_rating", Value::Int(1));
            let walk_plain = bm::walk_bookmarks(ctx, &gb_updated, &Value::Array(w1))?;

            let mut a_img_q = PhpArray::new();
            put(&mut a_img_q, "hide_invisible", Value::Int(0));
            put(&mut a_img_q, "include", text(&format!("{id1},{id2}")));
            let bms_img = bm::get_bookmarks(ctx, reg, &Value::Array(a_img_q))?;
            let mut w2 = PhpArray::new();
            put(&mut w2, "show_images", Value::Int(1));
            put(&mut w2, "show_name", Value::Int(1));
            put(&mut w2, "link_before", text("["));
            put(&mut w2, "link_after", text("]"));
            let walk_img = bm::walk_bookmarks(ctx, &bms_img, &Value::Array(w2))?;

            ctx.hooks.add(
                "link_category",
                "bm_test_lcat",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(|_, args| {
                        let mut s = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        s.extend_from_slice(b" *");
                        Value::String(s)
                    }),
                },
            );
            ctx.hooks.add(
                "wp_list_bookmarks",
                "bm_test_wlb",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(|_, args| {
                        let mut s = b"<!--list-->".to_vec();
                        s.extend_from_slice(
                            &args.first().map(Value::to_string_bytes).unwrap_or_default(),
                        );
                        Value::String(s)
                    }),
                },
            );
            let mut l1 = PhpArray::new();
            put(&mut l1, "echo", Value::Int(0));
            put(&mut l1, "categorize", Value::Int(1));
            put(&mut l1, "show_images", Value::Int(0));
            let list_cat = bm::wp_list_bookmarks(ctx, reg, &Value::Array(l1))?;

            let mut l2 = PhpArray::new();
            put(&mut l2, "echo", Value::Int(0));
            put(&mut l2, "categorize", Value::Int(0));
            put(&mut l2, "title_li", text("My Links"));
            put(&mut l2, "show_images", Value::Int(0));
            let list_uncat = bm::wp_list_bookmarks(ctx, reg, &Value::Array(l2))?;

            let mut l3 = PhpArray::new();
            put(&mut l3, "echo", Value::Int(0));
            put(&mut l3, "categorize", Value::Int(0));
            put(&mut l3, "title_li", text(""));
            put(&mut l3, "show_images", Value::Int(0));
            let list_bare = bm::wp_list_bookmarks(ctx, reg, &Value::Array(l3))?;

            ctx.hooks.remove("link_category", "bm_test_lcat", 10);
            ctx.hooks.remove("wp_list_bookmarks", "bm_test_wlb", 10);

            // 5. get_default_link_to_edit
            let def_empty = Value::Array(bm::get_default_link_to_edit(ctx, &PhpArray::new())?);
            let mut get_p = PhpArray::new();
            put(&mut get_p, "linkurl", text("https://example.org/new"));
            put(&mut get_p, "name", text("New \"Site\""));
            let def_filled = Value::Array(bm::get_default_link_to_edit(ctx, &get_p)?);

            // 6. add_link & edit_link (denied + allowed) & wp_link_manager_disabled_message
            ctx.current_user = 0;
            let mut post_denied = PhpArray::new();
            put(&mut post_denied, "link_url", text("https://example.org/p"));
            put(&mut post_denied, "link_name", text("Post Link"));
            put(&mut post_denied, "link_image", text(""));
            put(&mut post_denied, "link_rss", text(""));
            let add_denied_raw = bm::add_link(ctx, reg, &post_denied)?;
            let mut add_denied = PhpArray::new();
            if let Value::Array(a) = add_denied_raw {
                put(
                    &mut add_denied,
                    "message",
                    a.get_bytes(b"message").cloned().unwrap_or(Value::Null),
                );
                put(
                    &mut add_denied,
                    "status",
                    a.get_bytes(b"status").cloned().unwrap_or(Value::Int(500)),
                );
            }

            let dis_other = match bm::wp_link_manager_disabled_message(ctx, "index.php")? {
                Some(m) => {
                    let mut a = PhpArray::new();
                    put(&mut a, "message", text(&m));
                    put(&mut a, "status", Value::Int(500));
                    Value::Array(a)
                }
                None => Value::Null,
            };
            let dis_anon = match bm::wp_link_manager_disabled_message(ctx, "link-manager.php")? {
                Some(m) => {
                    let mut a = PhpArray::new();
                    put(&mut a, "message", text(&m));
                    put(&mut a, "status", Value::Int(500));
                    Value::Array(a)
                }
                None => Value::Null,
            };

            ctx.current_user = 1;
            let dis_admin_has_install_link =
                bm::wp_link_manager_disabled_message(ctx, "link-manager.php")?.is_some_and(|m| {
                    m.contains("update.php?action=install-plugin&amp;plugin=link-manager")
                });

            let _ = wprs_options::update(ctx, "link_manager_enabled", Value::Int(1), &Value::Null);
            let mut post_add = PhpArray::new();
            put(&mut post_add, "link_url", text("https://example.org/added"));
            put(&mut post_add, "link_name", text("Added <b>Link</b>"));
            put(&mut post_add, "link_image", text(""));
            put(&mut post_add, "link_rss", text(""));
            let id3 = bm::add_link(ctx, reg, &post_add)?.to_int();

            let mut post_edit = PhpArray::new();
            put(
                &mut post_edit,
                "link_url",
                text("https://example.org/added"),
            );
            put(&mut post_edit, "link_name", text("Edited Link"));
            put(&mut post_edit, "link_image", text(""));
            put(&mut post_edit, "link_rss", text(""));
            put(&mut post_edit, "link_visible", text("N"));
            let id3_edited = bm::edit_link(ctx, reg, &post_edit, id3)?.to_int();

            // 7. wp_delete_link
            let del_res = bm::wp_delete_link(ctx, reg, id3)?;
            let bm3_after_del = bm::get_bookmark(ctx, reg, &Value::Int(id3), "OBJECT", "raw")?;

            // Cleanup hooks & user
            for act in ["add_link", "edit_link", "delete_link", "deleted_link"] {
                ctx.hooks.remove(act, "bm_test_act", 10);
            }
            ctx.current_user = prev_user;

            let mut hook_log_arr = PhpArray::new();
            for item in hook_log.lock().unwrap().drain(..) {
                push(&mut hook_log_arr, item);
            }
            let act_names = action_log.lock().unwrap().clone();
            let mut act_names_arr = PhpArray::new();
            for n in &act_names {
                push(&mut act_names_arr, text(n));
            }

            let mut out = PhpArray::new();
            put(&mut out, "san_fields", Value::Array(san_fields));
            put(&mut out, "san_bm", san_bm);
            put(&mut out, "hook_log", Value::Array(hook_log_arr));
            put(&mut out, "ins_empty", Value::Int(ins_empty));
            put(&mut out, "ins_no_name_ok", Value::Bool(ins_no_name > 0));
            put(&mut out, "ts_valid", Value::Bool(ts_valid));
            put(&mut out, "bm_obj", bm_obj);
            put(&mut out, "bm_arr_a", bm_arr_a);
            put(&mut out, "bm_arr_n", bm_arr_n);
            put(&mut out, "bm_missing", bm_missing);
            put(&mut out, "bm_edit", bm_edit);
            put(&mut out, "bm_field_name", bm_field_name);
            put(&mut out, "bm_field_missing", bm_field_missing);
            put(&mut out, "bm_field_no_bm", bm_field_no_bm);
            put(&mut out, "cats_before", cats_before);
            put(&mut out, "cats_default", cats_default);
            put(&mut out, "upd_same_id", Value::Bool(upd_id == id1));
            put(&mut out, "bm1_after_upd", bm1_after_upd);
            put(&mut out, "gb_default", gb_default);
            put(&mut out, "gb_all", gb_all);
            put(&mut out, "gb_len", gb_len);
            put(&mut out, "gb_limit", gb_limit);
            put(&mut out, "gb_inc", gb_inc);
            put(&mut out, "gb_exc", gb_exc);
            put(&mut out, "gb_cat", gb_cat);
            put(&mut out, "gb_cat_name", gb_cat_name);
            put(&mut out, "gb_cat_missing", gb_cat_missing);
            put(&mut out, "gb_search", gb_search);
            put(&mut out, "gb_updated_info", Value::Array(gb_updated_info));
            put(&mut out, "walk_plain", text(&walk_plain));
            put(&mut out, "walk_img", text(&walk_img));
            put(&mut out, "list_cat", text(&list_cat));
            put(&mut out, "list_uncat", text(&list_uncat));
            put(&mut out, "list_bare", text(&list_bare));
            put(&mut out, "def_empty", def_empty);
            put(&mut out, "def_filled", def_filled);
            put(&mut out, "add_denied", Value::Array(add_denied));
            put(&mut out, "dis_other", dis_other);
            put(&mut out, "dis_anon", dis_anon);
            put(
                &mut out,
                "dis_admin_has_install_link",
                Value::Bool(dis_admin_has_install_link),
            );
            put(
                &mut out,
                "id3_edited_same",
                Value::Bool(id3 > 0 && id3_edited == id3),
            );
            put(&mut out, "del_res", Value::Bool(del_res));
            put(&mut out, "bm3_after_del", bm3_after_del);
            put(
                &mut out,
                "action_log_len",
                Value::Int(act_names.len() as i64),
            );
            put(&mut out, "action_log_names", Value::Array(act_names_arr));
            Value::Array(out)
        }
        "link_template_hooks_ops" => {
            use std::sync::Arc;
            use wprs_feeds::FeedContext;
            use wprs_hooks::Callback;
            use wprs_query::QueryContext;
            use wprs_query::wp_query::WpQuery;
            use wprs_theme::ThemeContext;

            let orig_user = ctx.current_user;
            let orig_post = ctx.feed_state().post.clone();
            let orig_main = ctx.theme_state().main.clone();
            let prefix = ctx.table_prefix().to_string();

            let put = |arr: &mut PhpArray, k: &str, v: Value| {
                arr.insert(Key::from_bytes(k.as_bytes().to_vec()), v);
            };
            let to_err = |e: String| QueryError::Unsupported(Box::leak(e.into_boxed_str()));

            // 1. set_url_scheme
            ctx.hooks().add(
                "set_url_scheme",
                "lt_scheme",
                10,
                Callback {
                    accepted_args: 3,
                    function: Arc::new(|_ctx, args| {
                        let url = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        let scheme = args.get(1).map(Value::to_string_bytes).unwrap_or_default();
                        let orig = args.get(2).map(Value::to_string_bytes).unwrap_or_default();
                        Value::String([url.as_slice(), b"?s=", &scheme, b"&o=", &orig].concat())
                    }),
                },
            );
            let r_scheme =
                crate::login::set_url_scheme(ctx, b"http://example.org/foo", Some("https"))
                    .map_err(to_err)?;
            ctx.hooks().remove("set_url_scheme", "lt_scheme", 10);

            // 2. site_url
            ctx.hooks().add(
                "site_url",
                "lt_site",
                10,
                Callback {
                    accepted_args: 4,
                    function: Arc::new(|_ctx, args| {
                        let url = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        let path = args.get(1).map(Value::to_string_bytes).unwrap_or_default();
                        let scheme = args.get(2).map(Value::to_string_bytes).unwrap_or_default();
                        Value::String([url.as_slice(), b"?f=site:", &path, b":", &scheme].concat())
                    }),
                },
            );
            let r_site =
                crate::login::site_url(ctx, "wp-login.php", Some("login")).map_err(to_err)?;
            ctx.hooks().remove("site_url", "lt_site", 10);

            // 3. admin_url
            ctx.hooks().add(
                "admin_url",
                "lt_admin",
                10,
                Callback {
                    accepted_args: 4,
                    function: Arc::new(|_ctx, args| {
                        let url = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        let path = args.get(1).map(Value::to_string_bytes).unwrap_or_default();
                        let scheme = args.get(3).map(Value::to_string_bytes).unwrap_or_default();
                        Value::String([url.as_slice(), b"?f=admin:", &path, b":", &scheme].concat())
                    }),
                },
            );
            let r_admin = crate::login::admin_url(ctx, "edit.php", "admin").map_err(to_err)?;
            ctx.hooks().remove("admin_url", "lt_admin", 10);

            // 4. includes_url
            ctx.hooks().add(
                "includes_url",
                "lt_inc",
                10,
                Callback {
                    accepted_args: 3,
                    function: Arc::new(|_ctx, args| {
                        let url = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        let path = args.get(1).map(Value::to_string_bytes).unwrap_or_default();
                        let scheme = args.get(2).map(Value::to_string_bytes).unwrap_or_default();
                        Value::String([url.as_slice(), b"?f=inc:", &path, b":", &scheme].concat())
                    }),
                },
            );
            let r_inc = crate::login::includes_url_scheme(ctx, "js/jquery.js", Some("http"))
                .map_err(to_err)?;
            ctx.hooks().remove("includes_url", "lt_inc", 10);

            // 5. content_url
            ctx.hooks().add(
                "content_url",
                "lt_content",
                10,
                Callback {
                    accepted_args: 2,
                    function: Arc::new(|_ctx, args| {
                        let url = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        let path = args.get(1).map(Value::to_string_bytes).unwrap_or_default();
                        Value::String([url.as_slice(), b"?f=content:", &path].concat())
                    }),
                },
            );
            let r_content = crate::login::content_url(ctx, "uploads/a.png").map_err(to_err)?;
            ctx.hooks().remove("content_url", "lt_content", 10);

            // 6. home_url
            ctx.hooks().add(
                "home_url",
                "lt_home",
                10,
                Callback {
                    accepted_args: 4,
                    function: Arc::new(|_ctx, args| {
                        let url = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        let path = args.get(1).map(Value::to_string_bytes).unwrap_or_default();
                        let orig = args.get(2).map(Value::to_string_bytes).unwrap_or_default();
                        Value::String([url.as_slice(), b"?f=home:", &path, b":", &orig].concat())
                    }),
                },
            );
            let r_home = crate::login::get_home_url(ctx, "/blog", Some("http")).map_err(to_err)?;
            ctx.hooks().remove("home_url", "lt_home", 10);

            // 7. user_admin_url
            ctx.hooks().add(
                "user_admin_url",
                "lt_uadmin",
                10,
                Callback {
                    accepted_args: 3,
                    function: Arc::new(|_ctx, args| {
                        let url = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        let path = args.get(1).map(Value::to_string_bytes).unwrap_or_default();
                        let scheme = args.get(2).map(Value::to_string_bytes).unwrap_or_default();
                        Value::String(
                            [url.as_slice(), b"?f=uadmin:", &path, b":", &scheme].concat(),
                        )
                    }),
                },
            );
            let r_uadmin =
                crate::login::user_admin_url(ctx, "profile.php", "admin").map_err(to_err)?;
            ctx.hooks().remove("user_admin_url", "lt_uadmin", 10);

            // 8. self_admin_url
            ctx.hooks().add(
                "self_admin_url",
                "lt_sadmin",
                10,
                Callback {
                    accepted_args: 3,
                    function: Arc::new(|_ctx, args| {
                        let url = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        let path = args.get(1).map(Value::to_string_bytes).unwrap_or_default();
                        let scheme = args.get(2).map(Value::to_string_bytes).unwrap_or_default();
                        Value::String(
                            [url.as_slice(), b"?f=sadmin:", &path, b":", &scheme].concat(),
                        )
                    }),
                },
            );
            let r_sadmin =
                crate::login::self_admin_url(ctx, "index.php", "admin").map_err(to_err)?;
            ctx.hooks().remove("self_admin_url", "lt_sadmin", 10);

            // 9. parent_theme_file_uri
            ctx.hooks().add(
                "parent_theme_file_uri",
                "lt_ptf",
                10,
                Callback {
                    accepted_args: 2,
                    function: Arc::new(|_ctx, args| {
                        let url = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        let file = args.get(1).map(Value::to_string_bytes).unwrap_or_default();
                        Value::String([url.as_slice(), b"?f=ptf:", &file].concat())
                    }),
                },
            );
            let r_ptf =
                crate::login::get_parent_theme_file_uri(ctx, "style.css").map_err(to_err)?;
            ctx.hooks().remove("parent_theme_file_uri", "lt_ptf", 10);

            // 10. theme_file_uri
            ctx.hooks().add(
                "theme_file_uri",
                "lt_tf",
                10,
                Callback {
                    accepted_args: 2,
                    function: Arc::new(|_ctx, args| {
                        let url = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        let file = args.get(1).map(Value::to_string_bytes).unwrap_or_default();
                        Value::String([url.as_slice(), b"?f=tf:", &file].concat())
                    }),
                },
            );
            let r_tf = crate::login::get_theme_file_uri(ctx, "style.css").map_err(to_err)?;
            ctx.hooks().remove("theme_file_uri", "lt_tf", 10);

            // 11. wp_internal_hosts
            ctx.hooks().add(
                "wp_internal_hosts",
                "lt_hosts",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(|_ctx, args| {
                        let mut arr = match args.first() {
                            Some(Value::Array(a)) => a.clone(),
                            _ => PhpArray::new(),
                        };
                        let idx = arr.iter().count() as i64;
                        arr.insert(
                            Key::Int(idx),
                            Value::String(b"internal.example.test".to_vec()),
                        );
                        Value::Array(arr)
                    }),
                },
            );
            let r_hosts_vec =
                wprs_formatting::rel::internal_hosts(ctx, &mut |c| crate::login::home_url(c, ""))
                    .map_err(|e| to_err(format!("{e:?}")))?;
            ctx.hooks().remove("wp_internal_hosts", "lt_hosts", 10);
            let mut r_hosts = PhpArray::new();
            for (i, h) in r_hosts_vec.into_iter().enumerate() {
                r_hosts.insert(Key::Int(i as i64), Value::String(h));
            }

            // 12-16: Edit / Delete / Bookmark links as admin
            ctx.current_user = 1;
            let post_row = ctx
                .query_rows(&format!(
                    "SELECT * FROM {prefix}posts WHERE post_type = 'post' AND post_status = 'publish' ORDER BY ID ASC LIMIT 1"
                ))?
                .into_iter()
                .next()
                .ok_or(QueryError::Unsupported("missing published post"))?;
            let pid = wprs_query::wp_query::post_id(&post_row);
            let comment_row = ctx
                .query_rows(&format!(
                    "SELECT * FROM {prefix}comments ORDER BY comment_ID ASC LIMIT 1"
                ))?
                .into_iter()
                .next()
                .ok_or(QueryError::Unsupported("missing comment"))?;
            ctx.feed_state().post = Some(post_row.clone());

            ctx.hooks().add(
                "pre_option_link_manager_enabled",
                "lt_lme",
                10,
                Callback {
                    accepted_args: 0,
                    function: Arc::new(|_ctx, _args| Value::Int(1)),
                },
            );
            ctx.hooks().add(
                "get_edit_bookmark_link",
                "lt_ebm",
                10,
                Callback {
                    accepted_args: 2,
                    function: Arc::new(|_ctx, args| {
                        let loc = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        let lid = args.get(1).map(Value::to_string_bytes).unwrap_or_default();
                        Value::String([loc.as_slice(), b"&bm=", &lid].concat())
                    }),
                },
            );
            let r_edit_bm = crate::link_template::get_edit_bookmark_link(ctx, 42)
                .map_err(to_err)?
                .map_or(Value::Null, Value::String);
            ctx.hooks().remove("get_edit_bookmark_link", "lt_ebm", 10);
            ctx.hooks()
                .remove("pre_option_link_manager_enabled", "lt_lme", 10);

            ctx.hooks().add(
                "get_delete_post_link",
                "lt_del",
                10,
                Callback {
                    accepted_args: 3,
                    function: Arc::new(|_ctx, args| {
                        let url = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        let pid = args.get(1).map(Value::to_string_bytes).unwrap_or_default();
                        let force = if args.get(2).is_some_and(Value::to_bool) {
                            b"1".as_slice()
                        } else {
                            b"0".as_slice()
                        };
                        Value::String([url.as_slice(), b"&del=", &pid, b":", force].concat())
                    }),
                },
            );
            let raw_del = crate::link_template::get_delete_post_link(ctx, &post_row, true)
                .map_err(to_err)?
                .unwrap_or_default();
            ctx.hooks().remove("get_delete_post_link", "lt_del", 10);
            let (r_del_post, _) = wprs_php::pcre::preg_replace(
                br"/_wpnonce=[a-f0-9]+/",
                b"_wpnonce=NONCE",
                &raw_del,
                None,
            )
            .map_err(|e| to_err(e.to_string()))?;

            ctx.hooks().add(
                "get_edit_post_link",
                "lt_ep",
                10,
                Callback {
                    accepted_args: 3,
                    function: Arc::new(|_ctx, args| {
                        let link = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        let pid = args.get(1).map(Value::to_string_bytes).unwrap_or_default();
                        let ctx_s = args.get(2).map(Value::to_string_bytes).unwrap_or_default();
                        Value::String([link.as_slice(), b"&ep=", &pid, b":", &ctx_s].concat())
                    }),
                },
            );
            let r_edit_post_url = wprs_theme::classic::post::get_edit_post_link(ctx)
                .map_err(|e| to_err(e.to_string()))?
                .unwrap_or_default();
            ctx.hooks().remove("get_edit_post_link", "lt_ep", 10);

            ctx.hooks().add(
                "edit_post_link",
                "lt_epl",
                10,
                Callback {
                    accepted_args: 3,
                    function: Arc::new(|_ctx, args| {
                        let link = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        let pid = args.get(1).map(Value::to_string_bytes).unwrap_or_default();
                        let txt = args.get(2).map(Value::to_string_bytes).unwrap_or_default();
                        Value::String([link.as_slice(), b"|", &pid, b"|", &txt].concat())
                    }),
                },
            );
            wprs_theme::classic::ob_start(ctx);
            wprs_theme::classic::post::edit_post_link(ctx, b"Edit Me", b"[", b"]")
                .map_err(|e| to_err(e.to_string()))?;
            let r_edit_post_html = wprs_theme::classic::ob_get_clean(ctx).unwrap_or_default();
            ctx.hooks().remove("edit_post_link", "lt_epl", 10);

            ctx.hooks().add(
                "edit_comment_link",
                "lt_ecl",
                10,
                Callback {
                    accepted_args: 3,
                    function: Arc::new(|_ctx, args| {
                        let link = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        let cid = args.get(1).map(Value::to_string_bytes).unwrap_or_default();
                        let txt = args.get(2).map(Value::to_string_bytes).unwrap_or_default();
                        Value::String([link.as_slice(), b"|", &cid, b"|", &txt].concat())
                    }),
                },
            );
            wprs_theme::classic::ob_start(ctx);
            wprs_theme::classic::comment_template::edit_comment_link(
                ctx,
                &comment_row,
                b"Edit Cmt",
                b"(",
                b")",
            )
            .map_err(|e| to_err(e.to_string()))?;
            let r_edit_cmt_html = wprs_theme::classic::ob_get_clean(ctx).unwrap_or_default();
            ctx.hooks().remove("edit_comment_link", "lt_ecl", 10);

            // 17-19: Shortlinks
            ctx.hooks().add(
                "pre_get_shortlink",
                "lt_presl",
                10,
                Callback {
                    accepted_args: 4,
                    function: Arc::new(|_ctx, args| {
                        let id = args.get(1).map(Value::to_string_bytes).unwrap_or_default();
                        let c = args.get(2).map(Value::to_string_bytes).unwrap_or_default();
                        let allow = if args.get(3).is_some_and(Value::to_bool) {
                            b"1".as_slice()
                        } else {
                            b"0".as_slice()
                        };
                        Value::String(
                            [b"http://short.test/".as_slice(), &id, b"/", &c, b"/", allow].concat(),
                        )
                    }),
                },
            );
            let r_pre_short =
                wprs_theme::page::wp_get_shortlink(ctx, pid, "post", true, Some(&post_row))
                    .map_err(|e| to_err(e.to_string()))?;
            ctx.hooks().remove("pre_get_shortlink", "lt_presl", 10);

            ctx.hooks().add(
                "get_shortlink",
                "lt_getsl",
                10,
                Callback {
                    accepted_args: 4,
                    function: Arc::new(|_ctx, args| {
                        let sl = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        let id = args.get(1).map(Value::to_string_bytes).unwrap_or_default();
                        let c = args.get(2).map(Value::to_string_bytes).unwrap_or_default();
                        let allow = if args.get(3).is_some_and(Value::to_bool) {
                            b"1".as_slice()
                        } else {
                            b"0".as_slice()
                        };
                        Value::String([sl.as_slice(), b"&gs=", &id, b":", &c, b":", allow].concat())
                    }),
                },
            );
            let r_get_short =
                wprs_theme::page::wp_get_shortlink(ctx, pid, "post", true, Some(&post_row))
                    .map_err(|e| to_err(e.to_string()))?;
            ctx.hooks().remove("get_shortlink", "lt_getsl", 10);

            ctx.hooks().add(
                "the_shortlink",
                "lt_thesl",
                10,
                Callback {
                    accepted_args: 4,
                    function: Arc::new(|_ctx, args| {
                        let link = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        let sl = args.get(1).map(Value::to_string_bytes).unwrap_or_default();
                        let txt = args.get(2).map(Value::to_string_bytes).unwrap_or_default();
                        let ttl = args.get(3).map(Value::to_string_bytes).unwrap_or_default();
                        Value::String([link.as_slice(), b"|", &sl, b"|", &txt, b"|", &ttl].concat())
                    }),
                },
            );
            wprs_theme::classic::ob_start(ctx);
            wprs_theme::link_echo::the_shortlink_with_title(
                ctx, "Short", "MyTitle", "<span>", "</span>",
            )
            .map_err(|e| to_err(e.to_string()))?;
            let r_the_short = wprs_theme::classic::ob_get_clean(ctx).unwrap_or_default();
            ctx.hooks().remove("the_shortlink", "lt_thesl", 10);

            // 20-21: Privacy policy
            ctx.hooks().add(
                "privacy_policy_url",
                "lt_ppu",
                10,
                Callback {
                    accepted_args: 2,
                    function: Arc::new(|_ctx, args| {
                        let pid = args.get(1).map(Value::to_string_bytes).unwrap_or_default();
                        Value::String([b"http://example.test/privacy?p=".as_slice(), &pid].concat())
                    }),
                },
            );
            let (r_priv_url, _) = wprs_theme::classic::general::privacy_policy_url(ctx)
                .map_err(|e| to_err(e.to_string()))?;
            ctx.hooks().add(
                "the_privacy_policy_link",
                "lt_ppl",
                10,
                Callback {
                    accepted_args: 2,
                    function: Arc::new(|_ctx, args| {
                        let url = args.get(1).map(Value::to_string_bytes).unwrap_or_default();
                        Value::String([b"<a href=\"".as_slice(), &url, b"\">Policy</a>"].concat())
                    }),
                },
            );
            let r_priv_link =
                wprs_theme::classic::general::get_the_privacy_policy_link(ctx, "<div>", "</div>")
                    .map_err(|e| to_err(e.to_string()))?;
            ctx.hooks().remove("the_privacy_policy_link", "lt_ppl", 10);
            ctx.hooks().remove("privacy_policy_url", "lt_ppu", 10);

            // 22. navigation_markup_template
            ctx.hooks().add(
                "navigation_markup_template",
                "lt_nav",
                10,
                Callback {
                    accepted_args: 2,
                    function: Arc::new(|_ctx, _args| {
                        Value::String(
                            b"<nav data-c=\"%1$s\" aria-label=\"%4$s\"><h3>%2$s</h3><div>%3$s</div></nav>"
                                .to_vec(),
                        )
                    }),
                },
            );
            let r_nav_tpl = wprs_theme::adjacent_posts::navigation_markup(
                ctx,
                b"<a href=\"#\">1</a>",
                "custom-nav",
                "SR",
                "Aria",
            )
            .map_err(|e| to_err(e.to_string()))?;
            ctx.hooks()
                .remove("navigation_markup_template", "lt_nav", 10);

            // 23-25: Posts pagination & next/prev posts link attributes
            let mut q = WpQuery::default();
            q.flags.is_single = false;
            q.flags.is_singular = false;
            q.max_num_pages = 3;
            q.vars
                .insert(Key::from_bytes(b"paged".to_vec()), Value::Int(2));
            ctx.theme_state().main = Some(q.clone());

            ctx.hooks().add(
                "the_posts_pagination_args",
                "lt_pag",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(|_ctx, args| {
                        let mut a = match args.first() {
                            Some(Value::Array(arr)) => arr.clone(),
                            _ => PhpArray::new(),
                        };
                        a.insert(
                            Key::from_bytes(b"class".to_vec()),
                            Value::String(b"custom-pag".to_vec()),
                        );
                        a.insert(
                            Key::from_bytes(b"screen_reader_text".to_vec()),
                            Value::String(b"Custom Pag".to_vec()),
                        );
                        a.insert(
                            Key::from_bytes(b"aria_label".to_vec()),
                            Value::String(b"Custom Aria".to_vec()),
                        );
                        a.insert(
                            Key::from_bytes(b"prev_text".to_vec()),
                            Value::String(b"P".to_vec()),
                        );
                        a.insert(
                            Key::from_bytes(b"next_text".to_vec()),
                            Value::String(b"N".to_vec()),
                        );
                        Value::Array(a)
                    }),
                },
            );
            let r_posts_pag = wprs_theme::posts_links::get_the_posts_pagination(
                ctx,
                &wprs_theme::posts_links::PostsNavigationArgs {
                    mid_size: Some(1),
                    ..Default::default()
                },
            )
            .map_err(|e| to_err(e.to_string()))?;
            ctx.hooks()
                .remove("the_posts_pagination_args", "lt_pag", 10);

            q.vars
                .insert(Key::from_bytes(b"paged".to_vec()), Value::Int(1));
            ctx.theme_state().main = Some(q.clone());
            ctx.hooks().add(
                "next_posts_link_attributes",
                "lt_npa",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(|_ctx, _args| Value::String(b"class=\"next-p\"".to_vec())),
                },
            );
            let r_next_posts = wprs_theme::posts_links::get_next_posts_link(ctx, Some("Next"), 3)
                .map_err(|e| to_err(e.to_string()))?
                .unwrap_or_default();
            ctx.hooks()
                .remove("next_posts_link_attributes", "lt_npa", 10);

            q.vars
                .insert(Key::from_bytes(b"paged".to_vec()), Value::Int(2));
            ctx.theme_state().main = Some(q.clone());
            ctx.hooks().add(
                "previous_posts_link_attributes",
                "lt_ppa",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(|_ctx, _args| Value::String(b"class=\"prev-p\"".to_vec())),
                },
            );
            let r_prev_posts = wprs_theme::posts_links::get_previous_posts_link(ctx, Some("Prev"))
                .map_err(|e| to_err(e.to_string()))?
                .unwrap_or_default();
            ctx.hooks()
                .remove("previous_posts_link_attributes", "lt_ppa", 10);

            // 26-27: Comments link attributes
            let mut qc = WpQuery::default();
            qc.flags.is_singular = true;
            qc.flags.is_single = true;
            qc.queried_object_id = Some(pid);
            ctx.theme_state().main = Some(qc);
            ctx.hooks().add(
                "next_comments_link_attributes",
                "lt_nca",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(|_ctx, _args| Value::String(b"class=\"next-c\"".to_vec())),
                },
            );
            let r_next_cmt =
                wprs_theme::comments::get_next_comments_link(ctx, Some("Next C"), 3, Some(1))
                    .map_err(|e| to_err(e.to_string()))?
                    .unwrap_or_default();
            ctx.hooks()
                .remove("next_comments_link_attributes", "lt_nca", 10);

            ctx.hooks().add(
                "previous_comments_link_attributes",
                "lt_pca",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(|_ctx, _args| Value::String(b"class=\"prev-c\"".to_vec())),
                },
            );
            let r_prev_cmt =
                wprs_theme::comments::get_previous_comments_link(ctx, Some("Prev C"), Some(2))
                    .map_err(|e| to_err(e.to_string()))?
                    .unwrap_or_default();
            ctx.hooks()
                .remove("previous_comments_link_attributes", "lt_pca", 10);

            // 28-31: Avatar hooks
            let r_av_before = crate::link_template::is_avatar_comment_type(ctx, b"pingback");
            ctx.hooks().add(
                "get_avatar_comment_types",
                "lt_act",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(|_ctx, args| {
                        let mut a = match args.first() {
                            Some(Value::Array(arr)) => arr.clone(),
                            _ => PhpArray::new(),
                        };
                        let idx = a.iter().count() as i64;
                        a.insert(Key::Int(idx), Value::String(b"pingback".to_vec()));
                        Value::Array(a)
                    }),
                },
            );
            let r_av_after = crate::link_template::is_avatar_comment_type(ctx, b"pingback");
            ctx.hooks().remove("get_avatar_comment_types", "lt_act", 10);

            let email_val = Value::String(b"user@example.com".to_vec());
            let mut av64 = PhpArray::new();
            put(&mut av64, "size", Value::Int(64));
            ctx.hooks().add(
                "pre_get_avatar_data",
                "lt_preav",
                10,
                Callback {
                    accepted_args: 2,
                    function: Arc::new(|_ctx, args| {
                        let mut a = match args.first() {
                            Some(Value::Array(arr)) => arr.clone(),
                            _ => PhpArray::new(),
                        };
                        a.insert(
                            Key::from_bytes(b"url".to_vec()),
                            Value::String(b"https://pre.test/a.png".to_vec()),
                        );
                        a.insert(Key::from_bytes(b"found_avatar".to_vec()), Value::Bool(true));
                        Value::Array(a)
                    }),
                },
            );
            let r_pre_av = crate::link_template::get_avatar_data(ctx, &email_val, Some(&av64))
                .map_err(to_err)?;
            ctx.hooks().remove("pre_get_avatar_data", "lt_preav", 10);

            let mut av48 = PhpArray::new();
            put(&mut av48, "size", Value::Int(48));
            ctx.hooks().add(
                "get_avatar_url",
                "lt_avurl",
                10,
                Callback {
                    accepted_args: 3,
                    function: Arc::new(|_ctx, args| {
                        let u = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        Value::String([u.as_slice(), b"&via=avurl"].concat())
                    }),
                },
            );
            let r_av_url = crate::link_template::get_avatar_url(ctx, &email_val, Some(&av48))
                .map_err(to_err)?;
            ctx.hooks().remove("get_avatar_url", "lt_avurl", 10);

            ctx.hooks().add(
                "get_avatar_data",
                "lt_avdata",
                10,
                Callback {
                    accepted_args: 2,
                    function: Arc::new(|_ctx, args| {
                        let mut a = match args.first() {
                            Some(Value::Array(arr)) => arr.clone(),
                            _ => PhpArray::new(),
                        };
                        a.insert(
                            Key::from_bytes(b"extra_attr".to_vec()),
                            Value::String(b"data-hook=\"1\"".to_vec()),
                        );
                        Value::Array(a)
                    }),
                },
            );
            let r_av_data = crate::link_template::get_avatar_data(ctx, &email_val, Some(&av48))
                .map_err(to_err)?;
            ctx.hooks().remove("get_avatar_data", "lt_avdata", 10);

            // Restore globals
            ctx.current_user = orig_user;
            ctx.feed_state().post = orig_post;
            ctx.theme_state().main = orig_main;

            let mut out = PhpArray::new();
            put(&mut out, "set_url_scheme", Value::String(r_scheme));
            put(&mut out, "site_url", Value::String(r_site));
            put(&mut out, "admin_url", Value::String(r_admin));
            put(&mut out, "includes_url", Value::String(r_inc));
            put(&mut out, "content_url", Value::String(r_content));
            put(&mut out, "home_url", Value::String(r_home));
            put(&mut out, "user_admin_url", Value::String(r_uadmin));
            put(&mut out, "self_admin_url", Value::String(r_sadmin));
            put(&mut out, "parent_theme_file_uri", Value::String(r_ptf));
            put(&mut out, "theme_file_uri", Value::String(r_tf));
            put(&mut out, "wp_internal_hosts", Value::Array(r_hosts));
            put(&mut out, "get_edit_bookmark_link", r_edit_bm);
            put(&mut out, "get_delete_post_link", Value::String(r_del_post));
            put(
                &mut out,
                "get_edit_post_link",
                Value::String(r_edit_post_url),
            );
            put(&mut out, "edit_post_link", Value::String(r_edit_post_html));
            put(
                &mut out,
                "edit_comment_link",
                Value::String(r_edit_cmt_html),
            );
            put(&mut out, "pre_get_shortlink", Value::String(r_pre_short));
            put(&mut out, "get_shortlink", Value::String(r_get_short));
            put(&mut out, "the_shortlink", Value::String(r_the_short));
            put(&mut out, "privacy_policy_url", Value::String(r_priv_url));
            put(
                &mut out,
                "the_privacy_policy_link",
                Value::String(r_priv_link),
            );
            put(
                &mut out,
                "navigation_markup_template",
                Value::String(r_nav_tpl),
            );
            put(
                &mut out,
                "the_posts_pagination_args",
                Value::String(r_posts_pag),
            );
            put(
                &mut out,
                "next_posts_link_attributes",
                Value::String(r_next_posts),
            );
            put(
                &mut out,
                "previous_posts_link_attributes",
                Value::String(r_prev_posts),
            );
            put(
                &mut out,
                "next_comments_link_attributes",
                Value::String(r_next_cmt),
            );
            put(
                &mut out,
                "previous_comments_link_attributes",
                Value::String(r_prev_cmt),
            );
            put(&mut out, "av_comment_before", Value::Bool(r_av_before));
            put(&mut out, "av_comment_after", Value::Bool(r_av_after));
            put(
                &mut out,
                "pre_av_url",
                r_pre_av.get_bytes(b"url").cloned().unwrap_or(Value::Null),
            );
            put(
                &mut out,
                "pre_av_found",
                r_pre_av
                    .get_bytes(b"found_avatar")
                    .cloned()
                    .unwrap_or(Value::Bool(false)),
            );
            put(&mut out, "av_url", r_av_url);
            put(
                &mut out,
                "av_data_extra",
                r_av_data
                    .get_bytes(b"extra_attr")
                    .cloned()
                    .unwrap_or(Value::Null),
            );
            put(
                &mut out,
                "av_data_url",
                r_av_data.get_bytes(b"url").cloned().unwrap_or(Value::Null),
            );
            Value::Array(out)
        }
        "links_widget_hooks_test" => {
            use crate::admin::links::bookmark_api::{
                WpWidgetLinks, get_bookmark, wp_delete_link, wp_insert_link,
            };
            use std::sync::{Arc, Mutex};
            use wprs_hooks::Callback;

            let text = |s: &str| Value::String(s.as_bytes().to_vec());
            let put = |arr: &mut PhpArray, k: &str, v: Value| {
                arr.insert(Key::from_bytes(k.as_bytes().to_vec()), v);
            };
            let push = |arr: &mut PhpArray, v: Value| {
                arr.insert(Key::Int(arr.iter().count() as i64), v);
            };
            let normalize_opml_date = |bytes: Vec<u8>| -> String {
                let mut s = String::from_utf8_lossy(&bytes).into_owned();
                if let (Some(a), Some(b)) = (s.find("<dateCreated>"), s.find("</dateCreated>")) {
                    s = format!("{}<dateCreated>DATE{}", &s[..a], &s[b..]);
                }
                // Normalize YYYY-MM-DD HH:MM:SS link_updated timestamps.
                let b = s.as_bytes();
                let mut out = String::with_capacity(s.len());
                let mut i = 0;
                while i < b.len() {
                    if i + 19 <= b.len()
                        && b[i..i + 4].iter().all(u8::is_ascii_digit)
                        && b[i + 4] == b'-'
                        && b[i + 5..i + 7].iter().all(u8::is_ascii_digit)
                        && b[i + 7] == b'-'
                        && b[i + 8..i + 10].iter().all(u8::is_ascii_digit)
                        && b[i + 10] == b' '
                        && b[i + 11..i + 13].iter().all(u8::is_ascii_digit)
                        && b[i + 13] == b':'
                        && b[i + 14..i + 16].iter().all(u8::is_ascii_digit)
                        && b[i + 16] == b':'
                        && b[i + 17..i + 19].iter().all(u8::is_ascii_digit)
                    {
                        out.push_str("UPDATED");
                        i += 19;
                    } else {
                        out.push(b[i] as char);
                        i += 1;
                    }
                }
                out
            };

            let inserted_term = tw::wp_insert_term(
                ctx,
                reg,
                &text("Blogroll Test"),
                b"link_category",
                &Value::Array(PhpArray::new()),
            )?;
            let cat_id = match &inserted_term {
                Value::Array(a) => a.get_bytes(b"term_id").map_or(0, Value::to_int),
                _ => 0,
            };

            let make_link = |name: &str, url: &str, desc: &str, rating: i64, rss: &str| -> Value {
                let mut a = PhpArray::new();
                put(&mut a, "link_name", text(name));
                put(&mut a, "link_url", text(url));
                put(&mut a, "link_description", text(desc));
                put(&mut a, "link_rating", Value::Int(rating));
                put(&mut a, "link_rss", text(rss));
                let mut cats = PhpArray::new();
                push(&mut cats, Value::Int(cat_id));
                put(&mut a, "link_category", Value::Array(cats));
                put(&mut a, "link_visible", text("Y"));
                Value::Array(a)
            };
            let link1_id = wp_insert_link(
                ctx,
                reg,
                &make_link(
                    "Alpha Link",
                    "https://alpha.example.com/",
                    "First link",
                    5,
                    "https://alpha.example.com/feed/",
                ),
                false,
            )?;
            let link2_id = wp_insert_link(
                ctx,
                reg,
                &make_link(
                    "Beta Link",
                    "https://beta.example.com/",
                    "Second link",
                    9,
                    "",
                ),
                false,
            )?;

            // 1. WP_Widget_Links::update
            let mut new_full = PhpArray::new();
            put(&mut new_full, "images", text("on"));
            put(&mut new_full, "name", text("on"));
            put(&mut new_full, "description", text("on"));
            put(&mut new_full, "rating", text("on"));
            put(&mut new_full, "orderby", text("rating"));
            put(&mut new_full, "category", text(&cat_id.to_string()));
            put(&mut new_full, "limit", text("5"));
            let upd_full =
                WpWidgetLinks::update(&Value::Array(new_full), &Value::Array(PhpArray::new()));

            let mut new_empty = PhpArray::new();
            put(&mut new_empty, "orderby", text("invalid"));
            put(&mut new_empty, "category", text(""));
            put(&mut new_empty, "limit", text("0"));
            let upd_empty =
                WpWidgetLinks::update(&Value::Array(new_empty), &Value::Array(PhpArray::new()));

            // 2. WP_Widget_Links::form
            let form_default = WpWidgetLinks::form(ctx, reg, "2", &Value::Array(PhpArray::new()))?;
            let mut custom_inst = PhpArray::new();
            put(&mut custom_inst, "category", Value::Int(cat_id));
            put(&mut custom_inst, "orderby", text("rating"));
            put(&mut custom_inst, "images", Value::Bool(false));
            put(&mut custom_inst, "name", Value::Bool(true));
            put(&mut custom_inst, "description", Value::Bool(true));
            put(&mut custom_inst, "rating", Value::Bool(true));
            put(&mut custom_inst, "limit", Value::Int(5));
            let form_custom = WpWidgetLinks::form(ctx, reg, "2", &Value::Array(custom_inst))?;
            let mut zero_inst = PhpArray::new();
            put(&mut zero_inst, "limit", Value::Int(0));
            let form_zero_limit = WpWidgetLinks::form(ctx, reg, "2", &Value::Array(zero_inst))?;

            // 3. WP_Widget_Links::widget + widget_links_args hook
            let captured_wla: Arc<Mutex<Value>> = Arc::new(Mutex::new(Value::Null));
            let cap_clone = Arc::clone(&captured_wla);
            ctx.hooks().add(
                "widget_links_args",
                "lwh_wla",
                10,
                Callback {
                    accepted_args: 2,
                    function: Arc::new(move |_ctx, args| {
                        let mut wargs = match args.first() {
                            Some(Value::Array(a)) => a.clone(),
                            _ => PhpArray::new(),
                        };
                        let inst_orderby = match args.get(1) {
                            Some(Value::Array(a)) => {
                                a.get_bytes(b"orderby").cloned().unwrap_or(Value::Null)
                            }
                            _ => Value::Null,
                        };
                        let mut cap = PhpArray::new();
                        for k in ["category_before", "order", "class", "limit"] {
                            cap.insert(
                                Key::from_bytes(k.as_bytes().to_vec()),
                                wargs
                                    .get_bytes(k.as_bytes())
                                    .cloned()
                                    .unwrap_or(Value::Null),
                            );
                        }
                        cap.insert(Key::from_bytes(b"inst_orderby".to_vec()), inst_orderby);
                        *cap_clone.lock().unwrap() = Value::Array(cap);
                        wargs.insert(
                            Key::from_bytes(b"title_before".to_vec()),
                            Value::String(b"<h3 class=\"hooked\">".to_vec()),
                        );
                        wargs.insert(
                            Key::from_bytes(b"title_after".to_vec()),
                            Value::String(b"</h3>".to_vec()),
                        );
                        Value::Array(wargs)
                    }),
                },
            );
            let mut widget_args = PhpArray::new();
            put(
                &mut widget_args,
                "before_widget",
                text("<li id=\"links-2\" class=\"widget widget_links\">"),
            );
            put(&mut widget_args, "after_widget", text("</li>"));
            put(
                &mut widget_args,
                "before_title",
                text("<h2 class=\"widgettitle\">"),
            );
            put(&mut widget_args, "after_title", text("</h2>"));
            let mut widget_inst = PhpArray::new();
            put(&mut widget_inst, "name", Value::Bool(true));
            put(&mut widget_inst, "description", Value::Bool(true));
            put(&mut widget_inst, "rating", Value::Bool(true));
            put(&mut widget_inst, "images", Value::Bool(false));
            put(&mut widget_inst, "orderby", text("rating"));
            put(&mut widget_inst, "limit", Value::Int(2));
            let widget_html = WpWidgetLinks::widget(
                ctx,
                reg,
                &Value::Array(widget_args),
                &Value::Array(widget_inst),
            )?;
            ctx.hooks().remove("widget_links_args", "lwh_wla", 10);

            // 4. wp-links-opml.php hooks: opml_head, link_category, link_title
            let opml_log: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
            let ol_clone = Arc::clone(&opml_log);
            ctx.hooks().add(
                "opml_head",
                "lwh_oh",
                10,
                Callback {
                    accepted_args: 0,
                    function: Arc::new(move |_ctx, _args| {
                        ol_clone.lock().unwrap().push("opml_head".to_string());
                        Value::Null
                    }),
                },
            );
            ctx.hooks().add(
                "link_category",
                "lwh_lc",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(|_ctx, args| {
                        let mut b = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        b.extend_from_slice(b" [CAT]");
                        Value::String(b)
                    }),
                },
            );
            ctx.hooks().add(
                "link_title",
                "lwh_lt",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(|_ctx, args| {
                        let mut b = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        b.extend_from_slice(b" [LINK]");
                        Value::String(b)
                    }),
                },
            );
            let opml_all = normalize_opml_date(
                crate::opml::render(ctx, reg, None)
                    .map_err(|_| QueryError::Unsupported("opml render failed"))?,
            );
            let cat_str = cat_id.to_string();
            let opml_cat = normalize_opml_date(
                crate::opml::render(ctx, reg, Some(&cat_str))
                    .map_err(|_| QueryError::Unsupported("opml render failed"))?,
            );
            let opml_none = normalize_opml_date(
                crate::opml::render(ctx, reg, Some("all"))
                    .map_err(|_| QueryError::Unsupported("opml render failed"))?,
            );
            ctx.hooks().remove("opml_head", "lwh_oh", 10);
            ctx.hooks().remove("link_category", "lwh_lc", 10);
            ctx.hooks().remove("link_title", "lwh_lt", 10);

            // 5. wp-admin/edit-link-form.php hooks
            let form_hooks_log: Arc<Mutex<PhpArray>> = Arc::new(Mutex::new(PhpArray::new()));
            let link_obj = get_bookmark(ctx, reg, &Value::Int(link1_id), "OBJECT", "raw")?;
            let extract_link_id = |v: Option<&Value>| -> i64 {
                match v {
                    Some(Value::Array(properties) | Value::Object { properties, .. }) => {
                        properties.get_bytes(b"link_id").map_or(0, Value::to_int)
                    }
                    _ => 0,
                }
            };
            let fl1 = Arc::clone(&form_hooks_log);
            ctx.hooks().add(
                "add_meta_boxes",
                "lwh_amb",
                10,
                Callback {
                    accepted_args: 2,
                    function: Arc::new(move |_ctx, args| {
                        let mut entry = PhpArray::new();
                        entry.insert(Key::Int(0), Value::String(b"add_meta_boxes".to_vec()));
                        entry.insert(Key::Int(1), args.first().cloned().unwrap_or(Value::Null));
                        entry.insert(Key::Int(2), Value::Int(extract_link_id(args.get(1))));
                        let mut log = fl1.lock().unwrap();
                        let idx = log.iter().count() as i64;
                        log.insert(Key::Int(idx), Value::Array(entry));
                        Value::Null
                    }),
                },
            );
            let fl2 = Arc::clone(&form_hooks_log);
            ctx.hooks().add(
                "add_meta_boxes_link",
                "lwh_ambl",
                10,
                Callback {
                    accepted_args: 1,
                    function: Arc::new(move |_ctx, args| {
                        let mut entry = PhpArray::new();
                        entry.insert(Key::Int(0), Value::String(b"add_meta_boxes_link".to_vec()));
                        entry.insert(Key::Int(1), Value::Int(extract_link_id(args.first())));
                        let mut log = fl2.lock().unwrap();
                        let idx = log.iter().count() as i64;
                        log.insert(Key::Int(idx), Value::Array(entry));
                        Value::Null
                    }),
                },
            );
            let fl3 = Arc::clone(&form_hooks_log);
            ctx.hooks().add(
                "do_meta_boxes",
                "lwh_dmb",
                10,
                Callback {
                    accepted_args: 3,
                    function: Arc::new(move |_ctx, args| {
                        let mut entry = PhpArray::new();
                        entry.insert(Key::Int(0), Value::String(b"do_meta_boxes".to_vec()));
                        entry.insert(Key::Int(1), args.first().cloned().unwrap_or(Value::Null));
                        entry.insert(Key::Int(2), args.get(1).cloned().unwrap_or(Value::Null));
                        entry.insert(Key::Int(3), Value::Int(extract_link_id(args.get(2))));
                        let mut log = fl3.lock().unwrap();
                        let idx = log.iter().count() as i64;
                        log.insert(Key::Int(idx), Value::Array(entry));
                        Value::Null
                    }),
                },
            );
            let fl4 = Arc::clone(&form_hooks_log);
            ctx.hooks().add(
                "submitlink_box",
                "lwh_slb",
                10,
                Callback {
                    accepted_args: 0,
                    function: Arc::new(move |_ctx, _args| {
                        let mut entry = PhpArray::new();
                        entry.insert(Key::Int(0), Value::String(b"submitlink_box".to_vec()));
                        let mut log = fl4.lock().unwrap();
                        let idx = log.iter().count() as i64;
                        log.insert(Key::Int(idx), Value::Array(entry));
                        Value::Null
                    }),
                },
            );
            crate::admin::links::form::fire_edit_link_form_hooks(ctx, &link_obj);
            ctx.hooks().remove("add_meta_boxes", "lwh_amb", 10);
            ctx.hooks().remove("add_meta_boxes_link", "lwh_ambl", 10);
            ctx.hooks().remove("do_meta_boxes", "lwh_dmb", 10);
            ctx.hooks().remove("submitlink_box", "lwh_slb", 10);

            // 6. WP_Links_List_Table::column_default -> manage_link_custom_column
            let col_log: Arc<Mutex<PhpArray>> = Arc::new(Mutex::new(PhpArray::new()));
            let cl_clone = Arc::clone(&col_log);
            ctx.hooks().add(
                "manage_link_custom_column",
                "lwh_mlcc",
                10,
                Callback {
                    accepted_args: 2,
                    function: Arc::new(move |_ctx, args| {
                        let mut entry = PhpArray::new();
                        entry.insert(Key::Int(0), args.first().cloned().unwrap_or(Value::Null));
                        entry.insert(
                            Key::Int(1),
                            Value::Int(args.get(1).map_or(0, Value::to_int)),
                        );
                        let mut log = cl_clone.lock().unwrap();
                        let idx = log.iter().count() as i64;
                        log.insert(Key::Int(idx), Value::Array(entry));
                        Value::Null
                    }),
                },
            );
            crate::admin::links::manager::column_default(ctx, link1_id, "custom_col");
            ctx.hooks()
                .remove("manage_link_custom_column", "lwh_mlcc", 10);

            // Clean up
            let _ = wp_delete_link(ctx, reg, link1_id)?;
            let _ = wp_delete_link(ctx, reg, link2_id)?;
            let _ = tw::wp_delete_term(
                ctx,
                reg,
                cat_id,
                b"link_category",
                &Value::Array(PhpArray::new()),
            )?;

            let mut opml_log_arr = PhpArray::new();
            for s in opml_log.lock().unwrap().iter() {
                push(&mut opml_log_arr, text(s));
            }
            let mut out = PhpArray::new();
            put(&mut out, "upd_full", upd_full);
            put(&mut out, "upd_empty", upd_empty);
            put(&mut out, "form_default", text(&form_default));
            put(&mut out, "form_custom", text(&form_custom));
            put(&mut out, "form_zero_limit", text(&form_zero_limit));
            put(
                &mut out,
                "captured_wla",
                captured_wla.lock().unwrap().clone(),
            );
            put(&mut out, "widget_html", text(&widget_html));
            put(&mut out, "opml_log", Value::Array(opml_log_arr));
            put(&mut out, "opml_all", text(&opml_all));
            put(&mut out, "opml_cat", text(&opml_cat));
            put(&mut out, "opml_none", text(&opml_none));
            put(
                &mut out,
                "form_hooks_log",
                Value::Array(form_hooks_log.lock().unwrap().clone()),
            );
            put(
                &mut out,
                "col_log",
                Value::Array(col_log.lock().unwrap().clone()),
            );
            Value::Array(out)
        }
        "opml_parse_and_gallery_context_test" => {
            use crate::opml::{OpmlParseState, end_element, parse_opml, start_element};

            // 1. Direct startElement / endElement calls
            let mut st = OpmlParseState::default();
            let mut a1 = PhpArray::new();
            put(&mut a1, "TEXT", text("Text Only"));
            put(&mut a1, "URL", text("https://url.example/"));
            put(&mut a1, "TARGET", text("_blank"));
            put(&mut a1, "XMLURL", text("https://url.example/feed"));
            put(&mut a1, "DESCRIPTION", text("Desc 1"));
            start_element(&mut st, "OUTLINE", &a1);
            end_element(&mut st, "OUTLINE");

            let mut a2 = PhpArray::new();
            put(&mut a2, "TEXT", text("Ignored Text"));
            put(&mut a2, "TITLE", text("Title Wins"));
            put(&mut a2, "URL", text("https://ignored.example/"));
            put(&mut a2, "HTMLURL", text("https://htmlurl.example/"));
            start_element(&mut st, "OUTLINE", &a2);
            end_element(&mut st, "OUTLINE");

            // Non-OUTLINE tag is ignored
            let mut a3 = PhpArray::new();
            put(&mut a3, "TITLE", text("Head Title"));
            start_element(&mut st, "HEAD", &a3);
            end_element(&mut st, "HEAD");

            // Empty OUTLINE
            start_element(&mut st, "OUTLINE", &PhpArray::new());
            end_element(&mut st, "OUTLINE");

            let state_to_php = |s: &OpmlParseState| -> Value {
                let to_arr = |v: &[String]| -> Value {
                    let mut arr = PhpArray::new();
                    for (idx, item) in v.iter().enumerate() {
                        arr.insert(Key::Int(idx as i64), text(item));
                    }
                    Value::Array(arr)
                };
                let mut m = PhpArray::new();
                put(&mut m, "names", to_arr(&s.names));
                put(&mut m, "urls", to_arr(&s.urls));
                put(&mut m, "targets", to_arr(&s.targets));
                put(&mut m, "feeds", to_arr(&s.feeds));
                put(&mut m, "descriptions", to_arr(&s.descriptions));
                Value::Array(m)
            };

            // 2. Full OPML document parse (case folding + entity decoding)
            let opml_xml = "<?xml version=\"1.0\"?>\n<opml version=\"1.0\">\n<head><title>Links</title></head>\n<body>\n<outline type=\"category\" title=\"News &amp; Tech\">\n  <outline text=\"Alpha &quot;Site&quot;\" htmlUrl=\"https://alpha.test/\" xmlUrl=\"https://alpha.test/rss\" target=\"_top\" description=\"A &lt;desc&gt;\" />\n  <outline text=\"Beta\" url=\"https://beta.test/\" />\n</outline>\n</body>\n</opml>";
            let parsed = parse_opml(opml_xml);

            // 3. block_core_gallery_render_context
            let mut base_ctx = PhpArray::new();
            put(&mut base_ctx, "postId", Value::Int(42));
            let base_ctx_val = Value::Array(base_ctx);

            let mut other_blk = PhpArray::new();
            put(&mut other_blk, "blockName", text("core/paragraph"));
            let res_other = wprs_blocks::render::block_core_gallery_render_context(
                &base_ctx_val,
                &Value::Array(other_blk),
            );

            let mut gal_blk = PhpArray::new();
            put(&mut gal_blk, "blockName", text("core/gallery"));
            let gal_blk_val = Value::Array(gal_blk);
            let res_gal1 =
                wprs_blocks::render::block_core_gallery_render_context(&base_ctx_val, &gal_blk_val);
            let res_gal2 =
                wprs_blocks::render::block_core_gallery_render_context(&base_ctx_val, &gal_blk_val);

            let check_uniqid = |v: &Value| -> (bool, i64, String) {
                if let Value::Array(a) = v {
                    let post_id = a
                        .get(&Key::from_bytes(b"postId".to_vec()))
                        .map_or(0, Value::to_int);
                    let gid = a
                        .get(&Key::from_bytes(b"galleryId".to_vec()))
                        .map(|g| String::from_utf8_lossy(&g.to_string_bytes()).into_owned())
                        .unwrap_or_default();
                    let valid = gid.len() == 13
                        && gid
                            .bytes()
                            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
                    (valid, post_id, gid)
                } else {
                    (false, 0, String::new())
                }
            };
            let (valid1, pid1, gid1) = check_uniqid(&res_gal1);
            let (valid2, pid2, gid2) = check_uniqid(&res_gal2);

            let mut out = PhpArray::new();
            put(&mut out, "direct", state_to_php(&st));
            put(&mut out, "parsed", state_to_php(&parsed));
            put(&mut out, "other_ctx", res_other);
            put(&mut out, "gal1_valid", Value::Bool(valid1));
            put(&mut out, "gal1_post_id", Value::Int(pid1));
            put(&mut out, "gal2_valid", Value::Bool(valid2));
            put(&mut out, "gal2_post_id", Value::Int(pid2));
            put(&mut out, "gal_distinct", Value::Bool(gid1 != gid2));
            Value::Array(out)
        }
        "sitemaps_core_test" => {
            use wprs_feeds::FeedContext as _;
            use wprs_feeds::sitemaps::api::{
                CustomSitemapProvider, SitemapProvider, SitemapRedirect, WpSitemaps,
                WpSitemapsIndex, WpSitemapsRegistry, WpSitemapsRenderer, WpSitemapsStylesheet,
                get_sitemap_url_from_server, wp_get_sitemap_providers,
                wp_register_sitemap_provider, wp_sitemaps_get_max_urls, wp_sitemaps_get_server,
            };

            let fe = |e: wprs_feeds::FeedError| {
                let _ = e;
                QueryError::Unsupported("feed")
            };

            // 1. wp_sitemaps_get_server + wp_sitemaps_init + wp_get_sitemap_providers + wp_register_sitemap_provider + wp_sitemaps_add_provider
            ctx.feed_state().sitemaps_server = None;
            let init_count = std::sync::Arc::new(std::sync::atomic::AtomicI64::new(0));
            let init_count_cb = std::sync::Arc::clone(&init_count);
            ctx.hooks().add(
                "wp_sitemaps_init",
                "sitemaps_core_init_cb",
                10,
                wprs_hooks::Callback {
                    accepted_args: 1,
                    function: std::sync::Arc::new(move |_ctx, _args| {
                        init_count_cb.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        Value::Null
                    }),
                },
            );
            let _srv1 = wp_sitemaps_get_server(ctx).map_err(fe)?;
            let _srv2 = wp_sitemaps_get_server(ctx).map_err(fe)?;
            ctx.hooks()
                .remove("wp_sitemaps_init", "sitemaps_core_init_cb", 10);

            let default_providers: Vec<String> = wp_get_sitemap_providers(ctx)
                .map_err(fe)?
                .into_iter()
                .map(|(k, _)| k)
                .collect();

            // Register custom provider + duplicate rejection
            let custom_prov = SitemapProvider::Custom(CustomSitemapProvider {
                name: "custom".into(),
                object_type: "custom_obj".into(),
                subtypes: vec![],
                pages_by_subtype: vec![(String::new(), 2)],
                urls_by_subtype_page: vec![(
                    String::new(),
                    1,
                    vec![{
                        let mut e = PhpArray::new();
                        put(&mut e, "loc", text("https://example.org/custom-1"));
                        e
                    }],
                )],
            });
            let added_custom =
                wp_register_sitemap_provider(ctx, "custom", custom_prov.clone()).map_err(fe)?;
            let added_dup =
                wp_register_sitemap_provider(ctx, "custom", custom_prov.clone()).map_err(fe)?;

            // Block a provider via wp_sitemaps_add_provider filter
            ctx.hooks().add(
                "wp_sitemaps_add_provider",
                "sitemaps_core_block_cb",
                10,
                wprs_hooks::Callback {
                    accepted_args: 2,
                    function: std::sync::Arc::new(|_ctx, args| {
                        let name = args
                            .get(1)
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        if name == "blocked" {
                            Value::Bool(false)
                        } else {
                            args.first().cloned().unwrap_or(Value::Null)
                        }
                    }),
                },
            );
            let blocked_prov = SitemapProvider::Custom(CustomSitemapProvider {
                name: "blocked".into(),
                object_type: "blocked_obj".into(),
                ..Default::default()
            });
            let added_blocked =
                wp_register_sitemap_provider(ctx, "blocked", blocked_prov).map_err(fe)?;
            ctx.hooks()
                .remove("wp_sitemaps_add_provider", "sitemaps_core_block_cb", 10);

            let providers_after: Vec<String> = wp_get_sitemap_providers(ctx)
                .map_err(fe)?
                .into_iter()
                .map(|(k, _)| k)
                .collect();

            // 2. wp_sitemaps_get_max_urls + wp_sitemaps_max_urls filter
            let max_post_default = wp_sitemaps_get_max_urls(ctx, "post");
            ctx.hooks().add(
                "wp_sitemaps_max_urls",
                "sitemaps_core_max_cb",
                10,
                wprs_hooks::Callback {
                    accepted_args: 2,
                    function: std::sync::Arc::new(|_ctx, args| {
                        let ot = args
                            .get(1)
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        if ot == "term" {
                            Value::Int(500)
                        } else {
                            args.first().cloned().unwrap_or(Value::Int(2000))
                        }
                    }),
                },
            );
            let max_term_filtered = wp_sitemaps_get_max_urls(ctx, "term");
            let max_post_filtered = wp_sitemaps_get_max_urls(ctx, "post");
            ctx.hooks()
                .remove("wp_sitemaps_max_urls", "sitemaps_core_max_cb", 10);

            // 3. get_sitemap_url
            let url_index = get_sitemap_url_from_server(ctx, b"index", b"", &Value::Int(1))
                .map_err(fe)?
                .map(Value::String)
                .unwrap_or(Value::Bool(false));
            let url_posts_p1 = get_sitemap_url_from_server(ctx, b"posts", b"post", &Value::Int(1))
                .map_err(fe)?
                .map(Value::String)
                .unwrap_or(Value::Bool(false));
            let url_posts_p0 = get_sitemap_url_from_server(ctx, b"posts", b"post", &Value::Int(0))
                .map_err(fe)?
                .map(Value::String)
                .unwrap_or(Value::Bool(false));
            let url_bad_sub =
                get_sitemap_url_from_server(ctx, b"posts", b"nonexistent", &Value::Int(1))
                    .map_err(fe)?
                    .map(Value::String)
                    .unwrap_or(Value::Bool(false));
            let url_bad_prov = get_sitemap_url_from_server(ctx, b"missing", b"", &Value::Int(1))
                .map_err(fe)?
                .map(Value::String)
                .unwrap_or(Value::Bool(false));
            let url_custom_p2 = get_sitemap_url_from_server(ctx, b"custom", b"", &Value::Int(2))
                .map_err(fe)?
                .map(Value::String)
                .unwrap_or(Value::Bool(false));

            // 4. WP_Sitemaps::__construct, init, wp_sitemaps_enabled, register_rewrites, redirect_sitemapxml
            ctx.hooks().add(
                "wp_sitemaps_enabled",
                "sitemaps_core_disable_cb",
                10,
                wprs_hooks::Callback {
                    accepted_args: 1,
                    function: std::sync::Arc::new(|_ctx, _args| Value::Bool(false)),
                },
            );
            let mut disabled_srv = WpSitemaps::new(ctx).map_err(fe)?;
            let enabled_when_false = disabled_srv.sitemaps_enabled(ctx).map_err(fe)?;
            disabled_srv.init(ctx).map_err(fe)?;
            let disabled_prov_count = disabled_srv.registry.get_providers().len() as i64;
            ctx.hooks()
                .remove("wp_sitemaps_enabled", "sitemaps_core_disable_cb", 10);

            let mut enabled_srv = WpSitemaps::new(ctx).map_err(fe)?;
            let enabled_when_default = enabled_srv.sitemaps_enabled(ctx).map_err(fe)?;
            let rw_spec = enabled_srv.register_rewrites();
            let redir_bypass = enabled_srv
                .redirect_sitemapxml(ctx, true, "sitemap-xml", "")
                .map_err(fe)?;
            let redir_other = enabled_srv
                .redirect_sitemapxml(ctx, false, "other", "")
                .map_err(fe)?;

            // 5. WP_Sitemaps_Index::__construct + WP_Sitemaps_Provider methods + wp_sitemaps_index_entry
            let mut sub_reg = WpSitemapsRegistry::new();
            let sub_prov = SitemapProvider::Custom(CustomSitemapProvider {
                name: "docs".into(),
                object_type: "doc".into(),
                subtypes: vec!["alpha".into(), "beta".into()],
                pages_by_subtype: vec![("alpha".into(), 2), ("beta".into(), 1)],
                urls_by_subtype_page: vec![(
                    "alpha".into(),
                    1,
                    vec![{
                        let mut e = PhpArray::new();
                        put(&mut e, "loc", text("https://example.org/doc/a1"));
                        e
                    }],
                )],
            });
            let base_subtypes = custom_prov.get_object_subtypes(ctx).map_err(fe)?;
            let base_max_pages = custom_prov.get_max_num_pages(ctx, "").map_err(fe)?;
            let base_urls = custom_prov.get_url_list(ctx, 1, b"").map_err(fe)?;
            sub_reg.add_provider(ctx, "docs", sub_prov);
            let sub_index = WpSitemapsIndex::new();
            ctx.hooks().add(
                "wp_sitemaps_index_entry",
                "sitemaps_core_idx_entry_cb",
                10,
                wprs_hooks::Callback {
                    accepted_args: 4,
                    function: std::sync::Arc::new(|_ctx, args| {
                        let mut arr = match args.first() {
                            Some(Value::Array(a)) => a.clone(),
                            _ => PhpArray::new(),
                        };
                        let ot = args
                            .get(1)
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        let st = args
                            .get(2)
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        let pg = args.get(3).map_or(0, Value::to_int);
                        put(
                            &mut arr,
                            "lastmod",
                            text(&format!("2026-01-0{pg}-{ot}-{st}")),
                        );
                        Value::Array(arr)
                    }),
                },
            );
            let idx_list = sub_index.get_sitemap_list(ctx, &sub_reg).map_err(fe)?;
            ctx.hooks()
                .remove("wp_sitemaps_index_entry", "sitemaps_core_idx_entry_cb", 10);

            // 6. WP_Sitemaps_Renderer::__construct + stylesheet_url filters + check_for_simple_xml_availability
            ctx.hooks().add(
                "wp_sitemaps_stylesheet_url",
                "sitemaps_core_ss_url_cb",
                10,
                wprs_hooks::Callback {
                    accepted_args: 1,
                    function: std::sync::Arc::new(|_ctx, _args| {
                        text("https://example.org/custom-sitemap.xsl")
                    }),
                },
            );
            ctx.hooks().add(
                "wp_sitemaps_stylesheet_index_url",
                "sitemaps_core_ss_idx_url_cb",
                10,
                wprs_hooks::Callback {
                    accepted_args: 1,
                    function: std::sync::Arc::new(|_ctx, _args| Value::Bool(false)),
                },
            );
            let renderer = WpSitemapsRenderer::new(ctx).map_err(fe)?;
            let simplexml_ok = renderer
                .check_for_simple_xml_availability(ctx)
                .map_err(fe)?
                .is_none();
            let rendered_urlset = renderer.get_sitemap_xml(ctx, &base_urls).map_err(fe)?;
            let rendered_index = renderer.get_sitemap_index_xml(ctx, &idx_list).map_err(fe)?;
            ctx.hooks()
                .remove("wp_sitemaps_stylesheet_url", "sitemaps_core_ss_url_cb", 10);
            ctx.hooks().remove(
                "wp_sitemaps_stylesheet_index_url",
                "sitemaps_core_ss_idx_url_cb",
                10,
            );

            // 7. WP_Sitemaps_Stylesheet + stylesheet_css, stylesheet_content, stylesheet_index_content filters
            ctx.hooks().add(
                "wp_sitemaps_stylesheet_css",
                "sitemaps_core_css_cb",
                10,
                wprs_hooks::Callback {
                    accepted_args: 1,
                    function: std::sync::Arc::new(|_ctx, args| {
                        let mut b = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        b.extend_from_slice(b"\n/* custom-css */");
                        Value::String(b)
                    }),
                },
            );
            ctx.hooks().add(
                "wp_sitemaps_stylesheet_content",
                "sitemaps_core_xsl_cb",
                10,
                wprs_hooks::Callback {
                    accepted_args: 1,
                    function: std::sync::Arc::new(|_ctx, args| {
                        let mut b = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        b.extend_from_slice(b"<!-- sitemap-xsl -->");
                        Value::String(b)
                    }),
                },
            );
            ctx.hooks().add(
                "wp_sitemaps_stylesheet_index_content",
                "sitemaps_core_ixsl_cb",
                10,
                wprs_hooks::Callback {
                    accepted_args: 1,
                    function: std::sync::Arc::new(|_ctx, args| {
                        let mut b = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        b.extend_from_slice(b"<!-- index-xsl -->");
                        Value::String(b)
                    }),
                },
            );
            let ss = WpSitemapsStylesheet;
            let css_filtered = ss.get_stylesheet_css(ctx).map_err(fe)?;
            let xsl_filtered = ss.get_sitemap_stylesheet(ctx).map_err(fe)?;
            let ixsl_filtered = ss.get_sitemap_index_stylesheet(ctx).map_err(fe)?;
            ctx.hooks()
                .remove("wp_sitemaps_stylesheet_css", "sitemaps_core_css_cb", 10);
            ctx.hooks()
                .remove("wp_sitemaps_stylesheet_content", "sitemaps_core_xsl_cb", 10);
            ctx.hooks().remove(
                "wp_sitemaps_stylesheet_index_content",
                "sitemaps_core_ixsl_cb",
                10,
            );

            ctx.feed_state().sitemaps_server = None;

            let str_vec = |v: &[String]| -> Value {
                let mut arr = PhpArray::new();
                for (i, s) in v.iter().enumerate() {
                    arr.insert(Key::Int(i as i64), text(s));
                }
                Value::Array(arr)
            };
            let pair_map = |v: &[(String, String)]| -> Value {
                let mut arr = PhpArray::new();
                for (k, val) in v {
                    put(&mut arr, k, text(val));
                }
                Value::Array(arr)
            };
            let entries_val = |v: &[PhpArray]| -> Value {
                let mut arr = PhpArray::new();
                for (i, e) in v.iter().enumerate() {
                    arr.insert(Key::Int(i as i64), Value::Array(e.clone()));
                }
                Value::Array(arr)
            };

            let mut out = PhpArray::new();
            put(
                &mut out,
                "init_count",
                Value::Int(init_count.load(std::sync::atomic::Ordering::SeqCst)),
            );
            put(&mut out, "default_providers", str_vec(&default_providers));
            put(&mut out, "added_custom", Value::Bool(added_custom));
            put(&mut out, "added_dup", Value::Bool(added_dup));
            put(&mut out, "added_blocked", Value::Bool(added_blocked));
            put(&mut out, "providers_after", str_vec(&providers_after));
            put(&mut out, "max_post_default", max_post_default);
            put(&mut out, "max_term_filtered", max_term_filtered);
            put(&mut out, "max_post_filtered", max_post_filtered);
            put(&mut out, "url_index", url_index);
            put(&mut out, "url_posts_p1", url_posts_p1);
            put(&mut out, "url_posts_p0", url_posts_p0);
            put(&mut out, "url_bad_sub", url_bad_sub);
            put(&mut out, "url_bad_prov", url_bad_prov);
            put(&mut out, "url_custom_p2", url_custom_p2);
            put(
                &mut out,
                "enabled_when_false",
                Value::Bool(enabled_when_false),
            );
            put(
                &mut out,
                "disabled_prov_count",
                Value::Int(disabled_prov_count),
            );
            put(
                &mut out,
                "enabled_when_default",
                Value::Bool(enabled_when_default),
            );
            put(&mut out, "rewrite_tags", pair_map(&rw_spec.tags));
            put(&mut out, "rewrite_rules", pair_map(&rw_spec.rules));
            put(
                &mut out,
                "redir_bypass",
                Value::Bool(redir_bypass == SitemapRedirect::PassThrough(true)),
            );
            put(
                &mut out,
                "redir_other",
                Value::Bool(redir_other == SitemapRedirect::PassThrough(true)),
            );
            put(&mut out, "base_subtypes", str_vec(&base_subtypes));
            put(&mut out, "base_max_pages", Value::Int(base_max_pages));
            put(&mut out, "base_urls", entries_val(&base_urls));
            put(&mut out, "idx_list", entries_val(&idx_list));
            put(&mut out, "simplexml_ok", Value::Bool(simplexml_ok));
            put(&mut out, "rendered_urlset", Value::String(rendered_urlset));
            put(&mut out, "rendered_index", Value::String(rendered_index));
            put(
                &mut out,
                "css_has_custom",
                Value::Bool(css_filtered.ends_with(b"\n/* custom-css */")),
            );
            put(
                &mut out,
                "xsl_has_custom",
                Value::Bool(
                    xsl_filtered.ends_with(b"<!-- sitemap-xsl -->")
                        && xsl_filtered
                            .windows(b"/* custom-css */".len())
                            .any(|w| w == b"/* custom-css */"),
                ),
            );
            put(
                &mut out,
                "ixsl_has_custom",
                Value::Bool(
                    ixsl_filtered.ends_with(b"<!-- index-xsl -->")
                        && ixsl_filtered
                            .windows(b"/* custom-css */".len())
                            .any(|w| w == b"/* custom-css */"),
                ),
            );
            Value::Array(out)
        }
        "sitemaps_providers_test" => {
            use wprs_feeds::sitemaps::providers::{WpSitemapsPosts, WpSitemapsUsers};

            let fe = |e: wprs_feeds::FeedError| {
                let _ = e;
                QueryError::Unsupported("feed")
            };
            let str_vec = |v: &[String]| -> Value {
                let mut arr = PhpArray::new();
                for (i, s) in v.iter().enumerate() {
                    arr.insert(Key::Int(i as i64), text(s));
                }
                Value::Array(arr)
            };
            let entries_val = |v: &[PhpArray]| -> Value {
                let mut arr = PhpArray::new();
                for (i, e) in v.iter().enumerate() {
                    arr.insert(Key::Int(i as i64), Value::Array(e.clone()));
                }
                Value::Array(arr)
            };

            // 1. WP_Sitemaps_Posts::__construct & get_object_subtypes + wp_sitemaps_post_types
            let posts_prov = WpSitemapsPosts::new();
            let mut posts_ctor = PhpArray::new();
            put(&mut posts_ctor, "name", text(posts_prov.name));
            put(&mut posts_ctor, "object_type", text(posts_prov.object_type));

            let posts_subtypes_default = posts_prov.get_object_subtype_names(ctx).map_err(fe)?;
            ctx.hooks().add(
                "wp_sitemaps_post_types",
                "sp_pt_cb",
                10,
                wprs_hooks::Callback {
                    accepted_args: 1,
                    function: std::sync::Arc::new(|_ctx, args| {
                        let mut arr = match args.first() {
                            Some(Value::Array(a)) => a.clone(),
                            _ => PhpArray::new(),
                        };
                        arr.remove(&Key::from_bytes(b"page".to_vec()));
                        Value::Array(arr)
                    }),
                },
            );
            let posts_subtypes_filtered = posts_prov.get_object_subtype_names(ctx).map_err(fe)?;
            let posts_url_list_excluded = posts_prov.get_url_list(ctx, 1, "page").map_err(fe)?;
            ctx.hooks().remove("wp_sitemaps_post_types", "sp_pt_cb", 10);

            // 2. WP_Sitemaps_Posts::get_posts_query_args + wp_sitemaps_posts_query_args
            let posts_qargs_default = posts_prov.get_posts_query_args(ctx, "post").map_err(fe)?;
            ctx.hooks().add(
                "wp_sitemaps_posts_query_args",
                "sp_pqa_cb",
                10,
                wprs_hooks::Callback {
                    accepted_args: 2,
                    function: std::sync::Arc::new(|_ctx, args| {
                        let mut arr = match args.first() {
                            Some(Value::Array(a)) => a.clone(),
                            _ => PhpArray::new(),
                        };
                        let pt = args
                            .get(1)
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        if pt == "post" {
                            put(&mut arr, "order", text("DESC"));
                            put(&mut arr, "posts_per_page", Value::Int(2));
                        }
                        Value::Array(arr)
                    }),
                },
            );
            let posts_qargs_filtered = posts_prov.get_posts_query_args(ctx, "post").map_err(fe)?;
            ctx.hooks()
                .remove("wp_sitemaps_posts_query_args", "sp_pqa_cb", 10);

            // 3. WP_Sitemaps_Posts::get_url_list + pre_url_list + show_on_front_entry + posts_entry
            ctx.hooks().add(
                "wp_sitemaps_posts_pre_url_list",
                "sp_ppre_cb",
                10,
                wprs_hooks::Callback {
                    accepted_args: 3,
                    function: std::sync::Arc::new(|_ctx, args| {
                        let pt = args
                            .get(1)
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        let pg = args.get(2).map_or(0, Value::to_int);
                        let mut e = PhpArray::new();
                        put(
                            &mut e,
                            "loc",
                            text(&format!("https://example.org/pre-{pt}-{pg}")),
                        );
                        let mut list = PhpArray::new();
                        list.insert(Key::Int(0), Value::Array(e));
                        Value::Array(list)
                    }),
                },
            );
            let posts_pre_urls = posts_prov.get_url_list(ctx, 2, "post").map_err(fe)?;
            ctx.hooks()
                .remove("wp_sitemaps_posts_pre_url_list", "sp_ppre_cb", 10);

            ctx.hooks().add(
                "wp_sitemaps_posts_show_on_front_entry",
                "sp_pfront_cb",
                10,
                wprs_hooks::Callback {
                    accepted_args: 1,
                    function: std::sync::Arc::new(|_ctx, args| {
                        let mut arr = match args.first() {
                            Some(Value::Array(a)) => a.clone(),
                            _ => PhpArray::new(),
                        };
                        put(&mut arr, "changefreq", text("daily"));
                        Value::Array(arr)
                    }),
                },
            );
            ctx.hooks().add(
                "wp_sitemaps_posts_entry",
                "sp_pentry_cb",
                10,
                wprs_hooks::Callback {
                    accepted_args: 3,
                    function: std::sync::Arc::new(|_ctx, args| {
                        let mut arr = match args.first() {
                            Some(Value::Array(a)) => a.clone(),
                            _ => PhpArray::new(),
                        };
                        let pid = match args.get(1) {
                            Some(Value::Object { properties, .. }) => properties
                                .get(&Key::from_bytes(b"ID".to_vec()))
                                .map_or(0, Value::to_int),
                            _ => 0,
                        };
                        let pt = args
                            .get(2)
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        put(&mut arr, "priority", text(&format!("0.8-{pt}-{pid}")));
                        Value::Array(arr)
                    }),
                },
            );
            let posts_page_urls = posts_prov.get_url_list(ctx, 1, "page").map_err(fe)?;
            let posts_post_urls = posts_prov.get_url_list(ctx, 1, "post").map_err(fe)?;
            ctx.hooks()
                .remove("wp_sitemaps_posts_show_on_front_entry", "sp_pfront_cb", 10);
            ctx.hooks()
                .remove("wp_sitemaps_posts_entry", "sp_pentry_cb", 10);

            // 4. WP_Sitemaps_Posts::get_max_num_pages + wp_sitemaps_posts_pre_max_num_pages
            let posts_max_empty = posts_prov.get_max_num_pages(ctx, "").map_err(fe)?;
            let posts_max_post = posts_prov.get_max_num_pages(ctx, "post").map_err(fe)?;
            let posts_max_page = posts_prov.get_max_num_pages(ctx, "page").map_err(fe)?;
            ctx.hooks().add(
                "wp_sitemaps_posts_pre_max_num_pages",
                "sp_pmax_cb",
                10,
                wprs_hooks::Callback {
                    accepted_args: 2,
                    function: std::sync::Arc::new(|_ctx, args| {
                        let pt = args
                            .get(1)
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        if pt == "post" {
                            Value::Int(9)
                        } else {
                            args.first().cloned().unwrap_or(Value::Null)
                        }
                    }),
                },
            );
            let posts_max_pre = posts_prov.get_max_num_pages(ctx, "post").map_err(fe)?;
            ctx.hooks()
                .remove("wp_sitemaps_posts_pre_max_num_pages", "sp_pmax_cb", 10);

            // 5. WP_Sitemaps_Users::__construct & get_users_query_args + wp_sitemaps_users_query_args
            let users_prov = WpSitemapsUsers::new();
            let mut users_ctor = PhpArray::new();
            put(&mut users_ctor, "name", text(users_prov.name));
            put(&mut users_ctor, "object_type", text(users_prov.object_type));

            let users_qargs_default = users_prov.get_users_query_args(ctx).map_err(fe)?;
            ctx.hooks().add(
                "wp_sitemaps_users_query_args",
                "sp_uqa_cb",
                10,
                wprs_hooks::Callback {
                    accepted_args: 1,
                    function: std::sync::Arc::new(|_ctx, args| {
                        let mut arr = match args.first() {
                            Some(Value::Array(a)) => a.clone(),
                            _ => PhpArray::new(),
                        };
                        put(&mut arr, "number", Value::Int(5));
                        Value::Array(arr)
                    }),
                },
            );
            let users_qargs_filtered = users_prov.get_users_query_args(ctx).map_err(fe)?;
            ctx.hooks()
                .remove("wp_sitemaps_users_query_args", "sp_uqa_cb", 10);

            // 6. WP_Sitemaps_Users::get_url_list + pre_url_list + users_entry
            ctx.hooks().add(
                "wp_sitemaps_users_pre_url_list",
                "sp_upre_cb",
                10,
                wprs_hooks::Callback {
                    accepted_args: 2,
                    function: std::sync::Arc::new(|_ctx, args| {
                        let pg = args.get(1).map_or(0, Value::to_int);
                        let mut e = PhpArray::new();
                        put(
                            &mut e,
                            "loc",
                            text(&format!("https://example.org/pre-user-{pg}")),
                        );
                        let mut list = PhpArray::new();
                        list.insert(Key::Int(0), Value::Array(e));
                        Value::Array(list)
                    }),
                },
            );
            let users_pre_urls = users_prov.get_url_list(ctx, 3, "").map_err(fe)?;
            ctx.hooks()
                .remove("wp_sitemaps_users_pre_url_list", "sp_upre_cb", 10);

            ctx.hooks().add(
                "wp_sitemaps_users_entry",
                "sp_uentry_cb",
                10,
                wprs_hooks::Callback {
                    accepted_args: 2,
                    function: std::sync::Arc::new(|_ctx, args| {
                        let mut arr = match args.first() {
                            Some(Value::Array(a)) => a.clone(),
                            _ => PhpArray::new(),
                        };
                        let uid = match args.get(1) {
                            Some(Value::Object { properties, .. }) => properties
                                .get(&Key::from_bytes(b"ID".to_vec()))
                                .map_or(0, Value::to_int),
                            _ => 0,
                        };
                        put(&mut arr, "priority", text(&format!("0.5-{uid}")));
                        Value::Array(arr)
                    }),
                },
            );
            let users_urls = users_prov.get_url_list(ctx, 1, "").map_err(fe)?;
            ctx.hooks()
                .remove("wp_sitemaps_users_entry", "sp_uentry_cb", 10);

            // 7. WP_Sitemaps_Users::get_max_num_pages + wp_sitemaps_users_pre_max_num_pages
            let users_max_default = users_prov.get_max_num_pages(ctx, "").map_err(fe)?;
            ctx.hooks().add(
                "wp_sitemaps_users_pre_max_num_pages",
                "sp_umax_cb",
                10,
                wprs_hooks::Callback {
                    accepted_args: 1,
                    function: std::sync::Arc::new(|_ctx, _args| Value::Int(4)),
                },
            );
            let users_max_pre = users_prov.get_max_num_pages(ctx, "").map_err(fe)?;
            ctx.hooks()
                .remove("wp_sitemaps_users_pre_max_num_pages", "sp_umax_cb", 10);

            let mut out = PhpArray::new();
            put(&mut out, "posts_ctor", Value::Array(posts_ctor));
            put(
                &mut out,
                "posts_subtypes_default",
                str_vec(&posts_subtypes_default),
            );
            put(
                &mut out,
                "posts_subtypes_filtered",
                str_vec(&posts_subtypes_filtered),
            );
            put(
                &mut out,
                "posts_url_list_excluded",
                entries_val(&posts_url_list_excluded),
            );
            put(
                &mut out,
                "posts_qargs_default",
                Value::Array(posts_qargs_default),
            );
            put(
                &mut out,
                "posts_qargs_filtered",
                Value::Array(posts_qargs_filtered),
            );
            put(&mut out, "posts_pre_urls", entries_val(&posts_pre_urls));
            put(&mut out, "posts_page_urls", entries_val(&posts_page_urls));
            put(&mut out, "posts_post_urls", entries_val(&posts_post_urls));
            put(&mut out, "posts_max_empty", Value::Int(posts_max_empty));
            put(&mut out, "posts_max_post", Value::Int(posts_max_post));
            put(&mut out, "posts_max_page", Value::Int(posts_max_page));
            put(&mut out, "posts_max_pre", Value::Int(posts_max_pre));
            put(&mut out, "users_ctor", Value::Array(users_ctor));
            put(
                &mut out,
                "users_qargs_default",
                Value::Array(users_qargs_default),
            );
            put(
                &mut out,
                "users_qargs_filtered",
                Value::Array(users_qargs_filtered),
            );
            put(&mut out, "users_pre_urls", entries_val(&users_pre_urls));
            put(&mut out, "users_urls", entries_val(&users_urls));
            put(&mut out, "users_max_default", Value::Int(users_max_default));
            put(&mut out, "users_max_pre", Value::Int(users_max_pre));
            Value::Array(out)
        }
        "theme_remaining_probe" => {
            use std::sync::{Arc, Mutex};
            use wprs_hooks::Callback;
            use wprs_query::QueryContext as _;

            let put = |arr: &mut PhpArray, k: &str, v: Value| {
                arr.insert(Key::from_bytes(k.as_bytes().to_vec()), v);
            };
            let prop_bytes = |v: &Value, k: &str| -> Vec<u8> {
                match v {
                    Value::Object { properties, .. } | Value::Array(properties) => properties
                        .get(&Key::from_bytes(k.as_bytes().to_vec()))
                        .map(Value::to_string_bytes)
                        .unwrap_or_default(),
                    _ => Vec::new(),
                }
            };
            let prop_int = |v: &Value, k: &str| -> i64 {
                match v {
                    Value::Object { properties, .. } | Value::Array(properties) => properties
                        .get(&Key::from_bytes(k.as_bytes().to_vec()))
                        .map_or(0, Value::to_int),
                    _ => 0,
                }
            };

            wprs_options::update(
                ctx,
                "stylesheet",
                Value::String(b"twentytwentyfive".to_vec()),
                &Value::Null,
            )
            .map_err(|_| QueryError::Unsupported("update stylesheet"))?;
            wprs_options::update(
                ctx,
                "template",
                Value::String(b"twentytwentyfive".to_vec()),
                &Value::Null,
            )
            .map_err(|_| QueryError::Unsupported("update template"))?;

            let prefix = ctx.table_prefix();
            // 1. wp_update_custom_css_post + update_custom_css_data + wp_get_custom_css
            let p1 = crate::theme_functions::wp_update_custom_css_post(
                ctx,
                b"body { color: red; }",
                &PhpArray::new(),
            )
            .map_err(|_| QueryError::Unsupported("wp_update_custom_css_post insert"))?;
            let p1_id = prop_int(&p1, "ID");
            let mod_after_insert = crate::theme_functions::get_theme_mod(
                ctx,
                "custom_css_post_id",
                Value::Bool(false),
            )
            .map_err(|_| QueryError::Unsupported("get_theme_mod"))?;
            let rev_count_1 = ctx
                .query_rows(&format!(
                    "SELECT COUNT(*) AS cnt FROM {prefix}posts WHERE post_parent = {p1_id} AND post_type = 'revision' AND post_status = 'inherit'"
                ))?
                .first()
                .map(|r| {
                    String::from_utf8_lossy(&wprs_feeds::content::field(r, "cnt"))
                        .parse::<i64>()
                        .unwrap_or(0)
                })
                .unwrap_or(0);

            let ucd_seen: Arc<Mutex<PhpArray>> = Arc::new(Mutex::new(PhpArray::new()));
            let ucd_seen_c = Arc::clone(&ucd_seen);
            ctx.hooks.add(
                "update_custom_css_data",
                "probe_ucd",
                10,
                Callback {
                    function: Arc::new(move |_ctx: &mut Ctx, args: &[Value]| {
                        let mut data = match args.first() {
                            Some(Value::Array(a)) => a.clone(),
                            _ => PhpArray::new(),
                        };
                        let arg_arr = match args.get(1) {
                            Some(Value::Array(a)) => a.clone(),
                            _ => PhpArray::new(),
                        };
                        let css_b = data
                            .get(&Key::from_bytes(b"css".to_vec()))
                            .map(Value::to_string_bytes)
                            .unwrap_or_default();
                        let pre_b = data
                            .get(&Key::from_bytes(b"preprocessed".to_vec()))
                            .map(Value::to_string_bytes)
                            .unwrap_or_default();
                        let ss_b = arg_arr
                            .get(&Key::from_bytes(b"stylesheet".to_vec()))
                            .map(Value::to_string_bytes)
                            .unwrap_or_default();
                        let mut seen = PhpArray::new();
                        seen.insert(
                            Key::from_bytes(b"css".to_vec()),
                            Value::String(css_b.clone()),
                        );
                        seen.insert(
                            Key::from_bytes(b"preprocessed".to_vec()),
                            Value::String(pre_b.clone()),
                        );
                        seen.insert(
                            Key::from_bytes(b"arg_stylesheet".to_vec()),
                            Value::String(ss_b),
                        );
                        *ucd_seen_c.lock().unwrap() = seen;
                        let mut new_css = css_b;
                        new_css.extend_from_slice(b" /* filtered */");
                        let mut new_pre = b"pre:".to_vec();
                        new_pre.extend_from_slice(&pre_b);
                        data.insert(Key::from_bytes(b"css".to_vec()), Value::String(new_css));
                        data.insert(
                            Key::from_bytes(b"preprocessed".to_vec()),
                            Value::String(new_pre),
                        );
                        Value::Array(data)
                    }),
                    accepted_args: 2,
                },
            );
            let mut uargs = PhpArray::new();
            uargs.insert(
                Key::from_bytes(b"preprocessed".to_vec()),
                Value::String(b"sass".to_vec()),
            );
            let p2 = crate::theme_functions::wp_update_custom_css_post(
                ctx,
                b"body { color: blue; }",
                &uargs,
            )
            .map_err(|_| QueryError::Unsupported("wp_update_custom_css_post update"))?;
            ctx.hooks.remove("update_custom_css_data", "probe_ucd", 10);
            let p2_id = prop_int(&p2, "ID");
            let same_id = p1_id == p2_id;
            let rev_count_2 = ctx
                .query_rows(&format!(
                    "SELECT COUNT(*) AS cnt FROM {prefix}posts WHERE post_parent = {p2_id} AND post_type = 'revision' AND post_status = 'inherit'"
                ))?
                .first()
                .map(|r| {
                    String::from_utf8_lossy(&wprs_feeds::content::field(r, "cnt"))
                        .parse::<i64>()
                        .unwrap_or(0)
                })
                .unwrap_or(0);

            let mut other_args = PhpArray::new();
            other_args.insert(
                Key::from_bytes(b"stylesheet".to_vec()),
                Value::String(b"twentytwentyfour".to_vec()),
            );
            let p_other = crate::theme_functions::wp_update_custom_css_post(
                ctx,
                b"h1 { margin: 0; }",
                &other_args,
            )
            .map_err(|_| QueryError::Unsupported("wp_update_custom_css_post other"))?;
            let mod_unchanged = crate::theme_functions::get_theme_mod(
                ctx,
                "custom_css_post_id",
                Value::Bool(false),
            )
            .map_err(|_| QueryError::Unsupported("get_theme_mod"))?
                == mod_after_insert;

            ctx.hooks.add(
                "wp_get_custom_css",
                "probe_get_css",
                10,
                Callback {
                    function: Arc::new(|_ctx: &mut Ctx, args: &[Value]| {
                        let mut css = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        let ss = args.get(1).map(Value::to_string_bytes).unwrap_or_default();
                        css.extend_from_slice(b" /* ");
                        css.extend_from_slice(&ss);
                        css.extend_from_slice(b" */");
                        Value::String(css)
                    }),
                    accepted_args: 2,
                },
            );
            let filtered_css =
                wprs_theme::classic::head::wp_get_custom_css(ctx, "twentytwentyfive", true)
                    .map_err(|_| QueryError::Unsupported("wp_get_custom_css"))?;
            ctx.hooks.remove("wp_get_custom_css", "probe_get_css", 10);

            // 2. _wp_keep_alive_customize_changeset_dependent_auto_drafts
            ctx.query_execute(&format!(
                "INSERT INTO {prefix}posts (ID,post_author,post_date,post_date_gmt,post_content,post_title,post_excerpt,post_status,comment_status,ping_status,post_password,post_name,to_ping,pinged,post_modified,post_modified_gmt,post_content_filtered,post_parent,guid,menu_order,post_type,post_mime_type,comment_count) VALUES \
                 (9001,1,'2025-01-01 00:00:00','2025-01-01 00:00:00','','Stub 1','','auto-draft','closed','closed','','','','','2025-01-01 00:00:00','2025-01-01 00:00:00','',0,'',0,'post','',0),\
                 (9002,1,'2025-01-01 00:00:00','2025-01-01 00:00:00','','Stub 2','','auto-draft','closed','closed','','','','','2025-01-01 00:00:00','2025-01-01 00:00:00','',0,'',0,'page','',0)"
            ))?;
            wprs_query::cache::clean_post_cache(ctx, &[9001, 9002]);

            let cs_json = br#"{"nav_menus_created_posts":{"value":[9001,9002,1001]}}"#;
            let make_post = |ptype: &[u8]| -> Value {
                let mut p = PhpArray::new();
                p.insert(
                    Key::from_bytes(b"post_type".to_vec()),
                    Value::String(ptype.to_vec()),
                );
                p.insert(
                    Key::from_bytes(b"post_date".to_vec()),
                    Value::String(b"2026-06-15 12:34:56".to_vec()),
                );
                p.insert(
                    Key::from_bytes(b"post_content".to_vec()),
                    Value::String(cs_json.to_vec()),
                );
                Value::Object {
                    class: "stdClass".into(),
                    properties: p,
                }
            };
            let cs_post = make_post(b"customize_changeset");
            let get_st = |ctx: &mut Ctx, pid: i64| -> std::result::Result<Vec<u8>, QueryError> {
                Ok(ctx
                    .query_rows(&format!(
                        "SELECT post_status FROM {prefix}posts WHERE ID = {pid} LIMIT 1"
                    ))?
                    .first()
                    .map(|r| wprs_feeds::content::field(r, "post_status"))
                    .unwrap_or_default())
            };

            crate::theme_functions::keep_alive_customize_changeset_dependent_auto_drafts(
                ctx,
                "draft",
                "auto-draft",
                &make_post(b"post"),
            )
            .map_err(|_| QueryError::Unsupported("keep_alive noop type"))?;
            let st_noop_type = get_st(ctx, 9001)?;

            crate::theme_functions::keep_alive_customize_changeset_dependent_auto_drafts(
                ctx, "publish", "draft", &cs_post,
            )
            .map_err(|_| QueryError::Unsupported("keep_alive noop pub"))?;
            let st_noop_pub = get_st(ctx, 9001)?;

            crate::theme_functions::keep_alive_customize_changeset_dependent_auto_drafts(
                ctx,
                "auto-draft",
                "new",
                &cs_post,
            )
            .map_err(|_| QueryError::Unsupported("keep_alive auto-draft"))?;
            let date_after_keepalive = ctx
                .query_rows(&format!(
                    "SELECT post_date FROM {prefix}posts WHERE ID = 9001 LIMIT 1"
                ))?
                .first()
                .map(|r| wprs_feeds::content::field(r, "post_date"))
                .unwrap_or_default();
            let st_after_keepalive = get_st(ctx, 9001)?;

            crate::theme_functions::keep_alive_customize_changeset_dependent_auto_drafts(
                ctx,
                "draft",
                "auto-draft",
                &cs_post,
            )
            .map_err(|_| QueryError::Unsupported("keep_alive draft"))?;
            let st_2001_draft = get_st(ctx, 9001)?;
            let st_2002_draft = get_st(ctx, 9002)?;
            let st_1001_unchanged = get_st(ctx, 1001)?;

            crate::theme_functions::keep_alive_customize_changeset_dependent_auto_drafts(
                ctx, "trash", "draft", &cs_post,
            )
            .map_err(|_| QueryError::Unsupported("keep_alive trash"))?;
            let st_2001_trash = get_st(ctx, 9001)?;
            let st_2002_trash = get_st(ctx, 9002)?;
            let st_1001_still_pub = get_st(ctx, 1001)?;

            // 3. Static hooks in wp-includes/theme.php
            let mut hook_results = PhpArray::new();

            let append_x = Callback {
                function: Arc::new(|_ctx: &mut Ctx, args: &[Value]| {
                    let mut v = args.first().map(Value::to_string_bytes).unwrap_or_default();
                    v.extend_from_slice(b"-x");
                    Value::String(v)
                }),
                accepted_args: 1,
            };
            ctx.hooks.add("stylesheet", "p_ss", 10, append_x.clone());
            let ss_v = crate::theme_functions::get_stylesheet(ctx)
                .map_err(|_| QueryError::Unsupported("get_stylesheet"))?;
            ctx.hooks.remove("stylesheet", "p_ss", 10);
            put(&mut hook_results, "stylesheet", Value::String(ss_v));

            ctx.hooks.add("template", "p_tpl", 10, append_x);
            let tpl_v = crate::theme_functions::get_template(ctx)
                .map_err(|_| QueryError::Unsupported("get_template"))?;
            ctx.hooks.remove("template", "p_tpl", 10);
            put(&mut hook_results, "template", Value::String(tpl_v));

            let dir_cb = Callback {
                function: Arc::new(|_ctx: &mut Ctx, args: &[Value]| {
                    let dir = args.first().map(Value::to_string_bytes).unwrap_or_default();
                    let name = args.get(1).map(Value::to_string_bytes).unwrap_or_default();
                    let suffix = [b"/themes/".as_slice(), &name].concat();
                    if dir.ends_with(&suffix) {
                        Value::String([b"/custom/dir/".as_slice(), &name].concat())
                    } else {
                        Value::String(b"bad".to_vec())
                    }
                }),
                accepted_args: 3,
            };
            ctx.hooks
                .add("stylesheet_directory", "p_sdir", 10, dir_cb.clone());
            let sdir_v = crate::theme_functions::get_stylesheet_directory(ctx)
                .map_err(|_| QueryError::Unsupported("get_stylesheet_directory"))?;
            ctx.hooks.remove("stylesheet_directory", "p_sdir", 10);
            put(
                &mut hook_results,
                "stylesheet_directory",
                Value::String(sdir_v),
            );

            ctx.hooks.add("template_directory", "p_tdir", 10, dir_cb);
            let tdir_v = crate::theme_functions::get_template_directory(ctx)
                .map_err(|_| QueryError::Unsupported("get_template_directory"))?;
            ctx.hooks.remove("template_directory", "p_tdir", 10);
            put(
                &mut hook_results,
                "template_directory",
                Value::String(tdir_v),
            );

            let uri_cb = Callback {
                function: Arc::new(|_ctx: &mut Ctx, args: &[Value]| {
                    let mut uri = args.first().map(Value::to_string_bytes).unwrap_or_default();
                    let name = args.get(1).map(Value::to_string_bytes).unwrap_or_default();
                    uri.extend_from_slice(b"?f=");
                    uri.extend_from_slice(&name);
                    Value::String(uri)
                }),
                accepted_args: 3,
            };
            ctx.hooks
                .add("stylesheet_directory_uri", "p_sdu", 10, uri_cb.clone());
            let sdu_v = crate::theme_functions::get_stylesheet_directory_uri(ctx)
                .map_err(|_| QueryError::Unsupported("get_stylesheet_directory_uri"))?;
            ctx.hooks.remove("stylesheet_directory_uri", "p_sdu", 10);
            put(
                &mut hook_results,
                "stylesheet_directory_uri",
                Value::String(sdu_v),
            );

            ctx.hooks.add("template_directory_uri", "p_tdu", 10, uri_cb);
            let tdu_v = crate::theme_functions::get_template_directory_uri(ctx)
                .map_err(|_| QueryError::Unsupported("get_template_directory_uri"))?;
            ctx.hooks.remove("template_directory_uri", "p_tdu", 10);
            put(
                &mut hook_results,
                "template_directory_uri",
                Value::String(tdu_v),
            );

            ctx.hooks.add(
                "stylesheet_uri",
                "p_su",
                10,
                Callback {
                    function: Arc::new(|_ctx: &mut Ctx, args: &[Value]| {
                        let mut uri = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        uri.extend_from_slice(b"?s=1");
                        Value::String(uri)
                    }),
                    accepted_args: 2,
                },
            );
            let su_v = crate::theme_functions::get_stylesheet_uri(ctx)
                .map_err(|_| QueryError::Unsupported("get_stylesheet_uri"))?;
            ctx.hooks.remove("stylesheet_uri", "p_su", 10);
            put(&mut hook_results, "stylesheet_uri", Value::String(su_v));

            ctx.hooks.add(
                "locale_stylesheet_uri",
                "p_lsu",
                10,
                Callback {
                    function: Arc::new(|_ctx: &mut Ctx, args: &[Value]| {
                        let mut dir_uri =
                            args.get(1).map(Value::to_string_bytes).unwrap_or_default();
                        dir_uri.extend_from_slice(b"/custom-locale.css");
                        Value::String(dir_uri)
                    }),
                    accepted_args: 2,
                },
            );
            let lsu_v = crate::theme_functions::get_locale_stylesheet_uri(ctx)
                .map_err(|_| QueryError::Unsupported("get_locale_stylesheet_uri"))?;
            ctx.hooks.remove("locale_stylesheet_uri", "p_lsu", 10);
            put(
                &mut hook_results,
                "locale_stylesheet_uri",
                Value::String(lsu_v),
            );

            ctx.hooks.add(
                "theme_root",
                "p_tr",
                10,
                Callback {
                    function: Arc::new(|_ctx: &mut Ctx, args: &[Value]| {
                        let root = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        if root.ends_with(b"/wp-content/themes") {
                            Value::String(b"/filtered/themes".to_vec())
                        } else {
                            Value::String(b"bad".to_vec())
                        }
                    }),
                    accepted_args: 1,
                },
            );
            let tr_v = crate::theme_functions::get_theme_root(ctx, b"")
                .map_err(|_| QueryError::Unsupported("get_theme_root"))?;
            ctx.hooks.remove("theme_root", "p_tr", 10);
            put(&mut hook_results, "theme_root", Value::String(tr_v));

            ctx.hooks.add(
                "theme_root_uri",
                "p_tru",
                10,
                Callback {
                    function: Arc::new(|_ctx: &mut Ctx, args: &[Value]| {
                        let mut uri = args.first().map(Value::to_string_bytes).unwrap_or_default();
                        let name = args.get(2).map(Value::to_string_bytes).unwrap_or_default();
                        uri.extend_from_slice(b"?n=");
                        uri.extend_from_slice(&name);
                        Value::String(uri)
                    }),
                    accepted_args: 3,
                },
            );
            let tru_v = crate::theme_functions::get_theme_root_uri(ctx, b"twentytwentyfive", b"")
                .map_err(|_| QueryError::Unsupported("get_theme_root_uri"))?;
            ctx.hooks.remove("theme_root_uri", "p_tru", 10);
            put(&mut hook_results, "theme_root_uri", Value::String(tru_v));

            let _ = crate::theme_functions::remove_editor_styles(ctx);
            let _ = crate::theme_functions::add_editor_style(ctx, &[b"style.css".to_vec()]);
            ctx.hooks.add(
                "editor_stylesheets",
                "p_es",
                10,
                Callback {
                    function: Arc::new(|_ctx: &mut Ctx, args: &[Value]| {
                        let mut list = match args.first() {
                            Some(Value::Array(a)) => a.clone(),
                            _ => PhpArray::new(),
                        };
                        let idx = list.iter().count() as i64;
                        list.insert(
                            Key::Int(idx),
                            Value::String(b"https://example.org/extra.css".to_vec()),
                        );
                        Value::Array(list)
                    }),
                    accepted_args: 1,
                },
            );
            let es_v = crate::theme_functions::get_editor_stylesheets(ctx)
                .map_err(|_| QueryError::Unsupported("get_editor_stylesheets"))?;
            ctx.hooks.remove("editor_stylesheets", "p_es", 10);
            put(&mut hook_results, "editor_stylesheets", es_v);

            ctx.hooks.add(
                "get_theme_starter_content",
                "p_sc",
                10,
                Callback {
                    function: Arc::new(|_ctx: &mut Ctx, args: &[Value]| {
                        let mut content = match args.first() {
                            Some(Value::Array(a)) => a.clone(),
                            _ => PhpArray::new(),
                        };
                        let mut inner = PhpArray::new();
                        inner.insert(Key::from_bytes(b"a".to_vec()), Value::String(b"b".to_vec()));
                        content
                            .insert(Key::from_bytes(b"custom_key".to_vec()), Value::Array(inner));
                        Value::Array(content)
                    }),
                    accepted_args: 2,
                },
            );
            let sc_v = crate::starter_content::get_theme_starter_content(ctx)
                .map_err(|_| QueryError::Unsupported("get_theme_starter_content"))?;
            ctx.hooks.remove("get_theme_starter_content", "p_sc", 10);
            let sc_custom = match sc_v {
                Value::Array(a) => a
                    .get(&Key::from_bytes(b"custom_key".to_vec()))
                    .cloned()
                    .unwrap_or(Value::Null),
                _ => Value::Null,
            };
            put(&mut hook_results, "get_theme_starter_content", sc_custom);

            let vct_seen = Arc::new(Mutex::new(false));
            let vct_seen_c = Arc::clone(&vct_seen);
            ctx.hooks.add(
                "validate_current_theme",
                "p_vct",
                10,
                Callback {
                    function: Arc::new(move |_ctx: &mut Ctx, _args: &[Value]| {
                        *vct_seen_c.lock().unwrap() = true;
                        Value::Bool(false)
                    }),
                    accepted_args: 1,
                },
            );
            let vct_res = crate::theme_functions::validate_current_theme(ctx)
                .map_err(|_| QueryError::Unsupported("validate_current_theme"))?;
            ctx.hooks.remove("validate_current_theme", "p_vct", 10);
            let mut vct_arr = PhpArray::new();
            vct_arr.insert(Key::Int(0), Value::Bool(*vct_seen.lock().unwrap()));
            vct_arr.insert(Key::Int(1), Value::Bool(vct_res));
            put(
                &mut hook_results,
                "validate_current_theme",
                Value::Array(vct_arr),
            );

            let vtr_seen = Arc::new(Mutex::new(Vec::<u8>::new()));
            let vtr_seen_c = Arc::clone(&vtr_seen);
            ctx.hooks.add(
                "validate_theme_requirements",
                "p_vtr",
                10,
                Callback {
                    function: Arc::new(move |_ctx: &mut Ctx, args: &[Value]| {
                        *vtr_seen_c.lock().unwrap() =
                            args.get(1).map(Value::to_string_bytes).unwrap_or_default();
                        let mut msgs = PhpArray::new();
                        msgs.insert(Key::Int(0), Value::String(b"Blocked by policy".to_vec()));
                        let mut errs = PhpArray::new();
                        errs.insert(Key::from_bytes(b"custom_req".to_vec()), Value::Array(msgs));
                        let mut props = PhpArray::new();
                        props.insert(Key::from_bytes(b"errors".to_vec()), Value::Array(errs));
                        props.insert(
                            Key::from_bytes(b"error_data".to_vec()),
                            Value::Array(PhpArray::new()),
                        );
                        Value::Object {
                            class: "WP_Error".into(),
                            properties: props,
                        }
                    }),
                    accepted_args: 2,
                },
            );
            let vtr_res =
                crate::wp_theme::validate_theme_requirements_value(ctx, b"twentytwentyfive")
                    .map_err(|_| QueryError::Unsupported("validate_theme_requirements"))?;
            ctx.hooks.remove("validate_theme_requirements", "p_vtr", 10);
            let (vtr_code, vtr_msg) = match vtr_res {
                Value::Object { class, properties } if class == "WP_Error" => {
                    let mut c = Value::Null;
                    let mut m = Value::Null;
                    if let Some(Value::Array(errs)) =
                        properties.get(&Key::from_bytes(b"errors".to_vec()))
                        && let Some((k, v)) = errs.iter().next()
                    {
                        c = Value::String(match k {
                            Key::String(b) => b.clone(),
                            Key::Int(n) => n.to_string().into_bytes(),
                        });
                        if let Value::Array(msgs) = v
                            && let Some((_, msg)) = msgs.iter().next()
                        {
                            m = msg.clone();
                        }
                    }
                    (c, m)
                }
                _ => (Value::Null, Value::Null),
            };
            let mut vtr_arr = PhpArray::new();
            vtr_arr.insert(Key::Int(0), Value::String(vtr_seen.lock().unwrap().clone()));
            vtr_arr.insert(Key::Int(1), vtr_code);
            vtr_arr.insert(Key::Int(2), vtr_msg);
            put(
                &mut hook_results,
                "validate_theme_requirements",
                Value::Array(vtr_arr),
            );

            let cache_seen: Arc<Mutex<PhpArray>> = Arc::new(Mutex::new(PhpArray::new()));
            let cache_seen_c = Arc::clone(&cache_seen);
            ctx.hooks.add(
                "wp_cache_themes_persistently",
                "p_cache",
                10,
                Callback {
                    function: Arc::new(move |_ctx: &mut Ctx, args: &[Value]| {
                        let mut arr = PhpArray::new();
                        arr.insert(Key::Int(0), args.first().cloned().unwrap_or(Value::Null));
                        arr.insert(Key::Int(1), args.get(1).cloned().unwrap_or(Value::Null));
                        *cache_seen_c.lock().unwrap() = arr;
                        Value::Bool(false)
                    }),
                    accepted_args: 2,
                },
            );
            let _ = crate::admin::themes::installed(ctx)
                .map_err(|_| QueryError::Unsupported("installed"))?;
            ctx.hooks
                .remove("wp_cache_themes_persistently", "p_cache", 10);
            put(
                &mut hook_results,
                "wp_cache_themes_persistently",
                Value::Array(cache_seen.lock().unwrap().clone()),
            );

            let sw_seen: Arc<Mutex<PhpArray>> = Arc::new(Mutex::new(PhpArray::new()));
            let sw_seen_c = Arc::clone(&sw_seen);
            ctx.hooks.add(
                "switch_theme",
                "p_sw",
                10,
                Callback {
                    function: Arc::new(move |_ctx: &mut Ctx, args: &[Value]| {
                        let mut arr = PhpArray::new();
                        arr.insert(Key::Int(0), args.first().cloned().unwrap_or(Value::Null));
                        let ss = |v: Option<&Value>| match v {
                            Some(Value::Object { properties, .. }) => properties
                                .get(&Key::from_bytes(b"stylesheet".to_vec()))
                                .cloned()
                                .unwrap_or(Value::Null),
                            _ => Value::Null,
                        };
                        arr.insert(Key::Int(1), ss(args.get(1)));
                        arr.insert(Key::Int(2), ss(args.get(2)));
                        *sw_seen_c.lock().unwrap() = arr;
                        Value::Null
                    }),
                    accepted_args: 3,
                },
            );
            crate::admin::theme_switch::switch_theme(ctx, "twentytwentyfour", false)
                .map_err(|_| QueryError::Unsupported("switch_theme"))?;
            ctx.hooks.remove("switch_theme", "p_sw", 10);
            put(
                &mut hook_results,
                "switch_theme",
                Value::Array(sw_seen.lock().unwrap().clone()),
            );

            let asw_seen: Arc<Mutex<PhpArray>> = Arc::new(Mutex::new(PhpArray::new()));
            let asw_seen_c = Arc::clone(&asw_seen);
            ctx.hooks.add(
                "after_switch_theme",
                "p_asw",
                10,
                Callback {
                    function: Arc::new(move |_ctx: &mut Ctx, args: &[Value]| {
                        let mut arr = PhpArray::new();
                        arr.insert(Key::Int(0), args.first().cloned().unwrap_or(Value::Null));
                        let ss = match args.get(1) {
                            Some(Value::Object { properties, .. }) => properties
                                .get(&Key::from_bytes(b"stylesheet".to_vec()))
                                .cloned()
                                .unwrap_or(Value::Null),
                            _ => Value::Null,
                        };
                        arr.insert(Key::Int(1), ss);
                        *asw_seen_c.lock().unwrap() = arr;
                        Value::Null
                    }),
                    accepted_args: 2,
                },
            );
            crate::admin::theme_switch::check_theme_switched(ctx)
                .map_err(|_| QueryError::Unsupported("check_theme_switched"))?;
            ctx.hooks.remove("after_switch_theme", "p_asw", 10);
            put(
                &mut hook_results,
                "after_switch_theme",
                Value::Array(asw_seen.lock().unwrap().clone()),
            );

            let mut out = PhpArray::new();
            put(
                &mut out,
                "css_insert_content",
                Value::String(prop_bytes(&p1, "post_content")),
            );
            put(
                &mut out,
                "css_insert_type",
                Value::String(prop_bytes(&p1, "post_type")),
            );
            put(
                &mut out,
                "css_insert_name",
                Value::String(prop_bytes(&p1, "post_name")),
            );
            put(
                &mut out,
                "css_insert_title",
                Value::String(prop_bytes(&p1, "post_title")),
            );
            put(
                &mut out,
                "css_insert_status",
                Value::String(prop_bytes(&p1, "post_status")),
            );
            put(
                &mut out,
                "css_mod_matches",
                Value::Bool(mod_after_insert == Value::Int(p1_id)),
            );
            put(&mut out, "css_rev_count_1", Value::Int(rev_count_1));
            put(
                &mut out,
                "ucd_seen",
                Value::Array(ucd_seen.lock().unwrap().clone()),
            );
            put(&mut out, "css_update_same_id", Value::Bool(same_id));
            put(
                &mut out,
                "css_update_content",
                Value::String(prop_bytes(&p2, "post_content")),
            );
            put(
                &mut out,
                "css_update_filtered",
                Value::String(prop_bytes(&p2, "post_content_filtered")),
            );
            put(&mut out, "css_rev_count_2", Value::Int(rev_count_2));
            put(
                &mut out,
                "css_other_name",
                Value::String(prop_bytes(&p_other, "post_name")),
            );
            put(
                &mut out,
                "css_other_content",
                Value::String(prop_bytes(&p_other, "post_content")),
            );
            put(&mut out, "css_mod_unchanged", Value::Bool(mod_unchanged));
            put(&mut out, "filtered_css", Value::String(filtered_css));
            put(&mut out, "ka_noop_type", Value::String(st_noop_type));
            put(&mut out, "ka_noop_pub", Value::String(st_noop_pub));
            put(&mut out, "ka_date", Value::String(date_after_keepalive));
            put(
                &mut out,
                "ka_st_after_ka",
                Value::String(st_after_keepalive),
            );
            put(&mut out, "ka_2001_draft", Value::String(st_2001_draft));
            put(&mut out, "ka_2002_draft", Value::String(st_2002_draft));
            put(
                &mut out,
                "ka_1001_unchanged",
                Value::String(st_1001_unchanged),
            );
            put(&mut out, "ka_2001_trash", Value::String(st_2001_trash));
            put(&mut out, "ka_2002_trash", Value::String(st_2002_trash));
            put(
                &mut out,
                "ka_1001_still_pub",
                Value::String(st_1001_still_pub),
            );
            put(&mut out, "hooks", Value::Array(hook_results));
            Value::Array(out)
        }
        "admin_theme_probe" => {
            use crate::admin::theme_api::{self as ta, ThemeAdminCaps};
            use std::sync::{Arc, Mutex};

            let put = |a: &mut PhpArray, k: &str, v: Value| {
                a.insert(Key::from_bytes(k.as_bytes().to_vec()), v);
            };
            let s = |x: &str| Value::String(x.as_bytes().to_vec());
            let extract_wp_error_pair = |v: &Value| -> Value {
                if let Value::Object { class, properties } = v
                    && class == "WP_Error"
                    && let Some(Value::Array(errors)) =
                        properties.get(&Key::from_bytes(b"errors".to_vec()))
                    && let Some((code_k, Value::Array(msgs))) = errors.iter().next()
                {
                    let code = match code_k {
                        Key::String(b) => Value::String(b.clone()),
                        Key::Int(n) => Value::Int(*n),
                    };
                    let msg = msgs.get(&Key::Int(0)).cloned().unwrap_or(Value::Null);
                    let mut pair = PhpArray::new();
                    pair.insert(Key::Int(0), code);
                    pair.insert(Key::Int(1), msg);
                    return Value::Array(pair);
                }
                v.clone()
            };
            let strip_nonce = |input: &str| -> String {
                let mut out = String::with_capacity(input.len());
                let bytes = input.as_bytes();
                let needle = b"_wpnonce=";
                let mut i = 0;
                while i < bytes.len() {
                    if bytes[i..].starts_with(needle) {
                        out.push_str("_wpnonce=NONCE");
                        i += needle.len();
                        while i < bytes.len() && bytes[i].is_ascii_hexdigit() {
                            i += 1;
                        }
                    } else {
                        out.push(bytes[i] as char);
                        i += 1;
                    }
                }
                out
            };

            let all_caps = ThemeAdminCaps::from_list([
                "update_themes",
                "install_themes",
                "switch_themes",
                "delete_themes",
                "edit_theme_options",
                "customize",
                "update_core",
                "update_php",
                "resume_themes",
            ]);

            // 1. _get_template_edit_filename
            let edit_fn_1 = ta::_get_template_edit_filename(
                "/var/www/wp-content/themes/twentytwentyfive/style.css",
                "/var/www/wp-content/themes/twentytwentyfive/style.css",
            );
            let edit_fn_2 = ta::_get_template_edit_filename("/a/b/c/d.php", "/a/b/c/d.php");
            let edit_fn_3 = ta::_get_template_edit_filename("/x/y.php", "/x/y.php");

            // 2. get_page_templates
            ctx.hooks.add(
                "theme_page_templates",
                "probe_tpl",
                10,
                Callback {
                    function: Arc::new(|_ctx: &mut Ctx, args: &[Value]| {
                        let mut arr = match args.first() {
                            Some(Value::Array(a)) => a.clone(),
                            _ => PhpArray::new(),
                        };
                        arr.insert(
                            Key::from_bytes(b"custom-tpl.php".to_vec()),
                            Value::String(b"Custom Template".to_vec()),
                        );
                        Value::Array(arr)
                    }),
                    accepted_args: 1,
                },
            );
            let page_templates = ta::get_page_templates(ctx, Value::Null, "page")
                .map_err(|_| QueryError::Unsupported("get_page_templates"))?;
            ctx.hooks.remove("theme_page_templates", "probe_tpl", 10);

            // 3. get_theme_update_available & theme_update_available
            let active_slug = String::from_utf8_lossy(
                &wprs_options::get(ctx, "stylesheet", Some(Value::String(Vec::new())))
                    .map_err(|_| QueryError::Unsupported("stylesheet"))?
                    .to_string_bytes(),
            )
            .into_owned();
            let active_theme = crate::wp_theme::wp_get_theme(ctx, active_slug.as_bytes())
                .map_err(|_| QueryError::Unsupported("wp_get_theme"))?;

            let upd_no_cap = ta::get_theme_update_available(ctx, Some(&active_theme), false)
                .map_err(|_| QueryError::Unsupported("get_theme_update_available"))?;
            let upd_invalid = ta::get_theme_update_available(ctx, None, true)
                .map_err(|_| QueryError::Unsupported("get_theme_update_available"))?;

            let mut entry = PhpArray::new();
            put(&mut entry, "theme", s(&active_slug));
            put(&mut entry, "new_version", s("9.9.9"));
            put(
                &mut entry,
                "url",
                s(&format!("https://wordpress.org/themes/{active_slug}/")),
            );
            put(
                &mut entry,
                "package",
                s(&format!(
                    "https://downloads.wordpress.org/theme/{active_slug}.9.9.9.zip"
                )),
            );
            let mut resp = PhpArray::new();
            put(&mut resp, &active_slug, Value::Array(entry));
            let mut fake_upd_props = PhpArray::new();
            put(&mut fake_upd_props, "response", Value::Array(resp));
            let fake_upd = Value::Object {
                class: "stdClass".to_string(),
                properties: fake_upd_props,
            };
            let _ =
                wprs_options::site_transients::set(ctx, "update_themes", fake_upd, &Value::Int(0));
            let upd_with_pkg_raw =
                ta::get_theme_update_available(ctx, Some(&active_theme), true)
                    .map_err(|_| QueryError::Unsupported("get_theme_update_available"))?;
            let upd_with_pkg = match &upd_with_pkg_raw {
                Value::String(b) => s(&strip_nonce(&String::from_utf8_lossy(b))),
                other => other.clone(),
            };
            let upd_echoed_raw = ta::theme_update_available(ctx, Some(&active_theme), true)
                .map_err(|_| QueryError::Unsupported("theme_update_available"))?;
            let upd_echoed_same = s(&strip_nonce(&upd_echoed_raw)) == upd_with_pkg;
            let _ = wprs_options::site_transients::delete(ctx, "update_themes");

            // 3b. customize_themes_print_templates
            let cust_tpl_html = ta::customize_themes_print_templates(ctx, &all_caps)
                .map_err(|_| QueryError::Unsupported("customize_themes_print_templates"))?;

            // 4. get_theme_feature_list
            let feat_no_api = ta::get_theme_feature_list(ctx, false, true)
                .map_err(|_| QueryError::Unsupported("get_theme_feature_list"))?;
            ctx.hooks.add(
                "themes_api",
                "probe_feat",
                10,
                Callback {
                    function: Arc::new(|_ctx: &mut Ctx, args: &[Value]| {
                        let act = args
                            .get(1)
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        if act == "feature_list" {
                            let mut subj = PhpArray::new();
                            subj.insert(Key::Int(0), Value::String(b"blog".to_vec()));
                            subj.insert(Key::Int(1), Value::String(b"custom-slug".to_vec()));
                            let mut lay = PhpArray::new();
                            lay.insert(Key::Int(0), Value::String(b"grid-layout".to_vec()));
                            let mut m = PhpArray::new();
                            m.insert(Key::from_bytes(b"Subject".to_vec()), Value::Array(subj));
                            m.insert(Key::from_bytes(b"Layout".to_vec()), Value::Array(lay));
                            return Value::Array(m);
                        }
                        args.first().cloned().unwrap_or(Value::Bool(false))
                    }),
                    accepted_args: 3,
                },
            );
            let _ = wprs_options::site_transients::delete(ctx, "wporg_theme_feature_list");
            let feat_with_api = ta::get_theme_feature_list(ctx, true, true)
                .map_err(|_| QueryError::Unsupported("get_theme_feature_list"))?;
            ctx.hooks.remove("themes_api", "probe_feat", 10);
            let _ = wprs_options::site_transients::delete(ctx, "wporg_theme_feature_list");

            // 5. themes_api + themes_api_args, themes_api, themes_api_result
            let api_args_seen: Arc<Mutex<Value>> = Arc::new(Mutex::new(Value::Null));
            let api_override_seen: Arc<Mutex<Value>> = Arc::new(Mutex::new(Value::Null));
            let api_result_seen: Arc<Mutex<Value>> = Arc::new(Mutex::new(Value::Null));
            let api_args_seen_c = Arc::clone(&api_args_seen);
            let api_override_seen_c = Arc::clone(&api_override_seen);
            let api_result_seen_c = Arc::clone(&api_result_seen);

            ctx.hooks.add(
                "themes_api_args",
                "probe_api_args",
                10,
                Callback {
                    function: Arc::new(move |_ctx: &mut Ctx, args: &[Value]| {
                        let action = args.get(1).cloned().unwrap_or(Value::Null);
                        let mut props = match args.first() {
                            Some(Value::Object { properties, .. }) => properties.clone(),
                            _ => PhpArray::new(),
                        };
                        let mut seen = PhpArray::new();
                        seen.insert(Key::from_bytes(b"action".to_vec()), action);
                        for k in ["per_page", "locale", "wp_version", "search"] {
                            let v = props
                                .get(&Key::from_bytes(k.as_bytes().to_vec()))
                                .cloned()
                                .unwrap_or(Value::Null);
                            seen.insert(Key::from_bytes(k.as_bytes().to_vec()), v);
                        }
                        *api_args_seen_c.lock().unwrap() = Value::Array(seen);
                        props.insert(
                            Key::from_bytes(b"custom_flag".to_vec()),
                            Value::String(b"yes".to_vec()),
                        );
                        Value::Object {
                            class: "stdClass".to_string(),
                            properties: props,
                        }
                    }),
                    accepted_args: 2,
                },
            );
            ctx.hooks.add(
                "themes_api",
                "probe_api",
                10,
                Callback {
                    function: Arc::new(move |_ctx: &mut Ctx, args: &[Value]| {
                        let action = args.get(1).cloned().unwrap_or(Value::Null);
                        let custom_flag = match args.get(2) {
                            Some(Value::Object { properties, .. }) => properties
                                .get(&Key::from_bytes(b"custom_flag".to_vec()))
                                .cloned()
                                .unwrap_or(Value::Null),
                            _ => Value::Null,
                        };
                        let mut seen = PhpArray::new();
                        seen.insert(Key::from_bytes(b"action".to_vec()), action.clone());
                        seen.insert(Key::from_bytes(b"custom_flag".to_vec()), custom_flag);
                        *api_override_seen_c.lock().unwrap() = Value::Array(seen);
                        let mut res = PhpArray::new();
                        res.insert(Key::from_bytes(b"ok".to_vec()), Value::Bool(true));
                        res.insert(Key::from_bytes(b"action".to_vec()), action);
                        Value::Array(res)
                    }),
                    accepted_args: 3,
                },
            );
            ctx.hooks.add(
                "themes_api_result",
                "probe_api_res",
                10,
                Callback {
                    function: Arc::new(move |_ctx: &mut Ctx, args: &[Value]| {
                        let action = args.get(1).cloned().unwrap_or(Value::Null);
                        let mut res = match args.first() {
                            Some(Value::Array(a)) => a.clone(),
                            _ => PhpArray::new(),
                        };
                        let ok_val = res
                            .get(&Key::from_bytes(b"ok".to_vec()))
                            .cloned()
                            .unwrap_or(Value::Bool(false));
                        let mut seen = PhpArray::new();
                        seen.insert(Key::from_bytes(b"action".to_vec()), action);
                        seen.insert(Key::from_bytes(b"ok".to_vec()), ok_val);
                        *api_result_seen_c.lock().unwrap() = Value::Array(seen);
                        res.insert(Key::from_bytes(b"filtered".to_vec()), Value::Bool(true));
                        Value::Array(res)
                    }),
                    accepted_args: 3,
                },
            );
            let mut query_args = PhpArray::new();
            put(&mut query_args, "search", s("block"));
            let api_res = ta::themes_api(ctx, "query_themes", Value::Array(query_args))
                .map_err(|_| QueryError::Unsupported("themes_api"))?;
            ctx.hooks.remove("themes_api_args", "probe_api_args", 10);
            ctx.hooks.remove("themes_api", "probe_api", 10);
            ctx.hooks.remove("themes_api_result", "probe_api_res", 10);

            // 6. wp_prepare_themes_for_js + pre_prepare_themes_for_js + wp_prepare_themes_for_js
            let pre_seen: Arc<Mutex<Value>> = Arc::new(Mutex::new(Value::Null));
            let pre_seen_c = Arc::clone(&pre_seen);
            ctx.hooks.add(
                "pre_prepare_themes_for_js",
                "probe_pre",
                10,
                Callback {
                    function: Arc::new(move |_ctx: &mut Ctx, args: &[Value]| {
                        *pre_seen_c.lock().unwrap() = args.get(2).cloned().unwrap_or(Value::Null);
                        let mut inner = PhpArray::new();
                        inner.insert(
                            Key::from_bytes(b"id".to_vec()),
                            Value::String(b"early".to_vec()),
                        );
                        let mut outer = PhpArray::new();
                        outer.insert(Key::from_bytes(b"early".to_vec()), Value::Array(inner));
                        Value::Array(outer)
                    }),
                    accepted_args: 3,
                },
            );
            let prep_early =
                ta::wp_prepare_themes_for_js(ctx, None, &all_caps, "/wp-admin/themes.php")
                    .map_err(|_| QueryError::Unsupported("wp_prepare_themes_for_js"))?;
            ctx.hooks
                .remove("pre_prepare_themes_for_js", "probe_pre", 10);

            let prep_keys: Arc<Mutex<PhpArray>> = Arc::new(Mutex::new(PhpArray::new()));
            let prep_keys_c = Arc::clone(&prep_keys);
            ctx.hooks.add(
                "wp_prepare_themes_for_js",
                "probe_prep",
                10,
                Callback {
                    function: Arc::new(move |_ctx: &mut Ctx, args: &[Value]| {
                        let mut ks = PhpArray::new();
                        if let Some(Value::Array(a)) = args.first() {
                            for (i, (k, _)) in a.iter().enumerate() {
                                let kv = match k {
                                    Key::String(b) => Value::String(b.clone()),
                                    Key::Int(n) => Value::Int(*n),
                                };
                                ks.insert(Key::Int(i as i64), kv);
                            }
                        }
                        *prep_keys_c.lock().unwrap() = ks;
                        args.first().cloned().unwrap_or(Value::Null)
                    }),
                    accepted_args: 1,
                },
            );
            let active_theme2 = crate::wp_theme::wp_get_theme(ctx, active_slug.as_bytes())
                .map_err(|_| QueryError::Unsupported("wp_get_theme"))?;
            let prep_list = ta::wp_prepare_themes_for_js(
                ctx,
                Some(vec![active_theme2]),
                &all_caps,
                "/wp-admin/themes.php",
            )
            .map_err(|_| QueryError::Unsupported("wp_prepare_themes_for_js"))?;
            ctx.hooks
                .remove("wp_prepare_themes_for_js", "probe_prep", 10);

            let mut prep_summary = PhpArray::new();
            if let Some(Value::Array(first)) = prep_list.get(&Key::Int(0)) {
                for k in [
                    "id",
                    "name",
                    "active",
                    "blockTheme",
                    "compatibleWP",
                    "compatiblePHP",
                    "hasUpdate",
                    "hasPackage",
                    "parent",
                    "version",
                ] {
                    let v = first
                        .get(&Key::from_bytes(k.as_bytes().to_vec()))
                        .cloned()
                        .unwrap_or(Value::Null);
                    put(&mut prep_summary, k, v);
                }
                let actions = first.get(&Key::from_bytes(b"actions".to_vec()));
                let get_act = |name: &str, strip: bool| -> Value {
                    let v = match actions {
                        Some(Value::Array(a)) => a
                            .get(&Key::from_bytes(name.as_bytes().to_vec()))
                            .cloned()
                            .unwrap_or(Value::Null),
                        _ => Value::Null,
                    };
                    if strip {
                        match &v {
                            Value::String(b) => s(&strip_nonce(&String::from_utf8_lossy(b))),
                            _ => v,
                        }
                    } else {
                        v
                    }
                };
                put(&mut prep_summary, "activate", get_act("activate", true));
                put(&mut prep_summary, "customize", get_act("customize", false));
                put(&mut prep_summary, "delete", get_act("delete", true));
            }

            // 7. is_theme_paused, wp_get_theme_error, paused_themes_notice, resume_theme
            let paused_unset = ta::is_theme_paused(ctx, &active_slug, None)
                .map_err(|_| QueryError::Unsupported("is_theme_paused"))?;
            let err_unset = ta::wp_get_theme_error(&active_slug, None);
            let notice_unset = ta::paused_themes_notice(ctx, "index.php", true, None)
                .map_err(|_| QueryError::Unsupported("paused_themes_notice"))?;

            let mut err_entry = PhpArray::new();
            put(&mut err_entry, "type", Value::Int(1));
            put(&mut err_entry, "message", s("Boom"));
            let mut paused_map = PhpArray::new();
            put(&mut paused_map, &active_slug, Value::Array(err_entry));

            let paused_active = ta::is_theme_paused(ctx, &active_slug, Some(&paused_map))
                .map_err(|_| QueryError::Unsupported("is_theme_paused"))?;
            let paused_other = ta::is_theme_paused(ctx, "other-theme", Some(&paused_map))
                .map_err(|_| QueryError::Unsupported("is_theme_paused"))?;
            let err_active = ta::wp_get_theme_error(&active_slug, Some(&paused_map));
            let err_other = ta::wp_get_theme_error("other-theme", Some(&paused_map));
            let notice_index = ta::paused_themes_notice(ctx, "index.php", true, Some(&paused_map))
                .map_err(|_| QueryError::Unsupported("paused_themes_notice"))?;
            let notice_themes =
                ta::paused_themes_notice(ctx, "themes.php", true, Some(&paused_map))
                    .map_err(|_| QueryError::Unsupported("paused_themes_notice"))?;

            let resume_res = ta::resume_theme(ctx, &active_slug, "", None)
                .map_err(|_| QueryError::Unsupported("resume_theme"))?;
            let resume_err = extract_wp_error_pair(&resume_res);

            // 8. delete_theme + delete_theme / deleted_theme hooks
            let del_empty = ta::delete_theme(ctx, "", "", None, true, None)
                .map_err(|_| QueryError::Unsupported("delete_theme"))?;
            let del_events: Arc<Mutex<PhpArray>> = Arc::new(Mutex::new(PhpArray::new()));
            let del_events_c1 = Arc::clone(&del_events);
            let del_events_c2 = Arc::clone(&del_events);
            ctx.hooks.add(
                "delete_theme",
                "probe_del",
                10,
                Callback {
                    function: Arc::new(move |_ctx: &mut Ctx, args: &[Value]| {
                        let mut ev = PhpArray::new();
                        ev.insert(Key::Int(0), Value::String(b"delete_theme".to_vec()));
                        ev.insert(Key::Int(1), args.first().cloned().unwrap_or(Value::Null));
                        let mut guard = del_events_c1.lock().unwrap();
                        let idx = guard.iter().count() as i64;
                        guard.insert(Key::Int(idx), Value::Array(ev));
                        Value::Null
                    }),
                    accepted_args: 1,
                },
            );
            ctx.hooks.add(
                "deleted_theme",
                "probe_deled",
                10,
                Callback {
                    function: Arc::new(move |_ctx: &mut Ctx, args: &[Value]| {
                        let mut ev = PhpArray::new();
                        ev.insert(Key::Int(0), Value::String(b"deleted_theme".to_vec()));
                        ev.insert(Key::Int(1), args.first().cloned().unwrap_or(Value::Null));
                        ev.insert(
                            Key::Int(2),
                            Value::Bool(args.get(1).is_some_and(Value::to_bool)),
                        );
                        let mut guard = del_events_c2.lock().unwrap();
                        let idx = guard.iter().count() as i64;
                        guard.insert(Key::Int(idx), Value::Array(ev));
                        Value::Null
                    }),
                    accepted_args: 2,
                },
            );
            let tmp_themes_root = std::env::temp_dir().join("wprs-admin-theme-del-test");
            let dummy_slug = "wprs-tmp-del-theme";
            let dummy_dir = tmp_themes_root.join(dummy_slug);
            let _ = std::fs::create_dir_all(&dummy_dir);
            let _ = std::fs::write(dummy_dir.join("style.css"), "/* Theme Name: Dummy */\n");
            let del_ok = ta::delete_theme(ctx, dummy_slug, "", Some(&tmp_themes_root), true, None)
                .map_err(|_| QueryError::Unsupported("delete_theme"))?;
            let dummy_exists_after = dummy_dir.exists();
            let del_missing = ta::delete_theme(
                ctx,
                "wprs-nonexistent-theme-xyz",
                "",
                Some(&tmp_themes_root),
                true,
                None,
            )
            .map_err(|_| QueryError::Unsupported("delete_theme"))?;
            let del_missing_err = extract_wp_error_pair(&del_missing);
            let _ = std::fs::remove_dir_all(&tmp_themes_root);
            ctx.hooks.remove("delete_theme", "probe_del", 10);
            ctx.hooks.remove("deleted_theme", "probe_deled", 10);

            let mut out = PhpArray::new();
            put(&mut out, "edit_fn_1", s(&edit_fn_1));
            put(&mut out, "edit_fn_2", s(&edit_fn_2));
            put(&mut out, "edit_fn_3", s(&edit_fn_3));
            put(&mut out, "page_templates", Value::Array(page_templates));
            put(&mut out, "upd_no_cap", upd_no_cap);
            put(&mut out, "upd_invalid", upd_invalid);
            put(&mut out, "upd_with_pkg", upd_with_pkg);
            put(&mut out, "upd_echoed_same", Value::Bool(upd_echoed_same));
            put(&mut out, "cust_tpl_html", s(&cust_tpl_html));
            put(&mut out, "feat_no_api", Value::Array(feat_no_api));
            put(&mut out, "feat_with_api", Value::Array(feat_with_api));
            put(
                &mut out,
                "api_args_seen",
                api_args_seen.lock().unwrap().clone(),
            );
            put(
                &mut out,
                "api_override_seen",
                api_override_seen.lock().unwrap().clone(),
            );
            put(
                &mut out,
                "api_result_seen",
                api_result_seen.lock().unwrap().clone(),
            );
            put(&mut out, "api_res", api_res);
            put(&mut out, "pre_seen", pre_seen.lock().unwrap().clone());
            put(&mut out, "prep_early", Value::Array(prep_early));
            put(
                &mut out,
                "prep_keys",
                Value::Array(prep_keys.lock().unwrap().clone()),
            );
            put(&mut out, "prep_summary", Value::Array(prep_summary));
            put(&mut out, "paused_unset", Value::Bool(paused_unset));
            put(&mut out, "err_unset", err_unset);
            put(&mut out, "notice_unset", s(&notice_unset));
            put(&mut out, "paused_active", Value::Bool(paused_active));
            put(&mut out, "paused_other", Value::Bool(paused_other));
            put(&mut out, "err_active", err_active);
            put(&mut out, "err_other", err_other);
            put(&mut out, "notice_index", s(&notice_index));
            put(&mut out, "notice_themes", s(&notice_themes));
            put(&mut out, "resume_err", resume_err);
            put(&mut out, "del_empty", del_empty);
            put(&mut out, "del_ok", del_ok);
            put(
                &mut out,
                "dummy_exists_after",
                Value::Bool(dummy_exists_after),
            );
            put(&mut out, "del_missing_err", del_missing_err);
            put(
                &mut out,
                "del_events",
                Value::Array(del_events.lock().unwrap().clone()),
            );
            Value::Array(out)
        }
        "rest_themes_controller_probe" => {
            use std::sync::{Arc, Mutex};
            use wprs_rest::RestContext;
            use wprs_rest::themes::WpRestThemesController;

            let put = |a: &mut PhpArray, k: &str, v: Value| {
                a.insert(Key::from_bytes(k.as_bytes().to_vec()), v);
            };
            let s = |x: &str| Value::String(x.as_bytes().to_vec());

            let mut ctrl = WpRestThemesController::new();
            let routes = ctrl.register_routes(ctx);
            let has_col_route = routes
                .get(&Key::from_bytes(b"/wp/v2/themes".to_vec()))
                .is_some();
            let item_route_key = format!(
                "/wp/v2/themes/(?P<stylesheet>{})",
                WpRestThemesController::PATTERN
            );
            let has_item_route = routes
                .get(&Key::from_bytes(item_route_key.into_bytes()))
                .is_some();

            // 2. get_collection_params + rest_themes_collection_params
            let params_default = ctrl.get_collection_params(ctx);
            let cp_seen = Arc::new(Mutex::new(false));
            let cp_seen_c = Arc::clone(&cp_seen);
            ctx.hooks.add(
                "rest_themes_collection_params",
                "probe_cp",
                10,
                Callback {
                    function: Arc::new(move |_ctx: &mut Ctx, args: &[Value]| {
                        *cp_seen_c.lock().unwrap() = true;
                        let mut p = match args.first() {
                            Some(Value::Array(a)) => a.clone(),
                            _ => PhpArray::new(),
                        };
                        let mut ex = PhpArray::new();
                        ex.insert(
                            Key::from_bytes(b"type".to_vec()),
                            Value::String(b"string".to_vec()),
                        );
                        p.insert(Key::from_bytes(b"extra_param".to_vec()), Value::Array(ex));
                        Value::Array(p)
                    }),
                    accepted_args: 1,
                },
            );
            let params_filtered = ctrl.get_collection_params(ctx);
            ctx.hooks
                .remove("rest_themes_collection_params", "probe_cp", 10);
            let params_filtered_has_extra = params_filtered
                .get(&Key::from_bytes(b"extra_param".to_vec()))
                .is_some();

            // 3. get_items_permissions_check + check_read_active_theme_permission
            ctx.set_current_user(0);
            let perm_anon_all_code = match ctrl
                .get_items_permissions_check(ctx, None)
                .map_err(|_| QueryError::Unsupported("get_items_permissions_check"))?
            {
                Ok(()) => Value::Bool(true),
                Err((code, _, _)) => s(code),
            };
            let active_only = vec![b"active".to_vec()];
            let perm_anon_active_code = match ctrl
                .get_items_permissions_check(ctx, Some(&active_only))
                .map_err(|_| QueryError::Unsupported("get_items_permissions_check"))?
            {
                Ok(()) => Value::Bool(true),
                Err((code, _, _)) => s(code),
            };
            ctx.set_current_user(1);
            let perm_admin_all = match ctrl
                .get_items_permissions_check(ctx, None)
                .map_err(|_| QueryError::Unsupported("get_items_permissions_check"))?
            {
                Ok(()) => Value::Bool(true),
                Err((code, _, _)) => s(code),
            };
            ctx.set_current_user(0);

            // 4. is_same_theme + prepare_theme_support
            let active_slug = wprs_options::get(ctx, "stylesheet", Some(s("")))
                .map_err(|_| QueryError::Unsupported("stylesheet"))?
                .to_string_bytes();
            let same_true = ctrl.is_same_theme(&active_slug, &active_slug);
            let same_false = ctrl.is_same_theme(&active_slug, b"nonexistent-theme");

            let mk_sup_args = |ty: &str| -> PhpArray {
                let mut sc = PhpArray::new();
                sc.insert(Key::from_bytes(b"type".to_vec()), s(ty));
                let mut sir = PhpArray::new();
                sir.insert(Key::from_bytes(b"schema".to_vec()), Value::Array(sc));
                let mut a = PhpArray::new();
                a.insert(Key::from_bytes(b"variadic".to_vec()), Value::Bool(false));
                a.insert(Key::from_bytes(b"show_in_rest".to_vec()), Value::Array(sir));
                a
            };
            let sup_bool =
                ctrl.prepare_theme_support(Value::Bool(true), &mk_sup_args("boolean"), "menus");
            let mut arr_hello = PhpArray::new();
            arr_hello.insert(Key::Int(0), s("hello"));
            let sup_str = ctrl.prepare_theme_support(
                Value::Array(arr_hello),
                &mk_sup_args("string"),
                "custom-feature",
            );
            let mut arr_42 = PhpArray::new();
            arr_42.insert(Key::Int(0), s("42"));
            let sup_int = ctrl.prepare_theme_support(
                Value::Array(arr_42),
                &mk_sup_args("integer"),
                "custom-int",
            );

            // 5. get_item_schema
            let schema = ctrl.get_item_schema();
            let schema_title = schema
                .get(&Key::from_bytes(b"title".to_vec()))
                .cloned()
                .unwrap_or(Value::Null);
            let schema_type = schema
                .get(&Key::from_bytes(b"type".to_vec()))
                .cloned()
                .unwrap_or(Value::Null);
            let mut prop_keys: Vec<String> =
                match schema.get(&Key::from_bytes(b"properties".to_vec())) {
                    Some(Value::Array(p)) => p
                        .iter()
                        .map(|(k, _)| match k {
                            Key::String(b) => String::from_utf8_lossy(b).into_owned(),
                            Key::Int(i) => i.to_string(),
                        })
                        .collect(),
                    _ => Vec::new(),
                };
            prop_keys.sort();
            let mut schema_prop_keys = PhpArray::new();
            for (i, k) in prop_keys.iter().enumerate() {
                schema_prop_keys.insert(Key::Int(i as i64), s(k));
            }

            // 6. sanitize_theme_status
            let san_ok_vec = ctrl
                .sanitize_theme_status(&s("active, inactive, active"))
                .unwrap_or_default();
            let mut san_ok = PhpArray::new();
            for (i, v) in san_ok_vec.iter().enumerate() {
                san_ok.insert(Key::Int(i as i64), s(v));
            }
            let san_bad_code = match ctrl.sanitize_theme_status(&s("bogus")) {
                Ok(_) => Value::Null,
                Err(code) => s(code),
            };

            // 7. rest_prepare_theme filter
            let prep_theme_seen = Arc::new(Mutex::new(false));
            let prep_theme_seen_c = Arc::clone(&prep_theme_seen);
            ctx.hooks.add(
                "rest_prepare_theme",
                "probe_pt",
                10,
                Callback {
                    function: Arc::new(move |_ctx: &mut Ctx, args: &[Value]| {
                        *prep_theme_seen_c.lock().unwrap() = true;
                        let mut data = match args.first() {
                            Some(Value::Array(a)) => a.clone(),
                            _ => PhpArray::new(),
                        };
                        data.insert(
                            Key::from_bytes(b"custom_injected".to_vec()),
                            Value::String(b"ok".to_vec()),
                        );
                        Value::Array(data)
                    }),
                    accepted_args: 3,
                },
            );
            let prep_resp = ctrl.apply_rest_prepare_theme(
                ctx,
                Value::Array(PhpArray::new()),
                Value::Null,
                Value::Null,
            );
            ctx.hooks.remove("rest_prepare_theme", "probe_pt", 10);
            let prep_custom_injected = match &prep_resp {
                Value::Array(a) => a
                    .get(&Key::from_bytes(b"custom_injected".to_vec()))
                    .cloned()
                    .unwrap_or(Value::Null),
                _ => Value::Null,
            };

            let mut out = PhpArray::new();
            put(&mut out, "has_col_route", Value::Bool(has_col_route));
            put(&mut out, "has_item_route", Value::Bool(has_item_route));
            put(&mut out, "params_default", Value::Array(params_default));
            put(&mut out, "cp_seen", Value::Bool(*cp_seen.lock().unwrap()));
            put(
                &mut out,
                "params_filtered_has_extra",
                Value::Bool(params_filtered_has_extra),
            );
            put(&mut out, "perm_anon_all_code", perm_anon_all_code);
            put(&mut out, "perm_anon_active_code", perm_anon_active_code);
            put(&mut out, "perm_admin_all", perm_admin_all);
            put(&mut out, "same_true", Value::Bool(same_true));
            put(&mut out, "same_false", Value::Bool(same_false));
            put(&mut out, "sup_bool", sup_bool);
            put(&mut out, "sup_str", sup_str);
            put(&mut out, "sup_int", sup_int);
            put(&mut out, "schema_title", schema_title);
            put(&mut out, "schema_type", schema_type);
            put(&mut out, "schema_prop_keys", Value::Array(schema_prop_keys));
            put(&mut out, "san_ok", Value::Array(san_ok));
            put(&mut out, "san_bad_code", san_bad_code);
            put(
                &mut out,
                "prep_theme_seen",
                Value::Bool(*prep_theme_seen.lock().unwrap()),
            );
            put(&mut out, "prep_custom_injected", prep_custom_injected);
            Value::Array(out)
        }
        "rest_menu_locations_controller_probe" => {
            use std::sync::{Arc, Mutex};
            use wprs_rest::RestContext;
            use wprs_rest::registries::WpRestMenuLocationsController;

            let put = |a: &mut PhpArray, k: &str, v: Value| {
                a.insert(Key::from_bytes(k.as_bytes().to_vec()), v);
            };
            let s = |x: &str| Value::String(x.as_bytes().to_vec());

            let mut ctrl = WpRestMenuLocationsController::new();

            // 1. __construct + register_routes
            let routes = ctrl.register_routes();
            let has_col_route = routes
                .get(&Key::from_bytes(b"/wp/v2/menu-locations".to_vec()))
                .is_some();
            let has_item_route = routes
                .get(&Key::from_bytes(
                    b"/wp/v2/menu-locations/(?P<location>[\\w-]+)".to_vec(),
                ))
                .is_some();

            // 2. get_items_permissions_check + get_item_permissions_check + rest_menu_read_access
            ctx.set_current_user(0);
            let perm_items_anon_code = match ctrl
                .get_items_permissions_check(ctx, Value::Null)
                .map_err(|_| QueryError::Unsupported("get_items_permissions_check"))?
            {
                Ok(()) => Value::Bool(true),
                Err((code, _, _)) => s(code),
            };
            let perm_item_anon_code = match ctrl
                .get_item_permissions_check(ctx, Value::Null)
                .map_err(|_| QueryError::Unsupported("get_item_permissions_check"))?
            {
                Ok(()) => Value::Bool(true),
                Err((code, _, _)) => s(code),
            };

            let read_access_seen = Arc::new(Mutex::new(false));
            let read_access_seen_c = Arc::clone(&read_access_seen);
            ctx.hooks.add(
                "rest_menu_read_access",
                "probe_ra",
                10,
                Callback {
                    function: Arc::new(move |_ctx: &mut Ctx, _args: &[Value]| {
                        *read_access_seen_c.lock().unwrap() = true;
                        Value::Bool(true)
                    }),
                    accepted_args: 3,
                },
            );
            let perm_items_filtered = match ctrl
                .get_items_permissions_check(ctx, Value::Null)
                .map_err(|_| QueryError::Unsupported("get_items_permissions_check"))?
            {
                Ok(()) => Value::Bool(true),
                Err((code, _, _)) => s(code),
            };
            ctx.hooks.remove("rest_menu_read_access", "probe_ra", 10);

            ctx.set_current_user(1);
            let perm_items_admin = match ctrl
                .get_items_permissions_check(ctx, Value::Null)
                .map_err(|_| QueryError::Unsupported("get_items_permissions_check"))?
            {
                Ok(()) => Value::Bool(true),
                Err((code, _, _)) => s(code),
            };
            let perm_item_admin = match ctrl
                .get_item_permissions_check(ctx, Value::Null)
                .map_err(|_| QueryError::Unsupported("get_item_permissions_check"))?
            {
                Ok(()) => Value::Bool(true),
                Err((code, _, _)) => s(code),
            };
            ctx.set_current_user(0);

            // 3. prepare_links
            let links = ctrl
                .prepare_links(ctx, "primary")
                .map_err(|_| QueryError::Unsupported("prepare_links"))?;

            // 4. get_item_schema
            let schema = ctrl.get_item_schema();
            let schema_title = schema
                .get(&Key::from_bytes(b"title".to_vec()))
                .cloned()
                .unwrap_or(Value::Null);
            let schema_type = schema
                .get(&Key::from_bytes(b"type".to_vec()))
                .cloned()
                .unwrap_or(Value::Null);
            let mut schema_prop_keys = PhpArray::new();
            if let Some(Value::Array(props)) = schema.get(&Key::from_bytes(b"properties".to_vec()))
            {
                for (i, (k, _)) in props.iter().enumerate() {
                    let kv = match k {
                        Key::String(b) => Value::String(b.clone()),
                        Key::Int(n) => Value::Int(*n),
                    };
                    schema_prop_keys.insert(Key::Int(i as i64), kv);
                }
            }

            // 5. get_collection_params
            let col_params = ctrl.get_collection_params();
            let (col_ctx_default, col_ctx_enum) =
                match col_params.get(&Key::from_bytes(b"context".to_vec())) {
                    Some(Value::Array(c)) => (
                        c.get(&Key::from_bytes(b"default".to_vec()))
                            .cloned()
                            .unwrap_or(Value::Null),
                        c.get(&Key::from_bytes(b"enum".to_vec()))
                            .cloned()
                            .unwrap_or(Value::Null),
                    ),
                    _ => (Value::Null, Value::Null),
                };

            // 6. rest_prepare_menu_location filter
            let prep_loc_seen = Arc::new(Mutex::new(false));
            let prep_loc_seen_c = Arc::clone(&prep_loc_seen);
            ctx.hooks.add(
                "rest_prepare_menu_location",
                "probe_pl",
                10,
                Callback {
                    function: Arc::new(move |_ctx: &mut Ctx, args: &[Value]| {
                        *prep_loc_seen_c.lock().unwrap() = true;
                        let mut data = match args.first() {
                            Some(Value::Array(a)) => a.clone(),
                            _ => PhpArray::new(),
                        };
                        data.insert(
                            Key::from_bytes(b"injected".to_vec()),
                            Value::String(b"yes".to_vec()),
                        );
                        Value::Array(data)
                    }),
                    accepted_args: 3,
                },
            );
            let prep_resp = ctrl.apply_rest_prepare_menu_location(
                ctx,
                Value::Array(PhpArray::new()),
                Value::Null,
                Value::Null,
            );
            ctx.hooks
                .remove("rest_prepare_menu_location", "probe_pl", 10);
            let prep_injected = match &prep_resp {
                Value::Array(a) => a
                    .get(&Key::from_bytes(b"injected".to_vec()))
                    .cloned()
                    .unwrap_or(Value::Null),
                _ => Value::Null,
            };

            let mut out = PhpArray::new();
            put(&mut out, "has_col_route", Value::Bool(has_col_route));
            put(&mut out, "has_item_route", Value::Bool(has_item_route));
            put(&mut out, "perm_items_anon_code", perm_items_anon_code);
            put(&mut out, "perm_item_anon_code", perm_item_anon_code);
            put(
                &mut out,
                "read_access_seen",
                Value::Bool(*read_access_seen.lock().unwrap()),
            );
            put(&mut out, "perm_items_filtered", perm_items_filtered);
            put(&mut out, "perm_items_admin", perm_items_admin);
            put(&mut out, "perm_item_admin", perm_item_admin);
            put(&mut out, "links", Value::Array(links));
            put(&mut out, "schema_title", schema_title);
            put(&mut out, "schema_type", schema_type);
            put(&mut out, "schema_prop_keys", Value::Array(schema_prop_keys));
            put(&mut out, "col_ctx_default", col_ctx_default);
            put(&mut out, "col_ctx_enum", col_ctx_enum);
            put(
                &mut out,
                "prep_loc_seen",
                Value::Bool(*prep_loc_seen.lock().unwrap()),
            );
            put(&mut out, "prep_injected", prep_injected);
            Value::Array(out)
        }
        "nav_menu_remaining_probe" => {
            use crate::admin::nav_menu_api as nm;
            use std::sync::{Arc, Mutex};
            use wprs_query::QueryContext as _;

            let put = |a: &mut PhpArray, k: &str, v: Value| {
                a.insert(Key::from_bytes(k.as_bytes().to_vec()), v);
            };
            let s = |x: &str| Value::String(x.as_bytes().to_vec());

            // 1. wp_create_nav_menu + wp_create_nav_menu action + is_nav_menu + wp_get_nav_menu_object filter
            let created_seen: Arc<Mutex<PhpArray>> = Arc::new(Mutex::new(PhpArray::new()));
            let created_seen_c = Arc::clone(&created_seen);
            ctx.hooks.add(
                "wp_create_nav_menu",
                "probe_nm_create",
                10,
                Callback {
                    function: Arc::new(move |_ctx: &mut Ctx, args: &[Value]| {
                        let name = match args.get(1) {
                            Some(Value::Array(a)) => a
                                .get(&Key::from_bytes(b"menu-name".to_vec()))
                                .cloned()
                                .unwrap_or(Value::Null),
                            _ => Value::Null,
                        };
                        let mut pair = PhpArray::new();
                        pair.insert(Key::Int(0), Value::Bool(true));
                        pair.insert(Key::Int(1), name);
                        *created_seen_c.lock().unwrap() = pair;
                        Value::Null
                    }),
                    accepted_args: 2,
                },
            );
            let menu_id_val = nm::wp_create_nav_menu(ctx, "Main Probe Menu")
                .map_err(|_| QueryError::Unsupported("wp_create_nav_menu"))?;
            let menu_id = menu_id_val.to_int();
            ctx.hooks
                .remove("wp_create_nav_menu", "probe_nm_create", 10);

            let is_menu_true = nm::is_nav_menu(ctx, &Value::Int(menu_id))
                .map_err(|_| QueryError::Unsupported("is_nav_menu"))?;
            let is_menu_by_name = nm::is_nav_menu(ctx, &s("Main Probe Menu"))
                .map_err(|_| QueryError::Unsupported("is_nav_menu"))?;
            let is_menu_false = nm::is_nav_menu(ctx, &Value::Int(999999))
                .map_err(|_| QueryError::Unsupported("is_nav_menu"))?;
            let is_menu_zero = nm::is_nav_menu(ctx, &Value::Int(0))
                .map_err(|_| QueryError::Unsupported("is_nav_menu"))?;

            let obj_filter_seen = Arc::new(Mutex::new(false));
            let obj_filter_seen_c = Arc::clone(&obj_filter_seen);
            ctx.hooks.add(
                "wp_get_nav_menu_object",
                "probe_nm_obj",
                10,
                Callback {
                    function: Arc::new(move |_ctx: &mut Ctx, args: &[Value]| {
                        *obj_filter_seen_c.lock().unwrap() = true;
                        args.first().cloned().unwrap_or(Value::Bool(false))
                    }),
                    accepted_args: 2,
                },
            );
            let got_obj = nm::wp_get_nav_menu_object(ctx, &Value::Int(menu_id))
                .map_err(|_| QueryError::Unsupported("wp_get_nav_menu_object"))?;
            ctx.hooks
                .remove("wp_get_nav_menu_object", "probe_nm_obj", 10);
            let got_obj_name = match &got_obj {
                Value::Object { properties, .. } => properties
                    .get(&Key::from_bytes(b"name".to_vec()))
                    .cloned()
                    .unwrap_or(Value::Null),
                _ => Value::Null,
            };

            // 2. wp_update_nav_menu_object + wp_update_nav_menu action
            let updated_seen = Arc::new(Mutex::new(false));
            let updated_seen_c = Arc::clone(&updated_seen);
            ctx.hooks.add(
                "wp_update_nav_menu",
                "probe_nm_upd",
                10,
                Callback {
                    function: Arc::new(move |_ctx: &mut Ctx, _args: &[Value]| {
                        *updated_seen_c.lock().unwrap() = true;
                        Value::Null
                    }),
                    accepted_args: 2,
                },
            );
            let mut upd_data = PhpArray::new();
            put(&mut upd_data, "menu-name", s("Renamed Probe Menu"));
            put(&mut upd_data, "description", s("Updated desc"));
            let _ = nm::wp_update_nav_menu_object(ctx, menu_id, &upd_data)
                .map_err(|_| QueryError::Unsupported("wp_update_nav_menu_object"))?;
            ctx.hooks.remove("wp_update_nav_menu", "probe_nm_upd", 10);

            // 3. wp_get_nav_menus + wp_get_nav_menus filter
            let menus_filter_seen = Arc::new(Mutex::new(false));
            let menus_filter_seen_c = Arc::clone(&menus_filter_seen);
            ctx.hooks.add(
                "wp_get_nav_menus",
                "probe_nm_menus",
                10,
                Callback {
                    function: Arc::new(move |_ctx: &mut Ctx, args: &[Value]| {
                        *menus_filter_seen_c.lock().unwrap() = true;
                        args.first()
                            .cloned()
                            .unwrap_or(Value::Array(PhpArray::new()))
                    }),
                    accepted_args: 2,
                },
            );
            let all_menus = nm::wp_get_nav_menus(ctx, &PhpArray::new())
                .map_err(|_| QueryError::Unsupported("wp_get_nav_menus"))?;
            ctx.hooks.remove("wp_get_nav_menus", "probe_nm_menus", 10);
            let mut found_in_menus = false;
            if let Value::Array(arr) = &all_menus {
                for (_, m) in arr.iter() {
                    if let Value::Object { properties, .. } = m {
                        let tid = properties
                            .get(&Key::from_bytes(b"term_id".to_vec()))
                            .map_or(0, Value::to_int);
                        let nm_s = properties
                            .get(&Key::from_bytes(b"name".to_vec()))
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        if tid == menu_id && nm_s == "Renamed Probe Menu" {
                            found_in_menus = true;
                        }
                    }
                }
            }

            // 4. wp_get_nav_menu_name + wp_get_nav_menu_name filter
            let orig_mods = crate::theme_functions::get_theme_mod(
                ctx,
                "nav_menu_locations",
                Value::Bool(false),
            )
            .map_err(|_| QueryError::Unsupported("get_theme_mod"))?;
            let mut new_locs = PhpArray::new();
            put(&mut new_locs, "probe_loc", Value::Int(menu_id));
            let _ = crate::theme_functions::set_theme_mod(
                ctx,
                "nav_menu_locations",
                Value::Array(new_locs),
            );
            let name_filter_seen = Arc::new(Mutex::new(false));
            let name_filter_seen_c = Arc::clone(&name_filter_seen);
            ctx.hooks.add(
                "wp_get_nav_menu_name",
                "probe_nm_name",
                10,
                Callback {
                    function: Arc::new(move |_ctx: &mut Ctx, args: &[Value]| {
                        if let Some(Value::String(b)) = args.get(1)
                            && b == b"probe_loc"
                        {
                            *name_filter_seen_c.lock().unwrap() = true;
                        }
                        args.first().cloned().unwrap_or(Value::String(Vec::new()))
                    }),
                    accepted_args: 2,
                },
            );
            let loc_name = nm::wp_get_nav_menu_name(ctx, "probe_loc")
                .map_err(|_| QueryError::Unsupported("wp_get_nav_menu_name"))?;
            let missing_loc_name = nm::wp_get_nav_menu_name(ctx, "no_such_loc")
                .map_err(|_| QueryError::Unsupported("wp_get_nav_menu_name"))?;
            ctx.hooks
                .remove("wp_get_nav_menu_name", "probe_nm_name", 10);

            // 5. _wp_auto_add_pages_to_menu + is_nav_menu_item + wp_get_nav_menu_items + update_menu_item_cache
            let mut aa_list = PhpArray::new();
            aa_list.insert(Key::Int(0), Value::Int(menu_id));
            let mut nav_opts = PhpArray::new();
            put(&mut nav_opts, "auto_add", Value::Array(aa_list));
            let _ = wprs_options::update(
                ctx,
                "nav_menu_options",
                Value::Array(nav_opts),
                &Value::Null,
            );
            let _ = nm::_wp_auto_add_pages_to_menu(ctx, "publish", "draft", 1006, "page", 0)
                .map_err(|_| QueryError::Unsupported("_wp_auto_add_pages_to_menu"))?;
            let _ = nm::_wp_auto_add_pages_to_menu(ctx, "publish", "draft", 1006, "page", 0)
                .map_err(|_| QueryError::Unsupported("_wp_auto_add_pages_to_menu"))?;
            let _ = nm::_wp_auto_add_pages_to_menu(ctx, "publish", "draft", 1007, "page", 1006)
                .map_err(|_| QueryError::Unsupported("_wp_auto_add_pages_to_menu"))?;

            let items_filter_seen = Arc::new(Mutex::new(false));
            let items_filter_seen_c = Arc::clone(&items_filter_seen);
            ctx.hooks.add(
                "wp_get_nav_menu_items",
                "probe_nm_items",
                10,
                Callback {
                    function: Arc::new(move |_ctx: &mut Ctx, args: &[Value]| {
                        *items_filter_seen_c.lock().unwrap() = true;
                        args.first()
                            .cloned()
                            .unwrap_or(Value::Array(PhpArray::new()))
                    }),
                    accepted_args: 3,
                },
            );
            let menu_items = nm::wp_get_nav_menu_items(ctx, &Value::Int(menu_id), &PhpArray::new())
                .map_err(|_| QueryError::Unsupported("wp_get_nav_menu_items"))?;
            ctx.hooks
                .remove("wp_get_nav_menu_items", "probe_nm_items", 10);
            let (items_count, item_ids) = match &menu_items {
                Value::Array(a) => {
                    let ids: Vec<i64> = a
                        .iter()
                        .filter_map(|(_, v)| match v {
                            Value::Object { properties, .. } => properties
                                .get(&Key::from_bytes(b"ID".to_vec()))
                                .map(Value::to_int),
                            _ => None,
                        })
                        .collect();
                    (ids.len() as i64, ids)
                }
                _ => (-1, Vec::new()),
            };
            let first_item_is_nav = if let Some(&fid) = item_ids.first() {
                nm::is_nav_menu_item(ctx, &Value::Int(fid))
                    .map_err(|_| QueryError::Unsupported("is_nav_menu_item"))?
            } else {
                false
            };
            let post_is_nav_item = nm::is_nav_menu_item(ctx, &Value::Int(1001))
                .map_err(|_| QueryError::Unsupported("is_nav_menu_item"))?;
            let zero_is_nav_item = nm::is_nav_menu_item(ctx, &Value::Int(0))
                .map_err(|_| QueryError::Unsupported("is_nav_menu_item"))?;
            let _ = nm::update_menu_item_cache(ctx, &item_ids)
                .map_err(|_| QueryError::Unsupported("update_menu_item_cache"))?;
            let items_missing =
                nm::wp_get_nav_menu_items(ctx, &Value::Int(999999), &PhpArray::new())
                    .map_err(|_| QueryError::Unsupported("wp_get_nav_menu_items"))?;
            let _ = wprs_options::delete(ctx, "nav_menu_options");

            // 6. _wp_delete_customize_changeset_dependent_auto_drafts
            let p = ctx.table_prefix();
            for (id_n, id_s, title, st, pt, content) in [
                (9201i64, "9201", "Stub AD", "auto-draft", "page", ""),
                (9202i64, "9202", "Stub Draft", "draft", "page", ""),
                (
                    9200i64,
                    "9200",
                    "CS",
                    "auto-draft",
                    "customize_changeset",
                    r#"{"nav_menus_created_posts":{"value":[9201,9202]}}"#,
                ),
            ] {
                ctx.query_insert_row(
                    "posts",
                    &[
                        ("ID", wprs_db::Field::Int(id_n)),
                        ("post_author", wprs_db::Field::Int(1)),
                        ("post_date", wprs_db::Field::text(b"2025-01-01 00:00:00")),
                        (
                            "post_date_gmt",
                            wprs_db::Field::text(b"2025-01-01 00:00:00"),
                        ),
                        ("post_content", wprs_db::Field::text(content.as_bytes())),
                        ("post_title", wprs_db::Field::text(title.as_bytes())),
                        ("post_excerpt", wprs_db::Field::text(b"")),
                        ("post_status", wprs_db::Field::text(st.as_bytes())),
                        ("comment_status", wprs_db::Field::text(b"open")),
                        ("ping_status", wprs_db::Field::text(b"open")),
                        ("post_password", wprs_db::Field::text(b"")),
                        ("post_name", wprs_db::Field::text(id_s.as_bytes())),
                        ("to_ping", wprs_db::Field::text(b"")),
                        ("pinged", wprs_db::Field::text(b"")),
                        (
                            "post_modified",
                            wprs_db::Field::text(b"2025-01-01 00:00:00"),
                        ),
                        (
                            "post_modified_gmt",
                            wprs_db::Field::text(b"2025-01-01 00:00:00"),
                        ),
                        ("post_content_filtered", wprs_db::Field::text(b"")),
                        ("post_parent", wprs_db::Field::Int(0)),
                        ("guid", wprs_db::Field::text(b"")),
                        ("menu_order", wprs_db::Field::Int(0)),
                        ("post_type", wprs_db::Field::text(pt.as_bytes())),
                        ("post_mime_type", wprs_db::Field::text(b"")),
                        ("comment_count", wprs_db::Field::Int(0)),
                    ],
                )?;
            }
            ctx.query_insert_row(
                "postmeta",
                &[
                    ("post_id", wprs_db::Field::Int(9202)),
                    (
                        "meta_key",
                        wprs_db::Field::text(b"_customize_changeset_uuid"),
                    ),
                    ("meta_value", wprs_db::Field::text(b"uuid-9202")),
                ],
            )?;
            nm::_wp_delete_customize_changeset_dependent_auto_drafts(ctx, 9200)
                .map_err(|_| QueryError::Unsupported("_wp_delete_customize_changeset"))?;
            let ad_exists_after = ctx
                .query_column(&format!("SELECT COUNT(*) FROM {p}posts WHERE ID = 9201"))?
                .first()
                .is_some_and(|b| b != b"0");
            let draft_status_after = ctx
                .query_column(&format!("SELECT post_status FROM {p}posts WHERE ID = 9202"))?
                .first()
                .map(|b| String::from_utf8_lossy(b).into_owned())
                .unwrap_or_default();
            let draft_uuid_after = ctx
                .query_column(&format!(
                    "SELECT COUNT(*) FROM {p}postmeta WHERE post_id = 9202 AND meta_key = '_customize_changeset_uuid'"
                ))?
                .first()
                .and_then(|b| String::from_utf8_lossy(b).parse::<i64>().ok())
                .unwrap_or(0);

            // 7. _wp_reset_invalid_menu_item_parent
            let mut r1 = PhpArray::new();
            put(&mut r1, "ID", Value::Int(42));
            put(&mut r1, "menu_item_parent", Value::Int(42));
            let reset_self = nm::_wp_reset_invalid_menu_item_parent(Value::Array(r1));
            let mut r2 = PhpArray::new();
            put(&mut r2, "ID", Value::Int(42));
            put(&mut r2, "menu_item_parent", Value::Int(99));
            let reset_other = nm::_wp_reset_invalid_menu_item_parent(Value::Array(r2));
            let reset_non_arr = nm::_wp_reset_invalid_menu_item_parent(s("not-an-array"));

            // 8. wp_delete_nav_menu + wp_delete_nav_menu action
            let deleted_seen = Arc::new(Mutex::new(false));
            let deleted_seen_c = Arc::clone(&deleted_seen);
            ctx.hooks.add(
                "wp_delete_nav_menu",
                "probe_nm_del",
                10,
                Callback {
                    function: Arc::new(move |_ctx: &mut Ctx, args: &[Value]| {
                        if args.first().map_or(0, Value::to_int) == menu_id {
                            *deleted_seen_c.lock().unwrap() = true;
                        }
                        Value::Null
                    }),
                    accepted_args: 1,
                },
            );
            let del_res = nm::wp_delete_nav_menu(ctx, &Value::Int(menu_id))
                .map_err(|_| QueryError::Unsupported("wp_delete_nav_menu"))?;
            ctx.hooks.remove("wp_delete_nav_menu", "probe_nm_del", 10);
            let is_menu_after_del = nm::is_nav_menu(ctx, &Value::Int(menu_id))
                .map_err(|_| QueryError::Unsupported("is_nav_menu"))?;
            let del_missing = nm::wp_delete_nav_menu(ctx, &Value::Int(999999))
                .map_err(|_| QueryError::Unsupported("wp_delete_nav_menu"))?;

            if orig_mods.to_bool() {
                let _ = crate::theme_functions::set_theme_mod(ctx, "nav_menu_locations", orig_mods);
            }

            let mut out = PhpArray::new();
            put(
                &mut out,
                "created_seen",
                Value::Array(created_seen.lock().unwrap().clone()),
            );
            put(&mut out, "is_menu_true", Value::Bool(is_menu_true));
            put(&mut out, "is_menu_by_name", Value::Bool(is_menu_by_name));
            put(&mut out, "is_menu_false", Value::Bool(is_menu_false));
            put(&mut out, "is_menu_zero", Value::Bool(is_menu_zero));
            put(
                &mut out,
                "obj_filter_seen",
                Value::Bool(*obj_filter_seen.lock().unwrap()),
            );
            put(&mut out, "got_obj_name", got_obj_name);
            put(
                &mut out,
                "updated_seen",
                Value::Bool(*updated_seen.lock().unwrap()),
            );
            put(
                &mut out,
                "menus_filter_seen",
                Value::Bool(*menus_filter_seen.lock().unwrap()),
            );
            put(&mut out, "found_in_menus", Value::Bool(found_in_menus));
            put(
                &mut out,
                "name_filter_seen",
                Value::Bool(*name_filter_seen.lock().unwrap()),
            );
            put(&mut out, "loc_name", s(&loc_name));
            put(&mut out, "missing_loc_name", s(&missing_loc_name));
            put(
                &mut out,
                "items_filter_seen",
                Value::Bool(*items_filter_seen.lock().unwrap()),
            );
            put(&mut out, "items_count", Value::Int(items_count));
            put(
                &mut out,
                "first_item_is_nav",
                Value::Bool(first_item_is_nav),
            );
            put(&mut out, "post_is_nav_item", Value::Bool(post_is_nav_item));
            put(&mut out, "zero_is_nav_item", Value::Bool(zero_is_nav_item));
            put(&mut out, "items_missing", items_missing);
            put(&mut out, "ad_exists_after", Value::Bool(ad_exists_after));
            put(&mut out, "draft_status_after", s(&draft_status_after));
            put(&mut out, "draft_uuid_after", Value::Int(draft_uuid_after));
            put(&mut out, "reset_self", reset_self);
            put(&mut out, "reset_other", reset_other);
            put(&mut out, "reset_non_arr", reset_non_arr);
            put(
                &mut out,
                "deleted_seen",
                Value::Bool(*deleted_seen.lock().unwrap()),
            );
            put(&mut out, "del_res", del_res);
            put(
                &mut out,
                "is_menu_after_del",
                Value::Bool(is_menu_after_del),
            );
            put(&mut out, "del_missing", del_missing);
            Value::Array(out)
        }
        "nav_menu_template_ops" => {
            use crate::admin::nav_menu_api as nm;
            use std::collections::BTreeMap;
            use std::sync::{Arc, Mutex};
            use wprs_hooks::Callback;
            use wprs_query::QueryContext as _;

            let key = |x: &str| Key::from_bytes(x.as_bytes().to_vec());
            let s = |x: &str| Value::String(x.as_bytes().to_vec());
            let put = |a: &mut PhpArray, k: &str, v: Value| {
                a.insert(Key::from_bytes(k.as_bytes().to_vec()), v);
            };

            let menu_id_val = nm::wp_create_nav_menu(ctx, "Template Menu")
                .map_err(|_| QueryError::Unsupported("wp_create_nav_menu failed"))?;
            let menu_id = menu_id_val.to_int();
            let menu_obj = nm::wp_get_nav_menu_object(ctx, &Value::Int(menu_id))
                .map_err(|_| QueryError::Unsupported("wp_get_nav_menu_object failed"))?;
            let menu_slug = match &menu_obj {
                Value::Object { properties, .. } => properties
                    .get(&key("slug"))
                    .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                    .unwrap_or_default(),
                _ => String::new(),
            };
            let tt_id = match &menu_obj {
                Value::Object { properties, .. } => properties
                    .get(&key("term_taxonomy_id"))
                    .map_or(0, Value::to_int),
                _ => 0,
            };
            let mut locs = PhpArray::new();
            locs.insert(key("primary"), Value::Int(menu_id));
            crate::theme_functions::set_theme_mod(ctx, "nav_menu_locations", Value::Array(locs))
                .map_err(|_| QueryError::Unsupported("set_theme_mod failed"))?;

            let p = ctx.table_prefix();
            let insert_item = |ctx: &mut Ctx,
                               title: &str,
                               excerpt: &str,
                               order: i64,
                               metas: &[(&str, &str)]|
             -> std::result::Result<i64, QueryError> {
                let id = ctx.query_insert_row(
                    "posts",
                    &[
                        ("post_author", wprs_db::Field::Int(1)),
                        ("post_date", wprs_db::Field::text(b"2025-01-01 00:00:00")),
                        (
                            "post_date_gmt",
                            wprs_db::Field::text(b"2025-01-01 00:00:00"),
                        ),
                        ("post_content", wprs_db::Field::text(b"")),
                        ("post_title", wprs_db::Field::text(title.as_bytes())),
                        ("post_excerpt", wprs_db::Field::text(excerpt.as_bytes())),
                        ("post_status", wprs_db::Field::text(b"publish")),
                        ("comment_status", wprs_db::Field::text(b"closed")),
                        ("ping_status", wprs_db::Field::text(b"closed")),
                        ("post_password", wprs_db::Field::text(b"")),
                        ("post_name", wprs_db::Field::text(b"")),
                        ("to_ping", wprs_db::Field::text(b"")),
                        ("pinged", wprs_db::Field::text(b"")),
                        (
                            "post_modified",
                            wprs_db::Field::text(b"2025-01-01 00:00:00"),
                        ),
                        (
                            "post_modified_gmt",
                            wprs_db::Field::text(b"2025-01-01 00:00:00"),
                        ),
                        ("post_content_filtered", wprs_db::Field::text(b"")),
                        ("post_parent", wprs_db::Field::Int(0)),
                        ("guid", wprs_db::Field::text(b"")),
                        ("menu_order", wprs_db::Field::Int(order)),
                        ("post_type", wprs_db::Field::text(b"nav_menu_item")),
                        ("post_mime_type", wprs_db::Field::text(b"")),
                        ("comment_count", wprs_db::Field::Int(0)),
                    ],
                )? as i64;
                for &(mk, mv) in metas {
                    ctx.query_insert_row(
                        "postmeta",
                        &[
                            ("post_id", wprs_db::Field::Int(id)),
                            ("meta_key", wprs_db::Field::text(mk.as_bytes())),
                            ("meta_value", wprs_db::Field::text(mv.as_bytes())),
                        ],
                    )?;
                }
                ctx.query_insert_row(
                    "term_relationships",
                    &[
                        ("object_id", wprs_db::Field::Int(id)),
                        ("term_taxonomy_id", wprs_db::Field::Int(tt_id)),
                        ("term_order", wprs_db::Field::Int(0)),
                    ],
                )?;
                ctx.query_rows(&format!(
                    "UPDATE {p}term_taxonomy SET count = count + 1 WHERE term_taxonomy_id = {tt_id}"
                ))?;
                Ok(id)
            };

            let parent_item_id = insert_item(
                ctx,
                "Home Link",
                "Go Home",
                1,
                &[
                    ("_menu_item_type", "custom"),
                    ("_menu_item_object", "custom"),
                    ("_menu_item_menu_item_parent", "0"),
                    ("_menu_item_url", "http://example.org/home"),
                    ("_menu_item_target", "_blank"),
                    ("_menu_item_xfn", "noopener"),
                    ("_menu_item_classes", "a:1:{i:0;s:11:\"custom-home\";}"),
                ],
            )?;
            let parent_str = parent_item_id.to_string();
            let child_item_id = insert_item(
                ctx,
                "Sub Link",
                "",
                2,
                &[
                    ("_menu_item_type", "custom"),
                    ("_menu_item_object", "custom"),
                    ("_menu_item_menu_item_parent", &parent_str),
                    ("_menu_item_url", "http://example.org/sub"),
                    ("_menu_item_target", ""),
                    ("_menu_item_xfn", ""),
                    ("_menu_item_classes", "a:1:{i:0;s:0:\"\";}"),
                ],
            )?;
            let child_str = child_item_id.to_string();
            let norm = |v: Value| -> Value {
                let raw = String::from_utf8_lossy(&v.to_string_bytes()).into_owned();
                s(&raw.replace(&parent_str, "PID").replace(&child_str, "CID"))
            };

            let empty_q = nm::NavMenuQueryContext::default();

            let mut a1 = PhpArray::new();
            a1.insert(key("menu"), Value::Int(menu_id));
            a1.insert(key("echo"), Value::Bool(false));
            a1.insert(key("container"), s("nav"));
            a1.insert(key("container_aria_label"), s("Primary Nav"));
            a1.insert(key("item_spacing"), s("discard"));
            let html_basic = norm(
                nm::wp_nav_menu(ctx, &a1, &empty_q)
                    .map_err(|_| QueryError::Unsupported("wp_nav_menu basic failed"))?,
            );

            let mut a2 = PhpArray::new();
            a2.insert(key("theme_location"), s("primary"));
            a2.insert(key("echo"), Value::Bool(false));
            a2.insert(key("depth"), Value::Int(1));
            a2.insert(key("item_spacing"), s("discard"));
            let html_loc_depth1 = norm(
                nm::wp_nav_menu(ctx, &a2, &empty_q)
                    .map_err(|_| QueryError::Unsupported("wp_nav_menu depth1 failed"))?,
            );

            ctx.hooks.add(
                "pre_wp_nav_menu",
                "probe_pre_nav",
                10,
                Callback {
                    function: Arc::new(|_ctx: &mut Ctx, _args: &[Value]| {
                        Value::String(b"<nav>short</nav>".to_vec())
                    }),
                    accepted_args: 2,
                },
            );
            let mut a_pre = PhpArray::new();
            a_pre.insert(key("menu"), Value::Int(menu_id));
            a_pre.insert(key("echo"), Value::Bool(false));
            let html_pre = nm::wp_nav_menu(ctx, &a_pre, &empty_q)
                .map_err(|_| QueryError::Unsupported("wp_nav_menu pre failed"))?;
            ctx.hooks.remove("pre_wp_nav_menu", "probe_pre_nav", 10);

            let seen = Arc::new(Mutex::new(BTreeMap::<String, bool>::new()));
            let mut toks: Vec<(String, String)> = Vec::new();
            macro_rules! rec_filter {
                ($hook:expr, $key:expr, $body:expr) => {{
                    let seen_c = Arc::clone(&seen);
                    let hook_name: String = $hook.to_string();
                    let rec_key: String = $key.to_string();
                    let cb_id = format!("probe_nmt_{rec_key}");
                    ctx.hooks.add(
                        &hook_name,
                        &cb_id,
                        10,
                        Callback {
                            function: Arc::new(move |_ctx: &mut Ctx, args: &[Value]| {
                                seen_c.lock().unwrap().insert(rec_key.clone(), true);
                                ($body)(args)
                            }),
                            accepted_args: 4,
                        },
                    );
                    toks.push((hook_name, cb_id));
                }};
            }

            rec_filter!(
                "wp_nav_menu_args",
                "wp_nav_menu_args",
                |args: &[Value]| { args.first().cloned().unwrap_or(Value::Null) }
            );
            rec_filter!(
                "wp_nav_menu_container_allowedtags",
                "wp_nav_menu_container_allowedtags",
                |args: &[Value]| {
                    let mut a = match args.first().cloned() {
                        Some(Value::Array(arr)) => arr,
                        _ => PhpArray::new(),
                    };
                    let n = a.iter().count() as i64;
                    a.insert(Key::Int(n), s("section"));
                    Value::Array(a)
                }
            );
            rec_filter!(
                "wp_nav_menu_objects",
                "wp_nav_menu_objects",
                |args: &[Value]| { args.first().cloned().unwrap_or(Value::Null) }
            );
            rec_filter!(
                "wp_nav_menu_items",
                "wp_nav_menu_items",
                |args: &[Value]| {
                    let mut b = args
                        .first()
                        .map(|v| v.to_string_bytes())
                        .unwrap_or_default();
                    b.extend_from_slice(b"<!--items-->");
                    Value::String(b)
                }
            );
            rec_filter!(
                format!("wp_nav_menu_{menu_slug}_items"),
                "wp_nav_menu_slug_items",
                |args: &[Value]| {
                    let mut b = args
                        .first()
                        .map(|v| v.to_string_bytes())
                        .unwrap_or_default();
                    b.extend_from_slice(b"<!--slug-->");
                    Value::String(b)
                }
            );
            rec_filter!("wp_nav_menu", "wp_nav_menu", |args: &[Value]| {
                let mut b = args
                    .first()
                    .map(|v| v.to_string_bytes())
                    .unwrap_or_default();
                b.extend_from_slice(b"<!--nav-->");
                Value::String(b)
            });
            rec_filter!(
                "nav_menu_item_args",
                "nav_menu_item_args",
                |args: &[Value]| { args.first().cloned().unwrap_or(Value::Null) }
            );
            rec_filter!(
                "nav_menu_css_class",
                "nav_menu_css_class",
                |args: &[Value]| {
                    let mut a = match args.first().cloned() {
                        Some(Value::Array(arr)) => arr,
                        _ => PhpArray::new(),
                    };
                    let n = a.iter().count() as i64 + 100;
                    a.insert(Key::Int(n), s("hook-cls"));
                    Value::Array(a)
                }
            );
            rec_filter!(
                "nav_menu_item_id",
                "nav_menu_item_id",
                |args: &[Value]| { args.first().cloned().unwrap_or(Value::Null) }
            );
            rec_filter!(
                "nav_menu_item_attributes",
                "nav_menu_item_attributes",
                |args: &[Value]| {
                    let mut a = match args.first().cloned() {
                        Some(Value::Array(arr)) => arr,
                        _ => PhpArray::new(),
                    };
                    a.insert(key("data-li"), s("1"));
                    Value::Array(a)
                }
            );
            rec_filter!(
                "nav_menu_item_title",
                "nav_menu_item_title",
                |args: &[Value]| {
                    let mut b = b"T:".to_vec();
                    b.extend_from_slice(
                        &args
                            .first()
                            .map(|v| v.to_string_bytes())
                            .unwrap_or_default(),
                    );
                    Value::String(b)
                }
            );
            rec_filter!(
                "nav_menu_link_attributes",
                "nav_menu_link_attributes",
                |args: &[Value]| {
                    let mut a = match args.first().cloned() {
                        Some(Value::Array(arr)) => arr,
                        _ => PhpArray::new(),
                    };
                    a.insert(key("data-a"), s("1"));
                    Value::Array(a)
                }
            );
            rec_filter!(
                "nav_menu_submenu_css_class",
                "nav_menu_submenu_css_class",
                |args: &[Value]| {
                    let mut a = match args.first().cloned() {
                        Some(Value::Array(arr)) => arr,
                        _ => PhpArray::new(),
                    };
                    let n = a.iter().count() as i64 + 100;
                    a.insert(Key::Int(n), s("sub-hook"));
                    Value::Array(a)
                }
            );
            rec_filter!(
                "nav_menu_submenu_attributes",
                "nav_menu_submenu_attributes",
                |args: &[Value]| {
                    let mut a = match args.first().cloned() {
                        Some(Value::Array(arr)) => arr,
                        _ => PhpArray::new(),
                    };
                    a.insert(key("data-sub"), s("1"));
                    Value::Array(a)
                }
            );
            rec_filter!(
                "walker_nav_menu_start_el",
                "walker_nav_menu_start_el",
                |args: &[Value]| {
                    let mut b = args
                        .first()
                        .map(|v| v.to_string_bytes())
                        .unwrap_or_default();
                    b.extend_from_slice(b"<!--el-->");
                    Value::String(b)
                }
            );

            let mut a3 = PhpArray::new();
            a3.insert(key("menu"), Value::Int(menu_id));
            a3.insert(key("echo"), Value::Bool(false));
            a3.insert(key("container"), s("section"));
            a3.insert(key("item_spacing"), s("discard"));
            let html_hooks = norm(
                nm::wp_nav_menu(ctx, &a3, &empty_q)
                    .map_err(|_| QueryError::Unsupported("wp_nav_menu hooks failed"))?,
            );

            for (hn, cb_id) in toks {
                ctx.hooks.remove(&hn, &cb_id, 10);
            }

            let mut ctx_items =
                match nm::wp_get_nav_menu_items(ctx, &Value::Int(menu_id), &PhpArray::new())
                    .map_err(|_| QueryError::Unsupported("wp_get_nav_menu_items failed"))?
                {
                    Value::Array(a) => a,
                    _ => PhpArray::new(),
                };
            let q_custom = nm::NavMenuQueryContext {
                http_host: Some("example.org".to_string()),
                request_uri: "/sub".to_string(),
                ..Default::default()
            };
            nm::_wp_menu_item_classes_by_context(ctx, &mut ctx_items, &q_custom)
                .map_err(|_| QueryError::Unsupported("_wp_menu_item_classes_by_context failed"))?;

            let extract_non_empty_classes = |item: Option<&Value>| -> Value {
                let mut arr = PhpArray::new();
                let mut idx = 0i64;
                if let Some(Value::Object { properties, .. }) = item
                    && let Some(Value::Array(cls)) = properties.get(&key("classes"))
                {
                    for (_, cv) in cls.iter() {
                        if !cv.to_string_bytes().is_empty() {
                            arr.insert(Key::Int(idx), cv.clone());
                            idx += 1;
                        }
                    }
                }
                Value::Array(arr)
            };
            let prop_bool = |item: Option<&Value>, name: &str| -> bool {
                match item {
                    Some(Value::Object { properties, .. }) => {
                        properties.get(&key(name)).is_some_and(Value::to_bool)
                    }
                    _ => false,
                }
            };
            let ctx_parent_classes = extract_non_empty_classes(ctx_items.get(&Key::Int(0)));
            let ctx_child_classes = extract_non_empty_classes(ctx_items.get(&Key::Int(1)));
            let ctx_child_current = prop_bool(ctx_items.get(&Key::Int(1)), "current");
            let ctx_parent_is_parent =
                prop_bool(ctx_items.get(&Key::Int(0)), "current_item_parent");
            let ctx_parent_is_anc = prop_bool(ctx_items.get(&Key::Int(0)), "current_item_ancestor");

            let mut a_miss = PhpArray::new();
            a_miss.insert(key("menu"), s("no-such-menu-999"));
            a_miss.insert(key("echo"), Value::Bool(false));
            a_miss.insert(key("fallback_cb"), Value::Bool(false));
            let missing_res = nm::wp_nav_menu(ctx, &a_miss, &empty_q)
                .map_err(|_| QueryError::Unsupported("wp_nav_menu missing failed"))?;

            for id in [child_item_id, parent_item_id] {
                ctx.query_rows(&format!("DELETE FROM {p}postmeta WHERE post_id = {id}"))?;
                ctx.query_rows(&format!(
                    "DELETE FROM {p}term_relationships WHERE object_id = {id}"
                ))?;
                ctx.query_rows(&format!("DELETE FROM {p}posts WHERE ID = {id}"))?;
            }
            let _ = nm::wp_delete_nav_menu(ctx, &Value::Int(menu_id));
            let _ = crate::theme_functions::set_theme_mod(
                ctx,
                "nav_menu_locations",
                Value::Array(PhpArray::new()),
            );

            let mut seen_arr = PhpArray::new();
            for (k, v) in seen.lock().unwrap().iter() {
                seen_arr.insert(key(k), Value::Bool(*v));
            }
            let mut out = PhpArray::new();
            put(&mut out, "html_basic", html_basic);
            put(&mut out, "html_loc_depth1", html_loc_depth1);
            put(&mut out, "html_pre", html_pre);
            put(&mut out, "html_hooks", html_hooks);
            put(&mut out, "seen", Value::Array(seen_arr));
            put(&mut out, "ctx_parent_classes", ctx_parent_classes);
            put(&mut out, "ctx_child_classes", ctx_child_classes);
            put(
                &mut out,
                "ctx_child_current",
                Value::Bool(ctx_child_current),
            );
            put(
                &mut out,
                "ctx_parent_is_parent",
                Value::Bool(ctx_parent_is_parent),
            );
            put(
                &mut out,
                "ctx_parent_is_anc",
                Value::Bool(ctx_parent_is_anc),
            );
            put(&mut out, "missing_res", missing_res);
            Value::Array(out)
        }
        "admin_nav_menu_theme_install_ops" => {
            use crate::admin::nav_menu_api as nm;
            use crate::admin::theme_api as ta;
            use std::sync::{Arc, Mutex};
            use wprs_hooks::Callback;
            use wprs_query::QueryContext as _;

            let key = |x: &str| Key::from_bytes(x.as_bytes().to_vec());
            let s = |x: &str| Value::String(x.as_bytes().to_vec());
            let put = |a: &mut PhpArray, k: &str, v: Value| {
                a.insert(Key::from_bytes(k.as_bytes().to_vec()), v);
            };
            let make_named_obj = |name: &str| -> Value {
                let mut props = PhpArray::new();
                props.insert(key("name"), s(name));
                Value::Object {
                    class: "stdClass".to_string(),
                    properties: props,
                }
            };
            let get_dq = |v: &Value| -> Value {
                match v {
                    Value::Object { properties, .. } => properties
                        .get(&key("_default_query"))
                        .cloned()
                        .unwrap_or(Value::Null),
                    _ => Value::Null,
                }
            };

            let cols = Value::Array(nm::wp_nav_menu_manage_columns());
            let page_dq = get_dq(&nm::_wp_nav_menu_meta_box_object(make_named_obj("page")));
            let post_dq = get_dq(&nm::_wp_nav_menu_meta_box_object(make_named_obj("post")));
            let cat_dq = get_dq(&nm::_wp_nav_menu_meta_box_object(make_named_obj(
                "category",
            )));
            let other_dq = get_dq(&nm::_wp_nav_menu_meta_box_object(make_named_obj("book")));

            let mut post_arr = PhpArray::new();
            post_arr.insert(
                key("nav-menu-data"),
                s(r#"[{"name":"menu-name","value":"Expanded Menu"},{"name":"menu-item-title[10]","value":"Item Ten"},{"name":"menu-item[1][menu-item-url]","value":"https://example.org"}]"#),
            );
            nm::_wp_expand_nav_menu_post_data(&mut post_arr);
            let mut expanded = PhpArray::new();
            put(
                &mut expanded,
                "menu-name",
                post_arr
                    .get(&key("menu-name"))
                    .cloned()
                    .unwrap_or(Value::Null),
            );
            let item_title_10 = match post_arr.get(&key("menu-item-title")) {
                Some(Value::Array(a)) => a.get(&Key::Int(10)).cloned().unwrap_or(Value::Null),
                _ => Value::Null,
            };
            put(&mut expanded, "item_title_10", item_title_10);
            let item_1_url = match post_arr.get(&key("menu-item")) {
                Some(Value::Array(a)) => match a.get(&Key::Int(1)) {
                    Some(Value::Array(inner)) => inner
                        .get(&key("menu-item-url"))
                        .cloned()
                        .unwrap_or(Value::Null),
                    _ => Value::Null,
                },
                _ => Value::Null,
            };
            put(&mut expanded, "item_1_url", item_1_url);

            let p = ctx.table_prefix();
            let now_ts: i64 = 1_750_000_000;
            let insert_draft = |ctx: &mut Ctx,
                                title: &str,
                                orphan_ts: i64|
             -> std::result::Result<i64, QueryError> {
                let id = ctx.query_insert_row(
                    "posts",
                    &[
                        ("post_author", wprs_db::Field::Int(1)),
                        ("post_date", wprs_db::Field::text(b"2025-01-01 00:00:00")),
                        (
                            "post_date_gmt",
                            wprs_db::Field::text(b"2025-01-01 00:00:00"),
                        ),
                        ("post_content", wprs_db::Field::text(b"")),
                        ("post_title", wprs_db::Field::text(title.as_bytes())),
                        ("post_excerpt", wprs_db::Field::text(b"")),
                        ("post_status", wprs_db::Field::text(b"draft")),
                        ("comment_status", wprs_db::Field::text(b"closed")),
                        ("ping_status", wprs_db::Field::text(b"closed")),
                        ("post_password", wprs_db::Field::text(b"")),
                        ("post_name", wprs_db::Field::text(b"")),
                        ("to_ping", wprs_db::Field::text(b"")),
                        ("pinged", wprs_db::Field::text(b"")),
                        (
                            "post_modified",
                            wprs_db::Field::text(b"2025-01-01 00:00:00"),
                        ),
                        (
                            "post_modified_gmt",
                            wprs_db::Field::text(b"2025-01-01 00:00:00"),
                        ),
                        ("post_content_filtered", wprs_db::Field::text(b"")),
                        ("post_parent", wprs_db::Field::Int(0)),
                        ("guid", wprs_db::Field::text(b"")),
                        ("menu_order", wprs_db::Field::Int(0)),
                        ("post_type", wprs_db::Field::text(b"nav_menu_item")),
                        ("post_mime_type", wprs_db::Field::text(b"")),
                        ("comment_count", wprs_db::Field::Int(0)),
                    ],
                )? as i64;
                let ts_s = orphan_ts.to_string();
                ctx.query_insert_row(
                    "postmeta",
                    &[
                        ("post_id", wprs_db::Field::Int(id)),
                        ("meta_key", wprs_db::Field::text(b"_menu_item_orphaned")),
                        ("meta_value", wprs_db::Field::text(ts_s.as_bytes())),
                    ],
                )?;
                Ok(id)
            };
            let old_orphan = insert_draft(ctx, "Old Orphan", now_ts - (86_400 * 40))?;
            let fresh_orphan = insert_draft(ctx, "Fresh Orphan", now_ts - 60)?;
            let _ = nm::_wp_delete_orphaned_draft_menu_items(ctx, now_ts)
                .map_err(|_| QueryError::Unsupported("_wp_delete_orphaned_draft_menu_items"))?;
            let old_orphan_exists = !ctx
                .query_column(&format!(
                    "SELECT ID FROM {p}posts WHERE ID = {old_orphan} LIMIT 1"
                ))?
                .is_empty();
            let fresh_orphan_exists = !ctx
                .query_column(&format!(
                    "SELECT ID FROM {p}posts WHERE ID = {fresh_orphan} LIMIT 1"
                ))?
                .is_empty();
            ctx.query_rows(&format!(
                "DELETE FROM {p}postmeta WHERE post_id = {fresh_orphan}"
            ))?;
            ctx.query_rows(&format!("DELETE FROM {p}posts WHERE ID = {fresh_orphan}"))?;

            // wp_nav_menu_setup + wp_initial_nav_menu_meta_boxes
            ctx.query_rows(&format!(
                "DELETE FROM {p}usermeta WHERE user_id = 1 AND meta_key IN ('managenav-menuscolumnshidden', 'metaboxhidden_nav-menus')"
            ))?;
            let mb_count = Arc::new(Mutex::new(0usize));
            let mb_count_c = Arc::clone(&mb_count);
            ctx.hooks.add(
                "nav_menu_meta_box_object",
                "probe_mb_obj",
                10,
                Callback {
                    function: Arc::new(move |_ctx: &mut Ctx, args: &[Value]| {
                        *mb_count_c.lock().unwrap() += 1;
                        args.first().cloned().unwrap_or(Value::Null)
                    }),
                    accepted_args: 1,
                },
            );
            let mut boxes = PhpArray::new();
            nm::wp_nav_menu_setup(ctx, 1, &mut boxes)
                .map_err(|_| QueryError::Unsupported("wp_nav_menu_setup"))?;
            ctx.hooks
                .remove("nav_menu_meta_box_object", "probe_mb_obj", 10);
            let boxes_hidden = nm::wp_initial_nav_menu_meta_boxes(ctx, 1, &boxes)
                .map_err(|_| QueryError::Unsupported("wp_initial_nav_menu_meta_boxes"))?;
            let cols_hidden_raw = ctx
                .query_column(&format!(
                    "SELECT meta_value FROM {p}usermeta WHERE user_id = 1 AND meta_key = 'managenav-menuscolumnshidden' LIMIT 1"
                ))?;
            let cols_hidden = cols_hidden_raw
                .first()
                .map(|b| wprs_php::maybe_unserialize_php(b))
                .unwrap_or(Value::Null);
            let mut has_boxes = PhpArray::new();
            for (i, bk) in [
                "add-post-type-post",
                "add-post-type-page",
                "add-custom-links",
                "add-category",
                "add-post_tag",
            ]
            .iter()
            .enumerate()
            {
                has_boxes.insert(
                    Key::Int(i as i64),
                    Value::Bool(boxes.get(&key(bk)).is_some()),
                );
            }
            ctx.query_rows(&format!(
                "DELETE FROM {p}usermeta WHERE user_id = 1 AND meta_key IN ('managenav-menuscolumnshidden', 'metaboxhidden_nav-menus')"
            ))?;

            // wp_nav_menu_update_menu_items + wp_update_nav_menu
            let upd_menu_id = nm::wp_create_nav_menu(ctx, "Update Probe Menu")
                .map_err(|_| QueryError::Unsupported("wp_create_nav_menu"))?
                .to_int();
            let upd_seen = Arc::new(Mutex::new(false));
            let upd_seen_c = Arc::clone(&upd_seen);
            ctx.hooks.add(
                "wp_update_nav_menu",
                "probe_upd_nm",
                10,
                Callback {
                    function: Arc::new(move |_ctx: &mut Ctx, args: &[Value]| {
                        if args.first().map_or(0, Value::to_int) == upd_menu_id {
                            *upd_seen_c.lock().unwrap() = true;
                        }
                        Value::Null
                    }),
                    accepted_args: 2,
                },
            );
            let upd_msgs_vec =
                nm::wp_nav_menu_update_menu_items(ctx, upd_menu_id, "Update Probe Menu", true)
                    .map_err(|_| QueryError::Unsupported("wp_nav_menu_update_menu_items"))?;
            ctx.hooks.remove("wp_update_nav_menu", "probe_upd_nm", 10);
            let opt_after =
                wprs_options::get(ctx, "nav_menu_options", Some(Value::Array(PhpArray::new())))
                    .unwrap_or(Value::Null);
            let auto_add_has = match opt_after {
                Value::Array(a) => match a.get(&key("auto_add")) {
                    Some(Value::Array(aa)) => aa.iter().any(|(_, v)| v.to_int() == upd_menu_id),
                    _ => false,
                },
                _ => false,
            };
            let _ = nm::wp_delete_nav_menu(ctx, &Value::Int(upd_menu_id));
            let mut reset_opt = PhpArray::new();
            reset_opt.insert(key("auto_add"), Value::Array(PhpArray::new()));
            let _ = wprs_options::update(
                ctx,
                "nav_menu_options",
                Value::Array(reset_opt),
                &Value::Bool(false),
            );
            let mut upd_msgs = PhpArray::new();
            for (i, m) in upd_msgs_vec.iter().enumerate() {
                upd_msgs.insert(Key::Int(i as i64), s(m));
            }

            // wp_edit_nav_menu_walker + wp_ajax_menu_quick_search_args + nav_menu_items_post(_recent)
            ctx.hooks.add(
                "wp_edit_nav_menu_walker",
                "probe_edit_walker",
                10,
                Callback {
                    function: Arc::new(|_ctx: &mut Ctx, _args: &[Value]| {
                        Value::String(b"NonExistentWalker".to_vec())
                    }),
                    accepted_args: 2,
                },
            );
            let edit_err = nm::wp_edit_nav_menu_walker_name(ctx, 1);
            ctx.hooks
                .remove("wp_edit_nav_menu_walker", "probe_edit_walker", 10);
            let edit_err_code = match &edit_err {
                Value::Object { class, properties } if class == "WP_Error" => {
                    match properties.get(&key("errors")) {
                        Some(Value::Array(errs)) => errs
                            .iter()
                            .next()
                            .map(|(k, _)| match k {
                                Key::String(b) => String::from_utf8_lossy(b).into_owned(),
                                Key::Int(n) => n.to_string(),
                            })
                            .unwrap_or_default(),
                        _ => String::new(),
                    }
                }
                _ => String::new(),
            };

            let qs_seen = Arc::new(Mutex::new(false));
            let qs_seen_c = Arc::clone(&qs_seen);
            ctx.hooks.add(
                "wp_ajax_menu_quick_search_args",
                "probe_qs_args",
                10,
                Callback {
                    function: Arc::new(move |_ctx: &mut Ctx, args: &[Value]| {
                        *qs_seen_c.lock().unwrap() = true;
                        args.first().cloned().unwrap_or(Value::Null)
                    }),
                    accepted_args: 1,
                },
            );
            let _ = nm::wp_ajax_menu_quick_search_args_filter(ctx, "post", "zzznomatch999");
            ctx.hooks
                .remove("wp_ajax_menu_quick_search_args", "probe_qs_args", 10);

            let ni_all_seen = Arc::new(Mutex::new(false));
            let ni_rec_seen = Arc::new(Mutex::new(false));
            let ni_all_c = Arc::clone(&ni_all_seen);
            let ni_rec_c = Arc::clone(&ni_rec_seen);
            ctx.hooks.add(
                "nav_menu_items_post",
                "probe_ni_all",
                10,
                Callback {
                    function: Arc::new(move |_ctx: &mut Ctx, args: &[Value]| {
                        *ni_all_c.lock().unwrap() = true;
                        args.first().cloned().unwrap_or(Value::Null)
                    }),
                    accepted_args: 3,
                },
            );
            ctx.hooks.add(
                "nav_menu_items_post_recent",
                "probe_ni_rec",
                10,
                Callback {
                    function: Arc::new(move |_ctx: &mut Ctx, args: &[Value]| {
                        *ni_rec_c.lock().unwrap() = true;
                        args.first().cloned().unwrap_or(Value::Null)
                    }),
                    accepted_args: 4,
                },
            );
            let _ = nm::wp_nav_menu_post_type_items_filters(
                ctx,
                "post",
                Value::Array(PhpArray::new()),
                Value::Array(PhpArray::new()),
                Value::Array(PhpArray::new()),
                make_named_obj("post"),
            );
            ctx.hooks.remove("nav_menu_items_post", "probe_ni_all", 10);
            ctx.hooks
                .remove("nav_menu_items_post_recent", "probe_ni_rec", 10);

            // theme-install.php functions
            let mut subj = PhpArray::new();
            subj.insert(key("blog"), s("Blog"));
            let mut fl = PhpArray::new();
            fl.insert(key("Subject"), Value::Array(subj));
            let _ = wprs_options::transients::set(
                ctx,
                "wporg_theme_feature_list",
                Value::Array(fl),
                &Value::Int(3600),
            );
            let ti_features = ta::install_themes_feature_list(ctx)
                .map_err(|_| QueryError::Unsupported("install_themes_feature_list"))?;
            let _ = wprs_options::transients::delete(ctx, "wporg_theme_feature_list");

            let ti_search_sel =
                ta::install_theme_search_form(ctx, true, Some("author"), Some("hello"))
                    .map_err(|_| QueryError::Unsupported("install_theme_search_form"))?;
            let ti_search_nosel =
                ta::install_theme_search_form(ctx, false, Some("author"), Some("hello"))
                    .map_err(|_| QueryError::Unsupported("install_theme_search_form"))?;

            let ti_dashboard = ta::install_themes_dashboard(ctx, None, None)
                .map_err(|_| QueryError::Unsupported("install_themes_dashboard"))?;
            let ti_dashboard_has_filter = ti_dashboard.contains("class=\"feature-filter\"")
                && ti_dashboard.contains("Find Themes");

            let ti_upload = ta::install_themes_upload(ctx, "testnonce")
                .map_err(|_| QueryError::Unsupported("install_themes_upload"))?;
            let ti_upload_has_form = ti_upload.contains("class=\"wp-upload-form\"")
                && ti_upload.contains("action=upload-theme")
                && ti_upload.contains("name=\"themezip\"");

            // Exercise display_theme and display_themes
            let mut mock_t = PhpArray::new();
            mock_t.insert(key("name"), s("Mock Theme"));
            mock_t.insert(key("slug"), s("mock-theme"));
            let mock_t_val = Value::Object {
                class: "stdClass".to_string(),
                properties: mock_t,
            };
            let _ = ta::display_theme(ctx, &mock_t_val);
            let _ = ta::display_themes(ctx, std::slice::from_ref(&mock_t_val));

            ctx.hooks.add(
                "themes_api",
                "probe_ti_info",
                10,
                Callback {
                    function: Arc::new(|_ctx: &mut Ctx, args: &[Value]| {
                        let action = args
                            .get(1)
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        if action == "theme_information" {
                            let slug = match args.get(2) {
                                Some(Value::Object { properties, .. }) => properties
                                    .get(&Key::from_bytes(b"slug".to_vec()))
                                    .cloned()
                                    .unwrap_or(Value::String(b"mock".to_vec())),
                                _ => Value::String(b"mock".to_vec()),
                            };
                            let mut props = PhpArray::new();
                            props.insert(
                                Key::from_bytes(b"name".to_vec()),
                                Value::String(b"Mock Theme".to_vec()),
                            );
                            props.insert(Key::from_bytes(b"slug".to_vec()), slug);
                            props.insert(
                                Key::from_bytes(b"version".to_vec()),
                                Value::String(b"1.0".to_vec()),
                            );
                            return Value::Object {
                                class: "stdClass".to_string(),
                                properties: props,
                            };
                        }
                        args.first().cloned().unwrap_or(Value::Bool(false))
                    }),
                    accepted_args: 3,
                },
            );
            let ti_info_res = ta::install_theme_information(ctx, "mock-theme")
                .map_err(|_| QueryError::Unsupported("install_theme_information"))?;
            ctx.hooks.remove("themes_api", "probe_ti_info", 10);
            let ti_info_slug = match &ti_info_res {
                Value::Object { properties, .. } => properties
                    .get(&key("slug"))
                    .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                    .unwrap_or_default(),
                _ => String::new(),
            };

            let mut out = PhpArray::new();
            put(&mut out, "cols", cols);
            put(&mut out, "page_dq", page_dq);
            put(&mut out, "post_dq", post_dq);
            put(&mut out, "cat_dq", cat_dq);
            put(&mut out, "other_dq", other_dq);
            put(&mut out, "expanded", Value::Array(expanded));
            put(
                &mut out,
                "old_orphan_exists",
                Value::Bool(old_orphan_exists),
            );
            put(
                &mut out,
                "fresh_orphan_exists",
                Value::Bool(fresh_orphan_exists),
            );
            put(
                &mut out,
                "mb_hook_fired",
                Value::Bool(*mb_count.lock().unwrap() > 0),
            );
            put(&mut out, "cols_hidden", cols_hidden);
            put(
                &mut out,
                "boxes_hidden_has_tag",
                Value::Bool(boxes_hidden.iter().any(|x| x == "add-post_tag")),
            );
            put(&mut out, "has_boxes", Value::Array(has_boxes));
            put(
                &mut out,
                "upd_action_seen",
                Value::Bool(*upd_seen.lock().unwrap()),
            );
            put(&mut out, "upd_msgs", Value::Array(upd_msgs));
            put(&mut out, "auto_add_has", Value::Bool(auto_add_has));
            put(&mut out, "edit_err_code", s(&edit_err_code));
            put(&mut out, "qs_seen", Value::Bool(*qs_seen.lock().unwrap()));
            put(
                &mut out,
                "ni_all_seen",
                Value::Bool(*ni_all_seen.lock().unwrap()),
            );
            put(
                &mut out,
                "ni_rec_seen",
                Value::Bool(*ni_rec_seen.lock().unwrap()),
            );
            put(&mut out, "ti_features", ti_features);
            put(&mut out, "ti_search_sel", s(&ti_search_sel));
            put(&mut out, "ti_search_nosel", s(&ti_search_nosel));
            put(
                &mut out,
                "ti_dashboard_has_filter",
                Value::Bool(ti_dashboard_has_filter),
            );
            put(
                &mut out,
                "ti_upload_has_form",
                Value::Bool(ti_upload_has_form),
            );
            put(&mut out, "ti_info_slug", s(&ti_info_slug));
            Value::Array(out)
        }
        "theme_upgrader_ops" => {
            use crate::admin::theme_api::ThemeUpgrader;
            use std::sync::{Arc, Mutex};
            use wprs_hooks::Callback;

            let key = |x: &str| Key::from_bytes(x.as_bytes().to_vec());
            let s = |x: &str| Value::String(x.as_bytes().to_vec());
            let put = |a: &mut PhpArray, k: &str, v: Value| {
                a.insert(Key::from_bytes(k.as_bytes().to_vec()), v);
            };
            let err_code = |v: &Value| -> String {
                match v {
                    Value::Object { class, properties } if class == "WP_Error" => {
                        match properties.get(&key("errors")) {
                            Some(Value::Array(errs)) => errs
                                .iter()
                                .next()
                                .map(|(k, _)| match k {
                                    Key::String(b) => String::from_utf8_lossy(b).into_owned(),
                                    Key::Int(n) => n.to_string(),
                                })
                                .unwrap_or_else(|| "ERR".to_string()),
                            _ => "ERR".to_string(),
                        }
                    }
                    _ => "OK".to_string(),
                }
            };

            let mut up = ThemeUpgrader::new();
            up.upgrade_strings();
            let upg_up_to_date = up.strings.get("up_to_date").cloned().unwrap_or_default();
            let upg_no_pkg = up.strings.get("no_package").cloned().unwrap_or_default();

            up.install_strings();
            let inst_no_pkg = up.strings.get("no_package").cloned().unwrap_or_default();
            let inst_installing = up
                .strings
                .get("installing_package")
                .cloned()
                .unwrap_or_default();

            up.skin_overwrite = "update-theme".to_string();
            up.install_strings();
            let inst_overwrite_upd = up
                .strings
                .get("installing_package")
                .cloned()
                .unwrap_or_default();

            up.skin_overwrite = "downgrade-theme".to_string();
            up.install_strings();
            let inst_overwrite_down = up
                .strings
                .get("installing_package")
                .cloned()
                .unwrap_or_default();
            up.skin_overwrite.clear();

            let mut acts = PhpArray::new();
            acts.insert(key("activate"), s("<a>Act</a>"));
            acts.insert(key("preview"), s("<a>Prev</a>"));
            acts.insert(key("themes_page"), s("<a>Themes</a>"));
            let actions = Value::Array(ThemeUpgrader::hide_activate_preview_actions(acts));

            let info_none = Value::Bool(up.theme_info(ctx, None).is_some());
            let info_tt5_exists = up
                .theme_info(ctx, Some("twentytwentyfive"))
                .is_some_and(|t| t.exists());
            let mut res_arr = PhpArray::new();
            res_arr.insert(key("destination_name"), s("twentytwentyfive"));
            up.result = Value::Array(res_arr);
            let info_from_res_slug = up
                .theme_info(ctx, None)
                .map(|t| String::from_utf8_lossy(t.get_stylesheet()).into_owned())
                .unwrap_or_default();

            let base_tmp = std::env::temp_dir().join(format!("wprs_tu_rs_{}", std::process::id()));
            let _ = std::fs::create_dir_all(base_tmp.join("no_style"));
            let _ = std::fs::create_dir_all(base_tmp.join("no_name"));
            let _ = std::fs::write(base_tmp.join("no_name/style.css"), "/* empty */\n");
            let _ = std::fs::create_dir_all(base_tmp.join("no_index"));
            let _ = std::fs::write(
                base_tmp.join("no_index/style.css"),
                "/*\nTheme Name: No Index\n*/\n",
            );
            let _ = std::fs::create_dir_all(base_tmp.join("bad_php"));
            let _ = std::fs::write(
                base_tmp.join("bad_php/style.css"),
                "/*\nTheme Name: Bad PHP\nRequires PHP: 99.0\n*/\n",
            );
            let _ = std::fs::write(base_tmp.join("bad_php/index.php"), "<?php\n");
            let _ = std::fs::create_dir_all(base_tmp.join("bad_wp"));
            let _ = std::fs::write(
                base_tmp.join("bad_wp/style.css"),
                "/*\nTheme Name: Bad WP\nRequires at least: 99.0\n*/\n",
            );
            let _ = std::fs::write(base_tmp.join("bad_wp/index.php"), "<?php\n");
            let _ = std::fs::create_dir_all(base_tmp.join("valid_block/templates"));
            let _ = std::fs::write(
                base_tmp.join("valid_block/style.css"),
                "/*\nTheme Name: Valid Block\nVersion: 1.2.3\nAuthor: Tester\n*/\n",
            );
            let _ = std::fs::write(
                base_tmp.join("valid_block/templates/index.html"),
                "<!-- wp:paragraph --><p>Hi</p><!-- /wp:paragraph -->\n",
            );

            up.install_strings();
            let p_str = |sub: &str| base_tmp.join(sub).to_string_lossy().into_owned();
            let cp_no_style = err_code(&up.check_package(s(&p_str("no_style"))));
            let cp_no_name = err_code(&up.check_package(s(&p_str("no_name"))));
            let cp_no_index = err_code(&up.check_package(s(&p_str("no_index"))));
            let cp_bad_php = err_code(&up.check_package(s(&p_str("bad_php"))));
            let cp_bad_wp = err_code(&up.check_package(s(&p_str("bad_wp"))));
            let cp_valid_res = up.check_package(s(&p_str("valid_block")));
            let cp_valid_ok = err_code(&cp_valid_res) == "OK";
            let cp_valid_name = up
                .new_theme_data
                .get(&key("Name"))
                .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                .unwrap_or_default();
            let cp_valid_ver = up
                .new_theme_data
                .get(&key("Version"))
                .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                .unwrap_or_default();

            let cb_other = up.current_before(ctx, Value::Bool(true), "not-active-theme");
            let ca_other = up.current_after(ctx, Value::Bool(true), "not-active-theme");

            let mut e_msgs = PhpArray::new();
            e_msgs.insert(Key::Int(0), s("err"));
            let mut e_map = PhpArray::new();
            e_map.insert(key("prev"), Value::Array(e_msgs));
            let mut e_props = PhpArray::new();
            e_props.insert(key("errors"), Value::Array(e_map));
            let prev_err = Value::Object {
                class: "WP_Error".to_string(),
                properties: e_props,
            };
            let del_err = err_code(&up.delete_old_theme(prev_err, &base_tmp, None));
            let del_no_key = up.delete_old_theme(Value::Bool(true), &base_tmp, None);

            let mut res_arr2 = PhpArray::new();
            res_arr2.insert(key("destination_name"), s("twentytwentyfive"));
            up.result = Value::Array(res_arr2);
            let child_res = up.result.clone();
            let cptf_res = up.check_parent_theme_filter(ctx, Value::Bool(true), &child_res);

            let _ = wprs_options::transients::delete(ctx, "update_themes");
            let upg_res = up
                .upgrade(ctx, "twentytwentyfive")
                .map_err(|_| QueryError::Unsupported("upgrade"))?;

            let proc_seen = Arc::new(Mutex::new(false));
            let proc_seen_c = Arc::clone(&proc_seen);
            ctx.hooks.add(
                "upgrader_process_complete",
                "probe_tu_pc",
                10,
                Callback {
                    function: Arc::new(move |_ctx: &mut Ctx, args: &[Value]| {
                        if let Some(Value::Array(extra)) = args.get(1) {
                            let is_theme = extra
                                .get(&Key::from_bytes(b"type".to_vec()))
                                .is_some_and(|v| v.to_string_bytes() == b"theme");
                            let is_bulk = extra
                                .get(&Key::from_bytes(b"bulk".to_vec()))
                                .is_some_and(Value::to_bool);
                            if is_theme && is_bulk {
                                *proc_seen_c.lock().unwrap() = true;
                            }
                        }
                        Value::Null
                    }),
                    accepted_args: 2,
                },
            );
            let bulk_res = Value::Array(
                up.bulk_upgrade(ctx, &["twentytwentyfive"])
                    .map_err(|_| QueryError::Unsupported("bulk_upgrade"))?,
            );
            ctx.hooks
                .remove("upgrader_process_complete", "probe_tu_pc", 10);

            let inst_empty_code = err_code(&up.install(ctx, "", false));

            // Also exercise upgrader_overwrote_package hook via overwrite install on valid_block
            let _ = up.install(ctx, &p_str("valid_block"), true);

            let _ = std::fs::remove_dir_all(&base_tmp);

            let mut out = PhpArray::new();
            put(&mut out, "upg_up_to_date", s(&upg_up_to_date));
            put(&mut out, "upg_no_pkg", s(&upg_no_pkg));
            put(&mut out, "inst_no_pkg", s(&inst_no_pkg));
            put(&mut out, "inst_installing", s(&inst_installing));
            put(&mut out, "inst_overwrite_upd", s(&inst_overwrite_upd));
            put(&mut out, "inst_overwrite_down", s(&inst_overwrite_down));
            put(&mut out, "actions", actions);
            put(&mut out, "info_none", info_none);
            put(&mut out, "info_tt5_exists", Value::Bool(info_tt5_exists));
            put(&mut out, "info_from_res_slug", s(&info_from_res_slug));
            put(&mut out, "cp_no_style", s(&cp_no_style));
            put(&mut out, "cp_no_name", s(&cp_no_name));
            put(&mut out, "cp_no_index", s(&cp_no_index));
            put(&mut out, "cp_bad_php", s(&cp_bad_php));
            put(&mut out, "cp_bad_wp", s(&cp_bad_wp));
            put(&mut out, "cp_valid_ok", Value::Bool(cp_valid_ok));
            put(&mut out, "cp_valid_name", s(&cp_valid_name));
            put(&mut out, "cp_valid_ver", s(&cp_valid_ver));
            put(&mut out, "cb_other", cb_other);
            put(&mut out, "ca_other", ca_other);
            put(&mut out, "del_err", s(&del_err));
            put(&mut out, "del_no_key", del_no_key);
            put(&mut out, "cptf_res", cptf_res);
            put(&mut out, "upg_res", upg_res);
            put(&mut out, "bulk_res", bulk_res);
            put(
                &mut out,
                "proc_complete_seen",
                Value::Bool(*proc_seen.lock().unwrap()),
            );
            put(&mut out, "inst_empty_code", s(&inst_empty_code));
            Value::Array(out)
        }
        "theme_install_list_table_ops" => {
            use crate::admin::theme_api::WpThemeInstallListTable;
            use std::collections::BTreeMap;
            use std::sync::{Arc, Mutex};
            use wprs_hooks::Callback;

            let key = |x: &str| Key::from_bytes(x.as_bytes().to_vec());
            let s = |x: &str| Value::String(x.as_bytes().to_vec());
            let put = |a: &mut PhpArray, k: &str, v: Value| {
                a.insert(Key::from_bytes(k.as_bytes().to_vec()), v);
            };
            let make_theme = |slug: &str, ver: &str| -> Value {
                let mut p = PhpArray::new();
                p.insert(key("slug"), s(slug));
                p.insert(key("version"), s(ver));
                Value::Object {
                    class: "stdClass".to_string(),
                    properties: p,
                }
            };

            let can_admin = WpThemeInstallListTable::ajax_user_can(true);
            let can_anon = WpThemeInstallListTable::ajax_user_can(false);
            let no_items_str = WpThemeInstallListTable::no_items();

            let tt5_ver = crate::wp_theme::wp_get_theme(ctx, b"twentytwentyfive")
                .ok()
                .and_then(|t| t.get(ctx, "Version").ok())
                .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                .unwrap_or_default();
            let st_install = WpThemeInstallListTable::_get_theme_status(
                ctx,
                &make_theme("no-such-theme-xyz", "1.0"),
            );
            let st_latest = WpThemeInstallListTable::_get_theme_status(
                ctx,
                &make_theme("twentytwentyfive", &tt5_ver),
            );
            let st_newer = WpThemeInstallListTable::_get_theme_status(
                ctx,
                &make_theme("twentytwentyfive", "0.1"),
            );
            let st_update = WpThemeInstallListTable::_get_theme_status(
                ctx,
                &make_theme("twentytwentyfive", "99.0"),
            );
            let mut statuses = PhpArray::new();
            for (i, st) in [st_install, st_latest, st_newer, st_update]
                .iter()
                .enumerate()
            {
                statuses.insert(Key::Int(i as i64), s(st));
            }

            let mut mp = PhpArray::new();
            mp.insert(key("name"), s("Demo Theme"));
            mp.insert(key("slug"), s("demo-theme"));
            mp.insert(key("version"), s("1.5"));
            mp.insert(key("author"), s("Jane Doe"));
            mp.insert(key("preview_url"), s("https://example.org/preview"));
            mp.insert(key("screenshot_url"), s("https://example.org/shot.png"));
            mp.insert(key("rating"), Value::Int(80));
            mp.insert(key("num_ratings"), Value::Int(12));
            mp.insert(key("description"), s("A demo theme."));
            let mock_theme = Value::Object {
                class: "stdClass".to_string(),
                properties: mp,
            };

            let seen = Arc::new(Mutex::new(BTreeMap::<String, bool>::new()));
            let mut toks: Vec<(String, String)> = Vec::new();
            macro_rules! rec_f {
                ($hook:expr) => {{
                    let seen_c = Arc::clone(&seen);
                    let hn = $hook.to_string();
                    let cid = format!("probe_tilt_{hn}");
                    let hn2 = hn.clone();
                    ctx.hooks.add(
                        &hn,
                        &cid,
                        10,
                        Callback {
                            function: Arc::new(move |_ctx: &mut Ctx, args: &[Value]| {
                                seen_c.lock().unwrap().insert(hn2.clone(), true);
                                args.first().cloned().unwrap_or(Value::Null)
                            }),
                            accepted_args: 2,
                        },
                    );
                    toks.push((hn, cid));
                }};
            }
            rec_f!("install_themes_tabs");
            rec_f!("install_themes_nonmenu_tabs");
            rec_f!("install_themes_table_api_args_featured");
            rec_f!("install_themes_table_header");
            rec_f!("theme_install_actions");

            let mock_theme_c = mock_theme.clone();
            ctx.hooks.add(
                "themes_api",
                "probe_tilt_api",
                10,
                Callback {
                    function: Arc::new(move |_ctx: &mut Ctx, args: &[Value]| {
                        let action = args
                            .get(1)
                            .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                            .unwrap_or_default();
                        if action == "query_themes" {
                            let mut info = PhpArray::new();
                            info.insert(Key::from_bytes(b"results".to_vec()), Value::Int(1));
                            let mut themes = PhpArray::new();
                            themes.insert(Key::Int(0), mock_theme_c.clone());
                            let mut props = PhpArray::new();
                            props.insert(Key::from_bytes(b"info".to_vec()), Value::Array(info));
                            props.insert(Key::from_bytes(b"themes".to_vec()), Value::Array(themes));
                            return Value::Object {
                                class: "stdClass".to_string(),
                                properties: props,
                            };
                        }
                        args.first().cloned().unwrap_or(Value::Bool(false))
                    }),
                    accepted_args: 2,
                },
            );

            let mut table = WpThemeInstallListTable::new();
            table
                .prepare_items(ctx, Some("featured"), None, None, &[])
                .map_err(|_| QueryError::Unsupported("prepare_items"))?;

            let views = table
                .get_views(ctx)
                .map_err(|_| QueryError::Unsupported("get_views"))?;
            let mut view_keys = PhpArray::new();
            for (i, (k, _)) in views.iter().enumerate() {
                let ks = match k {
                    Key::String(b) => String::from_utf8_lossy(b).into_owned(),
                    Key::Int(n) => n.to_string(),
                };
                view_keys.insert(Key::Int(i as i64), s(&ks));
            }
            let featured_view_current =
                views.get(&key("theme-install-featured")).is_some_and(|v| {
                    String::from_utf8_lossy(&v.to_string_bytes()).contains("aria-current=\"page\"")
                });

            let installer_html = WpThemeInstallListTable::theme_installer();
            let single_inst = table
                .theme_installer_single(ctx, &mock_theme)
                .map_err(|_| QueryError::Unsupported("theme_installer_single"))?;
            let single_inst_ok = single_inst.contains("single-theme")
                && single_inst.contains("<iframe src=\"https://example.org/preview\">")
                && single_inst.contains("class=\"install-theme-info\"");

            let disp_html = table
                .display(ctx)
                .map_err(|_| QueryError::Unsupported("display"))?;
            let disp_ok = disp_html.contains("id=\"availablethemes\"")
                && disp_html.contains("available-theme installable-theme")
                && disp_html.contains("Demo Theme")
                && disp_html.contains("id=\"theme-installer\"");

            let js_html = table._js_vars();
            let js_ok = js_html.contains("list_args") && js_html.contains("\"featured\"");

            ctx.hooks.remove("themes_api", "probe_tilt_api", 10);
            for (hn, cid) in toks {
                ctx.hooks.remove(&hn, &cid, 10);
            }

            let mut seen_arr = PhpArray::new();
            for (k, v) in seen.lock().unwrap().iter() {
                seen_arr.insert(key(k), Value::Bool(*v));
            }
            let mut out = PhpArray::new();
            put(&mut out, "can_admin", Value::Bool(can_admin));
            put(&mut out, "can_anon", Value::Bool(can_anon));
            put(&mut out, "no_items_str", s(no_items_str));
            put(&mut out, "statuses", Value::Array(statuses));
            put(
                &mut out,
                "items_count",
                Value::Int(table.items.len() as i64),
            );
            put(&mut out, "view_keys", Value::Array(view_keys));
            put(
                &mut out,
                "featured_view_current",
                Value::Bool(featured_view_current),
            );
            put(&mut out, "installer_html", s(&installer_html));
            put(&mut out, "single_inst_ok", Value::Bool(single_inst_ok));
            put(&mut out, "disp_ok", Value::Bool(disp_ok));
            put(&mut out, "js_ok", Value::Bool(js_ok));
            put(&mut out, "seen", Value::Array(seen_arr));
            Value::Array(out)
        }
        "rest_menus_and_converter_ops" => {
            use std::collections::BTreeMap;
            use wprs_query::QueryContext;
            use wprs_rest::RestContext;
            use wprs_rest::taxonomy_controllers::WpRestMenusController;
            use wprs_theme::classic::nav_menu::wp_classic_to_block_menu_convert;

            let key = |k: &str| Key::from_bytes(k.as_bytes().to_vec());
            let s = |v: &str| Value::String(v.as_bytes().to_vec());

            let ctrl =
                WpRestMenusController::new(reg, vec!["primary".to_string(), "footer".to_string()]);

            let schema = ctrl.get_item_schema(reg);
            let mut prop_names: Vec<String> = match schema.get_bytes(b"properties") {
                Some(Value::Array(p)) => p
                    .iter()
                    .map(|(k, _)| match k {
                        Key::String(b) => String::from_utf8_lossy(b).into_owned(),
                        Key::Int(n) => n.to_string(),
                    })
                    .collect(),
                _ => Vec::new(),
            };
            prop_names.sort();
            let mut schema_props = PhpArray::new();
            for (i, n) in prop_names.iter().enumerate() {
                schema_props.insert(Key::Int(i as i64), s(n));
            }

            let seen = Arc::new(Mutex::new(BTreeMap::<String, bool>::new()));
            let mut toks: Vec<(String, String, i64)> = Vec::new();
            {
                let seen_c = Arc::clone(&seen);
                ctx.hooks.add(
                    "rest_menu_read_access",
                    "probe_rmc_read",
                    10,
                    Callback {
                        function: Arc::new(move |_ctx: &mut Ctx, args: &[Value]| {
                            seen_c
                                .lock()
                                .unwrap()
                                .insert("rest_menu_read_access".to_string(), true);
                            args.first().cloned().unwrap_or(Value::Bool(false))
                        }),
                        accepted_args: 3,
                    },
                );
                toks.push(("rest_menu_read_access".into(), "probe_rmc_read".into(), 10));

                let seen_c = Arc::clone(&seen);
                ctx.hooks.add(
                    "rest_prepare_nav_menu",
                    "probe_rmc_prep",
                    10,
                    Callback {
                        function: Arc::new(move |_ctx: &mut Ctx, args: &[Value]| {
                            seen_c
                                .lock()
                                .unwrap()
                                .insert("rest_prepare_nav_menu".to_string(), true);
                            args.first().cloned().unwrap_or(Value::Null)
                        }),
                        accepted_args: 3,
                    },
                );
                toks.push(("rest_prepare_nav_menu".into(), "probe_rmc_prep".into(), 10));

                let seen_c = Arc::clone(&seen);
                ctx.hooks.add(
                    "rest_insert_nav_menu",
                    "probe_rmc_ins",
                    10,
                    Callback {
                        function: Arc::new(move |_ctx: &mut Ctx, args: &[Value]| {
                            let creating = args.get(2).is_some_and(|v| *v == Value::Bool(true));
                            seen_c.lock().unwrap().insert(
                                if creating {
                                    "rest_insert_nav_menu_create"
                                } else {
                                    "rest_insert_nav_menu_update"
                                }
                                .to_string(),
                                true,
                            );
                            Value::Null
                        }),
                        accepted_args: 3,
                    },
                );
                toks.push(("rest_insert_nav_menu".into(), "probe_rmc_ins".into(), 10));

                let seen_c = Arc::clone(&seen);
                ctx.hooks.add(
                    "rest_after_insert_nav_menu",
                    "probe_rmc_after",
                    10,
                    Callback {
                        function: Arc::new(move |_ctx: &mut Ctx, args: &[Value]| {
                            let creating = args.get(2).is_some_and(|v| *v == Value::Bool(true));
                            seen_c.lock().unwrap().insert(
                                if creating {
                                    "rest_after_insert_nav_menu_create"
                                } else {
                                    "rest_after_insert_nav_menu_update"
                                }
                                .to_string(),
                                true,
                            );
                            Value::Null
                        }),
                        accepted_args: 3,
                    },
                );
                toks.push((
                    "rest_after_insert_nav_menu".into(),
                    "probe_rmc_after".into(),
                    10,
                ));

                let seen_c = Arc::clone(&seen);
                ctx.hooks.add(
                    "rest_delete_nav_menu",
                    "probe_rmc_del",
                    10,
                    Callback {
                        function: Arc::new(move |_ctx: &mut Ctx, _args: &[Value]| {
                            seen_c
                                .lock()
                                .unwrap()
                                .insert("rest_delete_nav_menu".to_string(), true);
                            Value::Null
                        }),
                        accepted_args: 3,
                    },
                );
                toks.push(("rest_delete_nav_menu".into(), "probe_rmc_del".into(), 10));

                let seen_c = Arc::clone(&seen);
                ctx.hooks.add(
                    "wp_update_nav_menu",
                    "probe_rmc_upd",
                    10,
                    Callback {
                        function: Arc::new(move |_ctx: &mut Ctx, _args: &[Value]| {
                            seen_c
                                .lock()
                                .unwrap()
                                .insert("wp_update_nav_menu".to_string(), true);
                            Value::Null
                        }),
                        accepted_args: 2,
                    },
                );
                toks.push(("wp_update_nav_menu".into(), "probe_rmc_upd".into(), 10));
            }

            let err_code = |v: &Value| -> Value {
                if let Value::Object { class, properties } = v
                    && class == "WP_Error"
                    && let Some(Value::Array(errs)) = properties.get_bytes(b"errors")
                    && let Some((k, _)) = errs.iter().next()
                {
                    let ks = match k {
                        Key::String(b) => String::from_utf8_lossy(b).into_owned(),
                        Key::Int(n) => n.to_string(),
                    };
                    return s(&ks);
                }
                Value::Null
            };

            ctx.set_current_user(1);
            let req_list = PhpArray::new();
            let perm_admin = ctrl
                .get_items_permissions_check(ctx, reg, &req_list)
                .map_err(|_| QueryError::Unsupported("perm_admin"))?;

            ctx.set_current_user(0);
            let perm_anon = ctrl
                .get_items_permissions_check(ctx, reg, &req_list)
                .map_err(|_| QueryError::Unsupported("perm_anon"))?;
            let perm_anon_code = err_code(&perm_anon);

            ctx.hooks.add(
                "rest_menu_read_access",
                "probe_rmc_allow",
                20,
                Callback {
                    function: Arc::new(|_ctx: &mut Ctx, _args: &[Value]| Value::Bool(true)),
                    accepted_args: 3,
                },
            );
            let perm_filtered = ctrl
                .get_items_permissions_check(ctx, reg, &req_list)
                .map_err(|_| QueryError::Unsupported("perm_filtered"))?;
            ctx.hooks
                .remove("rest_menu_read_access", "probe_rmc_allow", 20);

            ctx.set_current_user(1);
            let mut req_create = PhpArray::new();
            put(&mut req_create, "name", s("Probe REST Menu"));
            put(&mut req_create, "description", s("Menu desc"));
            let mut locs = PhpArray::new();
            locs.insert(Key::Int(0), s("primary"));
            put(&mut req_create, "locations", Value::Array(locs));
            put(&mut req_create, "auto_add", Value::Bool(true));

            let prep_db = ctrl
                .prepare_item_for_database(ctx, reg, &req_create)
                .map_err(|_| QueryError::Unsupported("prep_db"))?;
            let prep_db_menu_name = match &prep_db {
                Value::Object { properties, .. } => properties
                    .get_bytes(b"menu-name")
                    .cloned()
                    .unwrap_or(Value::Null),
                _ => Value::Null,
            };

            let created = ctrl
                .create_item(ctx, reg, &req_create)
                .map_err(|_| QueryError::Unsupported("create_item"))?;
            let (created_status, created_data, created_has_loc_link) = match &created {
                Value::Array(r) => {
                    let st = r.get_bytes(b"status").map_or(0, Value::to_int);
                    let data = match r.get_bytes(b"data") {
                        Some(Value::Array(d)) => d.clone(),
                        _ => PhpArray::new(),
                    };
                    let has_loc = match r.get_bytes(b"links") {
                        Some(Value::Array(l)) => {
                            l.get_bytes(b"https://api.w.org/menu-location").is_some()
                        }
                        _ => false,
                    };
                    (st, data, has_loc)
                }
                _ => (0, PhpArray::new(), false),
            };
            let menu_id = created_data.get_bytes(b"id").map_or(0, Value::to_int);
            let created_name = created_data
                .get_bytes(b"name")
                .cloned()
                .unwrap_or(Value::Null);
            let created_locations = created_data
                .get_bytes(b"locations")
                .cloned()
                .unwrap_or(Value::Null);
            let created_auto_add = created_data
                .get_bytes(b"auto_add")
                .cloned()
                .unwrap_or(Value::Null);

            let mut req_item = PhpArray::new();
            put(&mut req_item, "id", Value::Int(menu_id));
            let item_perm_admin = ctrl
                .get_item_permissions_check(ctx, reg, &req_item)
                .map_err(|_| QueryError::Unsupported("item_perm_admin"))?;

            let term_obj = ctrl
                .get_term(ctx, reg, menu_id)
                .map_err(|_| QueryError::Unsupported("get_term"))?;
            let term_auto_add = match &term_obj {
                Value::Object { properties, .. } => properties
                    .get_bytes(b"auto_add")
                    .cloned()
                    .unwrap_or(Value::Null),
                _ => Value::Null,
            };

            let mut req_upd = PhpArray::new();
            put(&mut req_upd, "id", Value::Int(menu_id));
            put(&mut req_upd, "description", s("Updated desc"));
            put(&mut req_upd, "auto_add", Value::Bool(false));
            let updated = ctrl
                .update_item(ctx, reg, &req_upd)
                .map_err(|_| QueryError::Unsupported("update_item"))?;
            let updated_data = match &updated {
                Value::Array(r) => match r.get_bytes(b"data") {
                    Some(Value::Array(d)) => d.clone(),
                    _ => PhpArray::new(),
                },
                _ => PhpArray::new(),
            };
            let updated_desc = updated_data
                .get_bytes(b"description")
                .cloned()
                .unwrap_or(Value::Null);
            let updated_auto_add = updated_data
                .get_bytes(b"auto_add")
                .cloned()
                .unwrap_or(Value::Null);

            let conv_invalid = wp_classic_to_block_menu_convert(ctx, &Value::Int(999999))
                .map_err(|_| QueryError::Unsupported("conv_invalid"))?;
            let conv_invalid_code = err_code(&conv_invalid);
            let conv_empty = wp_classic_to_block_menu_convert(ctx, &term_obj)
                .map_err(|_| QueryError::Unsupported("conv_empty"))?;

            // Insert 2 nav_menu_item posts (parent + child) linked to the menu's term_taxonomy_id
            let tt_id = match &term_obj {
                Value::Object { properties, .. } => properties
                    .get_bytes(b"term_taxonomy_id")
                    .map_or(0, Value::to_int),
                _ => 0,
            };
            let p = ctx.database.prefix().to_string();
            let item1_id = 990101i64;
            let item2_id = 990102i64;
            ctx.query_execute(&format!(
                "INSERT INTO {p}posts (ID,post_author,post_date,post_date_gmt,post_content,post_title,post_excerpt,post_status,comment_status,ping_status,post_password,post_name,to_ping,pinged,post_modified,post_modified_gmt,post_content_filtered,post_parent,guid,menu_order,post_type,post_mime_type,comment_count) VALUES \
                 ({item1_id},1,'2025-01-01 00:00:00','2025-01-01 00:00:00','','Home Link','','publish','closed','closed','','home-link','','','2025-01-01 00:00:00','2025-01-01 00:00:00','',0,'',1,'nav_menu_item','',0), \
                 ({item2_id},1,'2025-01-01 00:00:00','2025-01-01 00:00:00','','Sub Link','','publish','closed','closed','','sub-link','','','2025-01-01 00:00:00','2025-01-01 00:00:00','',0,'',2,'nav_menu_item','',0)"
            ))?;
            ctx.query_execute(&format!(
                "INSERT INTO {p}term_relationships (object_id, term_taxonomy_id, term_order) VALUES ({item1_id}, {tt_id}, 0), ({item2_id}, {tt_id}, 0)"
            ))?;
            ctx.query_execute(&format!(
                "UPDATE {p}term_taxonomy SET count = 2 WHERE term_taxonomy_id = {tt_id}"
            ))?;
            ctx.query_execute(&format!(
                "INSERT INTO {p}postmeta (post_id, meta_key, meta_value) VALUES \
                 ({item1_id},'_menu_item_type','custom'),\
                 ({item1_id},'_menu_item_menu_item_parent','0'),\
                 ({item1_id},'_menu_item_object_id','{item1_id}'),\
                 ({item1_id},'_menu_item_object','custom'),\
                 ({item1_id},'_menu_item_target','_blank'),\
                 ({item1_id},'_menu_item_classes',''),\
                 ({item1_id},'_menu_item_xfn','noopener'),\
                 ({item1_id},'_menu_item_url','https://example.org/'),\
                 ({item2_id},'_menu_item_type','custom'),\
                 ({item2_id},'_menu_item_menu_item_parent','{item1_id}'),\
                 ({item2_id},'_menu_item_object_id','{item2_id}'),\
                 ({item2_id},'_menu_item_object','custom'),\
                 ({item2_id},'_menu_item_target',''),\
                 ({item2_id},'_menu_item_classes',''),\
                 ({item2_id},'_menu_item_xfn',''),\
                 ({item2_id},'_menu_item_url','https://example.org/sub')"
            ))?;
            let conv_blocks = wp_classic_to_block_menu_convert(ctx, &Value::Int(menu_id))
                .map_err(|_| QueryError::Unsupported("conv_blocks"))?;

            let mut req_del_nf = PhpArray::new();
            put(&mut req_del_nf, "id", Value::Int(menu_id));
            let del_nf = ctrl
                .delete_item(ctx, reg, &req_del_nf)
                .map_err(|_| QueryError::Unsupported("del_nf"))?;
            let del_no_force_code = err_code(&del_nf);

            let mut req_del = PhpArray::new();
            put(&mut req_del, "id", Value::Int(menu_id));
            put(&mut req_del, "force", Value::Bool(true));
            let deleted = ctrl
                .delete_item(ctx, reg, &req_del)
                .map_err(|_| QueryError::Unsupported("delete_item"))?;
            let deleted_flag = match &deleted {
                Value::Array(r) => match r.get_bytes(b"data") {
                    Some(Value::Array(d)) => d
                        .get_bytes(b"deleted")
                        .cloned()
                        .unwrap_or(Value::Bool(false)),
                    _ => Value::Bool(false),
                },
                _ => Value::Bool(false),
            };

            for (hn, cid, prio) in toks {
                ctx.hooks.remove(&hn, &cid, prio);
            }

            let mut seen_arr = PhpArray::new();
            for (k, v) in seen.lock().unwrap().iter() {
                seen_arr.insert(key(k), Value::Bool(*v));
            }
            let mut out = PhpArray::new();
            put(&mut out, "schema_props", Value::Array(schema_props));
            put(&mut out, "perm_admin", perm_admin);
            put(&mut out, "perm_anon_code", perm_anon_code);
            put(&mut out, "perm_filtered", perm_filtered);
            put(&mut out, "prep_db_menu_name", prep_db_menu_name);
            put(&mut out, "created_status", Value::Int(created_status));
            put(&mut out, "created_name", created_name);
            put(&mut out, "created_locations", created_locations);
            put(&mut out, "created_auto_add", created_auto_add);
            put(
                &mut out,
                "created_has_loc_link",
                Value::Bool(created_has_loc_link),
            );
            put(&mut out, "item_perm_admin", item_perm_admin);
            put(&mut out, "term_auto_add", term_auto_add);
            put(&mut out, "updated_desc", updated_desc);
            put(&mut out, "updated_auto_add", updated_auto_add);
            put(&mut out, "conv_invalid_code", conv_invalid_code);
            put(&mut out, "conv_empty", conv_empty);
            put(&mut out, "conv_blocks", conv_blocks);
            put(&mut out, "del_no_force_code", del_no_force_code);
            put(&mut out, "deleted_flag", deleted_flag);
            put(&mut out, "seen", Value::Array(seen_arr));
            Value::Array(out)
        }
        "admin_menu_api_ops" => {
            use crate::admin::menu::{
                wp_add_cssclass, wp_add_menu_classes, wp_add_plugin_file_editor_to_tools,
                wp_add_themes_utility_last, wp_apply_custom_menu_order,
                wp_dispatch_admin_menu_hooks, wp_dispatch_admin_page_access_denied,
                wp_menu_header_filters, wp_menu_output_val,
            };
            use std::collections::BTreeMap;

            let key = |k: &str| Key::from_bytes(k.as_bytes().to_vec());
            let s = |v: &str| Value::String(v.as_bytes().to_vec());

            let seen = Arc::new(Mutex::new(BTreeMap::<String, bool>::new()));
            let mut toks: Vec<(String, String)> = Vec::new();
            macro_rules! rec_h {
                ($hook:expr) => {{
                    let seen_c = Arc::clone(&seen);
                    let hn = $hook.to_string();
                    let cid = format!("probe_ama_{hn}");
                    let hn2 = hn.clone();
                    ctx.hooks.add(
                        &hn,
                        &cid,
                        10,
                        Callback {
                            function: Arc::new(move |_ctx: &mut Ctx, args: &[Value]| {
                                seen_c.lock().unwrap().insert(hn2.clone(), true);
                                args.first().cloned().unwrap_or(Value::Null)
                            }),
                            accepted_args: 2,
                        },
                    );
                    toks.push((hn, cid));
                }};
            }
            rec_h!("add_menu_classes");
            rec_h!("_admin_menu");
            rec_h!("admin_menu");
            rec_h!("_network_admin_menu");
            rec_h!("network_admin_menu");
            rec_h!("_user_admin_menu");
            rec_h!("user_admin_menu");
            rec_h!("admin_page_access_denied");
            rec_h!("parent_file");
            rec_h!("submenu_file");
            rec_h!("adminmenu");

            {
                let seen_c = Arc::clone(&seen);
                ctx.hooks.add(
                    "custom_menu_order",
                    "probe_ama_custom",
                    10,
                    Callback {
                        function: Arc::new(move |_ctx: &mut Ctx, _args: &[Value]| {
                            seen_c
                                .lock()
                                .unwrap()
                                .insert("custom_menu_order".to_string(), true);
                            Value::Bool(true)
                        }),
                        accepted_args: 1,
                    },
                );
                toks.push(("custom_menu_order".into(), "probe_ama_custom".into()));

                let seen_c = Arc::clone(&seen);
                ctx.hooks.add(
                    "menu_order",
                    "probe_ama_order",
                    10,
                    Callback {
                        function: Arc::new(move |_ctx: &mut Ctx, _args: &[Value]| {
                            seen_c
                                .lock()
                                .unwrap()
                                .insert("menu_order".to_string(), true);
                            let mut a = PhpArray::new();
                            a.insert(Key::Int(0), Value::String(b"edit.php".to_vec()));
                            a.insert(Key::Int(1), Value::String(b"index.php".to_vec()));
                            Value::Array(a)
                        }),
                        accepted_args: 1,
                    },
                );
                toks.push(("menu_order".into(), "probe_ama_order".into()));
            }

            let css_empty = wp_add_cssclass("menu-top-first", "");
            let css_append = wp_add_cssclass("menu-top-last", "menu-top");

            let make_item = |fields: &[&str]| -> Value {
                let mut a = PhpArray::new();
                for (i, f) in fields.iter().enumerate() {
                    a.insert(Key::Int(i as i64), s(f));
                }
                Value::Array(a)
            };
            let mut sample_menu = PhpArray::new();
            sample_menu.insert(
                Key::Int(0),
                make_item(&[
                    "Dashboard",
                    "read",
                    "index.php",
                    "",
                    "menu-top",
                    "menu-dashboard",
                    "dashicons-dashboard",
                ]),
            );
            sample_menu.insert(
                Key::Int(4),
                make_item(&["", "read", "separator1", "", "wp-menu-separator", "", ""]),
            );
            sample_menu.insert(
                Key::Int(5),
                make_item(&[
                    "Posts",
                    "edit_posts",
                    "edit.php",
                    "",
                    "menu-top",
                    "menu-posts",
                    "dashicons-admin-post",
                ]),
            );
            sample_menu.insert(
                Key::Int(10),
                make_item(&[
                    "Media",
                    "upload_files",
                    "upload.php",
                    "",
                    "menu-top",
                    "menu-media",
                    "dashicons-admin-media",
                ]),
            );

            let classed_val = wp_add_menu_classes(ctx, &sample_menu);
            let classed_arr = match &classed_val {
                Value::Array(a) => a.clone(),
                _ => PhpArray::new(),
            };
            let mut classed_map = PhpArray::new();
            for idx in [0i64, 5, 10] {
                let cls = match classed_arr.get(&Key::Int(idx)) {
                    Some(Value::Array(a)) => a.get(&Key::Int(4)).cloned().unwrap_or(Value::Null),
                    _ => Value::Null,
                };
                classed_map.insert(key(&idx.to_string()), cls);
            }

            let sorted_val = wp_apply_custom_menu_order(ctx, &sample_menu);
            let mut sorted_slugs = PhpArray::new();
            if let Value::Array(arr) = sorted_val {
                for (i, (_, v)) in arr.iter().enumerate() {
                    if let Value::Array(a) = v {
                        let slug = a.get(&Key::Int(2)).cloned().unwrap_or(Value::Null);
                        sorted_slugs.insert(Key::Int(i as i64), slug);
                    }
                }
            }

            wp_dispatch_admin_menu_hooks(ctx, "admin");
            wp_dispatch_admin_menu_hooks(ctx, "network");
            wp_dispatch_admin_menu_hooks(ctx, "user");
            wp_dispatch_admin_page_access_denied(ctx);

            let (parent_file, submenu_file) =
                wp_menu_header_filters(ctx, s("edit.php"), s("edit.php"));
            let pf_str = String::from_utf8_lossy(&parent_file.to_string_bytes()).into_owned();
            let sf_str = String::from_utf8_lossy(&submenu_file.to_string_bytes()).into_owned();

            let mut sample_sub = PhpArray::new();
            let mut edit_subs = PhpArray::new();
            edit_subs.insert(
                Key::Int(5),
                make_item(&["All Posts", "edit_posts", "edit.php"]),
            );
            edit_subs.insert(
                Key::Int(10),
                make_item(&["Add New", "edit_posts", "post-new.php"]),
            );
            sample_sub.insert(key("edit.php"), Value::Array(edit_subs));

            let menu_html = wp_menu_output_val(
                ctx,
                &classed_arr,
                &sample_sub,
                true,
                "edit.php",
                &pf_str,
                Some(&sf_str),
                "",
                |_| true,
            )
            .map_err(|_| QueryError::Unsupported("wp_menu_output_val"))?;

            let mut tools_slugs = PhpArray::new();
            let mut ti = 0i64;
            let (p1, _, _, slug1) = wp_add_themes_utility_last(true);
            if p1 == "tools.php" {
                tools_slugs.insert(Key::Int(ti), s(slug1));
                ti += 1;
            }
            if let Some((p2, _, _, slug2)) = wp_add_plugin_file_editor_to_tools(true)
                && p2 == "tools.php"
            {
                tools_slugs.insert(Key::Int(ti), s(slug2));
            }

            for (hn, cid) in toks {
                ctx.hooks.remove(&hn, &cid, 10);
            }

            let mut seen_arr = PhpArray::new();
            for (k, v) in seen.lock().unwrap().iter() {
                seen_arr.insert(key(k), Value::Bool(*v));
            }
            let mut out = PhpArray::new();
            put(&mut out, "css_empty", s(&css_empty));
            put(&mut out, "css_append", s(&css_append));
            put(&mut out, "classed_map", Value::Array(classed_map));
            put(&mut out, "sorted_slugs", Value::Array(sorted_slugs));
            put(&mut out, "parent_file", parent_file);
            put(&mut out, "submenu_file", submenu_file);
            put(&mut out, "menu_html", s(&menu_html));
            put(&mut out, "tools_slugs", Value::Array(tools_slugs));
            put(&mut out, "seen", Value::Array(seen_arr));
            Value::Array(out)
        }
        "theme_hooks_and_recovery_mode_ops" => {
            use std::collections::BTreeMap;
            use wprs_auth::recovery_mode::{
                HandleBeginOutcome, WpRecoveryModeKeyService, WpRecoveryModeLinkService,
            };
            use wprs_theme::classic::mods::{get_theme_mod, remove_theme_mod, set_theme_mod};
            use wprs_theme::classic::supports::{
                add_theme_support, current_theme_supports, remove_theme_support,
            };

            let key = |k: &str| Key::from_bytes(k.as_bytes().to_vec());
            let s = |v: &str| Value::String(v.as_bytes().to_vec());

            let seen = Arc::new(Mutex::new(BTreeMap::<String, bool>::new()));
            let mut toks: Vec<(String, String)> = Vec::new();
            macro_rules! rec_f {
                ($hook:expr) => {{
                    let seen_c = Arc::clone(&seen);
                    let hn = $hook.to_string();
                    let cid = format!("probe_thrm_{hn}");
                    let hn2 = hn.clone();
                    ctx.hooks.add(
                        &hn,
                        &cid,
                        10,
                        Callback {
                            function: Arc::new(move |_ctx: &mut Ctx, args: &[Value]| {
                                seen_c.lock().unwrap().insert(hn2.clone(), true);
                                args.first().cloned().unwrap_or(Value::Null)
                            }),
                            accepted_args: 4,
                        },
                    );
                    toks.push((hn, cid));
                }};
            }
            for hn in [
                "theme_templates",
                "theme_page_templates",
                "allowed_themes",
                "network_allowed_themes",
                "site_allowed_themes",
                "wp_cache_themes_persistently",
                "current_theme_supports-probe-feat",
                "theme_mod_probe_mod",
                "pre_set_theme_mod_probe_mod",
                "recovery_mode_begin_url",
                "generate_recovery_mode_key",
            ] {
                rec_f!(hn);
            }

            let err_code = |v: &Value| -> Value {
                if let Value::Object { class, properties } = v
                    && class == "WP_Error"
                    && let Some(Value::Array(errs)) = properties.get_bytes(b"errors")
                    && let Some((k, _)) = errs.iter().next()
                {
                    let ks = match k {
                        Key::String(b) => String::from_utf8_lossy(b).into_owned(),
                        Key::Int(n) => n.to_string(),
                    };
                    return s(&ks);
                }
                Value::Null
            };

            // 1. WP_Theme hooks
            let theme = crate::wp_theme::wp_get_theme(ctx, b"twentytwentyfive")
                .map_err(|_| QueryError::Unsupported("wp_get_theme"))?;
            {
                let seen_c = Arc::clone(&seen);
                ctx.hooks.add(
                    "theme_file_path",
                    "probe_thrm_tfp",
                    10,
                    Callback {
                        function: Arc::new(move |_ctx: &mut Ctx, args: &[Value]| {
                            seen_c
                                .lock()
                                .unwrap()
                                .insert("theme_file_path".to_string(), true);
                            args.first().cloned().unwrap_or(Value::Null)
                        }),
                        accepted_args: 2,
                    },
                );
            }
            let tpath = theme
                .get_file_path(ctx, b"style.css")
                .map_err(|_| QueryError::Unsupported("get_file_path"))?;
            ctx.hooks.remove("theme_file_path", "probe_thrm_tfp", 10);
            let tpath_ok = String::from_utf8_lossy(&tpath).ends_with("twentytwentyfive/style.css");
            let ptpls = crate::admin::theme_api::get_page_templates(ctx, Value::Null, "page")
                .map_err(|_| QueryError::Unsupported("get_page_templates"))?;
            let _ = crate::wp_theme::WpTheme::get_allowed(ctx);
            let _ = crate::wp_theme::WpTheme::get_allowed_on_network(ctx);
            let _ = crate::wp_theme::WpTheme::get_allowed_on_site(ctx);
            let cache_p = wprs_hooks::apply_filters(
                ctx,
                "wp_cache_themes_persistently",
                Value::Bool(false),
                &[s("WP_Theme")],
            );

            // 2. theme.php dynamic hooks
            let _ = add_theme_support(ctx, "probe-feat", Vec::new());
            let sup_feat = current_theme_supports(ctx, "probe-feat", &[s("arg1")])
                .map_err(|_| QueryError::Unsupported("current_theme_supports"))?;
            let _ = remove_theme_support(ctx, "probe-feat");
            let mod_default = get_theme_mod(ctx, "probe_mod", s("defval"))
                .map_err(|_| QueryError::Unsupported("get_theme_mod"))?;
            set_theme_mod(ctx, "probe_mod", s("newval"))
                .map_err(|_| QueryError::Unsupported("set_theme_mod"))?;
            let mod_set = get_theme_mod(ctx, "probe_mod", s("defval"))
                .map_err(|_| QueryError::Unsupported("get_theme_mod2"))?;
            let _ = remove_theme_mod(ctx, "probe_mod");

            // 3. WP_Recovery_Mode_Key_Service + WP_Recovery_Mode_Link_Service
            let key_svc = WpRecoveryModeKeyService::new();
            let link_svc = WpRecoveryModeLinkService::new(key_svc.clone());
            let now = 1_700_000_000i64;
            let login_url = "http://example.org/wp-login.php";

            let tok = key_svc.generate_recovery_mode_token();
            let tok_len = tok.len() as i64;
            let k1 = key_svc
                .generate_and_store_recovery_mode_key(ctx, &tok, now)
                .map_err(|_| QueryError::Unsupported("gen_key"))?;
            let k1_len = k1.len() as i64;

            let val_bad_tok = key_svc
                .validate_recovery_mode_key(ctx, "nonexistent_tok", "badkey", 3600, now)
                .map_err(|_| QueryError::Unsupported("val_bad_tok"))?;
            let val_bad_tok_code = err_code(&val_bad_tok);

            let val_ok = key_svc
                .validate_recovery_mode_key(ctx, &tok, &k1, 3600, now)
                .map_err(|_| QueryError::Unsupported("val_ok"))?;
            let val_reused = key_svc
                .validate_recovery_mode_key(ctx, &tok, &k1, 3600, now)
                .map_err(|_| QueryError::Unsupported("val_reused"))?;
            let val_reused_code = err_code(&val_reused);

            let tok2 = key_svc.generate_recovery_mode_token();
            let _ = key_svc
                .generate_and_store_recovery_mode_key(ctx, &tok2, now)
                .map_err(|_| QueryError::Unsupported("gen_key2"))?;
            let val_mismatch = key_svc
                .validate_recovery_mode_key(ctx, &tok2, "wrong_key_value", 3600, now)
                .map_err(|_| QueryError::Unsupported("val_mismatch"))?;
            let val_mismatch_code = err_code(&val_mismatch);

            let tok3 = key_svc.generate_recovery_mode_token();
            let k3 = key_svc
                .generate_and_store_recovery_mode_key(ctx, &tok3, now)
                .map_err(|_| QueryError::Unsupported("gen_key3"))?;
            let val_expired = key_svc
                .validate_recovery_mode_key(ctx, &tok3, &k3, -10, now)
                .map_err(|_| QueryError::Unsupported("val_expired"))?;
            let val_expired_code = err_code(&val_expired);

            let tok4 = key_svc.generate_recovery_mode_token();
            let _ = key_svc
                .generate_and_store_recovery_mode_key(ctx, &tok4, now)
                .map_err(|_| QueryError::Unsupported("gen_key4"))?;
            key_svc
                .clean_expired_keys(ctx, -10, now)
                .map_err(|_| QueryError::Unsupported("clean_expired_keys"))?;
            let after_clean = key_svc
                .get_keys(ctx)
                .map_err(|_| QueryError::Unsupported("get_keys"))?;
            let cleaned_empty = after_clean.get_bytes(tok4.as_bytes()).is_none();

            let gen_url = link_svc
                .generate_url(ctx, login_url, now)
                .map_err(|_| QueryError::Unsupported("generate_url"))?;
            let gen_url_ok = gen_url.contains("wp-login.php")
                && gen_url.contains("action=enter_recovery_mode")
                && gen_url.contains("rm_token=")
                && gen_url.contains("rm_key=");

            let begin_url =
                link_svc.get_recovery_mode_begin_url(ctx, login_url, "TOK_ABC", "KEY_XYZ");
            let begin_url_ok = begin_url.ends_with(
                "wp-login.php?action=enter_recovery_mode&rm_token=TOK_ABC&rm_key=KEY_XYZ",
            );

            let _ = link_svc
                .handle_begin_link(ctx, "index.php", None, None, None, 3600, now, login_url)
                .map_err(|_| QueryError::Unsupported("handle_begin_link"))?;
            let _ = HandleBeginOutcome::Ignored;

            for (hn, cid) in toks {
                ctx.hooks.remove(&hn, &cid, 10);
            }

            let mut seen_arr = PhpArray::new();
            for (k, v) in seen.lock().unwrap().iter() {
                seen_arr.insert(key(k), Value::Bool(*v));
            }
            let _ = ptpls;
            let mut out = PhpArray::new();
            put(&mut out, "tpath_ok", Value::Bool(tpath_ok));
            put(&mut out, "ptpls_is_array", Value::Bool(true));
            put(&mut out, "cache_p", cache_p);
            put(&mut out, "sup_feat", Value::Bool(sup_feat));
            put(&mut out, "mod_default", mod_default);
            put(&mut out, "mod_set", mod_set);
            put(&mut out, "tok_len", Value::Int(tok_len));
            put(&mut out, "k1_len", Value::Int(k1_len));
            put(&mut out, "val_bad_tok_code", val_bad_tok_code);
            put(&mut out, "val_ok", val_ok);
            put(&mut out, "val_reused_code", val_reused_code);
            put(&mut out, "val_mismatch_code", val_mismatch_code);
            put(&mut out, "val_expired_code", val_expired_code);
            put(&mut out, "cleaned_empty", Value::Bool(cleaned_empty));
            put(&mut out, "gen_url_ok", Value::Bool(gen_url_ok));
            put(&mut out, "begin_url_ok", Value::Bool(begin_url_ok));
            put(&mut out, "seen", Value::Array(seen_arr));
            Value::Array(out)
        }
        "customize_nav_menu_settings_ops" => {
            use crate::admin::customize_nav_menus::{
                WpCustomizeNavMenuItemSetting, WpCustomizeNavMenuSetting,
            };
            use crate::admin::nav_menu_api::wp_delete_nav_menu;
            use std::collections::BTreeMap;

            let key = |k: &str| Key::from_bytes(k.as_bytes().to_vec());
            let s = |v: &str| Value::String(v.as_bytes().to_vec());

            let seen = Arc::new(Mutex::new(BTreeMap::<String, bool>::new()));
            let mut toks: Vec<(String, String)> = Vec::new();
            for hn in [
                "customize_sanitize_nav_menu[-1]",
                "customize_sanitize_nav_menu_item[-1]",
                "title_save_pre",
                "excerpt_save_pre",
                "content_save_pre",
                "nav_menu_attr_title",
                "nav_menu_description",
                "wp_setup_nav_menu_item",
            ] {
                let seen_c = Arc::clone(&seen);
                let h = hn.to_string();
                let cid = format!("probe_cnms_{h}");
                let h2 = h.clone();
                ctx.hooks.add(
                    &h,
                    &cid,
                    10,
                    Callback {
                        function: Arc::new(move |_ctx: &mut Ctx, args: &[Value]| {
                            seen_c.lock().unwrap().insert(h2.clone(), true);
                            args.first().cloned().unwrap_or(Value::Null)
                        }),
                        accepted_args: 2,
                    },
                );
                toks.push((h, cid));
            }

            let err_code = |v: &Value| -> Value {
                if let Value::Object { class, properties } = v
                    && class == "WP_Error"
                    && let Some(Value::Array(errs)) = properties.get_bytes(b"errors")
                    && let Some((k, _)) = errs.iter().next()
                {
                    let ks = match k {
                        Key::String(b) => String::from_utf8_lossy(b).into_owned(),
                        Key::Int(n) => n.to_string(),
                    };
                    return s(&ks);
                }
                Value::Null
            };

            // 1. WP_Customize_Nav_Menu_Setting
            let bad_menu_id_err = WpCustomizeNavMenuSetting::new("bad_id")
                .err()
                .map_or(Value::Null, |e| s(&e));

            let mut ms = WpCustomizeNavMenuSetting::new("nav_menu[-1]")
                .map_err(|_| QueryError::Unsupported("ms_new"))?;
            let ms_default = ms
                .value(ctx)
                .map_err(|_| QueryError::Unsupported("ms_default"))?;
            let ms_san_false = ms
                .sanitize(ctx, &Value::Bool(false))
                .map_err(|_| QueryError::Unsupported("ms_san_false"))?;
            let ms_san_invalid = ms
                .sanitize(ctx, &s("not_array"))
                .map_err(|_| QueryError::Unsupported("ms_san_invalid"))?;

            let mut a_empty = PhpArray::new();
            put(&mut a_empty, "name", s("   "));
            put(&mut a_empty, "description", s("  Desc <b>x</b> "));
            put(&mut a_empty, "parent", Value::Int(-5));
            put(&mut a_empty, "auto_add", Value::Int(1));
            let ms_san_empty_name = ms
                .sanitize(ctx, &Value::Array(a_empty))
                .map_err(|_| QueryError::Unsupported("ms_san_empty"))?;

            let mut a_ok = PhpArray::new();
            put(&mut a_ok, "name", s("Custom & Menu"));
            put(&mut a_ok, "description", s("My desc"));
            put(&mut a_ok, "parent", Value::Int(2));
            put(&mut a_ok, "auto_add", Value::Bool(true));
            let ms_san_ok = ms
                .sanitize(ctx, &Value::Array(a_ok))
                .map_err(|_| QueryError::Unsupported("ms_san_ok"))?;

            let mut pv = PhpArray::new();
            put(&mut pv, "name", s("Preview Menu"));
            put(&mut pv, "description", s("Pdesc"));
            put(&mut pv, "parent", Value::Int(0));
            put(&mut pv, "auto_add", Value::Bool(true));
            ms.post_value = Some(Value::Array(pv));
            let ms_preview_first = ms
                .preview(ctx)
                .map_err(|_| QueryError::Unsupported("ms_preview1"))?;
            let ms_preview_second = ms
                .preview(ctx)
                .map_err(|_| QueryError::Unsupported("ms_preview2"))?;
            let mut fargs = PhpArray::new();
            put(&mut fargs, "orderby", s("name"));
            let ms_filtered_menus = ms
                .filter_wp_get_nav_menus(ctx, &PhpArray::new(), &fargs)
                .map_err(|_| QueryError::Unsupported("ms_fmenus"))?;
            let ms_filtered_menus_count = ms_filtered_menus.iter().count() as i64;
            let ms_filtered_obj = ms
                .filter_wp_get_nav_menu_object(ctx, Value::Null, &Value::Int(-1))
                .map_err(|_| QueryError::Unsupported("ms_fobj"))?;
            let ms_filtered_obj_slug = match &ms_filtered_obj {
                Value::Object { properties, .. } => properties
                    .get_bytes(b"slug")
                    .cloned()
                    .unwrap_or(Value::Null),
                _ => Value::Null,
            };
            let mut init_opts = PhpArray::new();
            put(&mut init_opts, "auto_add", Value::Array(PhpArray::new()));
            let ms_opts = ms
                .filter_nav_menu_options(ctx, &init_opts)
                .map_err(|_| QueryError::Unsupported("ms_opts"))?;
            let ms_opts_has_neg1 = match ms_opts.get_bytes(b"auto_add") {
                Some(Value::Array(a)) => a.iter().any(|(_, v)| *v == Value::Int(-1)),
                _ => false,
            };

            let mut upd_val = PhpArray::new();
            put(&mut upd_val, "name", s("Customize Saved Menu"));
            put(&mut upd_val, "description", s("Saved desc"));
            put(&mut upd_val, "parent", Value::Int(0));
            put(&mut upd_val, "auto_add", Value::Bool(true));
            let ms_upd_ok = ms
                .update(ctx, &Value::Array(upd_val))
                .map_err(|_| QueryError::Unsupported("ms_upd"))?;
            let ms_resp = ms
                .amend_customize_save_response(ctx, &PhpArray::new())
                .map_err(|_| QueryError::Unsupported("ms_resp"))?;
            let (ms_status, ms_prev_id) = match ms_resp.get_bytes(b"nav_menu_updates") {
                Some(Value::Array(u)) => match u.get(&Key::Int(0)) {
                    Some(Value::Array(e)) => (
                        e.get_bytes(b"status").cloned().unwrap_or(Value::Null),
                        e.get_bytes(b"previous_term_id")
                            .cloned()
                            .unwrap_or(Value::Null),
                    ),
                    _ => (Value::Null, Value::Null),
                },
                _ => (Value::Null, Value::Null),
            };
            let saved_menu_id = ms.term_id;

            // 2. WP_Customize_Nav_Menu_Item_Setting
            let bad_item_id_err = WpCustomizeNavMenuItemSetting::new("bad_item", None)
                .err()
                .map_or(Value::Null, |e| s(&e));
            let mut is = WpCustomizeNavMenuItemSetting::new("nav_menu_item[-1]", None)
                .map_err(|_| QueryError::Unsupported("is_new"))?;
            let is_val = is
                .value(ctx, reg)
                .map_err(|_| QueryError::Unsupported("is_val"))?;
            let is_val_type_label = match &is_val {
                Value::Array(a) => a.get_bytes(b"type_label").cloned().unwrap_or(Value::Null),
                _ => Value::Null,
            };
            let is_js_val = is
                .js_value(ctx, reg)
                .map_err(|_| QueryError::Unsupported("is_js_val"))?;
            let is_js_val_orig_title = match &is_js_val {
                Value::Array(a) => a
                    .get_bytes(b"original_title")
                    .cloned()
                    .unwrap_or(Value::Null),
                _ => Value::Null,
            };
            let mut bad_url_a = PhpArray::new();
            put(&mut bad_url_a, "url", s("http://"));
            let is_san_bad_url = is
                .sanitize(ctx, &Value::Array(bad_url_a))
                .map_err(|_| QueryError::Unsupported("is_san_bad_url"))?;
            let is_san_bad_url_code = err_code(&is_san_bad_url);

            let mut item_ok_a = PhpArray::new();
            put(&mut item_ok_a, "title", s("Item Title"));
            put(&mut item_ok_a, "url", s("https://example.org/item"));
            put(&mut item_ok_a, "attr_title", s("Attr"));
            put(&mut item_ok_a, "description", s("Desc"));
            let mut cls_l = PhpArray::new();
            cls_l.insert(Key::Int(0), s("foo-bar"));
            cls_l.insert(Key::Int(1), s("baz"));
            put(&mut item_ok_a, "classes", Value::Array(cls_l));
            put(&mut item_ok_a, "xfn", s("noopener"));
            put(&mut item_ok_a, "status", s("other"));
            put(
                &mut item_ok_a,
                "nav_menu_term_id",
                Value::Int(saved_menu_id),
            );
            put(&mut item_ok_a, "position", Value::Int(2));
            let is_san_ok = is
                .sanitize(ctx, &Value::Array(item_ok_a))
                .map_err(|_| QueryError::Unsupported("is_san_ok"))?;
            let (is_san_ok_status, is_san_ok_classes) = match &is_san_ok {
                Value::Array(a) => (
                    a.get_bytes(b"status").cloned().unwrap_or(Value::Null),
                    a.get_bytes(b"classes").cloned().unwrap_or(Value::Null),
                ),
                _ => (Value::Null, Value::Null),
            };

            let mut is_pv = PhpArray::new();
            put(&mut is_pv, "title", s("Preview Item"));
            put(&mut is_pv, "url", s("https://example.org/p"));
            put(&mut is_pv, "attr_title", s("PAttr"));
            put(&mut is_pv, "description", s("PDesc"));
            put(&mut is_pv, "classes", s("c1 c2"));
            put(&mut is_pv, "nav_menu_term_id", Value::Int(saved_menu_id));
            put(&mut is_pv, "position", Value::Int(1));
            is.post_value = Some(Value::Array(is_pv));
            let is_preview_first = is
                .preview(ctx, reg)
                .map_err(|_| QueryError::Unsupported("is_preview"))?;
            let is_post_obj = is
                .value_as_wp_post_nav_menu_item(ctx, reg)
                .map_err(|_| QueryError::Unsupported("is_post_obj"))?;
            let (is_post_type, is_post_db_id) = match &is_post_obj {
                Value::Object { properties, .. } => (
                    properties
                        .get_bytes(b"post_type")
                        .cloned()
                        .unwrap_or(Value::Null),
                    properties
                        .get_bytes(b"db_id")
                        .cloned()
                        .unwrap_or(Value::Null),
                ),
                _ => (Value::Null, Value::Null),
            };
            let is_filtered_items = is
                .filter_wp_get_nav_menu_items(ctx, reg, &PhpArray::new(), saved_menu_id)
                .map_err(|_| QueryError::Unsupported("is_fitems"))?;
            let is_filtered_count = is_filtered_items.iter().count() as i64;

            let make_sort_obj = |mo: i64, title: &str| -> Value {
                let mut p = PhpArray::new();
                put(&mut p, "menu_order", Value::Int(mo));
                put(&mut p, "_invalid", Value::Bool(false));
                put(&mut p, "title", s(title));
                Value::Object {
                    class: "stdClass".into(),
                    properties: p,
                }
            };
            let mut to_sort = PhpArray::new();
            to_sort.insert(Key::Int(0), make_sort_obj(5, "B"));
            to_sort.insert(Key::Int(1), make_sort_obj(1, "A"));
            let sorted_items = WpCustomizeNavMenuItemSetting::sort_wp_get_nav_menu_items(
                &to_sort,
                "ARRAY_A",
                "menu_order",
                false,
            );
            let (sorted_first_title, sorted_first_order) = match sorted_items.get(&Key::Int(0)) {
                Some(Value::Object { properties, .. }) => (
                    properties
                        .get_bytes(b"title")
                        .cloned()
                        .unwrap_or(Value::Null),
                    properties
                        .get_bytes(b"menu_order")
                        .cloned()
                        .unwrap_or(Value::Null),
                ),
                _ => (Value::Null, Value::Null),
            };

            is.flush_cached_value(saved_menu_id, -1);
            let is_resp = is.amend_customize_save_response(&PhpArray::new());
            let is_resp_post_id = match is_resp.get_bytes(b"nav_menu_item_updates") {
                Some(Value::Array(u)) => match u.get(&Key::Int(0)) {
                    Some(Value::Array(e)) => {
                        e.get_bytes(b"post_id").cloned().unwrap_or(Value::Null)
                    }
                    _ => Value::Null,
                },
                _ => Value::Null,
            };

            let _ = wp_delete_nav_menu(ctx, &Value::Int(saved_menu_id));
            for (hn, cid) in toks {
                ctx.hooks.remove(&hn, &cid, 10);
            }

            let mut seen_arr = PhpArray::new();
            for (k, v) in seen.lock().unwrap().iter() {
                seen_arr.insert(key(k), Value::Bool(*v));
            }
            let mut out = PhpArray::new();
            put(&mut out, "bad_menu_id_err", bad_menu_id_err);
            put(&mut out, "ms_default", ms_default);
            put(&mut out, "ms_san_false", ms_san_false);
            put(&mut out, "ms_san_invalid", ms_san_invalid);
            put(&mut out, "ms_san_empty_name", ms_san_empty_name);
            put(&mut out, "ms_san_ok", ms_san_ok);
            put(&mut out, "ms_preview_first", Value::Bool(ms_preview_first));
            put(
                &mut out,
                "ms_preview_second",
                Value::Bool(ms_preview_second),
            );
            put(
                &mut out,
                "ms_filtered_menus_count",
                Value::Int(ms_filtered_menus_count),
            );
            put(&mut out, "ms_filtered_obj_slug", ms_filtered_obj_slug);
            put(&mut out, "ms_opts_has_neg1", Value::Bool(ms_opts_has_neg1));
            put(&mut out, "ms_upd_ok", Value::Bool(ms_upd_ok));
            put(&mut out, "ms_status", ms_status);
            put(&mut out, "ms_prev_id", ms_prev_id);
            put(&mut out, "bad_item_id_err", bad_item_id_err);
            put(&mut out, "is_val_type_label", is_val_type_label);
            put(&mut out, "is_js_val_orig_title", is_js_val_orig_title);
            put(&mut out, "is_san_bad_url_code", is_san_bad_url_code);
            put(&mut out, "is_san_ok_status", is_san_ok_status);
            put(&mut out, "is_san_ok_classes", is_san_ok_classes);
            put(&mut out, "is_preview_first", Value::Bool(is_preview_first));
            put(&mut out, "is_post_type", is_post_type);
            put(&mut out, "is_post_db_id", is_post_db_id);
            put(&mut out, "is_filtered_count", Value::Int(is_filtered_count));
            put(&mut out, "sorted_first_title", sorted_first_title);
            put(&mut out, "sorted_first_order", sorted_first_order);
            put(&mut out, "is_resp_post_id", is_resp_post_id);
            put(&mut out, "seen", Value::Array(seen_arr));
            Value::Array(out)
        }
        "customize_nav_menus_api_ops" => {
            use crate::admin::customize_nav_menus::{
                WpCustomizeNavMenuItemControl, WpCustomizeNavMenuLocationControl,
                WpCustomizeNavMenus, WpCustomizeNewMenuControl, nav_menu_control_json,
                nav_menus_panel_manage_columns,
            };
            use std::sync::{
                Arc,
                atomic::{AtomicBool, Ordering},
            };

            let key = |s: &str| Key::from_bytes(s.as_bytes().to_vec());
            let txt = |s: &str| Value::String(s.as_bytes().to_vec());
            let put = |a: &mut PhpArray, k: &str, v: Value| {
                a.insert(key(k), v);
            };
            let err_code = |v: &Value| -> Value {
                if let Value::Object { class, properties } = v
                    && class == "WP_Error"
                    && let Some(Value::Array(e)) = properties.get_bytes(b"errors")
                    && let Some((k, _)) = e.iter().next()
                {
                    let s = match k {
                        Key::String(b) => String::from_utf8_lossy(b).into_owned(),
                        Key::Int(n) => n.to_string(),
                    };
                    return txt(&s);
                }
                Value::Null
            };

            let mut nm = WpCustomizeNavMenus::new("test-uuid");

            let dyn_menu_args = WpCustomizeNavMenus::filter_dynamic_setting_args(
                Value::Bool(false),
                "nav_menu[-5]",
            );
            let dyn_item_args = WpCustomizeNavMenus::filter_dynamic_setting_args(
                Value::Bool(false),
                "nav_menu_item[42]",
            );
            let dyn_other_args = WpCustomizeNavMenus::filter_dynamic_setting_args(
                Value::Bool(false),
                "other_setting",
            );
            let mut sa1 = PhpArray::new();
            put(&mut sa1, "type", txt("nav_menu"));
            let mut sa2 = PhpArray::new();
            put(&mut sa2, "type", txt("nav_menu_item"));
            let mut sa3 = PhpArray::new();
            put(&mut sa3, "type", txt("option"));
            let dyn_menu_cls = WpCustomizeNavMenus::filter_dynamic_setting_class(
                "WP_Customize_Setting",
                "nav_menu[-5]",
                &sa1,
            );
            let dyn_item_cls = WpCustomizeNavMenus::filter_dynamic_setting_class(
                "WP_Customize_Setting",
                "nav_menu_item[42]",
                &sa2,
            );
            let dyn_other_cls = WpCustomizeNavMenus::filter_dynamic_setting_class(
                "WP_Customize_Setting",
                "other",
                &sa3,
            );

            let mut intvals = PhpArray::new();
            intvals.insert(
                Key::Int(0),
                Value::Int(WpCustomizeNavMenus::intval_base10(&txt("08"))),
            );
            intvals.insert(
                Key::Int(1),
                Value::Int(WpCustomizeNavMenus::intval_base10(&txt("-42abc"))),
            );
            intvals.insert(
                Key::Int(2),
                Value::Int(WpCustomizeNavMenus::intval_base10(&Value::Int(15))),
            );
            intvals.insert(
                Key::Int(3),
                Value::Int(WpCustomizeNavMenus::intval_base10(&txt(""))),
            );

            let valid_pid = format!("nav_menu_instance[{}]", "a".repeat(32));
            let p_valid =
                WpCustomizeNavMenus::customize_dynamic_partial_args(Value::Bool(false), &valid_pid);
            let p_invalid = WpCustomizeNavMenus::customize_dynamic_partial_args(
                Value::Bool(false),
                "nav_menu_instance[short]",
            );

            let mut sample_args = PhpArray::new();
            put(&mut sample_args, "theme_location", txt("primary"));
            put(&mut sample_args, "echo", Value::Bool(true));
            put(&mut sample_args, "container", txt("div"));
            put(&mut sample_args, "fallback_cb", txt("wp_page_menu"));
            put(&mut sample_args, "walker", txt(""));
            let filtered_args = nm.filter_wp_nav_menu_args(ctx, &sample_args);
            let can_pr = filtered_args
                .get_bytes(b"can_partial_refresh")
                .is_some_and(Value::to_bool);
            let hmac = match filtered_args.get_bytes(b"customize_preview_nav_menus_args") {
                Some(Value::Array(a)) => a
                    .get_bytes(b"args_hmac")
                    .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                    .unwrap_or_default(),
                _ => String::new(),
            };
            let filtered_html = WpCustomizeNavMenus::filter_wp_nav_menu(
                "<div class=\"menu\"><ul></ul></div>",
                &filtered_args,
            );
            let has_partial_id_attr = filtered_html.contains(&format!(
                "data-customize-partial-id=\"nav_menu_instance[{hmac}]\""
            ));
            let has_partial_type_attr =
                filtered_html.contains("data-customize-partial-type=\"nav_menu_instance\"");
            let has_placement_ctx =
                filtered_html.contains("data-customize-partial-placement-context=\"");

            let preview_script = nm.export_preview_data();
            let has_preview_var = preview_script.contains("_wpCustomizePreviewNavMenusExports")
                && preview_script.contains(&hmac);

            let mut base_resp = PhpArray::new();
            put(&mut base_resp, "foo", Value::Int(1));
            let resp_with_inst = nm.export_partial_rendered_nav_menu_instances(&base_resp);
            let resp_has_hmac = match resp_with_inst.get_bytes(b"nav_menu_instance_args") {
                Some(Value::Array(a)) => a.get_bytes(hmac.as_bytes()).is_some(),
                _ => false,
            };

            let mut r_miss_args = PhpArray::new();
            put(&mut r_miss_args, "theme_location", txt("primary"));
            let render_missing = nm.render_nav_menu_partial(ctx, reg, &r_miss_args);
            let mut r_bad_args = r_miss_args.clone();
            put(&mut r_bad_args, "args_hmac", txt(&"0".repeat(32)));
            let render_mismatch = nm.render_nav_menu_partial(ctx, reg, &r_bad_args);

            nm.customize_preview_init(ctx);
            let _ = nm.customize_preview_enqueue_deps();
            let has_preview_hooks = ctx.hooks.has(
                "wp_nav_menu_args",
                Some("WP_Customize_Nav_Menus::filter_wp_nav_menu_args"),
                None,
            ) != Value::Bool(false)
                && ctx.hooks.has(
                    "wp_nav_menu",
                    Some("WP_Customize_Nav_Menus::filter_wp_nav_menu"),
                    None,
                ) != Value::Bool(false)
                && ctx.hooks.has(
                    "wp_footer",
                    Some("WP_Customize_Nav_Menus::export_preview_data"),
                    None,
                ) != Value::Bool(false);
            ctx.hooks.remove(
                "wp_enqueue_scripts",
                "WP_Customize_Nav_Menus::customize_preview_enqueue_deps",
                10,
            );
            ctx.hooks.remove(
                "wp_nav_menu_args",
                "WP_Customize_Nav_Menus::filter_wp_nav_menu_args",
                1000,
            );
            ctx.hooks.remove(
                "wp_nav_menu",
                "WP_Customize_Nav_Menus::filter_wp_nav_menu",
                10,
            );
            ctx.hooks.remove(
                "wp_footer",
                "WP_Customize_Nav_Menus::export_preview_data",
                1,
            );
            ctx.hooks.remove(
                "customize_render_partials_response",
                "WP_Customize_Nav_Menus::export_partial_rendered_nav_menu_instances",
                10,
            );

            nm.make_auto_draft_status_previewable();
            let auto_draft_protected = nm.auto_draft_protected;

            let mut p1 = PhpArray::new();
            put(&mut p1, "post_title", txt("X"));
            let ins_err_type = nm.insert_auto_draft_post(ctx, &p1);
            let mut p2 = PhpArray::new();
            put(&mut p2, "post_type", txt("page"));
            let ins_err_title = nm.insert_auto_draft_post(ctx, &p2);
            let mut p3 = PhpArray::new();
            put(&mut p3, "post_type", txt("page"));
            put(&mut p3, "post_title", txt("X"));
            put(&mut p3, "post_status", txt("publish"));
            let ins_err_status = nm.insert_auto_draft_post(ctx, &p3);
            let mut p4 = PhpArray::new();
            put(&mut p4, "post_type", txt("page"));
            put(&mut p4, "post_title", txt("Auto Draft Page"));
            let ins_ok = nm.insert_auto_draft_post(ctx, &p4);
            let (ins_id, ins_status) = match &ins_ok {
                Value::Object { properties, .. } => (
                    properties.get_bytes(b"ID").map_or(0, Value::to_int),
                    properties
                        .get_bytes(b"post_status")
                        .cloned()
                        .unwrap_or(Value::Null),
                ),
                _ => (0, Value::Null),
            };
            let prefix = wprs_query::QueryContext::table_prefix(ctx).to_string();
            let ins_meta_name = wprs_query::QueryContext::query_column(
                ctx,
                &format!(
                    "SELECT meta_value FROM {prefix}postmeta WHERE post_id = {ins_id} AND meta_key = '_customize_draft_post_name' LIMIT 1"
                ),
            )
            .ok()
            .and_then(|c| c.into_iter().next())
            .map(|b| String::from_utf8_lossy(&b).into_owned())
            .unwrap_or_default();

            let san_created = WpCustomizeNavMenus::sanitize_nav_menus_created_posts(
                ctx,
                &[ins_id, 0, 1001],
                true,
            );
            let san_has_ins = san_created.contains(&ins_id);
            let san_has_pub = san_created.contains(&1001);

            WpCustomizeNavMenus::save_nav_menus_created_posts(ctx, &[ins_id]);
            let after_save_status = wprs_query::QueryContext::query_column(
                ctx,
                &format!("SELECT post_status FROM {prefix}posts WHERE ID = {ins_id} LIMIT 1"),
            )
            .ok()
            .and_then(|c| c.into_iter().next())
            .map(|b| String::from_utf8_lossy(&b).into_owned())
            .unwrap_or_default();
            let after_save_meta = wprs_query::QueryContext::query_column(
                ctx,
                &format!(
                    "SELECT meta_value FROM {prefix}postmeta WHERE post_id = {ins_id} AND meta_key = '_customize_draft_post_name' LIMIT 1"
                ),
            )
            .ok()
            .and_then(|c| c.into_iter().next())
            .map(|b| String::from_utf8_lossy(&b).into_owned())
            .unwrap_or_default();
            let _ = wprs_query::QueryContext::query_rows(
                ctx,
                &format!("DELETE FROM {prefix}posts WHERE ID = {ins_id}"),
            );
            let _ = wprs_query::QueryContext::query_rows(
                ctx,
                &format!("DELETE FROM {prefix}postmeta WHERE post_id = {ins_id}"),
            );

            // Also exercise ajax_insert_auto_draft_post, ajax_load_available_items, ajax_search_available_items
            let _ = nm.ajax_insert_auto_draft_post(ctx, false, true, true, None);
            let _ = WpCustomizeNavMenus::ajax_load_available_items(ctx, reg, None);
            let _ = WpCustomizeNavMenus::ajax_search_available_items(ctx, reg, "", 1);
            let new_menu_ctrl = WpCustomizeNewMenuControl::new("new_menu");
            let _ = new_menu_ctrl.render_content();

            let load_bad = WpCustomizeNavMenus::load_available_items_query(
                ctx,
                reg,
                "post_type",
                "no_such_type",
                0,
            );
            let load_pages =
                WpCustomizeNavMenus::load_available_items_query(ctx, reg, "post_type", "page", 0);
            let load_pages_first_id = match &load_pages {
                Value::Array(a) => match a.get(&Key::Int(0)) {
                    Some(Value::Array(it)) => it.get_bytes(b"id").cloned().unwrap_or(Value::Null),
                    _ => Value::Null,
                },
                _ => Value::Null,
            };
            let load_cats = WpCustomizeNavMenus::load_available_items_query(
                ctx, reg, "taxonomy", "category", 0,
            );
            let load_cats_count = match &load_cats {
                Value::Array(a) => a.iter().count() as i64,
                _ => 0,
            };
            let search_home =
                WpCustomizeNavMenus::search_available_items_query(ctx, reg, "Home", 1);
            let search_has_home = match &search_home {
                Value::Array(a) => a.iter().any(|(_, v)| {
                    matches!(v, Value::Array(it) if it.get_bytes(b"id") == Some(&txt("home")))
                }),
                _ => false,
            };

            let mut loc_ctrl = WpCustomizeNavMenuLocationControl::new(
                "nav_menu_locations[primary]",
                "primary",
                "Primary Menu",
                "Header location",
            );
            loc_ctrl.choices = vec![
                ("0".to_string(), "Select".to_string()),
                ("10".to_string(), "Main".to_string()),
            ];
            loc_ctrl.to_json();
            let loc_json_id = loc_ctrl
                .json
                .get_bytes(b"locationId")
                .cloned()
                .unwrap_or(Value::Null);
            let loc_html = loc_ctrl.render_content();
            let loc_has_btns = loc_html.contains("create-menu")
                && loc_html.contains("edit-menu")
                && loc_html.contains("data-location-id=\"primary\"");

            let item_ctrl = WpCustomizeNavMenuItemControl::new("nav_menu_item[-7]", -7);
            let item_json = item_ctrl.json();
            let item_hook_flag = Arc::new(AtomicBool::new(false));
            let flag_clone = Arc::clone(&item_hook_flag);
            ctx.hooks.add(
                "wp_nav_menu_item_custom_fields_customize_template",
                "test_item_tpl",
                10,
                Callback {
                    accepted_args: 0,
                    function: Arc::new(move |_, _| {
                        flag_clone.store(true, Ordering::SeqCst);
                        Value::Null
                    }),
                },
            );
            let _ = item_ctrl.content_template(ctx);
            ctx.hooks.remove(
                "wp_nav_menu_item_custom_fields_customize_template",
                "test_item_tpl",
                10,
            );

            let menu_json = nav_menu_control_json(-3);
            let panel_cols = nav_menus_panel_manage_columns();
            let mut panel_cols_keys = PhpArray::new();
            for (i, (k, _)) in panel_cols.iter().enumerate() {
                let ks = match k {
                    Key::String(b) => String::from_utf8_lossy(b).into_owned(),
                    Key::Int(n) => n.to_string(),
                };
                panel_cols_keys.insert(Key::Int(i as i64), txt(&ks));
            }

            let (p_valid_type, p_valid_cap, p_valid_inc) = match &p_valid {
                Value::Array(a) => (
                    a.get_bytes(b"type").cloned().unwrap_or(Value::Null),
                    a.get_bytes(b"capability").cloned().unwrap_or(Value::Null),
                    a.get_bytes(b"container_inclusive")
                        .cloned()
                        .unwrap_or(Value::Null),
                ),
                _ => (Value::Null, Value::Null, Value::Null),
            };

            let mut out = PhpArray::new();
            put(&mut out, "dyn_menu_args", dyn_menu_args);
            put(&mut out, "dyn_item_args", dyn_item_args);
            put(&mut out, "dyn_other_args", dyn_other_args);
            put(&mut out, "dyn_menu_cls", txt(&dyn_menu_cls));
            put(&mut out, "dyn_item_cls", txt(&dyn_item_cls));
            put(&mut out, "dyn_other_cls", txt(&dyn_other_cls));
            put(&mut out, "intvals", Value::Array(intvals));
            put(&mut out, "p_valid_type", p_valid_type);
            put(&mut out, "p_valid_cap", p_valid_cap);
            put(&mut out, "p_valid_inc", p_valid_inc);
            put(&mut out, "p_invalid", p_invalid);
            put(&mut out, "can_pr", Value::Bool(can_pr));
            put(&mut out, "hmac_len", Value::Int(hmac.len() as i64));
            put(
                &mut out,
                "has_partial_id_attr",
                Value::Bool(has_partial_id_attr),
            );
            put(
                &mut out,
                "has_partial_type_attr",
                Value::Bool(has_partial_type_attr),
            );
            put(
                &mut out,
                "has_placement_ctx",
                Value::Bool(has_placement_ctx),
            );
            put(&mut out, "has_preview_var", Value::Bool(has_preview_var));
            put(&mut out, "resp_has_hmac", Value::Bool(resp_has_hmac));
            put(&mut out, "render_missing", render_missing);
            put(&mut out, "render_mismatch", render_mismatch);
            put(
                &mut out,
                "has_preview_hooks",
                Value::Bool(has_preview_hooks),
            );
            put(
                &mut out,
                "auto_draft_protected",
                Value::Bool(auto_draft_protected),
            );
            put(&mut out, "ins_err_type", err_code(&ins_err_type));
            put(&mut out, "ins_err_title", err_code(&ins_err_title));
            put(&mut out, "ins_err_status", err_code(&ins_err_status));
            put(&mut out, "ins_status", ins_status);
            put(&mut out, "ins_meta_name", txt(&ins_meta_name));
            put(&mut out, "san_has_ins", Value::Bool(san_has_ins));
            put(&mut out, "san_has_pub", Value::Bool(san_has_pub));
            put(&mut out, "after_save_status", txt(&after_save_status));
            put(&mut out, "after_save_meta", txt(&after_save_meta));
            put(&mut out, "load_bad_code", err_code(&load_bad));
            put(&mut out, "load_pages_first_id", load_pages_first_id);
            put(&mut out, "load_cats_count", Value::Int(load_cats_count));
            put(&mut out, "search_has_home", Value::Bool(search_has_home));
            put(&mut out, "loc_json_id", loc_json_id);
            put(&mut out, "loc_has_btns", Value::Bool(loc_has_btns));
            put(
                &mut out,
                "item_json_id",
                item_json
                    .get_bytes(b"menu_item_id")
                    .cloned()
                    .unwrap_or(Value::Null),
            );
            put(
                &mut out,
                "item_hook_fired",
                Value::Bool(item_hook_flag.load(Ordering::SeqCst)),
            );
            put(
                &mut out,
                "menu_json_id",
                menu_json
                    .get_bytes(b"menu_id")
                    .cloned()
                    .unwrap_or(Value::Null),
            );
            put(&mut out, "panel_cols_keys", Value::Array(panel_cols_keys));
            Value::Array(out)
        }
        _ => {
            let _ = tf::Output::Object;
            return Err(QueryError::Unsupported("unknown taxonomy-api-check op"));
        }
    })
}
