<?php
/**
 * Golden generator for 8 wp-includes/ID3/ audio/video modules:
 * ac3, dts, flac, ogg, flv, mp3, riff, asf.
 *
 * Usage: wp eval-file harness/php/getid3-av-golden.php <inputs.json> <output.json>
 */

require_once ABSPATH . WPINC . '/ID3/getid3.php';
require_once ABSPATH . WPINC . '/ID3/getid3.lib.php';
require_once ABSPATH . WPINC . '/ID3/module.audio.ac3.php';
require_once ABSPATH . WPINC . '/ID3/module.audio.dts.php';
require_once ABSPATH . WPINC . '/ID3/module.audio.flac.php';
require_once ABSPATH . WPINC . '/ID3/module.audio.ogg.php';
require_once ABSPATH . WPINC . '/ID3/module.audio-video.flv.php';
require_once ABSPATH . WPINC . '/ID3/module.audio.mp3.php';
require_once ABSPATH . WPINC . '/ID3/module.audio-video.riff.php';
require_once ABSPATH . WPINC . '/ID3/module.audio-video.asf.php';

function wprs_av_sanitize($v) {
    if (is_array($v)) {
        $out = array();
        foreach ($v as $k => $val) {
            $out[$k] = wprs_av_sanitize($val);
        }
        return $out;
    }
    if (is_string($v)) {
        if (!mb_check_encoding($v, 'UTF-8')) {
            return array('__hex' => bin2hex($v));
        }
        return $v;
    }
    return $v;
}

function wprs_av_write_tmp($tag, $hex) {
    $path = sys_get_temp_dir() . '/wprs_php_getid3_av_' . $tag . '_' . getmypid() . '.bin';
    file_put_contents($path, hex2bin($hex));
    return $path;
}

function wprs_av_pick($info, $key) {
    return isset($info[$key]) ? wprs_av_sanitize($info[$key]) : null;
}

