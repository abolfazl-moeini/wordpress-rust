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
function wprs_value_in($v) {
    if (!is_array($v)) { return $v; }
    if (isset($v['hex'])) { return hex2bin($v['hex']); }
    $array = [];
    foreach ($v['array'] as [$key, $item]) { $array[wprs_value_in($key)] = wprs_value_in($item); }
    return $array;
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
$ref_file = in_array($function, $plugin_fns, true) ? 'wp-includes/plugin.php::'
    : (in_array($function, $utf8_fns, true) ? 'wp-includes/utf8.php::'
    : (in_array($function, $compat_utf8_fns, true) ? 'wp-includes/compat-utf8.php::'
    : ('plugins_url' === $function ? 'wp-includes/link-template.php::' : 'wp-includes/functions.php::')));

wprs_write_golden($args[1], ['reference_version' => get_bloginfo('version'), 'function' => $function,
    'reference' => $ref_file . $function, 'cases' => $output]);
