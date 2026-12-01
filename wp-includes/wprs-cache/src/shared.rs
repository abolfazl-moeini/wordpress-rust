//! Process-wide bounded, thread-safe object cache with epoch-based write
//! invalidation (SPEC §5.5).
//!
//! Designed as an opt-in L2 backing store behind the request-local
//! [`crate::ObjectCache`]. Request-only groups (arbitrary plugin keys,
//! suspension flags, per-request counts) stay strictly in the request-local
//! `ObjectCache` so user/auth/hook state can never leak across requests.
//!
//! Every write path (explicit `clean_*_cache`/`flush` or SQL writes reported
//! by `wprs-db`) bumps the affected group's monotonic epoch under the cache's
//! write lock and evicts stale entries. Read-through fills check the epoch
//! captured before the database query so a concurrent slow read can never write
//! stale data back after an invalidation.

use crate::{CachedRow, CommentQueryCacheEntry, MetaEntries, MetaGroup};
use std::{
    collections::HashMap,
    fmt,
    sync::{
        Arc, RwLock,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};
use wprs_php::Value;

/// Configuration for [`SharedObjectCache`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SharedCacheConfig {
    /// Maximum total cached entries across all shared groups before eviction.
    pub max_entries: usize,
    /// Entry time-to-live in seconds (`0` disables TTL expiry; entries expire
    /// only via explicit write invalidation or capacity eviction).
    pub ttl_secs: u64,
}

impl Default for SharedCacheConfig {
    fn default() -> Self {
        Self {
            max_entries: 10_000,
            ttl_secs: 60,
        }
    }
}

/// Core database-backed cache groups eligible for process-wide sharing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SharedGroup {
    Options = 0,
    Posts = 1,
    PostMeta = 2,
    Comments = 3,
    CommentMeta = 4,
    Terms = 5,
    TermMeta = 6,
    ObjectTerms = 7,
    Users = 8,
    UserMeta = 9,
}

impl SharedGroup {
    pub const COUNT: usize = 10;

    pub const ALL: [Self; Self::COUNT] = [
        Self::Options,
        Self::Posts,
        Self::PostMeta,
        Self::Comments,
        Self::CommentMeta,
        Self::Terms,
        Self::TermMeta,
        Self::ObjectTerms,
        Self::Users,
        Self::UserMeta,
    ];

    #[inline]
    pub const fn index(self) -> usize {
        self as usize
    }

    pub const fn from_meta_group(group: MetaGroup) -> Self {
        match group {
            MetaGroup::Post => Self::PostMeta,
            MetaGroup::Comment => Self::CommentMeta,
            MetaGroup::Term => Self::TermMeta,
            MetaGroup::User => Self::UserMeta,
        }
    }

    pub fn from_group_bytes(group: &[u8]) -> Option<Self> {
        match group {
            b"options" => Some(Self::Options),
            b"posts" | b"post-queries" => Some(Self::Posts),
            b"post_meta" => Some(Self::PostMeta),
            b"comment" | b"comment-queries" => Some(Self::Comments),
            b"comment_meta" => Some(Self::CommentMeta),
            b"terms" | b"term-queries" => Some(Self::Terms),
            b"term_meta" => Some(Self::TermMeta),
            b"users" | b"userlogins" => Some(Self::Users),
            b"user_meta" => Some(Self::UserMeta),
            _ if group.ends_with(b"_relationships") => Some(Self::ObjectTerms),
            _ => None,
        }
    }
}

/// Monotonic invalidation token for a single [`SharedGroup`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EpochStamp {
    pub global: u64,
    pub group: u64,
}

/// Snapshot of runtime cache counters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SharedCacheStats {
    pub hits: u64,
    pub misses: u64,
    pub entries: usize,
    pub max_entries: usize,
    pub ttl_secs: u64,
    pub evictions: u64,
    pub invalidations: u64,
    pub write_epoch: u64,
}

/// Pluggable process-wide cache backend trait (SPEC §5.5).
pub trait PersistentCache: Send + Sync + fmt::Debug {
    fn epoch(&self, group: SharedGroup) -> EpochStamp;
    fn all_epochs(&self) -> [EpochStamp; SharedGroup::COUNT] {
        std::array::from_fn(|i| self.epoch(SharedGroup::ALL[i]))
    }

    fn last_changed(&self, group: SharedGroup) -> u64;
    fn bump_last_changed(&self, group: SharedGroup) -> u64;

    fn get_alloptions(&self) -> Option<Arc<Value>>;
    fn put_alloptions(&self, value: Arc<Value>, expected: EpochStamp) -> bool;

    fn get_option(&self, key: &[u8]) -> Option<Value>;
    fn put_option(&self, key: Vec<u8>, value: Value, expected: EpochStamp) -> bool;

    fn get_post(&self, id: i64) -> Option<CachedRow>;
    fn contains_post(&self, id: i64) -> bool;
    fn put_post(&self, id: i64, row: CachedRow, expected: EpochStamp) -> bool;
    fn remove_post(&self, id: i64);

