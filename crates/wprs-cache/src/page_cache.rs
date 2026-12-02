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

use bytes::Bytes;
use flate2::{Compression, write::GzEncoder};
use foldhash::fast::RandomState;
use hashbrown::{Equivalent, HashMap};
use std::{
    any::Any,
    fmt,
    hash::{Hash, Hasher},
    io::Write,
    sync::{
        Arc, OnceLock, RwLock,
        atomic::{AtomicU64, AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

const NUM_SHARDS: usize = 64;
const SHARD_MASK: usize = NUM_SHARDS - 1;
/// Skip caching responses larger than 4 MiB to keep memory bounded.
const MAX_CACHEABLE_BODY_BYTES: usize = 4 * 1024 * 1024;
/// Minimum payload size eligible for gzip compression.
pub const MIN_GZIP_BYTES: usize = 256;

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

#[inline]
fn hash_host_ci<H: Hasher>(host: &str, state: &mut H) {
    let bytes = host.as_bytes();
    if !bytes.iter().any(u8::is_ascii_uppercase) {
        bytes.hash(state);
        return;
    }
    let mut stack = [0u8; 256];
    if bytes.len() <= stack.len() {
        for (dst, &src) in stack.iter_mut().zip(bytes) {
            *dst = src.to_ascii_lowercase();
        }
        stack[..bytes.len()].hash(state);
    } else {
        let lower = host.to_ascii_lowercase();
        lower.as_bytes().hash(state);
    }
}

/// Canonical cache key for an anonymous `GET`/`HEAD` response.
#[derive(Clone, Debug, Eq)]
pub struct PageCacheKey {
    pub host: String,
    pub path: String,
    pub query: String,
    pub mobile: bool,
    pub ie: Option<bool>,
    pub origin: Vec<u8>,
    pub accept: Vec<u8>,
}

impl PartialEq for PageCacheKey {
    fn eq(&self, other: &Self) -> bool {
        self.mobile == other.mobile
            && self.ie == other.ie
            && self.path == other.path
            && self.query == other.query
            && self.host.eq_ignore_ascii_case(&other.host)
            && self.origin == other.origin
            && self.accept == other.accept
    }
}

impl Hash for PageCacheKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        hash_host_ci(&self.host, state);
        self.path.hash(state);
        self.query.hash(state);
        self.mobile.hash(state);
        self.ie.hash(state);
        self.origin.as_slice().hash(state);
        self.accept.as_slice().hash(state);
    }
}

impl PageCacheKey {
    #[inline]
    pub fn as_ref(&self) -> PageCacheKeyRef<'_> {
        PageCacheKeyRef {
            host: &self.host,
            path: &self.path,
            query: &self.query,
            mobile: self.mobile,
            ie: self.ie,
            origin: &self.origin,
            accept: &self.accept,
        }
    }
}

/// Zero-allocation borrowed lookup view of [`PageCacheKey`].
#[derive(Clone, Copy, Debug)]
pub struct PageCacheKeyRef<'a> {
    pub host: &'a str,
    pub path: &'a str,
    pub query: &'a str,
    pub mobile: bool,
    pub ie: Option<bool>,
    pub origin: &'a [u8],
    pub accept: &'a [u8],
}

impl PageCacheKeyRef<'_> {
    pub fn to_owned_key(self) -> PageCacheKey {
        PageCacheKey {
            host: self.host.to_ascii_lowercase(),
            path: self.path.to_owned(),
            query: self.query.to_owned(),
            mobile: self.mobile,
            ie: self.ie,
            origin: self.origin.to_vec(),
            accept: self.accept.to_vec(),
        }
    }
}

impl Hash for PageCacheKeyRef<'_> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        hash_host_ci(self.host, state);
        self.path.hash(state);
        self.query.hash(state);
        self.mobile.hash(state);
        self.ie.hash(state);
        self.origin.hash(state);
        self.accept.hash(state);
    }
}

impl Equivalent<PageCacheKey> for PageCacheKeyRef<'_> {
    #[inline]
    fn equivalent(&self, key: &PageCacheKey) -> bool {
        self.mobile == key.mobile
            && self.ie == key.ie
            && self.path == key.path
            && self.query == key.query
            && self.host.eq_ignore_ascii_case(&key.host)
            && self.origin == key.origin.as_slice()
            && self.accept == key.accept.as_slice()
    }
}

/// Cached immutable HTTP response payload shared zero-copy across concurrent readers.
#[derive(Clone)]
pub struct CachedHttpResponse {
    pub status: u16,
    pub headers: Arc<Vec<(String, String)>>,
    pub body: Bytes,
    pub gzip: Option<Bytes>,
    pub etag: Arc<str>,
    prebuilt: Arc<OnceLock<Arc<dyn Any + Send + Sync>>>,
}

