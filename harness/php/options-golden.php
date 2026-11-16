<?php
global $wpdb;
$programs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$version = get_bloginfo('version');
$storage_contract = $args[2] ?? 'SPEC5.3';
if (!in_array($storage_contract, ['SPEC5.3', 'php'], true)) { throw new RuntimeException('Unknown storage contract'); }
require_once __DIR__ . '/stored-values.php';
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
        if ($storage_contract === 'php') {
            add_filter('wp_default_autoload_value', 'wp_filter_default_autoload_value_via_option_size', 5, 4);
        } else {
            // Only adapt the stored payload passed to the real WordPress size
            // function. Every option API and the policy algorithm remain native.
            add_filter('wp_default_autoload_value', static function ($autoload, $option, $value) {
                $stored = is_array($value) || is_object($value) || is_string($value) ? wprs_encode_stored($value) : $value;
                return wp_filter_default_autoload_value_via_option_size($autoload, $option, $value, $stored);
            }, 5, 3);
        }
        wp_installing($program['installing'] ?? false);
        $queries = [];
        $calls = [];
        add_filter('query', static function ($sql) use (&$queries) {
            if (str_starts_with($sql, 'SELECT') && str_contains($sql, 'wprs_option_oracle')) {
                $queries[] = str_starts_with($sql, 'SELECT option_name FROM') ? 'autoload_candidates' :
                    (str_contains($sql, 'WHERE autoload') ? 'autoload' :
                    (str_contains($sql, 'WHERE option_name IN') ? 'batch' :
                    (str_contains($sql, 'SELECT autoload') ? 'autoload_value' :
                    (str_contains($sql, 'WHERE option_name') ? 'value' : 'all'))));
            } elseif (str_starts_with($sql, 'DELETE') && str_contains($sql, 'wprs_option_oracle')) {
                $queries[] = 'delete';
            } elseif (str_starts_with($sql, 'INSERT') && str_contains($sql, 'wprs_option_oracle')) {
                $queries[] = 'insert';
            } elseif (str_starts_with($sql, 'UPDATE') && str_contains($sql, 'wprs_option_oracle')) {
                $queries[] = 'update';
            }
            return $sql;
        });
        // Observe hooks without modifying them. Compare option value/default args;
        // alloptions hooks contain storage-format-specific raw bytes, so record
        // their names and keys instead. Actual load results are decoded below.
        add_filter('all', static function ($hook, ...$arguments) use (&$calls) {
            if (str_starts_with($hook, 'pre_option') || str_starts_with($hook, 'default_option_') ||
                str_starts_with($hook, 'option_') || str_starts_with($hook, 'delete_option') || $hook === 'deleted_option' || str_starts_with($hook, 'sanitize_option_') ||
                str_starts_with($hook, 'add_option') || $hook === 'added_option' || str_starts_with($hook, 'pre_update_option') ||
                str_starts_with($hook, 'update_option') || $hook === 'updated_option' || str_contains($hook, 'site_option')) {
                $calls[] = ['hook' => $hook, 'args' => $arguments];
            } elseif (in_array($hook, ['pre_wp_load_alloptions', 'pre_cache_alloptions', 'alloptions', 'wp_autoload_values_to_autoload', 'wp_default_autoload_value', 'wp_max_autoloaded_option_size'], true)) {
                $calls[] = ['hook' => $hook];
            }
        }, 10, PHP_INT_MAX);
        foreach ($program['hooks'] ?? [] as $index => $definition) {
            add_filter($definition['hook'], static function ($value) use ($definition) {
                global $wpdb;
                if (isset($definition['remove_row'])) {
                    $wpdb->delete($wpdb->options, ['option_name' => $definition['remove_row']]);
                    return $value;
                }
                if (isset($definition['read_site'])) { return get_site_option($definition['read_site']); }
                if (isset($definition['read'])) { return get_option($definition['read']); }
                return $definition['return'];
            }, 10 + $index, 1);
        }
        $results = [];
        foreach ($program['ops'] as $op) {
            switch ($op['op']) {
                case 'site_get': $results[] = get_site_option($op['name'], array_key_exists('default', $op) ? $op['default'] : false); break;
                case 'site_add': $results[] = add_site_option($op['name'], $op['value']); break;
                case 'site_update': $results[] = update_site_option($op['name'], $op['value']); break;
                case 'site_delete': $results[] = delete_site_option($op['name']); break;
                case 'autoload_set': $results[] = wp_set_option_autoload_values($op['values']); break;
                case 'autoload_one': $results[] = wp_set_option_autoload($op['name'], $op['value']); break;
                case 'autoload_many': $results[] = wp_set_options_autoload($op['names'], $op['value']); break;
                case 'update': $results[] = update_option($op['name'], $op['value'], $op['autoload'] ?? null); break;
                case 'add': $results[] = add_option($op['name'], $op['value'], '', $op['autoload'] ?? null); break;
                case 'delete': $results[] = delete_option($op['name']); break;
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
        $expected = ['results' => $results, 'calls' => $calls, 'queries' => $queries];
        if (!empty($program['snapshot'])) {
            // Low-level read avoids adding fixture observation to product query logs.
            $state = $wpdb->dbh->query('SELECT option_id,option_name,option_value,autoload FROM wprs_option_oracle ORDER BY option_name')->fetch_all(MYSQLI_ASSOC);
            $ddl = $wpdb->dbh->query('SHOW CREATE TABLE wprs_option_oracle')->fetch_row()[1];
            preg_match('/AUTO_INCREMENT=(\d+)/', $ddl, $next);
            $expected['next_id'] = isset($next[1]) ? (int) $next[1] : 1;
            $expected['state'] = array_map(static fn($row) => ['id' => (int) $row['option_id'], 'name' => $row['option_name'],
                'value' => maybe_unserialize($row['option_value']), 'autoload' => $row['autoload']], $state);
        }
        $output[] = ['id' => sprintf('options:%04d', $i), 'input' => $program, 'expected' => $expected];
    }
} finally {
    [$wpdb->options, $GLOBALS['wp_object_cache'], $GLOBALS['wp_filter'], $installing] = $saved;
    wp_installing($installing);
    $wpdb->query('DROP TEMPORARY TABLE wprs_option_oracle');
}
file_put_contents($args[1], wp_json_encode(['reference_version' => $version,
    'source' => 'wp-includes/option.php', 'stored_format_contract' => $storage_contract, 'cases' => $output],
    JSON_PRETTY_PRINT | JSON_PRESERVE_ZERO_FRACTION | JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES) . "\n");
echo count($output) . " options oracle programs generated\n";
