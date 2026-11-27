<?php
require_once __DIR__ . '/golden-output.php';
// Test oracle only. Calls core block helpers, block-supports enqueue/rule helpers,
// theme-previews.php, and theme-templates.php from WordPress 7.1.4.
$inputs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$function = $inputs['function'];

function cbh_in($v) {
    if (!is_array($v)) { return $v; }
    if (isset($v['hex'])) { return hex2bin($v['hex']); }
    $a = [];
    foreach ($v['array'] as [$k, $val]) { $a[cbh_in($k)] = cbh_in($val); }
    return $a;
}

function cbh_out($v) {
    if (is_string($v)) { return ['hex' => bin2hex($v)]; }
    if (is_array($v)) {
        $o = [];
        foreach ($v as $k => $item) { $o[] = [is_string($k) ? ['hex' => bin2hex($k)] : $k, cbh_out($item)]; }
        return ['array' => $o];
    }
    return $v;
}

function cbh_make_entity($e) {
    if ($e['entity_type'] === 'post_type') {
        $obj = new WP_Post_Type($e['name']);
    } elseif ($e['entity_type'] === 'taxonomy') {
        $obj = new WP_Taxonomy($e['name'], 'post');
    } else {
        $obj = new stdClass();
        $obj->name = $e['name'];
    }
    $obj->name = $e['name'];
    $obj->label = $e['label'] ?? '';
    $obj->_builtin = !empty($e['builtin']);
    $labels = new stdClass();
    if (isset($e['singular_name']) && $e['singular_name'] !== null) {
        $labels->singular_name = $e['singular_name'];
    }
    if (isset($e['item_link']) && $e['item_link'] !== null) {
        $labels->item_link = $e['item_link'];
    }
    if (isset($e['item_link_description']) && $e['item_link_description'] !== null) {
        $labels->item_link_description = $e['item_link_description'];
    }
    $obj->labels = $labels;
    return $obj;
}

