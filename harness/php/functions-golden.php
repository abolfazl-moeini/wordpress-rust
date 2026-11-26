<?php
require_once __DIR__ . "/golden-output.php";
// Test oracle only. Calls the real pinned context-free functions.php helpers.
$inputs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$function = $inputs['function'];
// wp_is_uuid() raises _doing_it_wrong for a version other than 4; keep its notice out of the output.
add_filter('doing_it_wrong_trigger_error', '__return_false');
add_filter('deprecated_function_trigger_error', '__return_false');
add_filter('deprecated_constructor_trigger_error', '__return_false');
add_filter('deprecated_class_trigger_error', '__return_false');
add_filter('deprecated_file_trigger_error', '__return_false');
add_filter('deprecated_argument_trigger_error', '__return_false');
add_filter('deprecated_hook_trigger_error', '__return_false');
add_filter('wp_trigger_error_trigger_error', '__return_false');

// Post type registration runs against a fresh request state: no post types,
// supports, meta caps, rewrite tags or hooks, and the given permalink structure.
function wprs_pt_run(array $in, callable $body) {
    global $wp;
    $saved = [];
    foreach (['wp_post_types', '_wp_post_type_features', 'post_type_meta_caps', 'wp_post_statuses', 'wp_rewrite'] as $k) {
        $saved[$k] = $GLOBALS[$k] ?? null;
    }
    $saved_tax = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_taxonomies']);
    $saved_filters = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
    $saved_qv = $wp->public_query_vars;
    try {
        $GLOBALS['wp_filter'] = [];
        $GLOBALS['wp_post_types'] = [];
        $GLOBALS['_wp_post_type_features'] = [];
        $GLOBALS['post_type_meta_caps'] = [];
        $GLOBALS['wp_post_statuses'] = [];
        $structure = hex2bin($in['structure']);
        add_filter('pre_option_permalink_structure', static fn() => $structure);
        if (isset($in['attachment_pages'])) {
            $pages = $in['attachment_pages'] ? '1' : '0';
            add_filter('pre_option_wp_attachment_pages_enabled', static fn() => $pages);
        }
        $GLOBALS['wp_rewrite'] = new WP_Rewrite();
        $wp->public_query_vars = (new ReflectionClass('WP'))->getDefaultProperties()['public_query_vars'];
        return $body();
    } finally {
        foreach ($saved as $k => $v) { $GLOBALS[$k] = $v; }
        $GLOBALS['wp_taxonomies'] = $saved_tax;
        $GLOBALS['wp_filter'] = $saved_filters;
        $wp->public_query_vars = $saved_qv;
    }
}

function wprs_pt_json($value) {
    return json_decode(json_encode($value));
}

function wprs_pt_snapshot(array $names) {
    global $wp, $wp_rewrite;
    $taxonomies = [];
    foreach ($GLOBALS['wp_taxonomies'] as $name => $tax) { $taxonomies[$name] = $tax->object_type; }
    $hooks = [];
    foreach ($names as $name) {
        $hooks[$name] = ['future' => (bool) has_action('future_' . $name), 'meta_boxes' => (bool) has_action('add_meta_boxes_' . $name)];
    }
    return wprs_pt_json([
        'types' => array_keys($GLOBALS['wp_post_types']),
        'features' => $GLOBALS['_wp_post_type_features'],
        'meta_caps' => $GLOBALS['post_type_meta_caps'],
        'query_vars' => $wp->public_query_vars,
        'rewrite' => [
            'code' => $wp_rewrite->rewritecode, 'replace' => $wp_rewrite->rewritereplace, 'query' => $wp_rewrite->queryreplace,
            'permastructs' => $wp_rewrite->extra_permastructs, 'top' => $wp_rewrite->extra_rules_top,
            'rules' => $wp_rewrite->extra_rules, 'front' => $wp_rewrite->front, 'root' => $wp_rewrite->root,
        ],
        'taxonomies' => $taxonomies,
        'hooks' => $hooks,
    ]);
}

function wprs_rw_snapshot(array $feeds) {
    global $wp, $wp_rewrite;
    $hooks = [];
    foreach ($feeds as $feed) { $hooks[$feed] = (bool) has_action('do_feed_' . $feed); }
    return wprs_pt_json([
        'query_vars' => $wp->public_query_vars, 'feeds' => $wp_rewrite->feeds, 'endpoints' => $wp_rewrite->endpoints,
        'non_wp_rules' => $wp_rewrite->non_wp_rules, 'rules' => $wp_rewrite->extra_rules, 'top' => $wp_rewrite->extra_rules_top,
        'code' => $wp_rewrite->rewritecode, 'replace' => $wp_rewrite->rewritereplace, 'query' => $wp_rewrite->queryreplace,
        'permastructs' => $wp_rewrite->extra_permastructs, 'hooks' => $hooks,
    ]);
}

function wprs_pt_error($res) {
    return ['error' => ['code' => $res->get_error_code(), 'message' => $res->get_error_message()]];
}

function wprs_virt_to_real_path(string $p): string {
    $abs = untrailingslashit(wp_normalize_path(ABSPATH));
    return str_replace(
        ['/virtual/wp-content/plugins', '/virtual/wp-content/mu-plugins', '/virtual/existing'],
        [wp_normalize_path(WP_PLUGIN_DIR), wp_normalize_path(WPMU_PLUGIN_DIR), $abs],
        $p
    );
}

function wprs_real_to_virt_path(string $p): string {
    $abs = untrailingslashit(wp_normalize_path(ABSPATH));
    return str_replace(
        [wp_normalize_path(WP_PLUGIN_DIR), wp_normalize_path(WPMU_PLUGIN_DIR), $abs],
        ['/virtual/wp-content/plugins', '/virtual/wp-content/mu-plugins', '/virtual/existing'],
        $p
    );
}

function wprs_load_plugin_paths(array $pairs): array {
    $out = [];
    foreach ($pairs as [$k, $v]) {
        $out[wprs_virt_to_real_path(hex2bin($k))] = wprs_virt_to_real_path(hex2bin($v));
    }
    return $out;
}

function wprs_observe_action(string $hook, int $accepted_args, callable $fn): array {
    $calls = [];
    $obs = static function (...$args) use (&$calls) {
        $calls[] = array_map('wprs_url_transport', $args);
    };
    add_action($hook, $obs, 10, $accepted_args);
    try {
        $res = $fn();
    } finally {
        remove_action($hook, $obs, 10);
    }
    return ['result' => $res, 'calls' => $calls];
}

function wprs_die_msg_in($v) {
    if (is_array($v) && array_key_exists('wp_error', $v)) {
        $err = new WP_Error();
        foreach ($v['wp_error'] as $item) {
            $data = null === $item['data'] ? '' : wprs_value_in($item['data']);
            $err->add(wprs_value_in($item['code']), wprs_value_in($item['message']), $data);
        }
        return $err;
    }
    return wprs_value_in($v);
}

function wprs_callback_in($v, ?object &$created_obj = null) {
    if (is_array($v) && isset($v['object'])) {
        $created_obj = new stdClass();
        return $created_obj;
    }
    if (is_array($v) && isset($v['object_method_id'])) {
        $created_obj = new stdClass();
        $res = [$created_obj];
        if (array_key_exists('method', $v)) {
            $res[1] = wprs_value_in($v['method']);
        }
        return $res;
    }
    return wprs_value_in($v);
}

function wprs_replay_plugin_hook_fn(string $function, array $in): array {
    $saved = [$GLOBALS['wp_filter'], $GLOBALS['wp_actions'], $GLOBALS['wp_filters'], $GLOBALS['wp_current_filter']];
    $GLOBALS['wp_filter'] = [];
    $GLOBALS['wp_actions'] = [];
    $GLOBALS['wp_filters'] = [];
    $GLOBALS['wp_current_filter'] = [];
    try {
        $hook = $in['hook'] ?? 'test_hook';
        $prio_a = $in['prio_a'] ?? 10;
        $prio_b = $in['prio_b'] ?? 20;
        $acc_a = $in['acc_a'] ?? 1;
        $acc_b = $in['acc_b'] ?? 2;
        $args = array_map('wprs_value_in', $in['args'] ?? []);
        $calls = [];
        $nested_hook = in_array($function, ['current_action', 'doing_action'], true) ? 'nested_hook' : null;
        $make_cb = static function (string $id, ?string $append, ?string $nh) use (&$calls) {
            return static function (...$cb_args) use ($id, $append, $nh, &$calls) {
                $calls[] = [
                    'id' => $id,
                    'args' => array_map('wprs_url_transport', $cb_args),
                    'current' => current_action(),
                    'doing_any' => doing_action(),
                    'doing_nested' => null !== $nh ? doing_action($nh) : false,
                ];
                if (null !== $nh) {
                    do_action($nh, 'nested');
                }
                $first = $cb_args[0] ?? null;
                return null !== $append ? (string) $first . $append : $first;
            };
        };
        $cb_a = $make_cb('a', ':a', $nested_hook);
        $cb_b = $make_cb('b', ':b', null);
        $cb_n = $make_cb('n', null, null);
        $cb_all = $make_cb('all', null, null);

        if ($in['add_a'] ?? true) {
            add_action($hook, $cb_a, $prio_a, $acc_a);
        }
        if ($in['add_b'] ?? false) {
            add_action($hook, $cb_b, $prio_b, $acc_b);
        }
        if ($in['add_nested'] ?? false) {
            add_action('nested_hook', $cb_n, 10, 10);
        }
        if ($in['add_all'] ?? false) {
            add_action('all', $cb_all, 10, 10);
        }

        $cb_lookup = match ($in['check_cb'] ?? null) {
            'a' => $cb_a,
            'b' => $cb_b,
            'missing' => static fn() => null,
            default => false,
        };

        return match ($function) {
            'add_action' => (static function () use ($hook, $args, $cb_a, $cb_b, &$calls) {
                do_action($hook, ...$args);
                return [
                    'has_a' => wprs_url_transport(has_action($hook, $cb_a)),
                    'has_b' => wprs_url_transport(has_action($hook, $cb_b)),
                    'calls' => $calls,
                ];
            })(),
            'remove_action' => (static function () use ($hook, $args, $cb_a, $prio_a, $in, &$calls) {
                $rem_prio = $in['rem_prio'] ?? $prio_a;
                $removed = remove_action($hook, $cb_a, $rem_prio);
                do_action($hook, ...$args);
                return [
                    'removed' => $removed,
                    'has_a' => wprs_url_transport(has_action($hook, $cb_a)),
                    'calls' => $calls,
                ];
            })(),
            'remove_all_actions' => (static function () use ($hook, $args, $in, &$calls) {
                $rem_prio = $in['rem_prio'] ?? false;
                $res = remove_all_actions($hook, $rem_prio);
                do_action($hook, ...$args);
                return [
                    'result' => $res,
                    'has_any' => wprs_url_transport(has_action($hook)),
                    'calls' => $calls,
                ];
            })(),
            'has_action' => [
                'result' => wprs_url_transport(has_action($hook, $cb_lookup, $in['check_prio'] ?? false)),
            ],
            'current_action', 'doing_action' => (static function () use ($hook, $args, &$calls) {
                $bc = current_action();
                $bd = doing_action();
                do_action($hook, ...$args);
                return [
                    'before_current' => $bc,
                    'before_doing' => $bd,
                    'after_current' => current_action(),
                    'after_doing' => doing_action(),
                    'calls' => $calls,
                ];
            })(),
            'apply_filters_ref_array' => (static function () use ($hook, $args, &$calls) {
                set_error_handler(static fn() => true, E_WARNING);
                try {
                    $res = apply_filters_ref_array($hook, $args);
                } finally {
                    restore_error_handler();
                }
                return [
                    'result' => wprs_url_transport($res),
                    'did_filter' => did_filter($hook),
                    'calls' => $calls,
                ];
            })(),
            'do_action_ref_array' => (static function () use ($hook, $args, &$calls) {
                do_action_ref_array($hook, $args);
                return [
                    'did_action' => did_action($hook),
                    'calls' => $calls,
                ];
            })(),
            '_wp_call_all_hook' => (static function () use ($args, &$calls) {
                _wp_call_all_hook($args);
                return ['calls' => $calls];
            })(),
            'apply_filters_deprecated' => (static function () use ($hook, $args, $in, &$calls) {
                $dep_calls = [];
                add_action('deprecated_hook_run', static function (...$a) use (&$dep_calls) {
                    $dep_calls[] = array_map('wprs_url_transport', $a);
                }, 10, 4);
                $res = apply_filters_deprecated(
                    $hook,
                    $args,
                    hex2bin($in['version']),
                    hex2bin($in['replacement']),
                    hex2bin($in['message'])
                );
                return [
                    'result' => wprs_url_transport($res),
                    'deprecated_calls' => $dep_calls,
                    'calls' => $calls,
                ];
            })(),
            'do_action_deprecated' => (static function () use ($hook, $args, $in, &$calls) {
                $dep_calls = [];
                add_action('deprecated_hook_run', static function (...$a) use (&$dep_calls) {
                    $dep_calls[] = array_map('wprs_url_transport', $a);
                }, 10, 4);
                do_action_deprecated(
                    $hook,
                    $args,
                    hex2bin($in['version']),
                    hex2bin($in['replacement']),
                    hex2bin($in['message'])
                );
                return [
                    'deprecated_calls' => $dep_calls,
                    'calls' => $calls,
                ];
            })(),
        };
    } finally {
        [$GLOBALS['wp_filter'], $GLOBALS['wp_actions'], $GLOBALS['wp_filters'], $GLOBALS['wp_current_filter']] = $saved;
    }
}
// wp_check_filetype() inputs name entries of wp_get_mime_types() by position, in the order given.
function wprs_mime_picks(array $picks): array {
    $keys = array_keys(wp_get_mime_types());
    $mimes = [];
    foreach ($picks as $i) { $mimes[$keys[$i]] = wp_get_mime_types()[$keys[$i]]; }
    return $mimes;
}
// A PHP value from the corpus transport: {"hex"} strings and {"array": [[key, value], ...]}.
function wprs_tx_prime($in) {
    foreach (($in['primed'] ?? []) as $t) {
        $id = (int) $t['id'];
        wp_cache_set($id, new WP_Term((object) [
            'term_id' => $id, 'name' => hex2bin($t['name']), 'slug' => 'slug', 'term_group' => 0,
            'term_taxonomy_id' => $id, 'taxonomy' => hex2bin($t['taxonomy']), 'description' => '',
            'parent' => (int) ($t['parent'] ?? 0), 'count' => 0, 'filter' => 'raw',
        ]), 'terms');
    }
    foreach (($in['rel'] ?? []) as $r) {
        wp_cache_set((int) $r['id'], array_map('intval', $r['ids']), hex2bin($r['taxonomy']) . '_relationships');
    }
}
function wprs_tx_cleanup($in) {
    foreach (($in['primed'] ?? []) as $t) { wp_cache_delete((int) $t['id'], 'terms'); }
    foreach (($in['rel'] ?? []) as $r) { wp_cache_delete((int) $r['id'], hex2bin($r['taxonomy']) . '_relationships'); }
}
function wprs_tx_term_arg($in) {
    $t = $in['term'];
    if (isset($t['id'])) { return (int) $t['id']; }
    $s = $t['object'];
    $props = ['term_id' => (int) $s['id'], 'taxonomy' => hex2bin($s['taxonomy']), 'name' => hex2bin($s['name']),
              'parent' => (int) ($s['parent'] ?? 0)];
    if (isset($s['filter'])) { $props['filter'] = hex2bin($s['filter']); }
    $obj = (object) $props;
    return !empty($s['wp_term']) ? new WP_Term($obj) : $obj;
}
function wprs_tx_result($v) {
    if (null === $v) { return ['kind' => 'null']; }
    if (is_bool($v)) { return ['kind' => 'bool', 'v' => $v]; }
    if (is_int($v)) { return ['kind' => 'int', 'v' => $v]; }
    if (is_array($v)) { return ['kind' => 'list', 'items' => array_map('wprs_tx_result', array_values($v))]; }
    if (is_wp_error($v)) { return ['kind' => 'error', 'code' => bin2hex((string) $v->get_error_code())]; }
    return ['kind' => 'term', 'props' => wprs_url_transport((array) $v)];
}

