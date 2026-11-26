//! Core DB-backed Taxonomy and Category APIs from pinned
//! `wp-includes/class-wp-term.php`, `wp-includes/class-wp-taxonomy.php`,
//! `wp-includes/taxonomy.php`, and `wp-includes/category.php`.

use std::collections::{BTreeMap, HashMap, HashSet};
use wprs_formatting::{
    accents::remove_accents, escaping::EscapeContext, query_arg::wp_parse_args,
    slug::sanitize_title_with_dashes,
};
use wprs_hooks::{apply_filters, deprecated_argument, do_action};
use wprs_model::taxonomy_api::{
    self as model, _make_cat_compat, TaxonomyObject, TaxonomyRegistry, TermNode, new_wp_term,
    sanitize_term, taxonomy_exists, wp_term_filter, wp_term_to_array,
};
use wprs_php::{Key, PhpArray, Value};

use crate::{QueryContext, QueryError, Row, rewrite::Rewrite, term_query::TermQuery};

pub use crate::post_functions::Output;

fn put(arr: &mut PhpArray, key: &str, value: Value) {
    arr.insert(Key::from_bytes(key.as_bytes().to_vec()), value);
}

fn text(s: &str) -> Value {
    Value::String(s.as_bytes().to_vec())
}

fn get<'a>(arr: &'a PhpArray, key: &str) -> Option<&'a Value> {
    arr.get_bytes(key.as_bytes())
}

fn php_empty(value: &Value) -> bool {
    match value {
        Value::Array(a) => a.iter().next().is_none(),
        other => !other.to_bool(),
    }
}

pub(crate) fn is_wp_error(value: &Value) -> bool {
    matches!(value, Value::Object { class, .. } if class == "WP_Error")
}

pub(crate) fn wp_error(code: &str, message: &str, data: Option<Value>) -> Value {
    let mut messages = PhpArray::new();
    messages.insert(Key::Int(0), text(message));
    let mut errors = PhpArray::new();
    put(&mut errors, code, Value::Array(messages));
    let mut error_data = PhpArray::new();
    if let Some(d) = data {
        put(&mut error_data, code, d);
    }
    let mut properties = PhpArray::new();
    put(&mut properties, "errors", Value::Array(errors));
    put(&mut properties, "error_data", Value::Array(error_data));
    put(
        &mut properties,
        "\0*\0additional_data",
        Value::Array(PhpArray::new()),
    );
    Value::Object {
        class: "WP_Error".to_owned(),
        properties,
    }
}

/// Convert a DB row from `SELECT t.*, tt.* FROM terms AS t INNER JOIN term_taxonomy AS tt ...`
/// into a `stdClass` object with raw string columns as MySQL/wpdb returns them.
pub(crate) fn term_row_to_stdclass(row: &Row) -> Value {
    let mut props = PhpArray::new();
    for (col, val) in row {
        let v = match val {
            Some(bytes) => Value::String(bytes.clone()),
            None => Value::Null,
        };
        put(&mut props, col, v);
    }
    Value::Object {
        class: "stdClass".to_owned(),
        properties: props,
    }
}

/// `sanitize_title( $title, '', 'save' )` handling both ASCII and UTF-8 input.
pub(crate) fn sanitize_title_save<C: QueryContext>(
    ctx: &mut C,
    title: &[u8],
) -> Result<Vec<u8>, QueryError> {
    let no_accents = remove_accents(title, "");
    let slug = sanitize_title_with_dashes::<()>(&no_accents, true)?;
    let filtered = apply_filters(
        ctx,
        "sanitize_title",
        Value::String(slug),
        &[Value::String(title.to_vec()), text("save")],
    );
    Ok(match filtered {
        Value::String(v) => v,
        Value::Bool(false) => Vec::new(),
        other => other.to_string_bytes(),
    })
}

