use std::{
    sync::{Arc, Barrier},
    thread,
    time::Duration,
};
use wprs_cache::{
    CommentQueryCacheEntry, MetaGroup, ObjectCache, PersistentCache, SharedCacheConfig,
    SharedGroup, SharedObjectCache,
};
use wprs_php::{Key, PhpArray, Value};

fn sample_alloptions(site_name: &[u8]) -> Value {
    let mut arr = PhpArray::new();
    arr.insert(
        Key::from_bytes(b"blogname".to_vec()),
        Value::String(site_name.to_vec()),
    );
    arr.insert(
        Key::from_bytes(b"siteurl".to_vec()),
        Value::String(b"https://example.test".to_vec()),
    );
    Value::Array(arr)
}

#[test]
fn cross_request_hits_and_write_invalidation() {
    let shared: Arc<dyn PersistentCache> = Arc::new(SharedObjectCache::new(SharedCacheConfig {
        max_entries: 1000,
        ttl_secs: 60,
    }));

    // Request 1 populates alloptions, post, meta, comment, term, object_terms, user.
    {
        let mut req1 = ObjectCache::with_shared(false, 1, Some(Arc::clone(&shared)));
        assert!(req1.get_alloptions_ref(false).is_none());
        assert!(req1.add_alloptions(sample_alloptions(b"First"), true));

        let post = vec![
            ("ID".to_string(), Some(b"42".to_vec())),
            ("post_title".to_string(), Some(b"Hello".to_vec())),
        ];
        assert!(req1.get_post(42).is_none());
        req1.add_post(42, post.clone());
        req1.set_meta(MetaGroup::Post, 42, vec![(b"k".to_vec(), b"v".to_vec())]);
        req1.set_post_query("home".into(), true, vec![post.clone()]);

        let comment = vec![("comment_ID".to_string(), Some(b"7".to_vec()))];
        req1.add_comment(7, comment);
        req1.set_comment_query("c7".into(), CommentQueryCacheEntry::Count(1));

        let term = vec![("term_id".to_string(), Some(b"3".to_vec()))];
        req1.add_term(3, term);
        req1.set_object_terms("category", 42, vec![3]);

        let user = vec![
            ("ID".to_string(), Some(b"1".to_vec())),
            ("user_login".to_string(), Some(b"admin".to_vec())),
        ];
        req1.add_user(1, user, Some(b"admin".to_vec()));
    }

    // Request 2 hits everything from the shared cache without touching DB.
    {
        let mut req2 = ObjectCache::with_shared(false, 1, Some(Arc::clone(&shared)));
        let all = req2.get_alloptions_ref(false).expect("alloptions L2 hit");
        if let Value::Array(arr) = all {
            assert_eq!(
                arr.get_bytes(b"blogname"),
                Some(&Value::String(b"First".to_vec()))
            );
        } else {
            panic!("expected array");
        }
        assert!(req2.has_post(42));
        assert_eq!(
            req2.get_post(42).unwrap()[1].1.as_deref(),
            Some(b"Hello".as_slice())
        );
        assert!(req2.has_meta(MetaGroup::Post, 42));
        assert_eq!(
            req2.get_meta(MetaGroup::Post, 42),
            Some([(b"k".to_vec(), b"v".to_vec())].as_slice())
        );
        assert!(req2.get_post_query("home", true).is_some());
        assert!(req2.has_comment(7));
        assert!(matches!(
            req2.get_comment_query("c7"),
            Some(CommentQueryCacheEntry::Count(1))
        ));
        assert!(req2.has_term(3));
        assert_eq!(req2.get_object_terms("category", 42), Some(vec![3]));
        assert!(req2.has_user(1));
        assert_eq!(req2.get_user_id_by_login(b"admin"), Some(1));
    }

    // SQL write on wp_posts invalidates posts & post queries, NOT options or users.
    shared.invalidate_sql("UPDATE `wp_posts` SET post_title = 'New' WHERE ID = 42");
    {
        let mut req3 = ObjectCache::with_shared(false, 1, Some(Arc::clone(&shared)));
        assert!(!req3.has_post(42));
        assert!(req3.get_post(42).is_none());
        assert!(req3.get_post_query("home", true).is_none());
        // Options and users are untouched.
        assert!(req3.get_alloptions_ref(false).is_some());
        assert!(req3.has_user(1));
    }

    // SELECT and CREATE TEMPORARY TABLE must NOT invalidate anything.
    let epoch_before = shared.stats().write_epoch;
    shared.invalidate_sql("SELECT * FROM wp_options");
    shared.invalidate_sql("CREATE TEMPORARY TABLE `wprs_probe` LIKE `wp_options`");
    assert_eq!(shared.stats().write_epoch, epoch_before);

    // SQL write on wp_options invalidates options.
    shared.invalidate_sql(
        "UPDATE `wp_options` SET option_value = 'Second' WHERE option_name = 'blogname'",
    );
    {
        let mut req4 = ObjectCache::with_shared(false, 1, Some(Arc::clone(&shared)));
        assert!(req4.get_alloptions_ref(false).is_none());
        assert!(req4.add_alloptions(sample_alloptions(b"Second"), true));
    }
    {
        let mut req5 = ObjectCache::with_shared(false, 1, Some(Arc::clone(&shared)));
        let Value::Array(arr) = req5.get_alloptions_ref(false).unwrap() else {
            panic!("expected array");
        };
        assert_eq!(
            arr.get_bytes(b"blogname"),
            Some(&Value::String(b"Second".to_vec()))
        );
    }

    // Explicit flush clears everything across requests (wp cache flush).
    {
        let mut req6 = ObjectCache::with_shared(false, 1, Some(Arc::clone(&shared)));
        assert!(req6.flush());
    }
    {
        let mut req7 = ObjectCache::with_shared(false, 1, Some(Arc::clone(&shared)));
        assert!(req7.get_alloptions_ref(false).is_none());
        assert!(!req7.has_user(1));
        assert!(!req7.has_term(3));
    }
}

