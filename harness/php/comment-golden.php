<?php
require_once __DIR__ . "/golden-output.php";
// Test oracle only. Calls the real pinned wp-includes/comment.php and
// comment-template.php functions and records the hooks they fire.
$inputs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$function = $inputs['function'];
foreach (['doing_it_wrong', 'deprecated_function', 'deprecated_argument', 'deprecated_hook', 'wp_trigger_error'] as $kind) {
    add_filter($kind . '_trigger_error', '__return_false');
}
set_error_handler(static fn() => true, E_WARNING | E_DEPRECATED | E_NOTICE);

function wprs_value_in($v) {
    if (!is_array($v)) { return $v; }
    if (isset($v['hex'])) { return hex2bin($v['hex']); }
    $array = [];
    foreach ($v['array'] as [$key, $item]) { $array[wprs_value_in($key)] = wprs_value_in($item); }
    return $array;
}

/** Run $fn with the given pre_option_* values, a filter spec on $hook and observers on actions; restore all after. */
function wprs_comment_run(array $options, ?array $spec, ?string $hook, int $accepted, array $actions, callable $fn): array {
    $saved_filters = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
    $calls = [];
    try {
        foreach ($options as $name => $value) {
            add_filter("pre_option_$name", static fn() => $value);
        }
        if (null !== $spec && null !== $hook) {
            add_filter($hook, static function (...$args) use (&$calls, $spec) {
                $calls[] = array_map('wprs_url_transport', $args);
                return array_key_exists('ret', $spec) ? wprs_value_in($spec['ret']) : $args[0];
            }, 10, $accepted);
        }
        foreach ($actions as $action => $count) {
            add_action($action, static function (...$args) use (&$calls, $action) {
                $calls[] = [$action, array_map('wprs_url_transport', $args)];
            }, 10, $count);
        }
        $result = $fn();
        return ['result' => wprs_url_transport($result), 'calls' => $calls];
    } finally {
        $GLOBALS['wp_filter'] = $saved_filters;
    }
}

