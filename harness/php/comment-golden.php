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


/** A validator result: true, or the WP_Error's code, message and data. */
function wprs_rest_result($r) {
    if (is_wp_error($r)) {
        return wprs_url_transport(['code' => $r->get_error_code(), 'message' => $r->get_error_message(), 'data' => $r->get_error_data()]);
    }
    return wprs_url_transport($r);
}


/** Replace a WP_Error anywhere in a value by ['__wp_error' => [code, message, data]]. */
function wprs_conv($v) {
    if (is_wp_error($v)) {
        return ['__wp_error' => ['code' => $v->get_error_code(), 'message' => $v->get_error_message(), 'data' => wprs_conv($v->get_error_data())]];
    }
    if (is_array($v)) {
        foreach ($v as $k => $x) { $v[$k] = wprs_conv($x); }
    }
    return $v;
}



function wprs_wcb_a() {}
function wprs_wcb_b() {}

/** Run one widgets.php program against fresh $wp_registered_sidebars / $wp_registered_widgets. */
function wprs_widget_program(array $in) {
    $ext = !empty($in['ext']);
    $saved = [$GLOBALS['wp_registered_sidebars'] ?? [], $GLOBALS['wp_registered_widgets'] ?? [], $GLOBALS['_wp_theme_features'] ?? [],
        $GLOBALS['wp_registered_widget_controls'] ?? [], $GLOBALS['wp_registered_widget_updates'] ?? [], $GLOBALS['_wp_sidebars_widgets'] ?? null,
        $GLOBALS['wp_actions']['widgets_init'] ?? null, get_option('sidebars_widgets', '__unset__')];
    $GLOBALS['wp_registered_sidebars'] = [];
    $GLOBALS['wp_registered_widgets'] = [];
    $GLOBALS['wp_registered_widget_controls'] = [];
    $GLOBALS['wp_registered_widget_updates'] = [];
    $GLOBALS['_wp_sidebars_widgets'] = null;
    unset($GLOBALS['wp_actions']['widgets_init']);
    if ($ext) { delete_option('sidebars_widgets'); }
    try {
        return wprs_comment_run([], $in['defaults_filter'], 'register_sidebar_defaults', 1, ['register_sidebar' => 1], static function () use ($in, $ext) {
            $out = [];
            foreach ($in['ops'] as $op) {
                $name = array_shift($op);
                $a = array_map('wprs_value_in', $op);
                $out[] = match ($name) {
                    'register_sidebar' => register_sidebar($a[0]),
                    'register_sidebars' => register_sidebars($a[0], $a[1]),
                    'unregister_sidebar' => unregister_sidebar($a[0]),
                    'is_registered_sidebar' => is_registered_sidebar($a[0]),
                    'wp_get_widget_defaults' => wp_get_widget_defaults(),
                    '_get_widget_id_base' => _get_widget_id_base($a[0]),
                    'wp_parse_widget_id' => wp_parse_widget_id($a[0]),
                    'wp_widget_description' => wp_widget_description($a[0]),
                    'wp_sidebar_description' => wp_sidebar_description($a[0]),
                    'set_widget' => ($GLOBALS['wp_registered_widgets'][$a[0]] = ['description' => $a[1]]) && false,
                    'set_option' => update_option('sidebars_widgets', $a[0]) && false,
                    'set_widgets_init' => ($GLOBALS['wp_actions']['widgets_init'] = 1) && false,
                    'wp_register_sidebar_widget' => wp_register_sidebar_widget($a[0], $a[1], $a[2], $a[3], ...array_slice($a, 4)),
                    'wp_unregister_sidebar_widget' => wp_unregister_sidebar_widget($a[0]),
                    'wp_register_widget_control' => wp_register_widget_control($a[0], $a[1], $a[2], $a[3], ...array_slice($a, 4)),
                    'wp_unregister_widget_control' => wp_unregister_widget_control($a[0]),
                    '_register_widget_update_callback' => _register_widget_update_callback($a[0], $a[1], $a[2], ...array_slice($a, 3)),
                    '_register_widget_form_callback' => _register_widget_form_callback($a[0], $a[1], $a[2], $a[3], ...array_slice($a, 4)),
                    'wp_get_sidebars_widgets' => wp_get_sidebars_widgets(),
                    'wp_set_sidebars_widgets' => wp_set_sidebars_widgets($a[0]),
                    'wp_assign_widget_to_sidebar' => wp_assign_widget_to_sidebar($a[0], $a[1]),
                    'is_dynamic_sidebar' => is_dynamic_sidebar(),
                    'is_active_sidebar' => is_active_sidebar($a[0]),
                    'is_active_widget' => is_active_widget($a[0], $a[1], $a[2], $a[3]),
                    'wp_convert_widget_settings' => wp_convert_widget_settings($a[0], $a[1], $a[2]),
                };
            }
            $state = ['results' => $out, 'sidebars' => $GLOBALS['wp_registered_sidebars']];
            if ($ext) {
                $state['widgets'] = $GLOBALS['wp_registered_widgets'];
                $state['controls'] = $GLOBALS['wp_registered_widget_controls'];
                $state['updates'] = $GLOBALS['wp_registered_widget_updates'];
                $state['option'] = get_option('sidebars_widgets');
                if (!empty($in['ext2'])) { $state['cache'] = $GLOBALS['_wp_sidebars_widgets']; }
            }
            return $state;
        });
    } finally {
        [$GLOBALS['wp_registered_sidebars'], $GLOBALS['wp_registered_widgets'], $GLOBALS['_wp_theme_features'],
            $GLOBALS['wp_registered_widget_controls'], $GLOBALS['wp_registered_widget_updates'], $GLOBALS['_wp_sidebars_widgets']] = array_slice($saved, 0, 6);
        if (null === $saved[6]) { unset($GLOBALS['wp_actions']['widgets_init']); } else { $GLOBALS['wp_actions']['widgets_init'] = $saved[6]; }
        if ('__unset__' === $saved[7]) { delete_option('sidebars_widgets'); } else { update_option('sidebars_widgets', $saved[7]); }
    }
}


/** widgets.php helpers that read the registries and theme mods. */
function wprs_widget_misc(string $function, array $in) {
    $saved = [$GLOBALS['wp_registered_sidebars'] ?? [], $GLOBALS['wp_registered_widgets'] ?? [], $GLOBALS['_wp_theme_features']['widgets-block-editor'] ?? '__absent__'];
    $GLOBALS['wp_registered_sidebars'] = [];
    foreach ($in['sidebars'] ?? [] as $s) {
        $id = wprs_value_in($s);
        $GLOBALS['wp_registered_sidebars'][$id] = ['id' => $id, 'name' => $id];
    }
    $GLOBALS['wp_registered_widgets'] = [];
    foreach ($in['widgets'] ?? [] as $w) {
        $id = wprs_value_in($w);
        $GLOBALS['wp_registered_widgets'][$id] = ['id' => $id];
    }
    $opts = [];
    if ('wp_map_sidebars_widgets' === $function) {
        $mods = [];
        if (null !== $in['mod']) { $mods['sidebars_widgets'] = wprs_value_in($in['mod']); }
        $opts['theme_mods_' . get_option('stylesheet')] = $mods;
    }
    try {
        return wprs_comment_run($opts, $in['filter'] ?? null, 'use_widgets_block_editor', 1, [], static function () use ($function, $in) {
            switch ($function) {
                case '_wp_remove_unregistered_widgets':
                    return _wp_remove_unregistered_widgets(wprs_value_in($in['lists']), array_map('wprs_value_in', $in['allowed']));
                case 'wp_get_sidebar':
                    return wp_get_sidebar(wprs_value_in($in['id']));
                case 'wp_map_sidebars_widgets':
                    return wp_map_sidebars_widgets(wprs_value_in($in['existing']));
                default:
                    unset($GLOBALS['_wp_theme_features']['widgets-block-editor']);
                    if ('absent' !== $in['support']) {
                        $GLOBALS['_wp_theme_features']['widgets-block-editor'] = 'array' === $in['support'] ? ['x' => 1] : $in['support'];
                    }
                    return wp_use_widgets_block_editor();
            }
        });
    } finally {
        $GLOBALS['wp_registered_sidebars'] = $saved[0];
        $GLOBALS['wp_registered_widgets'] = $saved[1];
        if ('__absent__' === $saved[2]) { unset($GLOBALS['_wp_theme_features']['widgets-block-editor']); } else { $GLOBALS['_wp_theme_features']['widgets-block-editor'] = $saved[2]; }
    }
}