/// `WP_Term::get_instance( $term_id, $taxonomy = null )`.
pub fn wp_term_get_instance<C: QueryContext + EscapeContext>(
    ctx: &mut C,
    reg: &TaxonomyRegistry,
    term_id: &Value,
    taxonomy: Option<&[u8]>,
) -> Result<Value, QueryError> {
    let term_id = term_id.to_int();
    if term_id == 0 {
        return Ok(Value::Bool(false));
    }
    let taxonomy_non_empty = taxonomy.filter(|t| !t.is_empty());

    let mut cached = match ctx.cache().get(&Value::Int(term_id), b"terms", false) {
        Ok(lookup) if lookup.found => Some(lookup.value),
        _ => None,
    };

    let cache_mismatch = match &cached {
        None => true,
        Some(Value::Bool(false)) | Some(Value::Null) => true,
        Some(Value::Object { properties, .. }) => {
            if let Some(req_tax) = taxonomy_non_empty {
                let cached_tax = properties
                    .get_bytes(b"taxonomy")
                    .map(Value::to_string_bytes)
                    .unwrap_or_default();
                cached_tax.as_slice() != req_tax
            } else {
                false
            }
        }
        Some(_) => true,
    };

    if cache_mismatch {
        let prefix = ctx.table_prefix();
        let sql = format!(
            "SELECT t.*, tt.* FROM {prefix}terms AS t INNER JOIN {prefix}term_taxonomy AS tt ON t.term_id = tt.term_id WHERE t.term_id = {term_id}"
        );
        let rows = ctx.query_rows(&sql)?;
        if rows.is_empty() {
            return Ok(Value::Bool(false));
        }

        let mut matched: Option<Value> = None;
        if let Some(req_tax) = taxonomy_non_empty {
            for row in &rows {
                let obj = term_row_to_stdclass(row);
                let tax = match &obj {
                    Value::Object { properties, .. } => properties
                        .get_bytes(b"taxonomy")
                        .map(Value::to_string_bytes)
                        .unwrap_or_default(),
                    _ => Vec::new(),
                };
                if tax.as_slice() == req_tax {
                    matched = Some(obj);
                    break;
                }
            }
        } else if rows.len() == 1 {
            matched = Some(term_row_to_stdclass(&rows[0]));
        } else {
            for row in &rows {
                let obj = term_row_to_stdclass(row);
                let tax = match &obj {
                    Value::Object { properties, .. } => properties
                        .get_bytes(b"taxonomy")
                        .map(Value::to_string_bytes)
                        .unwrap_or_default(),
                    _ => Vec::new(),
                };
                if !taxonomy_exists(reg, &Value::String(tax)) {
                    continue;
                }
                if matched.is_some() {
                    return Ok(wp_error(
                        "ambiguous_term_id",
                        "Term ID is shared between multiple taxonomies",
                        Some(Value::Int(term_id)),
                    ));
                }
                matched = Some(obj);
            }
        }

        let Some(found) = matched else {
            return Ok(Value::Bool(false));
        };
        let found_tax = match &found {
            Value::Object { properties, .. } => properties
                .get_bytes(b"taxonomy")
                .map(Value::to_string_bytes)
                .unwrap_or_default(),
            _ => Vec::new(),
        };
        if !taxonomy_exists(reg, &Value::String(found_tax.clone())) {
            return Ok(wp_error("invalid_taxonomy", "Invalid taxonomy.", None));
        }

        let sanitized = sanitize_term(ctx, found, &found_tax, b"raw")?;
        if rows.len() == 1 {
            let _ = ctx
                .cache()
                .add(&Value::Int(term_id), sanitized.clone(), b"terms", 0);
        }
        cached = Some(sanitized);
    }

    let Some(Value::Object { properties, .. }) = cached else {
        return Ok(Value::Bool(false));
    };
    let term_obj = new_wp_term(&properties);
    let filter_mode = match &term_obj {
        Value::Object { properties, .. } => properties
            .get_bytes(b"filter")
            .map(Value::to_string_bytes)
            .unwrap_or_else(|| b"raw".to_vec()),
        _ => b"raw".to_vec(),
    };
    Ok(wp_term_filter(ctx, term_obj, &filter_mode)?)
}

/// `wp-includes/taxonomy.php::get_term( $term, $taxonomy = '', $output = OBJECT, $filter = 'raw' )`.
pub fn get_term<C: QueryContext + EscapeContext>(
    ctx: &mut C,
    reg: &TaxonomyRegistry,
    term: &Value,
    taxonomy: &[u8],
    output: Output,
    filter: &[u8],
) -> Result<Value, QueryError> {
    if php_empty(term) {
        return Ok(wp_error("invalid_term", "Empty Term.", None));
    }
    if !taxonomy.is_empty() && !taxonomy_exists(reg, &Value::String(taxonomy.to_vec())) {
        return Ok(wp_error("invalid_taxonomy", "Invalid taxonomy.", None));
    }

    let resolved = match term {
        Value::Object { class, .. } if class == "WP_Term" => term.clone(),
        Value::Object { properties, .. } => {
            let current = properties
                .get_bytes(b"filter")
                .map(Value::to_string_bytes)
                .unwrap_or_default();
            if current.is_empty() || current == b"raw" {
                let sanitized = sanitize_term(ctx, term.clone(), taxonomy, b"raw")?;
                match sanitized {
                    Value::Object { properties, .. } => new_wp_term(&properties),
                    other => other,
                }
            } else {
                let id = properties
                    .get_bytes(b"term_id")
                    .cloned()
                    .unwrap_or(Value::Null);
                wp_term_get_instance(ctx, reg, &id, None)?
            }
        }
        other => wp_term_get_instance(ctx, reg, other, Some(taxonomy))?,
    };

    if is_wp_error(&resolved) {
        return Ok(resolved);
    }
    let Value::Object { properties, .. } = &resolved else {
        return Ok(Value::Null);
    };

    let resolved_tax = properties
        .get_bytes(b"taxonomy")
        .map(Value::to_string_bytes)
        .unwrap_or_default();
    let old = resolved.clone();
    let tax_arg = Value::String(resolved_tax.clone());

    let filtered = apply_filters(ctx, "get_term", resolved, std::slice::from_ref(&tax_arg));
    let hook = format!("get_{}", String::from_utf8_lossy(&resolved_tax));
    let filtered = apply_filters(ctx, &hook, filtered, std::slice::from_ref(&tax_arg));

    let Value::Object { properties, class } = &filtered else {
        return Ok(filtered);
    };
    if class != "WP_Term" {
        return Ok(filtered);
    }

    let current_filter = properties
        .get_bytes(b"filter")
        .map(Value::to_string_bytes)
        .unwrap_or_default();
    let final_term = if filtered != old || current_filter != filter {
        let t = properties
            .get_bytes(b"taxonomy")
            .map(Value::to_string_bytes)
            .unwrap_or_default();
        sanitize_term(ctx, filtered, &t, filter)?
    } else {
        filtered
    };

    Ok(match output {
        Output::Object => final_term,
        Output::ArrayA => Value::Array(wp_term_to_array(&final_term)),
        Output::ArrayN => {
            let map = wp_term_to_array(&final_term);
            let mut list = PhpArray::new();
            for (idx, (_, v)) in map.iter().enumerate() {
                list.insert(Key::Int(idx as i64), v.clone());
            }
            Value::Array(list)
        }
    })
}

