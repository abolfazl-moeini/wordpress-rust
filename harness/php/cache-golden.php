<?php
$programs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$version = get_bloginfo('version');
$output = [];
$saved = $GLOBALS['wp_object_cache'];
$original_suspend = wp_suspend_cache_addition();
try {
    foreach ($programs as $i => $program) {
        wp_suspend_cache_addition(false);
        $cache = new WP_Object_Cache();
        // Class state only; this does not claim full multisite fixture coverage.
        $cache->multisite = $program['multisite'];
        $cache->blog_prefix = $program['multisite'] ? '1:' : '';
        $GLOBALS['wp_object_cache'] = $cache;
        $results = [];
        foreach ($program['ops'] as $op) {
            $key = $op['key'] ?? 'unused';
            $group = $op['group'] ?? 'default';
            if ($op['op'] === 'get') {
                $found = null;
                $value = wp_cache_get($key, $group, $op['force'] ?? false, $found);
                $results[] = ['value' => $value, 'found' => $found];
                continue;
            }
            $results[] = match ($op['op']) {
                'set' => wp_cache_set($key, $op['data'], $group, $op['expire'] ?? 0),
                'add' => wp_cache_add($key, $op['data'], $group, $op['expire'] ?? 0),
                'replace' => wp_cache_replace($key, $op['data'], $group, $op['expire'] ?? 0),
                'delete' => wp_cache_delete($key, $group),
                'incr' => wp_cache_incr($key, $op['offset'] ?? 1, $group),
                'decr' => wp_cache_decr($key, $op['offset'] ?? 1, $group),
                'set_multiple' => wp_cache_set_multiple($op['data'], $group),
                'add_multiple' => wp_cache_add_multiple($op['data'], $group),
                'get_multiple' => wp_cache_get_multiple($op['keys'], $group),
                'delete_multiple' => wp_cache_delete_multiple($op['keys'], $group),
                'flush' => wp_cache_flush(),
                'flush_group' => wp_cache_flush_group($group),
                'switch' => wp_cache_switch_to_blog($op['id']),
                'global' => wp_cache_add_global_groups($op['groups']),
                'suspend' => wp_suspend_cache_addition($op['value'] ?? null),
                'supports' => wp_cache_supports($op['feature']),
                default => throw new RuntimeException('Unknown cache test operation'),
            };
        }
        $output[] = ['id' => sprintf('cache:%04d', $i), 'input' => $program,
            'expected' => ['results' => $results, 'hits' => $cache->cache_hits, 'misses' => $cache->cache_misses]];
    }
} finally {
    $GLOBALS['wp_object_cache'] = $saved;
    wp_suspend_cache_addition($original_suspend);
}
file_put_contents($args[1], wp_json_encode(['reference_version' => $version,
    'source' => 'wp-includes/cache.php; wp-includes/class-wp-object-cache.php', 'cases' => $output],
    JSON_PRETTY_PRINT | JSON_PRESERVE_ZERO_FRACTION | JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES) . "\n");
echo count($output) . " cache oracle programs generated\n";
