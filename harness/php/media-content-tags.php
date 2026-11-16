<?php
// media.php content tag oracle: runs wp_filter_content_tags,
// apply_filters('the_content') and wp_get_loading_optimization_attributes
// programs, compared with `wprs content-tags-check`. Each program starts
// from fresh request-level counters (the media.php function statics) and a
// fresh main query; `in_the_loop` sets the main query's loop flag per call.
$programs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$out = [];
foreach ($programs as $program) {
    wp_increase_content_media_count(-wp_increase_content_media_count(0));
    wp_high_priority_element_flag(true);
    wp_omit_loading_attr_threshold(true);
    wp_cache_flush();
    wp_set_current_user(0);
    $GLOBALS['wp_the_query'] = new WP_Query();
    $GLOBALS['wp_query'] = $GLOBALS['wp_the_query'];
    $results = [];
    foreach ($program as $call) {
        $GLOBALS['wp_query']->in_the_loop = !empty($call['in_the_loop']);
        $context = $call['context'] ?? null;
        if (isset($call['post'])) {
            $GLOBALS['post'] = get_post($call['post']);
            setup_postdata($GLOBALS['post']);
        }
        switch ($call['fn']) {
            case 'filter':
                $results[] = wp_filter_content_tags($call['content'], $context);
                break;
            case 'the_content':
                $results[] = apply_filters('the_content', $call['content']);
                break;
            case 'attrs':
                $results[] = (object) wp_get_loading_optimization_attributes(
                    $call['tag'], $call['attr'], $context ?? false);
                break;
        }
    }
    $out[] = $results;
}
echo json_encode($out, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES);