/// `wp-includes/taxonomy.php::get_terms( $args = array(), $deprecated = '' )`.
pub fn get_terms<C: QueryContext + EscapeContext>(
    ctx: &mut C,
    reg: &TaxonomyRegistry,
    args: &Value,
    deprecated: &Value,
) -> Result<Value, QueryError> {
    let mut term_query = TermQuery::new();
    let mut defaults = PhpArray::new();
    put(&mut defaults, "suppress_filter", Value::Bool(false));

    let parsed_first = wp_parse_args(ctx, args, &Value::Array(PhpArray::new()));
    let has_intersection = parsed_first
        .iter()
        .any(|(k, _)| term_query.query_var_defaults.get(k).is_some());
    let do_legacy = deprecated.to_bool() || !has_intersection;

    let mut final_args = if do_legacy {
        let mut taxonomies = PhpArray::new();
        match args {
            Value::Array(a) => {
                for (k, v) in a.iter() {
                    taxonomies.insert(k.clone(), v.clone());
                }
            }
            Value::Null => {}
            other => {
                taxonomies.insert(Key::Int(0), other.clone());
            }
        }
        let mut a = wp_parse_args(ctx, deprecated, &Value::Array(defaults));
        put(&mut a, "taxonomy", Value::Array(taxonomies));
        a
    } else {
        let mut a = wp_parse_args(ctx, args, &Value::Array(defaults));
        if let Some(tax) = get(&a, "taxonomy").cloned()
            && !matches!(tax, Value::Null)
        {
            let mut arr = PhpArray::new();
            match tax {
                Value::Array(ta) => arr = ta,
                other => {
                    arr.insert(Key::Int(0), other);
                }
            }
            put(&mut a, "taxonomy", Value::Array(arr));
        }
        a
    };

    if let Some(Value::Array(taxonomies)) = get(&final_args, "taxonomy")
        && taxonomies.iter().next().is_some()
    {
        for (_, tax) in taxonomies.iter() {
            if !taxonomy_exists(reg, tax) {
                return Ok(wp_error("invalid_taxonomy", "Invalid taxonomy.", None));
            }
        }
    }

    let suppress_filter = get(&final_args, "suppress_filter").is_some_and(Value::to_bool);
    final_args.remove(&Key::from_bytes(b"suppress_filter".to_vec()));

    let terms = term_query.query(ctx, reg, &Value::Array(final_args))?;
    if !matches!(terms, Value::Array(_)) || suppress_filter {
        return Ok(terms);
    }

    let qv_tax = get(&term_query.query_vars, "taxonomy")
        .cloned()
        .unwrap_or(Value::Null);
    let qv = Value::Array(term_query.query_vars.clone());
    let q_obj = term_query.to_value();
    Ok(apply_filters(ctx, "get_terms", terms, &[qv_tax, qv, q_obj]))
}

/// `wp-includes/taxonomy.php::get_term_by( $field, $value, $taxonomy = '', $output = OBJECT, $filter = 'raw' )`.
pub fn get_term_by<C: QueryContext + EscapeContext>(
    ctx: &mut C,
    reg: &TaxonomyRegistry,
    field: &[u8],
    value: &Value,
    taxonomy: &[u8],
    output: Output,
    filter: &[u8],
) -> Result<Value, QueryError> {
    if field != b"term_taxonomy_id" && !taxonomy_exists(reg, &Value::String(taxonomy.to_vec())) {
        return Ok(Value::Bool(false));
    }

    if field == b"slug" || field == b"name" {
        let s = value.to_string_bytes();
        if s.is_empty() {
            return Ok(Value::Bool(false));
        }
    }

    if field == b"id" || field == b"ID" || field == b"term_id" {
        let term = get_term(
            ctx,
            reg,
            &Value::Int(value.to_int()),
            taxonomy,
            output,
            filter,
        )?;
        if is_wp_error(&term) || matches!(term, Value::Null) {
            return Ok(Value::Bool(false));
        }
        return Ok(term);
    }

    let mut args = PhpArray::new();
    put(&mut args, "get", text("all"));
    put(&mut args, "number", Value::Int(1));
    put(&mut args, "taxonomy", Value::String(taxonomy.to_vec()));
    put(&mut args, "update_term_meta_cache", Value::Bool(false));
    put(&mut args, "orderby", text("none"));
    put(&mut args, "suppress_filter", Value::Bool(true));

    match field {
        b"slug" => put(&mut args, "slug", Value::String(value.to_string_bytes())),
        b"name" => put(&mut args, "name", Value::String(value.to_string_bytes())),
        b"term_taxonomy_id" => {
            put(&mut args, "term_taxonomy_id", value.clone());
            args.remove(&Key::from_bytes(b"taxonomy".to_vec()));
        }
        _ => return Ok(Value::Bool(false)),
    }

    let terms = get_terms(ctx, reg, &Value::Array(args), &Value::String(Vec::new()))?;
    let Value::Array(list) = terms else {
        return Ok(Value::Bool(false));
    };
    let Some((_, first)) = list.iter().next() else {
        return Ok(Value::Bool(false));
    };

    let resolved_tax = if field == b"term_taxonomy_id" {
        match first {
            Value::Object { properties, .. } => properties
                .get_bytes(b"taxonomy")
                .map(Value::to_string_bytes)
                .unwrap_or_default(),
            _ => Vec::new(),
        }
    } else {
        taxonomy.to_vec()
    };

    get_term(ctx, reg, first, &resolved_tax, output, filter)
}