/** rest_get_route_for_* helpers against a throwaway post type / taxonomy registered in the globals. */
function wprs_route_program(string $function, array $in) {
    $is_post = in_array($function, ['rest_get_route_for_post_type_items', 'rest_get_route_for_post'], true);
    $global = $is_post ? 'wp_post_types' : 'wp_taxonomies';
    $saved = $GLOBALS[$global];
    $name = 'wprs_t1';
    if (null !== $in['ty']) {
        $registered = $in['ty']['name'] === ['hex' => bin2hex('wprs_t1')] ? 'wprs_t1' : hex2bin($in['ty']['name']['hex']);
        $obj = (object) ['name' => hex2bin($in['ty']['name']['hex']), 'show_in_rest' => $in['ty']['show_in_rest']];
        if (null !== $in['ty']['ns']) { $obj->rest_namespace = wprs_value_in($in['ty']['ns']); }
        if (null !== $in['ty']['base']) { $obj->rest_base = wprs_value_in($in['ty']['base']); }
        $GLOBALS[$global][$obj->name] = $obj;
        $name = $obj->name;
    }
    $filter_hook = [
        'rest_get_route_for_post_type_items' => 'rest_route_for_post_type_items', 'rest_get_route_for_taxonomy_items' => 'rest_route_for_taxonomy_items',
        'rest_get_route_for_post' => 'rest_route_for_post', 'rest_get_route_for_term' => 'rest_route_for_term'][$function];
    try {
        return wprs_comment_run([], $in['filter'], $filter_hook, 1, [], static function () use ($function, $in, $name) {
            $target = ($in['type_matches'] ?? true) ? $name : 'wprs_missing';
            switch ($function) {
                case 'rest_get_route_for_post_type_items': return rest_get_route_for_post_type_items($name);
                case 'rest_get_route_for_taxonomy_items': return rest_get_route_for_taxonomy_items($name);
                case 'rest_get_route_for_post':
                    return $in['exists'] ? rest_get_route_for_post((object) ['ID' => $in['id'], 'post_type' => $target]) : rest_get_route_for_post(0);
                default:
                    return $in['exists'] ? rest_get_route_for_term((object) ['term_id' => $in['id'], 'taxonomy' => $target]) : rest_get_route_for_term(0);
            }
        });
    } finally {
        $GLOBALS[$global] = $saved;
    }
}


/** The REST authentication status collectors against fresh globals. */
function wprs_auth_program(array $in) {
    $names = ['wp_rest_auth_cookie', 'wp_rest_application_password_status', 'wp_rest_application_password_uuid'];
    $saved = array_map(static fn($n) => $GLOBALS[$n] ?? null, $names);
    foreach ($names as $n) { $GLOBALS[$n] = null; }
    try {
        $out = [];
        foreach ($in['ops'] as $op) {
            $name = array_shift($op);
            $a = array_map('wprs_value_in', $op);
            switch ($name) {
                case 'cookie':
                    add_action($a[0], 'rest_cookie_collect_status');
                    do_action($a[0]);
                    remove_action($a[0], 'rest_cookie_collect_status');
                    $out[] = null;
                    break;
                case 'collect_app':
                    $subject = match ($a[0]) {
                        'user' => new WP_User(),
                        'error' => new WP_Error('app_pw_error', 'Bad password'),
                        'error_status' => new WP_Error('app_pw_status', 'Forbidden', ['status' => 403, 'x' => 1]),
                        'error_data' => new WP_Error('app_pw_data', 'Data', ['x' => 1]),
                        'false' => false,
                        default => null,
                    };
                    rest_application_password_collect_status($subject, $a[1]);
                    $out[] = null;
                    break;
                case 'check_errors':
                    $out[] = wprs_conv(rest_application_password_check_errors($a[0]));
                    break;
                default:
                    $out[] = rest_get_authenticated_app_password();
            }
        }
        $status = $GLOBALS['wp_rest_application_password_status'];
        return wprs_url_transport(['results' => $out, 'cookie' => $GLOBALS['wp_rest_auth_cookie'],
            'status' => is_object($status) ? wprs_conv($status instanceof WP_User ? ['__wp_user' => true] : $status) : $status,
            'uuid' => $GLOBALS['wp_rest_application_password_uuid']]);
    } finally {
        foreach ($names as $i => $n) { $GLOBALS[$n] = $saved[$i]; }
    }
}


/** wprs_conv() that also marks any other object as ['__object' => class]. */
function wprs_sconv($v) {
    if (is_wp_error($v)) {
        return ['__wp_error' => ['code' => $v->get_error_code(), 'message' => $v->get_error_message(), 'data' => wprs_sconv($v->get_error_data())]];
    }
    if (is_object($v)) { return ['__object' => get_class($v)]; }
    if (is_array($v)) { foreach ($v as $k => $x) { $v[$k] = wprs_sconv($x); } }
    return $v;
}

function wprs_server_schema() { return ['title' => 'S', 'type' => 'object']; }

/** A WP_Comment handle becomes ['__object' => 'WP_Comment', 'comment_ID' => id], recursively. */
function wprs_wc($v) {
    if ($v instanceof WP_Comment) { return ['__object' => 'WP_Comment', 'comment_ID' => $v->comment_ID]; }
    if (is_array($v)) { foreach ($v as $k => $x) { $v[$k] = wprs_wc($x); } }
    return $v;
}

/** One WP_Comment object program. */
function wprs_wpcomment_program(array $in) {
    $objs = [];
    foreach ($in['comments'] as $props) { $objs[] = new WP_Comment((object) wprs_value_in($props)); }
    $out = [];
    foreach ($in['ops'] as $op) {
        $name = array_shift($op);
        $idx = array_shift($op);
        $a = array_map('wprs_value_in', $op);
        $o = $objs[$idx];
        $out[] = wprs_wc(match ($name) {
            'populated_children' => $o->populated_children($a[0]),
            'add_child' => $o->add_child($objs[$a[0]]),
            'get_child' => $o->get_child($a[0]),
            'get_children' => $o->get_children($a[0]),
            'to_array' => $o->to_array(),
        });
    }
    return wprs_url_transport(['results' => $out, 'all' => array_map(static fn($o) => wprs_wc($o->to_array()), $objs)]);
}

/** One WP_REST_Server registry program against a fresh server. */
function wprs_server_program(array $in) {
    $calls = [];
    $hook = $in['filter_hook'];
    $spec = $in['filter'];
    $r = wprs_comment_run([], null, null, 1, [], static function () use ($in, $hook, $spec, &$calls) {
        if (null !== $spec && null !== $hook) {
            $accepted = 'rest_json_encode_options' === $hook ? 2 : ('rest_route_data' === $hook ? 2 : 1);
            add_filter($hook, static function (...$args) use (&$calls, $spec, $accepted) {
                $calls[] = array_map(static fn($a) => wprs_url_transport(wprs_sconv($a)), array_slice($args, 0, $accepted));
                return array_key_exists('ret', $spec) ? wprs_value_in($spec['ret']) : $args[0];
            }, 10, $accepted);
        }
        add_filter('rest_url', static fn($url, $path) => 'rest:' . $path, 10, 2);
        $server = new WP_REST_Server();
        $out = [];
        foreach ($in['ops'] as $op) {
            $name = array_shift($op);
            $a = array_map('wprs_value_in', $op);
            $out[] = wprs_sconv(match ($name) {
                'register_route' => $server->register_route($a[0], $a[1], $a[2], $a[3]),
                'get_routes' => $server->get_routes($a[0]),
                'get_namespaces' => $server->get_namespaces(),
                'get_headers' => $server->get_headers($a[0]),
                'get_data_for_route' => $server->get_data_for_route($a[0], $server->get_routes()[$a[0]] ?? [], $a[1]),
                'get_data_for_routes' => $server->get_data_for_routes($server->get_routes($a[0]), $a[1]),
                'get_route_options' => $server->get_route_options($a[0]),
                'is_dispatching' => $server->is_dispatching(),
                'set_dispatching' => (static function () use ($server, $a) {
                    $p = new ReflectionProperty($server, 'dispatching_requests');
                    $p->setAccessible(true);
                    $p->setValue($server, array_fill(0, (int) $a[0], null));
                    return null;
                })(),
                'get_json_encode_options' => (static function () use ($server, $a) {
                    $req = new WP_REST_Request('GET', '/');
                    if ($a[0]) { $req->set_param('_pretty', '1'); }
                    $m = new ReflectionMethod($server, 'get_json_encode_options');
                    $m->setAccessible(true);
                    return $m->invoke($server, $req);
                })(),
            });
        }
        return $out;
    });
    $r['calls'] = $calls;
    return $r;
}


class Wprs_Test_Widget extends WP_Widget {
    public function widget($args, $instance) {
        echo '<w id=' . $this->id . ' n=' . $this->number . ' b=' . ($args['before_widget'] ?? '') . ' t=' . (is_array($instance) ? ($instance['title'] ?? '') : '?') . '/>';
    }
    public function update($new, $old) {
        if (isset($new['reject'])) { return false; }
        return ['title' => (string) ($new['title'] ?? ''), 'n' => $this->number, 'old' => is_array($old) ? count($old) : -1];
    }
    public function form($instance) {
        echo '<f id=' . $this->id . ' n=' . $this->number . ' t=' . (is_array($instance) ? ($instance['title'] ?? '') : '?') . '/>';
        return 'form';
    }
}
class WP_Widget_Wprs_One extends Wprs_Test_Widget {}
class Wprs_Default_Widget extends WP_Widget {}
class Wprs_Widget_Two extends Wprs_Default_Widget {}

