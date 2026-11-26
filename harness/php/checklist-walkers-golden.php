<?php
require_once __DIR__ . '/golden-output.php';
require_once ABSPATH . 'wp-admin/includes/template.php';
require_once ABSPATH . 'wp-admin/includes/nav-menu.php';
require_once ABSPATH . 'wp-admin/includes/class-walker-category-checklist.php';
require_once ABSPATH . 'wp-admin/includes/class-walker-nav-menu-checklist.php';
require_once ABSPATH . 'wp-admin/includes/class-walker-nav-menu-edit.php';
// Test oracle only. Runs the pinned Walker_Category_Checklist, Walker_Nav_Menu_Checklist,
// Walker_Nav_Menu_Edit::start_lvl/end_lvl and WP_Theme::_name_sort_i18n.
$inputs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$function = $inputs['function'];

function cw_in($v) {
    if (!is_array($v)) { return $v; }
    if (isset($v['hex'])) { return hex2bin($v['hex']); }
    $array = [];
    foreach ($v['array'] as [$k, $val]) {
        $array[cw_in($k)] = cw_in($val);
    }
    return $array;
}

function cw_out($v) {
    if (is_string($v)) { return ['hex' => bin2hex($v)]; }
    if (is_array($v)) {
        $out = [];
        foreach ($v as $k => $item) {
            $out[] = [is_string($k) ? ['hex' => bin2hex($k)] : $k, cw_out($item)];
        }
        return ['array' => $out];
    }
    return $v;
}

function cw_isolated(callable $fn) {
    $saved = [$GLOBALS['wp_filter'] ?? [], $GLOBALS['wp_actions'] ?? [], $GLOBALS['wp_current_filter'] ?? []];
    $GLOBALS['wp_filter'] = [];
    try {
        return $fn();
    } finally {
        [$GLOBALS['wp_filter'], $GLOBALS['wp_actions'], $GLOBALS['wp_current_filter']] = $saved;
    }
}

function cw_obj($v) {
    return is_array($v) ? (object) array_map('cw_obj_value', $v) : $v;
}

function cw_obj_value($v) {
    return $v;
}

function cw_run_category($in) {
    return cw_isolated(function () use ($in) {
        $w = new Walker_Category_Checklist();
        $out = '';
        $args = cw_in($in['args']);
        $depth = $in['depth'];
        if ('lvl' === $in['mode']) {
            $w->start_lvl($out, $depth, $args);
            $w->end_lvl($out, $depth, $args);
            return cw_out($out);
        }
        if (!empty($in['hook'])) {
            add_filter('the_category', static fn($name) => "[$name]");
        }
        // wp_unique_prefixed_id() keeps a per-prefix static counter; read the base through a
        // throwaway prefix of the same shape and report ids relative to it.
        $category = (object) cw_in($in['category']);
        $taxonomy = empty($args['taxonomy']) ? 'category' : $args['taxonomy'];
        $prefix = "in-{$taxonomy}-{$category->term_id}-";
        $base = (int) substr(wp_unique_prefixed_id($prefix), strlen($prefix));
        $w->start_el($out, $category, $depth, $args);
        $w->end_el($out, $category, $depth, $args);
        $out = preg_replace_callback('/(' . preg_quote($prefix, '/') . ')(\d+)/', static fn($m) => $m[1] . ((int) $m[2] - $base), $out);
        return cw_out($out);
    });
}

function cw_run_nav_checklist($in) {
    return cw_isolated(function () use ($in) {
        $fields = cw_in($in['fields']);
        $w = new Walker_Nav_Menu_Checklist($fields);
        if ('construct' === $in['mode']) {
            return cw_out($w->db_fields);
        }
        $out = '';
        $depth = $in['depth'];
        if ('lvl' === $in['mode']) {
            $w->start_lvl($out, $depth);
            $w->end_lvl($out, $depth);
            return cw_out($out);
        }
        $GLOBALS['_nav_menu_placeholder'] = $in['placeholder'];
        $GLOBALS['nav_menu_selected_id'] = cw_in($in['selected']);
        $GLOBALS['one_theme_location_no_menus'] = $in['no_menus'];
        add_filter('display_post_states', static fn($states) => cw_in($in['states']));
        if (!empty($in['hook'])) {
            add_filter('the_title', static fn($t, $id) => "[$t#$id]", 10, 2);
        }
        $item = (object) cw_in($in['item']);
        $w->start_el($out, $item, $depth);
        return cw_out(['out' => $out, 'placeholder' => $GLOBALS['_nav_menu_placeholder']]);
    });
}

function cw_run_edit_lvl($in) {
    $w = new Walker_Nav_Menu_Edit();
    $out = cw_in($in['out']);
    $w->start_lvl($out, $in['depth']);
    $w->end_lvl($out, $in['depth']);
    return cw_out($out);
}

function cw_run_name_sort($in) {
    $m = new ReflectionMethod(WP_Theme::class, '_name_sort_i18n');
    return $m->invoke(null, (object) ['name_translated' => cw_in($in['a'])], (object) ['name_translated' => cw_in($in['b'])]);
}

$output = [];
foreach ($inputs['cases'] as $case) {
    $in = $case['input'];
    $value = match ($function) {
        'Walker_Category_Checklist::start_el' => cw_run_category($in),
        'Walker_Nav_Menu_Checklist::start_el' => cw_run_nav_checklist($in),
        'Walker_Nav_Menu_Edit::start_lvl' => cw_run_edit_lvl($in),
        'WP_Theme::_name_sort_i18n' => cw_run_name_sort($in),
    };
    $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
}
$sources = [
    'Walker_Category_Checklist::start_el' => 'wp-admin/includes/class-walker-category-checklist.php',
    'Walker_Nav_Menu_Checklist::start_el' => 'wp-admin/includes/class-walker-nav-menu-checklist.php',
    'Walker_Nav_Menu_Edit::start_lvl' => 'wp-admin/includes/class-walker-nav-menu-edit.php',
    'WP_Theme::_name_sort_i18n' => 'wp-includes/class-wp-theme.php',
];
wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'function' => $function,
    'reference' => $sources[$function] . '::' . $function,
    'cases' => $output,
]);
echo count($output) . " {$function} cases written\n";