    fn get_post_query(&self, key: &str, with_terms: bool) -> Option<Vec<CachedRow>>;
    fn put_post_query(
        &self,
        key: String,
        with_terms: bool,
        rows: Vec<CachedRow>,
        expected_posts: EpochStamp,
        expected_terms: Option<EpochStamp>,
    ) -> bool;

    fn get_comment(&self, id: i64) -> Option<CachedRow>;
    fn contains_comment(&self, id: i64) -> bool;
    fn put_comment(&self, id: i64, row: CachedRow, expected: EpochStamp) -> bool;
    fn remove_comment(&self, id: i64);

    fn get_comment_query(&self, key: &str) -> Option<CommentQueryCacheEntry>;
    fn put_comment_query(
        &self,
        key: String,
        entry: CommentQueryCacheEntry,
        expected: EpochStamp,
    ) -> bool;

    fn get_meta(&self, group: MetaGroup, object_id: i64) -> Option<MetaEntries>;
    fn contains_meta(&self, group: MetaGroup, object_id: i64) -> bool;
    fn put_meta(
        &self,
        group: MetaGroup,
        object_id: i64,
        entries: MetaEntries,
        expected: EpochStamp,
    ) -> bool;
    fn remove_meta(&self, group: MetaGroup, object_id: i64);

    fn get_term(&self, id: i64) -> Option<CachedRow>;
    fn contains_term(&self, id: i64) -> bool;
    fn put_term(&self, id: i64, row: CachedRow, expected: EpochStamp) -> bool;
    fn remove_term(&self, id: i64);

    fn get_term_query(&self, key: &str) -> Option<Vec<CachedRow>>;
    fn put_term_query(&self, key: String, rows: Vec<CachedRow>, expected: EpochStamp) -> bool;

    fn get_object_terms(&self, taxonomy: &str, object_id: i64) -> Option<Vec<i64>>;
    fn contains_object_terms(&self, taxonomy: &str, object_id: i64) -> bool;
    fn put_object_terms(
        &self,
        taxonomy: String,
        object_id: i64,
        term_ids: Vec<i64>,
        expected: EpochStamp,
    ) -> bool;
    fn remove_object_terms(&self, object_id: i64, taxonomy: Option<&str>);

    fn get_user(&self, id: i64) -> Option<CachedRow>;
    fn contains_user(&self, id: i64) -> bool;
    fn put_user(
        &self,
        id: i64,
        row: CachedRow,
        login: Option<Vec<u8>>,
        expected: EpochStamp,
    ) -> bool;
    fn get_user_id_by_login(&self, login: &[u8]) -> Option<i64>;
    fn remove_user(&self, id: i64);

    fn invalidate_group(&self, group: SharedGroup);
    fn invalidate_table(&self, table: &str);
    fn invalidate_sql(&self, sql: &str);
    fn flush(&self);
    fn stats(&self) -> SharedCacheStats;
}

#[derive(Clone, Debug)]
struct CacheEntry<T> {
    value: T,
    inserted_at: Instant,
    seq: u64,
}

impl<T> CacheEntry<T> {
    fn new(value: T, seq: u64) -> Self {
        Self {
            value,
            inserted_at: Instant::now(),
            seq,
        }
    }

    fn is_expired(&self, ttl: Option<Duration>) -> bool {
        ttl.is_some_and(|limit| self.inserted_at.elapsed() >= limit)
    }
}

type PostQueryKey = (String, bool);
type PostQueryValue = (u64, Option<u64>, Vec<CachedRow>);

#[derive(Default)]
struct Store {
    alloptions: Option<CacheEntry<Arc<Value>>>,
    options: HashMap<Vec<u8>, CacheEntry<Value>>,
    posts: HashMap<i64, CacheEntry<CachedRow>>,
    post_queries: HashMap<PostQueryKey, CacheEntry<PostQueryValue>>,
    comments: HashMap<i64, CacheEntry<CachedRow>>,
    comment_queries: HashMap<String, CacheEntry<(u64, CommentQueryCacheEntry)>>,
    meta: HashMap<(MetaGroup, i64), CacheEntry<MetaEntries>>,
    terms: HashMap<i64, CacheEntry<CachedRow>>,
    term_queries: HashMap<String, CacheEntry<(u64, Vec<CachedRow>)>>,
    object_terms: HashMap<(String, i64), CacheEntry<Vec<i64>>>,
    users: HashMap<i64, CacheEntry<CachedRow>>,
    user_by_login: HashMap<Vec<u8>, CacheEntry<i64>>,
}

impl Store {
    fn total_entries(&self) -> usize {
        usize::from(self.alloptions.is_some())
            + self.options.len()
            + self.posts.len()
            + self.post_queries.len()
            + self.comments.len()
            + self.comment_queries.len()
            + self.meta.len()
            + self.terms.len()
            + self.term_queries.len()
            + self.object_terms.len()
            + self.users.len()
            + self.user_by_login.len()
    }

    fn clear_all(&mut self) {
        self.alloptions = None;
        self.options.clear();
        self.posts.clear();
        self.post_queries.clear();
        self.comments.clear();
        self.comment_queries.clear();
        self.meta.clear();
        self.terms.clear();
        self.term_queries.clear();
        self.object_terms.clear();
        self.users.clear();
        self.user_by_login.clear();
    }

