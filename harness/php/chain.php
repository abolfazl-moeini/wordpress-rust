<?php
// Runs several harness eval-file scripts in one WP-CLI process, in order, to
// save a WordPress boot per script. Each argument is a JSON array
// [script, arg...]; each script sees only its own $args and its own local
// scope, as it would under `wp eval-file script arg...`. An exception stops
// the chain, as it would stop the sequence of separate calls.
foreach ($args as $step) {
    $step = json_decode($step, true, 512, JSON_THROW_ON_ERROR);
    $script = array_shift($step);
    if (!is_string($script) || !is_file($script) || dirname(realpath($script)) !== __DIR__) {
        throw new RuntimeException('Chained scripts must be harness/php scripts');
    }
    (static function (string $__script, array $args): void {
        include $__script;
    })($script, $step);
}