function wprs_av_run($function, $input) {
    switch ($function) {
        case 'getid3_ac3::Analyze':
            $path = wprs_av_write_tmp('ac3', $input['hex']);
            $g = new getID3();
            $g->openfile($path);
            $m = new getid3_ac3($g);
            $ok = $m->Analyze();
            if (is_resource($g->fp)) fclose($g->fp);
            @unlink($path);
            return array(
                'ok' => $ok,
                'fileformat' => wprs_av_pick($g->info, 'fileformat'),
                'audio' => wprs_av_pick($g->info, 'audio'),
                'ac3' => wprs_av_pick($g->info, 'ac3'),
                'warning' => wprs_av_pick($g->info, 'warning'),
                'error' => wprs_av_pick($g->info, 'error'),
            );

        case 'getid3_dts::Analyze':
            $path = wprs_av_write_tmp('dts', $input['hex']);
            $g = new getID3();
            $g->openfile($path);
            $m = new getid3_dts($g);
            $ok = $m->Analyze();
            if (is_resource($g->fp)) fclose($g->fp);
            @unlink($path);
            return array(
                'ok' => $ok,
                'fileformat' => wprs_av_pick($g->info, 'fileformat'),
                'audio' => wprs_av_pick($g->info, 'audio'),
                'dts' => wprs_av_pick($g->info, 'dts'),
                'playtime_seconds' => wprs_av_pick($g->info, 'playtime_seconds'),
                'error' => wprs_av_pick($g->info, 'error'),
            );

        case 'getid3_flac::Analyze':
            $path = wprs_av_write_tmp('flac', $input['hex']);
            $g = new getID3();
            $g->openfile($path);
            $m = new getid3_flac($g);
            $ok = $m->Analyze();
            if (is_resource($g->fp)) fclose($g->fp);
            @unlink($path);
            return array(
                'ok' => $ok,
                'fileformat' => wprs_av_pick($g->info, 'fileformat'),
                'audio' => wprs_av_pick($g->info, 'audio'),
                'flac' => wprs_av_pick($g->info, 'flac'),
                'md5_data_source' => wprs_av_pick($g->info, 'md5_data_source'),
                'playtime_seconds' => wprs_av_pick($g->info, 'playtime_seconds'),
                'replay_gain' => wprs_av_pick($g->info, 'replay_gain'),
                'warning' => wprs_av_pick($g->info, 'warning'),
                'error' => wprs_av_pick($g->info, 'error'),
            );

        case 'getid3_ogg::Analyze':
            $path = wprs_av_write_tmp('ogg', $input['hex']);
            $g = new getID3();
            $g->openfile($path);
            $m = new getid3_ogg($g);
            $ok = $m->Analyze();
            if (is_resource($g->fp)) fclose($g->fp);
            @unlink($path);
            return array(
                'ok' => $ok,
                'fileformat' => wprs_av_pick($g->info, 'fileformat'),
                'mime_type' => wprs_av_pick($g->info, 'mime_type'),
                'audio' => wprs_av_pick($g->info, 'audio'),
                'ogg' => wprs_av_pick($g->info, 'ogg'),
                'opus' => wprs_av_pick($g->info, 'opus'),
                'playtime_seconds' => wprs_av_pick($g->info, 'playtime_seconds'),
                'replay_gain' => wprs_av_pick($g->info, 'replay_gain'),
                'warning' => wprs_av_pick($g->info, 'warning'),
                'error' => wprs_av_pick($g->info, 'error'),
            );

        case 'getid3_flv::Analyze':
            $path = wprs_av_write_tmp('flv', $input['hex']);
            $g = new getID3();
            $g->openfile($path);
            $m = new getid3_flv($g);
            $ok = $m->Analyze();
            if (is_resource($g->fp)) fclose($g->fp);
            @unlink($path);
            return array(
                'ok' => $ok,
                'fileformat' => wprs_av_pick($g->info, 'fileformat'),
                'audio' => wprs_av_pick($g->info, 'audio'),
                'video' => wprs_av_pick($g->info, 'video'),
                'flv' => wprs_av_pick($g->info, 'flv'),
                'playtime_seconds' => wprs_av_pick($g->info, 'playtime_seconds'),
                'bitrate' => wprs_av_pick($g->info, 'bitrate'),
                'error' => wprs_av_pick($g->info, 'error'),
            );

        case 'getid3_mp3::Analyze':
            $op = isset($input['op']) ? $input['op'] : 'analyze';
            $path = wprs_av_write_tmp('mp3', $input['hex']);
            $g = new getID3();
            $g->openfile($path);
            $m = new getid3_mp3($g);
            if ($op === 'bruteforce') {
                $ok = $m->getOnlyMPEGaudioInfoBruteForce();
                if (is_resource($g->fp)) fclose($g->fp);
                @unlink($path);
                return array(
                    'ok' => $ok,
                    'fileformat' => wprs_av_pick($g->info, 'fileformat'),
                    'audio' => wprs_av_pick($g->info, 'audio'),
                    'mpeg' => wprs_av_pick($g->info, 'mpeg'),
                    'error' => wprs_av_pick($g->info, 'error'),
                );
            }
            if ($op === 'freeformat') {
                $fl = $m->FreeFormatFrameLength(0, true);
                if (is_resource($g->fp)) fclose($g->fp);
                @unlink($path);
                return array(
                    'fl' => $fl === false ? null : $fl,
                    'error' => wprs_av_pick($g->info, 'error'),
                );
            }
            $ok = $m->Analyze();
            if (is_resource($g->fp)) fclose($g->fp);
            @unlink($path);
            return array(
                'ok' => $ok,
                'fileformat' => wprs_av_pick($g->info, 'fileformat'),
                'mime_type' => wprs_av_pick($g->info, 'mime_type'),
                'audio' => wprs_av_pick($g->info, 'audio'),
                'mpeg' => wprs_av_pick($g->info, 'mpeg'),
                'playtime_seconds' => wprs_av_pick($g->info, 'playtime_seconds'),
                'warning' => wprs_av_pick($g->info, 'warning'),
                'error' => wprs_av_pick($g->info, 'error'),
            );

        case 'getid3_riff::Analyze':
            $op = isset($input['op']) ? $input['op'] : 'analyze';
            $g = new getID3();
            $m = new getid3_riff($g);
            if ($op === 'amv') {
                $path = wprs_av_write_tmp('amv', $input['hex']);
                $g->openfile($path);
                $amv = $m->ParseRIFFAMV(0, strlen(hex2bin($input['hex'])));
                if (is_resource($g->fp)) fclose($g->fp);
                @unlink($path);
                return array(
                    'amv' => wprs_av_sanitize($amv),
                    'audio' => wprs_av_pick($g->info, 'audio'),
                    'video' => wprs_av_pick($g->info, 'video'),
                    'playtime_seconds' => wprs_av_pick($g->info, 'playtime_seconds'),
                );
            }
            if ($op === 'wavpack') {
                $ok = $m->parseWavPackHeader(hex2bin($input['hex']));
                return array(
                    'ok' => $ok,
                    'wavpack' => wprs_av_pick($g->info, 'wavpack'),
                );
            }
            if ($op === 'riffdata') {
                $g->info = array(
                    'filenamepath' => '/tmp/virtual.wav',
                    'tags' => array(),
                    'warning' => array(),
                    'error' => array(),
                    'comments' => array(),
                );
                $data = hex2bin($input['hex']);
                $ret = $m->ParseRIFFdata($data);
                return array(
                    'ret' => $ret,
                    'riff_header_size' => isset($g->info['riff']['header_size']) ? $g->info['riff']['header_size'] : null,
                    'error' => wprs_av_pick($g->info, 'error'),
                );
            }
            $path = wprs_av_write_tmp('riff', $input['hex']);
            $g->openfile($path);
            $ok = $m->Analyze();
            if (is_resource($g->fp)) fclose($g->fp);
            @unlink($path);
            return array(
                'ok' => $ok,
                'fileformat' => wprs_av_pick($g->info, 'fileformat'),
                'audio' => wprs_av_pick($g->info, 'audio'),
                'riff' => wprs_av_pick($g->info, 'riff'),
                'playtime_seconds' => wprs_av_pick($g->info, 'playtime_seconds'),
                'warning' => wprs_av_pick($g->info, 'warning'),
                'error' => wprs_av_pick($g->info, 'error'),
            );

        case 'getid3_asf::Analyze':
            $op = isset($input['op']) ? $input['op'] : 'analyze';
            $g = new getID3();
            $m = new getid3_asf($g);
            if ($op === 'helpers') {
                $trim_out = getid3_asf::TrimConvert(hex2bin($input['trim_hex']));
                $pic_bytes = hex2bin($input['wmpic_hex']);
                $pic_out = $m->ASF_WMpicture($pic_bytes);
                return array(
                    'trim_out' => $trim_out,
                    'pic_out' => wprs_av_sanitize($pic_out),
                );
            }
            $path = wprs_av_write_tmp('asf', $input['hex']);
            $g->openfile($path);
            $ok = $m->Analyze();
            if (is_resource($g->fp)) fclose($g->fp);
            @unlink($path);
            return array(
                'ok' => $ok,
                'fileformat' => wprs_av_pick($g->info, 'fileformat'),
                'audio' => wprs_av_pick($g->info, 'audio'),
                'asf' => wprs_av_pick($g->info, 'asf'),
                'playtime_seconds' => wprs_av_pick($g->info, 'playtime_seconds'),
                'bitrate' => wprs_av_pick($g->info, 'bitrate'),
                'error' => wprs_av_pick($g->info, 'error'),
            );

        default:
            throw new RuntimeException('Unknown function: ' . $function);
    }
}