    fn clear_group(&mut self, group: SharedGroup) {
        match group {
            SharedGroup::Options => {
                self.alloptions = None;
                self.options.clear();
            }
            SharedGroup::Posts => {
                self.posts.clear();
                self.post_queries.clear();
            }
            SharedGroup::PostMeta => self.meta.retain(|(g, _), _| *g != MetaGroup::Post),
            SharedGroup::Comments => {
                self.comments.clear();
                self.comment_queries.clear();
            }
            SharedGroup::CommentMeta => self.meta.retain(|(g, _), _| *g != MetaGroup::Comment),
            SharedGroup::Terms => {
                self.terms.clear();
                self.term_queries.clear();
                self.post_queries.retain(|(_, with_terms), _| !*with_terms);
            }
            SharedGroup::TermMeta => self.meta.retain(|(g, _), _| *g != MetaGroup::Term),
            SharedGroup::ObjectTerms => {
                self.object_terms.clear();
                self.post_queries.retain(|(_, with_terms), _| !*with_terms);
            }
            SharedGroup::Users => {
                self.users.clear();
                self.user_by_login.clear();
            }
            SharedGroup::UserMeta => self.meta.retain(|(g, _), _| *g != MetaGroup::User),
        }
    }

    /// Evicts expired entries first, then oldest entries by sequence number
    /// when `total_entries() >= max_entries`. Returns the number evicted.
    fn enforce_capacity(&mut self, max_entries: usize, ttl: Option<Duration>) -> u64 {
        if max_entries == 0 {
            let before = self.total_entries();
            self.clear_all();
            return before as u64;
        }
        let before = self.total_entries();
        if before < max_entries {
            return 0;
        }
        if let Some(limit) = ttl {
            if self
                .alloptions
                .as_ref()
                .is_some_and(|e| e.is_expired(Some(limit)))
            {
                self.alloptions = None;
            }
            self.options.retain(|_, e| !e.is_expired(Some(limit)));
            self.posts.retain(|_, e| !e.is_expired(Some(limit)));
            self.post_queries.retain(|_, e| !e.is_expired(Some(limit)));
            self.comments.retain(|_, e| !e.is_expired(Some(limit)));
            self.comment_queries
                .retain(|_, e| !e.is_expired(Some(limit)));
            self.meta.retain(|_, e| !e.is_expired(Some(limit)));
            self.terms.retain(|_, e| !e.is_expired(Some(limit)));
            self.term_queries.retain(|_, e| !e.is_expired(Some(limit)));
            self.object_terms.retain(|_, e| !e.is_expired(Some(limit)));
            self.users.retain(|_, e| !e.is_expired(Some(limit)));
            self.user_by_login.retain(|_, e| !e.is_expired(Some(limit)));
        }
        let after_ttl = self.total_entries();
        if after_ttl < max_entries {
            return (before - after_ttl) as u64;
        }

        // Collect insertion sequence numbers for all evictable entries. Keep
        // `alloptions` pinned unless max_entries == 1 because every request
        // reads it.
        let mut seqs = Vec::with_capacity(after_ttl);
        if max_entries == 1
            && let Some(entry) = &self.alloptions
        {
            seqs.push(entry.seq);
        }
        seqs.extend(self.options.values().map(|e| e.seq));
        seqs.extend(self.posts.values().map(|e| e.seq));
        seqs.extend(self.post_queries.values().map(|e| e.seq));
        seqs.extend(self.comments.values().map(|e| e.seq));
        seqs.extend(self.comment_queries.values().map(|e| e.seq));
        seqs.extend(self.meta.values().map(|e| e.seq));
        seqs.extend(self.terms.values().map(|e| e.seq));
        seqs.extend(self.term_queries.values().map(|e| e.seq));
        seqs.extend(self.object_terms.values().map(|e| e.seq));
        seqs.extend(self.users.values().map(|e| e.seq));
        seqs.extend(self.user_by_login.values().map(|e| e.seq));

        if seqs.is_empty() {
            return (before - after_ttl) as u64;
        }
        let overflow = after_ttl.saturating_sub(max_entries) + 1;
        let target_evict = overflow.max(max_entries / 10).min(seqs.len());
        let nth = target_evict - 1;
        let (_, &mut cutoff, _) = seqs.select_nth_unstable(nth);

        if max_entries == 1 && self.alloptions.as_ref().is_some_and(|e| e.seq <= cutoff) {
            self.alloptions = None;
        }
        self.options.retain(|_, e| e.seq > cutoff);
        self.posts.retain(|_, e| e.seq > cutoff);
        self.post_queries.retain(|_, e| e.seq > cutoff);
        self.comments.retain(|_, e| e.seq > cutoff);
        self.comment_queries.retain(|_, e| e.seq > cutoff);
        self.meta.retain(|_, e| e.seq > cutoff);
        self.terms.retain(|_, e| e.seq > cutoff);
        self.term_queries.retain(|_, e| e.seq > cutoff);
        self.object_terms.retain(|_, e| e.seq > cutoff);
        self.users.retain(|_, e| e.seq > cutoff);
        self.user_by_login.retain(|_, e| e.seq > cutoff);

        let after_evict = self.total_entries();
        before.saturating_sub(after_evict) as u64
    }
}