const WPRS_WIDGET_OPTIONS = ['widget_wprs_a', 'widget_wprs_b', 'widget_wprs_test_widget', 'widget_wprs_default_widget', 'widget_wprs_one', 'widget_wprs_two', 'widget_wprs_alt'];

/** One WP_Widget program against fresh registries and a clean set of widget options. */
function wprs_widget_class_program(array $in) {
    $saved = [$GLOBALS['wp_registered_sidebars'] ?? [], $GLOBALS['wp_registered_widgets'] ?? [], $GLOBALS['wp_registered_widget_controls'] ?? [],
        $GLOBALS['wp_registered_widget_updates'] ?? [], $GLOBALS['_wp_sidebars_widgets'] ?? null, get_option('sidebars_widgets', '__unset__')];
    $opts = [];
    foreach (WPRS_WIDGET_OPTIONS as $name) { $opts[$name] = get_option($name, '__unset__'); delete_option($name); }
    $GLOBALS['wp_registered_sidebars'] = [];
    $GLOBALS['wp_registered_widgets'] = [];
    $GLOBALS['wp_registered_widget_controls'] = [];
    $GLOBALS['wp_registered_widget_updates'] = [];
    $GLOBALS['_wp_sidebars_widgets'] = null;
    delete_option('sidebars_widgets');
    $calls = [];
    $post_saved = $_POST;
    try {
        $r = wprs_comment_run([], null, null, 1, [], static function () use ($in, &$calls) {
            $hook = $in['filter_hook'];
            $spec = $in['filter'];
            if (null !== $spec && null !== $hook) {
                $accepted = ['widget_display_callback' => 3, 'widget_update_callback' => 4, 'widget_form_callback' => 2, 'in_widget_form' => 3][$hook];
                add_filter($hook, static function (...$args) use (&$calls, $spec, $accepted, $hook) {
                    $seen = array_map(static fn($a) => wprs_url_transport(wprs_sconv($a)), array_slice($args, 0, $accepted));
                    $calls[] = 'in_widget_form' === $hook ? [$hook, $seen] : $seen;
                    return array_key_exists('ret', $spec) ? wprs_value_in($spec['ret']) : $args[0];
                }, 10, $accepted);
            }
            $classes = ['Wprs_Test_Widget', 'Wprs_Default_Widget', 'WP_Widget_Wprs_One', 'Wprs_Widget_Two'];
            $ws = [];
            $out = [];
            foreach ($in['ops'] as $op) {
                $name = array_shift($op);
                $a = array_map('wprs_value_in', $op);
                $w = null;
                if (!in_array($name, ['new', 'set_option', 'set_sidebars'], true)) { $w = $ws[array_shift($a)]; }
                $res = null;
                switch ($name) {
                    case 'new': $cls = $classes[$a[0]]; $ws[] = new $cls($a[1], $a[2], $a[3], $a[4]); break;
                    case 'set_option': update_option($a[0], $a[1]); break;
                    case 'set_sidebars': update_option('sidebars_widgets', $a[0]); break;
                    case 'set_alt': $w->alt_option_name = $a[0]; break;
                    case 'php4':
                        $seen = [];
                        add_action('deprecated_constructor_run', static function (...$p) use (&$seen) { $seen[] = array_slice($p, 0, 3); }, 10, 3);
                        add_filter('deprecated_constructor_trigger_error', '__return_false');
                        $w->WP_Widget($a[0], $a[1], $a[2], $a[3]);
                        $res = $seen;
                        break;
                    case 'dump_props': $res = ['id_base' => $w->id_base, 'name' => $w->name, 'option_name' => $w->option_name, 'widget_options' => $w->widget_options,
                        'control_options' => $w->control_options, 'number' => $w->number, 'id' => $w->id, 'updated' => $w->updated]; break;
                    case 'get_field_name': $res = $w->get_field_name($a[0]); break;
                    case 'get_field_id': $res = $w->get_field_id($a[0]); break;
                    case '_set': $w->_set($a[0]); break;
                    case '_get_display_callback': $res = $w->_get_display_callback(); break;
                    case '_get_update_callback': $res = $w->_get_update_callback(); break;
                    case '_get_form_callback': $res = $w->_get_form_callback(); break;
                    case 'is_preview': $res = $w->is_preview(); break;
                    case 'get_settings': $res = $w->get_settings(); break;
                    case 'save_settings': $w->save_settings($a[0]); break;
                    case '_register': $w->_register(); break;
                    case '_register_one': $a[0] === 'default' ? $w->_register_one() : $w->_register_one($a[0]); break;
                    case 'update': $res = $w->update($a[0], $a[1]); break;
                    case 'form': ob_start(); $r = $w->form($a[0]); $res = [ob_get_clean(), $r]; break;
                    case 'display_callback': ob_start(); $w->display_callback($a[0], $a[1]); $res = ob_get_clean(); break;
                    case 'form_callback': ob_start(); $r = $w->form_callback($a[0]); $res = [ob_get_clean(), $r]; break;
                    case 'update_callback':
                        $_POST = $a[0];
                        $w->update_callback();
                        break;
                }
                $out[] = wprs_sconv($res);
            }
            $options = [];
            foreach (WPRS_WIDGET_OPTIONS as $name) { $options[$name] = get_option($name); }
            return ['results' => $out, 'widgets' => wprs_sconv($GLOBALS['wp_registered_widgets']), 'controls' => wprs_sconv($GLOBALS['wp_registered_widget_controls']),
                'updates' => wprs_sconv($GLOBALS['wp_registered_widget_updates']), 'options' => $options,
                'sidebars_option' => get_option('sidebars_widgets'), 'cache' => $GLOBALS['_wp_sidebars_widgets']];
        });
        $r['hooks'] = $calls;
        return $r;
    } finally {
        $_POST = $post_saved;
        [$GLOBALS['wp_registered_sidebars'], $GLOBALS['wp_registered_widgets'], $GLOBALS['wp_registered_widget_controls'],
            $GLOBALS['wp_registered_widget_updates'], $GLOBALS['_wp_sidebars_widgets']] = array_slice($saved, 0, 5);
        if ('__unset__' === $saved[5]) { delete_option('sidebars_widgets'); } else { update_option('sidebars_widgets', $saved[5]); }
        foreach ($opts as $name => $v) { if ('__unset__' === $v) { delete_option($name); } else { update_option($name, $v); } }
    }
}


class Wprs_Factory_A extends WP_Widget {
    public function __construct() { parent::__construct('wprs_fa', 'FA'); }
}
class Wprs_Factory_B extends WP_Widget {
    public function __construct() { parent::__construct('wprs_fb', 'FB', ['classname' => 'fb']); }
}
const WPRS_FACTORY_OPTIONS = ['widget_wprs_fa', 'widget_wprs_fb', 'widget_wprs_a', 'widget_wprs_b', 'widget_wprs_x', 'widget_wprs_test_widget'];

