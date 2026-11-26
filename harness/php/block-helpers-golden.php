<?php
require_once __DIR__ . '/golden-output.php';
// Test oracle only. Runs pure helpers of the pinned core block render files.
$inputs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$function = $inputs['function'];
foreach (['search', 'social-link', 'home-link', 'navigation-link', 'gallery', 'page-list', 'latest-posts', 'navigation-submenu', 'navigation-link/shared/render-submenu-icon', 'latest-comments', 'post-template', 'navigation', 'post-time-to-read', 'heading', 'tabs', 'tab-panel'] as $b) {
    require_once ABSPATH . WPINC . "/blocks/$b.php";
}

function bh_in($v) {
    if (!is_array($v)) { return $v; }
    if (isset($v['hex'])) { return hex2bin($v['hex']); }
    $array = [];
    foreach ($v['array'] as [$k, $val]) { $array[bh_in($k)] = bh_in($val); }
    return $array;
}

function bh_out($v) {
    if (is_string($v)) { return ['hex' => bin2hex($v)]; }
    if (is_array($v)) {
        $out = [];
        foreach ($v as $k => $item) { $out[] = [is_string($k) ? ['hex' => bin2hex($k)] : $k, bh_out($item)]; }
        return ['array' => $out];
    }
    return $v;
}

function bh_parsed($tree) {
    $inner = array_map('bh_parsed', $tree['innerBlocks'] ?? []);
    return ['blockName' => $tree['blockName'], 'attrs' => $tree['attrs'] ?? [], 'innerBlocks' => $inner, 'innerHTML' => '', 'innerContent' => array_fill(0, count($inner), null)];
}

function bh_block_list($trees) {
    $root = new WP_Block(['blockName' => 'core/group', 'attrs' => [], 'innerBlocks' => array_map('bh_parsed', $trees), 'innerHTML' => '', 'innerContent' => array_fill(0, count($trees), null)]);
    return $root->inner_blocks;
}

function bh_run($function, $in) {
    switch ($function) {
        case 'get_border_color_classes_for_block_core_search': return bh_out(get_border_color_classes_for_block_core_search(bh_in($in['attrs'])));
        case 'get_color_classes_for_block_core_search': return bh_out(get_color_classes_for_block_core_search(bh_in($in['attrs'])));
        case 'get_typography_classes_for_block_core_search': return bh_out(get_typography_classes_for_block_core_search(bh_in($in['attrs'])));
        case 'apply_block_core_search_border_styles':
            $w = $b = $i = [];
            apply_block_core_search_border_styles(bh_in($in['attrs']), $in['property'], $w, $b, $i);
            return ['wrapper' => bh_out($w), 'button' => bh_out($b), 'input' => bh_out($i)];
        case 'block_core_social_link_get_color_classes': return bh_out(block_core_social_link_get_color_classes(bh_in($in['context'])));
        case 'block_core_social_link_get_color_styles': return bh_out(block_core_social_link_get_color_styles(bh_in($in['context'])));
        case 'block_core_social_link_services':
            if (!empty($in['hook'])) {
                add_filter('block_core_social_link_get_services', static fn($s) => ['only' => ['name' => 'Only', 'icon' => '<i/>']] + array_slice($s, 0, 2, true));
            }
            switch ($in['op']) {
                case 'icon': $r = block_core_social_link_get_icon(bh_in($in['service'])); break;
                case 'name': $r = block_core_social_link_get_name(bh_in($in['service'])); break;
                default: $r = block_core_social_link_services(bh_in($in['service']), bh_in($in['field']));
            }
            remove_all_filters('block_core_social_link_get_services');
            return bh_out($r);
        case 'block_core_home_link_build_css_colors': return bh_out(block_core_home_link_build_css_colors(bh_in($in['context'])));
        case 'block_core_navigation_link_build_css_colors': return bh_out(block_core_navigation_link_build_css_colors(bh_in($in['context']), [], $in['sub']));
        case 'block_core_gallery_get_column_gap_value': return bh_out(block_core_gallery_get_column_gap_value(bh_in($in['gap']), bh_in($in['fallback'])));
        case 'block_core_gallery_data_id_backcompatibility': return bh_out(block_core_gallery_data_id_backcompatibility(bh_in($in['block'])));
        case 'block_core_page_list_get_submenu_visibility': return bh_out(block_core_page_list_get_submenu_visibility(bh_in($in['context'])));
        case 'block_core_latest_posts_migrate_categories': return bh_out(block_core_latest_posts_migrate_categories(bh_in($in['block'])));
        case 'block_core_latest_posts_get_excerpt_length':
            $GLOBALS['block_core_latest_posts_excerpt_length'] = bh_in($in['value']);
            return bh_out(block_core_latest_posts_get_excerpt_length());
        case 'block_core_navigation_link_maybe_urldecode': return bh_out(block_core_navigation_link_maybe_urldecode(bh_in($in['url'])));
        case 'block_core_navigation_submenu_get_submenu_visibility': return bh_out(block_core_navigation_submenu_get_submenu_visibility(bh_in($in['context'])));
        case 'block_core_shared_navigation_render_submenu_icon':
            $n = [];
            add_action('deprecated_function_run', static function ($fn, $r, $v) use (&$n) { $n[] = [bh_out($fn), bh_out((string) $r), bh_out($v)]; }, 10, 3);
            add_filter('deprecated_function_trigger_error', '__return_false');
            $icon = block_core_shared_navigation_render_submenu_icon();
            $a = block_core_navigation_link_render_submenu_icon();
            $b = block_core_navigation_submenu_render_submenu_icon();
            return ['icon' => bh_out($icon), 'same' => [$a === $icon, $b === $icon], 'notices' => $n];
        case 'wp_latest_comments_draft_or_post_title':
            remove_all_filters('the_title');
            $title = bh_in($in['title']);
            $GLOBALS['post'] = new WP_Post((object) ['ID' => 900123, 'post_title' => (string) $title, 'post_status' => 'publish', 'post_password' => '', 'post_type' => 'post', 'filter' => 'raw']);
            return bh_out(wp_latest_comments_draft_or_post_title());
        case 'block_core_post_template_uses_featured_image': return block_core_post_template_uses_featured_image(bh_block_list(bh_in($in['blocks'])));
        case 'block_core_navigation_get_post_ids': return bh_out(block_core_navigation_get_post_ids(bh_block_list(bh_in($in['blocks']))));
        case 'block_core_post_time_to_read_word_count': return block_core_post_time_to_read_word_count(bh_in($in['text']), $in['type']);
        case 'block_core_heading_render': return bh_out(block_core_heading_render([], bh_in($in['content'])));
        case 'block_core_tabs_generate_tabs_list': return bh_out(block_core_tabs_generate_tabs_list(array_map('bh_parsed', bh_in($in['inner'])), bh_in($in['tabs_id'])));
        case 'block_core_tabs_provide_context':
            $r = block_core_tabs_provide_context(bh_in($in['context']), bh_parsed(bh_in($in['block'])));
            array_walk_recursive($r, static function (&$v) { if (is_string($v)) { $v = preg_replace('/^tabs_\d+(?=$|-tab-)/', 'tabs_N', $v); } });
            return bh_out($r);
        case 'block_core_tab_panel_render':
            $outs = [];
            for ($i = 0; $i < $in['repeat']; $i++) {
                $block = new WP_Block(['blockName' => 'core/tab-panel', 'attrs' => [], 'innerBlocks' => [], 'innerHTML' => '', 'innerContent' => []], ['core/tabs-id' => bh_in($in['tabs_id'])]);
                $outs[] = bh_out(block_core_tab_panel_render([], bh_in($in['content']), $block));
            }
            return $outs;
        case 'block_core_navigation_parse_blocks_from_menu_items':
            $items = array_map(static fn($i) => (object) $i, array_values(bh_in($in['items'])));
            $by = [];
            foreach ($items as $it) { $by[$it->menu_item_parent][] = $it; }
            $n = [];
            add_action('deprecated_function_run', static function ($fn, $r, $v) use (&$n) { $n[] = [bh_out($fn), bh_out((string) $r), bh_out($v)]; }, 10, 3);
            add_filter('deprecated_function_trigger_error', '__return_false');
            $blocks = block_core_navigation_parse_blocks_from_menu_items($items, $by);
            $m = new ReflectionMethod(WP_Classic_To_Block_Menu_Converter::class, 'to_blocks');
            $g = new ReflectionMethod(WP_Classic_To_Block_Menu_Converter::class, 'group_by_parent_id');
            $by2 = $g->invoke(null, $items);
            $blocks2 = $m->invoke(null, $by2[0] ?? [], $by2);
            return ['blocks' => bh_out($blocks), 'grouped_keys' => bh_out(array_keys($by2)), 'converter' => bh_out($blocks2), 'serialized' => bh_out(serialize_blocks($blocks2)), 'notices' => $n];
        case 'block_core_page_list_nest_pages': return bh_out(block_core_page_list_nest_pages(bh_in($in['level']), bh_in($in['children'])));
    }
    throw new Exception("unknown $function");
}

