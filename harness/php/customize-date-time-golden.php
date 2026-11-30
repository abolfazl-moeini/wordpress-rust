<?php
// Record the exact fields printed by the pinned date/time template and the timezone information it uses.
require_once ABSPATH . WPINC . '/class-wp-customize-manager.php';
require_once ABSPATH . WPINC . '/class-wp-customize-control.php';
require_once ABSPATH . WPINC . '/customize/class-wp-customize-date-time-control.php';

$spec = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$control = new WP_Customize_Date_Time_Control(new WP_Customize_Manager(), 'date_time', ['settings' => []]);
$prefix = "<div class=\"day-fields clear\">\n" . str_repeat("\t\t\t\t\t\n", 3) . "\t\t\t\t\t";
foreach ($spec['cases'] as &$case) {
    $filters = [];
    foreach ($case['input'] as $option => $value) {
        $filter = 'pre_option_' . $option;
        $filters[$filter] = static fn() => $value;
        add_filter($filter, $filters[$filter]);
    }
    try {
        ob_start();
        $control->content_template();
        $html = ob_get_clean();
        $start = strpos($html, $prefix);
        if ($start === false) {
            throw new RuntimeException('Could not find the date fields in the Customizer template.');
        }
        $start += strlen($prefix);
        $end = strpos($html, "\t\t\t\t</div>", $start);
        if ($end === false) {
            throw new RuntimeException('Could not find the end of the Customizer date fields.');
        }
        $case['expected'] = [
            'fields' => substr($html, $start, $end - $start),
            'timezone' => $control->get_timezone_info(),
        ];
    } finally {
        foreach ($filters as $filter => $callback) {
            remove_filter($filter, $callback);
        }
    }
}
unset($case);
$spec['reference_version'] = wp_get_wp_version();
$spec['reference'] = 'wp-includes/customize/class-wp-customize-date-time-control.php::' . $spec['function'];
file_put_contents($args[1], json_encode($spec, JSON_THROW_ON_ERROR | JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES) . "\n");