/// `wp-includes/taxonomy.php::_get_term_hierarchy( $taxonomy )`.
pub fn _get_term_hierarchy<C: QueryContext + EscapeContext>(
    ctx: &mut C,
    reg: &TaxonomyRegistry,
    taxonomy: &[u8],
) -> Result<PhpArray, QueryError> {
    if !model::is_taxonomy_hierarchical(reg, &Value::String(taxonomy.to_vec())) {
        return Ok(PhpArray::new());
    }
    let opt_name = format!("{}_children", String::from_utf8_lossy(taxonomy));
    if let Value::Array(existing) = wprs_options::get(ctx, &opt_name, None)? {
        return Ok(existing);
    }

    let mut args = PhpArray::new();
    put(&mut args, "taxonomy", Value::String(taxonomy.to_vec()));
    put(&mut args, "get", text("all"));
    put(&mut args, "orderby", text("id"));
    put(&mut args, "fields", text("id=>parent"));
    put(&mut args, "update_term_meta_cache", Value::Bool(false));

    let terms = get_terms(ctx, reg, &Value::Array(args), &Value::String(Vec::new()))?;
    let mut children_map: Vec<(i64, Vec<i64>)> = Vec::new();
    if let Value::Array(arr) = terms {
        for (k, v) in arr.iter() {
            let term_id = match k {
                Key::Int(n) => *n,
                Key::String(s) => Value::String(s.clone()).to_int(),
            };
            let parent = v.to_int();
            if parent > 0 {
                if let Some((_, list)) = children_map.iter_mut().find(|(p, _)| *p == parent) {
                    list.push(term_id);
                } else {
                    children_map.push((parent, vec![term_id]));
                }
            }
        }
    }

    let mut children = PhpArray::new();
    for (parent, kids) in children_map {
        let mut list = PhpArray::new();
        for (i, kid) in kids.into_iter().enumerate() {
            list.insert(Key::Int(i as i64), Value::Int(kid));
        }
        children.insert(Key::Int(parent), Value::Array(list));
    }
    wprs_options::update(ctx, &opt_name, Value::Array(children.clone()), &Value::Null)?;
    Ok(children)
}

/// Convert a `_get_term_hierarchy` PhpArray into a `HashMap<i64, Vec<i64>>`.
pub(crate) fn hierarchy_to_map(hierarchy: &PhpArray) -> HashMap<i64, Vec<i64>> {
    let mut map = HashMap::new();
    for (k, v) in hierarchy.iter() {
        let parent = match k {
            Key::Int(n) => *n,
            Key::String(s) => Value::String(s.clone()).to_int(),
        };
        if let Value::Array(kids) = v {
            let list: Vec<i64> = kids.iter().map(|(_, kid)| kid.to_int()).collect();
            map.insert(parent, list);
        }
    }
    map
}

/// `wp-includes/taxonomy.php::get_term_children( $term_id, $taxonomy )`.
pub fn get_term_children<C: QueryContext + EscapeContext>(
    ctx: &mut C,
    reg: &TaxonomyRegistry,
    term_id: i64,
    taxonomy: &[u8],
) -> Result<Value, QueryError> {
    if !taxonomy_exists(reg, &Value::String(taxonomy.to_vec())) {
        return Ok(wp_error("invalid_taxonomy", "Invalid taxonomy.", None));
    }
    let hier = _get_term_hierarchy(ctx, reg, taxonomy)?;
    let map = hierarchy_to_map(&hier);
    let mut out = Vec::new();
    collect_children(&map, term_id, &mut out);
    let mut arr = PhpArray::new();
    for (i, id) in out.into_iter().enumerate() {
        arr.insert(Key::Int(i as i64), Value::Int(id));
    }
    Ok(Value::Array(arr))
}

fn collect_children(map: &HashMap<i64, Vec<i64>>, term_id: i64, out: &mut Vec<i64>) {
    let Some(direct) = map.get(&term_id) else {
        return;
    };
    let mut visited: Vec<i64> = Vec::new();
    for &child in direct {
        out.push(child);
        if child != term_id && map.contains_key(&child) && !visited.contains(&child) {
            visited.push(child);
            collect_children_rec(map, child, out, &mut visited);
        }
    }
}

fn collect_children_rec(
    map: &HashMap<i64, Vec<i64>>,
    term_id: i64,
    out: &mut Vec<i64>,
    visited: &mut Vec<i64>,
) {
    let Some(direct) = map.get(&term_id) else {
        return;
    };
    for &child in direct {
        out.push(child);
        if child != term_id && map.contains_key(&child) && !visited.contains(&child) {
            visited.push(child);
            collect_children_rec(map, child, out, visited);
        }
    }
}

/// `wp-includes/taxonomy.php::_prime_term_caches( $term_ids, $update_meta_cache = true )`.
pub fn _prime_term_caches<C: QueryContext + EscapeContext>(
    ctx: &mut C,
    term_ids: &[i64],
    _update_meta_cache: bool,
) -> Result<Vec<i64>, QueryError> {
    let mut non_cached: Vec<i64> = Vec::new();
    let mut seen: HashSet<i64> = HashSet::new();
    for &id in term_ids {
        if id <= 0 || !seen.insert(id) {
            continue;
        }
        let hit = ctx
            .cache()
            .get(&Value::Int(id), b"terms", false)
            .is_ok_and(|l| l.found);
        if !hit {
            non_cached.push(id);
        }
    }
    if !non_cached.is_empty() {
        let prefix = ctx.table_prefix();
        let list = non_cached
            .iter()
            .map(i64::to_string)
            .collect::<Vec<_>>()
            .join(",");
        let sql = format!(
            "SELECT t.*, tt.* FROM {prefix}terms AS t INNER JOIN {prefix}term_taxonomy AS tt ON t.term_id = tt.term_id WHERE t.term_id IN ({list})"
        );
        let rows = ctx.query_rows(&sql)?;
        let fresh: Vec<Value> = rows.iter().map(term_row_to_stdclass).collect();
        model::update_term_cache(ctx.cache(), &fresh);
    }
    Ok(non_cached)
}