/// Thread-safe, bounded, epoch-validated in-process object cache.
pub struct SharedObjectCache {
    config: SharedCacheConfig,
    ttl: Option<Duration>,
    store: RwLock<Store>,
    global_epoch: AtomicU64,
    group_epochs: [AtomicU64; SharedGroup::COUNT],
    write_epoch: AtomicU64,
    seq: AtomicU64,
    hits: AtomicU64,
    misses: AtomicU64,
    evictions: AtomicU64,
    invalidations: AtomicU64,
}

impl fmt::Debug for SharedObjectCache {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SharedObjectCache")
            .field("config", &self.config)
            .field("stats", &self.stats())
            .finish()
    }
}

impl SharedObjectCache {
    pub fn new(config: SharedCacheConfig) -> Self {
        let ttl = (config.ttl_secs > 0).then(|| Duration::from_secs(config.ttl_secs));
        Self {
            config,
            ttl,
            store: RwLock::new(Store::default()),
            global_epoch: AtomicU64::new(1),
            group_epochs: std::array::from_fn(|_| AtomicU64::new(1)),
            write_epoch: AtomicU64::new(1),
            seq: AtomicU64::new(0),
            hits: AtomicU64::new(0),
            misses: AtomicU64::new(0),
            evictions: AtomicU64::new(0),
            invalidations: AtomicU64::new(0),
        }
    }

    #[inline]
    fn next_seq(&self) -> u64 {
        self.seq.fetch_add(1, Ordering::Relaxed).wrapping_add(1)
    }

    #[inline]
    fn record_hit(&self) {
        self.hits.fetch_add(1, Ordering::Relaxed);
    }

    #[inline]
    fn record_miss(&self) {
        self.misses.fetch_add(1, Ordering::Relaxed);
    }

    fn current_epoch_locked(&self, group: SharedGroup) -> EpochStamp {
        EpochStamp {
            global: self.global_epoch.load(Ordering::Acquire),
            group: self.group_epochs[group.index()].load(Ordering::Acquire),
        }
    }

    fn maybe_evict(&self, store: &mut Store) {
        let evicted = store.enforce_capacity(self.config.max_entries, self.ttl);
        if evicted > 0 {
            self.evictions.fetch_add(evicted, Ordering::Relaxed);
        }
    }
}

fn contains_ascii_icase(haystack: &str, needle: &str) -> bool {
    let h = haystack.as_bytes();
    let n = needle.as_bytes();
    if n.is_empty() || h.len() < n.len() {
        return false;
    }
    h.windows(n.len()).any(|w| w.eq_ignore_ascii_case(n))
}

fn leading_sql_keyword(sql: &str) -> &str {
    let mut rest = sql.trim_start();
    // Skip leading /* ... */ comments if any.
    while let Some(after) = rest.strip_prefix("/*") {
        let Some(end) = after.find("*/") else {
            break;
        };
        rest = after[end + 2..].trim_start();
    }
    rest.split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .next()
        .unwrap_or("")
}

impl PersistentCache for SharedObjectCache {
    fn epoch(&self, group: SharedGroup) -> EpochStamp {
        EpochStamp {
            global: self.global_epoch.load(Ordering::Acquire),
            group: self.group_epochs[group.index()].load(Ordering::Acquire),
        }
    }

    fn last_changed(&self, group: SharedGroup) -> u64 {
        let stamp = self.epoch(group);
        // Combine global and group epochs into a single monotonic salt.
        (stamp.global << 32) ^ stamp.group
    }

    fn bump_last_changed(&self, group: SharedGroup) -> u64 {
        let _guard = self.store.write().expect("shared cache lock");
        self.group_epochs[group.index()].fetch_add(1, Ordering::AcqRel);
        self.write_epoch.fetch_add(1, Ordering::AcqRel);
        self.invalidations.fetch_add(1, Ordering::Relaxed);
        self.last_changed(group)
    }

    fn get_alloptions(&self) -> Option<Arc<Value>> {
        let store = self.store.read().expect("shared cache lock");
        match &store.alloptions {
            Some(entry) if !entry.is_expired(self.ttl) => {
                self.record_hit();
                Some(Arc::clone(&entry.value))
            }
            _ => {
                self.record_miss();
                None
            }
        }
    }

    fn put_alloptions(&self, value: Arc<Value>, expected: EpochStamp) -> bool {
        if self.config.max_entries == 0 {
            return false;
        }
        let mut store = self.store.write().expect("shared cache lock");
        if self.current_epoch_locked(SharedGroup::Options) != expected {
            return false;
        }
        if store.alloptions.is_none() {
            self.maybe_evict(&mut store);
        }
        store.alloptions = Some(CacheEntry::new(value, self.next_seq()));
        true
    }