$sources = array(
    'getid3_ac3::Analyze' => 'wp-includes/ID3/module.audio.ac3.php',
    'getid3_dts::Analyze' => 'wp-includes/ID3/module.audio.dts.php',
    'getid3_flac::Analyze' => 'wp-includes/ID3/module.audio.flac.php',
    'getid3_ogg::Analyze' => 'wp-includes/ID3/module.audio.ogg.php',
    'getid3_flv::Analyze' => 'wp-includes/ID3/module.audio-video.flv.php',
    'getid3_mp3::Analyze' => 'wp-includes/ID3/module.audio.mp3.php',
    'getid3_riff::Analyze' => 'wp-includes/ID3/module.audio-video.riff.php',
    'getid3_asf::Analyze' => 'wp-includes/ID3/module.audio-video.asf.php',
);

$in_path  = $args[0];
$out_path = $args[1];
$spec     = json_decode(file_get_contents($in_path), true);
$function = $spec['function'];
$out      = array();

foreach ($spec['cases'] as $case) {
    $out[] = array(
        'id'       => $case['id'],
        'input'    => $case['input'],
        'expected' => wprs_av_run($function, $case['input']),
    );
}

$doc = array(
    'reference_version' => get_bloginfo('version'),
    'reference'         => $sources[$function] . '::' . $function,
    'function'          => $function,
    'cases'             => $out,
);
file_put_contents($out_path, json_encode($doc, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES) . "\n");
echo "wrote " . count($out) . " cases for " . $function . "\n";