/// `wp-includes/taxonomy.php::_pad_term_counts( &$terms, $taxonomy )`.
pub fn _pad_term_counts<C: QueryContext + EscapeContext>(
    ctx: &mut C,
    reg: &TaxonomyRegistry,
    terms: &mut PhpArray,
    taxonomy: &[u8],
) -> Result<(), QueryError> {
    if !model::is_taxonomy_hierarchical(reg, &Value::String(taxonomy.to_vec())) {
        return Ok(());
    }
    let term_hier = _get_term_hierarchy(ctx, reg, taxonomy)?;
    if term_hier.iter().next().is_none() {
        return Ok(());
    }

    // Map term_id -> key in `terms`, and term_taxonomy_id -> term_id.
    let mut keys_by_term_id: HashMap<i64, Key> = HashMap::new();
    let mut parents_by_term_id: HashMap<i64, i64> = HashMap::new();
    let mut tt_to_term: Vec<(i64, i64)> = Vec::new();
    let mut tt_lookup: HashMap<i64, i64> = HashMap::new();
    for (k, v) in terms.iter() {
        if let Value::Object { properties, .. } = v {
            let tid = properties.get_bytes(b"term_id").map_or(0, Value::to_int);
            let ttid = properties
                .get_bytes(b"term_taxonomy_id")
                .map_or(0, Value::to_int);
            let parent = properties.get_bytes(b"parent").map_or(0, Value::to_int);
            keys_by_term_id.insert(tid, k.clone());
            parents_by_term_id.insert(tid, parent);
            if !tt_lookup.contains_key(&ttid) {
                tt_to_term.push((ttid, tid));
            }
            tt_lookup.insert(ttid, tid);
        }
    }
    if tt_to_term.is_empty() {
        return Ok(());
    }

    let Some(tax_obj) = reg.get(taxonomy) else {
        return Ok(());
    };
    let object_types: Vec<String> = tax_obj
        .object_type
        .iter()
        .map(|ot| String::from_utf8_lossy(&wprs_db::esc_sql(ot)).into_owned())
        .collect();
    let tt_list = tt_to_term
        .iter()
        .map(|(ttid, _)| ttid.to_string())
        .collect::<Vec<_>>()
        .join(",");
    let prefix = ctx.table_prefix();
    let sql = format!(
        "SELECT object_id, term_taxonomy_id FROM {prefix}term_relationships INNER JOIN {prefix}posts ON object_id = ID WHERE term_taxonomy_id IN ({tt_list}) AND post_type IN ('{}') AND post_status = 'publish'",
        object_types.join("', '")
    );
    let rows = ctx.query_rows(&sql)?;

    let mut term_items: BTreeMap<i64, HashSet<i64>> = BTreeMap::new();
    for row in &rows {
        let mut obj_id = 0i64;
        let mut ttid = 0i64;
        for (col, val) in row {
            if col == "object_id"
                && let Some(b) = val
            {
                obj_id = Value::String(b.clone()).to_int();
            } else if col == "term_taxonomy_id"
                && let Some(b) = val
            {
                ttid = Value::String(b.clone()).to_int();
            }
        }
        if let Some(&tid) = tt_lookup.get(&ttid) {
            term_items.entry(tid).or_default().insert(obj_id);
        }
    }

    for &(_, term_id) in &tt_to_term {
        let mut child = term_id;
        let mut ancestors: Vec<i64> = Vec::new();
        while let Some(&parent) = parents_by_term_id.get(&child) {
            if parent == 0 {
                break;
            }
            ancestors.push(child);
            if let Some(items) = term_items.get(&term_id).cloned() {
                let entry = term_items.entry(parent).or_default();
                for item_id in items {
                    entry.insert(item_id);
                }
            }
            child = parent;
            if ancestors.contains(&parent) {
                break;
            }
        }
    }

    for (tid, items) in term_items {
        if let Some(key) = keys_by_term_id.get(&tid)
            && let Some(Value::Object { properties, .. }) = terms.get_mut(key)
        {
            put(properties, "count", Value::Int(items.len() as i64));
        }
    }
    Ok(())
}

/// `wp-includes/taxonomy.php::clean_taxonomy_cache( $taxonomy )`.
pub fn clean_taxonomy_cache<C: QueryContext + EscapeContext>(
    ctx: &mut C,
    reg: &TaxonomyRegistry,
    taxonomy: &[u8],
) -> Result<(), QueryError> {
    let _ = ctx.cache().delete(&text("all_ids"), taxonomy);
    let _ = ctx.cache().delete(&text("get"), taxonomy);
    ctx.cache().set_last_changed(b"terms");

    if model::is_taxonomy_hierarchical(reg, &Value::String(taxonomy.to_vec())) {
        let opt_name = format!("{}_children", String::from_utf8_lossy(taxonomy));
        let _ = wprs_options::delete(ctx, &opt_name)?;
        let _ = _get_term_hierarchy(ctx, reg, taxonomy)?;
    }

    do_action(
        ctx,
        "clean_taxonomy_cache",
        &[Value::String(taxonomy.to_vec())],
    );
    Ok(())
}

/// `wp-includes/taxonomy.php::clean_term_cache( $ids, $taxonomy = '', $clean_taxonomy = true )`.
pub fn clean_term_cache<C: QueryContext + EscapeContext>(
    ctx: &mut C,
    reg: &TaxonomyRegistry,
    ids_in: &Value,
    taxonomy: &[u8],
    clean_taxonomy: bool,
    suspend_invalidation: bool,
) -> Result<(), QueryError> {
    if suspend_invalidation {
        return Ok(());
    }

    let mut raw_ids: Vec<Value> = match ids_in {
        Value::Array(a) => a.iter().map(|(_, v)| v.clone()).collect(),
        other => vec![other.clone()],
    };

    let mut taxonomies: Vec<Vec<u8>> = Vec::new();
    let final_ids: Vec<Value> = if taxonomy.is_empty() {
        let tt_ids: Vec<String> = raw_ids.iter().map(|v| v.to_int().to_string()).collect();
        let mut resolved_ids: Vec<Value> = Vec::new();
        if !tt_ids.is_empty() {
            let prefix = ctx.table_prefix();
            let sql = format!(
                "SELECT term_id, taxonomy FROM {prefix}term_taxonomy WHERE term_taxonomy_id IN ({})",
                tt_ids.join(", ")
            );
            let rows = ctx.query_rows(&sql)?;
            for row in rows {
                let mut tid = Vec::new();
                let mut tax = Vec::new();
                for (col, val) in row {
                    if col == "term_id" {
                        tid = val.unwrap_or_default();
                    } else if col == "taxonomy" {
                        tax = val.unwrap_or_default();
                    }
                }
                if !taxonomies.contains(&tax) {
                    taxonomies.push(tax);
                }
                resolved_ids.push(Value::String(tid));
            }
        }
        for id in &resolved_ids {
            let _ = ctx.cache().delete(id, b"terms");
        }
        resolved_ids
    } else {
        for id in &raw_ids {
            let _ = ctx.cache().delete(id, b"terms");
        }
        taxonomies.push(taxonomy.to_vec());
        std::mem::take(&mut raw_ids)
    };

    let mut ids_arr = PhpArray::new();
    for (i, id) in final_ids.into_iter().enumerate() {
        ids_arr.insert(Key::Int(i as i64), id);
    }
    let ids_val = Value::Array(ids_arr);

    for tax in taxonomies {
        if clean_taxonomy {
            clean_taxonomy_cache(ctx, reg, &tax)?;
        }
        do_action(
            ctx,
            "clean_term_cache",
            &[
                ids_val.clone(),
                Value::String(tax),
                Value::Bool(clean_taxonomy),
            ],
        );
    }

    ctx.cache().set_last_changed(b"terms");
    Ok(())
}