    fn get_option(&self, key: &[u8]) -> Option<Value> {
        let store = self.store.read().expect("shared cache lock");
        match store.options.get(key) {
            Some(entry) if !entry.is_expired(self.ttl) => {
                self.record_hit();
                Some(entry.value.clone())
            }
            _ => {
                self.record_miss();
                None
            }
        }
    }

    fn put_option(&self, key: Vec<u8>, value: Value, expected: EpochStamp) -> bool {
        if self.config.max_entries == 0 {
            return false;
        }
        let mut store = self.store.write().expect("shared cache lock");
        if self.current_epoch_locked(SharedGroup::Options) != expected {
            return false;
        }
        if !store.options.contains_key(&key) {
            self.maybe_evict(&mut store);
        }
        store
            .options
            .insert(key, CacheEntry::new(value, self.next_seq()));
        true
    }

    fn get_post(&self, id: i64) -> Option<CachedRow> {
        let store = self.store.read().expect("shared cache lock");
        match store.posts.get(&id) {
            Some(entry) if !entry.is_expired(self.ttl) => {
                self.record_hit();
                Some(entry.value.clone())
            }
            _ => {
                self.record_miss();
                None
            }
        }
    }

    fn contains_post(&self, id: i64) -> bool {
        let store = self.store.read().expect("shared cache lock");
        store
            .posts
            .get(&id)
            .is_some_and(|entry| !entry.is_expired(self.ttl))
    }

    fn put_post(&self, id: i64, row: CachedRow, expected: EpochStamp) -> bool {
        if self.config.max_entries == 0 {
            return false;
        }
        let mut store = self.store.write().expect("shared cache lock");
        if self.current_epoch_locked(SharedGroup::Posts) != expected {
            return false;
        }
        if !store.posts.contains_key(&id) {
            self.maybe_evict(&mut store);
        }
        store
            .posts
            .insert(id, CacheEntry::new(row, self.next_seq()));
        true
    }

    fn remove_post(&self, id: i64) {
        let mut store = self.store.write().expect("shared cache lock");
        self.group_epochs[SharedGroup::Posts.index()].fetch_add(1, Ordering::AcqRel);
        self.group_epochs[SharedGroup::PostMeta.index()].fetch_add(1, Ordering::AcqRel);
        self.write_epoch.fetch_add(1, Ordering::AcqRel);
        self.invalidations.fetch_add(1, Ordering::Relaxed);
        store.posts.remove(&id);
        store.meta.remove(&(MetaGroup::Post, id));
        store.post_queries.clear();
    }

    fn get_post_query(&self, key: &str, with_terms: bool) -> Option<Vec<CachedRow>> {
        let post_salt = self.last_changed(SharedGroup::Posts);
        let term_salt = with_terms.then(|| self.last_changed(SharedGroup::Terms));
        let store = self.store.read().expect("shared cache lock");
        match store.post_queries.get(&(key.to_owned(), with_terms)) {
            Some(entry)
                if !entry.is_expired(self.ttl)
                    && entry.value.0 == post_salt
                    && entry.value.1 == term_salt =>
            {
                self.record_hit();
                Some(entry.value.2.clone())
            }
            _ => {
                self.record_miss();
                None
            }
        }
    }

    fn put_post_query(
        &self,
        key: String,
        with_terms: bool,
        rows: Vec<CachedRow>,
        expected_posts: EpochStamp,
        expected_terms: Option<EpochStamp>,
    ) -> bool {
        if self.config.max_entries == 0 {
            return false;
        }
        let mut store = self.store.write().expect("shared cache lock");
        if self.current_epoch_locked(SharedGroup::Posts) != expected_posts {
            return false;
        }
        if let Some(expected_t) = expected_terms
            && self.current_epoch_locked(SharedGroup::Terms) != expected_t
        {
            return false;
        }
        let post_salt = self.last_changed(SharedGroup::Posts);
        let term_salt = with_terms.then(|| self.last_changed(SharedGroup::Terms));
        let map_key = (key, with_terms);
        if !store.post_queries.contains_key(&map_key) {
            self.maybe_evict(&mut store);
        }
        store.post_queries.insert(
            map_key,
            CacheEntry::new((post_salt, term_salt, rows), self.next_seq()),
        );
        true
    }

    fn get_comment(&self, id: i64) -> Option<CachedRow> {
        let store = self.store.read().expect("shared cache lock");
        match store.comments.get(&id) {
            Some(entry) if !entry.is_expired(self.ttl) => {
                self.record_hit();
                Some(entry.value.clone())
            }
            _ => {
                self.record_miss();
                None
            }
        }
    }

    fn contains_comment(&self, id: i64) -> bool {
        let store = self.store.read().expect("shared cache lock");
        store
            .comments
            .get(&id)
            .is_some_and(|entry| !entry.is_expired(self.ttl))
    }

    fn put_comment(&self, id: i64, row: CachedRow, expected: EpochStamp) -> bool {
        if self.config.max_entries == 0 {
            return false;
        }
        let mut store = self.store.write().expect("shared cache lock");
        if self.current_epoch_locked(SharedGroup::Comments) != expected {
            return false;
        }
        if !store.comments.contains_key(&id) {
            self.maybe_evict(&mut store);
        }
        store
            .comments
            .insert(id, CacheEntry::new(row, self.next_seq()));
        true
    }

