<?php
// Read-only live fixture evidence. No other option values are emitted.
$results = [];
foreach (['wprs_db_version', 'wprs_fixture_ids', 'posts_per_page', 'wprs_missing_fixture_option', 'WPRS_DB_VERSION', "wprs_missing_fixture_option' OR 1=1 --"] as $name) {
    $results[] = ['name' => $name, 'value' => get_option($name)];
}
echo wp_json_encode($results, JSON_PRESERVE_ZERO_FRACTION | JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES);