#[test]
fn epoch_prevents_stale_writeback_after_concurrent_invalidation() {
    let shared: Arc<dyn PersistentCache> = Arc::new(SharedObjectCache::new(SharedCacheConfig {
        max_entries: 100,
        ttl_secs: 60,
    }));

    // Reader starts and sees a miss on post 10 (captures epoch E).
    let mut reader = ObjectCache::with_shared(false, 1, Some(Arc::clone(&shared)));
    assert!(reader.get_post(10).is_none());

    // Writer commits an UPDATE to wp_posts while reader is still querying DB.
    shared.invalidate_sql("UPDATE wp_posts SET post_title = 'Fresh' WHERE ID = 10");

    // Slow reader tries to populate L2 with the stale pre-write row.
    reader.add_post(10, vec![("post_title".into(), Some(b"Stale".to_vec()))]);

    // A subsequent request must NOT see the stale row in shared cache.
    let mut next = ObjectCache::with_shared(false, 1, Some(Arc::clone(&shared)));
    assert!(!next.has_post(10));
    assert!(next.get_post(10).is_none());

    // Next request reads fresh data and populates L2 cleanly.
    next.add_post(10, vec![("post_title".into(), Some(b"Fresh".to_vec()))]);
    let mut third = ObjectCache::with_shared(false, 1, Some(Arc::clone(&shared)));
    assert_eq!(
        third.get_post(10).unwrap()[0].1.as_deref(),
        Some(b"Fresh".as_slice())
    );
}

#[test]
fn bounded_eviction_and_ttl_expiry() {
    let shared: Arc<dyn PersistentCache> = Arc::new(SharedObjectCache::new(SharedCacheConfig {
        max_entries: 10,
        ttl_secs: 0,
    }));
    let mut cache = ObjectCache::with_shared(false, 1, Some(Arc::clone(&shared)));
    for id in 1..=35 {
        cache.add_post(id, vec![("ID".into(), Some(id.to_string().into_bytes()))]);
    }
    let stats = shared.stats();
    assert!(
        stats.entries <= 10,
        "entries {} exceeded max_entries 10",
        stats.entries
    );
    assert!(stats.evictions > 0);

    // TTL expiry test (1 second TTL).
    let ttl_shared: Arc<dyn PersistentCache> =
        Arc::new(SharedObjectCache::new(SharedCacheConfig {
            max_entries: 100,
            ttl_secs: 1,
        }));
    {
        let mut c1 = ObjectCache::with_shared(false, 1, Some(Arc::clone(&ttl_shared)));
        c1.add_post(1, vec![("ID".into(), Some(b"1".to_vec()))]);
    }
    {
        let mut c2 = ObjectCache::with_shared(false, 1, Some(Arc::clone(&ttl_shared)));
        assert!(c2.get_post(1).is_some());
    }
    thread::sleep(Duration::from_millis(1100));
    {
        let mut c3 = ObjectCache::with_shared(false, 1, Some(Arc::clone(&ttl_shared)));
        assert!(c3.get_post(1).is_none());
    }
}

