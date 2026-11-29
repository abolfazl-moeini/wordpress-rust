<?php
namespace SimplePie {
    function time(): int {
        return 1764000000;
    }
}

namespace {
    require_once __DIR__ . '/golden-output.php';
    require_once ABSPATH . 'wp-includes/SimplePie/autoloader.php';

    $document = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
    $cases = $document['cases'];
    $build = new ReflectionProperty(SimplePie\Misc::class, 'SIMPLEPIE_BUILD');
    $build->setValue(null, 1763000000);
    foreach ($cases as &$case) {
        $input = $case['input'];
        $feed = new SimplePie\SimplePie();
        $feed->enable_cache(false);
        $initial_raw = $feed->get_raw_data();
        if ($input['xml'] !== null) {
            $feed->set_raw_data(hex2bin($input['xml']));
        }
        $feed->set_input_encoding($input['override']);
        $success = $feed->init();
        $raw = $feed->get_raw_data();
        $error = $feed->error();
        $case['expected'] = [
            'success' => $success,
            'initial_raw' => $initial_raw,
            'raw' => $raw === null ? null : bin2hex($raw),
            'error' => $error === null ? null : bin2hex($error),
            'data' => bin2hex(serialize($feed->data)),
        ];
    }
    unset($case);
    wprs_write_golden($args[1], [
        'reference_version' => get_bloginfo('version'),
        'reference' => 'wp-includes/SimplePie/src/SimplePie.php::' . $document['function'],
        'function' => $document['function'],
        'cases' => $cases,
    ]);
}