function wprs_value_in($v) {
    if (!is_array($v)) { return $v; }
    if (isset($v['hex'])) { return hex2bin($v['hex']); }
    $array = [];
    foreach ($v['array'] as [$key, $item]) { $array[wprs_value_in($key)] = wprs_value_in($item); }
    return $array;
}
// post.php read helpers: hook tracing and synthetic posts primed into the object cache,
// so get_post() resolves them without touching the database.
function wprs_post_trace(array $names): void {
    foreach ($names as $hex) {
        $name = hex2bin($hex);
        add_filter($name, static function ($v, ...$rest) use ($name) {
            return (string) $v . '[' . $name . ':' . implode(':', array_map(static fn($x) => is_object($x) ? 'obj' : (string) $x, $rest)) . ']';
        }, 10, 3);
    }
}
function wprs_post_arg($spec) {
    if (is_array($spec) && isset($spec['obj'])) {
        $props = wprs_value_in($spec['obj']['props']);
        return 'WP_Post' === $spec['obj']['class'] ? new WP_Post((object) $props) : (object) $props;
    }
    return wprs_value_in($spec);
}
function wprs_post_prime(array $posts): array {
    $ids = [];
    foreach ($posts as $p) {
        $id = (int) $p['id'];
        wp_cache_set($id, (object) wprs_value_in($p['row']), 'posts');
        $meta = [];
        if (null !== $p['trash_status']) {
            $meta['_wp_trash_meta_status'] = [hex2bin($p['trash_status'])];
        }
        foreach ($p['meta_all'] ?? [] as [$mk, $mvs]) {
            $meta[hex2bin($mk)] = array_map('wprs_value_in', $mvs);
        }
        foreach ($p['meta'] ?? [] as [$mk, $mv]) {
            $meta[hex2bin($mk)] = [maybe_serialize(wprs_value_in($mv))];
        }
        if ($meta) { wp_cache_set($id, $meta, 'post_meta'); }
        $ids[] = $id;
    }
    return $ids;
}
if ($function === 'wp_list_pluck' || $function === 'wp_filter_object_list' || $function === 'size_format') {
    // A row without the field reads null with an "Undefined array key" warning, and size_format()
    // divides a leading-numeric string with an "A non-numeric value" warning; keep them out of the output.
    set_error_handler(static fn() => true, E_WARNING);
}
$output = [];
foreach ($inputs['cases'] as $case) {
    $in = $case['input'];
    $text = isset($in['hex']) ? hex2bin($in['hex']) : null;
    $scalar = static fn($v) => is_array($v) ? hex2bin($v['hex']) : $v;
    $value = match ($function) {
        'is_serialized' => is_serialized($text, $in['strict']),
        'is_serialized_string', 'bool_from_yn', 'wp_is_stream', 'path_is_absolute' => $function($text),
        'wp_normalize_path' => wprs_url_transport(wp_normalize_path($text)),
        'path_join' => wprs_url_transport(path_join(hex2bin($in['base']), $text)),
        'validate_file' => validate_file($text, array_map('hex2bin', $in['allowed'])),
        'wp_is_uuid' => wp_is_uuid($text, $scalar($in['version'])),
        'get_status_header_desc' => get_status_header_desc($scalar($in['code'])),
        'wp_get_mime_types', 'wp_get_ext_types' => wprs_url_transport($function()),
        'wp_check_filetype' => wprs_url_transport(wp_check_filetype($text, wprs_mime_picks($in['picks']))),
        'wp_ext2type', 'wp_get_default_extension_for_mime_type', 'human_readable_duration' =>
            wprs_url_transport($function($text)),
        'wp_is_heic_image_mime_type' => wp_is_heic_image_mime_type($text),
        'wp_fuzzy_number_match' => wp_fuzzy_number_match($scalar($in['expected']), $scalar($in['actual']),
            $in['precision']),
        'wp_parse_list', 'wp_parse_id_list', 'wp_is_numeric_array' =>
            wprs_url_transport($function(wprs_value_in($in['value']))),
        'wp_array_slice_assoc' => wprs_url_transport(wp_array_slice_assoc(wprs_value_in($in['array']),
            wprs_value_in($in['keys']))),
        '_wp_array_get' => wprs_url_transport(_wp_array_get(wprs_value_in($in['array']), wprs_value_in($in['path']),
            wprs_value_in($in['value']))),
        '_wp_array_set' => (static function () use ($in) {
            $array = wprs_value_in($in['array']);
            _wp_array_set($array, wprs_value_in($in['path']), wprs_value_in($in['value']));
            return wprs_url_transport($array);
        })(),
        'wp_checkdate' => wp_checkdate(wprs_value_in($in['month']), wprs_value_in($in['day']),
            wprs_value_in($in['year']), wprs_value_in($in['source'])),
        'wp_list_pluck' => wprs_url_transport(wp_list_pluck(wprs_value_in($in['list']), wprs_value_in($in['field']),
            wprs_value_in($in['index_key']))),
        'maybe_serialize', 'maybe_unserialize' => wprs_url_transport($function(wprs_value_in($in['value']))),
        'wp_filter_object_list' => wprs_url_transport(wp_filter_object_list(wprs_value_in($in['list']),
            wprs_value_in($in['args']), wprs_value_in($in['operator']), wprs_value_in($in['field']))),
        'wp_list_filter' => wprs_url_transport(wp_list_filter(wprs_value_in($in['list']), wprs_value_in($in['args']),
            wprs_value_in($in['operator']))),
        '_wp_to_kebab_case' => wprs_url_transport(_wp_to_kebab_case($text)),
        'number_format_i18n', 'size_format' => wprs_url_transport($function(wprs_value_in($in['value']),
            wprs_value_in($in['decimals']))),
        '__return_true', '__return_false', '__return_zero',
        '__return_empty_array', '__return_null', '__return_empty_string' => wprs_url_transport($function()),
        '_cleanup_header_comment', 'get_tag_regex',
        '_wp_scrub_utf8_fallback', '_wp_utf8_encode_fallback', '_wp_utf8_decode_fallback',
        '_wp_json_convert_string' =>
            wprs_url_transport($function($text)),
        '_wp_json_sanity_check' => (static function () use ($in) {
            try {
                return ['ok' => true, 'value' => wprs_url_transport(_wp_json_sanity_check(wprs_value_in($in['value']), $in['depth']))];
            } catch (Exception $e) {
                return ['ok' => false, 'error' => $e->getMessage()];
            }
        })(),
        'wp_has_noncharacters', '_wp_is_valid_utf8_fallback' => $function($text),
        '_wp_has_noncharacters_fallback' => wprs_observe_action('deprecated_function_run', 3, static fn() => _wp_has_noncharacters_fallback($text)),
        '_wp_scan_utf8' => (static function () use ($text, $in) {
            $at = $in['at'];
            $inv = 0;
            $has_nc = false;
            $cnt = _wp_scan_utf8($text, $at, $inv, $in['max_bytes'], $in['max_code_points'], $has_nc);
            return ['count' => $cnt, 'at' => $at, 'invalid_length' => $inv, 'has_noncharacters' => (bool) $has_nc];
        })(),
        '_wp_utf8_codepoint_count' => null === $in['max_byte_length']
            ? _wp_utf8_codepoint_count($text, $in['byte_offset'])
            : _wp_utf8_codepoint_count($text, $in['byte_offset'], $in['max_byte_length']),
        '_wp_utf8_codepoint_span' => (static function () use ($text, $in) {
            $found = 0;
            $span = _wp_utf8_codepoint_span($text, $in['byte_offset'], $in['max_code_points'], $found);
            return ['span' => $span, 'found' => $found];
        })(),
        '_wp_mysql_week' => (static function () use ($text, $in) {
            $cb = static fn() => wprs_value_in($in['start_of_week']);
            add_filter('pre_option_start_of_week', $cb, 10, 0);
            try {
                return wprs_url_transport(_wp_mysql_week($text));
            } finally {
                remove_filter('pre_option_start_of_week', $cb, 10);
            }
        })(),
        'wp_unique_id' => array_map(static fn($p) => wprs_url_transport(wp_unique_id(hex2bin($p))), $in['prefixes']),
        'wp_unique_prefixed_id' => array_map(
            static fn($p) => wprs_url_transport(wp_unique_prefixed_id(wprs_value_in($p))),
            $in['prefixes']
        ),
        'wp_unique_id_from_values' => wprs_observe_action(
            'doing_it_wrong_run',
            3,
            static fn() => wprs_url_transport(wp_unique_id_from_values(wprs_value_in($in['data']), hex2bin($in['prefix'])))
        ),
        '_deprecated_function' => ['calls' => wprs_observe_action(
            'deprecated_function_run',
            3,
            static fn() => _deprecated_function(hex2bin($in['name']), hex2bin($in['version']), hex2bin($in['replacement']))
        )['calls']],
        '_deprecated_constructor' => ['calls' => wprs_observe_action(
            'deprecated_constructor_run',
            3,
            static fn() => _deprecated_constructor(hex2bin($in['class']), hex2bin($in['version']), hex2bin($in['parent']))
        )['calls']],
        '_deprecated_class' => ['calls' => wprs_observe_action(
            'deprecated_class_run',
            3,
            static fn() => _deprecated_class(hex2bin($in['class']), hex2bin($in['version']), hex2bin($in['replacement']))
        )['calls']],
        '_deprecated_file' => ['calls' => wprs_observe_action(
            'deprecated_file_included',
            4,
            static fn() => _deprecated_file(hex2bin($in['file']), hex2bin($in['version']), hex2bin($in['replacement']), hex2bin($in['message']))
        )['calls']],
        '_deprecated_argument' => ['calls' => wprs_observe_action(
            'deprecated_argument_run',
            3,
            static fn() => _deprecated_argument(hex2bin($in['name']), hex2bin($in['version']), hex2bin($in['message']))
        )['calls']],
        '_deprecated_hook' => ['calls' => wprs_observe_action(
            'deprecated_hook_run',
            4,
            static fn() => _deprecated_hook(hex2bin($in['hook']), hex2bin($in['version']), hex2bin($in['replacement']), hex2bin($in['message']))
        )['calls']],
        '_doing_it_wrong' => ['calls' => wprs_observe_action(
            'doing_it_wrong_run',
            3,
            static fn() => _doing_it_wrong(hex2bin($in['name']), hex2bin($in['message']), hex2bin($in['version']))
        )['calls']],
        '_wp_filter_build_unique_id' => (static function () use ($in) {
            $obj = null;
            $cb = wprs_callback_in($in['callback'], $obj);
            $res = _wp_filter_build_unique_id(hex2bin($in['hook_name']), $cb, $in['priority']);
            if (null === $res) {
                return null;
            }
            if (null !== $obj) {
                $id = (string) spl_object_id($obj);
                if (str_starts_with($res, 'spl_object_id:' . $id)) {
                    $res = 'spl_object_id:1' . substr($res, strlen('spl_object_id:' . $id));
                } elseif (str_starts_with($res, $id)) {
                    $res = '1' . substr($res, strlen($id));
                }
            }
            return wprs_url_transport($res);
        })(),
        'plugin_basename' => (static function () use ($text, $in) {
            global $wp_plugin_paths;
            $saved = $wp_plugin_paths;
            $wp_plugin_paths = wprs_load_plugin_paths($in['plugin_paths']);
            try {
                return wprs_url_transport(plugin_basename(wprs_virt_to_real_path($text)));
            } finally {
                $wp_plugin_paths = $saved;
            }
        })(),
        'wp_register_plugin_realpath' => (static function () use ($text, $in) {
            global $wp_plugin_paths;
            $saved = $wp_plugin_paths;
            $wp_plugin_paths = wprs_load_plugin_paths($in['plugin_paths']);
            try {
                $ok = wp_register_plugin_realpath(wprs_virt_to_real_path($text));
                $paths = [];
                foreach ($wp_plugin_paths as $k => $v) {
                    $paths[] = [wprs_url_transport(wprs_real_to_virt_path($k)), wprs_url_transport(wprs_real_to_virt_path($v))];
                }
                return ['ok' => $ok, 'paths' => $paths];
            } finally {
                $wp_plugin_paths = $saved;
            }
        })(),
        'plugin_dir_path' => wprs_url_transport(plugin_dir_path($text)),
        'plugins_url', 'plugin_dir_url' => (static function () use ($function, $text, $in) {
            global $wp_plugin_paths;
            $saved = $wp_plugin_paths;
            $wp_plugin_paths = wprs_load_plugin_paths($in['plugin_paths']);
            $scheme_cb = static function ($url) {
                return str_replace(
                    [WP_PLUGIN_URL, WPMU_PLUGIN_URL],
                    ['http://example.com/wp-content/plugins', 'http://example.com/wp-content/mu-plugins'],
                    $url
                );
            };
            $calls = [];
            $filter = $in['filter'];
            $url_cb = static function ($url, $path, $plugin) use (&$calls, $filter) {
                $calls[] = [
                    wprs_url_transport($url),
                    wprs_url_transport($path),
                    wprs_url_transport(wprs_real_to_virt_path($plugin)),
                ];
                return null === $filter ? $url : hex2bin($filter);
            };
            add_filter('set_url_scheme', $scheme_cb, 10, 1);
            add_filter('plugins_url', $url_cb, 10, 3);
            try {
                $res = 'plugins_url' === $function
                    ? plugins_url(hex2bin($in['path']), wprs_virt_to_real_path(hex2bin($in['plugin'])))
                    : plugin_dir_url(wprs_virt_to_real_path($text));
                return ['result' => wprs_url_transport($res), 'calls' => $calls];
            } finally {
                remove_filter('set_url_scheme', $scheme_cb, 10);
                remove_filter('plugins_url', $url_cb, 10);
                $wp_plugin_paths = $saved;
            }
        })(),
        'register_activation_hook', 'register_deactivation_hook' => (static function () use ($function, $text, $in) {
            global $wp_plugin_paths, $wp_filter, $wp_actions, $wp_current_filter;
            $saved = [$wp_plugin_paths, $wp_filter, $wp_actions, $wp_current_filter];
            $wp_plugin_paths = wprs_load_plugin_paths($in['plugin_paths']);
            $wp_filter = [];
            $wp_actions = [];
            $wp_current_filter = [];
            try {
                $calls = [];
                $cb = static function (...$a) use (&$calls) {
                    $calls[] = [
                        'id' => 'cb',
                        'args' => array_map('wprs_url_transport', $a),
                        'current' => current_action(),
                        'doing_any' => doing_action(),
                        'doing_nested' => false,
                    ];
                    return $a[0] ?? null;
                };
                $real_file = wprs_virt_to_real_path($text);
                $function($real_file, $cb);
                $base = plugin_basename($real_file);
                $hook = ('register_activation_hook' === $function ? 'activate_' : 'deactivate_') . $base;
                $has = wprs_url_transport(has_action($hook, $cb));
                do_action($hook, 'arg1');
                return ['hook' => $hook, 'has' => $has, 'calls' => $calls];
            } finally {
                [$wp_plugin_paths, $wp_filter, $wp_actions, $wp_current_filter] = $saved;
            }
        })(),
        'register_uninstall_hook' => (static function () use ($text, $in) {
            global $wp_plugin_paths;
            $saved_paths = $wp_plugin_paths;
            $wp_plugin_paths = wprs_load_plugin_paths($in['plugin_paths']);
            $stored = wprs_value_in($in['initial']);
            $updated = false;
            $get_cb = static fn() => $stored;
            $upd_cb = static function ($new_val, $old_val) use (&$stored, &$updated) {
                $stored = $new_val;
                $updated = true;
                return $old_val;
            };
            $calls = [];
            $diw_cb = static function (...$a) use (&$calls) {
                $calls[] = array_map('wprs_url_transport', $a);
            };
            add_filter('pre_option_uninstall_plugins', $get_cb, 10, 0);
            add_filter('pre_update_option_uninstall_plugins', $upd_cb, 10, 2);
            add_action('doing_it_wrong_run', $diw_cb, 10, 3);
            try {
                $obj = null;
                $cb = wprs_callback_in($in['callback'], $obj);
                register_uninstall_hook(wprs_virt_to_real_path($text), $cb);
                return [
                    'updated' => $updated,
                    'uninstallable' => wprs_url_transport($stored),
                    'calls' => $calls,
                ];
            } finally {
                remove_filter('pre_option_uninstall_plugins', $get_cb, 10);
                remove_filter('pre_update_option_uninstall_plugins', $upd_cb, 10);
                remove_action('doing_it_wrong_run', $diw_cb, 10);
                $wp_plugin_paths = $saved_paths;
            }
        })(),
        'add_action', 'remove_action', 'remove_all_actions', 'has_action',
        'current_action', 'doing_action', 'apply_filters_ref_array',
        'do_action_ref_array', '_wp_call_all_hook',
        'apply_filters_deprecated', 'do_action_deprecated' => wprs_replay_plugin_hook_fn($function, $in),
        '_http_build_query' => wprs_url_transport(_http_build_query(
            wprs_value_in($in['data']),
            null === $in['prefix'] ? null : hex2bin($in['prefix']),
            null === $in['sep'] ? null : hex2bin($in['sep']),
            hex2bin($in['key']),
            $in['urlencode']
        )),
        'remove_query_arg' => wprs_url_transport(remove_query_arg(
            wprs_value_in($in['key']),
            hex2bin($in['query'])
        )),
        'wp_removable_query_args' => (static function () use ($in) {
            $calls = [];
            $extra = $in['extra'];
            $cb = static function ($args) use (&$calls, $extra) {
                $calls[] = wprs_url_transport($args);
                if (null !== $extra) {
                    $args[] = hex2bin($extra);
                }
                return $args;
            };
            add_filter('removable_query_args', $cb, 10, 1);
            try {
                return ['result' => wprs_url_transport(wp_removable_query_args()), 'calls' => $calls];
            } finally {
                remove_filter('removable_query_args', $cb, 10);
            }
        })(),
        'add_magic_quotes' => wprs_url_transport(add_magic_quotes(wprs_value_in($in['array']))),
        'wp_parse_args' => wprs_url_transport(wp_parse_args(
            wprs_value_in($in['args']),
            wprs_value_in($in['defaults'])
        )),
        'wp_recursive_ksort' => (static function () use ($in) {
            $arr = wprs_value_in($in['array']);
            wp_recursive_ksort($arr);
            return wprs_url_transport($arr);
        })(),
        'wp_list_sort' => wprs_url_transport(wp_list_sort(
            wprs_value_in($in['list']),
            wprs_value_in($in['orderby']),
            hex2bin($in['order']),
            $in['preserve_keys']
        )),
        'wp_extract_urls' => wprs_url_transport(wp_extract_urls($text)),
        '_wp_json_prepare_data' => (static function () use ($in) {
            $calls = [];
            $cb = static function (...$a) use (&$calls) {
                $calls[] = array_map('wprs_url_transport', $a);
            };
            add_action('deprecated_function_run', $cb, 10, 3);
            add_filter('deprecated_function_trigger_error', '__return_false', 999);
            try {
                $res = _wp_json_prepare_data(wprs_value_in($in['value']));
                return ['result' => wprs_url_transport($res), 'calls' => $calls];
            } finally {
                remove_action('deprecated_function_run', $cb, 10);
                remove_filter('deprecated_function_trigger_error', '__return_false', 999);
            }
        })(),
        'wp_check_jsonp_callback' => wp_check_jsonp_callback(wprs_value_in($in['value'])),
        'wp_json_encode' => wprs_url_transport(wp_json_encode(
            wprs_value_in($in['value']),
            $in['flags'],
            $in['depth']
        )),
        'force_ssl_admin' => (static function () use ($in) {
            $saved = force_ssl_admin();
            force_ssl_admin(false);
            try {
                $out = [];
                foreach ($in['ops'] as $op) {
                    $out[] = force_ssl_admin($op);
                }
                return $out;
            } finally {
                force_ssl_admin($saved);
            }
        })(),
        'wp_suspend_cache_invalidation' => (static function () use ($in) {
            global $_wp_suspend_cache_invalidation;
            $saved = $_wp_suspend_cache_invalidation;
            $_wp_suspend_cache_invalidation = false;
            try {
                $out = [];
                foreach ($in['ops'] as $op) {
                    $out[] = wp_suspend_cache_invalidation($op);
                }
                return $out;
            } finally {
                $_wp_suspend_cache_invalidation = $saved;
            }
        })(),
        '_wp_timezone_choice_usort_callback' => (static function () use ($in) {
            $a = wprs_value_in($in['a']);
            $b = wprs_value_in($in['b']);
            $r = _wp_timezone_choice_usort_callback($a, $b);
            return $r < 0 ? -1 : ($r > 0 ? 1 : 0);
        })(),
        'wp_find_hierarchy_loop_tortoise_hare' => (static function () use ($in) {
            $parents = wprs_value_in($in['parents']);
            $cb = static function ($id) use ($parents) {
                return $parents[$id] ?? 0;
            };
            return wprs_url_transport(wp_find_hierarchy_loop_tortoise_hare(
                $cb,
                wprs_value_in($in['start']),
                wprs_value_in($in['override']),
                [],
                $in['return_loop']
            ));
        })(),
        'wp_find_hierarchy_loop' => (static function () use ($in) {
            $parents = wprs_value_in($in['parents']);
            $cb = static function ($id) use ($parents) {
                return $parents[$id] ?? 0;
            };
            return wprs_url_transport(wp_find_hierarchy_loop(
                $cb,
                wprs_value_in($in['start']),
                wprs_value_in($in['start_parent']),
                []
            ));
        })(),
        '_validate_cache_id' => (static function () use ($in) {
            $calls = [];
            $cb = static function (...$a) use (&$calls) {
                $calls[] = array_map('wprs_url_transport', $a);
            };
            add_action('doing_it_wrong_run', $cb, 10, 3);
            add_filter('doing_it_wrong_trigger_error', '__return_false', 999);
            try {
                $ok = _validate_cache_id(wprs_value_in($in['value']));
                return ['result' => $ok, 'calls' => $calls];
            } finally {
                remove_action('doing_it_wrong_run', $cb, 10);
                remove_filter('doing_it_wrong_trigger_error', '__return_false', 999);
            }
        })(),
        'xmlrpc_getposttitle' => (static function () use ($text, $in) {
            global $post_default_title;
            $saved = $post_default_title;
            $post_default_title = hex2bin($in['default']);
            try {
                return wprs_url_transport(xmlrpc_getposttitle($text));
            } finally {
                $post_default_title = $saved;
            }
        })(),
        'xmlrpc_getpostcategory' => (static function () use ($text, $in) {
            global $post_default_category;
            $saved = $post_default_category;
            $post_default_category = wprs_value_in($in['default']);
            try {
                return wprs_url_transport(xmlrpc_getpostcategory($text));
            } finally {
                $post_default_category = $saved;
            }
        })(),
        'xmlrpc_removepostdata' => wprs_url_transport(xmlrpc_removepostdata($text)),
        'wp_get_wp_version' => wp_get_wp_version(),
        'is_wp_version_compatible' => is_wp_version_compatible(wprs_value_in($in['required'])),
        'is_php_version_compatible' => is_php_version_compatible(wprs_value_in($in['required'])),
        'wp_get_default_update_php_url' => wp_get_default_update_php_url(),
        'wp_get_default_update_https_url' => wp_get_default_update_https_url(),
        'wp_get_update_php_url', 'wp_get_update_https_url',
        'wp_get_direct_php_update_url', 'wp_get_direct_update_https_url' => (static function () use ($function, $in) {
            $env_map = [
                'wp_get_update_php_url' => ['WP_UPDATE_PHP_URL', 'wp_update_php_url'],
                'wp_get_update_https_url' => ['WP_UPDATE_HTTPS_URL', 'wp_update_https_url'],
                'wp_get_direct_php_update_url' => ['WP_DIRECT_UPDATE_PHP_URL', 'wp_direct_php_update_url'],
                'wp_get_direct_update_https_url' => ['WP_DIRECT_UPDATE_HTTPS_URL', 'wp_direct_update_https_url'],
            ];
            [$env_var, $hook] = $env_map[$function];
            $prev = getenv($env_var);
            if (null === $in['env']) {
                putenv($env_var);
            } else {
                putenv($env_var . '=' . hex2bin($in['env']));
            }
            $calls = [];
            $filter = $in['filter'];
            $cb = static function ($url) use (&$calls, $filter) {
                $calls[] = wprs_url_transport($url);
                return null === $filter ? $url : hex2bin($filter);
            };
            add_filter($hook, $cb, 10, 1);
            try {
                return ['result' => wprs_url_transport($function()), 'calls' => $calls];
            } finally {
                remove_filter($hook, $cb, 10);
                if (false === $prev) {
                    putenv($env_var);
                } else {
                    putenv($env_var . '=' . $prev);
                }
            }
        })(),
        'wp_get_update_php_annotation', 'wp_update_php_annotation' => (static function () use ($function, $in) {
            $prev = getenv('WP_UPDATE_PHP_URL');
            if (null === $in['env']) {
                putenv('WP_UPDATE_PHP_URL');
            } else {
                putenv('WP_UPDATE_PHP_URL=' . hex2bin($in['env']));
            }
            $filter = $in['filter'];
            $cb = static function ($url) use ($filter) {
                return null === $filter ? $url : hex2bin($filter);
            };
            add_filter('wp_update_php_url', $cb, 10, 1);
            try {
                if ('wp_get_update_php_annotation' === $function) {
                    return wprs_url_transport(wp_get_update_php_annotation());
                }
                ob_start();
                $ret = wp_update_php_annotation(
                    hex2bin($in['before']),
                    hex2bin($in['after']),
                    $in['display']
                );
                $echoed = ob_get_clean();
                return [
                    'return' => wprs_url_transport($ret),
                    'echoed' => wprs_url_transport($echoed),
                ];
            } finally {
                remove_filter('wp_update_php_url', $cb, 10);
                if (false === $prev) {
                    putenv('WP_UPDATE_PHP_URL');
                } else {
                    putenv('WP_UPDATE_PHP_URL=' . $prev);
                }
            }
        })(),
        'wp_direct_php_update_button' => (static function () use ($in) {
            $prev = getenv('WP_DIRECT_UPDATE_PHP_URL');
            if (null === $in['env']) {
                putenv('WP_DIRECT_UPDATE_PHP_URL');
            } else {
                putenv('WP_DIRECT_UPDATE_PHP_URL=' . hex2bin($in['env']));
            }
            $filter = $in['filter'];
            $cb = static function ($url) use ($filter) {
                return null === $filter ? $url : hex2bin($filter);
            };
            add_filter('wp_direct_php_update_url', $cb, 10, 1);
            try {
                ob_start();
                wp_direct_php_update_button();
                return wprs_url_transport(ob_get_clean());
            } finally {
                remove_filter('wp_direct_php_update_url', $cb, 10);
                if (false === $prev) {
                    putenv('WP_DIRECT_UPDATE_PHP_URL');
                } else {
                    putenv('WP_DIRECT_UPDATE_PHP_URL=' . $prev);
                }
            }
        })(),
        'wp_get_admin_notice', 'wp_admin_notice' => (static function () use ($function, $in) {
            $calls = [];
            $diw = static function (...$a) use (&$calls) {
                $calls[] = ['diw', array_map('wprs_url_transport', $a)];
            };
            $args_cb = static function ($args, $msg) use (&$calls, $in) {
                $calls[] = ['args', wprs_url_transport($args), wprs_url_transport($msg)];
                if (null !== $in['filter_type']) {
                    $args['type'] = hex2bin($in['filter_type']);
                }
                return $args;
            };
            $markup_cb = static function ($markup, $msg, $args) use (&$calls, $in) {
                $calls[] = ['markup', wprs_url_transport($markup)];
                return null === $in['filter_markup'] ? $markup : hex2bin($in['filter_markup']);
            };
            $action_cb = static function ($msg, $args) use (&$calls) {
                $calls[] = ['action', wprs_url_transport($msg), wprs_url_transport($args)];
            };
            add_action('doing_it_wrong_run', $diw, 10, 3);
            add_filter('doing_it_wrong_trigger_error', '__return_false', 999);
            add_filter('wp_admin_notice_args', $args_cb, 10, 2);
            add_filter('wp_admin_notice_markup', $markup_cb, 10, 3);
            add_action('wp_admin_notice', $action_cb, 10, 2);
            try {
                $msg = hex2bin($in['message']);
                $args = wprs_value_in($in['args']);
                if ('wp_get_admin_notice' === $function) {
                    $res = wp_get_admin_notice($msg, $args);
                } else {
                    ob_start();
                    wp_admin_notice($msg, $args);
                    $res = ob_get_clean();
                }
                return ['result' => wprs_url_transport($res), 'calls' => $calls];
            } finally {
                remove_action('doing_it_wrong_run', $diw, 10);
                remove_filter('doing_it_wrong_trigger_error', '__return_false', 999);
                remove_filter('wp_admin_notice_args', $args_cb, 10);
                remove_filter('wp_admin_notice_markup', $markup_cb, 10);
                remove_action('wp_admin_notice', $action_cb, 10);
            }
        })(),
        'wp_fast_hash' => wprs_url_transport(wp_fast_hash($text)),
        'wp_verify_fast_hash' => (static function () use ($text, $in) {
            $hash = $in['match'] ? wp_fast_hash($text) : hex2bin($in['hash']);
            return wp_verify_fast_hash($text, $hash);
        })(),
        'wp_timezone_string' => (static function () use ($in) {
            $tz = wprs_value_in($in['timezone_string']);
            $off = wprs_value_in($in['gmt_offset']);
            $cb_tz = static fn () => $tz;
            $cb_off = static fn () => $off;
            add_filter('pre_option_timezone_string', $cb_tz, 999);
            add_filter('pre_option_gmt_offset', $cb_off, 999);
            try {
                return wprs_url_transport(wp_timezone_string());
            } finally {
                remove_filter('pre_option_timezone_string', $cb_tz, 999);
                remove_filter('pre_option_gmt_offset', $cb_off, 999);
            }
        })(),
        'get_weekstartend' => (static function () use ($in) {
            $def = (int) $in['default_start_of_week'];
            $cb = static fn () => $def;
            add_filter('pre_option_start_of_week', $cb, 999);
            try {
                return wprs_url_transport(get_weekstartend(hex2bin($in['mysql']), wprs_value_in($in['start_of_week'])));
            } finally {
                remove_filter('pre_option_start_of_week', $cb, 999);
            }
        })(),
        'wp_maybe_decline_date' => (static function () use ($in) {
            global $wp_locale;
            $saved_gen = $wp_locale->month_genitive;
            $cb = static function ($translation, $text, $context) use ($in) {
                if ('decline months names: on or off' === $context) {
                    return $in['decline_on'] ? 'on' : 'off';
                }
                return $translation;
            };
            add_filter('gettext_with_context', $cb, 999, 3);
            if ($in['decline_on']) {
                $wp_locale->month_genitive = [
                    '01' => 'JanGen', '02' => 'FebGen', '03' => 'MarGen', '04' => 'AprGen',
                    '05' => 'MayGen', '06' => 'JunGen', '07' => 'JulGen', '08' => 'AugGen',
                    '09' => 'SepGen', '10' => 'OctGen', '11' => 'NovGen', '12' => 'DecGen',
                ];
            }
            try {
                return wprs_url_transport(wp_maybe_decline_date(hex2bin($in['date']), hex2bin($in['format'])));
            } finally {
                remove_filter('gettext_with_context', $cb, 999);
                $wp_locale->month_genitive = $saved_gen;
            }
        })(),
        'wp_date' => (static function () use ($in) {
            $calls = [];
            $cb_tz = static fn () => $in['site_tz'];
            $cb_off = static fn () => $in['site_offset'];
            add_filter('pre_option_timezone_string', $cb_tz, 999);
            add_filter('pre_option_gmt_offset', $cb_off, 999);
            $cb = null;
            if (null !== $in['filter_prefix']) {
                $pref = hex2bin($in['filter_prefix']);
                $cb = static function ($date, $format, $timestamp, $tz) use (&$calls, $pref) {
                    $calls[] = [wprs_url_transport($date), wprs_url_transport($format)];
                    return $pref . $date;
                };
                add_filter('wp_date', $cb, 10, 4);
            }
            try {
                $tz = null === $in['timezone'] ? null : new DateTimeZone($in['timezone']);
                $res = wp_date(hex2bin($in['format']), wprs_value_in($in['timestamp']), $tz);
                return ['result' => wprs_url_transport($res), 'calls' => $calls];
            } finally {
                remove_filter('pre_option_timezone_string', $cb_tz, 999);
                remove_filter('pre_option_gmt_offset', $cb_off, 999);
                if (null !== $cb) {
                    remove_filter('wp_date', $cb, 10);
                }
            }
        })(),
        'date_i18n' => (static function () use ($in) {
            $calls = [];
            $cb_tz = static fn () => $in['site_tz'];
            $cb_off = static fn () => $in['site_offset'];
            add_filter('pre_option_timezone_string', $cb_tz, 999);
            add_filter('pre_option_gmt_offset', $cb_off, 999);
            $cb = null;
            if (null !== $in['filter_prefix']) {
                $pref = hex2bin($in['filter_prefix']);
                $cb = static function ($date, $format, $timestamp, $gmt) use (&$calls, $pref) {
                    $calls[] = [wprs_url_transport($date), wprs_url_transport($format), wprs_url_transport($gmt)];
                    return $pref . $date;
                };
                add_filter('date_i18n', $cb, 10, 4);
            }
            try {
                $res = date_i18n(hex2bin($in['format']), wprs_value_in($in['timestamp']), $in['gmt']);
                return ['result' => wprs_url_transport($res), 'calls' => $calls];
            } finally {
                remove_filter('pre_option_timezone_string', $cb_tz, 999);
                remove_filter('pre_option_gmt_offset', $cb_off, 999);
                if (null !== $cb) {
                    remove_filter('date_i18n', $cb, 10);
                }
            }
        })(),
        'mysql2date' => (static function () use ($in) {
            $cb_tz = static fn () => $in['site_tz'];
            $cb_off = static fn () => $in['site_offset'];
            add_filter('pre_option_timezone_string', $cb_tz, 999);
            add_filter('pre_option_gmt_offset', $cb_off, 999);
            try {
                return wprs_url_transport(mysql2date(hex2bin($in['format']), hex2bin($in['date']), $in['translate']));
            } finally {
                remove_filter('pre_option_timezone_string', $cb_tz, 999);
                remove_filter('pre_option_gmt_offset', $cb_off, 999);
            }
        })(),
        'current_time' => (static function () use ($in) {
            $cb_tz = static fn () => $in['site_tz'];
            $cb_off = static fn () => $in['site_offset'];
            add_filter('pre_option_timezone_string', $cb_tz, 999);
            add_filter('pre_option_gmt_offset', $cb_off, 999);
            try {
                $kind = hex2bin($in['type']);
                if ('timestamp_diff' === $kind) {
                    return current_time('timestamp', false) - current_time('timestamp', true);
                }
                return wprs_url_transport(current_time($kind, $in['gmt']));
            } finally {
                remove_filter('pre_option_timezone_string', $cb_tz, 999);
                remove_filter('pre_option_gmt_offset', $cb_off, 999);
            }
        })(),
        'is_new_day' => (static function () use ($in) {
            global $currentday, $previousday;
            $sc = $currentday;
            $sp = $previousday;
            $currentday = wprs_value_in($in['currentday']);
            $previousday = wprs_value_in($in['previousday']);
            try {
                return is_new_day();
            } finally {
                $currentday = $sc;
                $previousday = $sp;
            }
        })(),
        'wp_get_raw_referer' => (static function () use ($in) {
            $sr = $_REQUEST['_wp_http_referer'] ?? null;
            $has_sr = array_key_exists('_wp_http_referer', $_REQUEST);
            $sh = $_SERVER['HTTP_REFERER'] ?? null;
            $has_sh = array_key_exists('HTTP_REFERER', $_SERVER);
            if (null === $in['request']) {
                unset($_REQUEST['_wp_http_referer']);
            } else {
                $_REQUEST['_wp_http_referer'] = wprs_value_in($in['request']);
            }
            if (null === $in['server']) {
                unset($_SERVER['HTTP_REFERER']);
            } else {
                $_SERVER['HTTP_REFERER'] = wprs_value_in($in['server']);
            }
            try {
                return wprs_url_transport(wp_get_raw_referer());
            } finally {
                if ($has_sr) { $_REQUEST['_wp_http_referer'] = $sr; } else { unset($_REQUEST['_wp_http_referer']); }
                if ($has_sh) { $_SERVER['HTTP_REFERER'] = $sh; } else { unset($_SERVER['HTTP_REFERER']); }
            }
        })(),
        'wp_referer_field' => (static function () use ($in) {
            $su = $_SERVER['REQUEST_URI'] ?? null;
            $_SERVER['REQUEST_URI'] = hex2bin($in['request_uri']);
            try {
                ob_start();
                $ret = wp_referer_field($in['display']);
                $echo = ob_get_clean();
                return ['return' => wprs_url_transport($ret), 'echo' => wprs_url_transport($echo)];
            } finally {
                if (null === $su) { unset($_SERVER['REQUEST_URI']); } else { $_SERVER['REQUEST_URI'] = $su; }
            }
        })(),
        'wp_nonce_url' => (static function () use ($in) {
            $nonce = wp_create_nonce(-1);
            $res = wp_nonce_url(hex2bin($in['url']), -1, hex2bin($in['name']));
            return wprs_url_transport(str_replace($nonce, 'NONCE_TOKEN', $res));
        })(),
        'wp_nonce_field' => (static function () use ($in) {
            $su = $_SERVER['REQUEST_URI'] ?? null;
            $_SERVER['REQUEST_URI'] = hex2bin($in['request_uri']);
            $nonce = wp_create_nonce(-1);
            try {
                ob_start();
                $ret = wp_nonce_field(-1, hex2bin($in['name']), $in['referer'], $in['display']);
                $echo = ob_get_clean();
                return [
                    'return' => wprs_url_transport(str_replace($nonce, 'NONCE_TOKEN', $ret)),
                    'echo' => wprs_url_transport(str_replace($nonce, 'NONCE_TOKEN', $echo)),
                ];
            } finally {
                if (null === $su) { unset($_SERVER['REQUEST_URI']); } else { $_SERVER['REQUEST_URI'] = $su; }
            }
        })(),
        'mbstring_binary_safe_encoding' => wprs_url_transport(mbstring_binary_safe_encoding($in['reset'])),
        'reset_mbstring_encoding' => wprs_url_transport(reset_mbstring_encoding()),
        'is_lighttpd_before_150' => (static function () use ($in) {
            $s = $_SERVER['SERVER_SOFTWARE'] ?? null;
            $_SERVER['SERVER_SOFTWARE'] = hex2bin($in['server_software']);
            try {
                return is_lighttpd_before_150();
            } finally {
                if (null === $s) { unset($_SERVER['SERVER_SOFTWARE']); } else { $_SERVER['SERVER_SOFTWARE'] = $s; }
            }
        })(),
        'apache_mod_loaded' => (static function () use ($in) {
            global $is_apache;
            $saved = $is_apache;
            $is_apache = $in['is_apache'];
            try {
                return apache_mod_loaded(hex2bin($in['mod']), $in['default']);
            } finally {
                $is_apache = $saved;
            }
        })(),
        'iis7_supports_permalinks' => (static function () use ($in) {
            global $is_iis7;
            $saved = $is_iis7;
            $s_rw = $_SERVER['IIS_UrlRewriteModule'] ?? null;
            $is_iis7 = $in['is_iis7'];
            if ($in['has_rewrite']) { $_SERVER['IIS_UrlRewriteModule'] = '7.1'; } else { unset($_SERVER['IIS_UrlRewriteModule']); }
            $calls = [];
            $cb = null;
            if (null !== $in['filter']) {
                $ov = $in['filter'];
                $cb = static function ($v) use (&$calls, $ov) {
                    $calls[] = wprs_url_transport($v);
                    return $ov;
                };
                add_filter('iis7_supports_permalinks', $cb, 10, 1);
            }
            try {
                return ['result' => wprs_url_transport(iis7_supports_permalinks()), 'calls' => $calls];
            } finally {
                $is_iis7 = $saved;
                if (null === $s_rw) { unset($_SERVER['IIS_UrlRewriteModule']); } else { $_SERVER['IIS_UrlRewriteModule'] = $s_rw; }
                if (null !== $cb) { remove_filter('iis7_supports_permalinks', $cb, 10); }
            }
        })(),
        '_mce_set_direction' => (static function () use ($in) {
            global $wp_locale;
            $saved = $wp_locale->text_direction;
            $wp_locale->text_direction = $in['is_rtl'] ? 'rtl' : 'ltr';
            try {
                return wprs_url_transport(_mce_set_direction(wprs_value_in($in['mce_init'])));
            } finally {
                $wp_locale->text_direction = $saved;
            }
        })(),
        '_config_wp_home' => (static function () use ($in) {
            $res = _config_wp_home(hex2bin($in['url']));
            if (defined('WP_HOME')) {
                $res = str_replace(untrailingslashit(WP_HOME), 'http://wp-config.example', $res);
            }
            return wprs_url_transport($res);
        })(),
        '_config_wp_siteurl' => (static function () use ($in) {
            $res = _config_wp_siteurl(hex2bin($in['url']));
            if (defined('WP_SITEURL')) {
                $res = str_replace(untrailingslashit(WP_SITEURL), 'http://wp-config.example', $res);
            }
            return wprs_url_transport($res);
        })(),
        'wp_is_serving_rest_request' => wp_is_serving_rest_request(),
        '_device_can_upload' => (static function () use ($in) {
            $s = $_SERVER['HTTP_USER_AGENT'] ?? null;
            $_SERVER['HTTP_USER_AGENT'] = hex2bin($in['ua']);
            try {
                return _device_can_upload();
            } finally {
                if (null === $s) { unset($_SERVER['HTTP_USER_AGENT']); } else { $_SERVER['HTTP_USER_AGENT'] = $s; }
            }
        })(),
        'wp_post_preview_js' => (static function () use ($in) {
            global $post, $wp_query;
            $sp = $post;
            $sq = $wp_query->is_preview;
            $wp_query->is_preview = $in['is_preview'];
            $post = null === $in['post_id'] ? null : (object) ['ID' => $in['post_id']];
            try {
                ob_start();
                wp_post_preview_js();
                return wprs_url_transport(ob_get_clean());
            } finally {
                $post = $sp;
                $wp_query->is_preview = $sq;
            }
        })(),
        'wp_generate_uuid4' => (static function () {
            $u = wp_generate_uuid4();
            return ['len' => strlen($u), 'is_v4' => wp_is_uuid($u, 4)];
        })(),
        '_wp_check_existing_file_names' => _wp_check_existing_file_names(
            hex2bin($in['filename']),
            array_map('hex2bin', $in['files'])
        ),
        '_wp_check_alternate_file_names' => (static function () use ($in) {
            $tmp = sys_get_temp_dir() . '/wprs_php_alt_' . getmypid() . '_' . mt_rand();
            mkdir($tmp, 0777, true);
            try {
                foreach ($in['disk'] as $f) {
                    file_put_contents($tmp . '/' . hex2bin($f), 'x');
                }
                return _wp_check_alternate_file_names(
                    array_map('hex2bin', $in['filenames']),
                    $tmp . '/',
                    array_map('hex2bin', $in['files'])
                );
            } finally {
                foreach (glob($tmp . '/*') ?: [] as $f) { @unlink($f); }
                @rmdir($tmp);
            }
        })(),
        'wp_mkdir_p' => (static function () use ($in) {
            $tmp = sys_get_temp_dir() . '/wprs_php_mkdir_' . getmypid() . '_' . mt_rand();
            mkdir($tmp, 0777, true);
            try {
                if (null !== $in['pre_file']) {
                    file_put_contents($tmp . '/' . $in['pre_file'], 'x');
                }
                $target = $tmp . '/' . hex2bin($in['rel']);
                $res = wp_mkdir_p($target);
                return ['result' => $res, 'is_dir' => is_dir($target)];
            } finally {
                $it = new RecursiveIteratorIterator(new RecursiveDirectoryIterator($tmp, FilesystemIterator::SKIP_DOTS), RecursiveIteratorIterator::CHILD_FIRST);
                foreach ($it as $fi) { $fi->isDir() ? @rmdir($fi->getPathname()) : @unlink($fi->getPathname()); }
                @rmdir($tmp);
            }
        })(),
        'wp_is_writable', 'win_is_writable' => (static function () use ($function, $in) {
            $tmp = sys_get_temp_dir() . '/wprs_php_wr_' . getmypid() . '_' . mt_rand();
            mkdir($tmp, 0777, true);
            try {
                $target = match ($in['kind']) {
                    'dir' => $tmp,
                    'dir_slash' => $tmp . '/',
                    'file' => (static function () use ($tmp) { $p = $tmp . '/f.txt'; file_put_contents($p, 'hi'); return $p; })(),
                    'missing' => $tmp . '/does_not_exist.txt',
                    'missing_nested' => $tmp . '/no_such_dir/f.txt',
                    default => $tmp,
                };
                return 'wp_is_writable' === $function ? wp_is_writable($target) : win_is_writable($target);
            } finally {
                foreach (glob($tmp . '/*') ?: [] as $f) { @unlink($f); }
                @rmdir($tmp);
            }
        })(),
        'wp_filesize' => (static function () use ($in) {
            $tmp = sys_get_temp_dir() . '/wprs_php_fs_' . getmypid() . '_' . mt_rand();
            mkdir($tmp, 0777, true);
            $calls = [];
            $cb_pre = null;
            $cb_post = null;
            if (null !== $in['pre']) {
                $pre = wprs_value_in($in['pre']);
                $cb_pre = static function () use (&$calls, $pre) { $calls[] = 'pre'; return $pre; };
                add_filter('pre_wp_filesize', $cb_pre, 10, 2);
            }
            if (null !== $in['post']) {
                $post = wprs_value_in($in['post']);
                $cb_post = static function ($sz) use (&$calls, $post) { $calls[] = ['post', wprs_url_transport($sz)]; return $post; };
                add_filter('wp_filesize', $cb_post, 10, 2);
            }
            try {
                $path = $tmp . '/missing.bin';
                if (null !== $in['content']) {
                    $path = $tmp . '/sample.bin';
                    file_put_contents($path, hex2bin($in['content']));
                }
                return ['result' => wp_filesize($path), 'calls' => $calls];
            } finally {
                if (null !== $cb_pre) { remove_filter('pre_wp_filesize', $cb_pre, 10); }
                if (null !== $cb_post) { remove_filter('wp_filesize', $cb_post, 10); }
                foreach (glob($tmp . '/*') ?: [] as $f) { @unlink($f); }
                @rmdir($tmp);
            }
        })(),
        'wp_delete_file' => (static function () use ($in) {
            $tmp = sys_get_temp_dir() . '/wprs_php_df_' . getmypid() . '_' . mt_rand();
            mkdir($tmp, 0777, true);
            $p = $tmp . '/target.txt';
            if ($in['exists']) { file_put_contents($p, 'bye'); }
            $calls = [];
            $cb = static function ($f) use (&$calls, $in) {
                $calls[] = 'wp_delete_file';
                return $in['block'] ? '' : $f;
            };
            add_filter('wp_delete_file', $cb, 10, 1);
            try {
                $res = wp_delete_file($p);
                return ['result' => $res, 'still_exists' => file_exists($p), 'calls' => $calls];
            } finally {
                remove_filter('wp_delete_file', $cb, 10);
                foreach (glob($tmp . '/*') ?: [] as $f) { @unlink($f); }
                @rmdir($tmp);
            }
        })(),
        'wp_delete_file_from_directory' => (static function () use ($in) {
            $tmp = sys_get_temp_dir() . '/wprs_php_dfd_' . getmypid() . '_' . mt_rand();
            $sub = $tmp . '/allowed';
            $other = $tmp . '/outside';
            mkdir($sub, 0777, true);
            mkdir($other, 0777, true);
            try {
                $target = match ($in['where']) {
                    'inside' => (static function () use ($sub) { $p = $sub . '/a.txt'; file_put_contents($p, 'x'); return $p; })(),
                    'outside' => (static function () use ($other) { $p = $other . '/b.txt'; file_put_contents($p, 'x'); return $p; })(),
                    'traversal' => (static function () use ($sub, $other) { file_put_contents($other . '/c.txt', 'x'); return $sub . '/../outside/c.txt'; })(),
                    default => $sub . '/missing.txt',
                };
                return wp_delete_file_from_directory($target, $sub);
            } finally {
                $it = new RecursiveIteratorIterator(new RecursiveDirectoryIterator($tmp, FilesystemIterator::SKIP_DOTS), RecursiveIteratorIterator::CHILD_FIRST);
                foreach ($it as $fi) { $fi->isDir() ? @rmdir($fi->getPathname()) : @unlink($fi->getPathname()); }
                @rmdir($tmp);
            }
        })(),
        'get_allowed_mime_types' => (static function () use ($in) {
            $calls = [];
            $cb_cap = static function ($allcaps, $caps) use ($in) {
                if (in_array('unfiltered_html', $caps, true)) {
                    $allcaps['unfiltered_html'] = $in['unfiltered'];
                }
                return $allcaps;
            };
            add_filter('user_has_cap', $cb_cap, 999, 2);
            $cb_mime = null;
            if (null !== $in['add_ext']) {
                $ext = $in['add_ext'];
                $cb_mime = static function ($m) use (&$calls, $ext) {
                    $calls[] = 'upload_mimes';
                    $m[$ext] = 'application/x-custom';
                    return $m;
                };
                add_filter('upload_mimes', $cb_mime, 10, 2);
            }
            try {
                return ['result' => wprs_url_transport(get_allowed_mime_types()), 'calls' => $calls];
            } finally {
                remove_filter('user_has_cap', $cb_cap, 999);
                if (null !== $cb_mime) { remove_filter('upload_mimes', $cb_mime, 10); }
            }
        })(),
        'get_file_data' => (static function () use ($in) {
            $tmp = sys_get_temp_dir() . '/wprs_php_gfd_' . getmypid() . '_' . mt_rand();
            mkdir($tmp, 0777, true);
            $p = $tmp . '/plugin.php';
            file_put_contents($p, hex2bin($in['content']));
            $context = hex2bin($in['context']);
            $cb = null;
            if ('' !== $context && null !== $in['extra']) {
                $extra = hex2bin($in['extra']);
                $cb = static fn () => [$extra];
                add_filter("extra_{$context}_headers", $cb, 10, 1);
            }
            try {
                return wprs_url_transport(get_file_data($p, wprs_value_in($in['headers']), $context));
            } finally {
                if (null !== $cb) { remove_filter("extra_{$context}_headers", $cb, 10); }
                @unlink($p);
                @rmdir($tmp);
            }
        })(),
        'wp_trigger_error' => (static function () use ($in) {
            $calls = [];
            $always = static function (...$a) use (&$calls) {
                $calls[] = array_map('wprs_url_transport', $a);
            };
            $gate = static function ($trigger, $fn, $msg, $lvl) use (&$calls, $in) {
                $calls[] = ['filter', wprs_url_transport($trigger), wprs_url_transport($fn), wprs_url_transport($msg), wprs_url_transport($lvl)];
                return $in['allow'];
            };
            $run = static function ($fn, $msg, $lvl) use (&$calls) {
                $calls[] = ['run', wprs_url_transport($fn), wprs_url_transport($msg), wprs_url_transport($lvl)];
            };
            remove_filter('wp_trigger_error_trigger_error', '__return_false');
            add_action('wp_trigger_error_always_run', $always, 10, 3);
            add_filter('wp_trigger_error_trigger_error', $gate, 10, 4);
            add_action('wp_trigger_error_run', $run, 10, 3);
            try {
                wp_trigger_error(hex2bin($in['function_name']), hex2bin($in['message']), (int) $in['level']);
                return ['triggered' => false, 'calls' => $calls];
            } finally {
                remove_action('wp_trigger_error_always_run', $always, 10);
                remove_filter('wp_trigger_error_trigger_error', $gate, 10);
                remove_action('wp_trigger_error_run', $run, 10);
                add_filter('wp_trigger_error_trigger_error', '__return_false');
            }
        })(),
        'wp_json_file_decode' => (static function () use ($in) {
            $tmp = sys_get_temp_dir() . '/wprs_php_jfd_' . getmypid() . '_' . mt_rand();
            mkdir($tmp, 0777, true);
            $path = $tmp . '/missing.json';
            if (null !== $in['content']) {
                $path = $tmp . '/data.json';
                file_put_contents($path, hex2bin($in['content']));
            }
            try {
                $res = wp_json_file_decode($path, ['associative' => $in['associative']]);
                return [
                    'is_object' => is_object($res),
                    'value' => wprs_url_transport(is_object($res) ? (array) $res : $res),
                ];
            } finally {
                @unlink($tmp . '/data.json');
                @rmdir($tmp);
            }
        })(),
        '_get_non_cached_ids' => (static function () use ($in) {
            $group = hex2bin($in['group']);
            $grp = 'wprs_test_' . $group . '_' . mt_rand();
            foreach ($in['cached'] as $cid) {
                wp_cache_set((int) $cid, 'val', $grp);
            }
            $ids = array_map('wprs_value_in', $in['ids']);
            $obs = wprs_observe_action('doing_it_wrong_run', 3, static fn () => _get_non_cached_ids($ids, $grp));
            return ['result' => array_values($obs['result']), 'calls' => $obs['calls']];
        })(),
        'wp_cache_set_last_changed' => (static function () use ($in) {
            $group = hex2bin($in['group']);
            $grp = 'wprs_lc_' . $group . '_' . mt_rand();
            if (null !== $in['prev']) {
                wp_cache_set('last_changed', hex2bin($in['prev']), $grp);
            }
            $calls = [];
            $cb = static function ($g, $t, $prev) use (&$calls, $group) {
                $calls[] = [wprs_url_transport($group), str_starts_with((string) $t, '0.'), wprs_url_transport($prev)];
            };
            add_action('wp_cache_set_last_changed', $cb, 10, 3);
            try {
                $res = wp_cache_set_last_changed($grp);
                return [
                    'ok_format' => str_starts_with((string) $res, '0.'),
                    'stored_matches' => wp_cache_get('last_changed', $grp) === $res,
                    'calls' => $calls,
                ];
            } finally {
                remove_action('wp_cache_set_last_changed', $cb, 10);
            }
        })(),
        'wp_cache_get_last_changed' => (static function () use ($in) {
            $group = hex2bin($in['group']);
            $grp = 'wprs_glc_' . $group . '_' . mt_rand();
            $had = null !== $in['existing'];
            if ($had) {
                wp_cache_set('last_changed', hex2bin($in['existing']), $grp);
            }
            $calls = [];
            $cb = static function ($g, $t, $prev) use (&$calls, $group) {
                $calls[] = [wprs_url_transport($group), wprs_url_transport($prev)];
            };
            add_action('wp_cache_set_last_changed', $cb, 10, 3);
            try {
                $res = wp_cache_get_last_changed($grp);
                return [
                    'result' => $had ? wprs_url_transport($res) : str_starts_with((string) $res, '0.'),
                    'calls' => $calls,
                ];
            } finally {
                remove_action('wp_cache_set_last_changed', $cb, 10);
            }
        })(),
        'wp_timezone' => (static function () use ($in) {
            $cb_tz = static fn () => wprs_value_in($in['site_tz']);
            $cb_off = static fn () => $in['site_offset'];
            add_filter('pre_option_timezone_string', $cb_tz, 999);
            add_filter('pre_option_gmt_offset', $cb_off, 999);
            try {
                $tz = wp_timezone();
                $dt = new DateTimeImmutable('@' . (int) $in['ts']);
                return ['name' => wprs_url_transport($tz->getName()), 'offset' => $tz->getOffset($dt)];
            } finally {
                remove_filter('pre_option_timezone_string', $cb_tz, 999);
                remove_filter('pre_option_gmt_offset', $cb_off, 999);
            }
        })(),
        'current_datetime' => (static function () use ($in) {
            $cb_tz = static fn () => wprs_value_in($in['site_tz']);
            $cb_off = static fn () => $in['site_offset'];
            add_filter('pre_option_timezone_string', $cb_tz, 999);
            add_filter('pre_option_gmt_offset', $cb_off, 999);
            try {
                $dt = current_datetime();
                return ['tz' => wprs_url_transport($dt->getTimezone()->getName()), 'offset' => $dt->getOffset()];
            } finally {
                remove_filter('pre_option_timezone_string', $cb_tz, 999);
                remove_filter('pre_option_gmt_offset', $cb_off, 999);
            }
        })(),
        'wp_get_referer' => (static function () use ($in) {
            $sr = $_REQUEST['_wp_http_referer'] ?? null; $has_sr = array_key_exists('_wp_http_referer', $_REQUEST);
            $sh = $_SERVER['HTTP_REFERER'] ?? null; $has_sh = array_key_exists('HTTP_REFERER', $_SERVER);
            $su = $_SERVER['REQUEST_URI'] ?? null;
            if (null === $in['request']) { unset($_REQUEST['_wp_http_referer']); } else { $_REQUEST['_wp_http_referer'] = wprs_value_in($in['request']); }
            if (null === $in['server']) { unset($_SERVER['HTTP_REFERER']); } else { $_SERVER['HTTP_REFERER'] = wprs_value_in($in['server']); }
            $_SERVER['REQUEST_URI'] = hex2bin($in['request_uri']);
            $home = hex2bin($in['home_url']);
            $cb_home = static fn () => $home;
            add_filter('pre_option_home', $cb_home, 999);
            try {
                return wprs_url_transport(wp_get_referer());
            } finally {
                remove_filter('pre_option_home', $cb_home, 999);
                if ($has_sr) { $_REQUEST['_wp_http_referer'] = $sr; } else { unset($_REQUEST['_wp_http_referer']); }
                if ($has_sh) { $_SERVER['HTTP_REFERER'] = $sh; } else { unset($_SERVER['HTTP_REFERER']); }
                if (null === $su) { unset($_SERVER['REQUEST_URI']); } else { $_SERVER['REQUEST_URI'] = $su; }
            }
        })(),
        'wp_get_original_referer' => (static function () use ($in) {
            $sr = $_REQUEST['_wp_original_http_referer'] ?? null; $has_sr = array_key_exists('_wp_original_http_referer', $_REQUEST);
            $su = $_SERVER['REQUEST_URI'] ?? null;
            if (null === $in['request']) { unset($_REQUEST['_wp_original_http_referer']); } else { $_REQUEST['_wp_original_http_referer'] = wprs_value_in($in['request']); }
            $_SERVER['REQUEST_URI'] = hex2bin($in['request_uri']);
            $home = hex2bin($in['home_url']);
            $cb_home = static fn () => $home;
            add_filter('pre_option_home', $cb_home, 999);
            try {
                return wprs_url_transport(wp_get_original_referer());
            } finally {
                remove_filter('pre_option_home', $cb_home, 999);
                if ($has_sr) { $_REQUEST['_wp_original_http_referer'] = $sr; } else { unset($_REQUEST['_wp_original_http_referer']); }
                if (null === $su) { unset($_SERVER['REQUEST_URI']); } else { $_SERVER['REQUEST_URI'] = $su; }
            }
        })(),
        'wp_original_referer_field' => (static function () use ($in) {
            $so = $_REQUEST['_wp_original_http_referer'] ?? null; $has_so = array_key_exists('_wp_original_http_referer', $_REQUEST);
            $sr = $_REQUEST['_wp_http_referer'] ?? null; $has_sr = array_key_exists('_wp_http_referer', $_REQUEST);
            $sh = $_SERVER['HTTP_REFERER'] ?? null; $has_sh = array_key_exists('HTTP_REFERER', $_SERVER);
            $su = $_SERVER['REQUEST_URI'] ?? null;
            if (null === $in['orig']) { unset($_REQUEST['_wp_original_http_referer']); } else { $_REQUEST['_wp_original_http_referer'] = wprs_value_in($in['orig']); }
            if (null === $in['request']) { unset($_REQUEST['_wp_http_referer']); } else { $_REQUEST['_wp_http_referer'] = wprs_value_in($in['request']); }
            if (null === $in['server']) { unset($_SERVER['HTTP_REFERER']); } else { $_SERVER['HTTP_REFERER'] = wprs_value_in($in['server']); }
            $_SERVER['REQUEST_URI'] = hex2bin($in['request_uri']);
            $home = hex2bin($in['home_url']);
            $cb_home = static fn () => $home;
            add_filter('pre_option_home', $cb_home, 999);
            try {
                ob_start();
                $ret = wp_original_referer_field($in['display'], hex2bin($in['jump_back_to']));
                $echo = ob_get_clean();
                return ['return' => wprs_url_transport($ret), 'echo' => wprs_url_transport($echo)];
            } finally {
                remove_filter('pre_option_home', $cb_home, 999);
                if ($has_so) { $_REQUEST['_wp_original_http_referer'] = $so; } else { unset($_REQUEST['_wp_original_http_referer']); }
                if ($has_sr) { $_REQUEST['_wp_http_referer'] = $sr; } else { unset($_REQUEST['_wp_http_referer']); }
                if ($has_sh) { $_SERVER['HTTP_REFERER'] = $sh; } else { unset($_SERVER['HTTP_REFERER']); }
                if (null === $su) { unset($_SERVER['REQUEST_URI']); } else { $_SERVER['REQUEST_URI'] = $su; }
            }
        })(),
        '_wp_die_process_input' => (static function () use ($in) {
            $msg = wprs_die_msg_in($in['message']);
            $res = _wp_die_process_input($msg, hex2bin($in['title']), wprs_value_in($in['args']));
            return [wprs_url_transport($res[0]), wprs_url_transport($res[1]), wprs_url_transport($res[2])];
        })(),
        '_json_wp_die_handler' => (static function () use ($in) {
            ob_start();
            _json_wp_die_handler(wprs_die_msg_in($in['message']), hex2bin($in['title']), wprs_value_in($in['args']));
            return wprs_url_transport(ob_get_clean());
        })(),
        '_jsonp_wp_die_handler' => (static function () use ($in) {
            $sg = $_GET['_jsonp'] ?? null; $has_sg = array_key_exists('_jsonp', $_GET);
            $_GET['_jsonp'] = hex2bin($in['jsonp']);
            try {
                ob_start();
                _jsonp_wp_die_handler(wprs_die_msg_in($in['message']), hex2bin($in['title']), wprs_value_in($in['args']));
                return wprs_url_transport(ob_get_clean());
            } finally {
                if ($has_sg) { $_GET['_jsonp'] = $sg; } else { unset($_GET['_jsonp']); }
            }
        })(),
        '_xml_wp_die_handler' => (static function () use ($in) {
            ob_start();
            _xml_wp_die_handler(wprs_die_msg_in($in['message']), hex2bin($in['title']), wprs_value_in($in['args']));
            return wprs_url_transport(ob_get_clean());
        })(),
        '_scalar_wp_die_handler' => (static function () use ($in) {
            ob_start();
            _scalar_wp_die_handler(wprs_die_msg_in($in['message']), hex2bin($in['title']), wprs_value_in($in['args']));
            return wprs_url_transport(ob_get_clean());
        })(),
        'wp_send_json' => (static function () use ($in) {
            $noop = static fn () => static fn () => null;
            add_filter('wp_doing_ajax', '__return_true', 999);
            add_filter('wp_die_ajax_handler', $noop, 999);
            try {
                ob_start();
                wp_send_json(wprs_value_in($in['response']), null, (int) $in['flags']);
                return wprs_url_transport(ob_get_clean());
            } finally {
                remove_filter('wp_doing_ajax', '__return_true', 999);
                remove_filter('wp_die_ajax_handler', $noop, 999);
            }
        })(),
        'wp_send_json_success' => (static function () use ($in) {
            $noop = static fn () => static fn () => null;
            add_filter('wp_doing_ajax', '__return_true', 999);
            add_filter('wp_die_ajax_handler', $noop, 999);
            try {
                ob_start();
                if ($in['has_value']) {
                    wp_send_json_success(wprs_value_in($in['value']), null, (int) $in['flags']);
                } else {
                    wp_send_json_success(null, null, (int) $in['flags']);
                }
                return wprs_url_transport(ob_get_clean());
            } finally {
                remove_filter('wp_doing_ajax', '__return_true', 999);
                remove_filter('wp_die_ajax_handler', $noop, 999);
            }
        })(),
        'wp_send_json_error' => (static function () use ($in) {
            $noop = static fn () => static fn () => null;
            add_filter('wp_doing_ajax', '__return_true', 999);
            add_filter('wp_die_ajax_handler', $noop, 999);
            try {
                ob_start();
                if ($in['has_value']) {
                    wp_send_json_error(wprs_die_msg_in($in['value']), null, (int) $in['flags']);
                } else {
                    wp_send_json_error(null, null, (int) $in['flags']);
                }
                return wprs_url_transport(ob_get_clean());
            } finally {
                remove_filter('wp_doing_ajax', '__return_true', 999);
                remove_filter('wp_die_ajax_handler', $noop, 999);
            }
        })(),
        'get_temp_dir' => (static function () {
            $d = get_temp_dir();
            return [
                'ends_with_slash' => str_ends_with($d, '/'),
                'is_dir' => is_dir($d),
                'is_writable' => wp_is_writable($d),
            ];
        })(),
        '_wp_upload_dir' => (static function () use ($in) {
            $up = str_replace('/virtual/abspath/', ABSPATH, hex2bin($in['upload_path']));
            $uup = hex2bin($in['upload_url_path']);
            $ym = $in['ym'] ? '1' : '0';
            $cb_su = static fn () => 'http://example.com';
            $cb_up = static fn () => $up;
            $cb_uup = static fn () => $uup;
            $cb_ym = static fn () => $ym;
            add_filter('pre_option_siteurl', $cb_su, 999);
            add_filter('pre_option_upload_path', $cb_up, 999);
            add_filter('pre_option_upload_url_path', $cb_uup, 999);
            add_filter('pre_option_uploads_use_yearmonth_folders', $cb_ym, 999);
            try {
                $t = null === $in['time'] ? '2024/05' : hex2bin($in['time']);
                $res = _wp_upload_dir($t);
                foreach (['path', 'url', 'basedir', 'baseurl'] as $k) {
                    $res[$k] = str_replace(
                        [WP_CONTENT_DIR, WP_CONTENT_URL, ABSPATH],
                        ['/virtual/wp-content', 'http://example.com/wp-content', '/virtual/abspath/'],
                        $res[$k]
                    );
                }
                return wprs_url_transport($res);
            } finally {
                remove_filter('pre_option_siteurl', $cb_su, 999);
                remove_filter('pre_option_upload_path', $cb_up, 999);
                remove_filter('pre_option_upload_url_path', $cb_uup, 999);
                remove_filter('pre_option_uploads_use_yearmonth_folders', $cb_ym, 999);
            }
        })(),
        'wp_upload_dir' => (static function () use ($in) {
            $ym = $in['ym'] ? '1' : '0';
            $cb_su = static fn () => 'http://example.com';
            $cb_up = static fn () => '';
            $cb_uup = static fn () => '';
            $cb_ym = static fn () => $ym;
            add_filter('pre_option_siteurl', $cb_su, 999);
            add_filter('pre_option_upload_path', $cb_up, 999);
            add_filter('pre_option_upload_url_path', $cb_uup, 999);
            add_filter('pre_option_uploads_use_yearmonth_folders', $cb_ym, 999);
            $calls = [];
            $cb_ud = null;
            if ($in['filter_tag']) {
                $cb_ud = static function ($u) use (&$calls) {
                    $calls[] = 'upload_dir';
                    $u['subdir'] = '/custom';
                    return $u;
                };
                add_filter('upload_dir', $cb_ud, 10, 1);
            }
            try {
                $t = null === $in['time'] ? '2024/05' : hex2bin($in['time']);
                $res = wp_upload_dir($t, false, true);
                foreach (['path', 'url', 'basedir', 'baseurl'] as $k) {
                    $res[$k] = str_replace(
                        [WP_CONTENT_DIR, WP_CONTENT_URL, ABSPATH],
                        ['/virtual/wp-content', 'http://example.com/wp-content', '/virtual/abspath/'],
                        $res[$k]
                    );
                }
                return ['result' => wprs_url_transport($res), 'calls' => $calls];
            } finally {
                if (null !== $cb_ud) { remove_filter('upload_dir', $cb_ud, 10); }
                remove_filter('pre_option_siteurl', $cb_su, 999);
                remove_filter('pre_option_upload_path', $cb_up, 999);
                remove_filter('pre_option_upload_url_path', $cb_uup, 999);
                remove_filter('pre_option_uploads_use_yearmonth_folders', $cb_ym, 999);
            }
        })(),
        'wp_get_upload_dir' => (static function () use ($in) {
            $ym = $in['ym'] ? '1' : '0';
            $cb_su = static fn () => 'http://example.com';
            $cb_up = static fn () => '';
            $cb_uup = static fn () => '';
            $cb_ym = static fn () => $ym;
            add_filter('pre_option_siteurl', $cb_su, 999);
            add_filter('pre_option_upload_path', $cb_up, 999);
            add_filter('pre_option_upload_url_path', $cb_uup, 999);
            add_filter('pre_option_uploads_use_yearmonth_folders', $cb_ym, 999);
            try {
                // Refresh cache first so wp_get_upload_dir() reflects our filtered options.
                wp_upload_dir(null, false, true);
                $res = wp_get_upload_dir();
                $now_ym = '/' . substr(current_time('mysql'), 0, 4) . '/' . substr(current_time('mysql'), 5, 2);
                foreach (['path', 'url', 'subdir', 'basedir', 'baseurl'] as $k) {
                    $res[$k] = str_replace(
                        [WP_CONTENT_DIR, WP_CONTENT_URL, ABSPATH, $now_ym],
                        ['/virtual/wp-content', 'http://example.com/wp-content', '/virtual/abspath/', '/2024/05'],
                        $res[$k]
                    );
                }
                return wprs_url_transport($res);
            } finally {
                remove_filter('pre_option_siteurl', $cb_su, 999);
                remove_filter('pre_option_upload_path', $cb_up, 999);
                remove_filter('pre_option_upload_url_path', $cb_uup, 999);
                remove_filter('pre_option_uploads_use_yearmonth_folders', $cb_ym, 999);
            }
        })(),
        'wp_unique_filename' => (static function () use ($in) {
            $tmp = sys_get_temp_dir() . '/wprs_php_ufn_' . getmypid() . '_' . mt_rand();
            mkdir($tmp, 0777, true);
            foreach ($in['existing'] as $e) {
                file_put_contents($tmp . '/' . hex2bin($e), 'x');
            }
            $calls = [];
            $cb_ud = static fn ($u) => array_merge($u, ['basedir' => $tmp, 'path' => $tmp]);
            add_filter('upload_dir', $cb_ud, 999, 1);
            $cb_pre = null;
            if ($in['use_pre_filter']) {
                $pre_list = array_map('hex2bin', $in['pre_files']);
                $cb_pre = static function () use (&$calls, $pre_list) {
                    $calls[] = 'pre_wp_unique_filename_file_list';
                    return $pre_list;
                };
                add_filter('pre_wp_unique_filename_file_list', $cb_pre, 10, 3);
            }
            $cb_post = null;
            if ($in['use_post_filter']) {
                $cb_post = static function ($fn, $ext, $dir, $cb, $alt, $num) use (&$calls) {
                    $calls[] = ['wp_unique_filename', wprs_url_transport($ext), wprs_url_transport($num)];
                    return $fn;
                };
                add_filter('wp_unique_filename', $cb_post, 10, 6);
            }
            try {
                $res = wp_unique_filename($tmp, hex2bin($in['filename']));
                return ['result' => wprs_url_transport($res), 'calls' => $calls];
            } finally {
                remove_filter('upload_dir', $cb_ud, 999);
                if (null !== $cb_pre) { remove_filter('pre_wp_unique_filename_file_list', $cb_pre, 10); }
                if (null !== $cb_post) { remove_filter('wp_unique_filename', $cb_post, 10); }
                foreach (glob($tmp . '/{*,.[!.]*}', GLOB_BRACE) ?: [] as $f) { @unlink($f); }
                @rmdir($tmp);
            }
        })(),
        'wp_upload_bits' => (static function () use ($in) {
            $tmp = sys_get_temp_dir() . '/wprs_php_ub_' . getmypid() . '_' . mt_rand();
            mkdir($tmp, 0777, true);
            $calls = [];
            $cb_ud = static fn () => [
                'path' => $tmp, 'url' => 'http://example.com/uploads', 'subdir' => '',
                'basedir' => $tmp, 'baseurl' => 'http://example.com/uploads', 'error' => false,
            ];
            add_filter('upload_dir', $cb_ud, 999, 1);
            $cb_cap = static function ($allcaps, $caps) use ($in) {
                if (in_array('unfiltered_upload', $caps, true)) {
                    $allcaps['unfiltered_upload'] = $in['unfiltered'];
                }
                return $allcaps;
            };
            add_filter('user_has_cap', $cb_cap, 999, 2);
            $cb_ub = null;
            if (null !== $in['filter_error']) {
                $err = hex2bin($in['filter_error']);
                $cb_ub = static function () use (&$calls, $err) {
                    $calls[] = 'wp_upload_bits';
                    return $err;
                };
                add_filter('wp_upload_bits', $cb_ub, 10, 1);
            }
            $cb_hu = static function ($u, $ctx) use (&$calls) {
                $calls[] = ['wp_handle_upload', wprs_url_transport($ctx)];
                return $u;
            };
            add_filter('wp_handle_upload', $cb_hu, 10, 2);
            try {
                $bits = hex2bin($in['bits']);
                $res = wp_upload_bits(hex2bin($in['name']), null, $bits);
                $written_ok = isset($res['file']) && is_file($res['file']) && file_get_contents($res['file']) === $bits;
                foreach (['file', 'path', 'basedir'] as $k) {
                    if (isset($res[$k]) && is_string($res[$k])) {
                        $res[$k] = str_replace($tmp, '/virtual/tmp', $res[$k]);
                    }
                }
                return ['result' => wprs_url_transport($res), 'written_ok' => $written_ok, 'calls' => $calls];
            } finally {
                remove_filter('upload_dir', $cb_ud, 999);
                remove_filter('user_has_cap', $cb_cap, 999);
                if (null !== $cb_ub) { remove_filter('wp_upload_bits', $cb_ub, 10); }
                remove_filter('wp_handle_upload', $cb_hu, 10);
                foreach (glob($tmp . '/*') ?: [] as $f) { @unlink($f); }
                @rmdir($tmp);
            }
        })(),
        'recurse_dirsize' => (static function () use ($in) {
            $tmp = sys_get_temp_dir() . '/wprs_php_ds_' . getmypid() . '_' . mt_rand();
            $sub = $tmp . '/sub';
            mkdir($sub, 0777, true);
            file_put_contents($tmp . '/a.txt', '12345');
            file_put_contents($sub . '/b.txt', '1234567890');
            $target = match ($in['target']) {
                'missing' => $tmp . '/nope',
                'sub' => $sub,
                default => $tmp,
            };
            $exclude = match ($in['exclude']) {
                'sub' => $sub,
                'sub_arr' => [$sub],
                'root' => $tmp,
                default => null,
            };
            $calls = [];
            $cb = null;
            if (null !== $in['pre_override']) {
                $ov = (int) $in['pre_override'];
                $cb = static function () use (&$calls, $ov) {
                    $calls[] = 'pre_recurse_dirsize';
                    return $ov;
                };
                add_filter('pre_recurse_dirsize', $cb, 10, 5);
            }
            $cache = [];
            if (null !== $in['cached']) {
                $cache[$target] = (int) $in['cached'];
            }
            try {
                $res = recurse_dirsize($target, $exclude, 30, $cache);
                return ['result' => wprs_url_transport($res), 'calls' => $calls];
            } finally {
                if (null !== $cb) { remove_filter('pre_recurse_dirsize', $cb, 10); }
                @unlink($sub . '/b.txt');
                @rmdir($sub);
                @unlink($tmp . '/a.txt');
                @rmdir($tmp);
            }
        })(),
        'wp_guess_url' => (static function () use ($in) {
            $sf = $_SERVER['SCRIPT_FILENAME'] ?? null;
            $ru = $_SERVER['REQUEST_URI'] ?? null;
            $ps = $_SERVER['PHP_SELF'] ?? null;
            $hh = $_SERVER['HTTP_HOST'] ?? null;
            $hs = $_SERVER['HTTPS'] ?? null;
            $abs = str_replace('\\', '/', ABSPATH);
            $parent = dirname(rtrim($abs, '/')) . '/';
            $_SERVER['SCRIPT_FILENAME'] = str_replace(
                ['/virtual/abspath/', '/virtual/'],
                [$abs, $parent],
                hex2bin($in['script_filename'])
            );
            $_SERVER['REQUEST_URI'] = hex2bin($in['request_uri']);
            $_SERVER['PHP_SELF'] = hex2bin($in['php_self']);
            $_SERVER['HTTP_HOST'] = hex2bin($in['http_host']);
            if ($in['is_ssl']) { $_SERVER['HTTPS'] = 'on'; } else { unset($_SERVER['HTTPS']); }
            try {
                $res = wp_guess_url();
                if (defined('WP_SITEURL') && '' !== WP_SITEURL) {
                    $res = str_replace(rtrim(WP_SITEURL, '/'), 'http://example.com', $res);
                } else {
                    $res = str_replace(basename(rtrim($abs, '/')), 'abspath', $res);
                }
                return wprs_url_transport($res);
            } finally {
                if (null === $sf) { unset($_SERVER['SCRIPT_FILENAME']); } else { $_SERVER['SCRIPT_FILENAME'] = $sf; }
                if (null === $ru) { unset($_SERVER['REQUEST_URI']); } else { $_SERVER['REQUEST_URI'] = $ru; }
                if (null === $ps) { unset($_SERVER['PHP_SELF']); } else { $_SERVER['PHP_SELF'] = $ps; }
                if (null === $hh) { unset($_SERVER['HTTP_HOST']); } else { $_SERVER['HTTP_HOST'] = $hh; }
                if (null === $hs) { unset($_SERVER['HTTPS']); } else { $_SERVER['HTTPS'] = $hs; }
            }
        })(),
        'is_main_site' => is_main_site($in['site_id'], $in['network_id']),
        'get_main_site_id' => get_main_site_id($in['network_id']),
        'is_main_network' => is_main_network($in['network_id']),
        'get_main_network_id' => get_main_network_id(),
        'is_site_meta_supported' => is_site_meta_supported(),
        'wp_auth_check' => (static function () use ($in) {
            $saved_u = wp_get_current_user()->ID;
            $saved_g = $GLOBALS['login_grace_period'] ?? null;
            wp_set_current_user($in['logged_in'] ? 1 : 0);
            $GLOBALS['login_grace_period'] = $in['grace'] ? 1 : 0;
            try {
                return wprs_url_transport(wp_auth_check(wprs_value_in($in['response'])));
            } finally {
                wp_set_current_user($saved_u);
                if (null === $saved_g) { unset($GLOBALS['login_grace_period']); } else { $GLOBALS['login_grace_period'] = $saved_g; }
            }
        })(),
        'get_num_queries' => (static function () use ($in) {
            global $wpdb;
            $saved = $wpdb->num_queries;
            $wpdb->num_queries = (int) $in['n'];
            try {
                return get_num_queries();
            } finally {
                $wpdb->num_queries = $saved;
            }
        })(),
        'wp_protect_special_option' => (static function () use ($in) {
            $opt = hex2bin($in['option']);
            $died = false;
            $msg = '';
            $handler_filter = static function () use (&$died, &$msg) {
                return static function ($message) use (&$died, &$msg) {
                    $died = true;
                    $msg = (string) $message;
                    throw new RuntimeException('__wprs_wp_die__');
                };
            };
            add_filter('wp_die_handler', $handler_filter, 100);
            try {
                wp_protect_special_option($opt);
            } catch (RuntimeException $e) {
                if ('__wprs_wp_die__' !== $e->getMessage()) {
                    throw $e;
                }
            } finally {
                remove_filter('wp_die_handler', $handler_filter, 100);
            }
            return ['died' => $died, 'message' => bin2hex($msg)];
        })(),
        'form_option' => (static function () use ($in) {
            global $wpdb;
            $saved = [$wpdb->options, $GLOBALS['wp_object_cache'], $GLOBALS['wp_filter'], wp_installing()];
            $wpdb->query('CREATE TEMPORARY TABLE IF NOT EXISTS wprs_optapi_oracle LIKE ' . $wpdb->options);
            $wpdb->query('TRUNCATE TABLE wprs_optapi_oracle');
            try {
                $wpdb->options = 'wprs_optapi_oracle';
                $GLOBALS['wp_object_cache'] = new WP_Object_Cache();
                $GLOBALS['wp_filter'] = [];
                wp_installing(false);
                $opt = hex2bin($in['option']);
                if ($in['has_row']) {
                    $wpdb->insert($wpdb->options, [
                        'option_name' => $opt,
                        'option_value' => hex2bin($in['value']),
                        'autoload' => 'off',
                    ]);
                }
                ob_start();
                form_option($opt);
                $out = ob_get_clean();
                return bin2hex($out);
            } finally {
                [$wpdb->options, $GLOBALS['wp_object_cache'], $GLOBALS['wp_filter'], $inst] = $saved;
                wp_installing($inst);
            }
        })(),
        'register_setting' => (static function () use ($in) {
            $saved = [$GLOBALS['new_allowed_options'] ?? null, $GLOBALS['wp_registered_settings'] ?? null, $GLOBALS['wp_filter']];
            $GLOBALS['new_allowed_options'] = [];
            $GLOBALS['wp_registered_settings'] = [];
            $GLOBALS['wp_filter'] = [];
            add_filter('doing_it_wrong_trigger_error', '__return_false');
            add_filter('deprecated_argument_trigger_error', '__return_false');
            $hooks = [];
            foreach (['register_setting_args', 'register_setting', 'deprecated_argument_run', 'doing_it_wrong_run'] as $h) {
                add_filter($h, static function ($first = null, ...$rest) use ($h, &$hooks) {
                    $hooks[] = ['hook' => $h, 'args' => array_map('wprs_url_transport', array_merge([$first], $rest))];
                    return $first;
                }, 9, 10);
            }
            if ($in['filter_args']) {
                add_filter('register_setting_args', static function ($a) {
                    if (is_array($a)) {
                        $a['description'] = 'filtered_desc';
                    }
                    return $a;
                }, 10, 1);
            }
            try {
                $group = hex2bin($in['group']);
                $name = hex2bin($in['name']);
                $args = wprs_value_in($in['args']);
                register_setting($group, $name, $args);
                return [
                    'registered' => wprs_url_transport($GLOBALS['wp_registered_settings']),
                    'allowed' => wprs_url_transport($GLOBALS['new_allowed_options']),
                    'has_sanitize' => false !== has_filter("sanitize_option_{$name}"),
                    'has_default' => false !== has_filter("default_option_{$name}", 'filter_default_option'),
                    'hooks' => $hooks,
                ];
            } finally {
                [$GLOBALS['new_allowed_options'], $GLOBALS['wp_registered_settings'], $GLOBALS['wp_filter']] = $saved;
            }
        })(),
        'unregister_setting' => (static function () use ($in) {
            $saved = [$GLOBALS['new_allowed_options'] ?? null, $GLOBALS['wp_registered_settings'] ?? null, $GLOBALS['wp_filter']];
            $GLOBALS['new_allowed_options'] = [];
            $GLOBALS['wp_registered_settings'] = [];
            $GLOBALS['wp_filter'] = [];
            add_filter('doing_it_wrong_trigger_error', '__return_false');
            add_filter('deprecated_argument_trigger_error', '__return_false');
            try {
                if ($in['setup']) {
                    $sargs = ['type' => 'string'];
                    if ($in['with_sanitize']) {
                        $sargs['sanitize_callback'] = 'trim';
                    }
                    if ($in['with_default']) {
                        $sargs['default'] = 'def';
                    }
                    register_setting(hex2bin($in['setup_group']), hex2bin($in['setup_name']), $sargs);
                }
                $hooks = [];
                foreach (['unregister_setting', 'deprecated_argument_run'] as $h) {
                    add_filter($h, static function ($first = null, ...$rest) use ($h, &$hooks) {
                        $hooks[] = ['hook' => $h, 'args' => array_map('wprs_url_transport', array_merge([$first], $rest))];
                        return $first;
                    }, 9, 10);
                }
                $u_name = hex2bin($in['unreg_name']);
                unregister_setting(hex2bin($in['unreg_group']), $u_name, hex2bin($in['deprecated']));
                return [
                    'registered' => wprs_url_transport($GLOBALS['wp_registered_settings']),
                    'allowed' => wprs_url_transport($GLOBALS['new_allowed_options']),
                    'has_sanitize' => false !== has_filter("sanitize_option_{$u_name}"),
                    'has_default' => false !== has_filter("default_option_{$u_name}", 'filter_default_option'),
                    'hooks' => $hooks,
                ];
            } finally {
                [$GLOBALS['new_allowed_options'], $GLOBALS['wp_registered_settings'], $GLOBALS['wp_filter']] = $saved;
            }
        })(),
        'get_registered_settings' => (static function () use ($in) {
            $saved = [$GLOBALS['new_allowed_options'] ?? null, $GLOBALS['wp_registered_settings'] ?? null, $GLOBALS['wp_filter']];
            $GLOBALS['new_allowed_options'] = [];
            $GLOBALS['wp_registered_settings'] = [];
            $GLOBALS['wp_filter'] = [];
            try {
                foreach ($in['items'] as $it) {
                    register_setting(hex2bin($it['group']), hex2bin($it['name']), ['type' => hex2bin($it['type'])]);
                }
                return wprs_url_transport(get_registered_settings());
            } finally {
                [$GLOBALS['new_allowed_options'], $GLOBALS['wp_registered_settings'], $GLOBALS['wp_filter']] = $saved;
            }
        })(),
        'filter_default_option' => (static function () use ($in) {
            $saved = [$GLOBALS['new_allowed_options'] ?? null, $GLOBALS['wp_registered_settings'] ?? null, $GLOBALS['wp_filter']];
            $GLOBALS['new_allowed_options'] = [];
            $GLOBALS['wp_registered_settings'] = [];
            $GLOBALS['wp_filter'] = [];
            try {
                if ($in['register']) {
                    register_setting('general', hex2bin($in['reg_name']), ['default' => wprs_value_in($in['reg_default'])]);
                }
                $res = filter_default_option(
                    wprs_value_in($in['default_value']),
                    hex2bin($in['option']),
                    (bool) $in['passed_default']
                );
                return wprs_url_transport($res);
            } finally {
                [$GLOBALS['new_allowed_options'], $GLOBALS['wp_registered_settings'], $GLOBALS['wp_filter']] = $saved;
            }
        })(),
        'register_initial_settings' => (static function () {
            $saved = [$GLOBALS['new_allowed_options'] ?? null, $GLOBALS['wp_registered_settings'] ?? null, $GLOBALS['wp_filter']];
            $GLOBALS['new_allowed_options'] = [];
            $GLOBALS['wp_registered_settings'] = [];
            $GLOBALS['wp_filter'] = [];
            try {
                register_initial_settings();
                return [
                    'registered' => wprs_url_transport($GLOBALS['wp_registered_settings']),
                    'allowed' => wprs_url_transport($GLOBALS['new_allowed_options']),
                ];
            } finally {
                [$GLOBALS['new_allowed_options'], $GLOBALS['wp_registered_settings'], $GLOBALS['wp_filter']] = $saved;
            }
        })(),
        'wp_prime_option_caches_by_group' => (static function () use ($in) {
            global $wpdb;
            $saved = [$wpdb->options, $GLOBALS['wp_object_cache'], $GLOBALS['wp_filter'], wp_installing(), $GLOBALS['new_allowed_options'] ?? null];
            $wpdb->query('CREATE TEMPORARY TABLE IF NOT EXISTS wprs_optapi_oracle LIKE ' . $wpdb->options);
            $wpdb->query('TRUNCATE TABLE wprs_optapi_oracle');
            try {
                $wpdb->options = 'wprs_optapi_oracle';
                $GLOBALS['wp_object_cache'] = new WP_Object_Cache();
                $GLOBALS['wp_filter'] = [];
                wp_installing((bool) $in['installing']);
                foreach ($in['rows'] as $row) {
                    $wpdb->insert($wpdb->options, [
                        'option_name' => $row['name'],
                        'option_value' => (string) maybe_serialize($row['value']),
                        'autoload' => $row['autoload'],
                    ]);
                }
                $GLOBALS['new_allowed_options'] = $in['groups'];
                wp_prime_option_caches_by_group(hex2bin($in['target_group']));
                $cached = [];
                foreach (['opt_a', 'opt_b', 'opt_c', 'opt_missing'] as $k) {
                    $found = false;
                    $val = wp_cache_get($k, 'options', false, $found);
                    $cached[$k] = ['found' => $found, 'value' => wprs_url_transport($val)];
                }
                $not = wp_cache_get('notoptions', 'options');
                return ['cached' => $cached, 'notoptions' => wprs_url_transport($not)];
            } finally {
                [$wpdb->options, $GLOBALS['wp_object_cache'], $GLOBALS['wp_filter'], $inst, $GLOBALS['new_allowed_options']] = $saved;
                wp_installing($inst);
            }
        })(),
        'get_network_option', 'add_network_option', 'update_network_option', 'delete_network_option' => (static function () use ($function, $in) {
            global $wpdb;
            $saved = [$wpdb->options, $GLOBALS['wp_object_cache'], $GLOBALS['wp_filter'], wp_installing()];
            $wpdb->query('CREATE TEMPORARY TABLE IF NOT EXISTS wprs_optapi_oracle LIKE ' . $wpdb->options);
            $wpdb->query('TRUNCATE TABLE wprs_optapi_oracle');
            try {
                $wpdb->options = 'wprs_optapi_oracle';
                $GLOBALS['wp_object_cache'] = new WP_Object_Cache();
                $GLOBALS['wp_filter'] = [];
                wp_installing(false);
                foreach ($in['rows'] as $row) {
                    $wpdb->insert($wpdb->options, [
                        'option_name' => $row['name'],
                        'option_value' => (string) maybe_serialize($row['value']),
                        'autoload' => $row['autoload'],
                    ]);
                }
                $calls = [];
                add_filter('all', static function ($hook, ...$arguments) use (&$calls) {
                    if (str_contains($hook, 'site_option')) {
                        $calls[] = ['hook' => $hook, 'args' => array_map('wprs_url_transport', $arguments)];
                    }
                }, 10, PHP_INT_MAX);
                $net_id = wprs_value_in($in['network_id']);
                $opt = hex2bin($in['option']);
                $res = match ($function) {
                    'get_network_option' => get_network_option($net_id, $opt, wprs_value_in($in['default'])),
                    'add_network_option' => add_network_option($net_id, $opt, wprs_value_in($in['value'])),
                    'update_network_option' => update_network_option($net_id, $opt, wprs_value_in($in['value'])),
                    'delete_network_option' => delete_network_option($net_id, $opt),
                };
                return [
                    'result' => wprs_url_transport($res),
                    'stored' => wprs_url_transport(get_option($opt)),
                    'calls' => $calls,
                ];
            } finally {
                [$wpdb->options, $GLOBALS['wp_object_cache'], $GLOBALS['wp_filter'], $inst] = $saved;
                wp_installing($inst);
            }
        })(),
        'wp_prime_network_option_caches' => (static function () use ($in) {
            global $wpdb;
            $saved = [$wpdb->options, $GLOBALS['wp_object_cache'], $GLOBALS['wp_filter'], wp_installing()];
            $wpdb->query('CREATE TEMPORARY TABLE IF NOT EXISTS wprs_optapi_oracle LIKE ' . $wpdb->options);
            $wpdb->query('TRUNCATE TABLE wprs_optapi_oracle');
            try {
                $wpdb->options = 'wprs_optapi_oracle';
                $GLOBALS['wp_object_cache'] = new WP_Object_Cache();
                $GLOBALS['wp_filter'] = [];
                wp_installing((bool) $in['installing']);
                foreach ($in['rows'] as $row) {
                    $wpdb->insert($wpdb->options, [
                        'option_name' => $row['name'],
                        'option_value' => (string) maybe_serialize($row['value']),
                        'autoload' => $row['autoload'],
                    ]);
                }
                wp_prime_network_option_caches(wprs_value_in($in['network_id']), $in['options']);
                $cached = [];
                foreach (['n1', 'n2', 'n3'] as $k) {
                    $found = false;
                    $val = wp_cache_get($k, 'options', false, $found);
                    $cached[$k] = ['found' => $found, 'value' => wprs_url_transport($val)];
                }
                $not = wp_cache_get('notoptions', 'options');
                return ['cached' => $cached, 'notoptions' => wprs_url_transport($not)];
            } finally {
                [$wpdb->options, $GLOBALS['wp_object_cache'], $GLOBALS['wp_filter'], $inst] = $saved;
                wp_installing($inst);
            }
        })(),
        'wp_load_core_site_options' => (static function () use ($in) {
            $saved = wp_installing();
            wp_installing((bool) $in['installing']);
            try {
                wp_load_core_site_options(wprs_value_in($in['network_id']));
                return null;
            } finally {
                wp_installing($saved);
            }
        })(),
        'get_all_user_settings' => (static function () use ($in) {
            $saved_u = wp_get_current_user()->ID;
            $saved_upd = $GLOBALS['_updated_user_settings'] ?? null;
            $saved_cookie = $_COOKIE;
            $saved_opt = get_user_option('user-settings', 1);
            wp_set_current_user((int) $in['user_id']);
            if (null === $in['cached']) {
                unset($GLOBALS['_updated_user_settings']);
            } else {
                $GLOBALS['_updated_user_settings'] = wprs_value_in($in['cached']);
            }
            unset($_COOKIE['wp-settings-1']);
            if (null !== $in['cookie']) {
                $_COOKIE['wp-settings-1'] = $in['cookie'];
            }
            if (null !== $in['option']) {
                update_user_option(1, 'user-settings', $in['option'], false);
            } else {
                delete_user_option(1, 'user-settings', false);
            }
            try {
                return wprs_url_transport(get_all_user_settings());
            } finally {
                wp_set_current_user($saved_u);
                if (null === $saved_upd) { unset($GLOBALS['_updated_user_settings']); } else { $GLOBALS['_updated_user_settings'] = $saved_upd; }
                $_COOKIE = $saved_cookie;
                if (false === $saved_opt) { delete_user_option(1, 'user-settings', false); } else { update_user_option(1, 'user-settings', $saved_opt, false); }
            }
        })(),
        'get_user_setting' => (static function () use ($in) {
            $saved_u = wp_get_current_user()->ID;
            $saved_upd = $GLOBALS['_updated_user_settings'] ?? null;
            $saved_cookie = $_COOKIE;
            $saved_opt = get_user_option('user-settings', 1);
            wp_set_current_user((int) $in['user_id']);
            unset($GLOBALS['_updated_user_settings'], $_COOKIE['wp-settings-1']);
            if (null !== $in['cookie']) {
                $_COOKIE['wp-settings-1'] = $in['cookie'];
            }
            if (null !== $in['option']) {
                update_user_option(1, 'user-settings', $in['option'], false);
            } else {
                delete_user_option(1, 'user-settings', false);
            }
            try {
                return wprs_url_transport(get_user_setting(hex2bin($in['name']), wprs_value_in($in['default'])));
            } finally {
                wp_set_current_user($saved_u);
                if (null === $saved_upd) { unset($GLOBALS['_updated_user_settings']); } else { $GLOBALS['_updated_user_settings'] = $saved_upd; }
                $_COOKIE = $saved_cookie;
                if (false === $saved_opt) { delete_user_option(1, 'user-settings', false); } else { update_user_option(1, 'user-settings', $saved_opt, false); }
            }
        })(),
        'wp_set_all_user_settings' => (static function () use ($in) {
            $saved_u = wp_get_current_user()->ID;
            $saved_upd = $GLOBALS['_updated_user_settings'] ?? null;
            $saved_opt = get_user_option('user-settings', 1);
            $saved_time = get_user_option('user-settings-time', 1);
            wp_set_current_user((int) $in['user_id']);
            unset($GLOBALS['_updated_user_settings']);
            update_user_option(1, 'user-settings', 'init=1', false);
            update_user_option(1, 'user-settings-time', 123, false);
            try {
                $ret = wp_set_all_user_settings(wprs_value_in($in['settings']));
                return [
                    'return' => wprs_url_transport($ret),
                    'option' => wprs_url_transport(get_user_option('user-settings', 1)),
                    'updated' => wprs_url_transport($GLOBALS['_updated_user_settings'] ?? null),
                    'time_updated' => (int) get_user_option('user-settings-time', 1) !== 123,
                ];
            } finally {
                wp_set_current_user($saved_u);
                if (null === $saved_upd) { unset($GLOBALS['_updated_user_settings']); } else { $GLOBALS['_updated_user_settings'] = $saved_upd; }
                if (false === $saved_opt) { delete_user_option(1, 'user-settings', false); } else { update_user_option(1, 'user-settings', $saved_opt, false); }
                if (false === $saved_time) { delete_user_option(1, 'user-settings-time', false); } else { update_user_option(1, 'user-settings-time', $saved_time, false); }
            }
        })(),
        'set_user_setting' => (static function () use ($in) {
            $saved_u = wp_get_current_user()->ID;
            $saved_upd = $GLOBALS['_updated_user_settings'] ?? null;
            $saved_cookie = $_COOKIE;
            $saved_opt = get_user_option('user-settings', 1);
            $saved_time = get_user_option('user-settings-time', 1);
            wp_set_current_user((int) $in['user_id']);
            unset($GLOBALS['_updated_user_settings'], $_COOKIE['wp-settings-1']);
            if (null !== $in['option']) {
                update_user_option(1, 'user-settings', $in['option'], false);
            } else {
                delete_user_option(1, 'user-settings', false);
            }
            try {
                $ret = set_user_setting(hex2bin($in['name']), hex2bin($in['value']));
                return [
                    'return' => wprs_url_transport($ret),
                    'option' => wprs_url_transport(get_user_option('user-settings', 1)),
                    'updated' => wprs_url_transport($GLOBALS['_updated_user_settings'] ?? null),
                ];
            } finally {
                wp_set_current_user($saved_u);
                if (null === $saved_upd) { unset($GLOBALS['_updated_user_settings']); } else { $GLOBALS['_updated_user_settings'] = $saved_upd; }
                $_COOKIE = $saved_cookie;
                if (false === $saved_opt) { delete_user_option(1, 'user-settings', false); } else { update_user_option(1, 'user-settings', $saved_opt, false); }
                if (false === $saved_time) { delete_user_option(1, 'user-settings-time', false); } else { update_user_option(1, 'user-settings-time', $saved_time, false); }
            }
        })(),
        'delete_user_setting' => (static function () use ($in) {
            $saved_u = wp_get_current_user()->ID;
            $saved_upd = $GLOBALS['_updated_user_settings'] ?? null;
            $saved_cookie = $_COOKIE;
            $saved_opt = get_user_option('user-settings', 1);
            $saved_time = get_user_option('user-settings-time', 1);
            wp_set_current_user((int) $in['user_id']);
            unset($GLOBALS['_updated_user_settings'], $_COOKIE['wp-settings-1']);
            if (null !== $in['option']) {
                update_user_option(1, 'user-settings', $in['option'], false);
            } else {
                delete_user_option(1, 'user-settings', false);
            }
            try {
                $ret = delete_user_setting(wprs_value_in($in['names']));
                return [
                    'return' => wprs_url_transport($ret),
                    'option' => wprs_url_transport(get_user_option('user-settings', 1)),
                    'updated' => wprs_url_transport($GLOBALS['_updated_user_settings'] ?? null),
                ];
            } finally {
                wp_set_current_user($saved_u);
                if (null === $saved_upd) { unset($GLOBALS['_updated_user_settings']); } else { $GLOBALS['_updated_user_settings'] = $saved_upd; }
                $_COOKIE = $saved_cookie;
                if (false === $saved_opt) { delete_user_option(1, 'user-settings', false); } else { update_user_option(1, 'user-settings', $saved_opt, false); }
                if (false === $saved_time) { delete_user_option(1, 'user-settings-time', false); } else { update_user_option(1, 'user-settings-time', $saved_time, false); }
            }
        })(),
        'delete_all_user_settings' => (static function () use ($in) {
            $saved_u = wp_get_current_user()->ID;
            $saved_opt = get_user_option('user-settings', 1);
            wp_set_current_user((int) $in['user_id']);
            update_user_option(1, 'user-settings', hex2bin($in['option']), false);
            try {
                delete_all_user_settings();
                return ['option' => wprs_url_transport(get_user_option('user-settings', 1))];
            } finally {
                wp_set_current_user($saved_u);
                if (false === $saved_opt) { delete_user_option(1, 'user-settings', false); } else { update_user_option(1, 'user-settings', $saved_opt, false); }
            }
        })(),
        'wp_user_settings' => (static function () use ($in) {
            $saved_u = wp_get_current_user()->ID;
            $saved_scr = $GLOBALS['current_screen'] ?? null;
            $saved_cookie = $_COOKIE;
            $saved_opt = get_user_option('user-settings', 1);
            $saved_time = get_user_option('user-settings-time', 1);
            wp_set_current_user((int) $in['user_id']);
            $GLOBALS['current_screen'] = $in['is_admin'] ? new class { public function in_admin() { return true; } } : null;
            $ajax_cb = '__return_true';
            if ($in['doing_ajax']) {
                add_filter('wp_doing_ajax', $ajax_cb);
            }
            unset($_COOKIE['wp-settings-1'], $_COOKIE['wp-settings-time-1']);
            if (null !== $in['cookie']) {
                $_COOKIE['wp-settings-1'] = $in['cookie'];
            }
            if (null !== $in['cookie_time']) {
                $_COOKIE['wp-settings-time-1'] = $in['cookie_time'];
            }
            update_user_option(1, 'user-settings', hex2bin($in['option']), false);
            update_user_option(1, 'user-settings-time', (int) $in['option_time'], false);
            try {
                wp_user_settings();
                return [
                    'option' => wprs_url_transport(get_user_option('user-settings', 1)),
                    'cookie' => wprs_url_transport($_COOKIE['wp-settings-1'] ?? null),
                    'time_updated' => (int) get_user_option('user-settings-time', 1) !== (int) $in['option_time'],
                ];
            } finally {
                if ($in['doing_ajax']) {
                    remove_filter('wp_doing_ajax', $ajax_cb);
                }
                wp_set_current_user($saved_u);
                if (null === $saved_scr) { unset($GLOBALS['current_screen']); } else { $GLOBALS['current_screen'] = $saved_scr; }
                $_COOKIE = $saved_cookie;
                if (false === $saved_opt) { delete_user_option(1, 'user-settings', false); } else { update_user_option(1, 'user-settings', $saved_opt, false); }
                if (false === $saved_time) { delete_user_option(1, 'user-settings-time', false); } else { update_user_option(1, 'user-settings-time', $saved_time, false); }
            }
        })(),
        '_get_meta_table' => wprs_url_transport(_get_meta_table(hex2bin($in['type']))),
        '_wp_register_meta_args_allowed_list' => wprs_url_transport(
            _wp_register_meta_args_allowed_list(wprs_value_in($in['args']), wprs_value_in($in['default_args']))
        ),
        'sanitize_meta' => (static function () use ($in) {
            $mk = hex2bin($in['meta_key']);
            $mv = wprs_value_in($in['meta_value']);
            $ot = hex2bin($in['object_type']);
            $st = hex2bin($in['object_subtype']);
            $gen_cb = static fn ($v) => (is_string($v) ? $v : '') . ':gen';
            $sub_cb = static fn ($v) => (is_string($v) ? $v : '') . ':sub';
            $gen_hook = "sanitize_{$ot}_meta_{$mk}";
            $sub_hook = "sanitize_{$ot}_meta_{$mk}_for_{$st}";
            if (!empty($in['add_general'])) { add_filter($gen_hook, $gen_cb, 10, 3); }
            if (!empty($in['add_subtype']) && '' !== $st) { add_filter($sub_hook, $sub_cb, 10, 4); }
            try {
                return wprs_url_transport(sanitize_meta($mk, $mv, $ot, $st));
            } finally {
                if (!empty($in['add_general'])) { remove_filter($gen_hook, $gen_cb, 10); }
                if (!empty($in['add_subtype']) && '' !== $st) { remove_filter($sub_hook, $sub_cb, 10); }
            }
        })(),
        'register_meta' => (static function () use ($in) {
            $saved_keys = $GLOBALS['wp_meta_keys'] ?? null;
            $saved_filters = array_map(static fn ($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            $GLOBALS['wp_meta_keys'] = [];
            $events = [];
            $ot = hex2bin($in['object_type']);
            $mk = hex2bin($in['meta_key']);
            $args = wprs_value_in($in['args']);
            $dep = wprs_value_in($in['deprecated']);
            $filter_cb = static function ($a) use (&$events) {
                $events[] = 'register_meta_args';
                if (!is_array($a)) { $a = []; }
                $a['description'] = 'filtered-desc';
                return $a;
            };
            if (!empty($in['filter_args'])) { add_filter('register_meta_args', $filter_cb, 10, 4); }
            try {
                $ok = register_meta($ot, $mk, $args, $dep);
                $st = hex2bin($in['check_subtype']);
                $keys = get_registered_meta_keys($ot, $st);
                $entry = $keys[$mk] ?? null;
                return [
                    'ok' => $ok,
                    'entry' => wprs_url_transport($entry),
                    'events' => $events,
                ];
            } finally {
                $GLOBALS['wp_meta_keys'] = $saved_keys;
                $GLOBALS['wp_filter'] = $saved_filters;
            }
        })(),
        'unregister_meta_key' => (static function () use ($in) {
            $saved_keys = $GLOBALS['wp_meta_keys'] ?? null;
            $saved_filters = array_map(static fn ($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            $GLOBALS['wp_meta_keys'] = [];
            $ot = hex2bin($in['object_type']);
            $mk = hex2bin($in['meta_key']);
            $st = hex2bin($in['object_subtype']);
            try {
                if (!empty($in['register_first'])) {
                    register_meta($ot, $mk, [
                        'object_subtype' => $st,
                        'sanitize_callback' => 'sanitize_text_field',
                    ]);
                }
                $ok = unregister_meta_key($ot, $mk, $st);
                return ['ok' => $ok, 'exists_after' => registered_meta_key_exists($ot, $mk, $st)];
            } finally {
                $GLOBALS['wp_meta_keys'] = $saved_keys;
                $GLOBALS['wp_filter'] = $saved_filters;
            }
        })(),
        'get_registered_meta_keys' => (static function () use ($in) {
            $saved_keys = $GLOBALS['wp_meta_keys'] ?? null;
            $saved_filters = array_map(static fn ($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            $GLOBALS['wp_meta_keys'] = [];
            try {
                foreach ($in['register'] as $r) {
                    register_meta(hex2bin($r['object_type']), hex2bin($r['meta_key']), wprs_value_in($r['args']));
                }
                return wprs_url_transport(get_registered_meta_keys(hex2bin($in['object_type']), hex2bin($in['object_subtype'])));
            } finally {
                $GLOBALS['wp_meta_keys'] = $saved_keys;
                $GLOBALS['wp_filter'] = $saved_filters;
            }
        })(),
        'registered_meta_key_exists' => (static function () use ($in) {
            $saved_keys = $GLOBALS['wp_meta_keys'] ?? null;
            $saved_filters = array_map(static fn ($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            $GLOBALS['wp_meta_keys'] = [];
            try {
                foreach ($in['register'] as $r) {
                    register_meta(hex2bin($r['object_type']), hex2bin($r['meta_key']), wprs_value_in($r['args']));
                }
                return registered_meta_key_exists(
                    hex2bin($in['object_type']),
                    hex2bin($in['meta_key']),
                    hex2bin($in['object_subtype'])
                );
            } finally {
                $GLOBALS['wp_meta_keys'] = $saved_keys;
                $GLOBALS['wp_filter'] = $saved_filters;
            }
        })(),
        'filter_default_metadata' => (static function () use ($in) {
            $saved_keys = $GLOBALS['wp_meta_keys'] ?? null;
            $saved_filters = array_map(static fn ($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            $saved_inst = wp_installing();
            $GLOBALS['wp_meta_keys'] = [];
            wp_installing(!empty($in['installing']));
            $sub_map = [];
            foreach ($in['subtypes'] as $s_entry) {
                $sub_map[hex2bin($s_entry['object_type']) . ':' . (int) $s_entry['object_id']] = hex2bin($s_entry['subtype']);
            }
            $st_cb = static fn ($sub, $oid) => $sub_map['post:' . (int) $oid] ?? '';
            add_filter('get_object_subtype_post', $st_cb, 10, 2);
            try {
                foreach ($in['register'] as $r) {
                    register_meta(hex2bin($r['object_type']), hex2bin($r['meta_key']), wprs_value_in($r['args']));
                }
                return wprs_url_transport(filter_default_metadata(
                    wprs_value_in($in['value']),
                    (int) $in['object_id'],
                    hex2bin($in['meta_key']),
                    (bool) $in['single'],
                    hex2bin($in['meta_type'])
                ));
            } finally {
                wp_installing($saved_inst);
                $GLOBALS['wp_meta_keys'] = $saved_keys;
                $GLOBALS['wp_filter'] = $saved_filters;
            }
        })(),
        'get_metadata_default' => (static function () use ($in) {
            $saved_filters = array_map(static fn ($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            $mt = hex2bin($in['meta_type']);
            $hook = "default_{$mt}_metadata";
            if (null !== $in['filter_value']) {
                $fv = wprs_value_in($in['filter_value']);
                add_filter($hook, static fn () => $fv, 10, 5);
            }
            try {
                return wprs_url_transport(get_metadata_default(
                    $mt,
                    (int) $in['object_id'],
                    hex2bin($in['meta_key']),
                    (bool) $in['single']
                ));
            } finally {
                $GLOBALS['wp_filter'] = $saved_filters;
            }
        })(),
        'get_metadata_raw' => (static function () use ($in) {
            global $wpdb;
            $saved_filters = array_map(static fn ($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            $st = hex2bin($in['seed_type']);
            $table = _get_meta_table($st);
            $col = sanitize_key($st . '_id');
            $wpdb->query("DELETE FROM $table WHERE $col IN (990001, 990002)");
            wp_cache_delete(990001, $st . '_meta');
            wp_cache_delete(990002, $st . '_meta');
            foreach ($in['seed'] as $r) {
                $wpdb->insert($table, [
                    $col => (int) $r['object_id'],
                    'meta_key' => hex2bin($r['key']),
                    'meta_value' => maybe_serialize(wprs_value_in($r['value'])),
                ]);
            }
            $mt = wprs_value_in($in['meta_type']);
            if (null !== $in['short_circuit'] && is_string($mt) && '' !== $mt) {
                $sc = wprs_value_in($in['short_circuit']);
                add_filter("get_{$mt}_metadata", static fn () => $sc, 10, 5);
            }
            try {
                return wprs_url_transport(get_metadata_raw(
                    $mt,
                    wprs_value_in($in['object_id']),
                    hex2bin($in['meta_key']),
                    (bool) $in['single']
                ));
            } finally {
                $wpdb->query("DELETE FROM $table WHERE $col IN (990001, 990002)");
                wp_cache_delete(990001, $st . '_meta');
                wp_cache_delete(990002, $st . '_meta');
                $GLOBALS['wp_filter'] = $saved_filters;
            }
        })(),
        'get_metadata' => (static function () use ($in) {
            global $wpdb;
            $saved_keys = $GLOBALS['wp_meta_keys'] ?? null;
            $saved_filters = array_map(static fn ($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            $GLOBALS['wp_meta_keys'] = [];
            $st = hex2bin($in['seed_type']);
            $table = _get_meta_table($st);
            $col = sanitize_key($st . '_id');
            $wpdb->query("DELETE FROM $table WHERE $col IN (990001, 990002)");
            wp_cache_delete(990001, $st . '_meta');
            wp_cache_delete(990002, $st . '_meta');
            foreach ($in['seed'] as $r) {
                $wpdb->insert($table, [
                    $col => (int) $r['object_id'],
                    'meta_key' => hex2bin($r['key']),
                    'meta_value' => maybe_serialize(wprs_value_in($r['value'])),
                ]);
            }
            try {
                foreach ($in['register'] as $r) {
                    register_meta(hex2bin($r['object_type']), hex2bin($r['meta_key']), wprs_value_in($r['args']));
                }
                return wprs_url_transport(get_metadata(
                    wprs_value_in($in['meta_type']),
                    wprs_value_in($in['object_id']),
                    hex2bin($in['meta_key']),
                    (bool) $in['single']
                ));
            } finally {
                $wpdb->query("DELETE FROM $table WHERE $col IN (990001, 990002)");
                wp_cache_delete(990001, $st . '_meta');
                wp_cache_delete(990002, $st . '_meta');
                $GLOBALS['wp_meta_keys'] = $saved_keys;
                $GLOBALS['wp_filter'] = $saved_filters;
            }
        })(),
        'get_registered_metadata' => (static function () use ($in) {
            global $wpdb;
            $saved_keys = $GLOBALS['wp_meta_keys'] ?? null;
            $saved_filters = array_map(static fn ($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            $GLOBALS['wp_meta_keys'] = [];
            $ot = hex2bin($in['object_type']);
            $oid = (int) $in['object_id'];
            $sub = hex2bin($in['subtype']);
            $table = _get_meta_table($ot);
            $col = sanitize_key($ot . '_id');
            $wpdb->query("DELETE FROM $table WHERE $col = $oid");
            wp_cache_delete($oid, $ot . '_meta');
            foreach ($in['seed'] as $r) {
                $wpdb->insert($table, [
                    $col => (int) $r['object_id'],
                    'meta_key' => hex2bin($r['key']),
                    'meta_value' => maybe_serialize(wprs_value_in($r['value'])),
                ]);
            }
            add_filter("get_object_subtype_{$ot}", static fn () => $sub, 10, 2);
            try {
                foreach ($in['register'] as $r) {
                    register_meta(hex2bin($r['object_type']), hex2bin($r['meta_key']), wprs_value_in($r['args']));
                }
                return wprs_url_transport(get_registered_metadata($ot, $oid, hex2bin($in['meta_key'])));
            } finally {
                $wpdb->query("DELETE FROM $table WHERE $col = $oid");
                wp_cache_delete($oid, $ot . '_meta');
                $GLOBALS['wp_meta_keys'] = $saved_keys;
                $GLOBALS['wp_filter'] = $saved_filters;
            }
        })(),
        'metadata_exists' => (static function () use ($in) {
            global $wpdb;
            $saved_filters = array_map(static fn ($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            $st = hex2bin($in['seed_type']);
            $table = _get_meta_table($st);
            $col = sanitize_key($st . '_id');
            $wpdb->query("DELETE FROM $table WHERE $col IN (990001, 990002)");
            wp_cache_delete(990001, $st . '_meta');
            wp_cache_delete(990002, $st . '_meta');
            foreach ($in['seed'] as $r) {
                $wpdb->insert($table, [
                    $col => (int) $r['object_id'],
                    'meta_key' => hex2bin($r['key']),
                    'meta_value' => maybe_serialize(wprs_value_in($r['value'])),
                ]);
            }
            $mt = wprs_value_in($in['meta_type']);
            if (null !== $in['short_circuit'] && is_string($mt) && '' !== $mt) {
                $sc = wprs_value_in($in['short_circuit']);
                add_filter("get_{$mt}_metadata", static fn () => $sc, 10, 5);
            }
            try {
                return metadata_exists($mt, wprs_value_in($in['object_id']), hex2bin($in['meta_key']));
            } finally {
                $wpdb->query("DELETE FROM $table WHERE $col IN (990001, 990002)");
                wp_cache_delete(990001, $st . '_meta');
                wp_cache_delete(990002, $st . '_meta');
                $GLOBALS['wp_filter'] = $saved_filters;
            }
        })(),
        'get_metadata_by_mid' => (static function () use ($in) {
            global $wpdb;
            $st = hex2bin($in['seed_type']);
            $table = _get_meta_table($st);
            $col = sanitize_key($st . '_id');
            $wpdb->query("DELETE FROM $table WHERE $col IN (990001, 990002)");
            $mids = [];
            foreach ($in['seed'] as $r) {
                $wpdb->insert($table, [
                    $col => (int) $r['object_id'],
                    'meta_key' => hex2bin($r['key']),
                    'meta_value' => maybe_serialize(wprs_value_in($r['value'])),
                ]);
                $mids[] = (int) $wpdb->insert_id;
            }
            $mt = wprs_value_in($in['meta_type']);
            $mid_arg = !empty($in['use_seeded_mid']) ? ($mids[0] ?? 999999) : wprs_value_in($in['meta_id']);
            try {
                $res = get_metadata_by_mid($mt, $mid_arg);
                if (is_object($res)) {
                    $id_col = ('user' === $mt) ? 'umeta_id' : 'meta_id';
                    $obj_col = sanitize_key($mt . '_id');
                    return [
                        'found' => true,
                        'id_matches' => ((int) $res->$id_col === ($mids[0] ?? 0)),
                        'object_id' => wprs_url_transport($res->$obj_col),
                        'meta_key' => wprs_url_transport($res->meta_key),
                        'meta_value' => wprs_url_transport($res->meta_value),
                    ];
                }
                return wprs_url_transport($res);
            } finally {
                $wpdb->query("DELETE FROM $table WHERE $col IN (990001, 990002)");
            }
        })(),
        'update_metadata_by_mid' => (static function () use ($in) {
            global $wpdb;
            $saved_filters = array_map(static fn ($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            $st = hex2bin($in['seed_type']);
            $table = _get_meta_table($st);
            $col = sanitize_key($st . '_id');
            $wpdb->query("DELETE FROM $table WHERE $col IN (990001, 990002)");
            wp_cache_delete(990001, $st . '_meta');
            $mids = [];
            foreach ($in['seed'] as $r) {
                $wpdb->insert($table, [
                    $col => (int) $r['object_id'],
                    'meta_key' => hex2bin($r['key']),
                    'meta_value' => maybe_serialize(wprs_value_in($r['value'])),
                ]);
                $mids[] = (int) $wpdb->insert_id;
            }
            $events = [];
            if (!empty($in['record_postmeta_hooks'])) {
                foreach (['update_postmeta', 'updated_postmeta'] as $hk) {
                    add_action($hk, static function ($mid, $oid, $k, $v) use (&$events, $hk) {
                        $events[] = ['hook' => $hk, 'key' => wprs_url_transport($k), 'val' => wprs_url_transport($v)];
                    }, 10, 4);
                }
            }
            $mt = wprs_value_in($in['meta_type']);
            $mid_arg = !empty($in['use_seeded_mid']) ? ($mids[0] ?? 999999) : wprs_value_in($in['meta_id']);
            try {
                $ok = update_metadata_by_mid($mt, $mid_arg, wprs_value_in($in['meta_value']), wprs_value_in($in['meta_key']));
                $after = null;
                if (!empty($mids)) {
                    $row = get_metadata_by_mid($st, $mids[0]);
                    if (is_object($row)) {
                        $after = [
                            'meta_key' => wprs_url_transport($row->meta_key),
                            'meta_value' => wprs_url_transport($row->meta_value),
                        ];
                    }
                }
                return ['ok' => $ok, 'after' => $after, 'events' => $events];
            } finally {
                $wpdb->query("DELETE FROM $table WHERE $col IN (990001, 990002)");
                wp_cache_delete(990001, $st . '_meta');
                $GLOBALS['wp_filter'] = $saved_filters;
            }
        })(),
        'delete_metadata_by_mid' => (static function () use ($in) {
            global $wpdb;
            $saved_filters = array_map(static fn ($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            $st = hex2bin($in['seed_type']);
            $table = _get_meta_table($st);
            $col = sanitize_key($st . '_id');
            $wpdb->query("DELETE FROM $table WHERE $col IN (990001, 990002)");
            wp_cache_delete(990001, $st . '_meta');
            $mids = [];
            foreach ($in['seed'] as $r) {
                $wpdb->insert($table, [
                    $col => (int) $r['object_id'],
                    'meta_key' => hex2bin($r['key']),
                    'meta_value' => maybe_serialize(wprs_value_in($r['value'])),
                ]);
                $mids[] = (int) $wpdb->insert_id;
            }
            $events = [];
            if (!empty($in['record_hooks'])) {
                foreach (['delete_postmeta', 'deleted_postmeta', 'delete_commentmeta', 'deleted_commentmeta'] as $hk) {
                    add_action($hk, static function () use (&$events, $hk) { $events[] = $hk; }, 10, 1);
                }
            }
            $mt = wprs_value_in($in['meta_type']);
            $mid_arg = !empty($in['use_seeded_mid']) ? ($mids[0] ?? 999999) : wprs_value_in($in['meta_id']);
            try {
                $ok = delete_metadata_by_mid($mt, $mid_arg);
                $remaining = (int) $wpdb->get_var("SELECT COUNT(*) FROM $table WHERE $col IN (990001, 990002)");
                return ['ok' => $ok, 'remaining' => $remaining, 'events' => $events];
            } finally {
                $wpdb->query("DELETE FROM $table WHERE $col IN (990001, 990002)");
                wp_cache_delete(990001, $st . '_meta');
                $GLOBALS['wp_filter'] = $saved_filters;
            }
        })(),
        'delete_metadata' => (static function () use ($in) {
            global $wpdb;
            $st = hex2bin($in['seed_type']);
            $table = _get_meta_table($st);
            $col = sanitize_key($st . '_id');
            $wpdb->query("DELETE FROM $table WHERE $col IN (990001, 990002)");
            wp_cache_delete(990001, $st . '_meta');
            wp_cache_delete(990002, $st . '_meta');
            foreach ($in['seed'] as $r) {
                $wpdb->insert($table, [
                    $col => (int) $r['object_id'],
                    'meta_key' => hex2bin($r['key']),
                    'meta_value' => maybe_serialize(wprs_value_in($r['value'])),
                ]);
            }
            try {
                $ok = delete_metadata(
                    wprs_value_in($in['meta_type']),
                    wprs_value_in($in['object_id']),
                    wprs_value_in($in['meta_key']),
                    wprs_value_in($in['meta_value']),
                    (bool) $in['delete_all']
                );
                $remaining = (int) $wpdb->get_var("SELECT COUNT(*) FROM $table WHERE $col IN (990001, 990002)");
                return ['ok' => $ok, 'remaining' => $remaining];
            } finally {
                $wpdb->query("DELETE FROM $table WHERE $col IN (990001, 990002)");
                wp_cache_delete(990001, $st . '_meta');
                wp_cache_delete(990002, $st . '_meta');
            }
        })(),
        'update_meta_cache' => (static function () use ($in) {
            global $wpdb;
            $saved_filters = array_map(static fn ($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            $st = hex2bin($in['seed_type']);
            $table = _get_meta_table($st);
            $col = sanitize_key($st . '_id');
            $wpdb->query("DELETE FROM $table WHERE $col IN (990001, 990002, 990003)");
            wp_cache_delete(990001, $st . '_meta');
            wp_cache_delete(990002, $st . '_meta');
            wp_cache_delete(990003, $st . '_meta');
            foreach ($in['seed'] as $r) {
                $wpdb->insert($table, [
                    $col => (int) $r['object_id'],
                    'meta_key' => hex2bin($r['key']),
                    'meta_value' => maybe_serialize(wprs_value_in($r['value'])),
                ]);
            }
            $mt = wprs_value_in($in['meta_type']);
            if (null !== $in['short_circuit'] && is_string($mt) && '' !== $mt) {
                $sc = wprs_value_in($in['short_circuit']);
                add_filter("update_{$mt}_metadata_cache", static fn () => $sc, 10, 2);
            }
            try {
                return wprs_url_transport(update_meta_cache($mt, wprs_value_in($in['object_ids'])));
            } finally {
                $wpdb->query("DELETE FROM $table WHERE $col IN (990001, 990002, 990003)");
                wp_cache_delete(990001, $st . '_meta');
                wp_cache_delete(990002, $st . '_meta');
                wp_cache_delete(990003, $st . '_meta');
                $GLOBALS['wp_filter'] = $saved_filters;
            }
        })(),
        'get_meta_sql' => wprs_url_transport(get_meta_sql(
            wprs_value_in($in['meta_query']),
            hex2bin($in['type']),
            hex2bin($in['primary_table']),
            hex2bin($in['primary_id_column'])
        )),
        'wp_metadata_lazyloader' => (static function () use ($in) {
            global $wpdb;
            $saved_filters = array_map(static fn ($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            $op = hex2bin($in['op']);
            $ot = hex2bin($in['object_type']);
            $ids = array_map('intval', $in['object_ids']);
            $loader = wp_metadata_lazyloader();
            $loader->reset_queue('term');
            $loader->reset_queue('comment');
            $loader->reset_queue('blog');
            $table = in_array($ot, ['term', 'comment'], true) ? _get_meta_table($ot) : false;
            $col = $table ? sanitize_key($ot . '_id') : '';
            if ($table) {
                $wpdb->query("DELETE FROM $table WHERE $col IN (990001, 990002)");
                wp_cache_delete(990001, $ot . '_meta');
                wp_cache_delete(990002, $ot . '_meta');
                foreach ($in['seed'] as $r) {
                    $wpdb->insert($table, [
                        $col => (int) $r['object_id'],
                        'meta_key' => hex2bin($r['key']),
                        'meta_value' => maybe_serialize(wprs_value_in($r['value'])),
                    ]);
                }
            }
            $events = [];
            add_action('metadata_lazyloader_queued_objects', static function ($q_ids, $q_type) use (&$events) {
                $events[] = ['queued' => wprs_url_transport($q_type)];
            }, 10, 3);
            $get_pending = static function ($l, $t) {
                $rp = new ReflectionProperty($l, 'pending_objects');
                $rp->setAccessible(true);
                $p = $rp->getValue($l);
                return array_values(array_map('intval', array_keys($p[$t] ?? [])));
            };
            try {
                if ('queue' === $op) {
                    $res = $loader->queue_objects($ot, $ids);
                    if (is_wp_error($res)) {
                        return ['ok' => false, 'error' => $res->get_error_code(), 'events' => $events];
                    }
                    return ['ok' => true, 'pending' => $get_pending($loader, $ot), 'events' => $events];
                }
                if ('reset' === $op) {
                    $loader->queue_objects($ot, $ids);
                    $res = $loader->reset_queue($ot);
                    if (is_wp_error($res)) {
                        return ['ok' => false, 'error' => $res->get_error_code()];
                    }
                    return ['ok' => true, 'pending' => $get_pending($loader, $ot)];
                }
                if ('trigger' === $op) {
                    $loader->queue_objects($ot, $ids);
                    $val = get_metadata($ot, (int) $in['trigger_id'], 'k1', true);
                    $found = false;
                    if (!empty($ids)) {
                        wp_cache_get($ids[0], $ot . '_meta', false, $found);
                    }
                    return [
                        'val' => wprs_url_transport($val),
                        'pending_after' => $get_pending($loader, $ot),
                        'cached_first' => (bool) $found,
                    ];
                }
                if ('deprecated_term' === $op) {
                    $loader->queue_objects('term', $ids);
                    $ret = $loader->lazyload_term_meta(null);
                    return ['ret' => wprs_url_transport($ret), 'pending_after' => $get_pending($loader, 'term')];
                }
                if ('deprecated_comment' === $op) {
                    $loader->queue_objects('comment', $ids);
                    $ret = $loader->lazyload_comment_meta(null);
                    return ['ret' => wprs_url_transport($ret), 'pending_after' => $get_pending($loader, 'comment')];
                }
                throw new RuntimeException('Unknown lazyloader op');
            } finally {
                $loader->reset_queue('term');
                $loader->reset_queue('comment');
                $loader->reset_queue('blog');
                if ($table) {
                    $wpdb->query("DELETE FROM $table WHERE $col IN (990001, 990002)");
                    wp_cache_delete(990001, $ot . '_meta');
                    wp_cache_delete(990002, $ot . '_meta');
                }
                $GLOBALS['wp_filter'] = $saved_filters;
            }
        })(),
        'wp_get_server_protocol' => (static function () use ($in) {
            $saved = $_SERVER['SERVER_PROTOCOL'] ?? null;
            if (null === $in['server_protocol']) {
                unset($_SERVER['SERVER_PROTOCOL']);
            } else {
                $_SERVER['SERVER_PROTOCOL'] = hex2bin($in['server_protocol']);
            }
            try {
                return wp_get_server_protocol();
            } finally {
                if (null === $saved) { unset($_SERVER['SERVER_PROTOCOL']); } else { $_SERVER['SERVER_PROTOCOL'] = $saved; }
            }
        })(),
        'wp_convert_hr_to_bytes' => wp_convert_hr_to_bytes(hex2bin($in['value'])),
        'wp_is_ini_value_changeable' => wp_is_ini_value_changeable(hex2bin($in['setting'])),
        'status_header' => (static function () use ($in, $scalar) {
            $saved_sp = $_SERVER['SERVER_PROTOCOL'] ?? null;
            $saved_filters = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            if (null === $in['server_protocol']) {
                unset($_SERVER['SERVER_PROTOCOL']);
            } else {
                $_SERVER['SERVER_PROTOCOL'] = hex2bin($in['server_protocol']);
            }
            $calls = [];
            $emitted = null;
            $suf = null === $in['filter_suffix'] ? null : hex2bin($in['filter_suffix']);
            $code = $scalar($in['code']);
            $desc = hex2bin($in['description']);
            add_filter('status_header', static function ($sh, $c, $d, $p) use (&$calls, $suf) {
                $calls[] = [
                    'status_header' => wprs_url_transport($sh),
                    'code' => wprs_url_transport($c),
                    'description' => wprs_url_transport($d),
                    'protocol' => wprs_url_transport($p),
                ];
                return null !== $suf ? ($sh . $suf) : $sh;
            }, 10, 4);
            add_filter('status_header', static function ($sh, $c) use (&$emitted) {
                $emitted = ['header' => wprs_url_transport($sh), 'code' => (int) $c];
                return $sh;
            }, 999999, 2);
            try {
                status_header($code, $desc);
                return ['emitted' => $emitted, 'calls' => $calls];
            } finally {
                $GLOBALS['wp_filter'] = $saved_filters;
                if (null === $saved_sp) { unset($_SERVER['SERVER_PROTOCOL']); } else { $_SERVER['SERVER_PROTOCOL'] = $saved_sp; }
            }
        })(),
        'wp_get_nocache_headers' => (static function () use ($in) {
            $saved_filters = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            $calls = [];
            if ($in['add_extra'] || $in['override_lm']) {
                add_filter('nocache_headers', static function ($h) use (&$calls, $in) {
                    $calls[] = 'nocache_headers';
                    if ($in['add_extra']) { $h['X-Custom'] = '1'; }
                    if ($in['override_lm']) { $h['Last-Modified'] = 'Mon, 01 Jan 2024 00:00:00 GMT'; }
                    return $h;
                }, 10, 1);
            }
            try {
                $res = wp_get_nocache_headers();
                return ['result' => wprs_url_transport($res), 'calls' => $calls];
            } finally {
                $GLOBALS['wp_filter'] = $saved_filters;
            }
        })(),
        'get_dirsize' => (static function () use ($in) {
            $tmp = sys_get_temp_dir() . '/wprs_php_gds_' . getmypid() . '_' . mt_rand();
            $sub = $tmp . '/sub';
            mkdir($sub, 0777, true);
            file_put_contents($tmp . '/a.txt', '12345');
            file_put_contents($sub . '/b.txt', '1234567890');
            $target = match ($in['target']) {
                'missing' => $tmp . '/nope',
                'sub' => $sub,
                default => $tmp,
            };
            $saved_cache = get_transient('dirsize_cache');
            delete_transient('dirsize_cache');
            if (null !== $in['cached']) {
                set_transient('dirsize_cache', [$target => (int) $in['cached']], 3600);
            }
            try {
                $res = get_dirsize($target, 30);
                $after = get_transient('dirsize_cache');
                $cached_after = is_array($after) && array_key_exists($target, $after) ? $after[$target] : null;
                return ['result' => wprs_url_transport($res), 'cached_after' => wprs_url_transport($cached_after)];
            } finally {
                if (false === $saved_cache) { delete_transient('dirsize_cache'); } else { set_transient('dirsize_cache', $saved_cache, 3600); }
                @unlink($sub . '/b.txt');
                @rmdir($sub);
                @unlink($tmp . '/a.txt');
                @rmdir($tmp);
            }
        })(),
        'clean_dirsize_cache' => (static function () use ($in) {
            $saved_cache = get_transient('dirsize_cache');
            $init_cache = wprs_value_in($in['cache']);
            if (false === $init_cache) {
                delete_transient('dirsize_cache');
            } else {
                set_transient('dirsize_cache', $init_cache, 3600);
            }
            $saved_filters = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            $err = null;
            add_action('wp_trigger_error_always_run', static function ($fn, $msg) use (&$err) {
                $err = $msg;
            }, 10, 2);
            try {
                clean_dirsize_cache(wprs_value_in($in['path']));
                $after = get_transient('dirsize_cache');
                return [
                    'error' => null === $err ? null : wprs_url_transport($err),
                    'cache' => wprs_url_transport($after),
                ];
            } finally {
                $GLOBALS['wp_filter'] = $saved_filters;
                if (false === $saved_cache) { delete_transient('dirsize_cache'); } else { set_transient('dirsize_cache', $saved_cache, 3600); }
            }
        })(),
        '_delete_option_fresh_site' => (static function () use ($in) {
            global $wpdb;
            $saved_val = get_option('fresh_site', '__MISSING__');
            $saved_auto = $wpdb->get_var("SELECT autoload FROM $wpdb->options WHERE option_name = 'fresh_site'");
            delete_option('fresh_site');
            if (null !== $in['initial']) {
                add_option('fresh_site', hex2bin($in['initial']), '', $in['initial_autoload'] === 'on');
            }
            try {
                _delete_option_fresh_site();
                $val = get_option('fresh_site', false);
                $auto = $wpdb->get_var("SELECT autoload FROM $wpdb->options WHERE option_name = 'fresh_site'");
                return ['value' => wprs_url_transport($val), 'autoload' => $auto];
            } finally {
                delete_option('fresh_site');
                if ('__MISSING__' !== $saved_val) {
                    add_option('fresh_site', $saved_val, '', in_array($saved_auto, ['yes', 'on', 'auto-on', 'auto'], true));
                }
            }
        })(),
        'wp_raise_memory_limit' => (static function () use ($in) {
            $saved_mem = ini_get('memory_limit');
            $saved_filters = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            $ctx = hex2bin($in['context']);
            ini_set('memory_limit', hex2bin($in['current_limit']));
            $calls = [];
            if (null !== $in['filter_override']) {
                $ov = hex2bin($in['filter_override']);
                $hook = match ($ctx) {
                    'admin' => 'admin_memory_limit',
                    'image' => 'image_memory_limit',
                    'cron' => 'cron_memory_limit',
                    default => "{$ctx}_memory_limit",
                };
                add_filter($hook, static function () use (&$calls, $hook, $ov) {
                    $calls[] = $hook;
                    return $ov;
                }, 10, 1);
            }
            try {
                $res = wp_raise_memory_limit($ctx);
                return ['result' => wprs_url_transport($res), 'calls' => $calls];
            } finally {
                ini_set('memory_limit', $saved_mem);
                $GLOBALS['wp_filter'] = $saved_filters;
            }
        })(),
        'wp_debug_backtrace_summary' => (static function () use ($in) {
            if (!class_exists('WprsBtHelper')) {
                eval('
                    class WprsBtHelper {
                        public function leaf($ic, $sf, $pr) {
                            return wp_debug_backtrace_summary($ic, $sf, $pr);
                        }
                        public static function mid($ic, $sf, $pr) {
                            return (new self())->leaf($ic, $sf, $pr);
                        }
                    }
                    function wprs_bt_entry($ic, $sf, $pr, $via_hook) {
                        if ($via_hook) {
                            $out = null;
                            $cb = static function () use (&$out, $ic, $sf, $pr) {
                                $out = WprsBtHelper::mid($ic, $sf, $pr);
                            };
                            add_action("wprs_bt_hook", $cb, 10, 0);
                            do_action("wprs_bt_hook");
                            remove_action("wprs_bt_hook", $cb, 10);
                            return $out;
                        }
                        return WprsBtHelper::mid($ic, $sf, $pr);
                    }
                ');
            }
            $ic = null === $in['ignore_class'] ? null : hex2bin($in['ignore_class']);
            $sf = (int) $in['skip_frames'];
            $pr = (bool) $in['pretty'];
            $vh = (bool) $in['via_hook'];
            $res = wprs_bt_entry($ic, $sf, $pr, $vh);
            if ($pr) {
                $pos = strpos($res, 'wprs_bt_entry');
                if (false !== $pos) {
                    $res = substr($res, $pos);
                }
            } else {
                $idx = array_search('wprs_bt_entry', $res, true);
                if (false !== $idx) {
                    $res = array_slice($res, 0, $idx + 1);
                }
            }
            return wprs_url_transport($res);
        })(),
        'wp_auth_check_load' => (static function () use ($in) {
            if (!class_exists('WP_Screen')) {
                require_once ABSPATH . 'wp-admin/includes/class-wp-screen.php';
            }
            $saved_u = wp_get_current_user()->ID;
            $saved_screen = $GLOBALS['current_screen'] ?? null;
            $saved_filters = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            wp_dequeue_style('wp-auth-check');
            wp_dequeue_script('wp-auth-check');
            remove_action('admin_print_footer_scripts', 'wp_auth_check_html', 5);
            remove_action('wp_print_footer_scripts', 'wp_auth_check_html', 5);
            wp_set_current_user($in['logged_in'] ? 1 : 0);
            if ($in['is_admin']) {
                $GLOBALS['current_screen'] = WP_Screen::get(hex2bin($in['screen_id']));
            } else {
                $GLOBALS['current_screen'] = null;
            }
            $calls = [];
            if (null !== $in['filter_val']) {
                $fv = (bool) $in['filter_val'];
                add_filter('wp_auth_check_load', static function ($show) use (&$calls, $fv) {
                    $calls[] = ['hook' => 'wp_auth_check_load', 'show' => (bool) $show];
                    return $fv;
                }, 10, 2);
            }
            try {
                wp_auth_check_load();
                return [
                    'enqueued' => wp_style_is('wp-auth-check', 'enqueued') && wp_script_is('wp-auth-check', 'enqueued'),
                    'admin_action' => wprs_url_transport(has_action('admin_print_footer_scripts', 'wp_auth_check_html')),
                    'wp_action' => wprs_url_transport(has_action('wp_print_footer_scripts', 'wp_auth_check_html')),
                    'calls' => $calls,
                ];
            } finally {
                wp_dequeue_style('wp-auth-check');
                wp_dequeue_script('wp-auth-check');
                wp_set_current_user($saved_u);
                $GLOBALS['current_screen'] = $saved_screen;
                $GLOBALS['wp_filter'] = $saved_filters;
            }
        })(),
        'wp_auth_check_html' => (static function () use ($in) {
            $saved_host = $_SERVER['HTTP_HOST'] ?? null;
            $saved_https = $_SERVER['HTTPS'] ?? null;
            $saved_filters = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            $login_url = hex2bin($in['login_url']);
            $_SERVER['HTTP_HOST'] = hex2bin($in['http_host']);
            if ($in['is_ssl']) { $_SERVER['HTTPS'] = 'on'; } else { unset($_SERVER['HTTPS']); }
            add_filter('login_url', static fn() => $login_url, 10, 1);
            $calls = [];
            if (null !== $in['filter_same']) {
                $fs = (bool) $in['filter_same'];
                add_filter('wp_auth_check_same_domain', static function ($same) use (&$calls, $fs) {
                    $calls[] = ['hook' => 'wp_auth_check_same_domain', 'same' => (bool) $same];
                    return $fs;
                }, 10, 1);
            }
            try {
                ob_start();
                wp_auth_check_html();
                $html = ob_get_clean();
                return ['html' => wprs_url_transport($html), 'calls' => $calls];
            } finally {
                $GLOBALS['wp_filter'] = $saved_filters;
                if (null === $saved_host) { unset($_SERVER['HTTP_HOST']); } else { $_SERVER['HTTP_HOST'] = $saved_host; }
                if (null === $saved_https) { unset($_SERVER['HTTPS']); } else { $_SERVER['HTTPS'] = $saved_https; }
            }
        })(),
        'wp_maybe_load_widgets' => (static function () use ($in) {
            $saved_filters = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            remove_action('_admin_menu', 'wp_widgets_add_menu', 10);
            $calls = [];
            if (null !== $in['filter_val']) {
                $fv = (bool) $in['filter_val'];
                add_filter('load_default_widgets', static function () use (&$calls, $fv) {
                    $calls[] = 'load_default_widgets';
                    return $fv;
                }, 10, 1);
            }
            try {
                wp_maybe_load_widgets();
                return [
                    'has_action' => wprs_url_transport(has_action('_admin_menu', 'wp_widgets_add_menu')),
                    'calls' => $calls,
                ];
            } finally {
                $GLOBALS['wp_filter'] = $saved_filters;
            }
        })(),
        'wp_widgets_add_menu' => (static function () use ($in) {
            $saved_sub = $GLOBALS['submenu'] ?? null;
            $saved_feat = $GLOBALS['_wp_theme_features']['widgets'] ?? '__UNSET__';
            $GLOBALS['submenu'] = wprs_value_in($in['submenu']);
            if ($in['supports_widgets']) {
                add_theme_support('widgets');
            } else {
                remove_theme_support('widgets');
            }
            try {
                wp_widgets_add_menu();
                return wprs_url_transport($GLOBALS['submenu']);
            } finally {
                $GLOBALS['submenu'] = $saved_sub;
                if ('__UNSET__' === $saved_feat) {
                    unset($GLOBALS['_wp_theme_features']['widgets']);
                } else {
                    $GLOBALS['_wp_theme_features']['widgets'] = $saved_feat;
                }
            }
        })(),
        'wp_schedule_delete_old_privacy_export_files' => (static function () use ($in) {
            $saved_cron = _get_cron_array();
            wp_clear_scheduled_hook('wp_privacy_delete_old_export_files');
            $before = false;
            if ($in['already_scheduled']) {
                wp_schedule_event(1700000000, 'hourly', 'wp_privacy_delete_old_export_files');
                $before = wp_next_scheduled('wp_privacy_delete_old_export_files');
            }
            try {
                wp_schedule_delete_old_privacy_export_files();
                $after = wp_next_scheduled('wp_privacy_delete_old_export_files');
                return ['scheduled' => false !== $after, 'added' => ($before === false && $after !== false)];
            } finally {
                _set_cron_array($saved_cron);
            }
        })(),
        'wp_schedule_personal_data_cleanup_requests' => (static function () use ($in) {
            $saved_cron = _get_cron_array();
            wp_clear_scheduled_hook('wp_privacy_personal_data_cleanup_requests');
            $before = false;
            if ($in['already_scheduled']) {
                wp_schedule_event(1700000000, 'daily', 'wp_privacy_personal_data_cleanup_requests');
                $before = wp_next_scheduled('wp_privacy_personal_data_cleanup_requests');
            }
            try {
                wp_schedule_personal_data_cleanup_requests();
                $after = wp_next_scheduled('wp_privacy_personal_data_cleanup_requests');
                return ['scheduled' => false !== $after, 'added' => ($before === false && $after !== false)];
            } finally {
                _set_cron_array($saved_cron);
            }
        })(),
        'is_blog_installed' => (static function () use ($in) {
            $saved = wp_cache_get('is_blog_installed');
            wp_cache_delete('is_blog_installed');
            if ($in['cached']) {
                wp_cache_set('is_blog_installed', true);
            }
            try {
                $res = is_blog_installed();
                $cached_after = wp_cache_get('is_blog_installed');
                return ['result' => $res, 'cached_after' => wprs_url_transport($cached_after)];
            } finally {
                if (false === $saved) { wp_cache_delete('is_blog_installed'); } else { wp_cache_set('is_blog_installed', $saved); }
            }
        })(),
        'post_type_exists' => post_type_exists(wprs_value_in($in['post_type'])),
        'is_post_type_hierarchical' => is_post_type_hierarchical(wprs_value_in($in['post_type'])),
        'get_post_type_object' => (function () use ($in) {
            $obj = get_post_type_object(wprs_value_in($in['post_type']));
            if (null === $obj) { return null; }
            return [
                'name' => $obj->name,
                'public' => (bool) $obj->public,
                'publicly_queryable' => (bool) $obj->publicly_queryable,
                'exclude_from_search' => (bool) $obj->exclude_from_search,
                'hierarchical' => (bool) $obj->hierarchical,
                'query_var' => $obj->query_var,
                'has_archive' => (bool) $obj->has_archive,
                '_builtin' => (bool) $obj->_builtin,
            ];
        })(),
        'add_post_type_support' => (function () use ($in) {
            global $_wp_post_type_features;
            $saved = $_wp_post_type_features;
            try {
                $pt = hex2bin($in['post_type']);
                $feat = wprs_value_in($in['feature']);
                $args = array_map('wprs_value_in', $in['args']);
                add_post_type_support($pt, $feat, ...$args);
                return wprs_url_transport(get_all_post_type_supports($pt));
            } finally {
                $_wp_post_type_features = $saved;
            }
        })(),
        'remove_post_type_support' => (function () use ($in) {
            global $_wp_post_type_features;
            $saved = $_wp_post_type_features;
            try {
                $pt = hex2bin($in['post_type']);
                remove_post_type_support($pt, hex2bin($in['feature']));
                return wprs_url_transport(get_all_post_type_supports($pt));
            } finally {
                $_wp_post_type_features = $saved;
            }
        })(),
        'get_all_post_type_supports' => wprs_url_transport(get_all_post_type_supports(hex2bin($in['post_type']))),
        'get_post_types_by_support' => wprs_url_transport(get_post_types_by_support(wprs_value_in($in['feature']), hex2bin($in['operator']))),
        'register_post_status' => (function () use ($in) {
            global $wp_post_statuses;
            $saved = $wp_post_statuses;
            try {
                $res = register_post_status(hex2bin($in['status']), wprs_value_in($in['args']));
                return wprs_url_transport((array) $res);
            } finally {
                $wp_post_statuses = $saved;
            }
        })(),
        'get_post_status_object' => (function () use ($in) {
            $res = get_post_status_object(wprs_value_in($in['status']));
            return null === $res ? null : wprs_url_transport((array) $res);
        })(),
        'get_post_stati' => (function () use ($in) {
            $output = hex2bin($in['output']);
            $res = get_post_stati(wprs_value_in($in['args']), $output, hex2bin($in['operator']));
            if ('objects' === $output) {
                $mapped = [];
                foreach ($res as $k => $v) { $mapped[$k] = (array) $v; }
                return wprs_url_transport($mapped);
            }
            return wprs_url_transport($res);
        })(),
        'get_post_statuses' => wprs_url_transport(get_post_statuses()),
        'get_page_statuses' => wprs_url_transport(get_page_statuses()),
        'is_post_status_viewable' => (function () use ($in) {
            $saved_filters = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            try {
                if (null !== $in['filter_val']) {
                    $fv = wprs_value_in($in['filter_val']);
                    add_filter('is_post_status_viewable', fn() => $fv, 10, 2);
                }
                return is_post_status_viewable(wprs_value_in($in['status']));
            } finally {
                $GLOBALS['wp_filter'] = $saved_filters;
            }
        })(),
        'register_post_meta' => (function () use ($in) {
            global $wp_meta_keys;
            $saved_keys = $wp_meta_keys;
            $saved_filters = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            try {
                $pt = hex2bin($in['post_type']);
                $mk = hex2bin($in['meta_key']);
                $args = wprs_value_in($in['args']);
                $ok = register_post_meta($pt, $mk, is_array($args) ? $args : []);
                return ['ok' => $ok, 'registered' => registered_meta_key_exists('post', $mk, $pt)];
            } finally {
                $wp_meta_keys = $saved_keys;
                $GLOBALS['wp_filter'] = $saved_filters;
            }
        })(),
        'unregister_post_meta' => (function () use ($in) {
            global $wp_meta_keys;
            $saved_keys = $wp_meta_keys;
            $saved_filters = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            try {
                $pt = hex2bin($in['post_type']);
                $mk = hex2bin($in['meta_key']);
                if ($in['pre_register']) { register_post_meta($pt, $mk, []); }
                $ok = unregister_post_meta($pt, $mk);
                return ['ok' => $ok, 'still_registered' => registered_meta_key_exists('post', $mk, $pt)];
            } finally {
                $wp_meta_keys = $saved_keys;
                $GLOBALS['wp_filter'] = $saved_filters;
            }
        })(),
        '_count_posts_cache_key' => (function () use ($in) {
            $saved_uid = get_current_user_id();
            $saved_filters = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            try {
                wp_set_current_user((int) $in['user_id']);
                if ((int) $in['user_id'] > 0 && !$in['can_read_private']) {
                    add_filter('user_has_cap', function ($allcaps) {
                        $allcaps['read_private_posts'] = false;
                        $allcaps['read_private_pages'] = false;
                        return $allcaps;
                    }, 10, 1);
                }
                return bin2hex(_count_posts_cache_key(hex2bin($in['type']), hex2bin($in['perm'])));
            } finally {
                $GLOBALS['wp_filter'] = $saved_filters;
                wp_set_current_user($saved_uid);
            }
        })(),
        'get_post_mime_types' => (function () use ($in) {
            $saved_filters = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            try {
                if ($in['add_custom']) {
                    add_filter('post_mime_types', function ($mimes) {
                        $mimes['custom/x'] = ['Custom', 'Manage Custom'];
                        return $mimes;
                    });
                }
                return wprs_url_transport(get_post_mime_types());
            } finally {
                $GLOBALS['wp_filter'] = $saved_filters;
            }
        })(),
        'wp_match_mime_types' => wprs_url_transport(wp_match_mime_types(wprs_value_in($in['wild']), wprs_value_in($in['real']))),
        'wp_post_mime_type_where' => bin2hex(wp_post_mime_type_where(wprs_value_in($in['mimes']), hex2bin($in['alias']))),
        'get_extended' => wprs_url_transport(get_extended(hex2bin($in['post']))),
        '_wp_relative_upload_path' => (function () use ($in) {
            $saved_filters = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            try {
                add_filter('upload_dir', function ($u) {
                    $u['basedir'] = '/var/www/uploads';
                    return $u;
                });
                if (null !== $in['filter_prefix']) {
                    $pfx = hex2bin($in['filter_prefix']);
                    add_filter('_wp_relative_upload_path', fn($new_path) => $pfx . $new_path, 10, 2);
                }
                return wprs_url_transport(_wp_relative_upload_path(hex2bin($in['path'])));
            } finally {
                $GLOBALS['wp_filter'] = $saved_filters;
            }
        })(),
        '_truncate_post_slug' => bin2hex(_truncate_post_slug(hex2bin($in['slug']), (int) $in['length'])),
        'get_page_children' => (function () use ($in) {
            $pages = array_map(fn($p) => (object) ['ID' => (int) $p['id'], 'post_parent' => (int) $p['parent'], 'post_name' => hex2bin($p['name'])], $in['pages']);
            return array_map(fn($p) => (int) $p->ID, get_page_children((int) $in['page_id'], $pages));
        })(),
        'get_page_hierarchy' => (function () use ($in) {
            $pages = array_map(fn($p) => (object) ['ID' => (int) $p['id'], 'post_parent' => (int) $p['parent'], 'post_name' => hex2bin($p['name'])], $in['pages']);
            return wprs_url_transport(get_page_hierarchy($pages, (int) $in['page_id']));
        })(),
        '_page_traverse_name' => (function () use ($in) {
            $children = [];
            foreach ($in['pages'] as $p) {
                $children[(int) $p['parent']][] = (object) ['ID' => (int) $p['id'], 'post_parent' => (int) $p['parent'], 'post_name' => hex2bin($p['name'])];
            }
            $result = [];
            _page_traverse_name((int) $in['page_id'], $children, $result);
            return wprs_url_transport($result);
        })(),
        'wp_resolve_post_date' => (function () use ($in) {
            $saved_tz = get_option('timezone_string');
            $saved_off = get_option('gmt_offset');
            try {
                update_option('timezone_string', hex2bin($in['tz']));
                update_option('gmt_offset', 0);
                return wprs_url_transport(wp_resolve_post_date(hex2bin($in['post_date']), hex2bin($in['post_date_gmt'])));
            } finally {
                update_option('timezone_string', $saved_tz);
                update_option('gmt_offset', $saved_off);
            }
        })(),
        'wp_cache_set_posts_last_changed' => (function () use ($in) {
            $saved_prev = wp_cache_get('last_changed', 'posts');
            $saved_filters = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            try {
                if (null === $in['prev']) { wp_cache_delete('last_changed', 'posts'); }
                else { wp_cache_set('last_changed', hex2bin($in['prev']), 'posts'); }
                $cap_group = '';
                $cap_time = '';
                $cap_prev = null;
                add_action('wp_cache_set_last_changed', function ($g, $t, $p) use (&$cap_group, &$cap_time, &$cap_prev) {
                    $cap_group = $g;
                    $cap_time = $t;
                    $cap_prev = $p;
                }, 10, 3);
                wp_cache_set_posts_last_changed();
                $stored = wp_cache_get('last_changed', 'posts');
                return [
                    'stored_matches' => ($stored === $cap_time && $cap_time !== ''),
                    'group' => bin2hex($cap_group),
                    'prev' => wprs_url_transport($cap_prev),
                ];
            } finally {
                $GLOBALS['wp_filter'] = $saved_filters;
                if (false === $saved_prev) { wp_cache_delete('last_changed', 'posts'); }
                else { wp_cache_set('last_changed', $saved_prev, 'posts'); }
            }
        })(),
        'sanitize_post_field', 'sanitize_post', 'get_post_field', 'get_post_status', 'get_post_type',
        'get_post_mime_type', 'wp_get_post_parent_id', 'get_attached_file', 'wp_get_attachment_caption',
        'wp_get_attachment_metadata', 'wp_attachment_is', 'get_post_custom_keys', 'get_post_custom_values',
        'get_enclosed', 'get_pung', 'is_post_publicly_viewable', 'wp_transition_post_status', 'get_page_uri',
        'get_post_ancestors', 'get_to_ping', 'wp_get_attachment_url', 'wp_get_original_image_url' => (static function () use ($in, $function) {
            $saved_filters = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            $GLOBALS['wp_filter'] = [];
            $had_rich = array_key_exists('wp_rich_edit', $GLOBALS);
            $saved_rich = $GLOBALS['wp_rich_edit'] ?? null;
            $had_post = array_key_exists('post', $GLOBALS);
            $saved_post = $GLOBALS['post'] ?? null;
            $ids = [];
            try {
                $GLOBALS['wp_rich_edit'] = (bool) ($in['rich'] ?? false);
                wprs_post_trace($in['trace'] ?? []);
                $ids = wprs_post_prime($in['posts'] ?? []);
                foreach (['is_post_type_viewable' => 'type_filter', 'is_post_status_viewable' => 'status_filter'] as $h => $field) {
                    if (isset($in[$field])) {
                        $answer = (bool) $in[$field];
                        add_filter($h, static fn() => $answer);
                    }
                }
                if (isset($in['upload'])) {
                    $upload = wprs_value_in($in['upload']);
                    add_filter('upload_dir', static fn($u) => array_merge($u, $upload));
                }
                if (($in['ext_mode'] ?? null) === 'extend') {
                    foreach (['wp_audio_extensions', 'wp_video_extensions'] as $h) {
                        add_filter($h, static function ($l) { $l[] = 'zzz'; return $l; });
                    }
                }
                if (isset($in['meta_mode'])) {
                    $mm = $in['meta_mode'];
                    add_filter('wp_get_attachment_metadata', static function ($d) use ($mm) {
                        if ('scalar' === $mm) { return 'x'; }
                        if ('badsizes' === $mm) { $d['sizes'] = 'x'; return $d; }
                        $d['extra'] = 1;
                        return $d;
                    });
                }
                $GLOBALS['post'] = array_key_exists('global', $in) && null !== $in['global'] ? wprs_post_arg($in['global']) : null;
                switch ($function) {
                    case 'sanitize_post_field':
                        $res = sanitize_post_field(hex2bin($in['field']), wprs_value_in($in['value']), wprs_value_in($in['post_id']), hex2bin($in['context']));
                        break;
                    case 'sanitize_post':
                        $post = wprs_value_in($in['post']);
                        if (!empty($in['as_object'])) { $post = 'WP_Post' === ($in['class'] ?? 'stdClass') ? new WP_Post((object) $post) : (object) $post; }
                        $res = sanitize_post($post, hex2bin($in['context']));
                        $res = is_object($res) ? (array) $res : $res;
                        break;
                    case 'get_post_field':
                        $res = get_post_field(hex2bin($in['field']), wprs_post_arg($in['arg']), hex2bin($in['context']));
                        break;
                    case 'get_post_custom_keys':
                        $res = get_post_custom_keys(wprs_value_in($in['post_id']));
                        break;
                    case 'get_post_custom_values':
                        $res = get_post_custom_values(wprs_value_in($in['key']), wprs_value_in($in['post_id']));
                        break;
                    case 'get_enclosed':
                        $res = get_enclosed(wprs_value_in($in['post_id']));
                        break;
                    case 'get_page_uri':
                        $res = get_page_uri(wprs_post_arg($in['arg']));
                        break;
                    case 'get_post_ancestors':
                        $res = get_post_ancestors(wprs_post_arg($in['arg']));
                        break;
                    case 'get_to_ping':
                        $res = get_to_ping(wprs_post_arg($in['arg']));
                        break;
                    case 'get_pung':
                        $res = get_pung(wprs_post_arg($in['arg']));
                        break;
                    case 'is_post_publicly_viewable':
                        $res = is_post_publicly_viewable(wprs_post_arg($in['arg']));
                        break;
                    case 'wp_transition_post_status':
                        $new = hex2bin($in['new']);
                        $old = hex2bin($in['old']);
                        $post = wprs_post_arg($in['post']);
                        $calls = [];
                        foreach (['transition_post_status', "{$old}_to_{$new}", "{$new}_{$post->post_type}"] as $hook) {
                            add_action($hook, static function (...$a) use (&$calls, $hook) {
                                $calls[] = ['hook' => bin2hex($hook), 'args' => array_map(
                                    static fn($x) => is_object($x) ? ['post' => wprs_url_transport($x->ID)] : wprs_url_transport($x), $a)];
                            }, 10, 3);
                        }
                        wp_transition_post_status($new, $old, $post);
                        return ['calls' => $calls];
                    case 'get_attached_file':
                        $res = get_attached_file((int) $in['id'], (bool) ($in['unfiltered'] ?? false));
                        break;
                    case 'wp_get_attachment_url':
                        $res = wp_get_attachment_url((int) $in['id']);
                        break;
                    case 'wp_get_original_image_url':
                        $res = wp_get_original_image_url((int) $in['id']);
                        break;
                    case 'wp_get_attachment_caption':
                        $res = wp_get_attachment_caption((int) $in['id']);
                        break;
                    case 'wp_get_attachment_metadata':
                        $res = wp_get_attachment_metadata((int) $in['id'], (bool) ($in['unfiltered'] ?? false));
                        break;
                    case 'wp_attachment_is':
                        $res = wp_attachment_is(hex2bin($in['type']), wprs_post_arg($in['arg']));
                        break;
                    default:
                        $res = $function(wprs_post_arg($in['arg']));
                }
                return wprs_url_transport($res);
            } finally {
                foreach ($ids as $id) { wp_cache_delete($id, 'posts'); wp_cache_delete($id, 'post_meta'); }
                $GLOBALS['wp_filter'] = $saved_filters;
                if ($had_rich) { $GLOBALS['wp_rich_edit'] = $saved_rich; } else { unset($GLOBALS['wp_rich_edit']); }
                if ($had_post) { $GLOBALS['post'] = $saved_post; } else { unset($GLOBALS['post']); }
            }
        })(),
        'get_post_type_labels' => (static function () use ($in) {
            $saved_filters = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            $GLOBALS['wp_filter'] = [];
            try {
                $name = hex2bin($in['name']);
                $obj = (object) ['name' => $name, 'hierarchical' => (bool) $in['hierarchical'], 'labels' => wprs_value_in($in['labels'])];
                if (null !== $in['label']) { $obj->label = hex2bin($in['label']); }
                $mode = $in['mode'];
                if ('extend' === $mode) {
                    add_filter("post_type_labels_$name", static function ($l) { $l->name = 'Filtered'; $l->extra = 'x'; return $l; });
                } elseif ('drop' === $mode) {
                    add_filter("post_type_labels_$name", static fn($l) => (object) ['name' => 'Only']);
                } elseif ('array' === $mode) {
                    add_filter("post_type_labels_$name", static fn($l) => ['archives' => 'Arr', 'zzz' => 'z']);
                }
                return wprs_url_transport((array) get_post_type_labels($obj));
            } finally {
                $GLOBALS['wp_filter'] = $saved_filters;
            }
        })(),
        'get_post_type_capabilities' => (static function () use ($in) {
            $had = array_key_exists('post_type_meta_caps', $GLOBALS);
            $saved = $GLOBALS['post_type_meta_caps'] ?? null;
            try {
                $GLOBALS['post_type_meta_caps'] = wprs_value_in($in['prior']);
                $args = (object) ['capability_type' => wprs_value_in($in['capability_type']),
                    'map_meta_cap' => (bool) $in['map_meta_cap'], 'capabilities' => wprs_value_in($in['capabilities'])];
                $caps = get_post_type_capabilities($args);
                return ['caps' => wprs_url_transport((array) $caps), 'capability_type' => wprs_url_transport($args->capability_type),
                    'meta_caps' => wprs_url_transport($GLOBALS['post_type_meta_caps'])];
            } finally {
                if ($had) { $GLOBALS['post_type_meta_caps'] = $saved; } else { unset($GLOBALS['post_type_meta_caps']); }
            }
        })(),
        '_post_type_meta_capabilities' => (static function () use ($in) {
            $had = array_key_exists('post_type_meta_caps', $GLOBALS);
            $saved = $GLOBALS['post_type_meta_caps'] ?? null;
            try {
                $GLOBALS['post_type_meta_caps'] = wprs_value_in($in['prior']);
                _post_type_meta_capabilities(wprs_value_in($in['capabilities']));
                return wprs_url_transport($GLOBALS['post_type_meta_caps']);
            } finally {
                if ($had) { $GLOBALS['post_type_meta_caps'] = $saved; } else { unset($GLOBALS['post_type_meta_caps']); }
            }
        })(),
        'update_post_cache' => (static function () use ($in) {
            $saved_filters = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            $GLOBALS['wp_filter'] = [];
            $probe = array_map('intval', $in['probe']);
            try {
                foreach ($in['precache'] as $p) {
                    wp_cache_set((int) $p['id'], (object) ['ID' => (int) $p['id'], 'post_title' => hex2bin($p['title']), 'filter' => 'raw'], 'posts');
                }
                $posts = array_map('wprs_post_arg', $in['objs']);
                update_post_cache($posts);
                $out = [];
                foreach ($probe as $id) {
                    $got = wp_cache_get($id, 'posts');
                    $out[] = [$id, is_object($got) ? wprs_url_transport((array) $got) : wprs_url_transport($got)];
                }
                return $out;
            } finally {
                foreach ($probe as $id) { wp_cache_delete($id, 'posts'); }
                $GLOBALS['wp_filter'] = $saved_filters;
            }
        })(),
        'clean_attachment_cache' => (static function () use ($in) {
            $saved_filters = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            $GLOBALS['wp_filter'] = [];
            $saved_prev = wp_cache_get('last_changed', 'terms');
            $saved_susp = $GLOBALS['_wp_suspend_cache_invalidation'] ?? false;
            $prime = array_map('intval', $in['prime']);
            try {
                foreach ($prime as $id) {
                    wp_cache_set($id, (object) ['ID' => $id], 'posts');
                    wp_cache_set($id, ['k' => ['v']], 'post_meta');
                }
                wp_cache_set('last_changed', 'prev-value', 'terms');
                $fired = null;
                add_action('clean_attachment_cache', function (...$a) use (&$fired) { $fired = wprs_url_transport($a); }, 10, 2);
                $GLOBALS['_wp_suspend_cache_invalidation'] = !empty($in['suspend']);
                clean_attachment_cache(wprs_value_in($in['id']), (bool) $in['clean_terms']);
                $posts = []; $metas = [];
                foreach ($prime as $id) {
                    $posts[] = false !== wp_cache_get($id, 'posts');
                    $metas[] = false !== wp_cache_get($id, 'post_meta');
                }
                return ['posts' => $posts, 'meta' => $metas, 'fired' => $fired,
                    'last_changed_updated' => wp_cache_get('last_changed', 'terms') !== 'prev-value'];
            } finally {
                foreach ($prime as $id) { wp_cache_delete($id, 'posts'); wp_cache_delete($id, 'post_meta'); }
                $GLOBALS['_wp_suspend_cache_invalidation'] = $saved_susp;
                if (false === $saved_prev) { wp_cache_delete('last_changed', 'terms'); } else { wp_cache_set('last_changed', $saved_prev, 'terms'); }
                $GLOBALS['wp_filter'] = $saved_filters;
            }
        })(),
        'update_postmeta_cache' => (static function () use ($in) {
            $saved_filters = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            $GLOBALS['wp_filter'] = [];
            $touched = array_map('intval', $in['touched']);
            try {
                foreach ($in['primed'] as $p) {
                    wp_cache_set((int) $p['id'], [hex2bin($p['key']) => [hex2bin($p['value'])]], 'post_meta');
                }
                $res = update_postmeta_cache(wprs_value_in($in['ids']));
                $after = [];
                foreach ($touched as $id) { $after[] = [$id, wprs_url_transport(wp_cache_get($id, 'post_meta'))]; }
                return ['result' => wprs_url_transport($res), 'after' => $after];
            } finally {
                foreach ($touched as $id) { wp_cache_delete($id, 'post_meta'); }
                $GLOBALS['wp_filter'] = $saved_filters;
            }
        })(),
        'wp_create_initial_post_meta' => (static function () use ($in) {
            $saved_keys = $GLOBALS['wp_meta_keys'] ?? null;
            $saved_filters = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            $GLOBALS['wp_meta_keys'] = [];
            try {
                if (!empty($in['pre'])) {
                    register_post_meta('wp_block', 'wp_pattern_sync_status', ['type' => 'integer', 'description' => 'old']);
                }
                wp_create_initial_post_meta();
                return wprs_url_transport(get_registered_meta_keys('post', 'wp_block'));
            } finally {
                $GLOBALS['wp_meta_keys'] = $saved_keys;
                $GLOBALS['wp_filter'] = $saved_filters;
            }
        })(),
        'taxonomy_exists' => taxonomy_exists(wprs_value_in($in['taxonomy'])),
        'is_taxonomy_hierarchical' => is_taxonomy_hierarchical(wprs_value_in($in['taxonomy'])),
        'is_taxonomy_viewable' => (static function () use ($in) {
            if (array_key_exists('obj_publicly_queryable', $in)) {
                $obj = (object) ['publicly_queryable' => (bool) $in['obj_publicly_queryable']];
                return is_taxonomy_viewable($obj);
            }
            return is_taxonomy_viewable(wprs_value_in($in['taxonomy']));
        })(),
        'get_taxonomies' => (static function () use ($in) {
            $args = wprs_value_in($in['args']);
            $output = hex2bin($in['output']);
            $operator = hex2bin($in['operator']);
            $res = get_taxonomies($args, $output, $operator);
            if ('names' === $output) {
                return wprs_url_transport($res);
            }
            $out = [];
            foreach ($res as $k => $obj) {
                $out[(string) $k] = [
                    'name' => bin2hex((string) $obj->name),
                    'public' => (bool) $obj->public,
                    'hierarchical' => (bool) $obj->hierarchical,
                ];
            }
            return (object) $out;
        })(),
        'is_object_in_taxonomy' => is_object_in_taxonomy(wprs_value_in($in['object_type']), wprs_value_in($in['taxonomy'])),
        'WP_Rewrite::mod_rewrite_rules' => wprs_pt_run($in, static function () use ($in) {
            $home = hex2bin($in['home']);
            add_filter('pre_option_home', static fn() => $home);
            add_filter('pre_option_siteurl', static fn() => $home);
            foreach ($in['external'] as [$regex, $query]) { $GLOBALS['wp_rewrite']->add_external_rule(hex2bin($regex), hex2bin($query)); }
            if (null !== $in['filter']) { $suffix = hex2bin($in['filter']); add_filter('mod_rewrite_rules', static fn($rules) => $rules . $suffix); }
            if ($in['deprecated']) {
                add_filter('deprecated_hook_trigger_error', '__return_false');
                add_filter('rewrite_rules', static fn($rules) => $rules . '#dep');
            }
            return bin2hex($GLOBALS['wp_rewrite']->mod_rewrite_rules());
        }),
        'add_rewrite_endpoint' => wprs_pt_run($in, static function () use ($in) {
            $results = [];
            $feeds = [];
            foreach ($in['steps'] as $step) {
                $result = null;
                switch ($step['op']) {
                    case 'endpoint': add_rewrite_endpoint(hex2bin($step['name']), $step['places'], wprs_value_in($step['query_var'])); break;
                    case 'feed': $feeds[] = hex2bin($step['name']); $result = add_feed(hex2bin($step['name']), hex2bin($step['callback'])); break;
                    case 'external': $GLOBALS['wp_rewrite']->add_external_rule(hex2bin($step['regex']), hex2bin($step['query'])); break;
                    case 'rule': add_rewrite_rule(hex2bin($step['regex']), wprs_value_in($step['query']), hex2bin($step['after'])); break;
                    case 'tag': add_rewrite_tag(hex2bin($step['tag']), hex2bin($step['regex']), hex2bin($step['query'])); break;
                    case 'remove_tag': remove_rewrite_tag(hex2bin($step['tag'])); break;
                    case 'permastruct': add_permastruct(hex2bin($step['name']), hex2bin($step['struct']), wprs_value_in($step['args'])); break;
                    case 'remove_permastruct': remove_permastruct(hex2bin($step['name'])); break;
                }
                $results[] = $result;
            }
            return ['results' => $results, 'state' => wprs_rw_snapshot(array_values(array_unique($feeds)))];
        }),
        '_wp_filter_taxonomy_base' => bin2hex(_wp_filter_taxonomy_base(hex2bin($in['hex']))),
        'wpdb::prepare' => (function () use ($in) {
            global $wpdb;
            try {
                $query = null === $in['query'] ? null : hex2bin($in['query']);
                $args = array_map('wprs_value_in', $in['args']);
                $result = $in['as_array'] ? $wpdb->prepare($query, $args) : $wpdb->prepare($query, ...$args);
                return null === $result ? null : bin2hex(str_replace($wpdb->placeholder_escape(), '<PH>', $result));
            } catch (Throwable $e) {
                return ['exception' => true];
            }
        })(),
        'wpdb::esc_like' => bin2hex($GLOBALS['wpdb']->esc_like(hex2bin($in['hex']))),
        'wpdb::quote_identifier' => bin2hex($GLOBALS['wpdb']->quote_identifier(hex2bin($in['hex']))),
        'wpdb::_escape_identifier_value' => (function () use ($in) {
            $m = new ReflectionMethod('wpdb', '_escape_identifier_value');
            $m->setAccessible(true);
            return bin2hex($m->invoke($GLOBALS['wpdb'], hex2bin($in['hex'])));
        })(),
        'wpdb::_weak_escape' => bin2hex($GLOBALS['wpdb']->_weak_escape(hex2bin($in['hex']))),
        'wpdb::check_ascii' => (function () use ($in) {
            $m = new ReflectionMethod('wpdb', 'check_ascii');
            $m->setAccessible(true);
            return $m->invoke($GLOBALS['wpdb'], hex2bin($in['hex']));
        })(),
        'wpdb::parse_db_host' => (function () use ($in) {
            $r = $GLOBALS['wpdb']->parse_db_host(hex2bin($in['hex']));
            return false === $r ? false : [bin2hex($r[0]), $r[1], null === $r[2] ? null : bin2hex($r[2]), $r[3]];
        })(),
        'wpdb::get_table_from_query',
        'wpdb::get_charset_collate',
        'wpdb::init_charset',
        'wpdb::get_blog_prefix',
        'wpdb::tables',
        'wpdb::set_prefix',
        'wpdb::set_blog_id',
        'wpdb::_escape',
        'wpdb::escape',
        'wpdb::escape_by_ref',
        'wpdb::show_errors',
        'wpdb::hide_errors',
        'wpdb::suppress_errors',
        'wpdb::flush',
        'wpdb::print_error',
        'wpdb::bail',
        'wpdb::placeholder_escape',
        'wpdb::remove_placeholder_escape',
        'wpdb::process_field_formats',
        'wpdb::has_cap',
        'wpdb::supports_collation',
        'wpdb::db_version',
        'wpdb::check_database_version',
        'wpdb::timer_start',
        'wpdb::timer_stop',
        'wpdb::log_query',
        'wpdb::__get',
        'wpdb::__set',
        'wpdb::__isset',
        'wpdb::__unset',
        'wpdb::strip_invalid_text',
        'wpdb::get_caller' => (static function () use ($function, $in) {
            if (!class_exists('WprsWpdbProbe')) {
                eval('
                    class WprsBailDieException extends Exception {}
                    class WprsWpdbProbe extends wpdb {
                        public $wprs_server_info = "8.0.0";
                        public function __construct() {}
                        public function wprs_set_connected(bool $c) {
                            $this->dbh = $c ? $GLOBALS["wpdb"]->dbh : null;
                        }
                        public function db_server_info() {
                            return $this->wprs_server_info;
                        }
                        public function call_get_table_from_query($q) {
                            return $this->get_table_from_query($q);
                        }
                        public function call_process_field_formats($data, $format) {
                            return $this->process_field_formats($data, $format);
                        }
                        public function call_strip_invalid_text($data) {
                            return $this->strip_invalid_text($data);
                        }
                    }
                    class WprsCallerHelper {
                        public function run(bool $via_wpdb, string $outer): string {
                            $res = $GLOBALS["wpdb"]->get_caller();
                            $pos = strpos($res, $outer);
                            return $pos === false ? $res : substr($res, $pos);
                        }
                    }
                    function wprs_caller_entry_a(bool $via_wpdb): string {
                        return (new WprsCallerHelper())->run($via_wpdb, "wprs_caller_entry_a");
                    }
                    function wprs_caller_entry_b(bool $via_wpdb): string {
                        return (new WprsCallerHelper())->run($via_wpdb, "wprs_caller_entry_b");
                    }
                ');
            }
            $val_in = null;
            $val_in = static function ($v) use (&$val_in) {
                if (is_array($v)) {
                    if (array_key_exists('__hex', $v) && count($v) === 1) {
                        return hex2bin($v['__hex']);
                    }
                    if (array_key_exists('__assoc', $v) && count($v) === 1) {
                        $out = [];
                        foreach ($v['__assoc'] as [$k, $item]) {
                            $key = (is_array($k) && array_key_exists('__hex', $k)) ? hex2bin($k['__hex']) : $k;
                            $out[$key] = $val_in($item);
                        }
                        return $out;
                    }
                    return array_map($val_in, $v);
                }
                return $v;
            };
            $val_out = null;
            $val_out = static function ($v) use (&$val_out) {
                if (is_string($v)) {
                    return ['__hex' => bin2hex($v)];
                }
                if (is_array($v)) {
                    $entries = [];
                    foreach ($v as $k => $item) {
                        $kj = is_int($k) ? $k : ['__hex' => bin2hex((string) $k)];
                        $entries[] = [$kj, $val_out($item)];
                    }
                    return ['__assoc' => $entries];
                }
                return $v;
            };
            $norm_ph = null;
            $norm_ph = static function ($v, string $ph) use (&$norm_ph) {
                if (is_string($v)) {
                    return str_replace($ph, '<PH>', $v);
                }
                if (is_array($v)) {
                    $out = [];
                    foreach ($v as $k => $item) {
                        $out[$k] = $norm_ph($item, $ph);
                    }
                    return $out;
                }
                return $v;
            };
            $make = static function () use ($in): WprsWpdbProbe {
                $w = new WprsWpdbProbe();
                if (array_key_exists('base_prefix', $in) && null !== $in['base_prefix']) {
                    $w->base_prefix = hex2bin($in['base_prefix']);
                }
                if (array_key_exists('prefix', $in) && null !== $in['prefix']) {
                    $w->prefix = hex2bin($in['prefix']);
                }
                if (isset($in['blogid'])) {
                    $w->blogid = $in['blogid'];
                }
                if (isset($in['siteid'])) {
                    $w->siteid = $in['siteid'];
                }
                if (array_key_exists('charset', $in) && null !== $in['charset']) {
                    $w->charset = hex2bin($in['charset']);
                }
                if (array_key_exists('collate', $in) && null !== $in['collate']) {
                    $w->collate = hex2bin($in['collate']);
                }
                if (isset($in['show_errors'])) {
                    $w->show_errors = (bool) $in['show_errors'];
                }
                if (isset($in['suppress_errors'])) {
                    $w->suppress_errors = (bool) $in['suppress_errors'];
                }
                if (isset($in['server_info'])) {
                    $w->wprs_server_info = hex2bin($in['server_info']);
                }
                if (isset($in['connected'])) {
                    $w->wprs_set_connected((bool) $in['connected']);
                }
                if (array_key_exists('last_query', $in) && null !== $in['last_query']) {
                    $w->last_query = hex2bin($in['last_query']);
                }
                if (isset($in['field_types']) && is_array($in['field_types'])) {
                    $ft = [];
                    foreach ($in['field_types'] as $k => $v) {
                        $ft[$k] = hex2bin($v);
                    }
                    $w->field_types = $ft;
                }
                if (!empty($in['extra_tables'])) {
                    foreach ($in['extra_tables'] as $t) {
                        $w->tables[] = $t;
                    }
                }
                return $w;
            };
            $table_props = static function (WprsWpdbProbe $w): array {
                $names = array_merge($w->global_tables, $w->tables, $w->old_tables);
                $out = [];
                foreach ($names as $t) {
                    if (isset($w->$t)) {
                        $out[$t] = bin2hex((string) $w->$t);
                    }
                }
                ksort($out);
                return $out;
            };

            switch ($function) {
                case 'wpdb::get_table_from_query':
                    $r = $make()->call_get_table_from_query(hex2bin($in['query']));
                    return false === $r ? false : bin2hex($r);
                case 'wpdb::get_charset_collate':
                    return bin2hex($make()->get_charset_collate());
                case 'wpdb::init_charset':
                    $w = $make();
                    $w->init_charset();
                    return [
                        'charset' => null === $w->charset ? null : bin2hex($w->charset),
                        'collate' => null === $w->collate ? null : bin2hex($w->collate),
                    ];
                case 'wpdb::get_blog_prefix':
                    return bin2hex((string) $make()->get_blog_prefix($in['arg_blog_id']));
                case 'wpdb::tables':
                    $r = $make()->tables($in['scope'], (bool) $in['use_prefix'], (int) $in['arg_blog_id']);
                    if (!$in['use_prefix'] || empty($r)) {
                        return ['kind' => 'list', 'items' => array_values($r)];
                    }
                    $entries = [];
                    foreach ($r as $k => $v) {
                        $entries[] = [(string) $k, bin2hex((string) $v)];
                    }
                    return ['kind' => 'map', 'items' => $entries];
                case 'wpdb::set_prefix':
                    $w = $make();
                    $r = $w->set_prefix(hex2bin($in['new_prefix']), (bool) $in['set_table_names']);
                    $res = is_wp_error($r)
                        ? ['error' => ['code' => $r->get_error_code(), 'message' => $r->get_error_message()]]
                        : ['ok' => bin2hex((string) $r)];
                    return [
                        'result' => $res,
                        'base_prefix' => null === $w->base_prefix ? null : bin2hex((string) $w->base_prefix),
                        'prefix' => bin2hex((string) $w->prefix),
                        'tables' => (object) $table_props($w),
                    ];
                case 'wpdb::set_blog_id':
                    $w = $make();
                    $old = $w->set_blog_id((int) $in['new_blog_id'], (int) $in['network_id']);
                    return [
                        'old' => $old,
                        'blogid' => $w->blogid,
                        'siteid' => $w->siteid,
                        'prefix' => bin2hex((string) $w->prefix),
                        'tables' => (object) $table_props($w),
                    ];
                case 'wpdb::_escape':
                    $w = $make();
                    $ph = $w->placeholder_escape();
                    $res = $w->_escape($val_in($in['data']));
                    return $val_out($norm_ph($res, $ph));
                case 'wpdb::escape':
                    $w = $make();
                    return $val_out($w->escape($val_in($in['data'])));
                case 'wpdb::escape_by_ref':
                    $w = $make();
                    $ph = $w->placeholder_escape();
                    $d = $val_in($in['data']);
                    $w->escape_by_ref($d);
                    return $val_out($norm_ph($d, $ph));
                case 'wpdb::show_errors':
                    $w = $make();
                    $out = [];
                    foreach ($in['steps'] as $s) {
                        $prev = null === $s ? $w->show_errors() : $w->show_errors((bool) $s);
                        $out[] = [$prev, $w->show_errors];
                    }
                    return $out;
                case 'wpdb::hide_errors':
                    $w = $make();
                    $out = [];
                    foreach ($in['steps'] as $op) {
                        $prev = 'hide' === $op ? $w->hide_errors() : $w->show_errors(true);
                        $out[] = [$prev, $w->show_errors];
                    }
                    return $out;
                case 'wpdb::suppress_errors':
                    $w = $make();
                    $out = [];
                    foreach ($in['steps'] as $s) {
                        $prev = null === $s ? $w->suppress_errors() : $w->suppress_errors((bool) $s);
                        $out[] = [$prev, $w->suppress_errors];
                    }
                    return $out;
                case 'wpdb::flush':
                    $w = $make();
                    $w->last_result = [1, 2];
                    $w->__set('col_info', ['id']);
                    $w->last_query = 'SELECT 1';
                    $w->rows_affected = (int) $in['rows_affected'];
                    $w->num_rows = (int) $in['num_rows'];
                    $w->last_error = hex2bin($in['last_error']);
                    $w->num_queries = (int) $in['num_queries'];
                    $w->insert_id = (int) $in['insert_id'];
                    $w->flush();
                    return [
                        'last_result_len' => count($w->last_result),
                        'col_info_null' => !$w->__isset('col_info'),
                        'last_query_null' => null === $w->last_query,
                        'rows_affected' => $w->rows_affected,
                        'num_rows' => $w->num_rows,
                        'last_error' => bin2hex($w->last_error),
                        'num_queries' => $w->num_queries,
                        'insert_id' => $w->insert_id,
                    ];
                case 'wpdb::print_error':
                    $w = $make();
                    $saved_ez = $GLOBALS['EZSQL_ERROR'] ?? null;
                    $GLOBALS['EZSQL_ERROR'] = [];
                    $old_log = ini_set('error_log', '/dev/null');
                    ob_start();
                    try {
                        $res = $w->print_error(hex2bin($in['error']));
                        $printed = ob_get_clean();
                        $logged = array_map(static fn($e) => [
                            'query' => null === $e['query'] ? null : bin2hex((string) $e['query']),
                            'error_str' => bin2hex((string) $e['error_str']),
                        ], $GLOBALS['EZSQL_ERROR']);
                    } finally {
                        if (ob_get_level() > 0 && !isset($printed)) {
                            ob_end_clean();
                        }
                        if (false !== $old_log) {
                            ini_set('error_log', $old_log);
                        }
                        $GLOBALS['EZSQL_ERROR'] = $saved_ez;
                    }
                    return [
                        'result' => $res,
                        'output' => bin2hex($printed),
                        'logged' => $logged,
                    ];
                case 'wpdb::bail':
                    $w = $make();
                    $handler = static fn() => static function ($msg) {
                        throw new WprsBailDieException((string) $msg);
                    };
                    add_filter('wp_die_handler', $handler, 999);
                    try {
                        $ret = $w->bail(hex2bin($in['message']), (string) $in['code']);
                        $err = is_wp_error($w->error)
                            ? ['code' => $w->error->get_error_code(), 'message' => bin2hex($w->error->get_error_message())]
                            : null;
                        return ['died' => false, 'return' => $ret, 'error' => $err];
                    } catch (WprsBailDieException $e) {
                        return ['died' => true, 'message' => bin2hex($e->getMessage())];
                    } finally {
                        remove_filter('wp_die_handler', $handler, 999);
                    }
                case 'wpdb::placeholder_escape':
                    $w = $make();
                    $saved_filters = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
                    try {
                        $GLOBALS['wp_filter'] = [];
                        $first = $w->placeholder_escape();
                        $same = true;
                        for ($i = 1; $i < (int) $in['calls']; $i++) {
                            if ($w->placeholder_escape() !== $first) {
                                $same = false;
                            }
                        }
                        $valid = (bool) preg_match('/^\{[0-9a-f]{64}\}$/', $first);
                        $prio = has_filter('query', [$w, 'remove_placeholder_escape']);
                        return [
                            'valid_format' => $valid,
                            'stable' => $same,
                            'filter_priority' => false === $prio ? null : $prio,
                        ];
                    } finally {
                        $GLOBALS['wp_filter'] = $saved_filters;
                    }
                case 'wpdb::remove_placeholder_escape':
                    $w = $make();
                    $ph = $w->placeholder_escape();
                    $q = str_replace('<PH>', $ph, hex2bin($in['query']));
                    return bin2hex($w->remove_placeholder_escape($q));
                case 'wpdb::process_field_formats':
                    $w = $make();
                    return $val_out($w->call_process_field_formats($val_in($in['data']), $val_in($in['format'])));
                case 'wpdb::has_cap':
                    return $make()->has_cap(hex2bin($in['cap']));
                case 'wpdb::supports_collation':
                    return $make()->supports_collation();
                case 'wpdb::db_version':
                    return bin2hex((string) $make()->db_version());
                case 'wpdb::check_database_version':
                    $saved_req = $GLOBALS['required_mysql_version'] ?? null;
                    $GLOBALS['required_mysql_version'] = hex2bin($in['required']);
                    try {
                        $r = $make()->check_database_version();
                        return is_wp_error($r)
                            ? ['error' => ['code' => $r->get_error_code(), 'message' => $r->get_error_message()]]
                            : null;
                    } finally {
                        $GLOBALS['required_mysql_version'] = $saved_req;
                    }
                case 'wpdb::timer_start':
                    $w = $make();
                    $w->time_start = $in['initial'];
                    $ret = $w->timer_start();
                    return ['return' => $ret, 'is_positive_float' => is_float($w->time_start) && $w->time_start > 0.0];
                case 'wpdb::timer_stop':
                    $w = $make();
                    $w->time_start = microtime(true) - (float) $in['delta'];
                    return (int) round($w->timer_stop());
                case 'wpdb::log_query':
                    $w = $make();
                    $w->queries = [];
                    $cb = null;
                    if (null !== $in['filter_tag']) {
                        $tag = $in['filter_tag'];
                        $cb = static function ($data, $q) use ($tag) {
                            if (!is_array($data)) {
                                $data = [];
                            }
                            $data['tag'] = $tag;
                            $data['qlen'] = strlen((string) $q);
                            return $data;
                        };
                        add_filter('log_query_custom_data', $cb, 10, 5);
                    }
                    try {
                        foreach ($in['entries'] as $e) {
                            $w->log_query(hex2bin($e['query']), (float) $e['time'], hex2bin($e['callstack']), (float) $e['start'], $val_in($e['data']));
                        }
                    } finally {
                        if (null !== $cb) {
                            remove_filter('log_query_custom_data', $cb, 10);
                        }
                    }
                    return array_map(static fn($q) => [
                        bin2hex((string) $q[0]),
                        $q[1],
                        bin2hex((string) $q[2]),
                        $q[3],
                        $val_out($q[4]),
                    ], $w->queries);
                case 'wpdb::__get':
                case 'wpdb::__set':
                case 'wpdb::__isset':
                case 'wpdb::__unset':
                    $w = $make();
                    $out = [];
                    foreach ($in['ops'] as $op) {
                        $name = $op['name'];
                        if ('get' === $op['op']) {
                            $out[] = $val_out(@$w->$name);
                        } elseif ('set' === $op['op']) {
                            $w->$name = $val_in($op['value']);
                            $out[] = null;
                        } elseif ('isset' === $op['op']) {
                            $out[] = isset($w->$name);
                        } elseif ('unset' === $op['op']) {
                            unset($w->$name);
                            $out[] = null;
                        }
                    }
                    return $out;
                case 'wpdb::strip_invalid_text':
                    $w = $make();
                    $data = [];
                    foreach ($in['fields'] as $f) {
                        $entry = [
                            'value' => $val_in($f['value']),
                            'charset' => false === $f['charset'] ? false : hex2bin($f['charset']),
                            'length' => $f['length'],
                        ];
                        if (array_key_exists('ascii', $f)) {
                            $entry['ascii'] = $f['ascii'];
                        }
                        $data[$f['name']] = $entry;
                    }
                    $r = $w->call_strip_invalid_text($data);
                    if (is_wp_error($r)) {
                        return ['error' => ['code' => $r->get_error_code(), 'message' => $r->get_error_message()]];
                    }
                    $items = [];
                    foreach ($r as $k => $v) {
                        $items[] = [$k, $val_out($v['value'])];
                    }
                    return ['ok' => $items];
                case 'wpdb::get_caller':
                    $fn = $in['outer'];
                    return bin2hex($fn((bool) $in['via_wpdb']));
            }
            return null;
        })(),
        'wpdb::get_table_charset',
        'wpdb::get_col_charset',
        'wpdb::get_col_length',
        'wpdb::process_field_charsets',
        'wpdb::process_field_lengths',
        'wpdb::process_fields',
        'wpdb::check_safe_collation',
        'wpdb::strip_invalid_text_from_query',
        'wpdb::strip_invalid_text_for_column',
        'wpdb::get_var',
        'wpdb::get_row',
        'wpdb::get_col',
        'wpdb::get_results',
        'wpdb::insert',
        'wpdb::replace',
        'wpdb::_insert_replace_helper',
        'wpdb::update',
        'wpdb::delete',
        'wpdb::query',
        'wpdb::_do_query',
        'wpdb::set_sql_mode',
        'wpdb::set_charset',
        'wpdb::select',
        'wpdb::close',
        'wpdb::db_connect',
        'wpdb::check_connection',
        'wpdb::__construct',
        'wpdb::db_server_info',
        'wpdb::load_col_info',
        'wpdb::get_col_info' => (static function () use ($function, $in) {
            if (!class_exists('WprsWpdbQueryProbe')) {
                eval('
                    class WprsWpdbQueryProbe extends wpdb {
                        public $wprs_server_info = "8.0.35";
                        public $wprs_schema = null;
                        public $wprs_capture_crud = false;
                        public $wprs_recorded_sql = [];
                        public $wprs_crud_affected = 1;
                        public $wprs_crud_insert_id = 0;
                        public function __construct() {}
                        public function wprs_set_dbh($dbh) {
                            $this->dbh = $dbh;
                        }
                        public function wprs_get_dbh() {
                            return $this->dbh;
                        }
                        public function wprs_set_creds($u, $p, $d, $h) {
                            $this->dbuser = $u;
                            $this->dbpassword = $p;
                            $this->dbname = $d;
                            $this->dbhost = $h;
                        }
                        public function wprs_set_retries(int $n) {
                            $this->reconnect_retries = $n;
                        }
                        public function db_server_info() {
                            return $this->wprs_server_info;
                        }
                        public function get_results($query = null, $output = OBJECT) {
                            if (null !== $this->wprs_schema && is_string($query) && preg_match("/^SHOW FULL COLUMNS FROM\s+`?([^`]+)`?/i", $query, $m)) {
                                $key = strtolower(str_replace("`.`", ".", $m[1]));
                                if (!isset($this->wprs_schema[$key])) {
                                    return [];
                                }
                                $rows = [];
                                foreach ($this->wprs_schema[$key] as $c) {
                                    $o = new stdClass();
                                    $o->Field = $c["Field"];
                                    $o->Type = $c["Type"];
                                    $o->Collation = $c["Collation"];
                                    $rows[] = $o;
                                }
                                return $rows;
                            }
                            return parent::get_results($query, $output);
                        }
                        public function query($query) {
                            if ($this->wprs_capture_crud) {
                                $this->wprs_recorded_sql[] = $query;
                                if (preg_match("/^\s*(insert|replace)\s/i", (string) $query)) {
                                    $this->insert_id = $this->wprs_crud_insert_id;
                                }
                                return $this->wprs_crud_affected;
                            }
                            return parent::query($query);
                        }
                        public function call_get_table_charset($t) { return $this->get_table_charset($t); }
                        public function call_process_field_formats($d, $f) { return $this->process_field_formats($d, $f); }
                        public function call_process_field_charsets($d, $t) { return $this->process_field_charsets($d, $t); }
                        public function call_process_field_lengths($d, $t) { return $this->process_field_lengths($d, $t); }
                        public function call_process_fields($t, $d, $f) { return $this->process_fields($t, $d, $f); }
                        public function call_check_safe_collation($q) { return $this->check_safe_collation($q); }
                        public function call_strip_invalid_text_from_query($q) { return $this->strip_invalid_text_from_query($q); }
                        public function call_load_col_info() { $this->load_col_info(); }
                    }
                ');
            }
            $val_in = null;
            $val_in = static function ($v) use (&$val_in) {
                if (is_array($v)) {
                    if (array_key_exists('__hex', $v) && count($v) === 1) {
                        return hex2bin($v['__hex']);
                    }
                    if (array_key_exists('__assoc', $v) && count($v) === 1) {
                        $out = [];
                        foreach ($v['__assoc'] as [$k, $item]) {
                            $key = (is_array($k) && array_key_exists('__hex', $k)) ? hex2bin($k['__hex']) : $k;
                            $out[$key] = $val_in($item);
                        }
                        return $out;
                    }
                    return array_map($val_in, $v);
                }
                return $v;
            };
            $val_out = null;
            $val_out = static function ($v) use (&$val_out) {
                if (is_object($v)) {
                    $v = get_object_vars($v);
                }
                if (is_string($v)) {
                    return ['__hex' => bin2hex($v)];
                }
                if (is_array($v)) {
                    $entries = [];
                    foreach ($v as $k => $item) {
                        $kj = is_int($k) ? $k : ['__hex' => bin2hex((string) $k)];
                        $entries[] = [$kj, $val_out($item)];
                    }
                    return ['__assoc' => $entries];
                }
                return $v;
            };
            $make = static function () use ($in): WprsWpdbQueryProbe {
                $w = new WprsWpdbQueryProbe();
                $w->is_mysql = isset($in['is_mysql']) ? (bool) $in['is_mysql'] : true;
                $w->ready = isset($in['ready']) ? (bool) $in['ready'] : true;
                $w->suppress_errors = isset($in['suppress_errors']) ? (bool) $in['suppress_errors'] : true;
                $connected = isset($in['connected']) ? (bool) $in['connected'] : true;
                $w->wprs_set_dbh($connected ? $GLOBALS['wpdb']->dbh : null);
                if (isset($in['schema']) && is_array($in['schema'])) {
                    $s = [];
                    foreach ($in['schema'] as $k => $cols) {
                        $s[strtolower($k)] = $cols;
                    }
                    $w->wprs_schema = $s;
                }
                if (array_key_exists('charset', $in) && null !== $in['charset']) {
                    $w->charset = hex2bin($in['charset']);
                }
                if (array_key_exists('collate', $in) && null !== $in['collate']) {
                    $w->collate = hex2bin($in['collate']);
                }
                if (array_key_exists('server_info', $in) && null !== $in['server_info']) {
                    $w->wprs_server_info = hex2bin($in['server_info']);
                }
                if (isset($in['field_types']) && is_array($in['field_types'])) {
                    $ft = [];
                    foreach ($in['field_types'] as $k => $v) {
                        $ft[$k] = hex2bin($v);
                    }
                    $w->field_types = $ft;
                }
                return $w;
            };
            $charset_out = static function ($r) {
                if (is_wp_error($r)) {
                    return ['error' => ['code' => $r->get_error_code(), 'message' => $r->get_error_message()]];
                }
                return ['charset' => false === $r ? false : bin2hex((string) $r)];
            };
            $make_rows = static function ($rows_in) {
                $out = [];
                foreach ($rows_in as $r) {
                    $o = new stdClass();
                    foreach ($r as [$col, $v]) {
                        $o->$col = null === $v ? null : hex2bin($v);
                    }
                    $out[] = $o;
                }
                return $out;
            };

            switch ($function) {
                case 'wpdb::get_table_charset':
                    $w = $make();
                    $cb = null;
                    if (array_key_exists('pre_filter', $in) && null !== $in['pre_filter']) {
                        $pv = $val_in($in['pre_filter']);
                        $cb = static fn() => $pv;
                        add_filter('pre_get_table_charset', $cb, 10, 2);
                    }
                    try {
                        return $charset_out($w->call_get_table_charset($in['table']));
                    } finally {
                        if (null !== $cb) {
                            remove_filter('pre_get_table_charset', $cb, 10);
                        }
                    }
                case 'wpdb::get_col_charset':
                    $w = $make();
                    $cb = null;
                    if (array_key_exists('pre_filter', $in) && null !== $in['pre_filter']) {
                        $pv = $val_in($in['pre_filter']);
                        $cb = static fn() => $pv;
                        add_filter('pre_get_col_charset', $cb, 10, 3);
                    }
                    try {
                        return $charset_out($w->get_col_charset($in['table'], $in['column']));
                    } finally {
                        if (null !== $cb) {
                            remove_filter('pre_get_col_charset', $cb, 10);
                        }
                    }
                case 'wpdb::get_col_length':
                    $r = $make()->get_col_length($in['table'], $in['column']);
                    if (is_wp_error($r)) {
                        return ['error' => ['code' => $r->get_error_code(), 'message' => $r->get_error_message()]];
                    }
                    return $r;
                case 'wpdb::process_field_charsets':
                    $w = $make();
                    $f = $w->call_process_field_formats($val_in($in['data']), $val_in($in['format']));
                    $r = $w->call_process_field_charsets($f, $in['table']);
                    return false === $r ? false : $val_out($r);
                case 'wpdb::process_field_lengths':
                    $w = $make();
                    $f = $w->call_process_field_formats($val_in($in['data']), $val_in($in['format']));
                    $c = $w->call_process_field_charsets($f, $in['table']);
                    if (false === $c) {
                        return false;
                    }
                    $r = $w->call_process_field_lengths($c, $in['table']);
                    return false === $r ? false : $val_out($r);
                case 'wpdb::process_fields':
                    $w = $make();
                    $r = $w->call_process_fields($in['table'], $val_in($in['data']), $val_in($in['format']));
                    if (false === $r) {
                        return ['ok' => false, 'last_error' => bin2hex($w->last_error)];
                    }
                    $items = [];
                    foreach ($r as $k => $v) {
                        $items[] = [
                            (string) $k,
                            $val_out($v['value']),
                            bin2hex((string) $v['format']),
                            false === $v['charset'] ? null : bin2hex((string) $v['charset']),
                        ];
                    }
                    return ['ok' => $items, 'last_error' => bin2hex($w->last_error)];
                case 'wpdb::check_safe_collation':
                    return $make()->call_check_safe_collation(hex2bin($in['query']));
                case 'wpdb::strip_invalid_text_from_query':
                    $r = $make()->call_strip_invalid_text_from_query(hex2bin($in['query']));
                    if (is_wp_error($r)) {
                        return ['error' => ['code' => $r->get_error_code(), 'message' => $r->get_error_message()]];
                    }
                    return ['ok' => bin2hex((string) $r)];
                case 'wpdb::strip_invalid_text_for_column':
                    $r = $make()->strip_invalid_text_for_column($in['table'], $in['column'], $val_in($in['value']));
                    if (is_wp_error($r)) {
                        return ['error' => ['code' => $r->get_error_code(), 'message' => $r->get_error_message()]];
                    }
                    return ['ok' => $val_out($r)];
                case 'wpdb::get_var':
                    $w = $make();
                    $w->last_result = $make_rows($in['rows']);
                    $q = null === $in['query'] ? null : hex2bin($in['query']);
                    $r = $w->get_var($q, (int) $in['x'], (int) $in['y']);
                    return null === $r ? null : bin2hex((string) $r);
                case 'wpdb::get_row':
                    $w = $make();
                    $q = null === $in['query'] ? null : hex2bin($in['query']);
                    $r = $w->get_row($q, $in['output'], (int) $in['y']);
                    return null === $r ? null : $val_out($r);
                case 'wpdb::get_col':
                    $w = $make();
                    $w->last_result = $make_rows($in['rows']);
                    $q = null === $in['query'] ? null : hex2bin($in['query']);
                    $r = $w->get_col($q, (int) $in['x']);
                    return array_map(static fn($v) => null === $v ? null : bin2hex((string) $v), $r);
                case 'wpdb::get_results':
                    $w = $make();
                    $q = null === $in['query'] ? null : hex2bin($in['query']);
                    $r = $w->get_results($q, $in['output']);
                    return null === $r ? null : $val_out($r);
                case 'wpdb::insert':
                case 'wpdb::replace':
                case 'wpdb::_insert_replace_helper':
                case 'wpdb::update':
                case 'wpdb::delete':
                    $w = $make();
                    $w->wprs_capture_crud = true;
                    $w->wprs_crud_affected = (int) $in['affected'];
                    $w->wprs_crud_insert_id = (int) $in['ret_insert_id'];
                    if ('wpdb::insert' === $function) {
                        $r = $w->insert($in['table'], $val_in($in['data']), $val_in($in['format']));
                    } elseif ('wpdb::replace' === $function) {
                        $r = $w->replace($in['table'], $val_in($in['data']), $val_in($in['format']));
                    } elseif ('wpdb::_insert_replace_helper' === $function) {
                        $r = $w->_insert_replace_helper($in['table'], $val_in($in['data']), $val_in($in['format']), $in['type']);
                    } elseif ('wpdb::update' === $function) {
                        $r = $w->update($in['table'], $val_in($in['data']), $val_in($in['where']), $val_in($in['format']), $val_in($in['where_format']));
                    } else {
                        $r = $w->delete($in['table'], $val_in($in['where']), $val_in($in['where_format']));
                    }
                    $ph = $w->placeholder_escape();
                    $sql = empty($w->wprs_recorded_sql) ? null : bin2hex(str_replace($ph, '<PH>', end($w->wprs_recorded_sql)));
                    return [
                        'result' => $r,
                        'sql' => $sql,
                        'insert_id' => $w->insert_id,
                        'last_error' => bin2hex($w->last_error),
                    ];
                case 'wpdb::query':
                    $w = $make();
                    $cb = null;
                    if (isset($in['query_filter']) && null !== $in['query_filter']) {
                        $rep = hex2bin($in['query_filter']);
                        $cb = static fn() => $rep;
                        add_filter('query', $cb, 10, 1);
                    }
                    try {
                        $r = $w->query(hex2bin($in['query']));
                    } finally {
                        if (null !== $cb) {
                            remove_filter('query', $cb, 10);
                        }
                    }
                    return [
                        'result' => $r,
                        'num_rows' => $w->num_rows,
                        'rows_affected' => $w->rows_affected,
                        'insert_id' => $w->insert_id,
                        'num_queries' => $w->num_queries,
                        'last_error' => bin2hex($w->last_error),
                    ];
                case 'wpdb::_do_query':
                    $w = $make();
                    $m = new ReflectionMethod('wpdb', '_do_query');
                    $m->setAccessible(true);
                    $m->invoke($w, hex2bin($in['query']));
                    return [
                        'num_queries' => $w->num_queries,
                        'logged_count' => is_array($w->queries) ? count($w->queries) : 0,
                        'executed' => (bool) $in['connected'],
                    ];
                case 'wpdb::set_sql_mode':
                    $w = $make();
                    $orig_res = mysqli_query($GLOBALS['wpdb']->dbh, 'SELECT @@SESSION.sql_mode');
                    $orig_row = $orig_res ? mysqli_fetch_row($orig_res) : [''];
                    $orig_mode = (string) ($orig_row[0] ?? '');
                    $cb = null;
                    if (isset($in['add_incompatible']) && null !== $in['add_incompatible']) {
                        $extra = $in['add_incompatible'];
                        $cb = static function ($modes) use ($extra) {
                            $modes[] = $extra;
                            return $modes;
                        };
                        add_filter('incompatible_sql_modes', $cb, 10, 1);
                    }
                    try {
                        $w->set_sql_mode($in['modes']);
                        $cur_res = mysqli_query($GLOBALS['wpdb']->dbh, 'SELECT @@SESSION.sql_mode');
                        $cur_row = $cur_res ? mysqli_fetch_row($cur_res) : [''];
                        $cur_str = (string) ($cur_row[0] ?? '');
                        $parts = array_values(array_filter(explode(',', $cur_str), static fn($x) => '' !== $x));
                        sort($parts);
                        return $parts;
                    } finally {
                        if (null !== $cb) {
                            remove_filter('incompatible_sql_modes', $cb, 10);
                        }
                        mysqli_query($GLOBALS['wpdb']->dbh, "SET SESSION sql_mode='" . mysqli_real_escape_string($GLOBALS['wpdb']->dbh, $orig_mode) . "'");
                    }
                case 'wpdb::set_charset':
                    $w = $make();
                    $dbh = $GLOBALS['wpdb']->dbh;
                    mysqli_query($dbh, "SET NAMES 'utf8mb4' COLLATE 'utf8mb4_0900_ai_ci'");
                    try {
                        $cs = null === $in['arg_charset'] ? null : hex2bin($in['arg_charset']);
                        $co = null === $in['arg_collate'] ? null : hex2bin($in['arg_collate']);
                        $w->set_charset($dbh, $cs, $co);
                        $r = mysqli_query($dbh, 'SELECT @@character_set_connection, @@collation_connection');
                        $row = mysqli_fetch_row($r);
                        $eff_cs = $cs ?? ($w->charset ?? '');
                        $applied = $w->has_cap('collation') && !empty($eff_cs);
                        return [
                            'applied' => $applied,
                            'charset' => bin2hex((string) $row[0]),
                            'collate' => bin2hex((string) $row[1]),
                        ];
                    } finally {
                        mysqli_query($dbh, "SET NAMES 'utf8mb4'");
                    }
                case 'wpdb::select':
                    $w = $make();
                    $w->show_errors = false;
                    $w->wprs_set_creds(hex2bin($in['dbuser']), '', '', '');
                    $saved_actions = $GLOBALS['wp_actions'];
                    if (!empty($in['after_template_redirect'])) {
                        $GLOBALS['wp_actions']['template_redirect'] = 1;
                    } else {
                        unset($GLOBALS['wp_actions']['template_redirect']);
                    }
                    try {
                        $dbname = !empty($in['ok']) ? DB_NAME : hex2bin($in['dbname']);
                        $w->select($dbname, $GLOBALS['wpdb']->dbh);
                        $err = is_wp_error($w->error)
                            ? ['code' => $w->error->get_error_code(), 'message' => bin2hex($w->error->get_error_message())]
                            : null;
                        return ['ready' => $w->ready, 'error' => $err];
                    } finally {
                        mysqli_select_db($GLOBALS['wpdb']->dbh, DB_NAME);
                        $GLOBALS['wp_actions'] = $saved_actions;
                    }
                case 'wpdb::close':
                    if (!empty($in['connected'])) {
                        $w = new wpdb(DB_USER, DB_PASSWORD, DB_NAME, DB_HOST);
                    } else {
                        $w = $make();
                        $w->wprs_set_dbh(null);
                    }
                    $first = $w->close();
                    $second = $w->close();
                    return [
                        'first' => $first,
                        'second' => $second,
                        'ready' => $w->ready,
                        'has_connected' => (bool) $w->__get('has_connected'),
                    ];
                case 'wpdb::db_connect':
                    $w = $make();
                    $w->show_errors = false;
                    if (!empty($in['ok'])) {
                        $w->wprs_set_creds(DB_USER, DB_PASSWORD, DB_NAME, DB_HOST);
                    } else {
                        $w->wprs_set_creds(hex2bin($in['dbuser']), hex2bin($in['dbpassword']), hex2bin($in['dbname']), hex2bin($in['dbhost']));
                    }
                    $w->wprs_set_dbh(null);
                    $w->ready = false;
                    $ret = $w->db_connect((bool) $in['allow_bail']);
                    $err = is_wp_error($w->error)
                        ? ['code' => $w->error->get_error_code(), 'message' => bin2hex($w->error->get_error_message())]
                        : null;
                    $res = [
                        'return' => $ret,
                        'is_mysql' => $w->is_mysql,
                        'ready' => $w->ready,
                        'error' => $err,
                    ];
                    if ($w->wprs_get_dbh() instanceof mysqli) {
                        $w->close();
                    }
                    return $res;
                case 'wpdb::check_connection':
                    $w = $make();
                    $w->show_errors = false;
                    $w->wprs_set_retries((int) $in['retries']);
                    $w->wprs_set_creds('', '', '', hex2bin($in['dbhost']));
                    if (empty($in['ping_ok'])) {
                        $w->wprs_set_dbh(null);
                    }
                    $saved_actions = $GLOBALS['wp_actions'];
                    if (!empty($in['after_template_redirect'])) {
                        $GLOBALS['wp_actions']['template_redirect'] = 1;
                    } else {
                        unset($GLOBALS['wp_actions']['template_redirect']);
                    }
                    try {
                        $ret = $w->check_connection((bool) $in['allow_bail']);
                        return ['return' => $ret, 'ready' => $w->ready];
                    } finally {
                        $GLOBALS['wp_actions'] = $saved_actions;
                    }
                case 'wpdb::__construct':
                    $w = new wpdb(DB_USER, DB_PASSWORD, DB_NAME, DB_HOST);
                    $res = [
                        'dbuser' => bin2hex('real_user'),
                        'dbname' => bin2hex('real_db'),
                        'dbhost' => bin2hex('real_host'),
                        'ready' => $w->ready,
                        'is_mysql' => $w->is_mysql,
                        'show_errors' => $w->show_errors,
                    ];
                    $w->close();
                    return $res;
                case 'wpdb::db_server_info':
                    $info = $GLOBALS['wpdb']->db_server_info();
                    $ver = $GLOBALS['wpdb']->db_version();
                    return ['non_empty' => is_string($info) && '' !== $info, 'has_version' => is_string($ver) && '' !== $ver];
                case 'wpdb::load_col_info':
                    $w = $make();
                    $w->query(hex2bin($in['query']));
                    $w->call_load_col_info();
                    $ci = $w->__get('col_info');
                    $names = is_array($ci) ? array_map(static fn($c) => $c->name, $ci) : [];
                    return ['count' => count($names), 'names' => $names];
                case 'wpdb::get_col_info':
                    $w = $make();
                    $w->query(hex2bin($in['query']));
                    $r = $w->get_col_info($in['info_type'], (int) $in['offset']);
                    if (null === $r) {
                        return null;
                    }
                    if (is_array($r)) {
                        return array_map($val_out, $r);
                    }
                    return $val_out($r);
            }
            return null;
        })(),
        'WP_User::__construct',
        'WP_User::__set',
        'WP_User::__unset',
        'WP_User::__call',
        'WP_User::_init_caps',
        'WP_User::for_blog',
        'WP_User::for_site',
        'WP_User::get_caps_data',
        'WP_User::get_site_id',
        'WP_User::level_reduction',
        'WP_Rewrite::__construct',
        'WP_Rewrite::iis7_url_rewrite_rules',
        'WP_Rewrite::set_permalink_structure',
        'WP_Rewrite::set_category_base',
        'WP_Rewrite::set_tag_base',
        'WP_Rewrite::refresh_rewrite_rules',
        'WP_Rewrite::page_uri_index' => (static function () use ($function, $in) {
            $val_in = null;
            $val_in = static function ($v) use (&$val_in) {
                if (is_array($v)) {
                    if (array_key_exists('__hex', $v) && count($v) === 1) {
                        return hex2bin($v['__hex']);
                    }
                    if (array_key_exists('__assoc', $v) && count($v) === 1) {
                        $out = [];
                        foreach ($v['__assoc'] as [$k, $item]) {
                            $key = (is_array($k) && array_key_exists('__hex', $k)) ? hex2bin($k['__hex']) : $k;
                            $out[$key] = $val_in($item);
                        }
                        return $out;
                    }
                    return array_map($val_in, $v);
                }
                return $v;
            };
            $val_out = null;
            $val_out = static function ($v) use (&$val_out) {
                if (is_object($v)) {
                    $v = get_object_vars($v);
                }
                if (is_string($v)) {
                    return ['__hex' => bin2hex($v)];
                }
                if (is_array($v)) {
                    $entries = [];
                    foreach ($v as $k => $item) {
                        $kj = is_int($k) ? $k : ['__hex' => bin2hex((string) $k)];
                        $entries[] = [$kj, $val_out($item)];
                    }
                    return ['__assoc' => $entries];
                }
                return $v;
            };

            if (str_starts_with($function, 'WP_User::')) {
                if ('WP_User::level_reduction' === $function) {
                    $u = new WP_User();
                    return $u->level_reduction((int) $in['max'], hex2bin($in['item']));
                }
                $primed_users = [];
                $primed_logins = [];
                $primed_meta = [];
                $meta_by_uid = [];
                foreach ($in['meta'] ?? [] as $m) {
                    $uid = (int) $m['user_id'];
                    $meta_by_uid[$uid][$m['key']][] = maybe_serialize($val_in($m['value']));
                }
                foreach ($in['users'] ?? [] as $u) {
                    $uid = (int) $u['ID'];
                    $obj = new stdClass();
                    $obj->ID = (string) $uid;
                    $obj->user_login = $u['user_login'];
                    if (isset($u['user_email'])) {
                        $obj->user_email = $u['user_email'];
                    }
                    wp_cache_set($uid, $obj, 'users');
                    wp_cache_set($u['user_login'], $uid, 'userlogins');
                    $primed_users[] = $uid;
                    $primed_logins[] = $u['user_login'];
                    wp_cache_set($uid, $meta_by_uid[$uid] ?? [], 'user_meta');
                    $primed_meta[] = $uid;
                }
                $make_id_arg = static function ($spec) use ($val_in) {
                    if (isset($spec['object'])) {
                        $o = new stdClass();
                        foreach ($val_in($spec['object']) as $k => $v) {
                            $o->$k = $v;
                        }
                        return $o;
                    }
                    return $val_in($spec['scalar'] ?? null);
                };
                $snap = static function (WP_User $u) use ($val_out): array {
                    return [
                        'ID' => $u->ID,
                        'site_id' => $u->get_site_id(),
                        'cap_key' => (string) $u->cap_key,
                        'roles' => array_values($u->roles),
                        'caps' => $val_out($u->caps),
                        'has_read' => !empty($u->allcaps['read']),
                        'has_edit_posts' => !empty($u->allcaps['edit_posts']),
                        'data' => $val_out($u->data),
                    ];
                };
                try {
                    $id_arg = $make_id_arg($in['id_arg']);
                    switch ($function) {
                        case 'WP_User::__construct':
                            $u = new WP_User($id_arg, $val_in($in['name']), (int) $in['site_id']);
                            return $snap($u);
                        case 'WP_User::__set':
                        case 'WP_User::__unset':
                            $u = new WP_User($id_arg);
                            foreach ($in['ops'] as $op) {
                                $k = $op['key'];
                                if ('set' === $op['op']) {
                                    $u->$k = $val_in($op['value']);
                                } elseif ('unset' === $op['op']) {
                                    unset($u->$k);
                                }
                            }
                            return $snap($u);
                        case 'WP_User::__call':
                            $u = new WP_User($id_arg);
                            $m = $in['method'];
                            $args = array_map($val_in, $in['args']);
                            $ret = $u->$m(...$args);
                            return ['return' => $val_out($ret), 'user' => $snap($u)];
                        case 'WP_User::_init_caps':
                            $u = new WP_User($id_arg);
                            $u->_init_caps($in['cap_key']);
                            return $snap($u);
                        case 'WP_User::for_blog':
                            $u = new WP_User($id_arg);
                            $u->for_blog((int) $in['arg_blog_id']);
                            return $snap($u);
                        case 'WP_User::for_site':
                            $u = new WP_User($id_arg);
                            $u->for_site((int) $in['arg_site_id']);
                            return $snap($u);
                        case 'WP_User::get_caps_data':
                            $u = new WP_User($id_arg);
                            if (isset($in['cap_key'])) {
                                $u->cap_key = $in['cap_key'];
                            }
                            $rm = new ReflectionMethod('WP_User', 'get_caps_data');
                            $rm->setAccessible(true);
                            return $val_out($rm->invoke($u));
                        case 'WP_User::get_site_id':
                            $u = new WP_User($id_arg, '', (int) $in['site_id']);
                            if (null !== $in['switch_site']) {
                                $u->for_site((int) $in['switch_site']);
                            }
                            return $u->get_site_id();
                    }
                } finally {
                    foreach ($primed_users as $uid) {
                        wp_cache_delete($uid, 'users');
                    }
                    foreach ($primed_logins as $l) {
                        wp_cache_delete($l, 'userlogins');
                    }
                    foreach ($primed_meta as $uid) {
                        wp_cache_delete($uid, 'user_meta');
                    }
                }
            }

            // WP_Rewrite::*
            $saved_filters = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            $saved_actions = $GLOBALS['wp_actions'];
            try {
                if ('WP_Rewrite::__construct' === $function) {
                    $GLOBALS['wp_filter'] = [];
                    $s = hex2bin($in['structure']);
                    add_filter('pre_option_permalink_structure', static fn() => $s);
                    $rw = new WP_Rewrite();
                    return [
                        'permalink_structure' => bin2hex((string) $rw->permalink_structure),
                        'front' => bin2hex((string) $rw->front),
                        'root' => bin2hex((string) $rw->root),
                        'use_trailing_slashes' => (bool) $rw->use_trailing_slashes,
                        'use_verbose_page_rules' => (bool) $rw->use_verbose_page_rules,
                        'using_permalinks' => (bool) $rw->using_permalinks(),
                        'using_index_permalinks' => (bool) $rw->using_index_permalinks(),
                    ];
                }
                if ('WP_Rewrite::iis7_url_rewrite_rules' === $function) {
                    $GLOBALS['wp_filter'] = [];
                    $s = hex2bin($in['structure']);
                    $home = hex2bin($in['home']);
                    add_filter('pre_option_permalink_structure', static fn() => $s);
                    add_filter('pre_option_home', static fn() => $home);
                    if (null !== $in['filter_suffix']) {
                        $suf = hex2bin($in['filter_suffix']);
                        add_filter('iis7_url_rewrite_rules', static fn($r) => $r . $suf);
                    }
                    $rw = new WP_Rewrite();
                    return bin2hex((string) $rw->iis7_url_rewrite_rules((bool) $in['add_parent_tags']));
                }
                if ('WP_Rewrite::set_permalink_structure' === $function) {
                    $GLOBALS['wp_filter'] = [];
                    $opt = hex2bin($in['initial']);
                    $next = hex2bin($in['next']);
                    add_filter('pre_option_permalink_structure', static function () use (&$opt) { return $opt; });
                    add_filter('pre_update_option_permalink_structure', static function ($new, $old) use (&$opt) {
                        $opt = $new;
                        return $old;
                    }, 10, 2);
                    $fired = 0;
                    $hook_args = null;
                    add_action('permalink_structure_changed', static function ($a, $b) use (&$fired, &$hook_args) {
                        $fired++;
                        $hook_args = [bin2hex((string) $a), bin2hex((string) $b)];
                    }, 10, 2);
                    $rw = new WP_Rewrite();
                    $rw->set_permalink_structure($next);
                    return [
                        'option' => bin2hex((string) $opt),
                        'permalink_structure' => bin2hex((string) $rw->permalink_structure),
                        'front' => bin2hex((string) $rw->front),
                        'root' => bin2hex((string) $rw->root),
                        'use_trailing_slashes' => (bool) $rw->use_trailing_slashes,
                        'use_verbose_page_rules' => (bool) $rw->use_verbose_page_rules,
                        'fired' => $fired,
                        'hook_args' => $hook_args,
                    ];
                }
                if ('WP_Rewrite::set_category_base' === $function || 'WP_Rewrite::set_tag_base' === $function) {
                    $GLOBALS['wp_filter'] = [];
                    $opt_name = 'WP_Rewrite::set_category_base' === $function ? 'category_base' : 'tag_base';
                    $s = hex2bin($in['structure']);
                    $opt = hex2bin($in['initial']);
                    $next = hex2bin($in['next']);
                    add_filter('pre_option_permalink_structure', static fn() => $s);
                    add_filter("pre_option_{$opt_name}", static function () use (&$opt) { return $opt; });
                    add_filter("pre_update_option_{$opt_name}", static function ($new, $old) use (&$opt) {
                        $opt = $new;
                        return $old;
                    }, 10, 2);
                    $rw = new WP_Rewrite();
                    $rw->extra_rules = ['sentinel' => 'x'];
                    if ('category_base' === $opt_name) {
                        $rw->set_category_base($next);
                    } else {
                        $rw->set_tag_base($next);
                    }
                    return [
                        'option' => bin2hex((string) $opt),
                        'reinitialized' => empty($rw->extra_rules),
                    ];
                }
                if ('WP_Rewrite::refresh_rewrite_rules' === $function) {
                    $GLOBALS['wp_filter'] = [];
                    $s = hex2bin($in['structure']);
                    $saved_opt = false;
                    add_filter('pre_option_permalink_structure', static fn() => $s);
                    add_filter('pre_update_option_rewrite_rules', static function ($new, $old) use (&$saved_opt) {
                        $saved_opt = true;
                        return $old;
                    }, 10, 2);
                    if (!empty($in['wp_loaded'])) {
                        $GLOBALS['wp_actions']['wp_loaded'] = 1;
                    } else {
                        unset($GLOBALS['wp_actions']['wp_loaded']);
                    }
                    $hard_fired = 0;
                    $allow_hard = (bool) $in['allow_hard'];
                    add_filter('flush_rewrite_rules_hard', static function () use (&$hard_fired, $allow_hard) {
                        $hard_fired++;
                        return $allow_hard;
                    });
                    $dyn_fired = 0;
                    add_filter('wprs_book_rewrite_rules', static function ($r) use (&$dyn_fired) {
                        $dyn_fired++;
                        return $r;
                    });
                    $rw = new WP_Rewrite();
                    $rw->add_rewrite_tag('%wprs_book%', '([^/]+)', 'wprs_book=');
                    $rw->add_permastruct('wprs_book', 'book/%wprs_book%');
                    if (!empty($in['wp_loaded'])) {
                        $rw->flush_rules((bool) $in['hard']);
                    } else {
                        $rm = new ReflectionMethod('WP_Rewrite', 'refresh_rewrite_rules');
                        $rm->setAccessible(true);
                        $rm->invoke($rw);
                    }
                    $deferred = false !== has_action('wp_loaded', [$rw, 'flush_rules']);
                    return [
                        'matches' => bin2hex((string) $rw->matches),
                        'deferred' => $deferred,
                        'saved_option' => $saved_opt,
                        'has_rules' => is_array($rw->rules) && count($rw->rules) > 0,
                        'dyn_filter_fired' => $dyn_fired,
                        'hard_filter_fired' => $hard_fired,
                        'hard_allowed' => !empty($in['wp_loaded']) && !empty($in['hard']) && $allow_hard,
                    ];
                }
                if ('WP_Rewrite::page_uri_index' === $function) {
                    global $wpdb;
                    $wpdb->query('START TRANSACTION');
                    try {
                        $wpdb->query("DELETE FROM {$wpdb->posts} WHERE post_type IN ('page', 'attachment')");
                        foreach ($in['rows'] as $row) {
                            $wpdb->insert($wpdb->posts, [
                                'ID' => (int) $row['ID'],
                                'post_author' => 1,
                                'post_date' => '2024-01-01 00:00:00',
                                'post_date_gmt' => '2024-01-01 00:00:00',
                                'post_content' => '',
                                'post_title' => 'T',
                                'post_excerpt' => '',
                                'post_status' => $row['post_status'],
                                'comment_status' => 'closed',
                                'ping_status' => 'closed',
                                'post_password' => '',
                                'post_name' => hex2bin($row['post_name']),
                                'to_ping' => '',
                                'pinged' => '',
                                'post_modified' => '2024-01-01 00:00:00',
                                'post_modified_gmt' => '2024-01-01 00:00:00',
                                'post_content_filtered' => '',
                                'post_parent' => (int) $row['post_parent'],
                                'guid' => '',
                                'menu_order' => 0,
                                'post_type' => $row['post_type'],
                                'post_mime_type' => '',
                                'comment_count' => 0,
                            ]);
                        }
                        wp_cache_flush();
                        $rw = new WP_Rewrite();
                        [$page_uris, $attach_uris] = $rw->page_uri_index();
                        $p_out = [];
                        foreach ($page_uris as $u => $id) {
                            $p_out[] = [bin2hex((string) $u), (int) $id];
                        }
                        $a_out = [];
                        foreach ($attach_uris as $u => $id) {
                            $a_out[] = [bin2hex((string) $u), (int) $id];
                        }
                        return [$p_out, $a_out];
                    } finally {
                        $wpdb->query('ROLLBACK');
                        wp_cache_flush();
                    }
                }
            } finally {
                $GLOBALS['wp_filter'] = $saved_filters;
                $GLOBALS['wp_actions'] = $saved_actions;
            }
            return null;
        })(),
        'register_post_type', 'unregister_post_type' => wprs_pt_run($in, static function () use ($in) {
            $counts = ['registered' => 0, 'dynamic' => 0, 'unregistered' => 0];
            add_action('registered_post_type', function () use (&$counts) { $counts['registered']++; }, 10, 2);
            add_action('unregistered_post_type', function () use (&$counts) { $counts['unregistered']++; }, 10, 1);
            if (null !== $in['args_filter']) {
                $extra = wprs_value_in($in['args_filter']);
                add_filter('register_post_type_args', static fn($a) => array_merge($a, $extra));
            }
            if (null !== $in['dyn_filter']) {
                $extra = wprs_value_in($in['dyn_filter']);
                add_filter('register_' . sanitize_key(hex2bin($in['steps'][0]['name'])) . '_post_type_args', static fn($a) => array_merge($a, $extra));
            }
            $results = [];
            $names = [];
            foreach ($in['steps'] as $step) {
                $name = hex2bin($step['name']);
                $names[] = sanitize_key($name);
                if ('unregister' === $step['op']) {
                    $res = unregister_post_type($name);
                    $results[] = is_wp_error($res) ? wprs_pt_error($res) : ['ok' => $res];
                    continue;
                }
                add_action('registered_post_type_' . sanitize_key($name), function () use (&$counts) { $counts['dynamic']++; }, 10, 2);
                $res = register_post_type($name, wprs_value_in($step['args']));
                $results[] = is_wp_error($res) ? wprs_pt_error($res) : ['ok' => wprs_pt_json($res)];
            }
            return ['results' => $results, 'counts' => $counts, 'state' => wprs_pt_snapshot(array_values(array_unique($names)))];
        }),
        'create_initial_post_types' => wprs_pt_run($in, static function () use ($in) {
            create_initial_post_types();
            $statuses = [];
            foreach ($GLOBALS['wp_post_statuses'] as $name => $status) { $statuses[$name] = (array) $status; }
            return [
                'types' => wprs_pt_json($GLOBALS['wp_post_types']),
                'statuses' => wprs_pt_json($statuses),
                'state' => wprs_pt_snapshot(array_keys($GLOBALS['wp_post_types'])),
            ];
        }),
        'register_taxonomy' => (static function () use ($in) {
            $saved_taxes = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_taxonomies']);
            $saved_filters = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            $saved_qvars = isset($GLOBALS['wp']) ? $GLOBALS['wp']->public_query_vars : null;
            try {
                $tax = hex2bin($in['taxonomy']);
                $ot = wprs_value_in($in['object_type']);
                $args = wprs_value_in($in['args']);
                if (null !== $in['filter_desc']) {
                    $desc = hex2bin($in['filter_desc']);
                    add_filter('register_taxonomy_args', function ($a) use ($desc) {
                        $a['description'] = $desc;
                        return $a;
                    });
                }
                $ac = 0;
                add_action('registered_taxonomy', function () use (&$ac) { $ac++; }, 10, 3);
                $res = register_taxonomy($tax, $ot, $args);
                if (is_wp_error($res)) {
                    return ['error' => [
                        'code' => bin2hex((string) $res->get_error_code()),
                        'message' => bin2hex((string) $res->get_error_message()),
                    ]];
                }
                return [
                    'ok' => true,
                    'name' => bin2hex((string) $res->name),
                    'label' => bin2hex((string) $res->label),
                    'description' => bin2hex((string) $res->description),
                    'public' => (bool) $res->public,
                    'publicly_queryable' => (bool) $res->publicly_queryable,
                    'hierarchical' => (bool) $res->hierarchical,
                    'show_ui' => (bool) $res->show_ui,
                    'show_in_menu' => (bool) $res->show_in_menu,
                    'show_in_nav_menus' => (bool) $res->show_in_nav_menus,
                    'show_tagcloud' => (bool) $res->show_tagcloud,
                    'show_in_quick_edit' => (bool) $res->show_in_quick_edit,
                    'show_admin_column' => (bool) $res->show_admin_column,
                    'show_in_rest' => (bool) $res->show_in_rest,
                    'rest_namespace' => wprs_url_transport($res->rest_namespace),
                    'query_var' => wprs_url_transport($res->query_var),
                    'meta_box_cb' => wprs_url_transport($res->meta_box_cb),
                    'meta_box_sanitize_cb' => wprs_url_transport($res->meta_box_sanitize_cb),
                    'object_type' => array_values(array_map(fn($s) => bin2hex((string) $s), (array) $res->object_type)),
                    'registered_action_count' => $ac,
                ];
            } finally {
                $GLOBALS['wp_taxonomies'] = $saved_taxes;
                $GLOBALS['wp_filter'] = $saved_filters;
                if (null !== $saved_qvars && isset($GLOBALS['wp'])) {
                    $GLOBALS['wp']->public_query_vars = $saved_qvars;
                }
            }
        })(),
        'unregister_taxonomy' => (static function () use ($in) {
            $saved_taxes = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_taxonomies']);
            $saved_filters = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            $saved_qvars = isset($GLOBALS['wp']) ? $GLOBALS['wp']->public_query_vars : null;
            try {
                $tax = wprs_value_in($in['taxonomy']);
                if (!empty($in['pre_register']) && is_string($tax)) {
                    register_taxonomy($tax, 'post', []);
                }
                $ac = 0;
                add_action('unregistered_taxonomy', function () use (&$ac) { $ac++; });
                $res = unregister_taxonomy($tax);
                if (is_wp_error($res)) {
                    return ['error' => [
                        'code' => bin2hex((string) $res->get_error_code()),
                        'message' => bin2hex((string) $res->get_error_message()),
                    ]];
                }
                return [
                    'ok' => (bool) $res,
                    'exists_after' => taxonomy_exists($tax),
                    'action_count' => $ac,
                ];
            } finally {
                $GLOBALS['wp_taxonomies'] = $saved_taxes;
                $GLOBALS['wp_filter'] = $saved_filters;
                if (null !== $saved_qvars && isset($GLOBALS['wp'])) {
                    $GLOBALS['wp']->public_query_vars = $saved_qvars;
                }
            }
        })(),
        'register_taxonomy_for_object_type' => (static function () use ($in) {
            $saved_taxes = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_taxonomies']);
            $saved_filters = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            try {
                $tax = hex2bin($in['taxonomy']);
                $ot = hex2bin($in['object_type']);
                $ac = 0;
                add_action('registered_taxonomy_for_object_type', function () use (&$ac) { $ac++; }, 10, 2);
                $ok = register_taxonomy_for_object_type($tax, $ot);
                $has = isset($GLOBALS['wp_taxonomies'][$tax]) && in_array($ot, (array) $GLOBALS['wp_taxonomies'][$tax]->object_type, true);
                return ['ok' => (bool) $ok, 'has_type' => $has, 'action_count' => $ac];
            } finally {
                $GLOBALS['wp_taxonomies'] = $saved_taxes;
                $GLOBALS['wp_filter'] = $saved_filters;
            }
        })(),
        'unregister_taxonomy_for_object_type' => (static function () use ($in) {
            $saved_taxes = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_taxonomies']);
            $saved_filters = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            try {
                $tax = hex2bin($in['taxonomy']);
                $ot = hex2bin($in['object_type']);
                $ac = 0;
                add_action('unregistered_taxonomy_for_object_type', function () use (&$ac) { $ac++; }, 10, 2);
                $ok = unregister_taxonomy_for_object_type($tax, $ot);
                $has = isset($GLOBALS['wp_taxonomies'][$tax]) && in_array($ot, (array) $GLOBALS['wp_taxonomies'][$tax]->object_type, true);
                return ['ok' => (bool) $ok, 'has_type' => $has, 'action_count' => $ac];
            } finally {
                $GLOBALS['wp_taxonomies'] = $saved_taxes;
                $GLOBALS['wp_filter'] = $saved_filters;
            }
        })(),
        '_get_custom_object_labels' => (static function () use ($in) {
            $obj = new stdClass();
            $obj->name = hex2bin($in['name']);
            if (null !== $in['label']) { $obj->label = wprs_value_in($in['label']); }
            $obj->hierarchical = (bool) $in['hierarchical'];
            $obj->labels = wprs_value_in($in['labels']);
            $defaults = wprs_value_in($in['defaults']);
            return wprs_url_transport((array) _get_custom_object_labels($obj, $defaults));
        })(),
        'get_taxonomy_labels' => (static function () use ($in) {
            $saved_filters = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            try {
                $obj = new stdClass();
                $obj->name = hex2bin($in['name']);
                if (null !== $in['label']) { $obj->label = wprs_value_in($in['label']); }
                $obj->hierarchical = (bool) $in['hierarchical'];
                $obj->labels = wprs_value_in($in['labels']);
                if (null !== $in['helps']) { $obj->helps = wprs_value_in($in['helps']); }
                if (null !== $in['no_tagcloud']) { $obj->no_tagcloud = wprs_value_in($in['no_tagcloud']); }
                if (null !== $in['filter_override']) {
                    $ov = hex2bin($in['filter_override']);
                    add_filter('taxonomy_labels_' . $obj->name, function ($labels) use ($ov) {
                        $labels->all_items = $ov;
                        return $labels;
                    });
                }
                return wprs_url_transport((array) get_taxonomy_labels($obj));
            } finally {
                $GLOBALS['wp_filter'] = $saved_filters;
            }
        })(),
        'register_term_meta' => (static function () use ($in) {
            $saved_meta = $GLOBALS['wp_meta_keys'] ?? null;
            $saved_filters = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            try {
                $tax = hex2bin($in['taxonomy']);
                $key = hex2bin($in['meta_key']);
                $args = wprs_value_in($in['args']);
                $ok = register_term_meta($tax, $key, $args);
                $exists = registered_meta_key_exists('term', $key, $tax);
                return ['ok' => (bool) $ok, 'exists' => (bool) $exists];
            } finally {
                $GLOBALS['wp_meta_keys'] = $saved_meta;
                $GLOBALS['wp_filter'] = $saved_filters;
            }
        })(),
        'unregister_term_meta' => (static function () use ($in) {
            $saved_meta = $GLOBALS['wp_meta_keys'] ?? null;
            $saved_filters = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            try {
                $tax = hex2bin($in['taxonomy']);
                $key = hex2bin($in['meta_key']);
                if (!empty($in['pre_register'])) {
                    register_term_meta($tax, $key, []);
                }
                $ok = unregister_term_meta($tax, $key);
                $exists = registered_meta_key_exists('term', $key, $tax);
                return ['ok' => (bool) $ok, 'exists_after' => (bool) $exists];
            } finally {
                $GLOBALS['wp_meta_keys'] = $saved_meta;
                $GLOBALS['wp_filter'] = $saved_filters;
            }
        })(),
        'sanitize_term_field' => (static function () use ($in) {
            $saved_filters = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            $GLOBALS['wp_filter'] = [];
            try {
                if (null !== $in['nicename_suffix']) {
                    $suf = hex2bin($in['nicename_suffix']);
                    add_filter('pre_category_nicename', fn($v) => (string) $v . $suf);
                }
                $res = sanitize_term_field(
                    hex2bin($in['field']),
                    wprs_value_in($in['value']),
                    (int) $in['term_id'],
                    hex2bin($in['taxonomy']),
                    hex2bin($in['context'])
                );
                return wprs_url_transport($res);
            } finally {
                $GLOBALS['wp_filter'] = $saved_filters;
            }
        })(),
        'sanitize_term' => (static function () use ($in) {
            $saved_filters = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            $GLOBALS['wp_filter'] = [];
            try {
                $term = wprs_value_in($in['term']);
                if (!empty($in['as_object'])) { $term = (object) $term; }
                $res = sanitize_term($term, hex2bin($in['taxonomy']), hex2bin($in['context']));
                return wprs_url_transport((array) $res);
            } finally {
                $GLOBALS['wp_filter'] = $saved_filters;
            }
        })(),
        'get_term_field' => (static function () use ($in) {
            $saved_filters = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            $GLOBALS['wp_filter'] = [];
            try {
                $term = null === $in['term'] ? null : new WP_Term((object) wprs_value_in($in['term']));
                $res = get_term_field(hex2bin($in['field']), $term, '', hex2bin($in['context']));
                return wprs_url_transport($res);
            } finally {
                $GLOBALS['wp_filter'] = $saved_filters;
            }
        })(),
        'get_term_to_edit' => (static function () use ($in) {
            $saved_filters = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            $GLOBALS['wp_filter'] = [];
            try {
                $term = null === $in['term'] ? null : new WP_Term((object) wprs_value_in($in['term']));
                $res = get_term_to_edit($term, hex2bin($in['taxonomy']));
                return wprs_url_transport(is_object($res) ? (array) $res : $res);
            } finally {
                $GLOBALS['wp_filter'] = $saved_filters;
            }
        })(),
        'term_is_ancestor_of' => (static function () use ($in) {
            $added_ids = [];
            try {
                foreach ($in['nodes'] as $n) {
                    $obj = (object) [
                        'term_id' => (int) $n['id'],
                        'parent' => (int) $n['parent'],
                        'taxonomy' => 'category',
                        'name' => 't' . $n['id'],
                        'slug' => 't' . $n['id'],
                        'term_group' => 0,
                        'term_taxonomy_id' => (int) $n['id'],
                        'description' => '',
                        'count' => 0,
                    ];
                    wp_cache_set((int) $n['id'], $obj, 'terms');
                    $added_ids[] = (int) $n['id'];
                }
                return term_is_ancestor_of((int) $in['term1'], (int) $in['term2'], 'category');
            } finally {
                foreach ($added_ids as $id) { wp_cache_delete($id, 'terms'); }
            }
        })(),
        '_get_term_children' => (static function () use ($in) {
            $saved_filters = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            try {
                $hier = [];
                $terms = [];
                foreach ($in['nodes'] as $n) {
                    $id = (int) $n['id'];
                    $p = (int) $n['parent'];
                    if ($p > 0) { $hier[$p][] = $id; }
                    $terms[] = (object) ['term_id' => $id, 'parent' => $p];
                }
                add_filter('pre_option_category_children', fn() => $hier);
                $res = _get_term_children((int) $in['term_id'], $terms, 'category');
                return array_values(array_map(fn($t) => (int) $t->term_id, $res));
            } finally {
                $GLOBALS['wp_filter'] = $saved_filters;
            }
        })(),
        'wp_defer_term_counting' => (static function () use ($in) {
            try {
                wp_defer_term_counting(false);
                $out = [];
                foreach ($in['steps'] as $step) {
                    $out[] = wp_defer_term_counting($step);
                }
                return $out;
            } finally {
                wp_defer_term_counting(false);
            }
        })(),
        'wp_cache_set_terms_last_changed' => (static function () use ($in) {
            $saved_filters = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            $saved_prev = wp_cache_get('last_changed', 'terms');
            try {
                if (null === $in['prev']) { wp_cache_delete('last_changed', 'terms'); }
                else { wp_cache_set('last_changed', hex2bin($in['prev']), 'terms'); }
                $cap_group = '';
                $cap_time = '';
                $cap_prev = null;
                add_action('wp_cache_set_last_changed', function ($g, $t, $p) use (&$cap_group, &$cap_time, &$cap_prev) {
                    $cap_group = $g;
                    $cap_time = $t;
                    $cap_prev = $p;
                }, 10, 3);
                wp_cache_set_terms_last_changed();
                $stored = wp_cache_get('last_changed', 'terms');
                return [
                    'stored_matches' => ($stored === $cap_time && $cap_time !== ''),
                    'group' => bin2hex($cap_group),
                    'prev' => wprs_url_transport($cap_prev),
                ];
            } finally {
                $GLOBALS['wp_filter'] = $saved_filters;
                if (false === $saved_prev) { wp_cache_delete('last_changed', 'terms'); }
                else { wp_cache_set('last_changed', $saved_prev, 'terms'); }
            }
        })(),
        'wp_check_term_meta_support_prefilter' => (static function () use ($in) {
            $saved_filters = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            try {
                $ver = (int) $in['db_version'];
                add_filter('pre_option_db_version', fn() => $ver);
                return wprs_url_transport(wp_check_term_meta_support_prefilter(wprs_value_in($in['check'])));
            } finally {
                $GLOBALS['wp_filter'] = $saved_filters;
            }
        })(),
        'wp_get_split_terms' => (static function () use ($in) {
            $saved_filters = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            try {
                $opt = wprs_value_in($in['split_terms']);
                add_filter('pre_option__split_terms', fn() => $opt);
                return wprs_url_transport(wp_get_split_terms((int) $in['old_term_id']));
            } finally {
                $GLOBALS['wp_filter'] = $saved_filters;
            }
        })(),
        'wp_get_split_term' => (static function () use ($in) {
            $saved_filters = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            try {
                $opt = wprs_value_in($in['split_terms']);
                add_filter('pre_option__split_terms', fn() => $opt);
                return wprs_url_transport(wp_get_split_term((int) $in['old_term_id'], hex2bin($in['taxonomy'])));
            } finally {
                $GLOBALS['wp_filter'] = $saved_filters;
            }
        })(),
        'update_term_cache' => (static function () use ($in) {
            $ids = [901, 902, 999];
            foreach ($ids as $id) { wp_cache_delete($id, 'terms'); }
            try {
                $terms = [];
                foreach ($in['terms'] as $t) {
                    $obj = (object) ['term_id' => (int) $t['term_id'], 'name' => hex2bin($t['name'])];
                    if (null !== $t['object_id']) { $obj->object_id = (int) $t['object_id']; }
                    $terms[] = $obj;
                }
                update_term_cache($terms);
                $got = wp_cache_get((int) $in['query_id'], 'terms');
                if (false === $got) {
                    return ['found' => false, 'name' => null, 'has_object_id' => false];
                }
                return [
                    'found' => true,
                    'name' => bin2hex((string) $got->name),
                    'has_object_id' => property_exists($got, 'object_id'),
                ];
            } finally {
                foreach ($ids as $id) { wp_cache_delete($id, 'terms'); }
            }
        })(),
        'create_initial_taxonomies' => (static function () use ($in) {
            $saved_tax = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_taxonomies']);
            $saved_filters = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            $GLOBALS['wp_filter'] = [];
            $GLOBALS['wp_taxonomies'] = [];
            $saved_init = $GLOBALS['wp_actions']['init'] ?? 0;
            $GLOBALS['wp_actions']['init'] = (int) $in["run"];
            try {
                create_initial_taxonomies();
                $out = [];
                foreach ($GLOBALS['wp_taxonomies'] as $name => $tax) {
                    $out[$name] = json_decode(json_encode($tax));
                }
                return json_decode(json_encode($out));
            } finally {
                $GLOBALS['wp_actions']['init'] = $saved_init;
                $GLOBALS['wp_taxonomies'] = $saved_tax;
                $GLOBALS['wp_filter'] = $saved_filters;
            }
        })(),
        'get_term', 'wp_get_term_taxonomy_parent_id', 'is_term_publicly_viewable', 'get_object_term_cache' => (static function () use ($in, $function) {
            $saved_filters = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            $GLOBALS['wp_filter'] = [];
            try {
                wprs_tx_prime($in);
                $tax = isset($in['taxonomy']) ? hex2bin($in['taxonomy']) : '';
                switch ($function) {
                    case 'get_term':
                        $res = get_term(wprs_tx_term_arg($in), $tax, OBJECT, hex2bin($in['filter']));
                        break;
                    case 'wp_get_term_taxonomy_parent_id':
                        $res = wp_get_term_taxonomy_parent_id((int) $in['term_id'], $tax);
                        break;
                    case 'is_term_publicly_viewable':
                        $res = is_term_publicly_viewable(wprs_tx_term_arg($in));
                        break;
                    default:
                        $res = get_object_term_cache((int) $in['id'], $tax);
                }
                return wprs_tx_result($res);
            } finally {
                wprs_tx_cleanup($in);
                $GLOBALS['wp_filter'] = $saved_filters;
            }
        })(),
        'clean_object_term_cache' => (static function () use ($in) {
            $saved_filters = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            $GLOBALS['wp_filter'] = [];
            $saved_prev = wp_cache_get('last_changed', 'terms');
            $saved_susp = $GLOBALS['_wp_suspend_cache_invalidation'] ?? false;
            try {
                wprs_tx_prime($in);
                wp_cache_set('last_changed', 'prev-value', 'terms');
                $fired = [null, null];
                add_action('clean_object_term_cache', function ($ids, $type) use (&$fired) { $fired = [$ids, $type]; }, 10, 2);
                $GLOBALS['_wp_suspend_cache_invalidation'] = !empty($in['suspend']);
                $ids = is_array($in['object_ids']) ? array_map('intval', $in['object_ids']) : (int) $in['object_ids'];
                clean_object_term_cache($ids, hex2bin($in['object_type']));
                $remaining = [];
                foreach ($in['rel'] as $r) {
                    $remaining[] = false !== wp_cache_get((int) $r['id'], hex2bin($r['taxonomy']) . '_relationships');
                }
                return [
                    'remaining' => $remaining,
                    'last_changed_updated' => wp_cache_get('last_changed', 'terms') !== 'prev-value',
                    'fired_ids' => null === $fired[0] ? [] : array_map('intval', $fired[0]),
                    'fired_type' => null === $fired[1] ? null : bin2hex($fired[1]),
                ];
            } finally {
                $GLOBALS['_wp_suspend_cache_invalidation'] = $saved_susp;
                wprs_tx_cleanup($in);
                $GLOBALS['wp_filter'] = $saved_filters;
                if (false === $saved_prev) { wp_cache_delete('last_changed', 'terms'); }
                else { wp_cache_set('last_changed', $saved_prev, 'terms'); }
            }
        })(),
        'wp_queue_posts_for_term_meta_lazyload' => (static function () use ($in) {
            $saved_filters = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            $loader = wp_metadata_lazyloader();
            $loader->reset_queue('term');
            $primed = [];
            try {
                foreach ($in['cache'] as $row) {
                    $group = hex2bin($row['taxonomy']) . '_relationships';
                    $terms = [];
                    foreach ($row['terms'] as $t) {
                        $terms[] = isset($t['o']) ? (object) ['term_id' => $t['o']] : (isset($t['s']) ? (string) $t['s'] : $t);
                    }
                    wp_cache_set($row['post_id'], $row['raw'] ? [] : $terms, $group);
                    $primed[] = [$row['post_id'], $group];
                }
                $posts = [];
                foreach ($in['posts'] as $post) {
                    $posts[] = 'post' === $post['kind'] ? new WP_Post((object) ['ID' => $post['id'], 'post_type' => hex2bin($post['type'])]) : ('int' === $post['kind'] ? $post['id'] : ['ID' => $post['id']]);
                }
                wp_queue_posts_for_term_meta_lazyload($posts);
                $prop = new ReflectionProperty($loader, 'pending_objects');
                $pending_map = $prop->getValue($loader);
                return ['pending' => array_map('intval', array_keys($pending_map['term'] ?? [])), 'has_filter' => false !== has_filter('get_term_metadata', [$loader, 'lazyload_meta_callback'])];
            } finally {
                $loader->reset_queue('term');
                foreach ($primed as [$id, $group]) { wp_cache_delete($id, $group); }
                $GLOBALS['wp_filter'] = $saved_filters;
            }
        })(),
        'wp_lazyload_term_meta' => (static function () use ($in) {
            $saved_filters = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            $loader = wp_metadata_lazyloader();
            $loader->reset_queue('term');
            try {
                wp_lazyload_term_meta(array_map('intval', $in['term_ids']));
                $prop = new ReflectionProperty($loader, 'pending_objects');
                $pending_map = $prop->getValue($loader);
                $pending = array_map('intval', array_keys($pending_map['term'] ?? []));
                return [
                    'pending' => $pending,
                    'has_filter' => false !== has_filter('get_term_metadata', [$loader, 'lazyload_meta_callback']),
                ];
            } finally {
                $loader->reset_queue('term');
                $GLOBALS['wp_filter'] = $saved_filters;
            }
        })(),
        default => throw new RuntimeException('Unknown functions.php golden function'),
    };
    $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
}

$plugin_fns = [
    '_wp_filter_build_unique_id', 'plugin_basename', 'wp_register_plugin_realpath',
    'plugin_dir_path', 'plugin_dir_url', 'register_activation_hook',
    'register_deactivation_hook', 'register_uninstall_hook',
    'add_action', 'remove_action', 'remove_all_actions', 'has_action',
    'current_action', 'doing_action', 'apply_filters_ref_array',
    'do_action_ref_array', '_wp_call_all_hook', 'apply_filters_deprecated',
    'do_action_deprecated',
];
$utf8_fns = ['wp_has_noncharacters'];
$compat_utf8_fns = [
    '_wp_scan_utf8', '_wp_is_valid_utf8_fallback', '_wp_scrub_utf8_fallback',
    '_wp_utf8_codepoint_count', '_wp_utf8_codepoint_span', '_wp_has_noncharacters_fallback',
    '_wp_utf8_encode_fallback', '_wp_utf8_decode_fallback',
];
$option_fns = [
    'wp_protect_special_option', 'form_option',
    'register_setting', 'unregister_setting',
    'get_registered_settings', 'filter_default_option',
    'register_initial_settings', 'wp_prime_option_caches_by_group',
    'get_network_option', 'add_network_option',
    'update_network_option', 'delete_network_option',
    'wp_prime_network_option_caches', 'wp_load_core_site_options',
    'wp_user_settings', 'get_user_setting',
    'set_user_setting', 'delete_user_setting',
    'get_all_user_settings', 'wp_set_all_user_settings',
    'delete_all_user_settings',
];
$meta_fns = [
    '_get_meta_table', '_wp_register_meta_args_allowed_list',
    'sanitize_meta', 'register_meta',
    'unregister_meta_key', 'get_registered_meta_keys',
    'registered_meta_key_exists', 'filter_default_metadata',
    'get_metadata_default', 'get_metadata_raw',
    'get_metadata', 'get_registered_metadata',
    'metadata_exists', 'get_metadata_by_mid',
    'update_metadata_by_mid', 'delete_metadata_by_mid',
    'delete_metadata', 'update_meta_cache',
    'get_meta_sql', 'wp_metadata_lazyloader',
];
$load_fns = ['wp_get_server_protocol', 'wp_convert_hr_to_bytes', 'wp_is_ini_value_changeable'];
$post_fns = [
    'post_type_exists', 'is_post_type_hierarchical', 'get_post_type_object',
    'add_post_type_support', 'remove_post_type_support', 'get_all_post_type_supports',
    'get_post_types_by_support', 'register_post_status', 'get_post_status_object',
    'get_post_stati', 'get_post_statuses', 'get_page_statuses',
    'is_post_status_viewable', 'register_post_meta', 'unregister_post_meta',
    '_count_posts_cache_key', 'get_post_mime_types', 'wp_match_mime_types',
    'wp_post_mime_type_where', 'get_extended', '_wp_relative_upload_path',
    '_truncate_post_slug', 'get_page_children', 'get_page_hierarchy',
    '_page_traverse_name', 'wp_resolve_post_date', 'wp_cache_set_posts_last_changed',
    '_get_custom_object_labels',
    'sanitize_post_field', 'sanitize_post', 'get_post_field', 'get_post_status', 'get_post_type',
    'get_post_mime_type', 'wp_get_post_parent_id',
    'get_post_type_labels', 'get_post_type_capabilities', '_post_type_meta_capabilities',
    'get_attached_file', 'wp_get_attachment_caption', 'wp_get_attachment_metadata', 'wp_attachment_is',
    'get_post_custom_keys', 'get_post_custom_values', 'get_enclosed', 'get_pung', 'is_post_publicly_viewable',
    'wp_transition_post_status', 'get_page_uri', 'get_post_ancestors', 'get_to_ping',
    'update_post_cache', 'clean_attachment_cache', 'update_postmeta_cache', 'wp_create_initial_post_meta',
    'wp_get_attachment_url', 'wp_get_original_image_url',
    'register_post_type', 'unregister_post_type', 'create_initial_post_types', 'wp_queue_posts_for_term_meta_lazyload',
];
$rewrite_fns = ['add_rewrite_endpoint', '_wp_filter_taxonomy_base'];
$rewrite_class_fns = [
    'WP_Rewrite::mod_rewrite_rules',
    'WP_Rewrite::__construct', 'WP_Rewrite::iis7_url_rewrite_rules',
    'WP_Rewrite::set_permalink_structure', 'WP_Rewrite::set_category_base',
    'WP_Rewrite::set_tag_base', 'WP_Rewrite::refresh_rewrite_rules',
    'WP_Rewrite::page_uri_index',
];
$user_class_fns = [
    'WP_User::__construct', 'WP_User::__set', 'WP_User::__unset',
    'WP_User::__call', 'WP_User::_init_caps', 'WP_User::for_blog',
    'WP_User::for_site', 'WP_User::get_caps_data', 'WP_User::get_site_id',
    'WP_User::level_reduction',
];
$wpdb_fns = [
    'wpdb::prepare', 'wpdb::esc_like', 'wpdb::quote_identifier', 'wpdb::_escape_identifier_value',
    'wpdb::_weak_escape', 'wpdb::check_ascii', 'wpdb::parse_db_host',
    'wpdb::get_table_from_query', 'wpdb::get_charset_collate', 'wpdb::init_charset',
    'wpdb::get_blog_prefix', 'wpdb::tables', 'wpdb::set_prefix', 'wpdb::set_blog_id',
    'wpdb::_escape', 'wpdb::escape', 'wpdb::escape_by_ref',
    'wpdb::show_errors', 'wpdb::hide_errors', 'wpdb::suppress_errors',
    'wpdb::flush', 'wpdb::print_error', 'wpdb::bail',
    'wpdb::placeholder_escape', 'wpdb::remove_placeholder_escape',
    'wpdb::process_field_formats', 'wpdb::has_cap', 'wpdb::supports_collation',
    'wpdb::db_version', 'wpdb::check_database_version',
    'wpdb::timer_start', 'wpdb::timer_stop', 'wpdb::log_query',
    'wpdb::__get', 'wpdb::__set', 'wpdb::__isset', 'wpdb::__unset',
    'wpdb::strip_invalid_text', 'wpdb::get_caller',
    'wpdb::get_table_charset', 'wpdb::get_col_charset', 'wpdb::get_col_length',
    'wpdb::process_field_charsets', 'wpdb::process_field_lengths', 'wpdb::process_fields',
    'wpdb::check_safe_collation', 'wpdb::strip_invalid_text_from_query',
    'wpdb::strip_invalid_text_for_column',
    'wpdb::get_var', 'wpdb::get_row', 'wpdb::get_col', 'wpdb::get_results',
    'wpdb::insert', 'wpdb::replace', 'wpdb::_insert_replace_helper',
    'wpdb::update', 'wpdb::delete',
    'wpdb::query', 'wpdb::_do_query', 'wpdb::set_sql_mode', 'wpdb::set_charset',
    'wpdb::select', 'wpdb::close', 'wpdb::db_connect', 'wpdb::check_connection',
    'wpdb::__construct', 'wpdb::db_server_info', 'wpdb::load_col_info', 'wpdb::get_col_info',
];
$taxonomy_fns = [
    'taxonomy_exists', 'is_taxonomy_hierarchical', 'is_taxonomy_viewable',
    'get_taxonomies', 'is_object_in_taxonomy', 'register_taxonomy',
    'unregister_taxonomy', 'register_taxonomy_for_object_type',
    'unregister_taxonomy_for_object_type', 'get_taxonomy_labels',
    'register_term_meta', 'unregister_term_meta', 'sanitize_term_field',
    'sanitize_term', 'get_term_field', 'get_term_to_edit',
    'term_is_ancestor_of', '_get_term_children', 'wp_defer_term_counting',
    'wp_cache_set_terms_last_changed', 'wp_check_term_meta_support_prefilter',
    'wp_get_split_terms', 'wp_get_split_term', 'update_term_cache',
    'wp_lazyload_term_meta', 'create_initial_taxonomies', 'get_term', 'wp_get_term_taxonomy_parent_id',
    'is_term_publicly_viewable', 'get_object_term_cache', 'clean_object_term_cache',
];
$ref_file = in_array($function, $plugin_fns, true) ? 'wp-includes/plugin.php::'
    : (in_array($function, $utf8_fns, true) ? 'wp-includes/utf8.php::'
    : (in_array($function, $compat_utf8_fns, true) ? 'wp-includes/compat-utf8.php::'
    : (in_array($function, $option_fns, true) ? 'wp-includes/option.php::'
    : (in_array($function, $meta_fns, true) ? 'wp-includes/meta.php::'
    : (in_array($function, $load_fns, true) ? 'wp-includes/load.php::'
    : (in_array($function, $post_fns, true) ? 'wp-includes/post.php::'
    : (in_array($function, $wpdb_fns, true) ? 'wp-includes/class-wpdb.php::'
    : (in_array($function, $rewrite_class_fns, true) ? 'wp-includes/class-wp-rewrite.php::'
    : (in_array($function, $user_class_fns, true) ? 'wp-includes/class-wp-user.php::'
    : (in_array($function, $rewrite_fns, true) ? 'wp-includes/rewrite.php::'
    : (in_array($function, $taxonomy_fns, true) ? 'wp-includes/taxonomy.php::'
    : ('plugins_url' === $function ? 'wp-includes/link-template.php::' : 'wp-includes/functions.php::'))))))))))));

wprs_write_golden($args[1], ['reference_version' => get_bloginfo('version'), 'function' => $function,
    'reference' => $ref_file . $function, 'cases' => $output]);