    fn remove_comment(&self, id: i64) {
        let mut store = self.store.write().expect("shared cache lock");
        self.group_epochs[SharedGroup::Comments.index()].fetch_add(1, Ordering::AcqRel);
        self.write_epoch.fetch_add(1, Ordering::AcqRel);
        self.invalidations.fetch_add(1, Ordering::Relaxed);
        store.comments.remove(&id);
        store.comment_queries.clear();
    }

    fn get_comment_query(&self, key: &str) -> Option<CommentQueryCacheEntry> {
        let salt = self.last_changed(SharedGroup::Comments);
        let store = self.store.read().expect("shared cache lock");
        match store.comment_queries.get(key) {
            Some(entry) if !entry.is_expired(self.ttl) && entry.value.0 == salt => {
                self.record_hit();
                Some(entry.value.1.clone())
            }
            _ => {
                self.record_miss();
                None
            }
        }
    }

    fn put_comment_query(
        &self,
        key: String,
        entry: CommentQueryCacheEntry,
        expected: EpochStamp,
    ) -> bool {
        if self.config.max_entries == 0 {
            return false;
        }
        let mut store = self.store.write().expect("shared cache lock");
        if self.current_epoch_locked(SharedGroup::Comments) != expected {
            return false;
        }
        let salt = self.last_changed(SharedGroup::Comments);
        if !store.comment_queries.contains_key(&key) {
            self.maybe_evict(&mut store);
        }
        store
            .comment_queries
            .insert(key, CacheEntry::new((salt, entry), self.next_seq()));
        true
    }

    fn get_meta(&self, group: MetaGroup, object_id: i64) -> Option<MetaEntries> {
        let store = self.store.read().expect("shared cache lock");
        match store.meta.get(&(group, object_id)) {
            Some(entry) if !entry.is_expired(self.ttl) => {
                self.record_hit();
                Some(entry.value.clone())
            }
            _ => {
                self.record_miss();
                None
            }
        }
    }

    fn contains_meta(&self, group: MetaGroup, object_id: i64) -> bool {
        let store = self.store.read().expect("shared cache lock");
        store
            .meta
            .get(&(group, object_id))
            .is_some_and(|entry| !entry.is_expired(self.ttl))
    }

    fn put_meta(
        &self,
        group: MetaGroup,
        object_id: i64,
        entries: MetaEntries,
        expected: EpochStamp,
    ) -> bool {
        if self.config.max_entries == 0 {
            return false;
        }
        let shared_group = SharedGroup::from_meta_group(group);
        let mut store = self.store.write().expect("shared cache lock");
        if self.current_epoch_locked(shared_group) != expected {
            return false;
        }
        let key = (group, object_id);
        if !store.meta.contains_key(&key) {
            self.maybe_evict(&mut store);
        }
        store
            .meta
            .insert(key, CacheEntry::new(entries, self.next_seq()));
        true
    }

    fn remove_meta(&self, group: MetaGroup, object_id: i64) {
        let shared_group = SharedGroup::from_meta_group(group);
        let mut store = self.store.write().expect("shared cache lock");
        self.group_epochs[shared_group.index()].fetch_add(1, Ordering::AcqRel);
        self.write_epoch.fetch_add(1, Ordering::AcqRel);
        self.invalidations.fetch_add(1, Ordering::Relaxed);
        store.meta.remove(&(group, object_id));
    }

    fn get_term(&self, id: i64) -> Option<CachedRow> {
        let store = self.store.read().expect("shared cache lock");
        match store.terms.get(&id) {
            Some(entry) if !entry.is_expired(self.ttl) => {
                self.record_hit();
                Some(entry.value.clone())
            }
            _ => {
                self.record_miss();
                None
            }
        }
    }

    fn contains_term(&self, id: i64) -> bool {
        let store = self.store.read().expect("shared cache lock");
        store
            .terms
            .get(&id)
            .is_some_and(|entry| !entry.is_expired(self.ttl))
    }

    fn put_term(&self, id: i64, row: CachedRow, expected: EpochStamp) -> bool {
        if self.config.max_entries == 0 {
            return false;
        }
        let mut store = self.store.write().expect("shared cache lock");
        if self.current_epoch_locked(SharedGroup::Terms) != expected {
            return false;
        }
        if !store.terms.contains_key(&id) {
            self.maybe_evict(&mut store);
        }
        store
            .terms
            .insert(id, CacheEntry::new(row, self.next_seq()));
        true
    }

    fn remove_term(&self, id: i64) {
        let mut store = self.store.write().expect("shared cache lock");
        self.group_epochs[SharedGroup::Terms.index()].fetch_add(1, Ordering::AcqRel);
        self.group_epochs[SharedGroup::TermMeta.index()].fetch_add(1, Ordering::AcqRel);
        self.write_epoch.fetch_add(1, Ordering::AcqRel);
        self.invalidations.fetch_add(1, Ordering::Relaxed);
        store.terms.remove(&id);
        store.meta.remove(&(MetaGroup::Term, id));
        store.term_queries.clear();
        store.post_queries.retain(|(_, with_terms), _| !*with_terms);
    }