/** One WP_Widget_Factory program against fresh registries and widget options. */
function wprs_widget_factory_program(array $in) {
    $saved = [$GLOBALS['wp_registered_widgets'] ?? [], $GLOBALS['wp_registered_widget_controls'] ?? [], $GLOBALS['wp_registered_widget_updates'] ?? [],
        $GLOBALS['_wp_sidebars_widgets'] ?? null, get_option('sidebars_widgets', '__unset__'), $GLOBALS['wp_actions']['widgets_init'] ?? null];
    $opts = [];
    foreach (WPRS_FACTORY_OPTIONS as $name) { $opts[$name] = get_option($name, '__unset__'); delete_option($name); }
    $GLOBALS['wp_registered_widgets'] = [];
    $GLOBALS['wp_registered_widget_controls'] = [];
    $GLOBALS['wp_registered_widget_updates'] = [];
    $GLOBALS['_wp_sidebars_widgets'] = null;
    delete_option('sidebars_widgets');
    unset($GLOBALS['wp_actions']['widgets_init']);
    try {
        return wprs_comment_run([], null, null, 1, [], static function () use ($in) {
            unset($GLOBALS['wp_filter']['widgets_init']);
            $classes = ['Wprs_Test_Widget', 'Wprs_Default_Widget'];
            $objs = [];
            $factory = null;
            $norm = static function ($key) use (&$objs) {
                foreach ($objs as $i => $o) { if ('spl_object_id:' . spl_object_id($o) === $key) { return 'spl_object_id:' . $i; } }
                return $key;
            };
            $mark = static function ($o) use (&$objs) {
                if (null === $o) { return null; }
                $i = array_search($o, $objs, true);
                return ['__widget' => false === $i ? $o->id_base : $i];
            };
            $out = [];
            foreach ($in['ops'] as $op) {
                $name = array_shift($op);
                $a = array_map('wprs_value_in', $op);
                $res = null;
                switch ($name) {
                    case 'factory_new': $factory = new WP_Widget_Factory(); break;
                    case 'new': $cls = $classes[$a[0]]; $objs[] = new $cls($a[1], $a[2], [], []); break;
                    case 'register_obj': $factory->register($objs[$a[0]]); break;
                    case 'register_class': $factory->register($a[0]); break;
                    case 'unregister_obj': $factory->unregister($objs[$a[0]]); break;
                    case 'unregister_class': $factory->unregister($a[0]); break;
                    case 'preregister': wp_register_sidebar_widget($a[0], 'N', 'wprs_wcb_a'); break;
                    case 'set_option': update_option($a[0], $a[1]); break;
                    case 'factory_php4':
                        $seen = [];
                        add_action('deprecated_constructor_run', static function (...$p) use (&$seen) { $seen[] = array_slice($p, 0, 3); }, 10, 3);
                        add_filter('deprecated_constructor_trigger_error', '__return_false');
                        $factory->WP_Widget_Factory();
                        $res = $seen;
                        break;
                    case 'register_widgets': $factory->_register_widgets(); break;
                    case 'do_init': do_action('widgets_init'); break;
                    case 'has_init': $res = has_action('widgets_init', [$factory, '_register_widgets']); break;
                    case 'get_widget_key': $res = $norm($factory->get_widget_key($a[0])); break;
                    case 'get_widget_object': $res = $mark($factory->get_widget_object($a[0])); break;
                    case 'dump': $res = ['keys' => array_map($norm, array_keys($factory->widgets)), 'bases' => array_values(array_map(static fn($w) => $w->id_base, $factory->widgets))]; break;
                }
                $out[] = wprs_sconv($res);
            }
            $options = [];
            foreach (WPRS_FACTORY_OPTIONS as $name) { $options[$name] = get_option($name); }
            return ['results' => $out, 'widgets' => wprs_sconv($GLOBALS['wp_registered_widgets']), 'controls' => wprs_sconv($GLOBALS['wp_registered_widget_controls']),
                'updates' => wprs_sconv($GLOBALS['wp_registered_widget_updates']), 'options' => $options, 'cache' => $GLOBALS['_wp_sidebars_widgets']];
        });
    } finally {
        [$GLOBALS['wp_registered_widgets'], $GLOBALS['wp_registered_widget_controls'], $GLOBALS['wp_registered_widget_updates'], $GLOBALS['_wp_sidebars_widgets']] = array_slice($saved, 0, 4);
        if ('__unset__' === $saved[4]) { delete_option('sidebars_widgets'); } else { update_option('sidebars_widgets', $saved[4]); }
        if (null === $saved[5]) { unset($GLOBALS['wp_actions']['widgets_init']); } else { $GLOBALS['wp_actions']['widgets_init'] = $saved[5]; }
        foreach ($opts as $name => $v) { if ('__unset__' === $v) { delete_option($name); } else { update_option($name, $v); } }
    }
}


class Wprs_Dyn_A extends Wprs_Test_Widget {
    public function __construct() { parent::__construct('wprs_da', 'Dyn A'); }
}
class Wprs_Dyn_B extends Wprs_Test_Widget {
    public function __construct() { parent::__construct('wprs_db', 'Dyn B', ['classname' => 'dyn-b']); }
}
function wprs_dyn_cb(...$p) {
    echo '<cb ' . ($p[0]['before_widget'] ?? '') . '|' . ($p[0]['widget_id'] ?? '') . '|' . ($p[0]['widget_name'] ?? '') . '|' . count($p) . '|' . (is_array($p[1] ?? null) ? ($p[1]['number'] ?? '-') : '-') . '|' . ($p[0]['after_widget'] ?? '') . '>';
}
const WPRS_RUNTIME_OPTIONS = ['widget_wprs_da', 'widget_wprs_db'];

/** One widgets.php runtime program (register_widget, the_widget, dynamic_sidebar). */
function wprs_widget_runtime_program(array $in) {
    $saved = [$GLOBALS['wp_registered_sidebars'] ?? [], $GLOBALS['wp_registered_widgets'] ?? [], $GLOBALS['wp_registered_widget_controls'] ?? [],
        $GLOBALS['wp_registered_widget_updates'] ?? [], $GLOBALS['_wp_sidebars_widgets'] ?? null, get_option('sidebars_widgets', '__unset__'),
        $GLOBALS['wp_actions']['widgets_init'] ?? null, $GLOBALS['wp_widget_factory'] ?? null];
    $opts = [];
    foreach (WPRS_RUNTIME_OPTIONS as $name) { $opts[$name] = get_option($name, '__unset__'); delete_option($name); }
    $GLOBALS['wp_registered_sidebars'] = [];
    $GLOBALS['wp_registered_widgets'] = [];
    $GLOBALS['wp_registered_widget_controls'] = [];
    $GLOBALS['wp_registered_widget_updates'] = [];
    $GLOBALS['_wp_sidebars_widgets'] = null;
    delete_option('sidebars_widgets');
    unset($GLOBALS['wp_actions']['widgets_init']);
    $calls = [];
    try {
        $r = wprs_comment_run([], null, null, 1, [], static function () use ($in, &$calls) {
            unset($GLOBALS['wp_filter']['widgets_init']);
            $GLOBALS['wp_widget_factory'] = new WP_Widget_Factory();
            $hook = $in['filter_hook'];
            $spec = $in['filter'];
            if (null !== $spec && null !== $hook) {
                $accepted = ['dynamic_sidebar_before' => 2, 'dynamic_sidebar_after' => 2, 'dynamic_sidebar_has_widgets' => 2, 'dynamic_sidebar_params' => 1,
                    'dynamic_sidebar' => 1, 'the_widget' => 3, 'widget_display_callback' => 3, 'doing_it_wrong_run' => 3][$hook];
                add_filter($hook, static function (...$args) use (&$calls, $spec, $accepted, $hook) {
                    $calls[] = [$hook, array_map(static fn($a) => wprs_url_transport(wprs_sconv($a)), array_slice($args, 0, $accepted))];
                    return array_key_exists('ret', $spec) ? wprs_value_in($spec['ret']) : $args[0];
                }, 10, $accepted);
            }
            $out = [];
            foreach ($in['ops'] as $op) {
                $name = array_shift($op);
                $a = array_map('wprs_value_in', $op);
                $res = null;
                switch ($name) {
                    case 'register_sidebar': register_sidebar($a[0]); break;
                    case 'set_option': update_option($a[0], $a[1]); break;
                    case 'set_sidebars': update_option('sidebars_widgets', $a[0]); break;
                    case 'register_widget': register_widget($a[0]); break;
                    case 'unregister_widget': unregister_widget($a[0]); break;
                    case 'init': $GLOBALS['wp_widget_factory']->_register_widgets(); break;
                    case 'preregister': wp_register_sidebar_widget($a[0], $a[1], $a[2], $a[3], ...array_slice($a, 4)); break;
                    case 'keys': $res = array_keys($GLOBALS['wp_widget_factory']->widgets); break;
                    case 'dynamic_sidebar': ob_start(); $r = dynamic_sidebar($a[0]); $res = [ob_get_clean(), $r]; break;
                    case 'the_widget': ob_start(); the_widget($a[0], $a[1], $a[2]); $res = ob_get_clean(); break;
                }
                $out[] = wprs_sconv($res);
            }
            $options = [];
            foreach (WPRS_RUNTIME_OPTIONS as $name) { $options[$name] = get_option($name); }
            return ['results' => $out, 'widgets' => wprs_sconv($GLOBALS['wp_registered_widgets']), 'options' => $options, 'cache' => $GLOBALS['_wp_sidebars_widgets']];
        });
        $r['hooks'] = $calls;
        return $r;
    } finally {
        [$GLOBALS['wp_registered_sidebars'], $GLOBALS['wp_registered_widgets'], $GLOBALS['wp_registered_widget_controls'],
            $GLOBALS['wp_registered_widget_updates'], $GLOBALS['_wp_sidebars_widgets']] = array_slice($saved, 0, 5);
        if ('__unset__' === $saved[5]) { delete_option('sidebars_widgets'); } else { update_option('sidebars_widgets', $saved[5]); }
        if (null === $saved[6]) { unset($GLOBALS['wp_actions']['widgets_init']); } else { $GLOBALS['wp_actions']['widgets_init'] = $saved[6]; }
        $GLOBALS['wp_widget_factory'] = $saved[7];
        foreach ($opts as $name => $v) { if ('__unset__' === $v) { delete_option($name); } else { update_option($name, $v); } }
    }
}


