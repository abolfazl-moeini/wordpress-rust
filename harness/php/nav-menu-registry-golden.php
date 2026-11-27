<?php
require_once __DIR__ . '/golden-output.php';
// Test oracle only. Replays operation programs on the pinned nav menu location functions. The
// registered-menus global and the 'menus' theme support are reset per case; theme mod and option
// writes of _wp_menus_changed() happen inside a transaction that is rolled back.
$inputs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$function = $inputs['function'];
$GLOBALS['wprs_nm_notices'] = [];
add_action('doing_it_wrong_run', static function ($fn, $msg, $ver) {
    $GLOBALS['wprs_nm_notices'][] = [['hex' => bin2hex($fn)], ['hex' => bin2hex($msg)], ['hex' => bin2hex($ver)]];
}, 10, 3);
add_filter('doing_it_wrong_trigger_error', '__return_false');

function nm_in($v) {
    if (!is_array($v)) { return $v; }
    if (isset($v['hex'])) { return hex2bin($v['hex']); }
    $a = [];
    foreach ($v['array'] as [$k, $val]) { $a[nm_in($k)] = nm_in($val); }
    return $a;
}
function nm_out($v) {
    if (is_string($v)) { return ['hex' => bin2hex($v)]; }
    if (is_array($v)) {
        $o = [];
        foreach ($v as $k => $item) { $o[] = [is_string($k) ? ['hex' => bin2hex($k)] : $k, nm_out($item)]; }
        return ['array' => $o];
    }
    return $v;
}

function nm_run($in) {
    global $wpdb;
    $GLOBALS['wprs_nm_notices'] = [];
    $saved = [array_key_exists('_wp_registered_nav_menus', $GLOBALS) ? $GLOBALS['_wp_registered_nav_menus'] : '__unset__', $GLOBALS['_wp_theme_features']['menus'] ?? '__unset__'];
    if (null === $in['registered']) { unset($GLOBALS['_wp_registered_nav_menus']); } else { $GLOBALS['_wp_registered_nav_menus'] = nm_in($in['registered']); }
    if ($in['support']) { $GLOBALS['_wp_theme_features']['menus'] = true; } else { unset($GLOBALS['_wp_theme_features']['menus']); }
    $wpdb->query('START TRANSACTION');
    $results = [];
    foreach ($in['ops'] as $op) {
        switch ($op['op']) {
            case 'register': register_nav_menus(nm_in($op['locations'])); $r = null; break;
            case 'register_one': register_nav_menu(nm_in($op['key']), nm_in($op['desc'])); $r = null; break;
            case 'unregister': $r = unregister_nav_menu(nm_in($op['key'])); break;
            case 'has':
                $mod = nm_in($op['mod']);
                $cb = static fn() => $mod; add_filter('theme_mod_nav_menu_locations', $cb);
                $hook = !empty($op['hook']) ? static fn($h, $l) => 'x' === $l ? true : $h : null;
                if ($hook) { add_filter('has_nav_menu', $hook, 10, 2); }
                $r = nm_out(has_nav_menu(nm_in($op['key'])));
                remove_filter('theme_mod_nav_menu_locations', $cb); if ($hook) { remove_filter('has_nav_menu', $hook, 10); }
                break;
            case 'locations':
                $mod = nm_in($op['mod']);
                $cb = static fn() => $mod; add_filter('theme_mod_nav_menu_locations', $cb);
                $r = nm_out(get_nav_menu_locations());
                remove_filter('theme_mod_nav_menu_locations', $cb); break;
            case 'map': $r = nm_out(wp_map_nav_menu_locations(nm_in($op['new']), nm_in($op['old']))); break;
            case 'valid': $r = _is_valid_nav_menu_item((object) nm_in($op['item'])); break;
            case 'changed':
                set_theme_mod('nav_menu_locations', nm_in($op['mod']));
                update_option('theme_switch_menu_locations', nm_in($op['switch']));
                _wp_menus_changed();
                $r = nm_out(get_theme_mod('nav_menu_locations'));
                break;
        }
        $results[] = ['ret' => $r, 'registered' => nm_out($GLOBALS['_wp_registered_nav_menus'] ?? null), 'support' => current_theme_supports('menus')];
    }
    $wpdb->query('ROLLBACK');
    wp_cache_flush();
    if ('__unset__' === $saved[0]) { unset($GLOBALS['_wp_registered_nav_menus']); } else { $GLOBALS['_wp_registered_nav_menus'] = $saved[0]; }
    if ('__unset__' === $saved[1]) { unset($GLOBALS['_wp_theme_features']['menus']); } else { $GLOBALS['_wp_theme_features']['menus'] = $saved[1]; }
    return ['results' => $results, 'notices' => $GLOBALS['wprs_nm_notices']];
}

$output = [];
foreach ($inputs['cases'] as $case) {
    $output[] = ['id' => $case['id'], 'input' => $case['input'], 'expected' => nm_run($case['input'])];
}
wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'function' => $function,
    'reference' => 'wp-includes/nav-menu.php::' . $function,
    'cases' => $output,
]);
echo count($output) . " {$function} cases written\n";
