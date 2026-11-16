//! wp-includes/class-wp.php::parse_request, query_posts and handle_404 for a
//! plain-permalink site. Rewrite-rule matching is not ported: a configured
//! permalink structure is an explicit error.
use crate::wp_query::{WpQuery, post_field, queried_term_exists};
use crate::{QueryContext, QueryError, empty, get, int, key, php_string, text};
use wprs_hooks::{apply_filters, do_action};
use wprs_model::registry;
use wprs_php::{Key, PhpArray, Value};

pub const PUBLIC_QUERY_VARS: &[&str] = &[
    "m",
    "p",
    "posts",
    "w",
    "cat",
    "withcomments",
    "withoutcomments",
    "s",
    "search",
    "exact",
    "sentence",
    "calendar",
    "page",
    "paged",
    "more",
    "tb",
    "pb",
    "author",
    "order",
    "orderby",
    "year",
    "monthnum",
    "day",
    "hour",
    "minute",
    "second",
    "name",
    "category_name",
    "tag",
    "feed",
    "author_name",
    "pagename",
    "page_id",
    "error",
    "attachment",
    "attachment_id",
    "subpost",
    "subpost_id",
    "preview",
    "robots",
    "favicon",
    "taxonomy",
    "term",
    "cpage",
    "post_type",
    "embed",
    "post_format",
    "rest_route",
    "sitemap",
    "sitemap-subtype",
    "sitemap-stylesheet",
];
pub const PRIVATE_QUERY_VARS: &[&str] = &[
    "offset",
    "posts_per_page",
    "posts_per_archive_page",
    "showposts",
    "nopaging",
    "post_type",
    "post_status",
    "category__in",
    "category__not_in",
    "category__and",
    "tag__in",
    "tag__not_in",
    "tag__and",
    "tag_slug__in",
    "tag_slug__and",
    "tag_id",
    "post_mime_type",
    "perm",
    "comments_per_page",
    "post__in",
    "post__not_in",
    "post_parent",
    "post_parent__in",
    "post_parent__not_in",
    "title",
    "fields",
];

#[derive(Debug, Clone, Default)]
pub struct Wp {
    pub query_vars: PhpArray,
    pub query_string: String,
    /// The HTTP status handle_404 chose.
    pub status: u16,
}

/// The request's `$_GET`/`$_POST` superglobals as parsed by PHP.
pub struct Request<'a> {
    pub get: &'a PhpArray,
    pub post: &'a PhpArray,
}

fn string_cast(value: &Value) -> Result<Value, QueryError> {
    Ok(match value {
        Value::Array(list) => {
            let mut out = PhpArray::new();
            for (k, v) in list.iter() {
                let v = match v {
                    Value::Array(_) | Value::Object { .. } | Value::Null => v.clone(),
                    v => Value::String(php_string(Some(v))?),
                };
                out.insert(k.clone(), v);
            }
            Value::Array(out)
        }
        value => Value::String(php_string(Some(value))?),
    })
}

