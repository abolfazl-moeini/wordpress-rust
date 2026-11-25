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
        default => throw new RuntimeException('Unknown comment-golden function ' . $function),
    };
    $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
}
wprs_write_golden($args[1], ['reference_version' => get_bloginfo('version'), 'function' => $function,
    'reference' => $inputs['source'] . '::' . $function, 'cases' => $output]);