/** One register_rest_route / rest_handle_options_request program against a fresh global server. */
function wprs_rest_route_program(array $in) {
    $saved = [$GLOBALS['wp_rest_server'] ?? null, $GLOBALS['wp_actions']['rest_api_init'] ?? null];
    if ($in['init']) { $GLOBALS['wp_actions']['rest_api_init'] = 1; } else { unset($GLOBALS['wp_actions']['rest_api_init']); }
    $calls = [];
    try {
        $r = wprs_comment_run([], null, null, 1, [], static function () use ($in, &$calls) {
            // Only the oracle's own callbacks run on the hooks under test.
            unset($GLOBALS['wp_filter']['rest_authentication_errors'], $GLOBALS['wp_filter']['wp_is_rest_endpoint']);
            $GLOBALS['wp_rest_server'] = new WP_REST_Server();
            $server = $GLOBALS['wp_rest_server'];
            add_filter('rest_url', static fn($url, $path) => 'rest:' . $path, 10, 2);
            add_action('doing_it_wrong_run', static function (...$args) use (&$calls) {
                $calls[] = ['doing_it_wrong_run', array_map('wprs_url_transport', array_slice($args, 0, 3))];
            }, 10, 3);
            $hook = $in['filter_hook'];
            $spec = $in['filter'];
            if (null !== $spec && null !== $hook) {
                add_filter($hook, static function (...$args) use (&$calls, $spec, $hook) {
                    $calls[] = [$hook, [wprs_url_transport(wprs_sconv($args[0]))]];
                    return array_key_exists('ret', $spec) ? wprs_value_in($spec['ret']) : $args[0];
                }, 10, 1);
            }
            $out = [];
            foreach ($in['ops'] as $op) {
                $name = array_shift($op);
                $a = array_map('wprs_value_in', $op);
                $res = null;
                switch ($name) {
                    case 'register_rest_route': $res = register_rest_route($a[0], $a[1], $a[2], $a[3]); break;
                    case 'get_routes': $res = $server->get_routes(); break;
                    case 'check_authentication': $res = $server->check_authentication(); break;
                    case 'is_rest_endpoint':
                        $p = new ReflectionProperty($server, 'dispatching_requests');
                        $p->setAccessible(true);
                        $p->setValue($server, array_fill(0, (int) $a[0], null));
                        $res = wp_is_rest_endpoint();
                        break;
                    case 'options':
                        $req = new WP_REST_Request($a[1], $a[2]);
                        $got = rest_handle_options_request($a[0], $server, $req);
                        $res = $got instanceof WP_REST_Response
                            ? ['data' => $got->get_data(), 'matched' => $got->get_matched_route(), 'status' => $got->get_status(),
                               'url_params' => $req->get_url_params(), 'attributes' => $req->get_attributes()]
                            : ['same' => $got];
                        break;
                }
                $out[] = wprs_sconv($res);
            }
            return $out;
        });
        $r['calls'] = $calls;
        return $r;
    } finally {
        $GLOBALS['wp_rest_server'] = $saved[0];
        if (null === $saved[1]) { unset($GLOBALS['wp_actions']['rest_api_init']); } else { $GLOBALS['wp_actions']['rest_api_init'] = $saved[1]; }
    }
}


/** One WP_Comment_Query program over the hermetic methods. */
function wprs_comment_query_program(array $in) {
    $calls = [];
    $r = wprs_comment_run([], null, null, 1, [], static function () use ($in, &$calls) {
        unset($GLOBALS['wp_filter']['parse_comment_query']);
        add_action('parse_comment_query', static function ($q) use (&$calls) {
            $calls[] = ['parse_comment_query', [wprs_url_transport(wprs_sconv($q))]];
        });
        $q = new WP_Comment_Query();
        $out = [['defaults' => $q->query_var_defaults, 'vars' => $q->query_vars]];
        foreach ($in['ops'] as $op) {
            $name = array_shift($op);
            $a = array_map('wprs_value_in', $op);
            switch ($name) {
                case 'parse_query': $q->parse_query($a[0]); $out[] = $q->query_vars; break;
                case 'parse_order':
                    $m = new ReflectionMethod($q, 'parse_order');
                    $m->setAccessible(true);
                    $out[] = $m->invoke($q, $a[0]);
                    break;
                case '__call': $out[] = $q->{$a[0]}(); break;
            }
        }
        return $out;
    });
    $r['calls'] = $calls;
    return $r;
}


/** `new $class()` for a core widget class: its properties and the hooks it added. */
function wprs_core_widget_program(array $in) {
    $saved = [$GLOBALS['wp_registered_widgets'] ?? [], $GLOBALS['_wp_sidebars_widgets'] ?? null, get_option('sidebars_widgets', '__unset__')];
    $GLOBALS['wp_registered_widgets'] = [];
    $GLOBALS['_wp_sidebars_widgets'] = null;
    delete_option('sidebars_widgets');
    if (null !== $in['sidebars']) { update_option('sidebars_widgets', wprs_value_in($in['sidebars'])); }
    try {
        return wprs_comment_run([], null, null, 1, [], static function () use ($in) {
            $class = $in['class'];
            $w = new $class();
            $hooks = [];
            foreach ([['is_wide_widget_in_customizer', 'set_is_wide_widget_in_customizer'], ['wp_head', 'recent_comments_style']] as [$hook, $method]) {
                $p = has_filter($hook, [$w, $method]);
                if (false !== $p) { $hooks[] = [$hook, $method, $p]; }
            }
            return ['id_base' => $w->id_base, 'name' => $w->name, 'option_name' => $w->option_name, 'alt_option_name' => $w->alt_option_name,
                'widget_options' => $w->widget_options, 'control_options' => $w->control_options, 'number' => $w->number, 'id' => $w->id,
                'updated' => $w->updated, 'hooks' => $hooks];
        });
    } finally {
        [$GLOBALS['wp_registered_widgets'], $GLOBALS['_wp_sidebars_widgets']] = array_slice($saved, 0, 2);
        if ('__unset__' === $saved[2]) { delete_option('sidebars_widgets'); } else { update_option('sidebars_widgets', $saved[2]); }
    }
}


const WPRS_CAPTURE_OPTIONS = ['wprs_cap_a', 'wprs_cap_b', '_transient_wprs_cap'];

