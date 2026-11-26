<?php
require_once __DIR__ . '/golden-output.php';
// Test oracle only. Runs pure helpers of the pinned core block render files.
$inputs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$function = $inputs['function'];
foreach (['search', 'social-link', 'home-link', 'navigation-link', 'gallery', 'page-list'] as $b) {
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
];
wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'function' => $function,
    'reference' => 'wp-includes/blocks/' . $sources[$function] . '.php::' . $function,
    'cases' => $output,
]);
echo count($output) . " {$function} cases written\n";