    fn get_term_query(&self, key: &str) -> Option<Vec<CachedRow>> {
        let salt = self.last_changed(SharedGroup::Terms);
        let store = self.store.read().expect("shared cache lock");
        match store.term_queries.get(key) {
            Some(entry) if !entry.is_expired(self.ttl) && entry.value.0 == salt => {
                self.record_hit();
                Some(entry.value.1.clone())
            }
            _ => {
                self.record_miss();
                None
            }
        }
    }

    fn put_term_query(&self, key: String, rows: Vec<CachedRow>, expected: EpochStamp) -> bool {
        if self.config.max_entries == 0 {
            return false;
        }
        let mut store = self.store.write().expect("shared cache lock");
        if self.current_epoch_locked(SharedGroup::Terms) != expected {
            return false;
        }
        let salt = self.last_changed(SharedGroup::Terms);
        if !store.term_queries.contains_key(&key) {
            self.maybe_evict(&mut store);
        }
        store
            .term_queries
            .insert(key, CacheEntry::new((salt, rows), self.next_seq()));
        true
    }

    fn get_object_terms(&self, taxonomy: &str, object_id: i64) -> Option<Vec<i64>> {
        let store = self.store.read().expect("shared cache lock");
        match store.object_terms.get(&(taxonomy.to_owned(), object_id)) {
            Some(entry) if !entry.is_expired(self.ttl) => {
                self.record_hit();
                Some(entry.value.clone())
            }
            _ => {
                self.record_miss();
                None
            }
        }
    }

    fn contains_object_terms(&self, taxonomy: &str, object_id: i64) -> bool {
        let store = self.store.read().expect("shared cache lock");
        store
            .object_terms
            .get(&(taxonomy.to_owned(), object_id))
            .is_some_and(|entry| !entry.is_expired(self.ttl))
    }

    fn put_object_terms(
        &self,
        taxonomy: String,
        object_id: i64,
        term_ids: Vec<i64>,
        expected: EpochStamp,
    ) -> bool {
        if self.config.max_entries == 0 {
            return false;
        }
        let mut store = self.store.write().expect("shared cache lock");
        if self.current_epoch_locked(SharedGroup::ObjectTerms) != expected {
            return false;
        }
        let key = (taxonomy, object_id);
        if !store.object_terms.contains_key(&key) {
            self.maybe_evict(&mut store);
        }
        store
            .object_terms
            .insert(key, CacheEntry::new(term_ids, self.next_seq()));
        true
    }

    fn remove_object_terms(&self, object_id: i64, taxonomy: Option<&str>) {
        let mut store = self.store.write().expect("shared cache lock");
        self.group_epochs[SharedGroup::ObjectTerms.index()].fetch_add(1, Ordering::AcqRel);
        self.group_epochs[SharedGroup::Terms.index()].fetch_add(1, Ordering::AcqRel);
        self.write_epoch.fetch_add(1, Ordering::AcqRel);
        self.invalidations.fetch_add(1, Ordering::Relaxed);
        match taxonomy {
            Some(tax) => {
                store.object_terms.remove(&(tax.to_owned(), object_id));
            }
            None => {
                store.object_terms.retain(|(_, oid), _| *oid != object_id);
            }
        }
        store.post_queries.retain(|(_, with_terms), _| !*with_terms);
    }

    fn get_user(&self, id: i64) -> Option<CachedRow> {
        let store = self.store.read().expect("shared cache lock");
        match store.users.get(&id) {
            Some(entry) if !entry.is_expired(self.ttl) => {
                self.record_hit();
                Some(entry.value.clone())
            }
            _ => {
                self.record_miss();
                None
            }
        }
    }

    fn contains_user(&self, id: i64) -> bool {
        let store = self.store.read().expect("shared cache lock");
        store
            .users
            .get(&id)
            .is_some_and(|entry| !entry.is_expired(self.ttl))
    }

    fn put_user(
        &self,
        id: i64,
        row: CachedRow,
        login: Option<Vec<u8>>,
        expected: EpochStamp,
    ) -> bool {
        if self.config.max_entries == 0 {
            return false;
        }
        let mut store = self.store.write().expect("shared cache lock");
        if self.current_epoch_locked(SharedGroup::Users) != expected {
            return false;
        }
        if !store.users.contains_key(&id) {
            self.maybe_evict(&mut store);
        }
        store
            .users
            .insert(id, CacheEntry::new(row, self.next_seq()));
        if let Some(login) = login {
            if !store.user_by_login.contains_key(&login) {
                self.maybe_evict(&mut store);
            }
            store
                .user_by_login
                .insert(login, CacheEntry::new(id, self.next_seq()));
        }
        true
    }

    fn get_user_id_by_login(&self, login: &[u8]) -> Option<i64> {
        let store = self.store.read().expect("shared cache lock");
        match store.user_by_login.get(login) {
            Some(entry) if !entry.is_expired(self.ttl) => {
                self.record_hit();
                Some(entry.value)
            }
            _ => {
                self.record_miss();
                None
            }
        }
    }

