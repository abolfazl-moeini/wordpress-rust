<?php
require_once __DIR__ . '/golden-output.php';
require_once __DIR__ . '/theme-patterns-case.php';
// Test oracle only. Runs the pinned WP_Theme block-pattern file and cache methods against a
// throwaway theme directory. The site transient writes of one case happen inside a transaction
// that is rolled back, so the reference database is left as it was. wp_get_development_mode()
// caches its answer for the process, so the development-mode cases run in a fresh process with
// WP_DEVELOPMENT_MODE defined.
$inputs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$function = $inputs['function'];

$output = [];
foreach ($inputs['cases'] as $i => $case) {
    $in = $case['input'];
    if (!empty($in['dev'])) {
        $script = tempnam(sys_get_temp_dir(), 'wprs-tp');
        file_put_contents($script, '<?php
define("WP_DEVELOPMENT_MODE", "theme");
define("WP_USE_THEMES", false);
require $argv[1] . "wp-load.php";
require $argv[2];
$input = json_decode($argv[5], true);
echo "\n@@" . json_encode(tp_run($argv[3], $input, (int) $argv[4])) . "@@\n";
');
        $cmd = escapeshellarg(PHP_BINARY) . ' ' . escapeshellarg($script) . ' ' . escapeshellarg(ABSPATH) . ' '
            . escapeshellarg(__DIR__ . '/theme-patterns-case.php') . ' ' . escapeshellarg($function) . ' ' . $i . ' ' . escapeshellarg(json_encode($in));
        $raw = shell_exec($cmd . ' 2>/dev/null');
        unlink($script);
        if (!preg_match('/@@(.*)@@/s', (string) $raw, $m)) {
            throw new Exception('case child failed: ' . substr((string) $raw, 0, 300));
        }
        $value = json_decode($m[1], true, 512, JSON_THROW_ON_ERROR);
    } else {
        $value = tp_run($function, $in, $i);
    }
    $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
}
wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'function' => $function,
    'reference' => 'wp-includes/class-wp-theme.php::' . $function,
    'cases' => $output,
]);
echo count($output) . " {$function} cases written\n";