/// `WP_Taxonomy::add_rewrite_rules()`.
pub fn taxonomy_add_rewrite_rules(
    tax: &TaxonomyObject,
    public_query_vars: &mut Vec<String>,
    rewrite: &mut Rewrite,
    is_admin: bool,
    permalink_structure: &[u8],
) {
    if !matches!(tax.query_var, Value::Bool(false)) {
        let qv = String::from_utf8_lossy(&tax.query_var.to_string_bytes()).into_owned();
        if !public_query_vars.contains(&qv) {
            public_query_vars.push(qv);
        }
    }

    if !matches!(tax.rewrite, Value::Bool(false)) && (is_admin || !permalink_structure.is_empty()) {
        let (rw_hier, rw_slug, with_front, ep_mask) = match &tax.rewrite {
            Value::Array(arr) => {
                let hier = arr.get_bytes(b"hierarchical").is_some_and(Value::to_bool);
                let slug = arr
                    .get_bytes(b"slug")
                    .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned())
                    .unwrap_or_default();
                let wf = arr.get_bytes(b"with_front").is_none_or(Value::to_bool);
                let ep = arr.get_bytes(b"ep_mask").map_or(0, Value::to_int) as u32;
                (hier, slug, wf, ep)
            }
            _ => (false, String::new(), true, 0),
        };
        let tag_regex = if tax.hierarchical && rw_hier {
            "(.+?)"
        } else {
            "([^/]+)"
        };
        let name_str = String::from_utf8_lossy(&tax.name);
        let tag = format!("%{name_str}%");
        let query = if tax.query_var.to_bool() {
            format!(
                "{}=",
                String::from_utf8_lossy(&tax.query_var.to_string_bytes())
            )
        } else {
            format!("taxonomy={name_str}&term=")
        };
        rewrite.add_rewrite_tag(&tag, tag_regex, &query);
        rewrite.add_permastruct_args(
            &name_str,
            &format!("{rw_slug}/%{name_str}%"),
            with_front,
            ep_mask,
        );
    }
}

/// `WP_Taxonomy::remove_rewrite_rules()`.
pub fn taxonomy_remove_rewrite_rules(
    tax: &TaxonomyObject,
    public_query_vars: &mut Vec<String>,
    rewrite: &mut Rewrite,
) {
    if !matches!(tax.query_var, Value::Bool(false)) {
        let qv = String::from_utf8_lossy(&tax.query_var.to_string_bytes()).into_owned();
        public_query_vars.retain(|v| v != &qv);
    }
    if !matches!(tax.rewrite, Value::Bool(false)) {
        let name_str = String::from_utf8_lossy(&tax.name);
        rewrite.remove_rewrite_tag(&format!("%{name_str}%"));
        rewrite.remove_permastruct(&name_str);
    }
}

// ---------------------------------------------------------------------------
// wp-includes/category.php
// ---------------------------------------------------------------------------

/// `wp-includes/category.php::get_categories( $args = '' )`.
pub fn get_categories<C: QueryContext + EscapeContext>(
    ctx: &mut C,
    reg: &TaxonomyRegistry,
    args_in: &Value,
) -> Result<Value, QueryError> {
    let mut defaults = PhpArray::new();
    put(&mut defaults, "taxonomy", text("category"));
    let mut args = wp_parse_args(ctx, args_in, &Value::Array(defaults));

    let tax_val = get(&args, "taxonomy").cloned().unwrap_or(Value::Null);
    let filtered_tax = apply_filters(
        ctx,
        "get_categories_taxonomy",
        tax_val,
        &[Value::Array(args.clone())],
    );
    put(&mut args, "taxonomy", filtered_tax);

    if matches!(get(&args, "type"), Some(Value::String(t)) if t == b"link") {
        deprecated_argument(
            ctx,
            b"get_categories",
            b"3.0.0",
            b"<code>type => link</code> is deprecated. Use <code>taxonomy => link_category</code> instead.",
            false,
        );
        put(&mut args, "taxonomy", text("link_category"));
    }

    let categories = get_terms(ctx, reg, &Value::Array(args), &Value::String(Vec::new()))?;
    if is_wp_error(&categories) {
        return Ok(Value::Array(PhpArray::new()));
    }

    let mut arr = match categories {
        Value::Array(a) => a,
        Value::Null => PhpArray::new(),
        other => {
            let mut a = PhpArray::new();
            a.insert(Key::Int(0), other);
            a
        }
    };
    let keys: Vec<Key> = arr.iter().map(|(k, _)| k.clone()).collect();
    for k in keys {
        if let Some(entry) = arr.get_mut(&k) {
            _make_cat_compat(entry);
        }
    }
    Ok(Value::Array(arr))
}