#[test]
fn request_private_groups_and_filtered_alloptions_never_leak_across_requests() {
    let shared: Arc<dyn PersistentCache> = Arc::new(SharedObjectCache::new(SharedCacheConfig {
        max_entries: 100,
        ttl_secs: 60,
    }));

    // Request 1 stores user/auth-specific data in default/counts groups and a
    // filtered (non-shareable) alloptions copy.
    {
        let mut req1 = ObjectCache::with_shared(false, 1, Some(Arc::clone(&shared)));
        req1.set(
            &Value::String(b"current_user_secret".to_vec()),
            Value::String(b"admin-only".to_vec()),
            b"default",
            0,
        )
        .unwrap();
        req1.set(
            &Value::String(b"posts-readable".to_vec()),
            Value::Int(99),
            b"counts",
            0,
        )
        .unwrap();
        req1.add_alloptions(sample_alloptions(b"FilteredForUser1"), false);
        req1.suspend_additions(&Value::Bool(true));
    }

    // Request 2 must NOT see any of request 1's private groups, filtered
    // alloptions, or suspension flag.
    {
        let mut req2 = ObjectCache::with_shared(false, 1, Some(Arc::clone(&shared)));
        assert!(
            !req2
                .get(
                    &Value::String(b"current_user_secret".to_vec()),
                    b"default",
                    false
                )
                .unwrap()
                .found
        );
        assert!(
            !req2
                .get(&Value::String(b"posts-readable".to_vec()), b"counts", false)
                .unwrap()
                .found
        );
        assert!(req2.get_alloptions_ref(false).is_none());
        assert!(!req2.suspend_additions(&Value::Null));
    }
}

#[test]
fn concurrent_readers_and_writers_stay_coherent() {
    let shared: Arc<dyn PersistentCache> = Arc::new(SharedObjectCache::new(SharedCacheConfig {
        max_entries: 500,
        ttl_secs: 60,
    }));
    let threads = 6;
    let barrier = Arc::new(Barrier::new(threads));
    let mut handles = Vec::new();
    for tid in 0..threads {
        let shared = Arc::clone(&shared);
        let barrier = Arc::clone(&barrier);
        handles.push(thread::spawn(move || {
            barrier.wait();
            for iter in 0..100 {
                let mut cache = ObjectCache::with_shared(false, 1, Some(Arc::clone(&shared)));
                let id = (iter % 20) as i64 + 1;
                if tid == 0 && iter % 5 == 0 {
                    shared.invalidate_group(SharedGroup::Posts);
                } else {
                    if cache.get_post(id).is_none() {
                        cache.add_post(id, vec![("ID".into(), Some(id.to_string().into_bytes()))]);
                    }
                    if let Some(row) = cache.get_post(id) {
                        assert_eq!(row[0].1.as_deref(), Some(id.to_string().as_bytes()));
                    }
                }
            }
        }));
    }
    for handle in handles {
        handle.join().unwrap();
    }
    let stats = shared.stats();
    assert!(stats.hits > 0);
    assert!(stats.invalidations > 0);
}