/** One WP_Customize_Widgets program over its hermetic methods. */
function wprs_customize_widgets_program(array $in) {
    require_once ABSPATH . WPINC . '/class-wp-customize-manager.php';
    require_once ABSPATH . WPINC . '/class-wp-customize-widgets.php';
    $saved = [$GLOBALS['wp_registered_sidebars'] ?? [], $GLOBALS['wp_registered_widgets'] ?? [], $GLOBALS['wp_registered_widget_controls'] ?? [],
        $GLOBALS['wp_registered_widget_updates'] ?? [], $GLOBALS['wp_widget_factory'] ?? null, $GLOBALS['_wp_theme_features'] ?? []];
    $opts = [];
    foreach (WPRS_CAPTURE_OPTIONS as $name) { $opts[$name] = get_option($name, '__unset__'); delete_option($name); }
    $GLOBALS['wp_registered_sidebars'] = [];
    $GLOBALS['wp_registered_widgets'] = [];
    $GLOBALS['wp_registered_widget_controls'] = [];
    $GLOBALS['wp_registered_widget_updates'] = [];
    $calls = [];
    try {
        $r = wprs_comment_run([], null, null, 1, [], static function () use ($in, &$calls) {
            unset($GLOBALS['wp_filter']['is_wide_widget_in_customizer'], $GLOBALS['wp_filter']['widget_customizer_setting_args']);
            $GLOBALS['wp_widget_factory'] = new WP_Widget_Factory();
            if ($in['supports']) { add_theme_support('customize-selective-refresh-widgets'); } else { remove_theme_support('customize-selective-refresh-widgets'); }
            $manager = new WP_Customize_Manager();
            $cw = $manager->widgets ?? new WP_Customize_Widgets($manager);
            if (null !== $in['filter_hook']) {
                $spec = $in['filter'];
                $hook = $in['filter_hook'];
                add_filter($hook, static function (...$args) use (&$calls, $spec, $hook) {
                    $calls[] = [$hook, array_map(static fn($a) => wprs_url_transport(wprs_sconv($a)), array_slice($args, 0, 2))];
                    return array_key_exists('ret', $spec) ? wprs_value_in($spec['ret']) : $args[0];
                }, 10, 2);
            }
            $call = static function ($name, ...$a) use ($cw) {
                $m = new ReflectionMethod($cw, $name);
                $m->setAccessible(true);
                return $m->invoke($cw, ...$a);
            };
            $prop = static function ($name, $value = null, $set = false) use ($cw) {
                $p = new ReflectionProperty($cw, $name);
                $p->setAccessible(true);
                if ($set) { $p->setValue($cw, $value); }
                return $p->getValue($cw);
            };
            $out = [];
            foreach ($in['ops'] as $op) {
                $name = array_shift($op);
                $a = array_map('wprs_value_in', $op);
                ob_start();
                switch ($name) {
                    case 'register_sidebar': register_sidebar(['id' => $a[0], 'name' => $a[0]]); $res = null; break;
                    case 'control': wp_register_widget_control($a[0], 'N', 'wprs_wcb_a', ['width' => $a[1]]); $res = null; break;
                    case 'widget': wp_register_sidebar_widget($a[0], 'N', 'wprs_wcb_a'); $res = null; break;
                    case 'register_widget': register_widget($a[0]); $res = null; break;
                    case 'set_context_number': $prop('context_sidebar_instance_number', $a[0], true); $res = null; break;
                    case 'set_rendering': $prop('rendering_widget_id', $a[0], true); $prop('rendering_sidebar_id', $a[1], true); $res = null; break;
                    case 'update_option': $res = update_option($a[0], $a[1]); break;
                    case 'get_option': $res = get_option($a[0]); break;
                    case 'tally_sidebars_via_is_active_sidebar_calls':
                    case 'tally_sidebars_via_dynamic_sidebar_calls':
                    case 'get_captured_option':
                    case 'capture_filter_pre_update_option':
                    case 'get_setting_args':
                        $res = $call($name, ...$a); break;
                    case 'capture_filter_pre_get_option':
                        $GLOBALS['wp_current_filter'][] = 'pre_option_' . $a[0];
                        try { $res = $call($name, $a[1]); } finally { array_pop($GLOBALS['wp_current_filter']); }
                        break;
                    default: $res = $call($name, ...$a);
                }
                $printed = ob_get_clean();
                $out[] = [wprs_sconv($res), $printed];
            }
            $state = [];
            foreach (['rendered_sidebars', 'rendered_widgets', 'selective_refreshable_widgets', 'before_widget_tags_seen', 'sidebar_instance_count',
                      'context_sidebar_instance_number', 'current_dynamic_sidebar_id_stack', '_captured_options', '_is_capturing_option_updates'] as $p) {
                $state[$p] = $prop($p);
            }
            $options = [];
            foreach (WPRS_CAPTURE_OPTIONS as $o) { $options[$o] = get_option($o); }
            return ['results' => $out, 'state' => $state, 'options' => $options];
        });
        $r['calls'] = $calls;
        return $r;
    } finally {
        [$GLOBALS['wp_registered_sidebars'], $GLOBALS['wp_registered_widgets'], $GLOBALS['wp_registered_widget_controls'],
            $GLOBALS['wp_registered_widget_updates'], $GLOBALS['wp_widget_factory'], $GLOBALS['_wp_theme_features']] = $saved;
        foreach ($opts as $name => $v) { if ('__unset__' === $v) { delete_option($name); } else { update_option($name, $v); } }
    }
}


/** One program over the hermetic WP_Customize_Manager helpers. */
function wprs_customize_manager_program(array $in) {
    require_once ABSPATH . WPINC . '/class-wp-customize-manager.php';
    $saved = [$GLOBALS['_wp_theme_features'] ?? [], $_REQUEST];
    $calls = [];
    try {
        $r = wprs_comment_run([], null, null, 1, [], static function () use ($in, &$calls) {
            $m = new WP_Customize_Manager();
            unset($GLOBALS['wp_filter']['deprecated_function_run'], $GLOBALS['wp_filter']['wp_doing_ajax']);
            add_action('deprecated_function_run', static function (...$a) use (&$calls) {
                $calls[] = ['deprecated_function_run', array_map('wprs_url_transport', $a)];
            }, 10, 3);
            $call = static function ($name, ...$a) use ($m) {
                $r = new ReflectionMethod($m, $name);
                $r->setAccessible(true);
                return $r->invoke($m, ...$a);
            };
            $out = [];
            foreach ($in['ops'] as $op) {
                $name = array_shift($op);
                $a = array_map('wprs_value_in', $op);
                switch ($name) {
                    case 'header_textcolor':
                        remove_theme_support('custom-header');
                        if (null !== $a[1]) { add_theme_support('custom-header', ['default-text-color' => $a[1]]); }
                        $res = $m->_sanitize_header_textcolor($a[0]);
                        break;
                    case 'background': $res = $m->_sanitize_background_setting($a[0], (object) ['id' => $a[1]]); break;
                    case 'external_valid': $v = new WP_Error(); $res = $m->_validate_external_header_video($v, $a[0])->errors; break;
                    case 'external_sanitize': $res = $m->_sanitize_external_header_video($a[0]); break;
                    case 'cmp': $res = $call('_cmp_priority', (object) ['priority' => $a[0], 'instance_number' => $a[1]], (object) ['priority' => $a[2], 'instance_number' => $a[3]]); break;
                    case 'stub': $res = $m->{$a[0]}(); break;
                    case 'remove_sig': $res = $m->remove_preview_signature($a[0]); break;
                    case 'redirect_status':
                        $p = new ReflectionProperty($m, 'previewing');
                        $p->setAccessible(true);
                        $p->setValue($m, $a[1]);
                        $res = $m->wp_redirect_status($a[0]);
                        break;
                    case 'autofocus': $m->set_autofocus($a[0]); $res = $m->get_autofocus(); break;
                    case 'settings_previewed': $res = $m->settings_previewed(); break;
                    case 'doing_ajax':
                        $ajax = $a[1];
                        add_filter('wp_doing_ajax', static fn() => $ajax);
                        if (null === $a[2]) { unset($_REQUEST['action']); } else { $_REQUEST['action'] = $a[2]; }
                        $res = $m->doing_ajax($a[0]);
                        remove_all_filters('wp_doing_ajax');
                        break;
                }
                $out[] = wprs_sconv($res);
            }
            return $out;
        });
        $r['calls'] = $calls;
        return $r;
    } finally {
        $GLOBALS['_wp_theme_features'] = $saved[0];
        $_REQUEST = $saved[1];
    }
}


/** WP_Widget_RSS::form() / update() without fetching feeds. */
function wprs_rss_widget_program(array $in) {
    return wprs_comment_run([], null, null, 1, [], static function () use ($in) {
        $w = new WP_Widget_RSS();
        $w->_set(wprs_value_in($in['number']));
        if ('form' === $in['op']) {
            ob_start();
            $w->form(wprs_value_in($in['instance']));
            return ob_get_clean();
        }
        return $w->update(wprs_value_in($in['new']), wprs_value_in($in['old']));
    });
}


/** WP_REST_Request::from_url() with rest_url() pinned to a fixed root. */
function wprs_from_url_program(array $in) {
    $root = $in['pretty'] ? 'http://x.test/wp-json/' : 'http://x.test/index.php?rest_route=/';
    $calls = [];
    $r = wprs_comment_run(['permalink_structure' => $in['pretty'] ? '/%postname%/' : ''], null, null, 1, [], static function () use ($in, $root, &$calls) {
        unset($GLOBALS['wp_filter']['rest_request_from_url']);
        add_filter('rest_url', static fn() => $root, PHP_INT_MAX);
        if (null !== $in['filter']) {
            $spec = $in['filter'];
            add_filter('rest_request_from_url', static function ($req, $url) use (&$calls, $spec) {
                $calls[] = [wprs_url_transport(wprs_sconv($req)), wprs_url_transport($url)];
                return array_key_exists('ret', $spec) ? wprs_value_in($spec['ret']) : $req;
            }, 10, 2);
        }
        $req = WP_REST_Request::from_url(wprs_value_in($in['url']));
        return $req instanceof WP_REST_Request ? [$req->get_method(), $req->get_route(), $req->get_query_params()] : wprs_sconv($req);
    });
    $r['calls'] = $calls;
    return $r;
}

/** One WP_REST_Response program. */
function wprs_response_program(array $in) {
    return wprs_comment_run([], $in['curie_filter'] ?? null, 'rest_response_link_curies', 1, [], static function () use ($in) {
        $r = new WP_REST_Response(wprs_value_in($in['data']), wprs_value_in($in['status']), wprs_value_in($in['headers']));
        $out = [];
        foreach ($in['ops'] as $op) {
            $name = array_shift($op);
            $a = array_map('wprs_value_in', $op);
            $res = match ($name) {
                'get_data' => $r->get_data(), 'set_data' => $r->set_data($a[0]), 'get_headers' => $r->get_headers(),
                'set_headers' => $r->set_headers($a[0]), 'header' => $r->header($a[0], $a[1], $a[2]),
                'get_status' => $r->get_status(), 'set_status' => $r->set_status($a[0]), 'jsonSerialize' => $r->jsonSerialize(),
                'add_link' => $r->add_link($a[0], $a[1], $a[2]), 'remove_link' => $r->remove_link($a[0], $a[1]),
                'add_links' => $r->add_links($a[0]), 'get_links' => $r->get_links(),
                'link_header' => $r->link_header($a[0], $a[1], $a[2]), 'get_matched_route' => $r->get_matched_route(),
                'set_matched_route' => $r->set_matched_route($a[0]), 'get_matched_handler' => $r->get_matched_handler(),
                'set_matched_handler' => $r->set_matched_handler($a[0]), 'is_error' => $r->is_error(),
                'as_error' => (static function () use ($r) { $e = $r->as_error(); return null === $e ? null : ['errors' => $e->errors, 'error_data' => $e->error_data]; })(),
                'get_curies' => $r->get_curies(),
            };
            $out[] = $res;
        }
        return $out;
    });
}