$output = [];
foreach ($inputs['cases'] as $case) {
    $in = $case['input'];
    $value = match ($function) {
        'get_comment_statuses' => wprs_url_transport(get_comment_statuses()),
        'get_default_comment_status' => wprs_comment_run(
            ['default_comment_status' => wprs_value_in($in['comment_status']), 'default_ping_status' => wprs_value_in($in['ping_status'])],
            $in['filter'], 'get_default_comment_status', 3, [],
            static fn() => get_default_comment_status(hex2bin($in['post_type']['hex']), hex2bin($in['comment_type']['hex']))
        ),
        'separate_comments' => (static function () use ($in) {
            $comments = [];
            foreach ($in['types'] as $i => $type) {
                $comments[] = (object) ['comment_ID' => $i, 'comment_type' => null === $type ? null : hex2bin($type['hex'])];
            }
            $groups = [];
            foreach (separate_comments($comments) as $key => $list) {
                $groups[$key] = array_map(static fn($c) => $c->comment_ID, $list);
            }
            return wprs_url_transport($groups);
        })(),
        'wp_get_comment_fields_max_lengths' => wprs_comment_run(
            [], $in['filter'], 'wp_get_comment_fields_max_lengths', 1, [],
            static fn() => wp_get_comment_fields_max_lengths()
        ),
        'wp_check_comment_data_max_lengths' => wprs_comment_run(
            [], $in['filter'], 'wp_get_comment_fields_max_lengths', 1, [],
            static function () use ($in) {
                $res = wp_check_comment_data_max_lengths(wprs_value_in($in['data']));
                if (is_wp_error($res)) {
                    return ['code' => $res->get_error_code(), 'message' => $res->get_error_message(), 'status' => $res->get_error_data()];
                }
                return $res;
            }
        ),
        'wp_check_comment_disallowed_list' => wprs_comment_run(
            ['disallowed_keys' => hex2bin($in['keys']['hex'])], null, null, 0,
            array_merge(
                $in['listen'] ? ['wp_check_comment_disallowed_list' => 6] : [],
                $in['listen_deprecated'] ? ['wp_blacklist_check' => 6] : []
            ),
            static function () use ($in) {
                $f = array_map(static fn($v) => hex2bin($v['hex']), $in['fields']);
                return wp_check_comment_disallowed_list(...$f);
            }
        ),
        'privacy_ping_filter' => wprs_comment_run(
            ['blog_public' => wprs_value_in($in['blog_public'])], null, null, 0, [],
            static fn() => privacy_ping_filter(wprs_value_in($in['sites']))
        ),
        'wp_should_disable_pings_for_environment' => wprs_comment_run(
            [], $in['filter'], 'wp_should_disable_pings_for_environment', 2, [],
            static fn() => wp_should_disable_pings_for_environment()
        ),
        'wp_maybe_disable_xmlrpc_pingback_for_environment' => wprs_comment_run(
            [], $in['filter'], 'wp_should_disable_pings_for_environment', 2, [],
            static fn() => wp_maybe_disable_xmlrpc_pingback_for_environment(wprs_value_in($in['methods']))
        ),
        'wp_cache_set_comments_last_changed' => (static function () use ($in) {
            $saved_prev = wp_cache_get('last_changed', 'comment');
            $saved_filters = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            try {
                if (null === $in['prev']) { wp_cache_delete('last_changed', 'comment'); }
                else { wp_cache_set('last_changed', hex2bin($in['prev']), 'comment'); }
                $cap_group = '';
                $cap_time = '';
                $cap_prev = null;
                add_action('wp_cache_set_last_changed', function ($g, $t, $p) use (&$cap_group, &$cap_time, &$cap_prev) {
                    $cap_group = $g;
                    $cap_time = $t;
                    $cap_prev = $p;
                }, 10, 3);
                wp_cache_set_comments_last_changed();
                $stored = wp_cache_get('last_changed', 'comment');
                return [
                    'stored_matches' => ($stored === $cap_time && $cap_time !== ''),
                    'group' => bin2hex($cap_group),
                    'prev' => wprs_url_transport($cap_prev),
                ];
            } finally {
                $GLOBALS['wp_filter'] = $saved_filters;
                if (false === $saved_prev) { wp_cache_delete('last_changed', 'comment'); }
                else { wp_cache_set('last_changed', $saved_prev, 'comment'); }
            }
        })(),
        'wp_lazyload_comment_meta' => (static function () use ($in) {
            $saved_filters = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            $loader = wp_metadata_lazyloader();
            $loader->reset_queue('comment');
            try {
                wp_lazyload_comment_meta(array_map('intval', $in['comment_ids']));
                $prop = new ReflectionProperty($loader, 'pending_objects');
                $pending_map = $prop->getValue($loader);
                $pending = array_map('intval', array_keys($pending_map['comment'] ?? []));
                return [
                    'pending' => $pending,
                    'has_filter' => false !== has_filter('get_comment_metadata', [$loader, 'lazyload_meta_callback']),
                ];
            } finally {
                $loader->reset_queue('comment');
                $GLOBALS['wp_filter'] = $saved_filters;
            }
        })(),
        'wp_throttle_comment_flood' => wprs_url_transport(wp_throttle_comment_flood(
            wprs_value_in($in['block']), wprs_value_in($in['last']), wprs_value_in($in['new'])
        )),
        'wp_transition_comment_status' => (static function () use ($in) {
            $saved_filters = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            $calls = [];
            try {
                add_action('all', static function (...$args) use (&$calls) {
                    $hook = array_shift($args);
                    $calls[] = [$hook, array_map(
                        static fn($a) => is_object($a) ? ['comment' => (string) $a->comment_ID] : wprs_url_transport($a),
                        $args
                    )];
                }, 10, 99);
                $comment = new WP_Comment((object) [
                    'comment_ID' => wprs_value_in($in['comment_id']),
                    'comment_type' => hex2bin($in['comment_type']['hex']),
                ]);
                wp_transition_comment_status(wprs_value_in($in['new']), wprs_value_in($in['old']), $comment);
                return $calls;
            } finally {
                $GLOBALS['wp_filter'] = $saved_filters;
            }
        })(),
        '_clear_modified_cache_on_transition_comment_status' => (static function () use ($in) {
            $zones = ['server', 'gmt', 'blog', 'other'];
            foreach ($zones as $zone) { wp_cache_delete("lastcommentmodified:$zone", 'timeinfo'); }
            try {
                foreach ($in['primed'] as $zone) { wp_cache_set("lastcommentmodified:$zone", 'X', 'timeinfo'); }
                _clear_modified_cache_on_transition_comment_status(wprs_value_in($in['new']), wprs_value_in($in['old']));
                $left = [];
                foreach ($zones as $zone) { $left[] = false !== wp_cache_get("lastcommentmodified:$zone", 'timeinfo'); }
                return $left;
            } finally {
                foreach ($zones as $zone) { wp_cache_delete("lastcommentmodified:$zone", 'timeinfo'); }
            }
        })(),
        '_close_comments_for_old_post' => (static function () use ($in) {
            $id = 990001;
            wp_cache_set($id, (object) [
                'ID' => $id, 'post_type' => hex2bin($in['post_type']['hex']),
                'post_date_gmt' => hex2bin($in['post_date_gmt']['hex']), 'filter' => 'raw',
            ], 'posts');
            try {
                return wprs_comment_run(
                    ['close_comments_for_old_posts' => wprs_value_in($in['close_old']), 'close_comments_days_old' => wprs_value_in($in['days'])],
                    $in['filter'], 'close_comments_for_post_types', 1, [],
                    static fn() => _close_comments_for_old_post(wprs_value_in($in['open']), $id)
                );
            } finally {
                wp_cache_delete($id, 'posts');
            }
        })(),
        '_close_comments_for_old_posts' => (static function () use ($in) {
            $posts = [];
            foreach ($in['posts'] as $p) {
                $posts[] = (object) [
                    'post_type' => hex2bin($p['post_type']['hex']), 'post_date_gmt' => hex2bin($p['post_date_gmt']['hex']),
                    'comment_status' => hex2bin($p['comment_status']['hex']), 'ping_status' => hex2bin($p['ping_status']['hex']),
                ];
            }
            $query = new WP_Query();
            $query->is_singular = (bool) $in['singular'];
            return wprs_comment_run(
                ['close_comments_for_old_posts' => wprs_value_in($in['close_old']), 'close_comments_days_old' => wprs_value_in($in['days'])],
                $in['filter'], 'close_comments_for_post_types', 1, [],
                static function () use ($posts, $query) {
                    $res = _close_comments_for_old_posts($posts, $query);
                    return array_map(static fn($p) => [$p->comment_status, $p->ping_status], $res);
                }
            );
        })(),
        'get_comment_pages_count' => (static function () use ($in) {
            $saved_query = $GLOBALS['wp_query'];
            $q = new WP_Query();
            $q->max_num_comment_pages = wprs_value_in($in['max_pages']);
            $to_comments = static function ($list) {
                $out = [];
                foreach ($list as $i => $parent) { $out[] = (object) ['comment_ID' => $i + 1, 'comment_parent' => wprs_value_in($parent)]; }
                return $out;
            };
            if ($in['query_comments']) { $q->comments = $to_comments($in['query_comments']); }
            if (null !== $in['query_per_page']) { $q->query_vars['comments_per_page'] = wprs_value_in($in['query_per_page']); }
            $GLOBALS['wp_query'] = $q;
            try {
                return wprs_comment_run(
                    [
                        'page_comments' => wprs_value_in($in['page_comments']),
                        'comments_per_page' => wprs_value_in($in['option_per_page']),
                        'thread_comments' => wprs_value_in($in['thread_comments']),
                    ],
                    null, null, 0, [],
                    static fn() => get_comment_pages_count(
                        null === $in['comments'] ? null : $to_comments($in['comments']),
                        $in['per_page'],
                        $in['threaded']
                    )
                );
            } finally {
                $GLOBALS['wp_query'] = $saved_query;
            }
        })(),
        'wp_maybe_disable_outgoing_pings_for_environment' => wprs_comment_run(
            [], $in['filter'], 'wp_should_disable_pings_for_environment', 2, [],
            static function () {
                // Core's default-filters.php registers these (10, 0) on do_all_pings.
                foreach (['do_all_pingbacks', 'do_all_enclosures', 'do_all_trackbacks', 'generic_ping'] as $cb) {
                    add_action('do_all_pings', $cb, 10, 0);
                }
                wp_maybe_disable_outgoing_pings_for_environment();
                return array_map(static fn($cb) => false !== has_action('do_all_pings', $cb),
                    ['do_all_pingbacks', 'do_all_enclosures', 'do_all_trackbacks', 'generic_ping']);
            }
        ),
        'wp_defer_comment_counting', 'wp_update_comment_count' => (static function () use ($in) {
            $saved_filters = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            $ids = [990001, 990002];
            foreach ($ids as $id) {
                wp_cache_set($id, (object) ['ID' => $id, 'post_type' => 'post', 'comment_count' => '0', 'filter' => 'raw'], 'posts');
            }
            wp_defer_comment_counting(false);
            $calls = [];
            try {
                add_action('wp_update_comment_count', static function ($post_id) use (&$calls) { $calls[] = $post_id; }, 10, 1);
                $out = [];
                foreach ($in['steps'] as $step) {
                    if ('defer' === $step[0]) {
                        $out[] = wp_defer_comment_counting($step[1]);
                    } else {
                        $out[] = wprs_url_transport(wp_update_comment_count($step[1], $step[2]));
                    }
                }
                wp_defer_comment_counting(false);
                return ['results' => $out, 'calls' => $calls];
            } finally {
                wp_defer_comment_counting(false);
                $GLOBALS['wp_filter'] = $saved_filters;
                foreach ($ids as $id) { wp_cache_delete($id, 'posts'); }
            }
        })(),
        default => throw new RuntimeException('Unknown comment-golden function ' . $function),
    };
    $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
}
wprs_write_golden($args[1], ['reference_version' => get_bloginfo('version'), 'function' => $function,
    'reference' => $inputs['source'] . '::' . $function, 'cases' => $output]);
