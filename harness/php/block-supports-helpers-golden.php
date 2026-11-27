<?php
require_once __DIR__ . '/golden-output.php';
// Test oracle only. Calls wp-includes/block-supports/ registration and helper functions.
$inputs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$function = $inputs['function'];

function bsh_in($v) {
    if (!is_array($v)) { return $v; }
    if (isset($v['hex'])) { return hex2bin($v['hex']); }
    $a = [];
    foreach ($v['array'] as [$k, $val]) { $a[bsh_in($k)] = bsh_in($val); }
    return $a;
}

function bsh_out($v) {
    if (is_string($v)) { return ['hex' => bin2hex($v)]; }
    if (is_array($v)) {
        $o = [];
        foreach ($v as $k => $item) { $o[] = [is_string($k) ? ['hex' => bin2hex($k)] : $k, bsh_out($item)]; }
        return ['array' => $o];
    }
    return $v;
}

function bsh_run($in) {
    $name = $in['fn'];
    $args = bsh_in($in['args']);

    static $reg_fns = [
        'wp_register_alignment_support',
        'wp_register_anchor_support',
        'wp_register_aria_label_support',
        'wp_register_background_support',
        'wp_register_border_support',
        'wp_register_colors_support',
        'wp_register_custom_classname_support',
        'wp_register_custom_css_support',
        'wp_register_dimensions_support',
        'wp_register_layout_support',
        'wp_register_position_support',
        'wp_register_shadow_support',
        'wp_register_spacing_support',
        'wp_register_typography_support',
    ];

    if (in_array($name, $reg_fns, true)) {
        $bt = new WP_Block_Type('test/block', []);
        $bt->supports = bsh_in($in['supports']);
        $bt->attributes = bsh_in($in['attributes']);
        $name($bt);
        return ['attributes' => bsh_out($bt->attributes)];
    }

    if ($name === 'wp_apply_shadow_support') {
        $bt = new WP_Block_Type('test/block', []);
        $bt->supports = bsh_in($in['supports']);
        $r = wp_apply_shadow_support($bt, bsh_in($in['block_attributes']));
        return ['ret' => bsh_out($r)];
    }

    if ($name === 'wp_get_elements_class_name') {
        $count = (int) ($in['count'] ?? 1);
        $ids = [];
        for ($i = 0; $i < $count; $i++) {
            $ids[] = bsh_out(wp_get_elements_class_name());
        }
        return ['ids' => $ids];
    }

    if (in_array($name, [
        'wp_custom_css_kses_init_filters',
        'wp_custom_css_remove_filters',
        'wp_custom_css_kses_init',
        'wp_custom_css_force_filtered_html_on_import_filter',
    ], true)) {
        wp_custom_css_remove_filters();
        if (!empty($in['pre_init'])) {
            wp_custom_css_kses_init_filters();
        }
        $cap_cb = null;
        if ($name === 'wp_custom_css_kses_init') {
            $can_edit = !empty($in['can_edit_css']);
            $cap_cb = static function ($allcaps, $caps) use ($can_edit) {
                foreach ($caps as $c) {
                    $allcaps[$c] = $can_edit;
                }
                return $allcaps;
            };
            add_filter('user_has_cap', $cap_cb, 999, 2);
            $r = wp_custom_css_kses_init();
            remove_filter('user_has_cap', $cap_cb, 999);
        } elseif ($name === 'wp_custom_css_force_filtered_html_on_import_filter') {
            $r = wp_custom_css_force_filtered_html_on_import_filter($args[0] ?? null);
        } else {
            $r = $name();
        }
        $has_save = has_filter('content_save_pre', 'wp_strip_custom_css_from_blocks');
        $has_filtered = has_filter('content_filtered_save_pre', 'wp_strip_custom_css_from_blocks');
        wp_custom_css_remove_filters();
        return [
            'ret' => bsh_out($r),
            'has_save' => bsh_out($has_save),
            'has_filtered' => bsh_out($has_filtered),
        ];
    }

    if (in_array($name, ['wp_restore_group_inner_container', 'wp_restore_image_outer_container'], true)) {
        $has_tj = !empty($in['has_theme_json']);
        $cbs = [];
        if (!$has_tj) {
            $cb_ss = static fn() => 'wprs-no-theme-json';
            $cb_dir = static fn() => '/nonexistent-wprs-theme-dir';
            add_filter('stylesheet', $cb_ss, 999);
            add_filter('stylesheet_directory', $cb_dir, 999);
            add_filter('template_directory', $cb_dir, 999);
            $cbs = [['stylesheet', $cb_ss], ['stylesheet_directory', $cb_dir], ['template_directory', $cb_dir]];
        }
        $r = $name($args[0], $args[1]);
        foreach ($cbs as [$hook, $cb]) {
            remove_filter($hook, $cb, 999);
        }
        return ['ret' => bsh_out($r)];
    }

    $r = $name(...$args);
    return ['ret' => bsh_out($r)];
}

$output = [];
foreach ($inputs['cases'] as $case) {
    $output[] = ['id' => $case['id'], 'input' => $case['input'], 'expected' => bsh_run($case['input'])];
}
wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'function' => $function,
    'reference' => 'wp-includes/block-supports/align.php::' . $function,
    'cases' => $output,
]);
echo count($output) . " {$function} cases written\n";
