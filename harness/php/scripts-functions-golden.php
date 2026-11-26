<?php
require_once __DIR__ . '/golden-output.php';
// Test oracle only. Runs pinned functions.wp-scripts.php, functions.wp-styles.php,
// WP_Scripts::__construct/init, and WP_Styles::__construct in isolated hook/global state.

class Wprs_Sf_Fake_Admin_Screen {
    public function in_admin() {
        return true;
    }
}

$inputs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$function = $inputs['function'];

function sf_in($v) {
    if (!is_array($v)) { return $v; }
    if (isset($v['hex'])) { return hex2bin($v['hex']); }
    $array = [];
    foreach ($v['array'] as [$k, $val]) {
        $array[sf_in($k)] = sf_in($val);
    }
    return $array;
}

function sf_out($v) {
    if (is_string($v)) { return ['hex' => bin2hex($v)]; }
    if (is_array($v)) {
        $out = [];
        foreach ($v as $k => $item) {
            $out[] = [is_string($k) ? ['hex' => bin2hex($k)] : $k, sf_out($item)];
        }
        return ['array' => $out];
    }
    return $v;
}

function sf_dump_deps($deps) {
    if (!$deps) {
        return null;
    }
    $reg = [];
    foreach ($deps->registered as $h => $obj) {
        $reg[] = [
            sf_out((string) $h),
            sf_out($obj->src),
            sf_out($obj->deps),
            sf_out($obj->ver),
            sf_out($obj->args),
            sf_out($obj->extra),
            sf_out($obj->textdomain),
            sf_out($obj->translations_path),
        ];
    }
    return [
        'registered' => $reg,
        'queue' => sf_out(array_values($deps->queue)),
        'done' => sf_out(array_values($deps->done)),
    ];
}

function sf_with_clean_env(array $in, callable $fn) {
    $saved_scripts = $GLOBALS['wp_scripts'] ?? null;
    $saved_styles = $GLOBALS['wp_styles'] ?? null;
    $saved_filter = $GLOBALS['wp_filter'];
    $saved_actions = $GLOBALS['wp_actions'];
    $saved_current = $GLOBALS['wp_current_filter'];
    $saved_pagenow = $GLOBALS['pagenow'] ?? null;
    $saved_screen = $GLOBALS['current_screen'] ?? null;

    $GLOBALS['wp_scripts'] = null;
    $GLOBALS['wp_styles'] = null;
    $GLOBALS['wp_filter'] = [];
    $GLOBALS['wp_actions'] = [];
    $GLOBALS['wp_current_filter'] = [];
    $GLOBALS['pagenow'] = $in['pagenow'] ?? 'index.php';
    if (!empty($in['is_admin'])) {
        $GLOBALS['current_screen'] = new Wprs_Sf_Fake_Admin_Screen();
    } else {
        unset($GLOBALS['current_screen']);
    }
    foreach ($in['did_actions'] ?? [] as $act) {
        $GLOBALS['wp_actions'][$act] = 1;
    }

    $notices = [];
    $events = [];
    add_action('doing_it_wrong_run', static function ($fn_name, $msg, $ver) use (&$notices) {
        $notices[] = [sf_out((string) $fn_name), sf_out((string) $msg), sf_out((string) $ver)];
    }, 10, 3);
    add_filter('doing_it_wrong_trigger_error', '__return_false');
    add_action('wp_default_scripts', static function () use (&$events) {
        $events[] = 'wp_default_scripts';
    });
    add_action('wp_default_styles', static function () use (&$events) {
        $events[] = 'wp_default_styles';
    });

    try {
        return $fn($notices, $events);
    } finally {
        $GLOBALS['wp_scripts'] = $saved_scripts;
        $GLOBALS['wp_styles'] = $saved_styles;
        $GLOBALS['wp_filter'] = $saved_filter;
        $GLOBALS['wp_actions'] = $saved_actions;
        $GLOBALS['wp_current_filter'] = $saved_current;
        $GLOBALS['pagenow'] = $saved_pagenow;
        if ($saved_screen === null) {
            unset($GLOBALS['current_screen']);
        } else {
            $GLOBALS['current_screen'] = $saved_screen;
        }
    }
}