function cbh_run($in) {
    $name = $in['fn'];
    $args = cbh_in($in['args'] ?? ['array' => []]);

    if ($name === 'wp_add_block_state_style_rule') {
        $rules = $args[0];
        $rg = array_key_exists(4, $args) ? $args[4] : null;
        wp_add_block_state_style_rule($rules, $args[1], $args[2], $args[3], $rg);
        return ['rules' => cbh_out($rules)];
    }

    if ($name === 'wp_enqueue_block_style_variation_styles') {
        $styles = wp_styles();
        wp_dequeue_style('block-style-variation-styles');
        wp_register_style('block-style-variation-styles', false);
        wp_enqueue_block_style_variation_styles();
        $enq = in_array('block-style-variation-styles', $styles->queue, true);
        wp_dequeue_style('block-style-variation-styles');
        return ['enqueued' => $enq];
    }

    if ($name === 'wp_enqueue_block_custom_css') {
        $styles = wp_styles();
        wp_dequeue_style('wp-block-custom-css');
        wp_register_style('wp-block-custom-css', false);
        wp_enqueue_block_custom_css();
        $enq = in_array('wp-block-custom-css', $styles->queue, true);
        wp_dequeue_style('wp-block-custom-css');
        return ['enqueued' => $enq];
    }

    if ($name === 'get_typography_styles_for_block_core_search') {
        $gs = $in['global_settings'] ?? [];
        $cb = static function ($theme_json) use ($gs) {
            return $theme_json->update_with(['version' => 3, 'settings' => $gs]);
        };
        add_filter('wp_theme_json_data_user', $cb, 999);
        WP_Theme_JSON_Resolver::clean_cached_data();
        wp_cache_flush();
        $res = get_typography_styles_for_block_core_search($args[0]);
        remove_filter('wp_theme_json_data_user', $cb, 999);
        WP_Theme_JSON_Resolver::clean_cached_data();
        wp_cache_flush();
        return ['ret' => cbh_out($res)];
    }

    if ($name === 'styles_for_block_core_search') {
        $gs = $in['global_settings'] ?? [];
        $cb = static function ($theme_json) use ($gs) {
            return $theme_json->update_with(['version' => 3, 'settings' => $gs]);
        };
        add_filter('wp_theme_json_data_user', $cb, 999);
        WP_Theme_JSON_Resolver::clean_cached_data();
        wp_cache_flush();
        $res = styles_for_block_core_search($args[0]);
        remove_filter('wp_theme_json_data_user', $cb, 999);
        WP_Theme_JSON_Resolver::clean_cached_data();
        wp_cache_flush();
        return ['ret' => cbh_out($res)];
    }

    if ($name === 'get_block_core_avatar_border_attributes') {
        return ['ret' => cbh_out(get_block_core_avatar_border_attributes($args[0]))];
    }

    if ($name === 'get_block_core_post_featured_image_border_attributes') {
        return ['ret' => cbh_out(get_block_core_post_featured_image_border_attributes($args[0]))];
    }

    if ($name === 'get_block_core_post_featured_image_overlay_element_markup') {
        return ['ret' => cbh_out(get_block_core_post_featured_image_overlay_element_markup($args[0]))];
    }

    if ($name === 'block_core_home_link_build_li_wrapper_attributes') {
        global $wp_query;
        $orig_q = $wp_query;
        $orig_show = get_option('show_on_front');
        $orig_pfp = get_option('page_for_posts');
        $orig_pof = get_option('page_on_front');
        $orig_btr = WP_Block_Supports::$block_to_render;
        WP_Block_Supports::$block_to_render = null;

        $q = new WP_Query();
        $q->is_home = !empty($in['is_home']);
        $q->is_page = false;
        $qid = (int)($in['queried_object_id'] ?? 0);
        $q->queried_object_id = $qid;
        if ($qid > 0) {
            $q->queried_object = (object)['ID' => $qid];
        }
        if (!empty($in['is_front_page'])) {
            update_option('show_on_front', 'posts');
            $q->is_home = true;
        } else {
            update_option('show_on_front', 'page');
            update_option('page_on_front', 999999);
        }
        update_option('page_for_posts', (int)($in['page_for_posts'] ?? 0));
        $wp_query = $q;

        $res = block_core_home_link_build_li_wrapper_attributes($args[0]);

        $wp_query = $orig_q;
        WP_Block_Supports::$block_to_render = $orig_btr;
        update_option('show_on_front', $orig_show);
        update_option('page_for_posts', $orig_pfp);
        update_option('page_on_front', $orig_pof);
        return ['ret' => cbh_out($res)];
    }

    if ($name === 'build_variation_for_navigation_link') {
        $entity = cbh_make_entity($in['entities'][0]);
        return ['ret' => cbh_out(build_variation_for_navigation_link($entity, $in['kind']))];
    }

    if ($name === 'block_core_navigation_link_build_variations' || $name === 'block_core_navigation_link_filter_variations') {
        global $wp_post_types, $wp_taxonomies;
        $orig_pts = $wp_post_types;
        $orig_tax = $wp_taxonomies;
        $wp_post_types = [];
        foreach ($in['post_types'] as $pt) {
            $obj = cbh_make_entity($pt);
            $obj->show_in_nav_menus = true;
            $wp_post_types[$pt['name']] = $obj;
        }
        $wp_taxonomies = [];
        foreach ($in['taxonomies'] as $t) {
            $obj = cbh_make_entity($t);
            $obj->show_in_nav_menus = true;
            $wp_taxonomies[$t['name']] = $obj;
        }
        if ($name === 'block_core_navigation_link_build_variations') {
            $res = block_core_navigation_link_build_variations();
        } else {
            $bt = new WP_Block_Type($in['block_name']);
            $res = block_core_navigation_link_filter_variations($args[0], $bt);
        }
        $wp_post_types = $orig_pts;
        $wp_taxonomies = $orig_tax;
        return ['ret' => cbh_out($res)];
    }

    if ($name === 'block_core_post_terms_build_variations') {
        global $wp_taxonomies;
        $orig_tax = $wp_taxonomies;
        $wp_taxonomies = [];
        foreach ($in['taxonomies'] as $t) {
            $obj = cbh_make_entity($t);
            $obj->publicly_queryable = true;
            $obj->show_in_rest = true;
            $wp_taxonomies[$t['name']] = $obj;
        }
        $res = block_core_post_terms_build_variations();
        $wp_taxonomies = $orig_tax;
        return ['ret' => cbh_out($res)];
    }

    if ($name === 'block_core_navigation_sort_menu_items_by_parent_id') {
        if (!function_exists('block_core_navigation_sort_menu_items_by_parent_id')) {
            if (!defined('IS_GUTENBERG_PLUGIN')) { define('IS_GUTENBERG_PLUGIN', true); }
            $src = file_get_contents(ABSPATH . WPINC . '/blocks/navigation.php');
            if (preg_match('/function block_core_navigation_sort_menu_items_by_parent_id\(.*?^\t\}/ms', $src, $m)) {
                eval($m[0]);
            }
        }
        $objs = [];
        foreach ($args[0] as $item) {
            $o = new stdClass();
            foreach ($item as $k => $v) { $o->$k = $v; }
            $objs[] = $o;
        }
        $res = block_core_navigation_sort_menu_items_by_parent_id($objs);
        $plain = [];
        foreach ($res as $pid => $group) {
            $plain[$pid] = [];
            foreach ($group as $item) {
                $plain[$pid][] = (array)$item;
            }
        }
        return ['ret' => cbh_out($plain)];
    }

    if ($name === 'block_core_page_list_render_nested_page_list') {
        $orig_pof = get_option('page_on_front');
        update_option('page_on_front', (int)($in['front_page_id'] ?? 0));
        $res = block_core_page_list_render_nested_page_list(
            $in['submenu_visibility'],
            !empty($in['show_submenu_icons']),
            !empty($in['is_navigation_child']),
            $args[0],
            !empty($in['is_nested']),
            $in['active_page_ancestor_ids'] ?? [],
            $args[1] ?? [],
            (int)($in['depth'] ?? 0)
        );
        update_option('page_on_front', $orig_pof);
        return ['ret' => cbh_out($res)];
    }

    if ($name === 'register_block_core_footnotes_post_meta') {
        global $wp_post_types, $_wp_post_type_features, $wp_meta_keys;
        $orig_pts = $wp_post_types;
        $orig_feat = $_wp_post_type_features;
        $orig_mk = $wp_meta_keys;
        $wp_post_types = [];
        $_wp_post_type_features = [];
        $wp_meta_keys = [];
        foreach ($in['post_types'] as $p) {
            $pt = new WP_Post_Type($p['name'], ['show_in_rest' => !empty($p['show_in_rest'])]);
            $wp_post_types[$p['name']] = $pt;
            if (!empty($p['editor'])) { $_wp_post_type_features[$p['name']]['editor'] = true; }
            if (!empty($p['custom_fields'])) { $_wp_post_type_features[$p['name']]['custom-fields'] = true; }
            if (!empty($p['revisions'])) { $_wp_post_type_features[$p['name']]['revisions'] = true; }
        }
        register_block_core_footnotes_post_meta();
        $reg = [];
        foreach ($in['post_types'] as $p) {
            if (!empty($wp_meta_keys['post'][$p['name']]['footnotes'])) {
                $reg[] = $p['name'];
            }
        }
        $wp_post_types = $orig_pts;
        $_wp_post_type_features = $orig_feat;
        $wp_meta_keys = $orig_mk;
        return ['registered' => $reg];
    }

    if ($name === 'wp_add_footnotes_to_revision') {
        return ['ret' => cbh_out(wp_add_footnotes_to_revision($args[0]))];
    }

    if ($name === 'wp_get_footnotes_from_revision') {
        $rev = new stdClass();
        $rev->ID = (int)$in['revision_id'];
        $field = $in['field'];
        $mv = isset($in['meta_value']) ? cbh_in($in['meta_value']) : null;
        $cb = static function ($check, $obj_id, $meta_key, $single) use ($rev, $field, $mv) {
            if ((int)$obj_id === $rev->ID && $meta_key === $field) {
                return $mv === null ? '' : ($single ? [$mv] : [$mv]);
            }
            return $check;
        };
        add_filter('get_post_metadata', $cb, 10, 4);
        $res = wp_get_footnotes_from_revision('', $field, $rev);
        remove_filter('get_post_metadata', $cb, 10);
        return ['ret' => cbh_out($res)];
    }

    if ($name === 'register_block_core_site_logo_setting' || $name === 'register_block_core_site_icon_setting') {
        global $wp_registered_settings;
        $orig = $wp_registered_settings;
        $wp_registered_settings = [];
        $key = $name === 'register_block_core_site_logo_setting' ? 'site_logo' : 'site_icon';
        $name();
        $s = $wp_registered_settings[$key] ?? [];
        $wp_registered_settings = $orig;
        $pick = [
            'group' => $s['group'] ?? '',
            'show_in_rest' => $s['show_in_rest'] ?? false,
            'type' => $s['type'] ?? '',
            'label' => $s['label'] ?? '',
            'description' => $s['description'] ?? '',
        ];
        return ['setting' => cbh_out($pick)];
    }

    if ($name === '_override_custom_logo_theme_mod') {
        $orig = get_option('site_logo', '__MISSING__');
        if (!isset($in['site_logo']) || $in['site_logo'] === null) {
            delete_option('site_logo');
        } else {
            update_option('site_logo', cbh_in($in['site_logo']));
        }
        $ret = _override_custom_logo_theme_mod($args[0]);
        if ($orig === '__MISSING__') { delete_option('site_logo'); } else { update_option('site_logo', $orig); }
        return ['ret' => cbh_out($ret)];
    }

    if ($name === '_sync_custom_logo_to_site_logo') {
        $orig = get_option('site_logo', '__MISSING__');
        remove_action('delete_option_site_logo', '_delete_custom_logo_on_remove_site_logo');
        if (!isset($in['initial_site_logo']) || $in['initial_site_logo'] === null) {
            delete_option('site_logo');
        } else {
            update_option('site_logo', cbh_in($in['initial_site_logo']));
        }
        $ret = _sync_custom_logo_to_site_logo($args[0]);
        $opt = get_option('site_logo');
        if ($orig === '__MISSING__') { delete_option('site_logo'); } else { update_option('site_logo', $orig); }
        add_action('delete_option_site_logo', '_delete_custom_logo_on_remove_site_logo');
        return ['ret' => cbh_out($ret), 'site_logo' => cbh_out($opt)];
    }

    if ($name === '_delete_site_logo_on_remove_custom_logo') {
        global $_ignore_site_logo_changes;
        $orig = get_option('site_logo', '__MISSING__');
        $orig_ign = $_ignore_site_logo_changes;
        remove_action('delete_option_site_logo', '_delete_custom_logo_on_remove_site_logo');
        $_ignore_site_logo_changes = !empty($in['ignore']);
        if (!isset($in['initial_site_logo']) || $in['initial_site_logo'] === null) {
            delete_option('site_logo');
        } else {
            update_option('site_logo', cbh_in($in['initial_site_logo']));
        }
        _delete_site_logo_on_remove_custom_logo($args[0], $args[1]);
        $opt = get_option('site_logo');
        $_ignore_site_logo_changes = $orig_ign;
        if ($orig === '__MISSING__') { delete_option('site_logo'); } else { update_option('site_logo', $orig); }
        add_action('delete_option_site_logo', '_delete_custom_logo_on_remove_site_logo');
        return ['site_logo' => cbh_out($opt)];
    }

    if ($name === '_delete_site_logo_on_remove_theme_mods') {
        global $_ignore_site_logo_changes, $_wp_theme_features;
        $orig = get_option('site_logo', '__MISSING__');
        $orig_ign = $_ignore_site_logo_changes;
        $orig_feat = $_wp_theme_features['custom-logo'] ?? '__MISSING__';
        remove_action('delete_option_site_logo', '_delete_custom_logo_on_remove_site_logo');
        $_ignore_site_logo_changes = !empty($in['ignore']);
        if (!empty($in['supports_custom_logo'])) {
            $_wp_theme_features['custom-logo'] = [true];
        } else {
            unset($_wp_theme_features['custom-logo']);
        }
        if (!isset($in['initial_site_logo']) || $in['initial_site_logo'] === null) {
            delete_option('site_logo');
        } else {
            update_option('site_logo', cbh_in($in['initial_site_logo']));
        }
        _delete_site_logo_on_remove_theme_mods();
        $opt = get_option('site_logo');
        $_ignore_site_logo_changes = $orig_ign;
        if ($orig_feat === '__MISSING__') { unset($_wp_theme_features['custom-logo']); } else { $_wp_theme_features['custom-logo'] = $orig_feat; }
        if ($orig === '__MISSING__') { delete_option('site_logo'); } else { update_option('site_logo', $orig); }
        add_action('delete_option_site_logo', '_delete_custom_logo_on_remove_site_logo');
        return ['site_logo' => cbh_out($opt)];
    }

    if ($name === '_delete_site_logo_on_remove_custom_logo_on_setup_theme') {
        $ss = $in['stylesheet'];
        $cb = static function () use ($ss) { return $ss; };
        add_filter('pre_option_stylesheet', $cb);
        $u_hook = "update_option_theme_mods_$ss";
        $d_hook = "delete_option_theme_mods_$ss";
        remove_action($u_hook, '_delete_site_logo_on_remove_custom_logo', 10);
        remove_action($d_hook, '_delete_site_logo_on_remove_theme_mods', 10);
        _delete_site_logo_on_remove_custom_logo_on_setup_theme();
        $hooks = [];
        if (has_action($u_hook, '_delete_site_logo_on_remove_custom_logo') === 10) {
            $hooks[] = [$u_hook, '_delete_site_logo_on_remove_custom_logo', 10, 2];
        }
        if (has_action($d_hook, '_delete_site_logo_on_remove_theme_mods') === 10) {
            $hooks[] = [$d_hook, '_delete_site_logo_on_remove_theme_mods', 10, 1];
        }
        remove_action($u_hook, '_delete_site_logo_on_remove_custom_logo', 10);
        remove_action($d_hook, '_delete_site_logo_on_remove_theme_mods', 10);
        remove_filter('pre_option_stylesheet', $cb);
        return ['hooks' => $hooks];
    }

    if ($name === '_delete_custom_logo_on_remove_site_logo') {
        global $_ignore_site_logo_changes;
        $orig_mods = get_theme_mods();
        if (isset($in['initial_custom_logo']) && $in['initial_custom_logo'] !== null) {
            set_theme_mod('custom_logo', cbh_in($in['initial_custom_logo']));
        } else {
            remove_theme_mod('custom_logo');
        }
        _delete_custom_logo_on_remove_site_logo();
        $mods = get_theme_mods();
        $has = is_array($mods) && array_key_exists('custom_logo', $mods);
        $ign = (bool)$_ignore_site_logo_changes;
        $theme_slug = get_option('stylesheet');
        update_option("theme_mods_$theme_slug", $orig_mods);
        return ['has_custom_logo' => $has, 'ignore_after' => $ign];
    }

    if ($name === 'wp_get_theme_preview_path') {
        $can = !empty($in['can_switch']);
        $cap_cb = static function ($allcaps) use ($can) {
            $allcaps['switch_themes'] = $can;
            return $allcaps;
        };
        add_filter('user_has_cap', $cap_cb);
        $orig_get = $_GET;
        if (isset($in['get_param']) && $in['get_param'] !== null) {
            $_GET['wp_theme_preview'] = $in['get_param'];
        } else {
            unset($_GET['wp_theme_preview']);
        }
        global $wp_current_filter;
        $orig_cf = $wp_current_filter;
        $wp_current_filter = [$in['current_filter'] ?? 'stylesheet'];
        $ret = wp_get_theme_preview_path($args[0] ?? null);
        $wp_current_filter = $orig_cf;
        $_GET = $orig_get;
        remove_filter('user_has_cap', $cap_cb);
        return ['ret' => cbh_out($ret)];
    }

    if ($name === 'wp_attach_theme_preview_middleware') {
        $can = !empty($in['can_switch']);
        $cap_cb = static function ($allcaps) use ($can) {
            $allcaps['switch_themes'] = $can;
            return $allcaps;
        };
        add_filter('user_has_cap', $cap_cb);
        $orig_get = $_GET;
        $_GET['wp_theme_preview'] = $in['get_param'];
        $scripts = wp_scripts();
        $orig_after = $scripts->get_data('wp-api-fetch', 'after');
        $scripts->add_data('wp-api-fetch', 'after', []);
        wp_attach_theme_preview_middleware();
        $after = $scripts->get_data('wp-api-fetch', 'after');
        $script = (is_array($after) && count($after) > 0) ? end($after) : null;
        $scripts->add_data('wp-api-fetch', 'after', $orig_after);
        $_GET = $orig_get;
        remove_filter('user_has_cap', $cap_cb);
        return ['script' => cbh_out($script)];
    }

    if ($name === 'wp_block_theme_activate_nonce') {
        $nonce_val = $in['nonce'];
        $cb = static function () use ($nonce_val) { return $nonce_val; };
        add_filter('wp_create_nonce', $cb);
        // WordPress core wp_create_nonce doesn't have a filter, so capture output and replace actual nonce with placeholder if needed.
        // Instead, we compare the exact template structure by calling wp_block_theme_activate_nonce and substituting the actual wp_create_nonce value with $nonce_val!
        $actual = wp_create_nonce('switch-theme_' . wp_get_theme_preview_path());
        ob_start();
        wp_block_theme_activate_nonce();
        $html = ob_get_clean();
        $html = str_replace(
            wp_json_encode($actual, JSON_HEX_TAG | JSON_UNESCAPED_SLASHES),
            wp_json_encode($nonce_val, JSON_HEX_TAG | JSON_UNESCAPED_SLASHES),
            $html
        );
        remove_filter('wp_create_nonce', $cb);
        return ['html' => cbh_out($html)];
    }

    if ($name === 'wp_initialize_theme_preview_hooks') {
        $orig_get = $_GET;
        if (isset($in['get_param']) && $in['get_param'] !== null) {
            $_GET['wp_theme_preview'] = $in['get_param'];
        } else {
            unset($_GET['wp_theme_preview']);
        }
        $pairs = [
            ['stylesheet', 'wp_get_theme_preview_path'],
            ['template', 'wp_get_theme_preview_path'],
            ['init', 'wp_attach_theme_preview_middleware'],
            ['admin_head', 'wp_block_theme_activate_nonce'],
        ];
        foreach ($pairs as [$h, $cb]) { remove_filter($h, $cb); }
        wp_initialize_theme_preview_hooks();
        $found = [];
        foreach ($pairs as [$h, $cb]) {
            if (has_filter($h, $cb) !== false) { $found[] = [$h, $cb]; }
            remove_filter($h, $cb);
        }
        $_GET = $orig_get;
        return ['hooks' => $found];
    }

    if ($name === 'wp_enqueue_block_template_skip_link') {
        global $_wp_current_template_content, $_wp_theme_features;
        $orig_content = $_wp_current_template_content;
        $orig_bt = $_wp_theme_features['block-templates'] ?? '__MISSING__';
        $orig_has = has_action('wp_footer', 'the_block_template_skip_link');
        remove_action('wp_footer', 'the_block_template_skip_link');
        if (!empty($in['has_footer_action'])) {
            add_action('wp_footer', 'the_block_template_skip_link');
        }
        if (!empty($in['supports_block_templates'])) {
            $_wp_theme_features['block-templates'] = [true];
        } else {
            unset($_wp_theme_features['block-templates']);
        }
        $_wp_current_template_content = $in['template_content'];
        wp_dequeue_style('wp-block-template-skip-link');
        wp_register_style('wp-block-template-skip-link', false);
        wp_enqueue_block_template_skip_link();
        $has_after = has_action('wp_footer', 'the_block_template_skip_link') !== false;
        $enq = in_array('wp-block-template-skip-link', wp_styles()->queue, true);
        wp_dequeue_style('wp-block-template-skip-link');
        $_wp_current_template_content = $orig_content;
        if ($orig_bt === '__MISSING__') { unset($_wp_theme_features['block-templates']); } else { $_wp_theme_features['block-templates'] = $orig_bt; }
        if ($orig_has !== false) { add_action('wp_footer', 'the_block_template_skip_link', $orig_has); }
        return ['has_footer_after' => $has_after, 'enqueued' => $enq];
    }

    if ($name === 'wp_enable_block_templates') {
        global $_wp_theme_features;
        $orig_bt = $_wp_theme_features['block-templates'] ?? '__MISSING__';
        if (!empty($in['initial_supports'])) {
            $_wp_theme_features['block-templates'] = [true];
        } else {
            unset($_wp_theme_features['block-templates']);
        }
        // Only test cases matching real active theme state when using wp_enable_block_templates directly,
        // or test both paths by checking current theme's actual block/theme.json flags.
        wp_enable_block_templates();
        $sup = current_theme_supports('block-templates');
        if ($orig_bt === '__MISSING__') { unset($_wp_theme_features['block-templates']); } else { $_wp_theme_features['block-templates'] = $orig_bt; }
        return ['supports' => $sup];
    }

    if ($name === 'block_core_calendar_has_published_posts') {
        $orig_opt = get_option('wp_calendar_block_has_published_posts', '__MISSING__');
        if (isset($in['cached_option']) && $in['cached_option'] !== null) {
            update_option('wp_calendar_block_has_published_posts', cbh_in($in['cached_option']));
            $ret = block_core_calendar_has_published_posts();
            $updated = false;
        } else {
            delete_option('wp_calendar_block_has_published_posts');
            $ret = block_core_calendar_has_published_posts();
            $updated = true;
        }
        if ($orig_opt === '__MISSING__') { delete_option('wp_calendar_block_has_published_posts'); } else { update_option('wp_calendar_block_has_published_posts', $orig_opt); }
        return ['ret' => (bool)$ret, 'updated' => $updated];
    }

    if ($name === 'block_core_calendar_update_has_published_posts') {
        $orig_opt = get_option('wp_calendar_block_has_published_posts', '__MISSING__');
        $ret = block_core_calendar_update_has_published_posts();
        $opt = get_option('wp_calendar_block_has_published_posts');
        if ($orig_opt === '__MISSING__') { delete_option('wp_calendar_block_has_published_posts'); } else { update_option('wp_calendar_block_has_published_posts', $orig_opt); }
        return ['ret' => (bool)$ret, 'option' => cbh_out((bool)$opt)];
    }

    if ($name === 'block_core_calendar_update_has_published_post_on_delete') {
        $orig_opt = get_option('wp_calendar_block_has_published_posts', '__MISSING__');
        delete_option('wp_calendar_block_has_published_posts');
        if (empty($in['post'])) {
            block_core_calendar_update_has_published_post_on_delete(99999999);
        } else {
            $post_arr = [
                'post_title' => 'cal_del_test',
                'post_status' => $in['post']['post_status'],
                'post_type' => $in['post']['post_type'],
            ];
            if ($in['post']['post_status'] === 'future') {
                $post_arr['post_date'] = '2099-01-01 00:00:00';
                $post_arr['post_date_gmt'] = '2099-01-01 00:00:00';
            }
            $pid = wp_insert_post($post_arr);
            delete_option('wp_calendar_block_has_published_posts');
            block_core_calendar_update_has_published_post_on_delete($pid);
            wp_delete_post($pid, true);
        }
        $updated = get_option('wp_calendar_block_has_published_posts', '__MISSING__') !== '__MISSING__';
        if ($orig_opt === '__MISSING__') { delete_option('wp_calendar_block_has_published_posts'); } else { update_option('wp_calendar_block_has_published_posts', $orig_opt); }
        return ['updated' => $updated];
    }

    if ($name === 'block_core_calendar_update_has_published_post_on_transition_post_status') {
        $orig_opt = get_option('wp_calendar_block_has_published_posts', '__MISSING__');
        delete_option('wp_calendar_block_has_published_posts');
        $p = new stdClass();
        $p->post_type = $in['post_type'];
        block_core_calendar_update_has_published_post_on_transition_post_status(
            $in['new_status'],
            $in['old_status'],
            $p
        );
        $updated = get_option('wp_calendar_block_has_published_posts', '__MISSING__') !== '__MISSING__';
        if ($orig_opt === '__MISSING__') { delete_option('wp_calendar_block_has_published_posts'); } else { update_option('wp_calendar_block_has_published_posts', $orig_opt); }
        return ['updated' => $updated];
    }

    throw new RuntimeException("unknown fn $name");
}

$out = [];
foreach ($inputs['cases'] as $c) {
    $out[] = ['id' => $c['id'], 'input' => $c['input'], 'expected' => cbh_run($c['input'])];
}
wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'function' => $function,
    'reference' => 'wp-includes/blocks/search.php::' . $function,
    'cases' => $out,
]);
echo count($out) . " {$function} cases written\n";
