<?php
// Read-only live fixture evidence. No other option values are emitted.
$results = [];
$names = ['wprs_db_version', 'wprs_fixture_ids', 'posts_per_page', 'wprs_missing_fixture_option', 'WPRS_DB_VERSION', "wprs_missing_fixture_option' OR 1=1 --"];
foreach ($names as $name) {
    $results[] = ['name' => $name, 'value' => get_option($name)];
}
wp_cache_flush();
echo wp_json_encode(['reads' => $results, 'bulk' => get_options($names)], JSON_PRESERVE_ZERO_FRACTION | JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES);
