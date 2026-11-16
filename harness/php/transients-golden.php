<?php
require_once __DIR__ . "/golden-output.php";
global $wpdb;
$programs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$version = get_bloginfo('version');
$saved = [$wpdb->options, $GLOBALS['wp_object_cache'], $GLOBALS['wp_filter'], wp_installing(), wp_using_ext_object_cache()];
if (false === $wpdb->query('CREATE TEMPORARY TABLE wprs_option_oracle LIKE ' . $wpdb->options)) { throw new RuntimeException('Could not create option oracle table'); }
$output = [];
try {
    $wpdb->options = 'wprs_option_oracle';
    foreach ($programs as $i => $program) {
      for ($attempt = 0; $attempt < 10; $attempt++) {
        $start = time();
        $program['oracle_time'] = $start;
        $wpdb->query('TRUNCATE TABLE wprs_option_oracle');
        foreach ($program['rows'] as $row) {
            if (false === $wpdb->insert($wpdb->options, ['option_name' => $row['name'],
                'option_value' => (string) maybe_serialize(array_key_exists('time_offset', $row) ? $start + $row['time_offset'] : $row['value']), 'autoload' => $row['autoload']])) { throw new RuntimeException('Could not seed option oracle row'); }
        }
        $GLOBALS['wp_object_cache'] = new WP_Object_Cache();
        $GLOBALS['wp_filter'] = [];
        add_filter('wp_default_autoload_value', 'wp_filter_default_autoload_value_via_option_size', 5, 4);
        wp_installing($program['installing'] ?? false);
        wp_using_ext_object_cache($program['external_cache'] ?? false);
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
                str_starts_with($hook, 'update_option') || $hook === 'updated_option' || str_starts_with($hook, 'pre_transient_') || str_starts_with($hook, 'transient_') ||
                str_starts_with($hook, 'pre_set_transient_') || str_starts_with($hook, 'expiration_of_transient_') ||
                str_starts_with($hook, 'set_transient') || str_starts_with($hook, 'delete_transient_') || $hook === 'deleted_transient' || str_contains($hook, 'site_transient') || str_contains($hook, 'site_option')) {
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
                if (isset($definition['read_transient'])) { return get_transient($definition['read_transient']); }
                if (isset($definition['read'])) { return get_option($definition['read']); }
                return $definition['return'];
            }, 10 + $index, 1);
        }
        $results = [];
        foreach ($program['ops'] as $op) {
            switch ($op['op']) {
                case 'site_prime': $results[] = wp_prime_site_option_caches($op['names']); break;
                case 'site_transient_get': $results[] = get_site_transient($op['name']); break;
                case 'site_transient_set': $results[] = set_site_transient($op['name'], $op['value'], $op['expiration'] ?? 0); break;
                case 'site_transient_delete': $results[] = delete_site_transient($op['name']); break;
                case 'transient_get': $results[] = get_transient($op['name']); break;
                case 'transient_set': $results[] = set_transient($op['name'], $op['value'], $op['expiration'] ?? 0); break;
                case 'transient_delete': $results[] = delete_transient($op['name']); break;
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
        $end = time();
        if ($end !== $start) { continue; }
        $output[] = ['id' => sprintf('transients:%04d', $i), 'input' => $program, 'expected' => $expected,
            'clock_before' => $start, 'clock_after' => $end, 'clock_retries' => $attempt];
        break;
      }
      if ($attempt === 10) { throw new RuntimeException('Could not observe one transient program within a stable clock second'); }
    }
} finally {
    [$wpdb->options, $GLOBALS['wp_object_cache'], $GLOBALS['wp_filter'], $installing, $external] = $saved;
    wp_installing($installing);
    wp_using_ext_object_cache($external);
    $wpdb->query('DROP TEMPORARY TABLE wprs_option_oracle');
}
wprs_write_golden($args[1], ['reference_version' => $version,
    'source' => 'wp-includes/option.php::transient APIs', 'clock' => 'observed PHP time(), retry on boundary', 'cases' => $output]);
echo count($output) . " transient oracle programs generated\n";
