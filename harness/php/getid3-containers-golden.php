<?php
/**
 * Golden generator for wp-includes/ID3/module.audio-video.{quicktime,matroska}.php.
 *
 * Usage: wp eval-file harness/php/getid3-containers-golden.php <inputs.json> <output.json>
 */

require_once ABSPATH . WPINC . '/ID3/getid3.php';
require_once ABSPATH . WPINC . '/ID3/getid3.lib.php';
require_once ABSPATH . WPINC . '/ID3/module.audio-video.quicktime.php';
require_once ABSPATH . WPINC . '/ID3/module.audio-video.matroska.php';

function wprs_cnt_sanitize($v) {
    if (is_array($v)) {
        $out = array();
        foreach ($v as $k => $val) {
            $out[$k] = wprs_cnt_sanitize($val);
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

function wprs_cnt_write_tmp($tag, $hex) {
    $path = sys_get_temp_dir() . '/wprs_php_getid3_cnt_' . $tag . '_' . getmypid() . '.bin';
    file_put_contents($path, hex2bin($hex));
    return $path;
}

function wprs_cnt_pick($info, $key) {
    return isset($info[$key]) ? wprs_cnt_sanitize($info[$key]) : null;
}

function wprs_cnt_run($function, $input) {
    switch ($function) {
        case 'getid3_quicktime::Analyze':
            $op = isset($input['op']) ? $input['op'] : 'analyze';
            $g  = new getID3();
            $qt = new getid3_quicktime($g);
            if ($op === 'helpers') {
                $off       = 0;
                $descr_len = $qt->quicktime_read_mp4_descr_length(hex2bin($input['descr_hex']), $off);
                $loci_cnt  = 0;
                $loci_out  = $qt->LociString(hex2bin($input['loci_hex']), $loci_cnt);
                $nn        = $qt->NoNullString(hex2bin($input['nonull_hex']));
                $p2s       = $qt->Pascal2String(hex2bin($input['pascal_hex']));
                $mp1       = $qt->MaybePascal2String(hex2bin($input['maybe_pascal_hex']));
                $mp2       = $qt->MaybePascal2String(hex2bin($input['maybe_null_hex']));
                $mp3       = $qt->MaybePascal2String(hex2bin($input['maybe_plain_hex']));

                $qt->CopyToAppropriateCommentsSection("\xA9nam", 'Test Song', '');
                $qt->CopyToAppropriateCommentsSection("\xA9gen", 'Rock;Indie;Rock', '');

                $fake_info = array(
                    'quicktime' => array(
                        'moov' => array(
                            'subatoms' => array(
                                array('time_scale' => 1000),
                                array(
                                    'name' => 'stbl',
                                    'subatoms' => array(
                                        array('data_format' => 'text'),
                                        array(
                                            'time_to_sample_table' => array(
                                                array('sample_count' => 1, 'sample_duration' => 1000),
                                            ),
                                        ),
                                    ),
                                ),
                            ),
                        ),
                    ),
                );
                $tts = $qt->quicktime_time_to_sample_table($fake_info);
                $bts = $qt->quicktime_bookmark_time_scale($fake_info);
                return array(
                    'descr_len'    => $descr_len,
                    'descr_off'    => $off,
                    'loci_out'     => $loci_out,
                    'loci_cnt'     => $loci_cnt,
                    'nonull'       => $nn,
                    'pascal'       => $p2s,
                    'maybe_pascal' => $mp1,
                    'maybe_null'   => $mp2,
                    'maybe_plain'  => $mp3,
                    'comments'     => wprs_cnt_pick($g->info, 'quicktime'),
                    'tts'          => wprs_cnt_sanitize($tts),
                    'bts'          => $bts,
                );
            }
            $path = wprs_cnt_write_tmp('qt', $input['hex']);
            $g->openfile($path);
            if (!empty($input['return_atom_data'])) {
                $qt->ReturnAtomData = true;
            }
            $ok = $qt->Analyze();
            if (is_resource($g->fp)) fclose($g->fp);
            @unlink($path);
            return array(
                'ok'               => $ok,
                'fileformat'       => wprs_cnt_pick($g->info, 'fileformat'),
                'mime_type'        => wprs_cnt_pick($g->info, 'mime_type'),
                'playtime_seconds' => wprs_cnt_pick($g->info, 'playtime_seconds'),
                'bitrate'          => wprs_cnt_pick($g->info, 'bitrate'),
                'audio'            => wprs_cnt_pick($g->info, 'audio'),
                'video'            => wprs_cnt_pick($g->info, 'video'),
                'comments'         => wprs_cnt_pick($g->info, 'comments'),
                'quicktime'        => wprs_cnt_pick($g->info, 'quicktime'),
                'warning'          => wprs_cnt_pick($g->info, 'warning'),
                'error'            => wprs_cnt_pick($g->info, 'error'),
            );

        case 'getid3_matroska::Analyze':
            $op = isset($input['op']) ? $input['op'] : 'analyze';
            if ($op === 'helpers') {
                $rc  = new ReflectionClass('getid3_matroska');
                $m1  = $rc->getMethod('EBML2Int');
                $m1->setAccessible(true);
                $m2  = $rc->getMethod('EBMLdate2unix');
                $m2->setAccessible(true);
                $m3  = $rc->getMethod('EBMLidName');
                $m3->setAccessible(true);
                return array(
                    'e1'       => $m1->invoke(null, hex2bin($input['ebml_hex1'])),
                    'e2'       => $m1->invoke(null, hex2bin($input['ebml_hex2'])),
                    'unix'     => $m2->invoke(null, $input['date_ns']),
                    'name1'    => $m3->invoke(null, 0x0A45DFA3),
                    'name2'    => $m3->invoke(null, 0x0549A966),
                    'name_unk' => $m3->invoke(null, 0x123456),
                );
            }
            $path = wprs_cnt_write_tmp('mkv', $input['hex']);
            $g    = new getID3();
            $g->openfile($path);
            $mkv  = new getid3_matroska($g);
            if (array_key_exists('hide_clusters', $input)) {
                $mkv->hide_clusters = (bool) $input['hide_clusters'];
            }
            if (array_key_exists('parse_whole_file', $input)) {
                $mkv->parse_whole_file = (bool) $input['parse_whole_file'];
            }
            $ok = $mkv->Analyze();
            if (is_resource($g->fp)) fclose($g->fp);
            @unlink($path);
            return array(
                'ok'               => $ok,
                'fileformat'       => wprs_cnt_pick($g->info, 'fileformat'),
                'mime_type'        => wprs_cnt_pick($g->info, 'mime_type'),
                'playtime_seconds' => wprs_cnt_pick($g->info, 'playtime_seconds'),
                'audio'            => wprs_cnt_pick($g->info, 'audio'),
                'video'            => wprs_cnt_pick($g->info, 'video'),
                'matroska'         => wprs_cnt_pick($g->info, 'matroska'),
                'warning'          => wprs_cnt_pick($g->info, 'warning'),
                'error'            => wprs_cnt_pick($g->info, 'error'),
            );

        default:
            throw new RuntimeException('Unknown function: ' . $function);
    }
}

$sources = array(
    'getid3_quicktime::Analyze' => 'wp-includes/ID3/module.audio-video.quicktime.php',
    'getid3_matroska::Analyze'  => 'wp-includes/ID3/module.audio-video.matroska.php',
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
        'expected' => wprs_cnt_run($function, $case['input']),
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
