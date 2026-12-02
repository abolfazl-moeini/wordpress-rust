//! Strictly-coherent, sharded anonymous full-page HTTP response micro-cache.
//!
//! Opt-in (`[cache] page_cache = true`, default `false`). Only caches anonymous
//! `GET`/`HEAD` responses that carry no authentication/commenter/post-password
//! cookies, no `Set-Cookie`, and no `Cache-Control: private` / `no-store`.
//!
//! Every entry records the global database `write_epoch` captured *before*
//! request execution. Any database write (reported via `Database::with_write_observer`)
//! or `wp cache flush` atomically increments `write_epoch`, instantly invalidating
//! every cached response across all 64 shards in O(1) without a global lock.

use std::{
    collections::HashMap,
    fmt,
    hash::{Hash, Hasher},
    sync::{
        Arc, RwLock,
        atomic::{AtomicU64, AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

const NUM_SHARDS: usize = 64;
const SHARD_MASK: usize = NUM_SHARDS - 1;
/// Skip caching responses larger than 4 MiB to keep memory bounded.
const MAX_CACHEABLE_BODY_BYTES: usize = 4 * 1024 * 1024;

/// Configuration for [`PageCache`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageCacheConfig {
    /// Maximum cached responses across all shards before eviction.
    pub max_entries: usize,
    /// Entry TTL in seconds (`0` disables TTL expiry; entries still invalidate
    /// immediately on any database write epoch bump).
    pub ttl_secs: u64,
}

impl Default for PageCacheConfig {
    fn default() -> Self {
        Self {
            max_entries: 1_000,
            ttl_secs: 60,
        }
    }
}

/// Snapshot of [`PageCache`] runtime counters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PageCacheStats {
    pub hits: u64,
    pub hits_304: u64,
    pub misses: u64,
    pub stores: u64,
    pub bypasses: u64,
    pub entries: usize,
    pub max_entries: usize,
    pub ttl_secs: u64,
    pub evictions: u64,
    pub write_epoch: u64,
}

/// Canonical cache key for an anonymous `GET`/`HEAD` response.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PageCacheKey {
    pub host: String,
    pub path: String,
    pub query: String,
    pub mobile: bool,
    pub ie: Option<bool>,
    pub origin: Vec<u8>,
    pub accept: Vec<u8>,
}

/// Cached immutable HTTP response payload shared zero-copy across concurrent readers.
#[derive(Clone, Debug)]
pub struct CachedHttpResponse {
    pub status: u16,
    pub headers: Arc<Vec<(String, String)>>,
    pub body: Arc<[u8]>,
    pub etag: Arc<str>,
}

/// Result of a [`PageCache::lookup`] call.
#[derive(Clone, Debug)]
pub enum PageCacheLookup {
    Hit(CachedHttpResponse),
    NotModified {
        etag: Arc<str>,
        headers: Arc<Vec<(String, String)>>,
    },
    Miss,
}

struct PageEntry {
    response: CachedHttpResponse,
    epoch: u64,
    inserted_at: Instant,
    seq: u64,
}

impl PageEntry {
    fn is_expired(&self, ttl: Option<Duration>) -> bool {
        ttl.is_some_and(|limit| self.inserted_at.elapsed() >= limit)
    }
}

#[repr(align(64))]
struct PageShard {
    entries: RwLock<HashMap<PageCacheKey, PageEntry>>,
}

impl Default for PageShard {
    fn default() -> Self {
        Self {
            entries: RwLock::new(HashMap::new()),
        }
    }
}

fn hash_key(key: &PageCacheKey) -> usize {
    struct FnvHasher(u64);
    impl Hasher for FnvHasher {
        fn finish(&self) -> u64 {
            let mut x = self.0;
            x ^= x >> 33;
            x = x.wrapping_mul(0xff51_afd7_ed55_8ccd);
            x ^= x >> 33;
            x
        }
        fn write(&mut self, bytes: &[u8]) {
            for &b in bytes {
                self.0 ^= u64::from(b);
                self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
            }
        }
    }
    let mut h = FnvHasher(0xcbf2_9ce4_8422_2325);
    key.hash(&mut h);
    (h.finish() as usize) & SHARD_MASK
}

