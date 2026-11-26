<?php
require_once __DIR__ . "/golden-output.php";
// Test oracle only. Runs the pure wpdb methods on the connected $wpdb; the
// placeholder escape prepare() adds is removed, as the `query` filter does.
global $wpdb;
$inputs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$function = $inputs['function'];
add_filter('doing_it_wrong_trigger_error', '__return_false');
add_filter('deprecated_function_trigger_error', '__return_false');
$call = static function (string $method, ...$args) use ($wpdb) {
    return (function () use ($method, $args) { return $this->$method(...$args); })->call($wpdb);
};
$set_unsafe = static function (bool $value) use ($wpdb) {
    (function () use ($value) { $this->allow_unsafe_unquoted_parameters = $value; })->call($wpdb);
};
$output = [];
foreach ($inputs['cases'] as $case) {
    $in = $case['input'];
    switch ($function) {
        case 'wpdb::prepare':
            $set_unsafe($in['unsafe']);
            $query = null === $in['query'] ? null : hex2bin($in['query']);
            try {
                $r = 'array' === $in['mode'] ? $wpdb->prepare($query, $in['args']) : $wpdb->prepare($query, ...$in['args']);
                $value = is_string($r) ? bin2hex($wpdb->remove_placeholder_escape($r)) : $r;
            } catch (\Throwable $e) {
                $value = ['error' => get_class($e)];
            }
            $set_unsafe(true);
            break;
        case 'wpdb::esc_like': $value = bin2hex($wpdb->esc_like(hex2bin($in['text']))); break;
        case 'wpdb::quote_identifier': $value = bin2hex($wpdb->quote_identifier(hex2bin($in['text']))); break;
        case 'wpdb::check_ascii': $value = $call('check_ascii', hex2bin($in['text'])); break;
        case 'wpdb::get_table_from_query':
            $r = $call('get_table_from_query', hex2bin($in['query']));
            $value = is_string($r) ? bin2hex($r) : $r;
            break;
        case 'wpdb::_real_escape': $value = wprs_url_transport($wpdb->remove_placeholder_escape($wpdb->_real_escape($in['value']))); break;
        case 'wpdb::_escape':
            $r = $wpdb->_escape($in['value']);
            if (is_array($r)) { array_walk_recursive($r, static function (&$v) use ($wpdb) { $v = $wpdb->remove_placeholder_escape($v); }); }
            $value = wprs_url_transport(is_array($r) ? $r : $wpdb->remove_placeholder_escape($r));
            break;
        case 'wpdb::escape': $value = wprs_url_transport(@$wpdb->escape($in['value'])); break;
        case 'wpdb::_weak_escape': $value = wprs_url_transport(@$wpdb->_weak_escape(is_array($in['value']) ? 'Array' : $in['value'])); break;
        case 'wpdb::escape_by_ref':
            $v = $in['value'];
            $wpdb->escape_by_ref($v);
            $value = wprs_url_transport(is_string($v) ? $wpdb->remove_placeholder_escape($v) : $v);
            break;
    }
    $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
}
wprs_write_golden($args[1], ['reference_version' => get_bloginfo('version'), 'function' => $function,
    'reference' => 'wp-includes/class-wpdb.php::' . $function, 'cases' => $output]);