#[test]
fn wp_query_and_readonly_sql_cache_invalidate_on_dependent_table_writes() {
    use wprs_cache::{SqlDepMask, WpQueryCacheEntry};

    let shared: Arc<dyn PersistentCache> = Arc::new(SharedObjectCache::new(SharedCacheConfig {
        max_entries: 1000,
        ttl_secs: 60,
    }));

    // Verify SqlDepMask refuses non-deterministic / session-dependent SQL.
    assert!(
        SqlDepMask::from_readonly_select("SELECT SQL_CALC_FOUND_ROWS ID FROM wp_posts").is_none()
    );
    assert!(SqlDepMask::from_readonly_select("SELECT FOUND_ROWS()").is_none());
    assert!(SqlDepMask::from_readonly_select("SELECT LAST_INSERT_ID()").is_none());
    assert!(SqlDepMask::from_readonly_select("SELECT * FROM wp_posts ORDER BY RAND()").is_none());
    assert!(
        SqlDepMask::from_readonly_select("SELECT * FROM wp_posts WHERE post_date < NOW()")
            .is_none()
    );
    assert!(SqlDepMask::from_readonly_select("UPDATE wp_posts SET post_title = 'x'").is_none());
    assert!(SqlDepMask::from_readonly_select("SELECT * FROM wp_links").is_none());

    // WP_Query SQL allows SQL_CALC_FOUND_ROWS and tracks joined tables.
    let wpq_sql = "SELECT SQL_CALC_FOUND_ROWS wp_posts.ID FROM wp_posts LEFT JOIN wp_term_relationships ON (wp_posts.ID = wp_term_relationships.object_id) WHERE 1=1";
    let wpq_mask = SqlDepMask::from_wp_query_sql(wpq_sql).expect("valid wp_query mask");
    assert!(wpq_mask.contains(SharedGroup::Posts));
    assert!(wpq_mask.contains(SharedGroup::Terms));
    assert!(wpq_mask.contains(SharedGroup::ObjectTerms));

    // Read-only template lookup SQL tracks posts + terms + object_terms.
    let tpl_sql = "SELECT p.* FROM wp_posts p WHERE p.post_type = 'wp_template' AND p.ID IN (SELECT tr.object_id FROM wp_term_relationships tr INNER JOIN wp_term_taxonomy tt ON tr.term_taxonomy_id = tt.term_taxonomy_id INNER JOIN wp_terms t ON tt.term_id = t.term_id)";
    let tpl_mask = SqlDepMask::from_readonly_select(tpl_sql).expect("valid readonly mask");

    // Request 1 populates wp_query, sql_rows, sql_column, options_derived, and salted term-queries.
    {
        let mut req1 = ObjectCache::with_shared(false, 1, Some(Arc::clone(&shared)));
        let wpq_stamp = req1.dep_stamp(wpq_mask).unwrap();
        req1.set_wp_query(
            "home_main".into(),
            WpQueryCacheEntry::Ids {
                ids: vec![5, 1],
                found_posts: 6,
            },
            wpq_stamp,
        );
        let tpl_stamp = req1.dep_stamp(tpl_mask).unwrap();
        req1.set_sql_rows(
            tpl_sql.into(),
            vec![vec![("ID".into(), Some(b"99".to_vec()))]],
            tpl_stamp,
        );
        req1.set_sql_column(
            "SELECT ID FROM wp_posts WHERE post_type = 'page'".into(),
            vec![b"2".to_vec()],
            req1.dep_stamp(SqlDepMask::single(SharedGroup::Posts))
                .unwrap(),
        );
        req1.set_options_derived("wp_rewrite", Arc::new(String::from("compiled-rules")));
        let salt = req1.get_last_changed(b"terms");
        req1.set_salted(
            &Value::String(b"tq:1".to_vec()),
            Value::Int(42),
            b"term-queries",
            &[salt],
            0,
        )
        .unwrap();
        req1.add(
            &Value::String(b"admin-slug".to_vec()),
            Value::Int(1),
            b"userslugs",
            0,
        )
        .unwrap();
        req1.add(
            &Value::String(b"admin@example.test".to_vec()),
            Value::Int(1),
            b"useremail",
            0,
        )
        .unwrap();
    }

    // Request 2 hits all of them across requests.
    {
        let mut req2 = ObjectCache::with_shared(false, 1, Some(Arc::clone(&shared)));
        assert!(matches!(
            req2.get_wp_query("home_main", wpq_mask),
            Some(WpQueryCacheEntry::Ids { ref ids, found_posts: 6 }) if ids == &[5, 1]
        ));
        assert_eq!(req2.get_sql_rows(tpl_sql, tpl_mask).unwrap().len(), 1);
        assert_eq!(
            req2.get_sql_column(
                "SELECT ID FROM wp_posts WHERE post_type = 'page'",
                SqlDepMask::single(SharedGroup::Posts)
            )
            .unwrap(),
            vec![b"2".to_vec()]
        );
        assert_eq!(
            req2.get_options_derived::<String>("wp_rewrite")
                .as_deref()
                .map(String::as_str),
            Some("compiled-rules")
        );
        let salt = req2.get_last_changed(b"terms");
        assert_eq!(
            req2.get_salted(&Value::String(b"tq:1".to_vec()), b"term-queries", &[salt])
                .unwrap(),
            Some(Value::Int(42))
        );
        assert_eq!(
            req2.get(&Value::String(b"admin-slug".to_vec()), b"userslugs", false)
                .unwrap()
                .value,
            Value::Int(1)
        );
        assert_eq!(
            req2.get(
                &Value::String(b"admin@example.test".to_vec()),
                b"useremail",
                false
            )
            .unwrap()
            .value,
            Value::Int(1)
        );
    }

    // Writing to wp_term_relationships invalidates term-joined wp_query, template query, and term-queries,
    // while leaving posts-only sql_column and options_derived intact.
    shared.invalidate_sql(
        "INSERT INTO wp_term_relationships (object_id, term_taxonomy_id) VALUES (1, 2)",
    );
    {
        let mut req3 = ObjectCache::with_shared(false, 1, Some(Arc::clone(&shared)));
        assert!(req3.get_wp_query("home_main", wpq_mask).is_none());
        assert!(req3.get_sql_rows(tpl_sql, tpl_mask).is_none());
        let salt = req3.get_last_changed(b"terms");
        assert_eq!(
            req3.get_salted(&Value::String(b"tq:1".to_vec()), b"term-queries", &[salt])
                .unwrap(),
            None
        );
        assert!(
            req3.get_sql_column(
                "SELECT ID FROM wp_posts WHERE post_type = 'page'",
                SqlDepMask::single(SharedGroup::Posts)
            )
            .is_some()
        );
        assert!(req3.get_options_derived::<String>("wp_rewrite").is_some());
    }

    // Writing to wp_options invalidates options_derived.
    shared.invalidate_sql(
        "UPDATE wp_options SET option_value = '' WHERE option_name = 'permalink_structure'",
    );
    {
        let mut req4 = ObjectCache::with_shared(false, 1, Some(Arc::clone(&shared)));
        assert!(req4.get_options_derived::<String>("wp_rewrite").is_none());
    }
}