/// Fast 128-bit content fingerprint formatted as an HTTP ETag (`"wprs-..."`).
pub fn compute_etag(status: u16, body: &[u8]) -> String {
    let mut h1: u64 = 0xcbf2_9ce4_8422_2325 ^ u64::from(status);
    let mut h2: u64 = 0x9e37_79b9_7f4a_7c15 ^ (body.len() as u64);
    let (chunks, remainder) = body.as_chunks::<8>();
    for chunk in chunks {
        let word = u64::from_le_bytes(*chunk);
        h1 ^= word;
        h1 = h1.wrapping_mul(0x0000_0100_0000_01b3).rotate_left(13);
        h2 = h2
            .wrapping_add(word.wrapping_mul(0xbf58_476d_1ce4_e5b9))
            .rotate_right(17);
    }
    for &b in remainder {
        h1 ^= u64::from(b);
        h1 = h1.wrapping_mul(0x0000_0100_0000_01b3);
        h2 ^= u64::from(b).wrapping_mul(0x94d0_49bb_1331_11eb);
        h2 = h2.rotate_left(7);
    }
    h1 ^= h1 >> 30;
    h1 = h1.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h1 ^= h1 >> 27;
    h2 ^= h2 >> 30;
    h2 = h2.wrapping_mul(0x94d0_49bb_1331_11eb);
    h2 ^= h2 >> 31;
    format!("\"wprs-{:x}-{h1:016x}{h2:016x}\"", body.len())
}

/// Returns true if an `If-None-Match` header value matches `etag` using HTTP
/// weak comparison (RFC 9110 §13.1.2).
pub fn if_none_match_matches(if_none_match: &[u8], etag: &str) -> bool {
    let Ok(header) = std::str::from_utf8(if_none_match) else {
        return false;
    };
    fn normalize(tag: &str) -> &str {
        let t = tag.trim();
        t.strip_prefix("W/")
            .or_else(|| t.strip_prefix("w/"))
            .unwrap_or(t)
    }
    let target = normalize(etag);
    for part in header.split(',') {
        let trimmed = part.trim();
        if trimmed == "*" || (!trimmed.is_empty() && normalize(trimmed) == target) {
            return true;
        }
    }
    false
}

/// Returns true when a request is eligible for anonymous page caching.
#[allow(clippy::too_many_arguments)]
pub fn is_request_cacheable(
    method: &str,
    path: &str,
    query: &str,
    cookies: &[(Vec<u8>, Vec<u8>)],
    authorization: bool,
    wp_nonce: bool,
    method_override: bool,
) -> bool {
    if method != "GET" && method != "HEAD" {
        return false;
    }
    if authorization || wp_nonce || method_override {
        return false;
    }
    if path.starts_with("/wp-admin")
        || path.starts_with("/__wprs/")
        || matches!(
            path,
            "/wp-login.php"
                | "/wp-cron.php"
                | "/xmlrpc.php"
                | "/wp-comments-post.php"
                | "/wp-signup.php"
                | "/wp-activate.php"
                | "/wp-trackback.php"
        )
    {
        return false;
    }
    // Bypass preview, customizer, and nonce-bearing URLs.
    if !query.is_empty() {
        for pair in query.split('&') {
            let name = pair.split('=').next().unwrap_or(pair);
            if matches!(
                name,
                "preview"
                    | "preview_id"
                    | "preview_nonce"
                    | "customize_changeset_uuid"
                    | "customize_theme"
                    | "_wpnonce"
            ) {
                return false;
            }
        }
    }
    // Bypass whenever any WordPress auth, commenter, post-password, or
    // settings cookie is present.
    for (name, _) in cookies {
        if name.starts_with(b"wordpress_logged_in_")
            || name.starts_with(b"wordpress_sec_")
            || name.starts_with(b"comment_author_")
            || name.starts_with(b"wp-postpass_")
            || name.starts_with(b"wp-settings-")
            || name.starts_with(b"wordpressuser_")
            || name.starts_with(b"wordpresspass_")
        {
            return false;
        }
    }
    true
}

/// Returns true when a rendered response is safe to store in [`PageCache`].
pub fn is_response_cacheable(status: u16, headers: &[(String, String)], body_len: usize) -> bool {
    if !matches!(status, 200 | 301 | 404) {
        return false;
    }
    if body_len > MAX_CACHEABLE_BODY_BYTES {
        return false;
    }
    for (name, value) in headers {
        if name.eq_ignore_ascii_case("set-cookie") {
            return false;
        }
        if name.eq_ignore_ascii_case("cache-control") {
            let lower = value.to_ascii_lowercase();
            if lower.contains("private") || lower.contains("no-store") {
                return false;
            }
        }
    }
    true
}

