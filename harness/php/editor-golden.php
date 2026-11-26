<?php
require_once __DIR__ . '/golden-output.php';
require_once __DIR__ . '/editor-case.php';
// Test oracle only. Runs the pinned _WP_Editors helpers. The class keeps static state, so the
// cases that read or write it run in a fresh PHP process.
$inputs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$function = $inputs['function'];
$in_process = ['_WP_Editors::get_translation', '_WP_Editors::_parse_init'];

$output = [];
foreach ($inputs['cases'] as $case) {
    $in = $case['input'];
    if (in_array($function, $in_process, true)) {
        $value = ed_run($function, $in);
    } else {
        $script = tempnam(sys_get_temp_dir(), 'wprs-editor');
        file_put_contents($script, '<?php
define("WP_USE_THEMES", false);
require $argv[1] . "wp-load.php";
require $argv[2];
$input = json_decode($argv[4], true);
echo "\n@@" . json_encode(ed_run($argv[3], $input)) . "@@\n";
');
        $cmd = escapeshellarg(PHP_BINARY) . ' ' . escapeshellarg($script) . ' ' . escapeshellarg(ABSPATH) . ' '
            . escapeshellarg(__DIR__ . '/editor-case.php') . ' ' . escapeshellarg($function) . ' ' . escapeshellarg(json_encode($in));
        $raw = shell_exec($cmd . ' 2>/dev/null');
        unlink($script);
        if (!preg_match('/@@(.*)@@/s', (string) $raw, $m)) {
            throw new Exception("case child failed: " . substr((string) $raw, 0, 300));
        }
        $value = json_decode($m[1], true, 512, JSON_THROW_ON_ERROR);
    }
    $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
}
wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'function' => $function,
    'reference' => 'wp-includes/class-wp-editor.php::' . $function,
    'cases' => $output,
]);
echo count($output) . " {$function} cases written\n";
