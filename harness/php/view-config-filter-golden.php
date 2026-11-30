<?php
// Golden outputs from the pinned WordPress filter and configuration container.
require_once __DIR__ . '/golden-output.php';

$spec = json_decode(file_get_contents($args[0]), true, flags: JSON_THROW_ON_ERROR);
$cases = [];
foreach ($spec['cases'] as $case) {
    $in = $case['input'];
    $hook = wp_get_entity_view_config_hook_name($in['kind'], $in['name']);
    $trace = [];
    $record = static function ($label, $data, $entity) use (&$trace) {
        $trace[] = [$label, current_filter(), get_class($data), $entity['kind'], $entity['name']];
    };
    $all = null;
    if (isset($in['all_patch'])) {
        $all = static function ($name, $data, $entity) use ($hook, $in, $record) {
            if ($name === $hook) {
                $record('all', $data, $entity);
                $data->set($in['all_patch'], 1);
            }
        };
        add_action('all', $all, 10, 3);
    }
    $callbacks = [];
    foreach ($in['filters'] as $index => $filter) {
        $callback = static function ($data, $entity) use ($index, $filter, $record) {
            $record((string) $index, $data, $entity);
            $data->merge($filter['patch'], 1);
            return empty($filter['return_false']) ? $data : false;
        };
        add_filter($hook, $callback, $filter['priority'], 2);
        $callbacks[] = [$callback, $filter['priority']];
    }
    $before = did_filter($hook);
    try {
        $data = new WP_View_Config_Data($in['config']);
        $result = $data->apply_filters($in['kind'], $in['name']);
    } finally {
        if ($all !== null) {
            remove_action('all', $all, 10);
        }
        foreach ($callbacks as [$callback, $priority]) {
            remove_filter($hook, $callback, $priority);
        }
    }
    $case['expected'] = [
        'result' => wp_json_encode($result, JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE),
        'trace' => $trace,
        'calls' => did_filter($hook) - $before,
    ];
    $cases[] = $case;
}
wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'reference' => 'wp-includes/class-wp-view-config-data.php::' . $spec['function'],
    'function' => $spec['function'],
    'cases' => $cases,
]);
