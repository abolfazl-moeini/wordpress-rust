<?php
require_once __DIR__ . '/golden-output.php';
// Test oracle only. Calls block-supports/states.php, block-editor.php, core block helpers, and WP_Theme::__wakeup.
$inputs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$function = $inputs['function'];

function bse_in($v) {
    if (!is_array($v)) { return $v; }
    if (isset($v['hex'])) { return hex2bin($v['hex']); }
    $a = [];
    foreach ($v['array'] as [$k, $val]) { $a[bse_in($k)] = bse_in($val); }
    return $a;
}

function bse_out($v) {
    if (is_string($v)) { return ['hex' => bin2hex($v)]; }
    if (is_array($v)) {
        $o = [];
        foreach ($v as $k => $item) { $o[] = [is_string($k) ? ['hex' => bin2hex($k)] : $k, bse_out($item)]; }
        return ['array' => $o];
    }
    return $v;
}

$GLOBALS['wprs_bse_notices'] = [];
add_action('deprecated_function_run', static function ($fn, $replacement, $version) {
    $GLOBALS['wprs_bse_notices'][] = [bse_out($fn), bse_out($replacement), bse_out($version)];
}, 10, 3);
add_action('deprecated_hook_run', static function ($hook, $replacement, $version) {
    $GLOBALS['wprs_bse_notices'][] = [bse_out($hook), bse_out($replacement), bse_out($version)];
}, 10, 3);
add_filter('deprecated_function_trigger_error', '__return_false');
add_filter('deprecated_hook_trigger_error', '__return_false');

function bse_make_nav_blocks($arr) {
    $out = [];
    foreach ($arr as $item) {
        $obj = new stdClass();
        $obj->name = $item['name'];
        $obj->inner_blocks = bse_make_nav_blocks($item['inner_blocks'] ?? []);
        $out[] = $obj;
    }
    return $out;
}