    fn remove_user(&self, id: i64) {
        let mut store = self.store.write().expect("shared cache lock");
        self.group_epochs[SharedGroup::Users.index()].fetch_add(1, Ordering::AcqRel);
        self.group_epochs[SharedGroup::UserMeta.index()].fetch_add(1, Ordering::AcqRel);
        self.write_epoch.fetch_add(1, Ordering::AcqRel);
        self.invalidations.fetch_add(1, Ordering::Relaxed);
        store.users.remove(&id);
        store.meta.remove(&(MetaGroup::User, id));
        store.user_by_login.retain(|_, entry| entry.value != id);
    }

    fn invalidate_group(&self, group: SharedGroup) {
        let mut store = self.store.write().expect("shared cache lock");
        self.group_epochs[group.index()].fetch_add(1, Ordering::AcqRel);
        self.write_epoch.fetch_add(1, Ordering::AcqRel);
        self.invalidations.fetch_add(1, Ordering::Relaxed);
        store.clear_group(group);
    }

    fn invalidate_table(&self, table: &str) {
        match table {
            "options" => self.invalidate_group(SharedGroup::Options),
            "comments" => self.invalidate_group(SharedGroup::Comments),
            "commentmeta" => self.invalidate_group(SharedGroup::CommentMeta),
            "posts" => self.invalidate_group(SharedGroup::Posts),
            "postmeta" => self.invalidate_group(SharedGroup::PostMeta),
            "terms" | "term_taxonomy" | "term_relationships" => {
                self.invalidate_group(SharedGroup::Terms);
                self.invalidate_group(SharedGroup::ObjectTerms);
            }
            "termmeta" => self.invalidate_group(SharedGroup::TermMeta),
            "users" => self.invalidate_group(SharedGroup::Users),
            "usermeta" => self.invalidate_group(SharedGroup::UserMeta),
            _ => self.flush(),
        }
    }

    fn invalidate_sql(&self, sql: &str) {
        let keyword = leading_sql_keyword(sql);
        if keyword.eq_ignore_ascii_case("SELECT")
            || keyword.eq_ignore_ascii_case("SHOW")
            || keyword.eq_ignore_ascii_case("DESCRIBE")
            || keyword.eq_ignore_ascii_case("DESC")
            || keyword.eq_ignore_ascii_case("EXPLAIN")
            || keyword.eq_ignore_ascii_case("SET")
            || keyword.eq_ignore_ascii_case("USE")
        {
            return;
        }
        // Scratch temporary-table probes do not modify persistent WordPress tables.
        if contains_ascii_icase(sql, "temporary") {
            return;
        }
        let mut matched = false;
        if contains_ascii_icase(sql, "options") {
            self.invalidate_group(SharedGroup::Options);
            matched = true;
        }
        if contains_ascii_icase(sql, "commentmeta") {
            self.invalidate_group(SharedGroup::CommentMeta);
            matched = true;
        }
        if contains_ascii_icase(sql, "comments") {
            self.invalidate_group(SharedGroup::Comments);
            matched = true;
        }
        if contains_ascii_icase(sql, "postmeta") {
            self.invalidate_group(SharedGroup::PostMeta);
            matched = true;
        }
        if contains_ascii_icase(sql, "posts") {
            self.invalidate_group(SharedGroup::Posts);
            matched = true;
        }
        if contains_ascii_icase(sql, "termmeta") {
            self.invalidate_group(SharedGroup::TermMeta);
            matched = true;
        }
        if contains_ascii_icase(sql, "terms")
            || contains_ascii_icase(sql, "term_taxonomy")
            || contains_ascii_icase(sql, "term_relationships")
        {
            self.invalidate_group(SharedGroup::Terms);
            self.invalidate_group(SharedGroup::ObjectTerms);
            matched = true;
        }
        if contains_ascii_icase(sql, "usermeta") {
            self.invalidate_group(SharedGroup::UserMeta);
            matched = true;
        }
        if contains_ascii_icase(sql, "users") {
            self.invalidate_group(SharedGroup::Users);
            matched = true;
        }
        if !matched {
            // Conservative fallback for TRUNCATE, DDL, or unrecognized table writes.
            self.flush();
        }
    }

    fn flush(&self) {
        let mut store = self.store.write().expect("shared cache lock");
        self.global_epoch.fetch_add(1, Ordering::AcqRel);
        self.write_epoch.fetch_add(1, Ordering::AcqRel);
        self.invalidations.fetch_add(1, Ordering::Relaxed);
        store.clear_all();
    }

    fn stats(&self) -> SharedCacheStats {
        let entries = self
            .store
            .read()
            .expect("shared cache lock")
            .total_entries();
        SharedCacheStats {
            hits: self.hits.load(Ordering::Relaxed),
            misses: self.misses.load(Ordering::Relaxed),
            entries,
            max_entries: self.config.max_entries,
            ttl_secs: self.config.ttl_secs,
            evictions: self.evictions.load(Ordering::Relaxed),
            invalidations: self.invalidations.load(Ordering::Relaxed),
            write_epoch: self.write_epoch.load(Ordering::Acquire),
        }
    }
}
