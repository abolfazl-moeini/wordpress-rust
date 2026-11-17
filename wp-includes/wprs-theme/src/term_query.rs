//! The WP_Term_Query::get_terms() branches used by the widget blocks: one
//! registered taxonomy, `fields => all`, orderby name/count, `hide_empty`,
//! `hierarchical`, `parent` and `number`, without search, meta, include,
//! exclude or child_of arguments. Query filter callbacks refuse.
use crate::widgets::{require_unhooked, unsupported};
use crate::{ThemeContext, ThemeError};
use wprs_feeds::content::field;
use wprs_php::{Key, PhpArray, Value};
use wprs_query::Row;

pub(crate) struct TermArgs<'a> {
    pub taxonomy: &'a str,
    /// `name` or `count`.
    pub orderby: &'a str,
    pub order: &'a str,
    pub hide_empty: bool,
    pub hierarchical: bool,
    /// `''` when None.
    pub parent: Option<i64>,
    /// 0 for no limit.
    pub number: i64,
}

fn int(row: &Row, name: &str) -> i64 {
    Value::String(field(row, name)).to_int()
}

/// _get_term_hierarchy(): the `{$taxonomy}_children` option, rebuilt and
/// stored when it is not an array.
fn term_hierarchy<C: ThemeContext>(
    ctx: &mut C,
    taxonomy: &str,
) -> Result<Vec<(i64, Vec<i64>)>, ThemeError> {
    let name = format!("{taxonomy}_children");
    let mut out: Vec<(i64, Vec<i64>)> = Vec::new();
    if let Value::Array(stored) = wprs_options::get(ctx, &name, None)? {
        for (parent, children) in stored.iter() {
            let parent = match parent {
                Key::Int(i) => *i,
                Key::String(s) => Value::String(s.clone()).to_int(),
            };
            let children = match children {
                Value::Array(list) => list.iter().map(|(_, v)| v.to_int()).collect(),
                _ => Vec::new(),
            };
            out.push((parent, children));
        }
        return Ok(out);
    }
    let prefix = ctx.table_prefix();
    let rows = ctx.query_rows(&format!(
        "SELECT t.term_id, tt.parent FROM {prefix}terms AS t INNER JOIN {prefix}term_taxonomy AS tt ON t.term_id = tt.term_id WHERE tt.taxonomy IN ('{taxonomy}') ORDER BY t.term_id ASC"
    ))?;
    for row in rows {
        let (id, parent) = (int(&row, "term_id"), int(&row, "parent"));
        if parent > 0 {
            match out.iter_mut().find(|(p, _)| *p == parent) {
                Some((_, children)) => children.push(id),
                None => out.push((parent, vec![id])),
            }
        }
    }
    let mut stored = PhpArray::new();
    for (parent, children) in &out {
        let mut list = PhpArray::new();
        for (i, child) in children.iter().enumerate() {
            list.insert(Key::Int(i as i64), Value::Int(*child));
        }
        stored.insert(Key::Int(*parent), Value::Array(list));
    }
    wprs_options::update(ctx, &name, Value::Array(stored), &Value::Null)?;
    Ok(out)
}

/// get_term_children(): every descendant, depth first as PHP collects them.
fn descendants(hierarchy: &[(i64, Vec<i64>)], term: i64, seen: &mut Vec<i64>) -> Vec<i64> {
    let mut out = Vec::new();
    let Some((_, children)) = hierarchy.iter().find(|(p, _)| *p == term) else {
        return out;
    };
    for child in children {
        if *child == term || seen.contains(child) {
            continue;
        }
        seen.push(*child);
        out.push(*child);
        if hierarchy.iter().any(|(p, _)| p == child) {
            out.extend(descendants(hierarchy, *child, seen));
        }
    }
    out
}

/// get_terms( $args ): full term rows (t.*, tt.*) in query order.
pub(crate) fn get_terms<C: ThemeContext>(
    ctx: &mut C,
    args: &TermArgs,
) -> Result<Vec<Row>, ThemeError> {
    require_unhooked(
        ctx,
        &[
            "get_terms_defaults",
            "get_terms_args",
            "pre_get_terms",
            "list_terms_exclusions",
            "get_terms_fields",
            "terms_clauses",
            "terms_pre_query",
            "get_terms_orderby",
            "get_terms",
            "get_term",
        ],
    )?;
    let Some(taxonomy) = wprs_model::registry::taxonomy(args.taxonomy.as_bytes()) else {
        return Ok(Vec::new());
    };
    if !taxonomy
        .name
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return unsupported("taxonomy name quoting");
    }
    let hierarchical = args.hierarchical && taxonomy.hierarchical;
    let mut wheres = vec![format!("tt.taxonomy IN ('{}')", taxonomy.name)];
    if let Some(parent) = args.parent {
        wheres.push(format!("tt.parent = '{parent}'"));
    }
    if args.hide_empty && !hierarchical {
        wheres.push("tt.count > 0".into());
    }
    let orderby = match args.orderby {
        "name" => "t.name",
        "count" => "tt.count",
        _ => return unsupported("term query orderby"),
    };
    let order = if args.order.eq_ignore_ascii_case("DESC") {
        "DESC"
    } else {
        "ASC"
    };
    let limits = if args.number > 0 && !hierarchical && args.parent.is_none() {
        format!("LIMIT {}", args.number)
    } else {
        String::new()
    };
    let prefix = ctx.table_prefix();
    let sql = format!(
        "SELECT  t.term_id FROM {prefix}terms AS t  INNER JOIN {prefix}term_taxonomy AS tt ON t.term_id = tt.term_id WHERE {} ORDER BY {orderby} {order} {limits}",
        wheres.join(" AND ")
    );
    let ids: Vec<i64> = ctx
        .query_column(&sql)?
        .into_iter()
        .map(|id| Value::String(id).to_int())
        .collect();
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let list = ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
    let rows = ctx.query_rows(&format!(
        "SELECT t.*, tt.* FROM {prefix}terms AS t INNER JOIN {prefix}term_taxonomy AS tt ON t.term_id = tt.term_id WHERE t.term_id IN ({list}) AND tt.taxonomy = '{}'",
        taxonomy.name
    ))?;
    let mut terms: Vec<Row> = ids
        .iter()
        .filter_map(|id| rows.iter().find(|row| int(row, "term_id") == *id).cloned())
        .collect();
    if hierarchical && args.hide_empty {
        let hierarchy = term_hierarchy(ctx, taxonomy.name)?;
        let counts: Vec<(i64, i64)> = if hierarchy.is_empty() {
            Vec::new()
        } else {
            ctx.query_rows(&format!(
                "SELECT tt.term_id, tt.count FROM {prefix}term_taxonomy AS tt WHERE tt.taxonomy = '{}'",
                taxonomy.name
            ))?
            .iter()
            .map(|row| (int(row, "term_id"), int(row, "count")))
            .collect()
        };
        terms.retain(|term| {
            if int(term, "count") != 0 {
                return true;
            }
            let id = int(term, "term_id");
            descendants(&hierarchy, id, &mut vec![id])
                .iter()
                .any(|child| counts.iter().any(|(c, n)| c == child && *n != 0))
        });
    }
    if hierarchical && args.number > 0 {
        terms.truncate(usize::try_from(args.number).unwrap_or(usize::MAX));
    }
    Ok(terms)
}