impl fmt::Debug for CachedHttpResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CachedHttpResponse")
            .field("status", &self.status)
            .field("headers", &self.headers)
            .field("body_len", &self.body.len())
            .field("gzip_len", &self.gzip.as_ref().map(Bytes::len))
            .field("etag", &self.etag)
            .finish()
    }
}

impl CachedHttpResponse {
    /// Lazily attach and share a pre-parsed edge representation (e.g. pre-built
    /// `http::HeaderName` / `http::HeaderValue` lists) across all readers of
    /// this cached entry.
    pub fn get_or_init_prebuilt<T: Send + Sync + 'static>(
        &self,
        init: impl FnOnce() -> T,
    ) -> Option<Arc<T>> {
        let erased = self
            .prebuilt
            .get_or_init(|| Arc::new(init()) as Arc<dyn Any + Send + Sync>);
        Arc::downcast::<T>(Arc::clone(erased)).ok()
    }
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
    #[inline]
    fn is_expired(&self, ttl: Option<Duration>) -> bool {
        ttl.is_some_and(|limit| self.inserted_at.elapsed() >= limit)
    }
}

#[repr(align(64))]
struct PageShard {
    entries: RwLock<HashMap<PageCacheKey, PageEntry, RandomState>>,
    hits: AtomicU64,
    hits_304: AtomicU64,
    misses: AtomicU64,
}

impl Default for PageShard {
    fn default() -> Self {
        Self {
            entries: RwLock::new(HashMap::with_hasher(RandomState::default())),
            hits: AtomicU64::new(0),
            hits_304: AtomicU64::new(0),
            misses: AtomicU64::new(0),
        }
    }
}

#[repr(align(64))]
struct WriteCounters {
    entry_count: AtomicUsize,
    evict_cursor: AtomicUsize,
    seq: AtomicU64,
    stores: AtomicU64,
    bypasses: AtomicU64,
    evictions: AtomicU64,
    disabled_misses: AtomicU64,
}

impl Default for WriteCounters {
    fn default() -> Self {
        Self {
            entry_count: AtomicUsize::new(0),
            evict_cursor: AtomicUsize::new(0),
            seq: AtomicU64::new(0),
            stores: AtomicU64::new(0),
            bypasses: AtomicU64::new(0),
            evictions: AtomicU64::new(0),
            disabled_misses: AtomicU64::new(0),
        }
    }
}

