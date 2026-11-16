<?php
// Dumps WP_Theme_JSON class constants as JSON. The output is committed as
// wp-includes/wprs-theme/data/theme-json-constants.json and re-verified by the
// theme:json-constants harness case.
$reflection = new ReflectionClass(WP_Theme_JSON::class);
$constants = $reflection->getConstants();
ksort($constants);
echo json_encode($constants, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES | JSON_PRETTY_PRINT | JSON_PRESERVE_ZERO_FRACTION), "\n";