$output = [];
foreach ($inputs['cases'] as $case) {
    $output[] = ['id' => $case['id'], 'input' => $case['input'], 'expected' => bh_run($function, $case['input'])];
}
$sources = [
    'get_border_color_classes_for_block_core_search' => 'search', 'get_color_classes_for_block_core_search' => 'search',
    'get_typography_classes_for_block_core_search' => 'search', 'apply_block_core_search_border_styles' => 'search',
    'block_core_social_link_get_color_classes' => 'social-link', 'block_core_social_link_get_color_styles' => 'social-link',
    'block_core_social_link_services' => 'social-link', 'block_core_home_link_build_css_colors' => 'home-link',
    'block_core_navigation_link_build_css_colors' => 'navigation-link', 'block_core_gallery_get_column_gap_value' => 'gallery',
    'block_core_gallery_data_id_backcompatibility' => 'gallery', 'block_core_page_list_get_submenu_visibility' => 'page-list',
    'block_core_page_list_nest_pages' => 'page-list',
    'block_core_latest_posts_migrate_categories' => 'latest-posts', 'block_core_latest_posts_get_excerpt_length' => 'latest-posts',
    'block_core_navigation_link_maybe_urldecode' => 'navigation-link', 'block_core_navigation_submenu_get_submenu_visibility' => 'navigation-submenu',
    'block_core_shared_navigation_render_submenu_icon' => 'navigation-link/shared/render-submenu-icon',
    'wp_latest_comments_draft_or_post_title' => 'latest-comments', 'block_core_post_template_uses_featured_image' => 'post-template',
    'block_core_navigation_get_post_ids' => 'navigation',
    'block_core_post_time_to_read_word_count' => 'post-time-to-read', 'block_core_heading_render' => 'heading',
    'block_core_tabs_generate_tabs_list' => 'tabs', 'block_core_tabs_provide_context' => 'tabs', 'block_core_tab_panel_render' => 'tab-panel',
    'block_core_navigation_parse_blocks_from_menu_items' => 'navigation',
];
wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'function' => $function,
    'reference' => 'wp-includes/blocks/' . $sources[$function] . '.php::' . $function,
    'cases' => $output,
]);
echo count($output) . " {$function} cases written\n";
