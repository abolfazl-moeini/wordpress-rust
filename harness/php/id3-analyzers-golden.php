<?php
require_once __DIR__ . '/golden-output.php';
require_once ABSPATH . 'wp-includes/ID3/getid3.php';
require_once ABSPATH . 'wp-includes/ID3/getid3.lib.php';
new getID3(); // defines GETID3_INCLUDEPATH and constants
require_once ABSPATH . 'wp-includes/ID3/module.audio.dts.php';
require_once ABSPATH . 'wp-includes/ID3/module.audio.ac3.php';
require_once ABSPATH . 'wp-includes/ID3/module.audio.flac.php';
require_once ABSPATH . 'wp-includes/ID3/module.audio.ogg.php';
require_once ABSPATH . 'wp-includes/ID3/module.audio-video.flv.php';

$input_path = $args[0];
$output_path = $args[1];
$spec = json_decode(file_get_contents($input_path), true);
$function = $spec['function'];
$entries = $spec['cases'];

function wprs_id3_setup(array $in): array {
    $bytes = isset($in['bytes']) ? hex2bin($in['bytes']) : '';
    $len = strlen($bytes);
    $getid3 = new getID3();
    $getid3->option_save_attachments = array_key_exists('save_attachments', $in)
        ? ($in['save_attachments'] ? getID3::ATTACHMENTS_INLINE : getID3::ATTACHMENTS_NONE)
        : getID3::ATTACHMENTS_INLINE;
    if (!empty($in['autodetect'])) {
        $getid3->encoding_id3v1_autodetect = true;
    }
    $getid3->info = [
        'filesize' => $len,
        'avdataoffset' => 0,
        'avdataend' => $len - (int) ($in['id3v1_avdataend_minus'] ?? 0),
    ];
    if (!empty($in['preset_illegal_tags'])) {
        $getid3->info['id3v2'] = ['present' => true];
        $getid3->info['id3v1'] = ['present' => true];
        $getid3->info['ape'] = ['present' => true];
    }
    $fp = null;
    if (empty($in['string_mode'])) {
        $fp = tmpfile();
        fwrite($fp, $bytes);
        fseek($fp, 0);
        $getid3->fp = $fp;
    }
    return [$getid3, $bytes, $fp];
}

$cases = [];
foreach ($entries as $entry) {
    $in = $entry['input'];
    [$getid3, $bytes, $fp] = wprs_id3_setup($in);
    $call_mod = $in['call_module'] ?? null;

    try {
        if ($function === 'getid3_dts::Analyze') {
            $h = new getid3_dts($getid3, $call_mod);
            if (!empty($in['string_mode'])) {
                $h->setStringMode($bytes);
            }
            $ret = $h->Analyze();
            $out = ['ret' => $ret, 'info' => $getid3->info];
        } elseif ($function === 'getid3_ac3::Analyze') {
            $h = new getid3_ac3($getid3, $call_mod);
            if (!empty($in['string_mode'])) {
                $h->setStringMode($bytes);
            }
            $ret = $h->Analyze();
            $out = ['ret' => $ret, 'info' => $getid3->info];
        } elseif ($function === 'getid3_flac::Analyze') {
            $h = new getid3_flac($getid3, $call_mod);
            if (!empty($in['string_mode'])) {
                $h->setStringMode($bytes);
            }
            if (($in['method'] ?? null) === 'parseMETAdata') {
                $ret = $h->parseMETAdata();
            } else {
                $ret = $h->Analyze();
            }
            $out = ['ret' => $ret, 'info' => $getid3->info];
        } elseif ($function === 'getid3_ogg::Analyze') {
            $h = new getid3_ogg($getid3, $call_mod);
            if (!empty($in['string_mode'])) {
                $h->setStringMode($bytes);
            }
            $ret = $h->Analyze();
            $out = ['ret' => $ret, 'info' => $getid3->info];
        } elseif ($function === 'getid3_flv::Analyze') {
            $h = new getid3_flv($getid3, $call_mod);
            if (!empty($in['string_mode'])) {
                $h->setStringMode($bytes);
            }
            $ret = $h->Analyze();
            $out = ['ret' => $ret, 'info' => $getid3->info];
        } else {
            throw new RuntimeException("Unknown function: $function");
        }
    } finally {
        if ($fp !== null) {
            fclose($fp);
        }
    }

    $cases[] = [
        'id' => $entry['id'],
        'input' => $in,
        'expected' => wprs_url_transport($out),
    ];
}

$source_map = [
    'getid3_dts::Analyze' => 'wp-includes/ID3/module.audio.dts.php',
    'getid3_ac3::Analyze' => 'wp-includes/ID3/module.audio.ac3.php',
    'getid3_flac::Analyze' => 'wp-includes/ID3/module.audio.flac.php',
    'getid3_ogg::Analyze' => 'wp-includes/ID3/module.audio.ogg.php',
    'getid3_flv::Analyze' => 'wp-includes/ID3/module.audio-video.flv.php',
];

wprs_write_golden($output_path, [
    'reference_version' => get_bloginfo('version'),
    'reference' => $source_map[$function] . '::' . $function,
    'function' => $function,
    'cases' => $cases,
]);
echo "wrote " . count($cases) . " cases for $function\n";
