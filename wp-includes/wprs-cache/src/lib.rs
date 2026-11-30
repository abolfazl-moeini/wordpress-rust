#![forbid(unsafe_code)]
//! Request-local reference object cache. A process-wide persistent backend and
//! its invalidation policy are a separate layer, not implicit in this cache.

pub mod cache_compat;

use std::{
    collections::{HashMap, HashSet},
    error::Error,
    fmt,
    sync::LazyLock,
};
use wprs_php::{Key, PhpArray, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidKey;
impl fmt::Display for InvalidKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .write_str("Cache key must be an integer or a nonempty, non-whitespace byte string")
    }
}
impl Error for InvalidKey {}

#[derive(Clone, Debug, PartialEq)]
pub struct Lookup {
    pub value: Value,
    pub found: bool,
}

pub type CachedRow = Vec<(String, Option<Vec<u8>>)>;
pub type MetaEntry = (Vec<u8>, Vec<u8>);
pub type MetaEntries = Vec<MetaEntry>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MetaGroup {
    Post,
    Comment,
    Term,
    User,
}

impl MetaGroup {
    pub fn cache_group(self) -> &'static [u8] {
        match self {
            Self::Post => b"post_meta",
            Self::Comment => b"comment_meta",
            Self::Term => b"term_meta",
            Self::User => b"user_meta",
        }
    }

    pub fn from_group(group: &[u8]) -> Option<Self> {
        match group {
            b"post_meta" => Some(Self::Post),
            b"comment_meta" => Some(Self::Comment),
            b"term_meta" => Some(Self::Term),
            b"user_meta" => Some(Self::User),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub enum CommentQueryCacheEntry {
    Count(i64),
    Rows(Vec<CachedRow>),
}

#[derive(Clone, Debug)]
pub struct ObjectTermCacheEntry {
    pub term_ids: Vec<i64>,
}

#[derive(Default)]
pub struct ObjectCache {
    groups: HashMap<Key, HashMap<Key, Value>>,
    global_groups: HashSet<Key>,
    numeric_global_count: i64,
    multisite: bool,
    blog_id: i64,
    suspended_additions: bool,
    last_changed: HashMap<Key, u64>,
    last_changed_seq: u64,
    comments: HashMap<i64, CachedRow>,
    comment_queries: HashMap<String, (u64, CommentQueryCacheEntry)>,
    posts: HashMap<i64, CachedRow>,
    post_queries: HashMap<String, (Vec<u64>, Vec<CachedRow>)>,
    meta: HashMap<(MetaGroup, i64), MetaEntries>,
    terms: HashMap<i64, CachedRow>,
    term_queries: HashMap<String, (u64, Vec<CachedRow>)>,
    object_terms: HashMap<(String, i64), ObjectTermCacheEntry>,
    users: HashMap<i64, CachedRow>,
    user_by_login: HashMap<Vec<u8>, i64>,
    pub hits: u64,
    pub misses: u64,
    options_version: u64,
}

fn raw_group(group: &[u8]) -> Key {
    Key::from_bytes(group.to_vec())
}
fn normalized_group(group: &[u8]) -> Key {
    raw_group(if group.is_empty() || group == b"0" {
        b"default"
    } else {
        group
    })
}
fn key_value(key: &Key) -> Value {
    match key {
        Key::Int(key) => Value::Int(*key),
        Key::String(key) => Value::String(key.clone()),
    }
}

impl ObjectCache {
    /// wp-includes/class-wp-object-cache.php::__construct.
    pub fn new(multisite: bool, blog_id: i64) -> Self {
        Self {
            multisite,
            blog_id,
            ..Self::default()
        }
    }
    /// wp-includes/class-wp-object-cache.php::is_valid_key. Invalid inputs return
    /// an explicit error for the eventual wp_cache_* wrapper's diagnostic hook.
    fn key(&self, value: &Value, group: &Key) -> Result<Key, InvalidKey> {
        let key = match value {
            Value::Int(value) => Key::Int(*value),
            Value::String(bytes) if bytes.iter().any(|b| !b" \t\n\r\x0b\0".contains(b)) => {
                Key::from_bytes(bytes.clone())
            }
            _ => return Err(InvalidKey),
        };
        if self.multisite && !self.global_groups.contains(group) {
            let mut prefix = format!("{}:", self.blog_id).into_bytes();
            match key {
                Key::Int(key) => prefix.extend_from_slice(key.to_string().as_bytes()),
                Key::String(bytes) => prefix.extend_from_slice(&bytes),
            }
            Ok(Key::String(prefix))
        } else {
            Ok(key)
        }
    }

    /// wp-includes/class-wp-object-cache.php::set. expire is intentionally unused
    /// by the reference's request-local cache; all data ends with its Ctx.
    pub fn set(
        &mut self,
        key: &Value,
        data: Value,
        group: &[u8],
        _expire: i64,
    ) -> Result<bool, InvalidKey> {
        let is_options = group == b"options";
        let group = normalized_group(group);
        let key = self.key(key, &group)?;
        self.groups.entry(group).or_default().insert(key, data);
        if is_options {
            self.options_version = self.options_version.wrapping_add(1);
        }
        Ok(true)
    }
    /// wp-includes/class-wp-object-cache.php::add.
    pub fn add(
        &mut self,
        key: &Value,
        data: Value,
        group: &[u8],
        expire: i64,
    ) -> Result<bool, InvalidKey> {
        if self.suspended_additions {
            return Ok(false);
        }
        let normalized = normalized_group(group);
        let id = self.key(key, &normalized)?;
        if self
            .groups
            .get(&normalized)
            .is_some_and(|values| values.contains_key(&id))
        {
            return Ok(false);
        }
        self.set(key, data, group, expire)
    }
    /// wp-includes/class-wp-object-cache.php::replace.
    pub fn replace(
        &mut self,
        key: &Value,
        data: Value,
        group: &[u8],
        expire: i64,
    ) -> Result<bool, InvalidKey> {
        let normalized = normalized_group(group);
        let id = self.key(key, &normalized)?;
        if !self
            .groups
            .get(&normalized)
            .is_some_and(|values| values.contains_key(&id))
        {
            return Ok(false);
        }
        self.set(key, data, group, expire)
    }
    /// wp-includes/class-wp-object-cache.php::get. force is ignored by the local
    /// reference implementation. Null and false are valid, found cache entries.
    pub fn get(&mut self, key: &Value, group: &[u8], force: bool) -> Result<Lookup, InvalidKey> {
        Ok(match self.get_ref(key, group, force)? {
            Some(value) => Lookup {
                value: value.clone(),
                found: true,
            },
            None => Lookup {
                value: Value::Bool(false),
                found: false,
            },
        })
    }

    /// Borrow a cached value with the same hit/miss accounting as `get`.
    pub fn get_ref(
        &mut self,
        key: &Value,
        group: &[u8],
        _force: bool,
    ) -> Result<Option<&Value>, InvalidKey> {
        let group = normalized_group(group);
        let key = self.key(key, &group)?;
        let value = self.groups.get(&group).and_then(|group| group.get(&key));
        if value.is_some() {
            self.hits += 1;
        } else {
            self.misses += 1;
        }
        Ok(value)
    }
    /// Monotonic counter incremented whenever the `options` cache group may change.
    pub fn options_version(&self) -> u64 {
        self.options_version
    }

    /// Borrow cached `alloptions` from the `options` group without allocating keys.
    pub fn get_alloptions_ref(&mut self, force: bool) -> Option<&Value> {
        static OPTIONS_GROUP: LazyLock<Key> = LazyLock::new(|| Key::String(b"options".to_vec()));
        static ALLOPTIONS_KEY: LazyLock<Key> =
            LazyLock::new(|| Key::String(b"alloptions".to_vec()));
        if self.multisite && !self.global_groups.contains(&OPTIONS_GROUP) {
            return self
                .get_ref(&Value::String(b"alloptions".to_vec()), b"options", force)
                .ok()
                .flatten();
        }
        let value = self
            .groups
            .get(&OPTIONS_GROUP)
            .and_then(|group| group.get(&ALLOPTIONS_KEY));
        if value.is_some() {
            self.hits += 1;
        } else {
            self.misses += 1;
        }
        value
    }

    /// wp-includes/class-wp-object-cache.php::delete.
    pub fn delete(&mut self, key: &Value, group: &[u8]) -> Result<bool, InvalidKey> {
        let is_options = group == b"options";
        let normalized = normalized_group(group);
        let id = self.key(key, &normalized)?;
        if let Key::Int(numeric_id) = id {
            match group {
                b"comment" => {
                    self.comments.remove(&numeric_id);
                }
                b"posts" => {
                    self.posts.remove(&numeric_id);
                }
                b"terms" => {
                    self.terms.remove(&numeric_id);
                }
                b"users" => {
                    self.users.remove(&numeric_id);
                }
                _ => {
                    if let Some(meta_group) = MetaGroup::from_group(group) {
                        self.meta.remove(&(meta_group, numeric_id));
                    }
                }
            }
        }
        let removed = self
            .groups
            .get_mut(&normalized)
            .and_then(|group| group.remove(&id))
            .is_some();
        if removed && is_options {
            self.options_version = self.options_version.wrapping_add(1);
        }
        Ok(removed)
    }
    /// wp-includes/class-wp-object-cache.php::incr and decr, including PHP
    /// numeric-string arithmetic, integer overflow promotion and zero clamping.
    pub fn adjust(
        &mut self,
        key: &Value,
        offset: &Value,
        group: &[u8],
        subtract: bool,
    ) -> Result<Value, InvalidKey> {
        if group == b"options" {
            self.options_version = self.options_version.wrapping_add(1);
        }
        let group = normalized_group(group);
        let key = self.key(key, &group)?;
        let Some(value) = self
            .groups
            .get_mut(&group)
            .and_then(|group| group.get_mut(&key))
        else {
            return Ok(Value::Bool(false));
        };
        let number = value.numeric_value().unwrap_or(Value::Int(0));
        let offset = offset.to_int();
        let result = match number {
            Value::Int(value) => {
                let integer = if subtract {
                    value.checked_sub(offset)
                } else {
                    value.checked_add(offset)
                };
                integer.map(Value::Int).unwrap_or_else(|| {
                    Value::Float(if subtract {
                        value as f64 - offset as f64
                    } else {
                        value as f64 + offset as f64
                    })
                })
            }
            Value::Float(value) => Value::Float(if subtract {
                value - offset as f64
            } else {
                value + offset as f64
            }),
            _ => unreachable!("numeric_value returns only numbers"),
        };
        *value = match result {
            Value::Int(number) if number < 0 => Value::Int(0),
            Value::Float(number) if number < 0.0 => Value::Int(0),
            result => result,
        };
        Ok(value.clone())
    }
    /// wp-includes/class-wp-object-cache.php::set_multiple / add_multiple.
    pub fn write_multiple(
        &mut self,
        data: &PhpArray,
        group: &[u8],
        expire: i64,
        add_only: bool,
    ) -> Result<PhpArray, InvalidKey> {
        let mut results = PhpArray::new();
        for (key, value) in data.iter() {
            let success = if add_only {
                self.add(&key_value(key), value.clone(), group, expire)?
            } else {
                self.set(&key_value(key), value.clone(), group, expire)?
            };
            results.insert(key.clone(), Value::Bool(success));
        }
        Ok(results)
    }
    /// wp-includes/class-wp-object-cache.php::get_multiple / delete_multiple.
    pub fn read_multiple(
        &mut self,
        keys: &[Value],
        group: &[u8],
        delete: bool,
    ) -> Result<PhpArray, InvalidKey> {
        let mut results = PhpArray::new();
        for key in keys {
            let result = if delete {
                Value::Bool(self.delete(key, group)?)
            } else {
                self.get(key, group, false)?.value
            };
            let key = match key {
                Value::Int(key) => Key::Int(*key),
                Value::String(bytes) => Key::from_bytes(bytes.clone()),
                _ => return Err(InvalidKey),
            };
            results.insert(key, result);
        }
        Ok(results)
    }
    /// wp-includes/class-wp-object-cache.php::flush; cache.php::wp_cache_flush_runtime.
    pub fn flush(&mut self) -> bool {
        self.options_version = self.options_version.wrapping_add(1);
        self.groups.clear();
        self.last_changed.clear();
        self.comments.clear();
        self.comment_queries.clear();
        self.posts.clear();
        self.post_queries.clear();
        self.meta.clear();
        self.terms.clear();
        self.term_queries.clear();
        self.object_terms.clear();
        self.users.clear();
        self.user_by_login.clear();
        true
    }
    /// wp-includes/class-wp-object-cache.php::flush_group. Unlike get/set, this
    /// operation deliberately does not normalize an empty group to 'default'.
    pub fn flush_group(&mut self, group: &[u8]) -> bool {
        if group == b"options" {
            self.options_version = self.options_version.wrapping_add(1);
        }
        let raw = raw_group(group);
        self.groups.remove(&raw);
        self.last_changed.remove(&raw);
        match group {
            b"comment" => self.comments.clear(),
            b"comment-queries" => self.comment_queries.clear(),
            b"posts" => self.posts.clear(),
            b"post-queries" => self.post_queries.clear(),
            b"terms" => self.terms.clear(),
            b"term-queries" => self.term_queries.clear(),
            b"users" => {
                self.users.clear();
                self.user_by_login.clear();
            }
            _ => {
                if let Some(meta_group) = MetaGroup::from_group(group) {
                    self.meta.retain(|(g, _), _| *g != meta_group);
                } else if let Some(tax) = group.strip_suffix(b"_relationships")
                    && let Ok(tax) = std::str::from_utf8(tax)
                {
                    self.object_terms.retain(|(t, _), _| t != tax);
                }
            }
        }
        true
    }
    /// wp-includes/class-wp-object-cache.php::add_global_groups, preserving PHP
    /// array_merge's numeric-key renumbering rather than treating all names alike.
    pub fn add_global_groups(&mut self, groups: &[Vec<u8>]) {
        let groups: HashSet<Key> = groups.iter().map(|group| raw_group(group)).collect();
        for group in groups {
            match group {
                Key::Int(_) => {
                    self.global_groups
                        .insert(Key::Int(self.numeric_global_count));
                    self.numeric_global_count += 1;
                }
                group => {
                    self.global_groups.insert(group);
                }
            }
        }
    }
    /// wp-includes/class-wp-object-cache.php::switch_to_blog.
    pub fn switch_to_blog(&mut self, blog_id: i64) {
        self.options_version = self.options_version.wrapping_add(1);
        self.blog_id = blog_id;
    }
    /// wp-includes/functions.php::wp_suspend_cache_addition. Only bool values
    /// update the setting; all others query the current request-owned flag.
    pub fn suspend_additions(&mut self, value: &Value) -> bool {
        if let Value::Bool(value) = value {
            self.suspended_additions = *value;
        }
        self.suspended_additions
    }
    /// wp-includes/cache.php::wp_cache_supports for this local backend.
    pub fn supports(feature: &str) -> bool {
        matches!(
            feature,
            "add_multiple"
                | "set_multiple"
                | "get_multiple"
                | "delete_multiple"
                | "flush_runtime"
                | "flush_group"
        )
    }

    /// wp-includes/functions.php::wp_cache_get_last_changed.
    /// Uses a monotonic sequence token so two changes within the same
    /// microsecond always yield distinct salts.
    pub fn get_last_changed(&mut self, group: &[u8]) -> u64 {
        let key = normalized_group(group);
        if let Some(&token) = self.last_changed.get(&key) {
            return token;
        }
        self.set_last_changed(group)
    }

    /// wp-includes/functions.php::wp_cache_set_last_changed.
    pub fn set_last_changed(&mut self, group: &[u8]) -> u64 {
        self.last_changed_seq = self.last_changed_seq.saturating_add(1);
        let token = self.last_changed_seq;
        let normalized = normalized_group(group);
        self.last_changed.insert(normalized, token);
        let _ = self.set(
            &Value::String(b"last_changed".to_vec()),
            Value::String(format!("0.{token:08} {token}").into_bytes()),
            group,
            0,
        );
        token
    }

    /// wp-includes/cache.php::wp_cache_get_salted.
    pub fn get_salted(
        &mut self,
        key: &Value,
        group: &[u8],
        salt: &[u64],
    ) -> Result<Option<Value>, InvalidKey> {
        let lookup = self.get(key, group, false)?;
        if !lookup.found {
            return Ok(None);
        }
        let expected: Vec<u8> = salt
            .iter()
            .map(u64::to_string)
            .collect::<Vec<_>>()
            .join(":")
            .into_bytes();
        if let Value::Array(arr) = lookup.value
            && let Some(Value::String(stored_salt)) = arr.get(&Key::from_bytes(b"salt".to_vec()))
            && stored_salt == &expected
            && let Some(data) = arr.get(&Key::from_bytes(b"data".to_vec()))
        {
            return Ok(Some(data.clone()));
        }
        Ok(None)
    }

    /// wp-includes/cache.php::wp_cache_set_salted.
    pub fn set_salted(
        &mut self,
        key: &Value,
        data: Value,
        group: &[u8],
        salt: &[u64],
        expire: i64,
    ) -> Result<bool, InvalidKey> {
        let salt_str: Vec<u8> = salt
            .iter()
            .map(u64::to_string)
            .collect::<Vec<_>>()
            .join(":")
            .into_bytes();
        let mut arr = PhpArray::new();
        arr.insert(Key::from_bytes(b"salt".to_vec()), Value::String(salt_str));
        arr.insert(Key::from_bytes(b"data".to_vec()), data);
        self.set(key, Value::Array(arr), group, expire)
    }

    // --- Typed request-local core entity caches (mirrors WP object cache groups) ---

    pub fn get_comment(&mut self, id: i64) -> Option<CachedRow> {
        match self.comments.get(&id) {
            Some(row) => {
                self.hits += 1;
                Some(row.clone())
            }
            None => {
                self.misses += 1;
                None
            }
        }
    }

    pub fn has_comment(&self, id: i64) -> bool {
        self.comments.contains_key(&id)
    }

    pub fn add_comment(&mut self, id: i64, row: CachedRow) {
        if self.suspended_additions {
            return;
        }
        self.comments.entry(id).or_insert(row);
    }

    pub fn get_comment_query(&mut self, key: &str) -> Option<CommentQueryCacheEntry> {
        let salt = self.get_last_changed(b"comment");
        match self.comment_queries.get(key) {
            Some((stored_salt, entry)) if *stored_salt == salt => {
                self.hits += 1;
                Some(entry.clone())
            }
            _ => {
                self.misses += 1;
                None
            }
        }
    }

    pub fn set_comment_query(&mut self, key: String, entry: CommentQueryCacheEntry) {
        let salt = self.get_last_changed(b"comment");
        self.comment_queries.insert(key, (salt, entry));
    }

    /// wp-includes/comment.php::clean_comment_cache.
    pub fn clean_comment_cache(&mut self, ids: &[i64]) {
        for id in ids {
            self.comments.remove(id);
        }
        self.set_last_changed(b"comment");
    }

    pub fn invalidate_all_comments(&mut self) {
        self.comments.clear();
        self.set_last_changed(b"comment");
    }

    pub fn get_post(&mut self, id: i64) -> Option<CachedRow> {
        match self.posts.get(&id) {
            Some(row) => {
                self.hits += 1;
                Some(row.clone())
            }
            None => {
                self.misses += 1;
                None
            }
        }
    }

    pub fn has_post(&self, id: i64) -> bool {
        self.posts.contains_key(&id)
    }

    pub fn add_post(&mut self, id: i64, row: CachedRow) {
        if self.suspended_additions {
            return;
        }
        self.posts.entry(id).or_insert(row);
    }

    pub fn get_post_query(&mut self, key: &str, with_terms: bool) -> Option<Vec<CachedRow>> {
        let salt = if with_terms {
            vec![
                self.get_last_changed(b"posts"),
                self.get_last_changed(b"terms"),
            ]
        } else {
            vec![self.get_last_changed(b"posts")]
        };
        match self.post_queries.get(key) {
            Some((stored_salt, rows)) if *stored_salt == salt => {
                self.hits += 1;
                Some(rows.clone())
            }
            _ => {
                self.misses += 1;
                None
            }
        }
    }

    pub fn set_post_query(&mut self, key: String, with_terms: bool, rows: Vec<CachedRow>) {
        let salt = if with_terms {
            vec![
                self.get_last_changed(b"posts"),
                self.get_last_changed(b"terms"),
            ]
        } else {
            vec![self.get_last_changed(b"posts")]
        };
        self.post_queries.insert(key, (salt, rows));
    }

    /// wp-includes/post.php::clean_post_cache.
    pub fn clean_post_cache(&mut self, ids: &[i64]) {
        for id in ids {
            self.posts.remove(id);
            self.meta.remove(&(MetaGroup::Post, *id));
        }
        self.set_last_changed(b"posts");
    }

    pub fn invalidate_all_posts(&mut self) {
        self.posts.clear();
        self.set_last_changed(b"posts");
    }

    pub fn get_meta(&mut self, group: MetaGroup, object_id: i64) -> Option<&[MetaEntry]> {
        if self.meta.contains_key(&(group, object_id)) {
            self.hits += 1;
            self.meta.get(&(group, object_id)).map(Vec::as_slice)
        } else {
            self.misses += 1;
            None
        }
    }

    pub fn has_meta(&self, group: MetaGroup, object_id: i64) -> bool {
        self.meta.contains_key(&(group, object_id))
    }

    pub fn set_meta(&mut self, group: MetaGroup, object_id: i64, entries: MetaEntries) {
        self.meta.insert((group, object_id), entries);
    }

    pub fn clean_meta_cache(&mut self, group: MetaGroup, object_id: i64) {
        self.meta.remove(&(group, object_id));
    }

    pub fn invalidate_all_meta(&mut self, group: MetaGroup) {
        self.meta.retain(|(g, _), _| *g != group);
    }

    pub fn get_term(&mut self, id: i64) -> Option<CachedRow> {
        match self.terms.get(&id) {
            Some(row) => {
                self.hits += 1;
                Some(row.clone())
            }
            None => {
                self.misses += 1;
                None
            }
        }
    }

    pub fn has_term(&self, id: i64) -> bool {
        self.terms.contains_key(&id)
    }

    pub fn add_term(&mut self, id: i64, row: CachedRow) {
        if self.suspended_additions {
            return;
        }
        self.terms.entry(id).or_insert(row);
    }

    pub fn get_term_query(&mut self, key: &str) -> Option<Vec<CachedRow>> {
        let salt = self.get_last_changed(b"terms");
        match self.term_queries.get(key) {
            Some((stored_salt, rows)) if *stored_salt == salt => {
                self.hits += 1;
                Some(rows.clone())
            }
            _ => {
                self.misses += 1;
                None
            }
        }
    }

    pub fn set_term_query(&mut self, key: String, rows: Vec<CachedRow>) {
        let salt = self.get_last_changed(b"terms");
        self.term_queries.insert(key, (salt, rows));
    }

    pub fn get_object_terms(&mut self, taxonomy: &str, object_id: i64) -> Option<Vec<i64>> {
        match self.object_terms.get(&(taxonomy.to_owned(), object_id)) {
            Some(entry) => {
                self.hits += 1;
                Some(entry.term_ids.clone())
            }
            None => {
                self.misses += 1;
                None
            }
        }
    }

    pub fn has_object_terms(&self, taxonomy: &str, object_id: i64) -> bool {
        self.object_terms
            .contains_key(&(taxonomy.to_owned(), object_id))
    }

    pub fn set_object_terms(&mut self, taxonomy: &str, object_id: i64, term_ids: Vec<i64>) {
        self.object_terms.insert(
            (taxonomy.to_owned(), object_id),
            ObjectTermCacheEntry { term_ids },
        );
    }

    pub fn clean_term_cache(&mut self, ids: &[i64]) {
        for id in ids {
            self.terms.remove(id);
            self.meta.remove(&(MetaGroup::Term, *id));
        }
        self.set_last_changed(b"terms");
    }

    pub fn clean_object_term_cache(&mut self, object_ids: &[i64], taxonomy: Option<&str>) {
        match taxonomy {
            Some(tax) => {
                for id in object_ids {
                    self.object_terms.remove(&(tax.to_owned(), *id));
                }
            }
            None => {
                for id in object_ids {
                    self.object_terms.retain(|(_, oid), _| oid != id);
                }
            }
        }
        self.set_last_changed(b"terms");
    }

    pub fn invalidate_all_terms(&mut self) {
        self.terms.clear();
        self.object_terms.clear();
        self.set_last_changed(b"terms");
    }

    pub fn get_user(&mut self, id: i64) -> Option<CachedRow> {
        match self.users.get(&id) {
            Some(row) => {
                self.hits += 1;
                Some(row.clone())
            }
            None => {
                self.misses += 1;
                None
            }
        }
    }

    pub fn has_user(&self, id: i64) -> bool {
        self.users.contains_key(&id)
    }

    pub fn add_user(&mut self, id: i64, row: CachedRow, login: Option<Vec<u8>>) {
        if self.suspended_additions {
            return;
        }
        if let Some(login) = login {
            self.user_by_login.entry(login).or_insert(id);
        }
        self.users.entry(id).or_insert(row);
    }

    pub fn get_user_id_by_login(&mut self, login: &[u8]) -> Option<i64> {
        match self.user_by_login.get(login) {
            Some(&id) => {
                self.hits += 1;
                Some(id)
            }
            None => {
                self.misses += 1;
                None
            }
        }
    }

    pub fn clean_user_cache(&mut self, ids: &[i64]) {
        for id in ids {
            self.users.remove(id);
            self.meta.remove(&(MetaGroup::User, *id));
        }
        self.user_by_login.retain(|_, uid| !ids.contains(uid));
        self.set_last_changed(b"users");
    }

    pub fn invalidate_all_users(&mut self) {
        self.users.clear();
        self.user_by_login.clear();
        self.set_last_changed(b"users");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn last_changed_and_salted_invalidation() {
        let mut cache = ObjectCache::new(false, 1);
        let t1 = cache.get_last_changed(b"comment");
        assert_eq!(t1, cache.get_last_changed(b"comment"));
        cache.set_comment_query("q1".into(), CommentQueryCacheEntry::Count(42));
        assert!(matches!(
            cache.get_comment_query("q1"),
            Some(CommentQueryCacheEntry::Count(42))
        ));

        let t2 = cache.set_last_changed(b"comment");
        assert!(t2 > t1);
        assert!(cache.get_comment_query("q1").is_none());

        cache
            .set_salted(&Value::String(b"k".to_vec()), Value::Int(7), b"g", &[t2], 0)
            .unwrap();
        assert_eq!(
            cache
                .get_salted(&Value::String(b"k".to_vec()), b"g", &[t2])
                .unwrap(),
            Some(Value::Int(7))
        );
        assert_eq!(
            cache
                .get_salted(&Value::String(b"k".to_vec()), b"g", &[t2 + 1])
                .unwrap(),
            None
        );
    }

    #[test]
    fn clean_comment_cache_and_flush() {
        let mut cache = ObjectCache::new(false, 1);
        let row = vec![("comment_ID".to_string(), Some(b"5".to_vec()))];
        cache.add_comment(5, row.clone());
        assert_eq!(cache.get_comment(5), Some(row.clone()));
        cache.set_comment_query("c".into(), CommentQueryCacheEntry::Count(3));
        cache.clean_comment_cache(&[5]);
        assert_eq!(cache.get_comment(5), None);
        assert!(cache.get_comment_query("c").is_none());

        cache.add_comment(5, row.clone());
        cache.flush_group(b"comment");
        assert_eq!(cache.get_comment(5), None);

        cache.suspend_additions(&Value::Bool(true));
        cache.add_comment(5, row);
        assert_eq!(cache.get_comment(5), None);
    }
}