impl Wp {
    /// WP::parse_request with no extra query vars.
    pub fn parse_request<C: QueryContext>(
        &mut self,
        ctx: &mut C,
        request: &Request<'_>,
    ) -> Result<bool, QueryError> {
        if !apply_filters(ctx, "do_parse_request", Value::Bool(true), &[]).to_bool() {
            return Ok(false);
        }
        self.query_vars = PhpArray::new();
        let structure = wprs_options::get(ctx, "permalink_structure", None)?;
        if structure.to_bool() {
            return Err(QueryError::Unsupported("rewrite rule request matching"));
        }
        let mut list = PhpArray::new();
        for (i, name) in PUBLIC_QUERY_VARS.iter().enumerate() {
            list.insert(Key::Int(i as i64), text(name.as_bytes()));
        }
        let public: Vec<Vec<u8>> = match apply_filters(ctx, "query_vars", Value::Array(list), &[]) {
            Value::Array(list) => list
                .iter()
                .filter_map(|(_, v)| match v {
                    Value::String(s) => Some(s.clone()),
                    _ => None,
                })
                .collect(),
            _ => {
                return Err(QueryError::Unsupported(
                    "non-array query_vars filter result",
                ));
            }
        };
        let post_type_vars: Vec<(&str, &str)> = registry::POST_TYPES
            .iter()
            .filter(|t| registry::is_post_type_viewable(t))
            .filter_map(|t| t.query_var.map(|v| (v, t.name)))
            .collect();
        for var in &public {
            let name = Key::from_bytes(var.clone());
            let from_get = request.get.get(&name).filter(|v| !matches!(v, Value::Null));
            let from_post = request
                .post
                .get(&name)
                .filter(|v| !matches!(v, Value::Null));
            let value = match (from_get, from_post) {
                (Some(g), Some(p)) if g != p => {
                    return Err(QueryError::Die(
                        400,
                        "A variable mismatch has been detected.",
                    ));
                }
                (_, Some(p)) => Some(p.clone()),
                (Some(g), None) => Some(g.clone()),
                (None, None) => None,
            };
            let Some(value) = value else { continue };
            let value = if empty(Some(&value)) {
                value
            } else {
                string_cast(&value)?
            };
            let nonempty = !empty(Some(&value));
            self.query_vars.insert(name.clone(), value.clone());
            if nonempty
                && let Some((_, post_type)) = post_type_vars
                    .iter()
                    .find(|(v, _)| v.as_bytes() == var.as_slice())
            {
                self.query_vars
                    .insert(key("post_type"), text(post_type.as_bytes()));
                self.query_vars.insert(key("name"), value);
            }
        }
        for t in registry::TAXONOMIES {
            if let Some(var) = t.query_var
                && let Some(value) = self.query_vars.get(&key(var)).cloned()
            {
                match value {
                    Value::String(s) => {
                        let replaced: Vec<u8> = s
                            .iter()
                            .map(|c| if *c == b' ' { b'+' } else { *c })
                            .collect();
                        self.query_vars.insert(key(var), Value::String(replaced));
                    }
                    Value::Array(_) => {
                        return Err(QueryError::Unsupported("array taxonomy request variables"));
                    }
                    _ => {}
                }
            }
        }
        for t in registry::TAXONOMIES
            .iter()
            .filter(|t| !t.publicly_queryable)
        {
            if matches!(self.query_vars.get(&key("taxonomy")), Some(Value::String(s)) if s == t.name.as_bytes())
            {
                self.query_vars.remove(&key("taxonomy"));
                self.query_vars.remove(&key("term"));
            }
        }
        if let Some(post_type) = self.query_vars.get(&key("post_type")).cloned() {
            let queryable: Vec<&str> = registry::POST_TYPES
                .iter()
                .filter(|t| t.publicly_queryable)
                .map(|t| t.name)
                .collect();
            match post_type {
                Value::Array(_) => {
                    return Err(QueryError::Unsupported("array post_type request variables"));
                }
                Value::String(s) if queryable.iter().any(|q| q.as_bytes() == s.as_slice()) => {}
                _ => {
                    self.query_vars.remove(&key("post_type"));
                }
            }
        }
        // wp_resolve_numeric_slug_conflicts returns early without %postname%;
        // private query vars only come from extra query vars, which are absent.
        // post-formats.php::_post_format_request, the core `request` default.
        if let Some(format) = self.query_vars.get(&key("post_format")).cloned() {
            const SLUGS: &[&str] = &[
                "aside", "chat", "gallery", "link", "image", "quote", "status", "video", "audio",
            ];
            if let Value::String(slug) = &format
                && SLUGS.iter().any(|s| s.as_bytes() == slug.as_slice())
            {
                let value = [b"post-format-".as_slice(), slug].concat();
                self.query_vars
                    .insert(key("post_format"), Value::String(value));
            }
            let mut types = PhpArray::new();
            let object_types =
                registry::taxonomy(b"post_format").map_or(&[][..], |t| t.object_type);
            for (i, t) in object_types.iter().enumerate() {
                types.insert(Key::Int(i as i64), text(t.as_bytes()));
            }
            self.query_vars
                .insert(key("post_type"), Value::Array(types));
        }
        let vars = std::mem::take(&mut self.query_vars);
        self.query_vars = match apply_filters(ctx, "request", Value::Array(vars), &[]) {
            Value::Array(vars) => vars,
            _ => return Err(QueryError::Unsupported("non-array request filter result")),
        };
        do_action(ctx, "parse_request", &[]);
        Ok(true)
    }