/// 64-shard, write-epoch-invalidated anonymous HTTP response cache.
pub struct PageCache {
    config: PageCacheConfig,
    ttl: Option<Duration>,
    shards: [PageShard; NUM_SHARDS],
    write_epoch: Arc<AtomicU64>,
    entry_count: AtomicUsize,
    evict_cursor: AtomicUsize,
    seq: AtomicU64,
    hits: AtomicU64,
    hits_304: AtomicU64,
    misses: AtomicU64,
    stores: AtomicU64,
    bypasses: AtomicU64,
    evictions: AtomicU64,
}

impl fmt::Debug for PageCache {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PageCache")
            .field("config", &self.config)
            .field("stats", &self.stats())
            .finish()
    }
}

impl PageCache {
    /// Construct a page cache driven by `write_epoch`. Sharing the same
    /// `Arc<AtomicU64>` with [`crate::SharedObjectCache`] guarantees that every
    /// object-cache invalidation or DB write invalidates all cached pages at
    /// once in O(1).
    pub fn new(config: PageCacheConfig, write_epoch: Option<Arc<AtomicU64>>) -> Self {
        let ttl = (config.ttl_secs > 0).then(|| Duration::from_secs(config.ttl_secs));
        Self {
            config,
            ttl,
            shards: std::array::from_fn(|_| PageShard::default()),
            write_epoch: write_epoch.unwrap_or_else(|| Arc::new(AtomicU64::new(1))),
            entry_count: AtomicUsize::new(0),
            evict_cursor: AtomicUsize::new(0),
            seq: AtomicU64::new(0),
            hits: AtomicU64::new(0),
            hits_304: AtomicU64::new(0),
            misses: AtomicU64::new(0),
            stores: AtomicU64::new(0),
            bypasses: AtomicU64::new(0),
            evictions: AtomicU64::new(0),
        }
    }

    #[inline]
    pub fn current_epoch(&self) -> u64 {
        self.write_epoch.load(Ordering::Acquire)
    }

    /// Increment the write epoch (called when `PageCache` is active without a
    /// `SharedObjectCache` write observer).
    #[inline]
    pub fn invalidate_all(&self) {
        self.write_epoch.fetch_add(1, Ordering::AcqRel);
    }

    #[inline]
    pub fn record_bypass(&self) {
        self.bypasses.fetch_add(1, Ordering::Relaxed);
    }

    /// Look up a cached response for `key`. If `if_none_match` matches the
    /// cached entry's ETag (and status is 200), returns
    /// [`PageCacheLookup::NotModified`].
    pub fn lookup(&self, key: &PageCacheKey, if_none_match: Option<&[u8]>) -> PageCacheLookup {
        if self.config.max_entries == 0 {
            self.misses.fetch_add(1, Ordering::Relaxed);
            return PageCacheLookup::Miss;
        }
        let epoch = self.current_epoch();
        let shard = &self.shards[hash_key(key)];
        let guard = shard.entries.read().expect("page cache lock");
        if let Some(entry) = guard.get(key)
            && entry.epoch == epoch
            && !entry.is_expired(self.ttl)
        {
            if entry.response.status == 200
                && let Some(inm) = if_none_match
                && if_none_match_matches(inm, &entry.response.etag)
            {
                self.hits.fetch_add(1, Ordering::Relaxed);
                self.hits_304.fetch_add(1, Ordering::Relaxed);
                return PageCacheLookup::NotModified {
                    etag: Arc::clone(&entry.response.etag),
                    headers: Arc::clone(&entry.response.headers),
                };
            }
            self.hits.fetch_add(1, Ordering::Relaxed);
            return PageCacheLookup::Hit(entry.response.clone());
        }
        self.misses.fetch_add(1, Ordering::Relaxed);
        PageCacheLookup::Miss
    }

