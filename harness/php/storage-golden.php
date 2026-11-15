<?php
// SPEC §5.3 adapter: PHP scalar casts plus JSON, not PHP serialization on disk.
require_once __DIR__ . '/stored-values.php';
$inputs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$output = [];
foreach ($inputs as $i => $input) {
    $stored = wprs_encode_stored($input);
    $output[] = ['id' => sprintf('storage:%04d', $i), 'input' => $input,
        'stored' => $stored, 'decoded' => wprs_decode_stored($stored)];
}
file_put_contents($args[1], wp_json_encode(['reference_version' => get_bloginfo('version'),
    'contract' => 'SPEC.md §5.3', 'cases' => $output], JSON_PRETTY_PRINT | JSON_PRESERVE_ZERO_FRACTION | JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES) . "\n");
echo count($output) . " storage vectors generated\n";