fn hash_key_ref(key: &PageCacheKeyRef<'_>) -> usize {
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

#[inline]
fn starts_with_ascii_icase(s: &str, prefix: &str) -> bool {
    s.len() >= prefix.len() && s.as_bytes()[..prefix.len()].eq_ignore_ascii_case(prefix.as_bytes())
}

#[inline]
fn ends_with_ascii_icase(s: &str, suffix: &str) -> bool {
    s.len() >= suffix.len()
        && s.as_bytes()[s.len() - suffix.len()..].eq_ignore_ascii_case(suffix.as_bytes())
}

#[inline]
fn contains_ascii_icase(haystack: &str, needle: &str) -> bool {
    let h = haystack.as_bytes();
    let n = needle.as_bytes();
    !n.is_empty() && h.len() >= n.len() && h.windows(n.len()).any(|w| w.eq_ignore_ascii_case(n))
}

/// Returns true iff `Accept-Encoding` explicitly allows `gzip` (or `x-gzip`)
/// with a positive q-value (RFC 9110 §12.5.3). Absent header, `identity`, or
/// `gzip;q=0` returns `false`.
pub fn accepts_gzip(header: Option<&[u8]>) -> bool {
    let Some(raw) = header else {
        return false;
    };
    let Ok(text) = std::str::from_utf8(raw) else {
        return false;
    };
    // Fast-path rejection when neither "gzip" nor "GZIP" appears anywhere.
    if !contains_ascii_icase(text, "gzip") {
        return false;
    }
    for part in text.split(',') {
        let mut segments = part.split(';');
        let coding = segments.next().unwrap_or("").trim();
        if !coding.eq_ignore_ascii_case("gzip") && !coding.eq_ignore_ascii_case("x-gzip") {
            continue;
        }
        let mut q_positive = true;
        for param in segments {
            let param = param.trim();
            if let Some((name, val)) = param.split_once('=')
                && name.trim().eq_ignore_ascii_case("q")
                && let Ok(q) = val.trim().parse::<f32>()
                && q <= 0.0
            {
                q_positive = false;
                break;
            }
        }
        return q_positive;
    }
    false
}

/// Returns true when a `Content-Type` header names a text/JSON/XML/JS/CSS/SVG
/// payload that benefits from gzip compression.
pub fn is_compressible_content_type(content_type: &str) -> bool {
    let mime = content_type.split(';').next().unwrap_or("").trim();
    if mime.is_empty() {
        return false;
    }
    starts_with_ascii_icase(mime, "text/")
        || mime.eq_ignore_ascii_case("application/json")
        || mime.eq_ignore_ascii_case("application/javascript")
        || mime.eq_ignore_ascii_case("application/x-javascript")
        || mime.eq_ignore_ascii_case("application/xml")
        || mime.eq_ignore_ascii_case("image/svg+xml")
        || ends_with_ascii_icase(mime, "+json")
        || ends_with_ascii_icase(mime, "+xml")
}

/// Compress `body` with gzip at `level` when `body.len() >= MIN_GZIP_BYTES`
/// and compression actually shrinks the payload.
pub fn gzip_compress_bytes(body: &[u8], level: Compression) -> Option<Bytes> {
    if body.len() < MIN_GZIP_BYTES {
        return None;
    }
    let mut encoder = GzEncoder::new(Vec::with_capacity(body.len() / 2), level);
    encoder.write_all(body).ok()?;
    let compressed = encoder.finish().ok()?;
    if compressed.len() < body.len() {
        Some(Bytes::from(compressed))
    } else {
        None
    }
}

/// Pre-compress a cacheable HTTP response when its headers indicate an
/// uncompressed, transformable, compressible content type.
fn precompress_response(headers: &[(String, String)], body: &[u8]) -> Option<Bytes> {
    if body.len() < MIN_GZIP_BYTES {
        return None;
    }
    let mut compressible = false;
    for (name, value) in headers {
        if name.eq_ignore_ascii_case("content-encoding") {
            return None;
        }
        if name.eq_ignore_ascii_case("cache-control") && contains_ascii_icase(value, "no-transform")
        {
            return None;
        }
        if name.eq_ignore_ascii_case("content-type") && is_compressible_content_type(value) {
            compressible = true;
        }
    }
    if !compressible {
        return None;
    }
    gzip_compress_bytes(body, Compression::new(4))
}

/// Returns true when a cookie name marks a session/commenter/post-password
/// request that must bypass anonymous full-page caching.
#[inline]
pub fn is_uncacheable_cookie_name(name: &[u8]) -> bool {
    name.starts_with(b"wordpress_logged_in_")
        || name.starts_with(b"wordpress_sec_")
        || name.starts_with(b"comment_author_")
        || name.starts_with(b"wp-postpass_")
        || name.starts_with(b"wp-settings-")
        || name.starts_with(b"wordpressuser_")
        || name.starts_with(b"wordpresspass_")
}

/// Allocation-free request eligibility check (caller supplies whether any
/// uncacheable WordPress auth/commenter/post-password cookie was seen).
pub fn is_request_cacheable_parts(
    method: &str,
    path: &str,
    query: &str,
    has_uncacheable_cookie: bool,
    authorization: bool,
    wp_nonce: bool,
    method_override: bool,
) -> bool {
    if method != "GET" && method != "HEAD" {
        return false;
    }
    if has_uncacheable_cookie || authorization || wp_nonce || method_override {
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
    true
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
    let has_uncacheable_cookie = cookies
        .iter()
        .any(|(name, _)| is_uncacheable_cookie_name(name));
    is_request_cacheable_parts(
        method,
        path,
        query,
        has_uncacheable_cookie,
        authorization,
        wp_nonce,
        method_override,
    )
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
        if name.eq_ignore_ascii_case("cache-control")
            && (contains_ascii_icase(value, "private") || contains_ascii_icase(value, "no-store"))
        {
            return false;
        }
    }
    true
}

/// 64-shard, write-epoch-invalidated anonymous HTTP response cache.
pub struct PageCache {
    config: PageCacheConfig,
    ttl: Option<Duration>,
    write_epoch: Arc<AtomicU64>,
    shards: [PageShard; NUM_SHARDS],
    counters: WriteCounters,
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
            write_epoch: write_epoch.unwrap_or_else(|| Arc::new(AtomicU64::new(1))),
            shards: std::array::from_fn(|_| PageShard::default()),
            counters: WriteCounters::default(),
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
        self.counters.bypasses.fetch_add(1, Ordering::Relaxed);
    }

    /// Zero-allocation lookup using a borrowed [`PageCacheKeyRef`]. If
    /// `if_none_match` matches the cached entry's ETag (and status is 200),
    /// returns [`PageCacheLookup::NotModified`].
    pub fn lookup_ref(
        &self,
        key: &PageCacheKeyRef<'_>,
        if_none_match: Option<&[u8]>,
    ) -> PageCacheLookup {
        if self.config.max_entries == 0 {
            self.counters
                .disabled_misses
                .fetch_add(1, Ordering::Relaxed);
            return PageCacheLookup::Miss;
        }
        let epoch = self.current_epoch();
        let shard = &self.shards[hash_key_ref(key)];
        let guard = shard.entries.read().expect("page cache lock");
        if let Some(entry) = guard.get(key)
            && entry.epoch == epoch
            && !entry.is_expired(self.ttl)
        {
            if entry.response.status == 200
                && let Some(inm) = if_none_match
                && if_none_match_matches(inm, &entry.response.etag)
            {
                shard.hits.fetch_add(1, Ordering::Relaxed);
                shard.hits_304.fetch_add(1, Ordering::Relaxed);
                return PageCacheLookup::NotModified {
                    etag: Arc::clone(&entry.response.etag),
                    headers: Arc::clone(&entry.response.headers),
                };
            }
            shard.hits.fetch_add(1, Ordering::Relaxed);
            return PageCacheLookup::Hit(entry.response.clone());
        }
        shard.misses.fetch_add(1, Ordering::Relaxed);
        PageCacheLookup::Miss
    }

    /// Look up a cached response for `key`. If `if_none_match` matches the
    /// cached entry's ETag (and status is 200), returns
    /// [`PageCacheLookup::NotModified`].
    #[inline]
    pub fn lookup(&self, key: &PageCacheKey, if_none_match: Option<&[u8]>) -> PageCacheLookup {
        self.lookup_ref(&key.as_ref(), if_none_match)
    }

    /// Store a cacheable response if `expected_epoch` still matches the current
    /// `write_epoch`. Attaches an `ETag` header when one is not already present,
    /// pre-compresses compressible bodies into `gzip`, and returns the stored
    /// [`CachedHttpResponse`] (or `None` if skipped).
    pub fn store(
        &self,
        key: PageCacheKey,
        status: u16,
        mut headers: Vec<(String, String)>,
        body: impl Into<Bytes>,
        expected_epoch: u64,
    ) -> Option<CachedHttpResponse> {
        let body: Bytes = body.into();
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
        let gzip = precompress_response(&headers, &body);
        let response = CachedHttpResponse {
            status,
            headers: Arc::new(headers),
            body,
            gzip,
            etag: Arc::from(etag_str),
            prebuilt: Arc::new(OnceLock::new()),
        };

        let shard_idx = hash_key_ref(&key.as_ref());
        let max_entries = self.config.max_entries;
        if self.counters.entry_count.load(Ordering::Relaxed) >= max_entries {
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
            self.counters
                .entry_count
                .fetch_sub(cleaned, Ordering::Relaxed);
            self.counters
                .evictions
                .fetch_add(cleaned as u64, Ordering::Relaxed);
        }
        let seq = self
            .counters
            .seq
            .fetch_add(1, Ordering::Relaxed)
            .wrapping_add(1);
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
            self.counters.entry_count.fetch_add(1, Ordering::Relaxed);
        }
        self.counters.stores.fetch_add(1, Ordering::Relaxed);
        Some(response)
    }

    fn evict_until_below(&self, max_entries: usize, current_epoch: u64) {
        let start = self.counters.evict_cursor.fetch_add(1, Ordering::Relaxed) & SHARD_MASK;
        // Pass 1: drop stale-epoch or TTL-expired entries across shards.
        for step in 0..NUM_SHARDS {
            if self.counters.entry_count.load(Ordering::Relaxed) < max_entries {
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
                self.counters
                    .entry_count
                    .fetch_sub(removed, Ordering::Relaxed);
                self.counters
                    .evictions
                    .fetch_add(removed as u64, Ordering::Relaxed);
            }
        }
        // Pass 2: evict oldest entries from populated shards.
        for step in 0..NUM_SHARDS {
            if self.counters.entry_count.load(Ordering::Relaxed) < max_entries {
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
                self.counters.entry_count.fetch_sub(1, Ordering::Relaxed);
                self.counters.evictions.fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    pub fn stats(&self) -> PageCacheStats {
        let epoch = self.current_epoch();
        let mut live = 0usize;
        let mut hits = 0u64;
        let mut hits_304 = 0u64;
        let mut misses = self.counters.disabled_misses.load(Ordering::Relaxed);
        for shard in &self.shards {
            hits += shard.hits.load(Ordering::Relaxed);
            hits_304 += shard.hits_304.load(Ordering::Relaxed);
            misses += shard.misses.load(Ordering::Relaxed);
            let guard = shard.entries.read().expect("page cache lock");
            live += guard
                .values()
                .filter(|e| e.epoch == epoch && !e.is_expired(self.ttl))
                .count();
        }
        PageCacheStats {
            hits,
            hits_304,
            misses,
            stores: self.counters.stores.load(Ordering::Relaxed),
            bypasses: self.counters.bypasses.load(Ordering::Relaxed),
            entries: live,
            max_entries: self.config.max_entries,
            ttl_secs: self.config.ttl_secs,
            evictions: self.counters.evictions.load(Ordering::Relaxed),
            write_epoch: epoch,
        }
    }
}