/// `wp-includes/category.php::get_category( $category, $output = OBJECT, $filter = 'raw' )`.
pub fn get_category<C: QueryContext + EscapeContext>(
    ctx: &mut C,
    reg: &TaxonomyRegistry,
    category: &Value,
    output: Output,
    filter: &[u8],
) -> Result<Value, QueryError> {
    let mut cat = get_term(ctx, reg, category, b"category", output, filter)?;
    if is_wp_error(&cat) {
        return Ok(cat);
    }
    _make_cat_compat(&mut cat);
    Ok(cat)
}

fn php_urldecode(input: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len());
    let mut i = 0;
    while i < input.len() {
        if input[i] == b'+' {
            out.push(b' ');
            i += 1;
        } else if input[i] == b'%'
            && i + 2 < input.len()
            && let (Some(hi), Some(lo)) = (hex_val(input[i + 1]), hex_val(input[i + 2]))
        {
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(input[i]);
            i += 1;
        }
    }
    out
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn php_rawurlencode(input: &[u8]) -> Vec<u8> {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = Vec::with_capacity(input.len());
    for &b in input {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b);
        } else {
            out.push(b'%');
            out.push(HEX[(b >> 4) as usize]);
            out.push(HEX[(b & 0x0f) as usize]);
        }
    }
    out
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

fn php_basename(path: &[u8]) -> &[u8] {
    let trimmed = match path.iter().rposition(|&b| b != b'/') {
        Some(end) => &path[..=end],
        None => return b"",
    };
    match trimmed.iter().rposition(|&b| b == b'/') {
        Some(pos) => &trimmed[pos + 1..],
        None => trimmed,
    }
}

/// `wp-includes/category.php::get_category_by_path( $category_path, $full_match = true, $output = OBJECT )`.
pub fn get_category_by_path<C: QueryContext + EscapeContext>(
    ctx: &mut C,
    reg: &TaxonomyRegistry,
    category_path: &[u8],
    full_match: bool,
    output: Output,
) -> Result<Value, QueryError> {
    let mut path = php_rawurlencode(&php_urldecode(category_path));
    path = replace_bytes(&path, b"%2F", b"/");
    path = replace_bytes(&path, b"%20", b" ");

    let trimmed = {
        let start = path.iter().position(|&b| b != b'/').unwrap_or(path.len());
        let end = path
            .iter()
            .rposition(|&b| b != b'/')
            .map_or(start, |i| i + 1);
        &path[start..end]
    };
    let mut category_paths = Vec::with_capacity(1 + trimmed.len());
    category_paths.push(b'/');
    category_paths.extend_from_slice(trimmed);

    let leaf_path = sanitize_title_save(ctx, php_basename(&category_paths))?;
    let mut full_path = Vec::new();
    for part in category_paths.split(|&b| b == b'/') {
        if !part.is_empty() {
            full_path.push(b'/');
        }
        full_path.extend_from_slice(&sanitize_title_save(ctx, part)?);
    }

    let mut args = PhpArray::new();
    put(&mut args, "taxonomy", text("category"));
    put(&mut args, "get", text("all"));
    put(&mut args, "slug", Value::String(leaf_path.clone()));

    let categories = get_terms(ctx, reg, &Value::Array(args), &Value::String(Vec::new()))?;
    let Value::Array(cat_list) = categories else {
        return Ok(Value::Null);
    };
    if cat_list.iter().next().is_none() {
        return Ok(Value::Null);
    }

    for (_, category) in cat_list.iter() {
        let mut built_path = Vec::with_capacity(1 + leaf_path.len());
        built_path.push(b'/');
        built_path.extend_from_slice(&leaf_path);
        let mut cur = category.clone();
        loop {
            let (parent, term_id) = match &cur {
                Value::Object { properties, .. } => (
                    properties.get_bytes(b"parent").map_or(0, Value::to_int),
                    properties.get_bytes(b"term_id").map_or(0, Value::to_int),
                ),
                _ => (0, 0),
            };
            if parent == 0 || parent == term_id {
                break;
            }
            cur = get_term(
                ctx,
                reg,
                &Value::Int(parent),
                b"category",
                Output::Object,
                b"raw",
            )?;
            if is_wp_error(&cur) {
                return Ok(cur);
            }
            let slug = match &cur {
                Value::Object { properties, .. } => properties
                    .get_bytes(b"slug")
                    .map(Value::to_string_bytes)
                    .unwrap_or_default(),
                _ => Vec::new(),
            };
            let mut next = Vec::with_capacity(1 + slug.len() + built_path.len());
            next.push(b'/');
            next.extend_from_slice(&slug);
            next.extend_from_slice(&built_path);
            built_path = next;
        }
        if built_path == full_path {
            let term_id = match category {
                Value::Object { properties, .. } => {
                    properties.get_bytes(b"term_id").map_or(0, Value::to_int)
                }
                _ => 0,
            };
            let mut res = get_term(ctx, reg, &Value::Int(term_id), b"category", output, b"raw")?;
            _make_cat_compat(&mut res);
            return Ok(res);
        }
    }

    if !full_match && let Some((_, first)) = cat_list.iter().next() {
        let term_id = match first {
            Value::Object { properties, .. } => {
                properties.get_bytes(b"term_id").map_or(0, Value::to_int)
            }
            _ => 0,
        };
        let mut res = get_term(ctx, reg, &Value::Int(term_id), b"category", output, b"raw")?;
        _make_cat_compat(&mut res);
        return Ok(res);
    }

    Ok(Value::Null)
}

/// `wp-includes/category.php::get_category_by_slug( $slug )`.
pub fn get_category_by_slug<C: QueryContext + EscapeContext>(
    ctx: &mut C,
    reg: &TaxonomyRegistry,
    slug: &Value,
) -> Result<Value, QueryError> {
    let mut cat = get_term_by(ctx, reg, b"slug", slug, b"category", Output::Object, b"raw")?;
    if cat.to_bool() {
        _make_cat_compat(&mut cat);
    }
    Ok(cat)
}