#[test]
fn sharded_shared_cache_high_concurrency_stress() {
    let shared: Arc<dyn PersistentCache> = Arc::new(SharedObjectCache::new(SharedCacheConfig {
        max_entries: 4000,
        ttl_secs: 60,
    }));
    let threads = 16;
    let barrier = Arc::new(Barrier::new(threads));
    let mut handles = Vec::new();
    for tid in 0..threads {
        let shared = Arc::clone(&shared);
        let barrier = Arc::clone(&barrier);
        handles.push(thread::spawn(move || {
            barrier.wait();
            for iter in 0..200 {
                let mut cache = ObjectCache::with_shared(false, 1, Some(Arc::clone(&shared)));
                let id = ((tid * 31 + iter) % 128) as i64 + 1;
                if tid == 0 && iter % 25 == 0 {
                    shared.invalidate_sql("UPDATE wp_posts SET post_modified = '2026-12-01'");
                } else {
                    if cache.get_post(id).is_none() {
                        cache.add_post(id, vec![("ID".into(), Some(id.to_string().into_bytes()))]);
                    }
                    if let Some(row) = cache.get_post(id) {
                        assert_eq!(row[0].1.as_deref(), Some(id.to_string().as_bytes()));
                    }
                }
            }
        }));
    }
    for handle in handles {
        handle.join().unwrap();
    }
    let stats = shared.stats();
    assert!(stats.hits > 0);
    assert!(stats.entries <= 4000);
}

