//! wp-includes/class-wp-tax-query.php for the first-order clauses WP_Query's
//! parse_tax_query builds (AND relation). Nested `tax_query` arrays and the
//! EXISTS operators are not ported.
use crate::{QueryContext, QueryError, quote, sql_text};
use wprs_model::registry;
use wprs_php::{PhpArray, Value};

#[derive(Debug, Clone, PartialEq)]
pub struct Clause {
    pub taxonomy: String,
    pub terms: Vec<Value>,
    pub field: String,
    pub operator: String,
    pub include_children: bool,
}
impl Clause {
    pub fn new(taxonomy: &str, terms: Vec<Value>) -> Self {
        Self {
            taxonomy: taxonomy.into(),
            terms,
            field: "term_id".into(),
            operator: "IN".into(),
            include_children: true,
        }
    }
    pub fn field(mut self, field: &str) -> Self {
        self.field = field.into();
        self
    }
    pub fn operator(mut self, operator: &str) -> Self {
        self.operator = operator.into();
        self
    }
    pub fn children(mut self, include: bool) -> Self {
        self.include_children = include;
        self
    }
}

#[derive(Debug, Clone, Default)]
pub struct TaxQuery {
    pub queries: Vec<Clause>,
    /// `queried_terms`: taxonomy => (terms, field), in clause order.
    pub queried_terms: Vec<(String, Vec<Value>, String)>,
}

pub struct Sql {
    pub join: String,
    pub where_: String,
}

impl TaxQuery {
    /// WP_Tax_Query::__construct / sanitize_query.
    pub fn new(queries: Vec<Clause>) -> Self {
        let mut queried_terms: Vec<(String, Vec<Value>, String)> = Vec::new();
        for clause in &queries {
            if !clause.taxonomy.is_empty() && clause.operator != "NOT IN" {
                if !queried_terms.iter().any(|(t, _, _)| *t == clause.taxonomy) {
                    queried_terms.push((clause.taxonomy.clone(), Vec::new(), String::new()));
                }
                let entry = queried_terms
                    .iter_mut()
                    .find(|(t, _, _)| *t == clause.taxonomy)
                    .expect("queried taxonomy");
                // The source only fills terms/field once per taxonomy.
                if !clause.terms.is_empty() && entry.1.is_empty() {
                    entry.1 = clause.terms.clone();
                }
                if !clause.field.is_empty() && entry.2.is_empty() {
                    entry.2 = clause.field.clone();
                }
            }
        }
        Self {
            queries,
            queried_terms,
        }
    }

    /// WP_Tax_Query::get_sql($primary_table, $primary_id_column).
    pub fn get_sql<C: QueryContext>(
        &self,
        ctx: &mut C,
        primary_table: &str,
        primary_id_column: &str,
    ) -> Result<Sql, QueryError> {
        let prefix = ctx.table_prefix();
        let relationships = format!("{prefix}term_relationships");
        let mut aliases = 0usize;
        let mut joins: Vec<String> = Vec::new();
        let mut wheres: Vec<String> = Vec::new();
        for clause in &self.queries {
            let (join, where_) = match clean(ctx, clause)? {
                None => (String::new(), "0 = 1".to_string()),
                Some(terms) => {
                    let operator = clause.operator.to_ascii_uppercase();
                    let list = terms.join(",");
                    match operator.as_str() {
                        "IN" if terms.is_empty() => (String::new(), "0 = 1".to_string()),
                        "IN" => {
                            let alias = if aliases == 0 {
                                relationships.clone()
                            } else {
                                format!("tt{aliases}")
                            };
                            let mut join = format!(" LEFT JOIN {relationships}");
                            if aliases > 0 {
                                join += &format!(" AS {alias}");
                            }
                            join += &format!(
                                " ON ({primary_table}.{primary_id_column} = {alias}.object_id)"
                            );
                            aliases += 1;
                            (
                                join,
                                format!("{alias}.term_taxonomy_id {operator} ({list})"),
                            )
                        }
                        "NOT IN" if terms.is_empty() => (String::new(), String::new()),
                        "NOT IN" => (
                            String::new(),
                            format!(
                                "{primary_table}.{primary_id_column} NOT IN (\n\t\t\t\tSELECT object_id\n\t\t\t\tFROM {relationships}\n\t\t\t\tWHERE term_taxonomy_id IN ({list})\n\t\t\t)"
                            ),
                        ),
                        "AND" if terms.is_empty() => (String::new(), String::new()),
                        "AND" => (
                            String::new(),
                            format!(
                                "(\n\t\t\t\tSELECT COUNT(1)\n\t\t\t\tFROM {relationships}\n\t\t\t\tWHERE term_taxonomy_id IN ({list})\n\t\t\t\tAND object_id = {primary_table}.{primary_id_column}\n\t\t\t) = {}",
                                terms.len()
                            ),
                        ),
                        _ => return Err(QueryError::Unsupported("EXISTS tax query operators")),
                    }
                }
            };
            joins.push(join);
            wheres.push(where_);
        }
        let joins: Vec<String> = joins.into_iter().filter(|j| !j.is_empty()).collect();
        let wheres: Vec<String> = wheres.into_iter().filter(|w| !w.is_empty()).collect();
        let mut unique: Vec<String> = Vec::new();
        for join in joins {
            if !unique.contains(&join) {
                unique.push(join);
            }
        }
        let where_ = if wheres.is_empty() {
            String::new()
        } else {
            format!(" AND ( \n  {}\n)", wheres.join(" \n  AND \n  "))
        };
        Ok(Sql {
            join: unique.join(" "),
            where_,
        })
    }
}