function sf_run_script_api($in) {
    return sf_with_clean_env($in, static function (&$notices, &$events) use ($in) {
        $results = [];
        foreach ($in['ops'] as $op) {
            $kind = $op['op'];
            if ($kind === 'wp_scripts') {
                wp_scripts();
                $results[] = true;
            } elseif ($kind === 'fire_init') {
                do_action('init');
                $results[] = true;
            } elseif ($kind === 'register') {
                $results[] = sf_out(wp_register_script(
                    $op['handle'], sf_in($op['src']), sf_in($op['deps']), sf_in($op['ver']), sf_in($op['args'])
                ));
            } elseif ($kind === 'enqueue') {
                wp_enqueue_script(
                    $op['handle'], sf_in($op['src']), sf_in($op['deps']), sf_in($op['ver']), sf_in($op['args'])
                );
                $results[] = null;
            } elseif ($kind === 'dequeue') {
                wp_dequeue_script($op['handle']);
                $results[] = null;
            } elseif ($kind === 'deregister') {
                if (!empty($op['in_hook'])) {
                    $hook = $op['in_hook'];
                    $h = $op['handle'];
                    $cb = static function () use ($h) { wp_deregister_script($h); };
                    add_action($hook, $cb);
                    do_action($hook);
                    remove_action($hook, $cb);
                } else {
                    wp_deregister_script($op['handle']);
                }
                $results[] = null;
            } elseif ($kind === 'add_inline') {
                $results[] = sf_out(wp_add_inline_script($op['handle'], sf_in($op['data']), $op['position']));
            } elseif ($kind === 'localize') {
                $results[] = sf_out(wp_localize_script($op['handle'], $op['object'], sf_in($op['l10n'])));
            } elseif ($kind === 'add_data') {
                $results[] = sf_out(wp_script_add_data($op['handle'], sf_in($op['key']), sf_in($op['val'])));
            } elseif ($kind === 'set_translations') {
                $results[] = sf_out(wp_set_script_translations($op['handle'], $op['domain'], $op['path']));
            } elseif ($kind === 'is') {
                $results[] = sf_out(wp_script_is($op['handle'], $op['status']));
            }
        }
        return [
            'results' => $results,
            'events' => $events,
            'notices' => $notices,
            'state' => sf_dump_deps($GLOBALS['wp_scripts']),
        ];
    });
}

function sf_run_print_scripts($in) {
    return sf_with_clean_env($in, static function (&$notices, &$events) use ($in) {
        if (!empty($in['init_scripts'])) {
            $s = wp_scripts();
            foreach ($in['register'] as $r) {
                $s->add($r['handle'], $r['src'], $r['deps'], $r['ver']);
            }
            foreach ($in['enqueue'] as $h) {
                $s->enqueue($h);
            }
        }
        foreach ($in['hooks'] as $hk) {
            if ($hk === 'wp_print_scripts') {
                add_action('wp_print_scripts', static function () use (&$events) {
                    $events[] = 'wp_print_scripts';
                });
            } elseif ($hk === 'print_scripts_array') {
                add_filter('print_scripts_array', static function ($to_do) use (&$events) {
                    $events[] = 'print_scripts_array:' . implode(',', $to_do);
                    return $to_do;
                });
            } elseif ($hk === 'script_loader_src') {
                add_filter('script_loader_src', static function ($src, $handle) use (&$events) {
                    $events[] = 'script_loader_src:' . $handle;
                    return $src . '&filtered=1';
                }, 10, 2);
            } elseif ($hk === 'script_loader_tag') {
                add_filter('script_loader_tag', static function ($tag, $handle, $src) use (&$events) {
                    $events[] = 'script_loader_tag:' . $handle;
                    return "<!--tag:$handle-->" . $tag;
                }, 10, 3);
            }
        }
        ob_start();
        $ret = wp_print_scripts(sf_in($in['handles']));
        $out = ob_get_clean();
        return [
            'ret' => sf_out(array_values($ret)),
            'out' => sf_out($out),
            'events' => $events,
            'notices' => $notices,
            'instantiated' => $GLOBALS['wp_scripts'] instanceof WP_Scripts,
        ];
    });
}