/** Run one WP_REST_Request program: build the request, apply each op, record every result. */
function wprs_request_program(array $in) {
    $opts = ['permalink_structure' => $in['permalink'] ? '/%postname%/' : ''];
    return wprs_comment_run($opts, $in['order_filter'], 'rest_request_parameter_order', 1, [], static function () use ($in) {
        $req = new WP_REST_Request(hex2bin($in['method']['hex']), hex2bin($in['route']['hex']), wprs_value_in($in['attributes']));
        $protected = static function (string $name) use ($req) {
            $m = new ReflectionMethod($req, $name);
            $m->setAccessible(true);
            return $m->invoke($req);
        };
        $out = [];
        foreach ($in['ops'] as $op) {
            $name = array_shift($op);
            $a = array_map('wprs_value_in', $op);
            try {
                $res = match ($name) {
                    'get_method' => $req->get_method(),
                    'set_method' => $req->set_method($a[0]),
                    'is_method' => $req->is_method($a[0]),
                    'get_headers' => $req->get_headers(),
                    'canonicalize_header_name' => WP_REST_Request::canonicalize_header_name($a[0]),
                    'get_header' => $req->get_header($a[0]),
                    'get_header_as_array' => $req->get_header_as_array($a[0]),
                    'set_header' => $req->set_header($a[0], $a[1]),
                    'add_header' => $req->add_header($a[0], $a[1]),
                    'remove_header' => $req->remove_header($a[0]),
                    'set_headers' => $req->set_headers($a[0], $a[1]),
                    'get_content_type' => $req->get_content_type(),
                    'is_json_content_type' => $req->is_json_content_type(),
                    'get_parameter_order' => $protected('get_parameter_order'),
                    'parse_json_params' => $protected('parse_json_params'),
                    'parse_body_params' => $protected('parse_body_params'),
                    'get_param' => $req->get_param($a[0]),
                    'has_param' => $req->has_param($a[0]),
                    'set_param' => $req->set_param($a[0], $a[1]),
                    'get_params' => $req->get_params(),
                    'get_url_params' => $req->get_url_params(),
                    'set_url_params' => $req->set_url_params($a[0]),
                    'get_query_params' => $req->get_query_params(),
                    'set_query_params' => $req->set_query_params($a[0]),
                    'get_body_params' => $req->get_body_params(),
                    'set_body_params' => $req->set_body_params($a[0]),
                    'get_file_params' => $req->get_file_params(),
                    'set_file_params' => $req->set_file_params($a[0]),
                    'get_default_params' => $req->get_default_params(),
                    'set_default_params' => $req->set_default_params($a[0]),
                    'get_body' => $req->get_body(),
                    'set_body' => $req->set_body($a[0]),
                    'get_json_params' => $req->get_json_params(),
                    'get_route' => $req->get_route(),
                    'set_route' => $req->set_route($a[0]),
                    'get_attributes' => $req->get_attributes(),
                    'set_attributes' => $req->set_attributes($a[0]),
                    'sanitize_params' => $req->sanitize_params(),
                    'has_valid_params' => $req->has_valid_params(),
                    'offsetExists' => $req->offsetExists($a[0]),
                    'offsetGet' => $req->offsetGet($a[0]),
                    'offsetSet' => $req->offsetSet($a[0], $a[1]),
                    'offsetUnset' => $req->offsetUnset($a[0]),
                };
            } catch (Throwable $e) {
                $res = ['__throw' => get_class($e)];
            }
            $out[] = wprs_conv($res);
        }
        return $out;
    });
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
        'wp_strip_inline_note_markers' => ['result' => wprs_url_transport(wp_strip_inline_note_markers(hex2bin($in['html']['hex']))), 'calls' => []],
        'wp_check_widget_editor_deps' => (static function () use ($in) {
            $saved = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            $scripts = wp_scripts();
            $styles = wp_styles();
            $saved_queues = [$scripts->queue, $styles->queue];
            $calls = [];
            try {
                $scripts->queue = $in['scripts'];
                $styles->queue = $in['styles'];
                add_action('doing_it_wrong_run', static function (...$args) use (&$calls) { $calls[] = ['doing_it_wrong_run', array_map('wprs_url_transport', $args)]; }, 10, 3);
                add_filter('doing_it_wrong_trigger_error', '__return_false');
                wp_check_widget_editor_deps();
                return ['result' => null, 'calls' => $calls];
            } finally {
                [$scripts->queue, $styles->queue] = $saved_queues;
                $GLOBALS['wp_filter'] = $saved;
            }
        })(),
        'check_comment_flood_db' => (static function () use ($in) {
            $saved = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            try {
                unset($GLOBALS['wp_filter']['wp_is_comment_flood']);
                foreach ($in['pre'] as $priority) { add_filter('wp_is_comment_flood', 'wp_check_comment_flood', $priority, 5); }
                for ($i = 0; $i < $in['times']; $i++) { check_comment_flood_db(); }
                $seen = [];
                foreach ([5, 10, 15] as $priority) { $seen[] = isset($GLOBALS['wp_filter']['wp_is_comment_flood']->callbacks[$priority]['wp_check_comment_flood']); }
                $seen[] = has_filter('wp_is_comment_flood', 'wp_check_comment_flood');
                $seen[] = has_filter('wp_is_comment_flood');
                $count = 0;
                foreach ($GLOBALS['wp_filter']['wp_is_comment_flood']->callbacks ?? [] as $callbacks) { $count += count($callbacks); }
                $seen[] = $count;
                return ['result' => wprs_url_transport($seen), 'calls' => []];
            } finally {
                $GLOBALS['wp_filter'] = $saved;
            }
        })(),
        'wp_create_initial_comment_meta' => (static function () use ($in) {
            $saved_keys = $GLOBALS['wp_meta_keys'] ?? null;
            $saved = array_map(fn($v) => is_object($v) ? clone $v : $v, $GLOBALS['wp_filter']);
            $GLOBALS['wp_meta_keys'] = [];
            try {
                if (!empty($in['pre'])) {
                    register_meta('comment', '_wp_note_status', ['type' => 'integer', 'description' => 'old']);
                }
                wp_create_initial_comment_meta();
                $mark = static function ($v) use (&$mark) {
                    if ($v instanceof Closure) { return (object) ['__php_class' => 'Closure', '__php_properties' => []]; }
                    return is_array($v) ? array_map($mark, $v) : $v;
                };
                return ['result' => wprs_url_transport($mark(get_registered_meta_keys('comment'))), 'calls' => []];
            } finally {
                $GLOBALS['wp_meta_keys'] = $saved_keys;
                $GLOBALS['wp_filter'] = $saved;
            }
        })(),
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
        'rest_is_array' => rest_is_array(wprs_value_in($in['value'])),
        'rest_is_object' => rest_is_object(wprs_value_in($in['value'])),
        'rest_sanitize_array' => wprs_url_transport(rest_sanitize_array(wprs_value_in($in['value']))),
        'rest_sanitize_object' => wprs_url_transport(rest_sanitize_object(wprs_value_in($in['value']))),
        'rest_is_ip_address' => wprs_url_transport(rest_is_ip_address(hex2bin($in['ip']['hex']))),
        'rest_parse_hex_color' => wprs_url_transport(rest_parse_hex_color(hex2bin($in['color']['hex']))),
        'rest_are_values_equal' => rest_are_values_equal(wprs_value_in($in['a']), wprs_value_in($in['b'])),
        'rest_stabilize_value' => wprs_url_transport(rest_stabilize_value(wprs_value_in($in['value']))),
        'rest_get_best_type_for_value' => rest_get_best_type_for_value(
            wprs_value_in($in['value']), array_map(static fn($t) => hex2bin($t['hex']), $in['types'])
        ),
        'rest_validate_array_contains_unique_items' => rest_validate_array_contains_unique_items(wprs_value_in($in['items'])),
        'rest_get_allowed_schema_keywords' => wprs_url_transport(rest_get_allowed_schema_keywords()),
        'rest_default_additional_properties_to_false' => wprs_url_transport(rest_default_additional_properties_to_false(wprs_value_in($in['schema']))),
        'rest_validate_json_schema_pattern' => rest_validate_json_schema_pattern(hex2bin($in['pattern']['hex']), hex2bin($in['value']['hex'])),
        'rest_find_matching_pattern_property_schema' => wprs_url_transport(
            rest_find_matching_pattern_property_schema(hex2bin($in['property']['hex']), wprs_value_in($in['args']))
        ),
        'rest_get_url_prefix' => wprs_comment_run([], $in['filter'], 'rest_url_prefix', 1, [], static fn() => rest_get_url_prefix()),
        'rest_validate_null_value_from_schema' => wprs_rest_result(rest_validate_null_value_from_schema(wprs_value_in($in['value']), hex2bin($in['param']['hex']))),
        'rest_validate_boolean_value_from_schema' => wprs_rest_result(rest_validate_boolean_value_from_schema(wprs_value_in($in['value']), hex2bin($in['param']['hex']))),
        'rest_validate_value_from_schema', 'rest_validate_enum', 'rest_validate_string_value_from_schema',
        'rest_validate_integer_value_from_schema', 'rest_validate_number_value_from_schema',
        'rest_validate_array_value_from_schema', 'rest_validate_object_value_from_schema' => wprs_rest_result(
            $function(wprs_value_in($in['value']), wprs_value_in($in['schema']), hex2bin($in['param']['hex']))
        ),
        'rest_sanitize_value_from_schema' => wprs_url_transport(wprs_conv(
            rest_sanitize_value_from_schema(wprs_value_in($in['value']), wprs_value_in($in['schema']), hex2bin($in['param']['hex']))
        )),
        'rest_find_any_matching_schema', 'rest_find_one_matching_schema' => wprs_url_transport(wprs_conv(
            $function(wprs_value_in($in['value']), wprs_value_in($in['schema']), hex2bin($in['param']['hex']))
        )),
        'rest_handle_multi_type_schema' => wprs_url_transport(rest_handle_multi_type_schema(
            wprs_value_in($in['value']), wprs_value_in($in['schema']), hex2bin($in['param']['hex'])
        )),
        'rest_is_field_included' => rest_is_field_included(hex2bin($in['field']['hex']), array_map(static fn($f) => hex2bin($f['hex']), $in['fields'])),
        'rest_get_avatar_sizes' => wprs_comment_run([], $in['filter'], 'rest_avatar_sizes', 1, [], static fn() => rest_get_avatar_sizes()),
        'rest_get_endpoint_args_for_schema' => wprs_url_transport(rest_get_endpoint_args_for_schema(wprs_value_in($in['schema']), hex2bin($in['method']['hex']))),
        'rest_convert_error_to_response' => (static function () use ($in) {
            $e = new WP_Error();
            foreach ($in['entries'] as $entry) {
                $e->add(hex2bin($entry['code']['hex']), hex2bin($entry['message']['hex']), wprs_value_in($entry['data']));
            }
            $r = rest_convert_error_to_response($e);
            return wprs_url_transport([$r->get_status(), $r->get_data()]);
        })(),
        'rest_ensure_request' => (static function () use ($in) {
            $r = rest_ensure_request(wprs_value_in($in['value']));
            return wprs_url_transport([$r->get_method(), $r->get_route(), $r->get_attributes()]);
        })(),
        'wp_check_comment_flood' => (static function () use ($in) {
            $lasttime = $in['lasttime'] ? hex2bin($in['lasttime']['hex']) : null;
            $rewrite = static function ($query) use ($lasttime) {
                if (str_contains($query, 'SELECT `comment_date_gmt` FROM')) {
                    return null === $lasttime ? "SELECT NULL" : "SELECT '" . esc_sql($lasttime) . "'";
                }
                return $query;
            };
            add_filter('query', $rewrite);
            try {
                return wprs_comment_run(
                    ['timezone_string' => 'UTC', 'gmt_offset' => 0],
                    $in['filter'], 'comment_flood_filter', 3, $in['listen'] ? ['comment_flood_trigger' => 2] : [],
                    static fn() => wp_check_comment_flood(wprs_value_in($in['is_flood']), '127.0.0.1', 'a@example.test', hex2bin($in['date']['hex']), true)
                );
            } finally {
                remove_filter('query', $rewrite);
            }
        })(),
        'wp_widget_rss_process' => wprs_url_transport(wp_widget_rss_process(wprs_value_in($in['rss']), false)),
        'wp_widget_rss_form' => (static function () use ($in) {
            ob_start();
            try { wp_widget_rss_form(wprs_value_in($in['args']), wprs_value_in($in['inputs'])); } finally { $out = ob_get_clean(); }
            return wprs_url_transport($out);
        })(),
        'register_rest_field' => (static function () use ($in) {
            $saved = $GLOBALS['wp_rest_additional_fields'] ?? null;
            $GLOBALS['wp_rest_additional_fields'] = [];
            try {
                foreach ($in['ops'] as $op) {
                    register_rest_field(wprs_value_in($op[0]), wprs_value_in($op[1]), wprs_value_in($op[2]));
                }
                return wprs_url_transport($GLOBALS['wp_rest_additional_fields']);
            } finally {
                if (null === $saved) { unset($GLOBALS['wp_rest_additional_fields']); } else { $GLOBALS['wp_rest_additional_fields'] = $saved; }
            }
        })(),
        'rest_cookie_collect_status', 'rest_application_password_collect_status', 'rest_application_password_check_errors', 'rest_get_authenticated_app_password' => wprs_auth_program($in),
        'rest_filter_response_by_context' => wprs_url_transport(rest_filter_response_by_context(wprs_value_in($in['data']), wprs_value_in($in['schema']), hex2bin($in['context']['hex']))),
        'rest_get_route_for_post_type_items', 'rest_get_route_for_taxonomy_items', 'rest_get_route_for_post', 'rest_get_route_for_term' => wprs_route_program($function, $in),
        '_wp_remove_unregistered_widgets', 'wp_get_sidebar', 'wp_map_sidebars_widgets', 'wp_use_widgets_block_editor' => wprs_widget_misc($function, $in),
        default => 'WP_REST_Request::from_url' === $function ? wprs_from_url_program($in) : (in_array($function, ['WP_Widget_RSS::form', 'WP_Widget_RSS::update'], true) ? wprs_rss_widget_program($in) : (str_starts_with($function, 'WP_Customize_Manager::') ? wprs_customize_manager_program($in) : (str_starts_with($function, 'WP_Customize_Widgets::') ? wprs_customize_widgets_program($in) : ((str_ends_with($function, '::__construct') && !str_starts_with($function, 'WP_Widget_Factory') && (str_starts_with($function, 'WP_Widget_') || str_starts_with($function, 'WP_Nav_Menu_Widget'))) ? wprs_core_widget_program($in) : (str_starts_with($function, 'WP_Comment_Query::') ? wprs_comment_query_program($in) : (in_array($function, ['register_rest_route', 'rest_handle_options_request', 'wp_is_rest_endpoint', 'WP_REST_Server::check_authentication'], true) ? wprs_rest_route_program($in) : (in_array($function, ['register_widget', 'unregister_widget', 'the_widget', 'dynamic_sidebar'], true) ? wprs_widget_runtime_program($in) : (str_starts_with($function, 'WP_Widget_Factory::') ? wprs_widget_factory_program($in) : (str_starts_with($function, 'WP_Widget::') ? wprs_widget_class_program($in) : (str_starts_with($function, 'WP_Comment::') ? wprs_wpcomment_program($in) : (str_starts_with($function, 'WP_REST_Server::') ? wprs_server_program($in) : ((str_starts_with($function, 'WP_REST_Response::') || str_starts_with($function, 'WP_HTTP_Response::')) ? wprs_response_program($in) : (str_starts_with($function, 'WP_REST_Request::') ? wprs_request_program($in) : (in_array($function, ['register_sidebar', 'register_sidebars', 'unregister_sidebar', 'is_registered_sidebar', 'wp_get_widget_defaults', '_get_widget_id_base', 'wp_parse_widget_id', 'wp_widget_description', 'wp_register_sidebar_widget', 'wp_unregister_sidebar_widget', 'wp_register_widget_control', 'wp_unregister_widget_control', '_register_widget_update_callback', '_register_widget_form_callback', 'wp_get_sidebars_widgets', 'wp_set_sidebars_widgets', 'wp_assign_widget_to_sidebar', 'is_dynamic_sidebar', 'is_active_sidebar', 'is_active_widget', 'wp_convert_widget_settings', 'wp_sidebar_description'], true) ? wprs_widget_program($in) : throw new RuntimeException('Unknown comment-golden function ' . $function))))))))))))))),
    };
    $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
}
wprs_write_golden($args[1], ['reference_version' => get_bloginfo('version'), 'function' => $function,
    'reference' => $inputs['source'] . '::' . $function, 'cases' => $output]);
