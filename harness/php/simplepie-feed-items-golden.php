<?php
require_once __DIR__ . '/golden-output.php';
require_once ABSPATH . 'wp-includes/SimplePie/autoloader.php';

function wprs_simplepie_view_item(?SimplePie\Item $item): ?array {
    if ($item === null) {
        return null;
    }
    return [
        'id' => bin2hex($item->get_id()),
        'date' => $item->get_date('U'),
        'enclosure' => $item->get_enclosure()?->get_link(),
    ];
}

$document = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$cases = $document['cases'];
foreach ($cases as &$case) {
    $input = $case['input'];
    $feed = new SimplePie\SimplePie();
    $feed->enable_cache(false);
    $feed->enable_order_by_date($input['order']);
    $feed->set_raw_data($input['xml']);
    if (!$feed->init()) {
        throw new RuntimeException($feed->error());
    }
    $all = $feed->get_items();
    $case['expected'] = [
        'items' => array_map('wprs_simplepie_view_item', $feed->get_items($input['start'], $input['end'])),
        'item' => wprs_simplepie_view_item($feed->get_item($input['key'])),
        'quantity' => $feed->get_item_quantity($input['max']),
        'comparison' => count($all) >= 2 ? SimplePie\SimplePie::sort_items($all[0], $all[1]) : null,
    ];
}
unset($case);
wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'reference' => 'wp-includes/SimplePie/src/SimplePie.php::' . $document['function'],
    'function' => $document['function'],
    'cases' => $cases,
]);
