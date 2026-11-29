<?php
/**
 * Golden generator for wp-includes/ID3/getid3.php and tag modules
 * (apetag, lyrics3, id3v1, id3v2).
 *
 * Usage: wp eval-file harness/php/getid3-tags-golden.php <inputs.json> <output.json>
 */

require_once ABSPATH . WPINC . '/ID3/getid3.php';
require_once ABSPATH . WPINC . '/ID3/getid3.lib.php';
require_once ABSPATH . WPINC . '/ID3/module.tag.apetag.php';
require_once ABSPATH . WPINC . '/ID3/module.tag.lyrics3.php';
require_once ABSPATH . WPINC . '/ID3/module.tag.id3v1.php';
require_once ABSPATH . WPINC . '/ID3/module.tag.id3v2.php';

function wprs_id3_sanitize($v) {
    if (is_array($v)) {
        $out = array();
        foreach ($v as $k => $val) {
            $out[$k] = wprs_id3_sanitize($val);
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

function wprs_id3_write_tmp($tag, $hex) {
    $path = sys_get_temp_dir() . '/wprs_php_getid3_' . $tag . '_' . getmypid() . '.bin';
    file_put_contents($path, hex2bin($hex));
    return $path;
}

function wprs_id3_run_case($function, $input) {
    switch ($function) {
        case 'getID3::analyze':
            $op = $input['op'];
            if ($op === 'basics') {
                $g = new getID3();
                $v = $g->version();
                $buf0 = $g->fread_buffer_size();
                $empty_opt = $g->setOption(array());
                $set_ok = $g->setOption(array(
                    'option_fread_buffer_size' => 65536,
                    'encoding' => 'UTF-8',
                    'unknown_option' => 99,
                ));
                $buf1 = $g->fread_buffer_size();
                $mod_ok = $g->include_module('tag.id3v1');
                $mod_err = '';
                try {
                    $g->include_module('nonexistent.fake');
                } catch (getid3_exception $e) {
                    $mod_err = $e->getMessage();
                }
                $tmp = $g->getid3_tempnam();
                $tmp_exists = is_string($tmp) && file_exists($tmp);
                $tmp_writable = is_string($tmp) && getID3::is_writable($tmp);
                $tmp_prefix = is_string($tmp) && strpos(basename($tmp), 'gI3') === 0;
                if (is_string($tmp) && file_exists($tmp)) {
                    @unlink($tmp);
                }
                $missing_writable = @getID3::is_writable('/nonexistent/wprs/path/file.bin');
                return array(
                    'version' => $v,
                    'buf0' => $buf0,
                    'empty_opt' => $empty_opt,
                    'set_ok' => $set_ok,
                    'buf1' => $buf1,
                    'mod_ok' => $mod_ok,
                    'mod_err' => $mod_err,
                    'tmp_exists' => $tmp_exists,
                    'tmp_writable' => $tmp_writable,
                    'tmp_prefix' => $tmp_prefix,
                    'missing_writable' => (bool) $missing_writable,
                );
            }
            if ($op === 'openfile_errors') {
                $g1 = new getID3();
                $r_http = $g1->openfile('https://example.com/a.mp3');
                $e_http = isset($g1->info['error']) ? $g1->info['error'] : null;

                $g2 = new getID3();
                $r_miss = $g2->openfile('/nonexistent/wprs_missing_12345.mp3');
                $e_miss = isset($g2->info['error']) ? $g2->info['error'] : null;

                return array(
                    'r_http' => $r_http,
                    'e_http' => $e_http,
                    'r_miss' => $r_miss,
                    'e_miss' => $e_miss,
                );
            }
            if ($op === 'analyze_unknown_and_hash') {
                $path = wprs_id3_write_tmp('core_unk', $input['hex']);
                $g = new getID3();
                $info_unk = $g->analyze($path);

                $g2 = new getID3();
                $opened = $g2->openfile($path);
                $g2->info['fileformat'] = 'raw';
                $g2->info['avdataoffset'] = 2;
                $g2->info['avdataend'] = strlen(hex2bin($input['hex'])) - 2;
                $h_md5 = $g2->getHashdata('md5');
                $h_sha1 = $g2->getHashdata('sha1');
                $h_bad = $g2->getHashdata('crc32');
                $g2->warning('dup warn');
                $g2->warning('dup warn');
                $g2->warning('second warn');
                $ref = new ReflectionMethod($g2, 'CleanUp');
                $ref->setAccessible(true);
                $ref->invoke($g2);
                @unlink($path);
                return array(
                    'unk_error' => isset($info_unk['error']) ? $info_unk['error'] : null,
                    'unk_version' => isset($info_unk['GETID3_VERSION']) ? $info_unk['GETID3_VERSION'] : null,
                    'unk_filesize' => isset($info_unk['filesize']) ? $info_unk['filesize'] : null,
                    'unk_has_avoff' => isset($info_unk['avdataoffset']),
                    'opened' => $opened,
                    'h_md5_ret' => $h_md5,
                    'h_sha1_ret' => $h_sha1,
                    'md5_data' => isset($g2->info['md5_data']) ? $g2->info['md5_data'] : null,
                    'sha1_data' => isset($g2->info['sha1_data']) ? $g2->info['sha1_data'] : null,
                    'bad_has_error' => is_array($h_bad) && isset($h_bad['error']),
                    'warnings' => isset($g2->info['warning']) ? $g2->info['warning'] : null,
                    'errors' => isset($g2->info['error']) ? $g2->info['error'] : null,
                );
            }
            if ($op === 'tags_and_calculations') {
                $g = new getID3();
                $g->info = $input['info'];
                $sample = array('latin' => "caf\xE9");
                $g->CharConvert($sample, 'ISO-8859-1');

                $g->HandleAllTags();
                $copy_ok = $g->CopyTagsToComments($g->info);
                $g->ChannelsBitratePlaytimeCalculations();
                $cv = $g->CalculateCompressionRatioVideo();
                $ca = $g->CalculateCompressionRatioAudio();
                $rg = $g->CalculateReplayGain();
                $ps = $g->ProcessAudioStreams();
                $ref = new ReflectionMethod($g, 'CleanUp');
                $ref->setAccessible(true);
                $ref->invoke($g);
                return array(
                    'char_convert' => $sample,
                    'copy_ok' => $copy_ok,
                    'cv' => $cv,
                    'ca' => $ca,
                    'rg' => $rg,
                    'ps' => $ps,
                    'info' => wprs_id3_sanitize($g->info),
                );
            }
            throw new RuntimeException('Unknown getID3 op: ' . $op);

        case 'getid3_apetag::Analyze':
            $g = new getID3();
            $ape = new getid3_apetag($g);
            $op = isset($input['op']) ? $input['op'] : 'analyze';
            if ($op === 'helpers') {
                $flags = array();
                foreach ($input['flags'] as $f) {
                    $flags[] = $ape->parseAPEtagFlags($f);
                }
                $ctypes = array();
                foreach ($input['ctypes'] as $c) {
                    $ctypes[] = $ape->APEcontentTypeFlagLookup($c);
                }
                $utf8_keys = array();
                foreach ($input['keys'] as $k) {
                    $utf8_keys[] = $ape->APEtagItemIsUTF8Lookup($k);
                }
                $hf_parsed = $ape->parseAPEheaderFooter(hex2bin($input['header_hex']));
                $hf_bad = $ape->parseAPEheaderFooter('NOTAPE00') !== false;
                return array(
                    'flags' => $flags,
                    'ctypes' => $ctypes,
                    'utf8_keys' => $utf8_keys,
                    'hf_parsed' => wprs_id3_sanitize($hf_parsed),
                    'hf_bad' => $hf_bad,
                );
            }
            $path = wprs_id3_write_tmp('ape', $input['hex']);
            $g->openfile($path);
            if (isset($input['overrideendoffset'])) {
                $ape->overrideendoffset = $input['overrideendoffset'];
            }
            $ok = $ape->Analyze();
            if (is_resource($g->fp)) {
                fclose($g->fp);
            }
            @unlink($path);
            return array(
                'ok' => $ok,
                'avdataend' => isset($g->info['avdataend']) ? $g->info['avdataend'] : null,
                'ape' => isset($g->info['ape']) ? wprs_id3_sanitize($g->info['ape']) : null,
                'replay_gain' => isset($g->info['replay_gain']) ? wprs_id3_sanitize($g->info['replay_gain']) : null,
                'warning' => isset($g->info['warning']) ? $g->info['warning'] : null,
                'error' => isset($g->info['error']) ? $g->info['error'] : null,
            );

        case 'getid3_lyrics3::Analyze':
            $g = new getID3();
            $l3 = new getid3_lyrics3($g);
            $op = isset($input['op']) ? $input['op'] : 'analyze';
            if ($op === 'helpers') {
                $ts = array();
                foreach ($input['timestamps'] as $t) {
                    $ts[] = $l3->Lyrics3Timestamp2Seconds($t);
                }
                $bools = array();
                foreach ($input['bools'] as $b) {
                    $bools[] = $l3->IntString2Bool($b);
                }
                $data = array('raw' => array('LYR' => $input['lyr']));
                $parsed_ok = $l3->Lyrics3LyricsTimestampParse($data);
                return array(
                    'timestamps' => $ts,
                    'bools' => $bools,
                    'parsed_ok' => $parsed_ok,
                    'comments' => isset($data['comments']) ? wprs_id3_sanitize($data['comments']) : null,
                );
            }
            $path = wprs_id3_write_tmp('lyrics3', $input['hex']);
            $g->openfile($path);
            if (!empty($input['run_ape_first'])) {
                $ape = new getid3_apetag($g);
                $ape->Analyze();
            }
            $ok = $l3->Analyze();
            if (is_resource($g->fp)) {
                fclose($g->fp);
            }
            @unlink($path);
            return array(
                'ok' => $ok,
                'avdataend' => isset($g->info['avdataend']) ? $g->info['avdataend'] : null,
                'lyrics3' => isset($g->info['lyrics3']) ? wprs_id3_sanitize($g->info['lyrics3']) : null,
                'warning' => isset($g->info['warning']) ? $g->info['warning'] : null,
                'error' => isset($g->info['error']) ? $g->info['error'] : null,
            );

        case 'getid3_id3v1::Analyze':
            $path = wprs_id3_write_tmp('id3v1', $input['hex']);
            $g = new getID3();
            $g->openfile($path);
            $v1 = new getid3_id3v1($g);
            $ok = $v1->Analyze();
            if (is_resource($g->fp)) {
                fclose($g->fp);
            }
            @unlink($path);
            return array(
                'ok' => $ok,
                'avdataend' => isset($g->info['avdataend']) ? $g->info['avdataend'] : null,
                'id3v1' => isset($g->info['id3v1']) ? wprs_id3_sanitize($g->info['id3v1']) : null,
                'warning' => isset($g->info['warning']) ? $g->info['warning'] : null,
                'error' => isset($g->info['error']) ? $g->info['error'] : null,
            );

        case 'getid3_id3v2::Analyze':
            $g = new getID3();
            $v2 = new getid3_id3v2($g);
            $op = isset($input['op']) ? $input['op'] : 'analyze';
            if ($op === 'helpers') {
                $g->info = array('id3v2' => array('majorversion' => $input['majorversion']));
                $genres = array();
                foreach ($input['genres'] as $gs) {
                    if (is_array($gs) && isset($gs['__hex'])) {
                        $gs = hex2bin($gs['__hex']);
                    }
                    $genres[] = $v2->ParseID3v2GenreString($gs);
                }
                return array(
                    'genres' => $genres,
                    'deunsynch_out' => bin2hex($v2->DeUnsynchronise(hex2bin($input['deunsynch_hex']))),
                );
            }
            $path = wprs_id3_write_tmp('id3v2', $input['hex']);
            $g->openfile($path);
            $ok = $v2->Analyze();
            if (is_resource($g->fp)) {
                fclose($g->fp);
            }
            @unlink($path);
            return array(
                'ok' => $ok,
                'avdataoffset' => isset($g->info['avdataoffset']) ? $g->info['avdataoffset'] : null,
                'id3v2' => isset($g->info['id3v2']) ? wprs_id3_sanitize($g->info['id3v2']) : null,
                'replay_gain' => isset($g->info['replay_gain']) ? wprs_id3_sanitize($g->info['replay_gain']) : null,
                'warning' => isset($g->info['warning']) ? $g->info['warning'] : null,
                'error' => isset($g->info['error']) ? $g->info['error'] : null,
            );

        default:
            throw new RuntimeException('Unknown function: ' . $function);
    }
}

$sources = array(
    'getID3::analyze' => 'wp-includes/ID3/getid3.php',
    'getid3_apetag::Analyze' => 'wp-includes/ID3/module.tag.apetag.php',
    'getid3_lyrics3::Analyze' => 'wp-includes/ID3/module.tag.lyrics3.php',
    'getid3_id3v1::Analyze' => 'wp-includes/ID3/module.tag.id3v1.php',
    'getid3_id3v2::Analyze' => 'wp-includes/ID3/module.tag.id3v2.php',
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
        'expected' => wprs_id3_run_case($function, $case['input']),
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