    /// WP::build_query_string.
    pub fn build_query_string<C: QueryContext>(&mut self, ctx: &mut C) -> Result<(), QueryError> {
        let mut out = String::new();
        for (name, value) in self.query_vars.iter() {
            if matches!(value, Value::String(s) if s.is_empty()) {
                continue;
            }
            if !out.is_empty() {
                out.push('&');
            }
            if matches!(value, Value::Array(_) | Value::Object { .. } | Value::Null) {
                continue;
            }
            let name = match name {
                Key::String(s) => String::from_utf8_lossy(s).into_owned(),
                Key::Int(n) => n.to_string(),
            };
            out += &format!("{name}={}", rawurlencode(&php_string(Some(value))?));
        }
        if ctx.hooks().has("query_string", None, None).to_bool() {
            return Err(QueryError::Unsupported(
                "deprecated query_string filter adapters",
            ));
        }
        self.query_string = out;
        Ok(())
    }

    /// WP::query_posts.
    pub fn query_posts<C: QueryContext>(
        &mut self,
        ctx: &mut C,
        query: &mut WpQuery,
    ) -> Result<(), QueryError> {
        self.build_query_string(ctx)?;
        query.query(ctx, self.query_vars.clone())
    }

    /// WP::handle_404. Records the status handle_404 sends.
    pub fn handle_404<C: QueryContext>(
        &mut self,
        ctx: &mut C,
        query: &mut WpQuery,
    ) -> Result<(), QueryError> {
        if apply_filters(ctx, "pre_handle_404", Value::Bool(false), &[]) != Value::Bool(false) {
            return Ok(());
        }
        if query.flags.is_404 {
            return Ok(());
        }
        let f = query.flags;
        let mut set_404 = true;
        let stylesheet = query
            .vars
            .get(&key("sitemap-stylesheet"))
            .is_some_and(|v| !empty(Some(v)));
        if f.is_admin || f.is_robots || f.is_favicon || f.is_sitemap || stylesheet {
            set_404 = false;
        } else if !query.posts.is_empty() {
            let mut content_found = true;
            if f.is_singular && !empty(self.query_vars.get(&key("page"))) {
                let content = post_field(&query.posts[0], "post_content").unwrap_or_default();
                let next = b"<!--nextpage-->";
                let count = content.windows(next.len()).filter(|w| w == next).count();
                content_found = if count > 0 {
                    let page = php_string(self.query_vars.get(&key("page")))?;
                    let page: Vec<u8> = page.into_iter().filter(|c| *c != b'/').collect();
                    Value::String(page).to_int() <= count as i64 + 1
                } else {
                    false
                };
            }
            if f.is_posts_page && !empty(self.query_vars.get(&key("page"))) {
                content_found = false;
            }
            if content_found {
                set_404 = false;
            }
        } else if !f.is_paged {
            let author = get(&query.vars, "author");
            let author_ok = f.is_author
                && author.and_then(Value::numeric_value).is_some()
                && int(author) > 0
                && user_exists(ctx, int(author))?;
            let taxonomy_ok = (f.is_tag || f.is_category || f.is_tax || f.is_post_type_archive)
                && queried_term_exists(ctx, query)?;
            if author_ok || taxonomy_ok || f.is_home || f.is_search || f.is_feed {
                set_404 = false;
            }
        }
        if set_404 {
            let is_feed = query.flags.is_feed;
            let is_embed = query.flags.is_embed;
            query.flags = crate::wp_query::Flags {
                is_404: true,
                is_feed,
                is_embed,
                ..Default::default()
            };
            do_action(ctx, "set_404", &[]);
            self.status = 404;
        } else {
            self.status = 200;
        }
        Ok(())
    }
}

/// user.php::is_user_member_of_blog on a single site: the user exists.
fn user_exists<C: QueryContext>(ctx: &mut C, id: i64) -> Result<bool, QueryError> {
    let prefix = ctx.table_prefix();
    Ok(!ctx
        .query_column(&format!(
            "SELECT ID FROM {prefix}users WHERE ID = {id} LIMIT 1"
        ))?
        .is_empty())
}

/// PHP rawurlencode.
fn rawurlencode(bytes: &[u8]) -> String {
    let mut out = String::new();
    for &c in bytes {
        if c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(c));
        } else {
            out += &format!("%{c:02X}");
        }
    }
    out
}