fn term_text(value: &Value) -> Result<Vec<u8>, QueryError> {
    match value {
        Value::String(s) => Ok(s.clone()),
        Value::Int(n) => Ok(n.to_string().into_bytes()),
        _ => Err(QueryError::Unsupported("non-scalar tax query terms")),
    }
}

/// functions.php::wp_parse_id_list.
pub(crate) fn parse_id_list(terms: &[Value]) -> Vec<i64> {
    let mut out: Vec<i64> = Vec::new();
    for term in terms {
        let id = term.to_int().unsigned_abs().min(i64::MAX as u64) as i64;
        if !out.contains(&id) {
            out.push(id);
        }
    }
    out
}

/// WP_Tax_Query::clean_query, returning term_taxonomy_ids, or None for the
/// WP_Error (no results) cases.
fn clean<C: QueryContext>(ctx: &mut C, clause: &Clause) -> Result<Option<Vec<String>>, QueryError> {
    let Some(taxonomy) = registry::taxonomy(clause.taxonomy.as_bytes()) else {
        if clause.taxonomy.is_empty() && clause.field == "term_taxonomy_id" {
            return Err(QueryError::Unsupported(
                "taxonomy-less term_taxonomy_id clauses",
            ));
        }
        return Ok(None);
    };
    let mut field = clause.field.clone();
    let mut terms: Vec<Value> = if field == "slug" || field == "name" {
        let mut unique: Vec<Value> = Vec::new();
        for term in &clause.terms {
            if !unique.contains(term) {
                unique.push(term.clone());
            }
        }
        unique
    } else {
        parse_id_list(&clause.terms)
            .into_iter()
            .map(Value::Int)
            .collect()
    };
    if taxonomy.hierarchical && clause.include_children {
        let Some(ids) = transform(
            ctx,
            taxonomy,
            &mut terms,
            &mut field,
            "term_id",
            &clause.operator,
        )?
        else {
            return Ok(None);
        };
        let hierarchy = term_hierarchy(ctx, taxonomy)?;
        let mut children: Vec<Value> = Vec::new();
        for term in ids {
            children.extend(term_children(&hierarchy, term).into_iter().map(Value::Int));
            children.push(Value::Int(term));
        }
        terms = children;
    }
    Ok(transform(
        ctx,
        taxonomy,
        &mut terms,
        &mut field,
        "term_taxonomy_id",
        &clause.operator,
    )?
    .map(|ids| ids.into_iter().map(|id| id.to_string()).collect()))
}

