<?php
global $wpdb;
$programs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$version = get_bloginfo('version');
$saved = [$wpdb->options, $GLOBALS['wp_object_cache'], $GLOBALS['wp_filter'], wp_installing()];
if (false === $wpdb->query('CREATE TEMPORARY TABLE wprs_option_oracle LIKE ' . $wpdb->options)) { throw new RuntimeException('Could not create option oracle table'); }
$output = [];
try {
    $wpdb->options = 'wprs_option_oracle';
    foreach ($programs as $i => $program) {
        $wpdb->query('TRUNCATE TABLE wprs_option_oracle');
        foreach ($program['rows'] as $row) {
            if (false === $wpdb->insert($wpdb->options, ['option_name' => $row['name'],
                'option_value' => (string) maybe_serialize($row['value']), 'autoload' => $row['autoload']])) { throw new RuntimeException('Could not seed option oracle row'); }
        }
        $GLOBALS['wp_object_cache'] = new WP_Object_Cache();
        $GLOBALS['wp_filter'] = [];
        wp_installing($program['installing'] ?? false);
        $queries = [];
        $calls = [];
        add_filter('query', static function ($sql) use (&$queries) {
            if (str_starts_with($sql, 'SELECT') && str_contains($sql, 'wprs_option_oracle')) {
                $queries[] = str_contains($sql, 'WHERE autoload') ? 'autoload' :
                    (str_contains($sql, 'WHERE option_name IN') ? 'batch' :
                    (str_contains($sql, 'WHERE option_name') ? 'value' : 'all'));
            }
            return $sql;
        });
        // Observe hooks without modifying them. Compare option value/default args;
        // alloptions hooks contain storage-format-specific raw bytes, so record
        // their names and keys instead. Actual load results are decoded below.
        add_filter('all', static function ($hook, ...$arguments) use (&$calls) {
            if (str_starts_with($hook, 'pre_option') || str_starts_with($hook, 'default_option_') ||
                str_starts_with($hook, 'option_')) {
                $calls[] = ['hook' => $hook, 'args' => $arguments];
            } elseif (in_array($hook, ['pre_wp_load_alloptions', 'pre_cache_alloptions', 'alloptions', 'wp_autoload_values_to_autoload'], true)) {
                $calls[] = ['hook' => $hook];
            }
        }, 10, PHP_INT_MAX);
        foreach ($program['hooks'] ?? [] as $index => $definition) {
            add_filter($definition['hook'], static function ($value) use ($definition) {
                if (isset($definition['read'])) { return get_option($definition['read']); }
                return $definition['return'];
            }, 10 + $index, 1);
        }
        $results = [];
        foreach ($program['ops'] as $op) {
            switch ($op['op']) {
                case 'prime': $results[] = wp_prime_option_caches($op['names']); break;
                case 'get_many': $results[] = get_options($op['names']); break;
                case 'get': $results[] = array_key_exists('default', $op) ? get_option($op['name'], $op['default']) : get_option($op['name']); break;
                case 'load': $results[] = array_map('maybe_unserialize', wp_load_alloptions($op['force'] ?? false)); break;
                case 'autoload_values': $results[] = wp_autoload_values_to_autoload(); break;
                case 'flush': $results[] = wp_cache_flush(); break;
                case 'row':
                    if (false === $wpdb->replace($wpdb->options, ['option_name' => $op['name'], 'option_value' => (string) maybe_serialize($op['value']), 'autoload' => $op['autoload']])) { throw new RuntimeException('Could not replace option oracle row'); }
                    $results[] = null; break;
                default: throw new RuntimeException('Unknown options test operation');
            }
        }
        $output[] = ['id' => sprintf('options:%04d', $i), 'input' => $program,
            'expected' => ['results' => $results, 'calls' => $calls, 'queries' => $queries]];
    }
} finally {
    [$wpdb->options, $GLOBALS['wp_object_cache'], $GLOBALS['wp_filter'], $installing] = $saved;
    wp_installing($installing);
    $wpdb->query('DROP TEMPORARY TABLE wprs_option_oracle');
}
file_put_contents($args[1], wp_json_encode(['reference_version' => $version,
    'source' => 'wp-includes/option.php', 'cases' => $output],
    JSON_PRETTY_PRINT | JSON_PRESERVE_ZERO_FRACTION | JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES) . "\n");
echo count($output) . " options oracle programs generated\n";