#[test]
fn page_cache_coherence_bypass_and_304_etag() {
    use wprs_cache::{
        PageCache, PageCacheConfig, PageCacheKey, PageCacheLookup,
        page_cache::{is_request_cacheable, is_response_cacheable},
    };

    // Request eligibility rules: anonymous GET/HEAD only, no auth/commenter/postpass cookies, no POST.
    assert!(is_request_cacheable(
        "GET",
        "/",
        "",
        &[],
        false,
        false,
        false
    ));
    assert!(is_request_cacheable(
        "HEAD",
        "/?p=1",
        "p=1",
        &[],
        false,
        false,
        false
    ));
    assert!(!is_request_cacheable(
        "POST",
        "/",
        "",
        &[],
        false,
        false,
        false
    ));
    assert!(!is_request_cacheable(
        "GET",
        "/wp-admin/",
        "",
        &[],
        false,
        false,
        false
    ));
    assert!(!is_request_cacheable(
        "GET",
        "/wp-login.php",
        "",
        &[],
        false,
        false,
        false
    ));
    assert!(!is_request_cacheable(
        "GET",
        "/",
        "preview=true",
        &[],
        false,
        false,
        false
    ));
    assert!(!is_request_cacheable(
        "GET",
        "/",
        "",
        &[],
        true,
        false,
        false
    ));
    assert!(!is_request_cacheable(
        "GET",
        "/",
        "",
        &[],
        false,
        true,
        false
    ));
    assert!(!is_request_cacheable(
        "GET",
        "/",
        "",
        &[(b"wordpress_logged_in_abc".to_vec(), b"tok".to_vec())],
        false,
        false,
        false
    ));
    assert!(!is_request_cacheable(
        "GET",
        "/",
        "",
        &[(b"comment_author_hash".to_vec(), b"Alice".to_vec())],
        false,
        false,
        false
    ));
    assert!(!is_request_cacheable(
        "GET",
        "/",
        "",
        &[(b"wp-postpass_abc".to_vec(), b"pw".to_vec())],
        false,
        false,
        false
    ));

    // Response eligibility rules: 200/301/404, no Set-Cookie, no private/no-store.
    assert!(is_response_cacheable(
        200,
        &[("Content-Type".into(), "text/html".into())],
        100
    ));
    assert!(is_response_cacheable(404, &[], 50));
    assert!(!is_response_cacheable(302, &[], 0));
    assert!(!is_response_cacheable(500, &[], 0));
    assert!(!is_response_cacheable(
        200,
        &[("Set-Cookie".into(), "a=b".into())],
        100
    ));
    assert!(!is_response_cacheable(
        200,
        &[("Cache-Control".into(), "private, max-age=60".into())],
        100
    ));
    assert!(!is_response_cacheable(
        200,
        &[("Cache-Control".into(), "no-store".into())],
        100
    ));

    // Shared write_epoch between SharedObjectCache and PageCache guarantees instant invalidation.
    let shared = Arc::new(SharedObjectCache::new(SharedCacheConfig::default()));
    let page_cache = PageCache::new(
        PageCacheConfig {
            max_entries: 100,
            ttl_secs: 60,
        },
        shared.write_epoch_arc(),
    );
    let key = PageCacheKey {
        host: "127.0.0.1:8081".into(),
        path: "/".into(),
        query: String::new(),
        mobile: false,
        ie: Some(false),
        origin: Vec::new(),
        accept: Vec::new(),
    };

    assert!(matches!(
        page_cache.lookup(&key, None),
        PageCacheLookup::Miss
    ));
    let epoch = page_cache.current_epoch();
    let stored = page_cache
        .store(
            key.clone(),
            200,
            vec![("Content-Type".into(), "text/html; charset=UTF-8".into())],
            b"<html>Hello</html>".to_vec(),
            epoch,
        )
        .expect("cacheable response stored");
    assert!(!stored.etag.is_empty());

    // Warm hit returns exact bytes.
    match page_cache.lookup(&key, None) {
        PageCacheLookup::Hit(resp) => {
            assert_eq!(resp.status, 200);
            assert_eq!(resp.body.as_ref(), b"<html>Hello</html>");
            assert_eq!(resp.etag, stored.etag);
        }
        other => panic!("expected Hit, got {other:?}"),
    }

    // Matching If-None-Match (exact or weak W/) returns 304 NotModified.
    assert!(matches!(
        page_cache.lookup(&key, Some(stored.etag.as_bytes())),
        PageCacheLookup::NotModified { .. }
    ));
    let weak = format!("W/{}", stored.etag);
    assert!(matches!(
        page_cache.lookup(&key, Some(weak.as_bytes())),
        PageCacheLookup::NotModified { .. }
    ));

    // Any DB write instantly invalidates PageCache in O(1).
    shared.invalidate_sql("UPDATE wp_posts SET post_title = 'Updated' WHERE ID = 1");
    assert!(matches!(
        page_cache.lookup(&key, None),
        PageCacheLookup::Miss
    ));

    // Stale write-back with pre-write epoch is rejected.
    assert!(
        page_cache
            .store(key.clone(), 200, vec![], b"stale".to_vec(), epoch)
            .is_none()
    );
    assert!(matches!(
        page_cache.lookup(&key, None),
        PageCacheLookup::Miss
    ));
}