function sf_run_style_api($in) {
    return sf_with_clean_env($in, static function (&$notices, &$events) use ($in) {
        $results = [];
        foreach ($in['ops'] as $op) {
            $kind = $op['op'];
            if ($kind === 'wp_styles') {
                wp_styles();
                $results[] = true;
            } elseif ($kind === 'register') {
                $results[] = sf_out(wp_register_style(
                    $op['handle'], sf_in($op['src']), sf_in($op['deps']), sf_in($op['ver']), sf_in($op['media'])
                ));
            } elseif ($kind === 'enqueue') {
                wp_enqueue_style(
                    $op['handle'], sf_in($op['src']), sf_in($op['deps']), sf_in($op['ver']), sf_in($op['media'])
                );
                $results[] = null;
            } elseif ($kind === 'dequeue') {
                wp_dequeue_style($op['handle']);
                $results[] = null;
            } elseif ($kind === 'deregister') {
                wp_deregister_style($op['handle']);
                $results[] = null;
            } elseif ($kind === 'add_inline') {
                $results[] = sf_out(wp_add_inline_style($op['handle'], sf_in($op['data'])));
            } elseif ($kind === 'add_data') {
                $results[] = sf_out(wp_style_add_data($op['handle'], sf_in($op['key']), sf_in($op['val'])));
            } elseif ($kind === 'is') {
                $results[] = sf_out(wp_style_is($op['handle'], $op['status']));
            }
        }
        return [
            'results' => $results,
            'events' => $events,
            'notices' => $notices,
            'state' => sf_dump_deps($GLOBALS['wp_styles']),
        ];
    });
}

function sf_run_print_styles($in) {
    return sf_with_clean_env($in, static function (&$notices, &$events) use ($in) {
        if (!empty($in['init_styles'])) {
            $s = wp_styles();
            foreach ($in['register'] as $r) {
                $s->add($r['handle'], $r['src'], $r['deps'], $r['ver'], $r['media']);
            }
            foreach ($in['enqueue'] as $h) {
                $s->enqueue($h);
            }
        }
        foreach ($in['hooks'] as $hk) {
            if ($hk === 'wp_print_styles') {
                add_action('wp_print_styles', static function () use (&$events) {
                    $events[] = 'wp_print_styles';
                });
            } elseif ($hk === 'print_styles_array') {
                add_filter('print_styles_array', static function ($to_do) use (&$events) {
                    $events[] = 'print_styles_array:' . implode(',', $to_do);
                    return $to_do;
                });
            } elseif ($hk === 'style_loader_src') {
                add_filter('style_loader_src', static function ($src, $handle) use (&$events) {
                    $events[] = 'style_loader_src:' . $handle;
                    return $src . '&filtered=1';
                }, 10, 2);
            } elseif ($hk === 'style_loader_tag') {
                add_filter('style_loader_tag', static function ($tag, $handle, $href, $media) use (&$events) {
                    $events[] = 'style_loader_tag:' . $handle;
                    return "<!--tag:$handle-->" . $tag;
                }, 10, 4);
            }
        }
        ob_start();
        $ret = wp_print_styles(sf_in($in['handles']));
        $out = ob_get_clean();
        return [
            'ret' => sf_out(array_values($ret)),
            'out' => sf_out($out),
            'events' => $events,
            'notices' => $notices,
            'instantiated' => $GLOBALS['wp_styles'] instanceof WP_Styles,
        ];
    });
}

$output = [];
foreach ($inputs['cases'] as $case) {
    $in = $case['input'];
    $value = match ($function) {
        'wp_register_script' => sf_run_script_api($in),
        'wp_print_scripts' => sf_run_print_scripts($in),
        'wp_register_style' => sf_run_style_api($in),
        'wp_print_styles' => sf_run_print_styles($in),
    };
    $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
}

$src_file = str_contains($function, 'style') ? 'wp-includes/functions.wp-styles.php' : 'wp-includes/functions.wp-scripts.php';
wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'function' => $function,
    'reference' => $src_file . '::' . $function,
    'cases' => $output,
]);
echo count($output) . " {$function} cases written\n";