function bse_run($in) {
    $GLOBALS['wprs_bse_notices'] = [];
    $name = $in['fn'];
    $args = bse_in($in['args']);

    if ($name === 'wp_add_state_style_group') {
        $groups = $args[0];
        wp_add_state_style_group($groups, $args[1], $args[2]);
        return ['groups' => bse_out($groups)];
    }

    if ($name === 'get_block_categories') {
        $cbs = [];
        if (!empty($in['filter_all'])) {
            $cb = static function ($cats) {
                $cats[] = ['slug' => 'extra-all', 'title' => 'extra-all', 'icon' => null];
                return $cats;
            };
            add_filter('block_categories_all', $cb, 10, 2);
            $cbs[] = ['block_categories_all', $cb];
        }
        if (!empty($in['filter_old'])) {
            $cb = static function ($cats) {
                $cats[] = ['slug' => 'extra-old', 'title' => 'extra-old', 'icon' => null];
                return $cats;
            };
            add_filter('block_categories', $cb, 10, 2);
            $cbs[] = ['block_categories', $cb];
        }
        $ctx = !empty($in['has_post'])
            ? new WP_Block_Editor_Context(['post' => new WP_Post((object) ['ID' => 1])])
            : new WP_Block_Editor_Context([]);
        $r = get_block_categories($ctx);
        foreach ($cbs as [$h, $cb]) { remove_filter($h, $cb, 10); }
        return ['ret' => bse_out($r), 'notices' => $GLOBALS['wprs_bse_notices']];
    }

    if ($name === 'get_allowed_block_types') {
        $cbs = [];
        if (!empty($in['filter_all'])) {
            $cb = static function ($allowed) {
                $list = is_array($allowed) ? $allowed : [];
                $list[] = 'core/paragraph';
                return $list;
            };
            add_filter('allowed_block_types_all', $cb, 10, 2);
            $cbs[] = ['allowed_block_types_all', $cb];
        }
        if (!empty($in['filter_old'])) {
            $cb = static function ($allowed) {
                $list = is_array($allowed) ? $allowed : [];
                $list[] = 'core/heading';
                return $list;
            };
            add_filter('allowed_block_types', $cb, 10, 2);
            $cbs[] = ['allowed_block_types', $cb];
        }
        $ctx = !empty($in['has_post'])
            ? new WP_Block_Editor_Context(['post' => new WP_Post((object) ['ID' => 1])])
            : new WP_Block_Editor_Context([]);
        $r = get_allowed_block_types($ctx);
        foreach ($cbs as [$h, $cb]) { remove_filter($h, $cb, 10); }
        return ['ret' => bse_out($r), 'notices' => $GLOBALS['wprs_bse_notices']];
    }

    if ($name === 'get_legacy_widget_block_editor_settings') {
        $cb = null;
        if (!empty($in['filter'])) {
            $cb = static fn() => [];
            add_filter('widget_types_to_hide_from_legacy_widget_block', $cb, 10);
        }
        $r = get_legacy_widget_block_editor_settings();
        if ($cb) { remove_filter('widget_types_to_hide_from_legacy_widget_block', $cb, 10); }
        return ['ret' => bse_out($r)];
    }

    if ($name === 'wp_initialize_site_preview_hooks') {
        $old_get = $_GET;
        $val = bse_in($in['wp_site_preview'] ?? null);
        if ($val === null) {
            unset($_GET['wp_site_preview']);
        } else {
            $_GET['wp_site_preview'] = $val;
        }
        $can_edit = !empty($in['can_edit']);
        $cap_cb = static function ($allcaps, $caps) use ($can_edit) {
            foreach ($caps as $c) { $allcaps[$c] = $can_edit; }
            return $allcaps;
        };
        add_filter('user_has_cap', $cap_cb, 999, 2);
        wp_initialize_site_preview_hooks();
        remove_filter('user_has_cap', $cap_cb, 999);
        $_GET = $old_get;
        return ['defined' => defined('IFRAME_REQUEST') && IFRAME_REQUEST === true];
    }

    if ($name === 'block_core_archives_build_dropdown_script' || $name === 'build_dropdown_script_block_core_categories') {
        $url = $args[1];
        $cb = static fn() => $url;
        add_filter('home_url', $cb, 999);
        $r = $name($args[0]);
        remove_filter('home_url', $cb, 999);
        return ['ret' => bse_out($r)];
    }

    if ($name === 'comments_block_form_defaults') {
        $is_bt = !empty($in['is_block_theme']);
        $cbs = [];
        if (!$is_bt) {
            $cb_ss = static fn() => 'wprs-classic-test';
            $cb_dir = static fn() => '/nonexistent-wprs-classic';
            add_filter('stylesheet', $cb_ss, 999);
            add_filter('stylesheet_directory', $cb_dir, 999);
            add_filter('template_directory', $cb_dir, 999);
            $cbs = [['stylesheet', $cb_ss], ['stylesheet_directory', $cb_dir], ['template_directory', $cb_dir]];
        }
        $r = comments_block_form_defaults($args[0]);
        foreach ($cbs as [$h, $cb]) { remove_filter($h, $cb, 999); }
        return ['ret' => bse_out($r)];
    }

    if ($name === 'block_core_navigation_block_contains_core_navigation') {
        $blocks = bse_make_nav_blocks($args[0]);
        $r = block_core_navigation_block_contains_core_navigation($blocks);
        return ['ret' => $r, 'notices' => $GLOBALS['wprs_bse_notices']];
    }

    if ($name === 'block_core_navigation_link_build_css_font_sizes') {
        $r = block_core_navigation_link_build_css_font_sizes($args[0]);
        return ['ret' => bse_out($r), 'notices' => $GLOBALS['wprs_bse_notices']];
    }

    if ($name === 'note_sidebar_being_rendered') {
        unset($GLOBALS['_sidebar_being_rendered']);
        note_sidebar_being_rendered($args[0]);
        $is_set = isset($GLOBALS['_sidebar_being_rendered']);
        $val = $is_set ? bse_out($GLOBALS['_sidebar_being_rendered']) : null;
        unset($GLOBALS['_sidebar_being_rendered']);
        return ['set' => $is_set, 'val' => $val];
    }

    if ($name === 'discard_sidebar_being_rendered') {
        $GLOBALS['_sidebar_being_rendered'] = $args[0];
        discard_sidebar_being_rendered();
        $is_set = isset($GLOBALS['_sidebar_being_rendered']);
        unset($GLOBALS['_sidebar_being_rendered']);
        return ['set' => $is_set];
    }

    if ($name === 'WP_Theme::__wakeup') {
        $ref = new ReflectionClass(WP_Theme::class);
        $theme = $ref->newInstanceWithoutConstructor();
        $p_parent = $ref->getProperty('parent');
        $p_headers = $ref->getProperty('headers');
        $p_san = $ref->getProperty('headers_sanitized');
        $p_parent->setAccessible(true);
        $p_headers->setAccessible(true);
        $p_san->setAccessible(true);

        if (!empty($in['parent_falsy'])) {
            $p_parent->setValue($theme, null);
        } elseif (!empty($in['parent_is_theme'])) {
            $p_parent->setValue($theme, $ref->newInstanceWithoutConstructor());
        } else {
            $p_parent->setValue($theme, new stdClass());
        }
        $p_headers->setValue($theme, bse_in($in['headers']));
        $p_san->setValue($theme, ['Name' => 'Old']);
        try {
            $theme->__wakeup();
            return ['ok' => true, 'sanitized_empty' => $p_san->getValue($theme) === []];
        } catch (UnexpectedValueException $e) {
            return ['ok' => false, 'exception' => 'UnexpectedValueException'];
        }
    }

    $r = $name(...$args);
    return ['ret' => bse_out($r)];
}

$output = [];
foreach ($inputs['cases'] as $case) {
    $output[] = ['id' => $case['id'], 'input' => $case['input'], 'expected' => bse_run($case['input'])];
}
wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'function' => $function,
    'reference' => 'wp-includes/block-supports/states.php::' . $function,
    'cases' => $output,
]);
echo count($output) . " {$function} cases written\n";
