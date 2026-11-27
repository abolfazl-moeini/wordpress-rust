<?php
require_once __DIR__ . '/golden-output.php';
require_once ABSPATH . 'wp-admin/includes/class-wp-screen.php';

function wprs_screen_wire($value) {
    if (is_string($value)) {
        return ['hex' => bin2hex($value)];
    }
    if (is_array($value)) {
        $entries = [];
        foreach ($value as $key => $item) {
            $entries[] = [wprs_screen_wire($key), wprs_screen_wire($item)];
        }
        return ['array' => $entries];
    }
    return $value;
}

$input = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
foreach ($input['cases'] as &$case) {
    $screen = clone WP_Screen::get(empty($case['input']['front']) ? 'edit-post' : 'front');
    $expected = [];
    foreach ($case['input']['ops'] as $arguments) {
        $method = array_shift($arguments);
        ob_start();
        $result = $screen->$method(...$arguments);
        $output = ob_get_clean();
        if ('render_screen_reader_content' === $method) {
            $result = $output;
        } elseif ('set_parentage' === $method) {
            $result = [$screen->parent_file, $screen->parent_base];
        }
        $expected[] = wprs_screen_wire($result);
    }
    $case['expected'] = $expected;
}
unset($case);

wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'reference' => 'wp-admin/includes/class-wp-screen.php::' . $input['function'],
    'function' => $input['function'],
    'cases' => $input['cases'],
]);