/// `wp-includes/category.php::get_cat_ID( $cat_name )`.
pub fn get_cat_id<C: QueryContext + EscapeContext>(
    ctx: &mut C,
    reg: &TaxonomyRegistry,
    cat_name: &Value,
) -> Result<i64, QueryError> {
    let cat = get_term_by(
        ctx,
        reg,
        b"name",
        cat_name,
        b"category",
        Output::Object,
        b"raw",
    )?;
    if let Value::Object { properties, .. } = cat
        && let Some(id) = properties.get_bytes(b"term_id")
    {
        return Ok(id.to_int());
    }
    Ok(0)
}

/// `wp-includes/category.php::get_cat_name( $cat_id )`.
pub fn get_cat_name<C: QueryContext + EscapeContext>(
    ctx: &mut C,
    reg: &TaxonomyRegistry,
    cat_id: &Value,
) -> Result<Vec<u8>, QueryError> {
    let cat = get_term(
        ctx,
        reg,
        &Value::Int(cat_id.to_int()),
        b"category",
        Output::Object,
        b"raw",
    )?;
    if !cat.to_bool() || is_wp_error(&cat) {
        return Ok(Vec::new());
    }
    Ok(match cat {
        Value::Object { properties, .. } => properties
            .get_bytes(b"name")
            .map(Value::to_string_bytes)
            .unwrap_or_default(),
        _ => Vec::new(),
    })
}

/// `wp-includes/category.php::cat_is_ancestor_of( $cat1, $cat2 )`.
pub fn cat_is_ancestor_of<C: QueryContext + EscapeContext>(
    ctx: &mut C,
    reg: &TaxonomyRegistry,
    cat1: &Value,
    cat2: &Value,
) -> Result<bool, QueryError> {
    term_is_ancestor_of_db(ctx, reg, cat1, cat2, b"category")
}

/// DB-backed `term_is_ancestor_of( $term1, $term2, $taxonomy )`.
pub fn term_is_ancestor_of_db<C: QueryContext + EscapeContext>(
    ctx: &mut C,
    reg: &TaxonomyRegistry,
    term1: &Value,
    term2: &Value,
    taxonomy: &[u8],
) -> Result<bool, QueryError> {
    let t1 = if matches!(term1, Value::Object { .. }) {
        term1.clone()
    } else {
        get_term(ctx, reg, term1, taxonomy, Output::Object, b"raw")?
    };
    let t2 = if matches!(term2, Value::Object { .. }) {
        term2.clone()
    } else {
        get_term(ctx, reg, term2, taxonomy, Output::Object, b"raw")?
    };

    let (id1, id2, parent2) = match (&t1, &t2) {
        (Value::Object { properties: p1, .. }, Value::Object { properties: p2, .. })
            if !is_wp_error(&t1) && !is_wp_error(&t2) =>
        {
            (
                p1.get_bytes(b"term_id").map_or(0, Value::to_int),
                p2.get_bytes(b"term_id").map_or(0, Value::to_int),
                p2.get_bytes(b"parent").map_or(0, Value::to_int),
            )
        }
        _ => return Ok(false),
    };
    if id1 == 0 || id2 == 0 || parent2 == 0 {
        return Ok(false);
    }
    if parent2 == id1 {
        return Ok(true);
    }
    // Walk ancestors via DB/cache using model::term_is_ancestor_of logic.
    let mut cur_id = parent2;
    let mut visited = HashSet::new();
    visited.insert(id2);
    while cur_id > 0 && visited.insert(cur_id) {
        let cur = get_term(
            ctx,
            reg,
            &Value::Int(cur_id),
            taxonomy,
            Output::Object,
            b"raw",
        )?;
        let Value::Object { properties, .. } = cur else {
            break;
        };
        if is_wp_error(&Value::Object {
            class: String::new(),
            properties: properties.clone(),
        }) {
            break;
        }
        let parent = properties.get_bytes(b"parent").map_or(0, Value::to_int);
        if parent == id1 {
            return Ok(true);
        }
        if parent == 0 {
            break;
        }
        cur_id = parent;
    }
    let _ = TermNode {
        term_id: id1,
        parent: 0,
    };
    Ok(false)
}

/// `wp-includes/category.php::get_tags( $args = '' )`.
pub fn get_tags<C: QueryContext + EscapeContext>(
    ctx: &mut C,
    reg: &TaxonomyRegistry,
    args_in: &Value,
) -> Result<Value, QueryError> {
    let mut defaults = PhpArray::new();
    put(&mut defaults, "taxonomy", text("post_tag"));
    let args = wp_parse_args(ctx, args_in, &Value::Array(defaults));

    let tags = get_terms(
        ctx,
        reg,
        &Value::Array(args.clone()),
        &Value::String(Vec::new()),
    )?;
    if php_empty(&tags) {
        Ok(Value::Array(PhpArray::new()))
    } else {
        Ok(apply_filters(ctx, "get_tags", tags, &[Value::Array(args)]))
    }
}

/// `wp-includes/category.php::get_tag( $tag, $output = OBJECT, $filter = 'raw' )`.
pub fn get_tag<C: QueryContext + EscapeContext>(
    ctx: &mut C,
    reg: &TaxonomyRegistry,
    tag: &Value,
    output: Output,
    filter: &[u8],
) -> Result<Value, QueryError> {
    get_term(ctx, reg, tag, b"post_tag", output, filter)
}

/// `wp-includes/category.php::clean_category_cache( $id )`.
pub fn clean_category_cache<C: QueryContext + EscapeContext>(
    ctx: &mut C,
    reg: &TaxonomyRegistry,
    id: &Value,
) -> Result<(), QueryError> {
    clean_term_cache(ctx, reg, id, b"category", true, false)
}