/// WP_Tax_Query::transform_query via the WP_Term_Query SQL it issues
/// (`get => all`, `orderby => none`), returning integer IDs.
fn transform<C: QueryContext>(
    ctx: &mut C,
    taxonomy: &registry::Taxonomy,
    terms: &mut Vec<Value>,
    field: &mut String,
    resulting: &str,
    operator: &str,
) -> Result<Option<Vec<i64>>, QueryError> {
    let ids = |terms: &[Value]| terms.iter().map(Value::to_int).collect::<Vec<_>>();
    if terms.is_empty() || field == resulting {
        return Ok(Some(ids(terms)));
    }
    let filtered: Vec<Value> = terms.iter().filter(|t| t.to_bool()).cloned().collect();
    if filtered.is_empty() {
        terms.clear();
        *field = resulting.into();
        return Ok(Some(Vec::new()));
    }
    let condition = match field.as_str() {
        "slug" => {
            let mut slugs = Vec::new();
            for term in &filtered {
                let slug = wprs_formatting::slug::sanitize_title::<_, std::convert::Infallible>(
                    ctx,
                    &term_text(term)?,
                    b"",
                )?;
                slugs.push(sql_text(&wprs_db::esc_sql(&slug))?);
            }
            format!("t.slug IN ('{}')", slugs.join("', '"))
        }
        "term_taxonomy_id" => format!(
            "tt.term_taxonomy_id IN ({})",
            parse_id_list(&filtered)
                .iter()
                .map(i64::to_string)
                .collect::<Vec<_>>()
                .join(",")
        ),
        "name" => return Err(QueryError::Unsupported("tax query by term name")),
        _ => format!(
            "t.term_id IN ( {} )",
            parse_id_list(&filtered)
                .iter()
                .map(i64::to_string)
                .collect::<Vec<_>>()
                .join(",")
        ),
    };
    let prefix = ctx.table_prefix();
    let mut sql = format!(
        "SELECT  t.*, tt.* FROM {prefix}terms AS t  INNER JOIN {prefix}term_taxonomy AS tt ON t.term_id = tt.term_id WHERE tt.taxonomy IN ({}) AND {condition}",
        quote(taxonomy.name.as_bytes())?
    );
    if !taxonomy.hierarchical {
        sql += &format!(" LIMIT {}", filtered.len());
    }
    let rows = ctx.query_rows(&sql)?;
    if operator == "AND" && rows.len() < terms.len() {
        return Ok(None);
    }
    let column = if resulting == "term_id" {
        "term_id"
    } else {
        "term_taxonomy_id"
    };
    let mut out = Vec::new();
    for row in rows {
        // t.* and tt.* both carry term_id; the later tt column wins, as in PHP.
        let value = row
            .iter()
            .rev()
            .find(|(name, _)| name == column)
            .and_then(|(_, value)| value.clone())
            .ok_or(QueryError::Database)?;
        out.push(Value::String(value).to_int());
    }
    *terms = out.iter().copied().map(Value::Int).collect();
    *field = resulting.into();
    Ok(Some(out))
}

/// taxonomy.php::_get_term_hierarchy: the `{taxonomy}_children` option,
/// rebuilt from term parents and saved when absent.
fn term_hierarchy<C: QueryContext>(
    ctx: &mut C,
    taxonomy: &registry::Taxonomy,
) -> Result<Vec<(i64, Vec<i64>)>, QueryError> {
    let option = format!("{}_children", taxonomy.name);
    let parse = |array: &PhpArray| {
        array
            .iter()
            .map(|(parent, children)| {
                let parent = match parent {
                    wprs_php::Key::Int(n) => *n,
                    wprs_php::Key::String(s) => Value::String(s.clone()).to_int(),
                };
                let children = match children {
                    Value::Array(list) => list.iter().map(|(_, v)| v.to_int()).collect(),
                    _ => Vec::new(),
                };
                (parent, children)
            })
            .collect::<Vec<_>>()
    };
    if let Value::Array(children) = wprs_options::get(ctx, &option, None)? {
        return Ok(parse(&children));
    }
    let prefix = ctx.table_prefix();
    let rows = ctx.query_rows(&format!(
        "SELECT  t.term_id, tt.parent FROM {prefix}terms AS t  INNER JOIN {prefix}term_taxonomy AS tt ON t.term_id = tt.term_id WHERE tt.taxonomy IN ({}) ORDER BY t.term_id ASC",
        quote(taxonomy.name.as_bytes())?
    ))?;
    let mut children = PhpArray::new();
    for row in rows {
        let value = |name: &str| {
            row.iter()
                .find(|(n, _)| n == name)
                .and_then(|(_, v)| v.clone())
                .map_or(0, |v| Value::String(v).to_int())
        };
        let (term_id, parent) = (value("term_id"), value("parent"));
        if parent > 0 {
            let entry = children.get_mut(&wprs_php::Key::Int(parent));
            match entry {
                Some(Value::Array(list)) => {
                    let next = list.iter().count() as i64;
                    list.insert(wprs_php::Key::Int(next), Value::Int(term_id));
                }
                _ => {
                    let mut list = PhpArray::new();
                    list.insert(wprs_php::Key::Int(0), Value::Int(term_id));
                    children.insert(wprs_php::Key::Int(parent), Value::Array(list));
                }
            }
        }
    }
    wprs_options::update(ctx, &option, Value::Array(children.clone()), &Value::Null)?;
    Ok(parse(&children))
}

/// taxonomy.php::get_term_children.
fn term_children(hierarchy: &[(i64, Vec<i64>)], term: i64) -> Vec<i64> {
    let Some((_, direct)) = hierarchy.iter().find(|(parent, _)| *parent == term) else {
        return Vec::new();
    };
    let mut children = direct.clone();
    for &child in direct {
        if child == term {
            continue;
        }
        if hierarchy.iter().any(|(parent, _)| *parent == child) {
            children.extend(term_children(hierarchy, child));
        }
    }
    children
}
