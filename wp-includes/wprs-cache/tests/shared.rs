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