    /// Store a cacheable response if `expected_epoch` still matches the current
    /// `write_epoch`. Attaches an `ETag` header when one is not already present
    /// and returns the stored [`CachedHttpResponse`] (or `None` if skipped).
    pub fn store(
        &self,
        key: PageCacheKey,
        status: u16,
        mut headers: Vec<(String, String)>,
        body: Vec<u8>,
        expected_epoch: u64,
    ) -> Option<CachedHttpResponse> {
        if self.config.max_entries == 0 || !is_response_cacheable(status, &headers, body.len()) {
            return None;
        }
        if self.current_epoch() != expected_epoch {
            return None;
        }
        let existing_etag = headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case("etag"))
            .map(|(_, v)| v.clone());
        let etag_str = match existing_etag {
            Some(tag) => tag,
            None => {
                let tag = compute_etag(status, &body);
                headers.push(("ETag".to_owned(), tag.clone()));
                tag
            }
        };
        let response = CachedHttpResponse {
            status,
            headers: Arc::new(headers),
            body: Arc::from(body),
            etag: Arc::from(etag_str),
        };

        let shard_idx = hash_key(&key);
        let max_entries = self.config.max_entries;
        if self.entry_count.load(Ordering::Relaxed) >= max_entries {
            self.evict_until_below(max_entries, expected_epoch);
        }

        let shard = &self.shards[shard_idx];
        let mut guard = shard.entries.write().expect("page cache lock");
        if self.current_epoch() != expected_epoch {
            return None;
        }
        // Clean stale/expired entries inside this shard before inserting.
        let before = guard.len();
        guard.retain(|_, e| e.epoch == expected_epoch && !e.is_expired(self.ttl));
        let cleaned = before - guard.len();
        if cleaned > 0 {
            self.entry_count.fetch_sub(cleaned, Ordering::Relaxed);
            self.evictions.fetch_add(cleaned as u64, Ordering::Relaxed);
        }
        let seq = self.seq.fetch_add(1, Ordering::Relaxed).wrapping_add(1);
        let existed = guard
            .insert(
                key,
                PageEntry {
                    response: response.clone(),
                    epoch: expected_epoch,
                    inserted_at: Instant::now(),
                    seq,
                },
            )
            .is_some();
        if !existed {
            self.entry_count.fetch_add(1, Ordering::Relaxed);
        }
        self.stores.fetch_add(1, Ordering::Relaxed);
        Some(response)
    }

    fn evict_until_below(&self, max_entries: usize, current_epoch: u64) {
        let start = self.evict_cursor.fetch_add(1, Ordering::Relaxed) & SHARD_MASK;
        // Pass 1: drop stale-epoch or TTL-expired entries across shards.
        for step in 0..NUM_SHARDS {
            if self.entry_count.load(Ordering::Relaxed) < max_entries {
                return;
            }
            let idx = (start + step) & SHARD_MASK;
            let mut guard = self.shards[idx].entries.write().expect("page cache lock");
            if guard.is_empty() {
                continue;
            }
            let before = guard.len();
            guard.retain(|_, e| e.epoch == current_epoch && !e.is_expired(self.ttl));
            let removed = before - guard.len();
            if removed > 0 {
                self.entry_count.fetch_sub(removed, Ordering::Relaxed);
                self.evictions.fetch_add(removed as u64, Ordering::Relaxed);
            }
        }
        // Pass 2: evict oldest entries from populated shards.
        for step in 0..NUM_SHARDS {
            if self.entry_count.load(Ordering::Relaxed) < max_entries {
                return;
            }
            let idx = (start + step) & SHARD_MASK;
            let mut guard = self.shards[idx].entries.write().expect("page cache lock");
            if guard.is_empty() {
                continue;
            }
            let oldest_key = guard
                .iter()
                .min_by_key(|(_, e)| e.seq)
                .map(|(k, _)| k.clone());
            if let Some(k) = oldest_key
                && guard.remove(&k).is_some()
            {
                self.entry_count.fetch_sub(1, Ordering::Relaxed);
                self.evictions.fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    pub fn stats(&self) -> PageCacheStats {
        let epoch = self.current_epoch();
        let mut live = 0usize;
        for shard in &self.shards {
            let guard = shard.entries.read().expect("page cache lock");
            live += guard
                .values()
                .filter(|e| e.epoch == epoch && !e.is_expired(self.ttl))
                .count();
        }
        PageCacheStats {
            hits: self.hits.load(Ordering::Relaxed),
            hits_304: self.hits_304.load(Ordering::Relaxed),
            misses: self.misses.load(Ordering::Relaxed),
            stores: self.stores.load(Ordering::Relaxed),
            bypasses: self.bypasses.load(Ordering::Relaxed),
            entries: live,
            max_entries: self.config.max_entries,
            ttl_secs: self.config.ttl_secs,
            evictions: self.evictions.load(Ordering::Relaxed),
            write_epoch: epoch,
        }
    }
}