#[test]
fn page_cache_precompress_gzip_and_borrowed_key_lookup() {
    use flate2::read::GzDecoder;
    use std::io::Read;
    use wprs_cache::{
        PageCache, PageCacheConfig, PageCacheKey, PageCacheKeyRef, PageCacheLookup,
        page_cache::{accepts_gzip, is_compressible_content_type},
    };

    assert!(!accepts_gzip(None));
    assert!(!accepts_gzip(Some(b"identity")));
    assert!(!accepts_gzip(Some(b"br, deflate")));
    assert!(!accepts_gzip(Some(b"gzip;q=0")));
    assert!(!accepts_gzip(Some(b"deflate, gzip; q=0.0")));
    assert!(accepts_gzip(Some(b"gzip")));
    assert!(accepts_gzip(Some(b"deflate, gzip, br")));
    assert!(accepts_gzip(Some(b"x-gzip;q=0.5")));

    assert!(is_compressible_content_type("text/html; charset=UTF-8"));
    assert!(is_compressible_content_type("application/json"));
    assert!(is_compressible_content_type(
        "application/rss+xml; charset=UTF-8"
    ));
    assert!(is_compressible_content_type("image/svg+xml"));
    assert!(!is_compressible_content_type("image/png"));
    assert!(!is_compressible_content_type("font/woff2"));

    let cache = PageCache::new(PageCacheConfig::default(), None);
    let key = PageCacheKey {
        host: "example.com".into(),
        path: "/".into(),
        query: "p=1".into(),
        mobile: false,
        ie: Some(false),
        origin: Vec::new(),
        accept: b"text/html".to_vec(),
    };
    let html = format!(
        "<!doctype html><html><body>{}</body></html>",
        "Hello WordPress Rust! ".repeat(40)
    );
    let epoch = cache.current_epoch();
    let stored = cache
        .store(
            key,
            200,
            vec![("Content-Type".into(), "text/html; charset=UTF-8".into())],
            html.as_bytes().to_vec(),
            epoch,
        )
        .expect("stored");
    let gz = stored
        .gzip
        .as_ref()
        .expect("compressible HTML pre-compressed");
    assert!(gz.len() < stored.body.len());

    // Decompress and verify 100% byte-for-byte parity.
    let mut decoder = GzDecoder::new(gz.as_ref());
    let mut roundtrip = Vec::new();
    decoder.read_to_end(&mut roundtrip).unwrap();
    assert_eq!(roundtrip, html.as_bytes());

    // Borrowed lookup with mixed-case Host matches without allocating.
    let key_ref = PageCacheKeyRef {
        host: "EXAMPLE.COM",
        path: "/",
        query: "p=1",
        mobile: false,
        ie: Some(false),
        origin: b"",
        accept: b"text/html",
    };
    match cache.lookup_ref(&key_ref, None) {
        PageCacheLookup::Hit(hit) => {
            assert_eq!(hit.body.as_ref(), html.as_bytes());
            assert_eq!(hit.gzip.as_ref().map(|b| b.len()), Some(gz.len()));
        }
        other => panic!("expected Hit, got {other:?}"),
    }

    // Already-encoded or binary responses are NOT pre-compressed.
    let bin_key = PageCacheKey {
        host: "example.com".into(),
        path: "/img".into(),
        query: String::new(),
        mobile: false,
        ie: Some(false),
        origin: Vec::new(),
        accept: Vec::new(),
    };
    let bin = cache
        .store(
            bin_key,
            200,
            vec![("Content-Type".into(), "image/png".into())],
            vec![0u8; 1024],
            epoch,
        )
        .expect("stored");
    assert!(bin.gzip.is_none());
}
