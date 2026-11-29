<?php
require_once __DIR__ . '/golden-output.php';
require_once ABSPATH . 'wp-includes/pomo/entry.php';
require_once ABSPATH . 'wp-includes/pomo/plural-forms.php';
require_once ABSPATH . 'wp-includes/pomo/streams.php';
require_once ABSPATH . 'wp-includes/pomo/translations.php';
require_once ABSPATH . 'wp-includes/pomo/po.php';
require_once ABSPATH . 'wp-includes/pomo/mo.php';

function wprs_pomo_entry_out(Translation_Entry $e): array {
    return [
        'is_plural' => (bool) $e->is_plural,
        'context' => $e->context,
        'singular' => $e->singular,
        'plural' => $e->plural,
        'translations' => array_values($e->translations),
        'translator_comments' => (string) $e->translator_comments,
        'extracted_comments' => (string) $e->extracted_comments,
        'references' => array_values($e->references),
        'flags' => array_values($e->flags),
        'key' => $e->key(),
    ];
}

function wprs_pomo_entries_out(array $entries): object {
    $out = [];
    foreach ($entries as $k => $e) {
        $out[$k] = wprs_pomo_entry_out($e);
    }
    return (object) $out;
}

function wprs_pomo_headers_out(array $headers): object {
    return (object) $headers;
}

function wprs_pomo_run_entry(array $in): array {
    $out = [];
    add_filter('deprecated_constructor_trigger_error', '__return_false');
    try {
        foreach ($in['steps'] as $step) {
            $op = $step[0];
            if ($op === 'construct') {
                $e = new Translation_Entry($step[1]);
                $out[] = wprs_pomo_entry_out($e);
            } elseif ($op === 'construct_php4') {
                $e = new Translation_Entry();
                $e->Translation_Entry($step[1]);
                $out[] = wprs_pomo_entry_out($e);
            } elseif ($op === 'merge') {
                $a = new Translation_Entry($step[1]);
                $b = new Translation_Entry($step[2]);
                $a->merge_with($b);
                $out[] = wprs_pomo_entry_out($a);
            }
        }
    } finally {
        remove_filter('deprecated_constructor_trigger_error', '__return_false');
    }
    return $out;
}

function wprs_pomo_run_plural_forms(array $in): array {
    $out = [];
    foreach ($in['steps'] as $step) {
        try {
            $pf = new Plural_Forms($step['expr']);
            $get_vals = [];
            $exec_vals = [];
            foreach ($step['nums'] as $n) {
                $get_vals[] = $pf->get($n);
                $exec_vals[] = $pf->execute($n);
            }
            $cached = !empty($step['nums']) ? $pf->get($step['nums'][0]) : null;
            $out[] = [
                'get' => $get_vals,
                'execute' => $exec_vals,
                'cached' => $cached,
            ];
        } catch (Exception $e) {
            $out[] = ['error' => $e->getMessage()];
        }
    }
    return $out;
}

function wprs_pomo_run_streams(array $in): array {
    $out = [];
    $tmp = sys_get_temp_dir() . '/wprs_pomo_stream_php_' . getmypid() . '.bin';
    add_filter('deprecated_constructor_trigger_error', '__return_false');
    try {
        foreach ($in['steps'] as $step) {
            $op = $step[0];
            if ($op === 'base_reader') {
                $r = new POMO_Reader();
                $r->POMO_Reader();
                $is_res = $r->is_resource();
                $pos0 = $r->pos();
                $sub = $r->substr('abcdef', 1, 3);
                $slen = $r->strlen('abcdef');
                $splits = $r->str_split('abcdefg', 2);
                $r->setEndian('big');
                $endian = $r->endian;
                $closed = $r->close();
                $out[] = [
                    'is_resource' => $is_res,
                    'pos' => $pos0,
                    'substr' => $sub,
                    'strlen' => $slen,
                    'str_split' => $splits,
                    'endian' => $endian,
                    'closed' => $closed,
                ];
            } elseif ($op === 'string_reader') {
                $raw = hex2bin($step[1]);
                $sr = new POMO_StringReader();
                $sr->POMO_StringReader($raw);
                $len = $sr->length();
                $i1 = $sr->readint32();
                $sr->setEndian('big');
                $i2 = $sr->readint32();
                $sr->setEndian('little');
                $arr = $sr->readint32array(2);
                $pos_after = $sr->pos();
                $seeked = $sr->seekto(4);
                $chunk = bin2hex($sr->read(4));
                $rest = bin2hex($sr->read_all());
                $seek_past = $sr->seekto(9999);
                $short_i32 = $sr->readint32();
                $short_arr = $sr->readint32array(2);
                $out[] = [
                    'length' => $len,
                    'i1' => $i1,
                    'i2' => $i2,
                    'arr' => is_array($arr) ? array_values($arr) : $arr,
                    'pos_after' => $pos_after,
                    'seeked' => $seeked,
                    'chunk' => $chunk,
                    'rest' => $rest,
                    'seek_past' => $seek_past,
                    'short_i32' => $short_i32,
                    'short_arr' => $short_arr,
                ];
            } elseif ($op === 'file_readers') {
                file_put_contents($tmp, hex2bin($step[1]));
                $fr = new POMO_FileReader($tmp);
                $fr->close();
                $fr->POMO_FileReader($tmp);
                $fr_res = $fr->is_resource();
                $fr_eof0 = $fr->feof();
                $fr_i1 = $fr->readint32();
                $fr_seek = $fr->seekto(2);
                $fr_pos = $fr->pos();
                $fr_r2 = bin2hex($fr->read(2));
                $fr_all = bin2hex($fr->read_all());
                $fr_eof1 = $fr->feof();
                $fr_close = $fr->close();

                $cfr = new POMO_CachedFileReader($tmp);
                $cfr->POMO_CachedFileReader($tmp);
                $cfr_len = $cfr->length();
                $cfr_i1 = $cfr->readint32();
                $cfr_all = bin2hex($cfr->read_all());

                $cifr = new POMO_CachedIntFileReader($tmp);
                $cifr->POMO_CachedIntFileReader($tmp);
                $cifr_len = $cifr->length();
                $cifr_arr = $cifr->readint32array(2);

                @unlink($tmp);
                $out[] = [
                    'fr_res' => $fr_res,
                    'fr_eof0' => $fr_eof0,
                    'fr_i1' => $fr_i1,
                    'fr_seek' => $fr_seek,
                    'fr_pos' => $fr_pos,
                    'fr_r2' => $fr_r2,
                    'fr_all' => $fr_all,
                    'fr_eof1' => $fr_eof1,
                    'fr_close' => $fr_close,
                    'cfr_len' => $cfr_len,
                    'cfr_i1' => $cfr_i1,
                    'cfr_all' => $cfr_all,
                    'cifr_len' => $cifr_len,
                    'cifr_arr' => is_array($cifr_arr) ? array_values($cifr_arr) : $cifr_arr,
                ];
            }
        }
    } finally {
        remove_filter('deprecated_constructor_trigger_error', '__return_false');
        @unlink($tmp);
    }
    return $out;
}

function wprs_pomo_run_translations(array $in): array {
    $out = [];
    foreach ($in['steps'] as $step) {
        $op = $step[0];
        if ($op === 'base_translations') {
            $t = new Translations();
            $added_empty = $t->add_entry(new Translation_Entry());
            $added1 = $t->add_entry($step[1]);
            $merged1 = $t->add_entry_or_merge($step[2]);
            $added_pl = $t->add_entry($step[3]);
            $t->set_header('Language', 'fr_FR');
            $t->set_headers([
                'Project-Id-Version' => 'WP',
                'MIME-Version' => '1.0',
            ]);
            $hdr_lang = $t->get_header('Language');
            $hdr_miss = $t->get_header('Missing');
            $tr_hit = $t->translate('Hello');
            $tr_ctx_miss = $t->translate('Hello', 'verb');
            $tr_miss = $t->translate('Unknown');
            $p1 = new Translation_Entry(['singular' => 'Hello']);
            $te_hit_obj = $t->translate_entry($p1);
            $te_hit = $te_hit_obj ? wprs_pomo_entry_out($te_hit_obj) : false;
            $p2 = new Translation_Entry(['singular' => 'Nope']);
            $te_miss = $t->translate_entry($p2);
            $pl0 = $t->translate_plural('%d item', '%d items', 0);
            $pl1 = $t->translate_plural('%d item', '%d items', 1);
            $pl5 = $t->translate_plural('%d item', '%d items', 5);
            $pl_miss1 = $t->translate_plural('cat', 'cats', 1);
            $pl_miss2 = $t->translate_plural('cat', 'cats', 2);

            $other = new Translations();
            $other->add_entry($step[4]);
            $t_merge = new Translations();
            $t_merge->add_entry($step[1]);
            $t_merge->add_entry_or_merge($step[2]);
            $t_merge->add_entry($step[3]);
            $t_merge->merge_with($other);

            $t_merge_orig = new Translations();
            $t_merge_orig->add_entry($step[1]);
            $t_merge_orig->add_entry_or_merge($step[2]);
            $t_merge_orig->add_entry($step[3]);
            $t_merge_orig->merge_originals_with($other);

            $out[] = [
                'added_empty' => $added_empty,
                'added1' => $added1,
                'merged1' => $merged1,
                'added_pl' => $added_pl,
                'hdr_lang' => $hdr_lang,
                'hdr_miss' => $hdr_miss,
                'tr_hit' => $tr_hit,
                'tr_ctx_miss' => $tr_ctx_miss,
                'tr_miss' => $tr_miss,
                'te_hit' => $te_hit,
                'te_miss' => $te_miss,
                'select_0' => $t->select_plural_form(0),
                'select_1' => $t->select_plural_form(1),
                'select_2' => $t->select_plural_form(2),
                'pl_count' => $t->get_plural_forms_count(),
                'pl0' => $pl0,
                'pl1' => $pl1,
                'pl5' => $pl5,
                'pl_miss1' => $pl_miss1,
                'pl_miss2' => $pl_miss2,
                'merged_entries' => wprs_pomo_entries_out($t_merge->entries),
                'merged_orig_entries' => wprs_pomo_entries_out($t_merge_orig->entries),
            ];
        } elseif ($op === 'gettext_translations') {
            $gt = new Gettext_Translations();
            $made = $gt->make_headers($step[1]);
            $gt->set_headers($made);
            $parsed_ru = $gt->nplurals_and_expression_from_header(
                'nplurals=3; plural=(n%10==1 && n%100!=11 ? 0 : n%10>=2 && n%10<=4 && (n%100<10 || n%100>=20) ? 1 : 2);'
            );
            $parsed_bad = $gt->nplurals_and_expression_from_header('invalid');
            $fn_bad = $gt->make_plural_form_function(2, 'n @@ 1');
            $bad_eval = [
                call_user_func($fn_bad, 0),
                call_user_func($fn_bad, 1),
                call_user_func($fn_bad, 2),
            ];
            $paren = $gt->parenthesize_plural_exression('n==1 ? 0 : n==2 ? 1 : 2');
            $selects = [];
            foreach ([0, 1, 2, 5, 11, 21, 22, 25] as $n) {
                $selects[] = $gt->gettext_select_plural_form($n);
            }
            $out[] = [
                'made_headers' => wprs_pomo_headers_out($made),
                'parsed_ru' => $parsed_ru,
                'parsed_bad' => $parsed_bad,
                'bad_eval' => $bad_eval,
                'paren' => $paren,
                'selects' => $selects,
                'nplurals' => $gt->_nplurals,
            ];
        } elseif ($op === 'noop_translations') {
            $nt = new NOOP_Translations();
            $added = $nt->add_entry(new Translation_Entry(['singular' => 'Hi', 'translations' => ['Salut']]));
            $nt->set_header('Language', 'de_DE');
            $nt->set_headers(['A' => 'B']);
            $hdr = (bool) $nt->get_header('Language');
            $p = new Translation_Entry(['singular' => 'Hi']);
            $te = (bool) $nt->translate_entry($p);
            $tr = $nt->translate('Hi', 'ctx');
            $tp1 = $nt->translate_plural('one', 'many', 1);
            $tp2 = $nt->translate_plural('one', 'many', 2);
            $sp1 = $nt->select_plural_form(1);
            $sp2 = $nt->select_plural_form(2);
            $cnt = $nt->get_plural_forms_count();
            $other = new Translations();
            $nt->merge_with($other);
            $out[] = [
                'added' => $added,
                'hdr' => $hdr,
                'te' => $te,
                'tr' => $tr,
                'tp1' => $tp1,
                'tp2' => $tp2,
                'sp1' => $sp1,
                'sp2' => $sp2,
                'cnt' => $cnt,
            ];
        }
    }
    return $out;
}

function wprs_pomo_run_po(array $in): array {
    $out = [];
    $tmp = sys_get_temp_dir() . '/wprs_pomo_po_php_' . getmypid() . '.po';
    $rm_is_final = new ReflectionMethod('PO', 'is_final');
    $rm_is_final->setAccessible(true);
    try {
        foreach ($in['steps'] as $step) {
            $op = $step[0];
            if ($op === 'static_helpers') {
                $poify_cases = array_map(['PO', 'poify'], $step[1]);
                $unpoify_cases = array_map(['PO', 'unpoify'], $step[2]);
                $trim_cases = array_map(['PO', 'trim_quotes'], $step[3]);
                $prepend = PO::prepend_each_line("line1\nline2\n", '# ');
                $prepend_no_nl = PO::prepend_each_line("line1\nline2", '#. ');
                $comment_blk = PO::comment_block(
                    'This is a fairly long comment that should wrap cleanly across multiple lines when exceeding the PO maximum line length.',
                    '.'
                );
                $match_nl = [
                    PO::match_begin_and_end_newlines('hola', "\nhello\n"),
                    PO::match_begin_and_end_newlines("\nhola\n", 'hello'),
                    PO::match_begin_and_end_newlines('', "\nhello\n"),
                    PO::match_begin_and_end_newlines("\n\nhola\n\n", 'hello'),
                ];
                $out[] = [
                    'poify' => $poify_cases,
                    'unpoify' => $unpoify_cases,
                    'trim_quotes' => $trim_cases,
                    'prepend' => $prepend,
                    'prepend_no_nl' => $prepend_no_nl,
                    'comment_block' => $comment_blk,
                    'match_nl' => $match_nl,
                    'is_final' => [
                        $rm_is_final->invoke(null, 'msgstr'),
                        $rm_is_final->invoke(null, 'msgstr_plural'),
                        $rm_is_final->invoke(null, 'msgid'),
                    ],
                ];
            } elseif ($op === 'export_and_import') {
                $po = new PO();
                $po->set_comment_before_headers("Copyright 2026\nSecond line");
                $po->set_header('Project-Id-Version', 'Demo 1.0');
                $po->set_header('MIME-Version', '1.0');
                $po->set_header('Plural-Forms', 'nplurals=2; plural=n != 1;');
                foreach ($step[1] as $ej) {
                    $po->add_entry($ej);
                }
                $exported_hdrs = $po->export_headers();
                $exported_entries = $po->export_entries();
                $exported_full = $po->export(true);
                $exported_no_hdr = $po->export(false);
                $empty_export = PO::export_entry(new Translation_Entry());

                $wrote = $po->export_to_file($tmp, true);
                $po2 = new PO();
                $imported = $po2->import_from_file($tmp);
                @unlink($tmp);

                $cr_data = "# translator note\r#. extracted\r#: a.php:1 b.php:2\r#, php-format, fuzzy\rmsgctxt \"ctx\"\rmsgid \"hello\"\rmsgstr \"bonjour\"\r";
                $fh = fopen('php://memory', 'r+');
                fwrite($fh, $cr_data);
                rewind($fh);
                $re_res = $po2->read_entry($fh, 0);
                $po2->read_line($fh, 'clear');
                fclose($fh);
                $cr_entry = is_array($re_res)
                    ? ['entry' => wprs_pomo_entry_out($re_res['entry']), 'lineno' => $re_res['lineno']]
                    : false;

                file_put_contents($tmp, "not valid po syntax\n");
                $po_bad = new PO();
                $bad_imported = $po_bad->import_from_file($tmp);
                @unlink($tmp);

                $out[] = [
                    'exported_hdrs' => $exported_hdrs,
                    'exported_entries' => $exported_entries,
                    'exported_full' => $exported_full,
                    'exported_no_hdr' => $exported_no_hdr,
                    'empty_export' => $empty_export,
                    'wrote' => $wrote,
                    'imported' => $imported,
                    'imported_headers' => wprs_pomo_headers_out($po2->headers),
                    'imported_entries' => wprs_pomo_entries_out($po2->entries),
                    'cr_entry' => $cr_entry,
                    'bad_imported' => $bad_imported,
                ];
            }
        }
    } finally {
        @unlink($tmp);
    }
    return $out;
}

function wprs_pomo_run_mo(array $in): array {
    $out = [];
    $tmp = sys_get_temp_dir() . '/wprs_pomo_mo_php_' . getmypid() . '.mo';
    try {
        foreach ($in['steps'] as $step) {
            $op = $step[0];
            if ($op === 'roundtrip') {
                $mo = new MO();
                $mo->set_header('Project-Id-Version', 'Demo 1.0');
                $mo->set_header(
                    'Plural-Forms',
                    'nplurals=3; plural=(n%10==1 && n%100!=11 ? 0 : n%10>=2 && n%10<=4 && (n%100<10 || n%100>=20) ? 1 : 2);'
                );
                foreach ($step[1] as $ej) {
                    $mo->add_entry($ej);
                }
                $good_flags = [];
                $exp_origs = [];
                $exp_trans = [];
                foreach ($mo->entries as $e) {
                    $good = $mo->is_entry_good_for_export($e);
                    $good_flags[] = $good;
                    $exp_origs[] = $mo->export_original($e);
                    if ($good) {
                        $exp_trans[] = $mo->export_translations($e);
                    }
                }
                $exp_hdrs = $mo->export_headers();
                $raw = $mo->export();
                $wrote = $mo->export_to_file($tmp);
                $mo2 = new MO();
                $imported = $mo2->import_from_file($tmp);
                $filename_match = ($mo2->get_filename() === $tmp);
                @unlink($tmp);

                $selects = [];
                foreach ([0, 1, 2, 5, 21] as $n) {
                    $selects[] = $mo2->select_plural_form($n);
                }
                $pl_cnt = $mo2->get_plural_forms_count();
                $tr_sing = $mo2->translate('Hello');
                $tr_ctx = $mo2->translate('Post', 'noun');
                $tr_pl1 = $mo2->translate_plural('%d file', '%d files', 1);
                $tr_pl2 = $mo2->translate_plural('%d file', '%d files', 2);
                $tr_pl5 = $mo2->translate_plural('%d file', '%d files', 5);
                $byteorders = [
                    $mo2->get_byteorder(0x950412de),
                    $mo2->get_byteorder(0xde120495),
                    $mo2->get_byteorder(0x12345678),
                ];
                $made = $mo2->make_entry("ctx\x04one\0many", "un\0plusieurs");

                $sr = new POMO_StringReader(hex2bin($step[2]));
                $mo_be = new MO();
                $be_ok = $mo_be->import_from_reader($sr);

                $mo_miss = new MO();
                $miss_ok = @$mo_miss->import_from_file('/nonexistent/wprs_pomo_missing.mo');

                $out[] = [
                    'good_flags' => $good_flags,
                    'exp_hdrs' => $exp_hdrs,
                    'exp_origs' => $exp_origs,
                    'exp_trans' => $exp_trans,
                    'raw_hex' => bin2hex($raw),
                    'wrote' => $wrote,
                    'imported' => $imported,
                    'filename_match' => $filename_match,
                    'imported_headers' => wprs_pomo_headers_out($mo2->headers),
                    'imported_entries' => wprs_pomo_entries_out($mo2->entries),
                    'selects' => $selects,
                    'pl_cnt' => $pl_cnt,
                    'tr_sing' => $tr_sing,
                    'tr_ctx' => $tr_ctx,
                    'tr_pl1' => $tr_pl1,
                    'tr_pl2' => $tr_pl2,
                    'tr_pl5' => $tr_pl5,
                    'byteorders' => $byteorders,
                    'made_entry' => wprs_pomo_entry_out($made),
                    'be_ok' => $be_ok,
                    'be_entries' => wprs_pomo_entries_out($mo_be->entries),
                    'miss_ok' => $miss_ok,
                ];
            }
        }
    } finally {
        @unlink($tmp);
    }
    return $out;
}

$input_path = $args[0];
$output_path = $args[1];
$spec = json_decode(file_get_contents($input_path), true);
$function = $spec['function'];
$entries = $spec['cases'];

$runners = [
    'Translation_Entry::key' => ['wp-includes/pomo/entry.php', 'wprs_pomo_run_entry'],
    'Plural_Forms::execute' => ['wp-includes/pomo/plural-forms.php', 'wprs_pomo_run_plural_forms'],
    'POMO_Reader::readint32' => ['wp-includes/pomo/streams.php', 'wprs_pomo_run_streams'],
    'Translations::translate' => ['wp-includes/pomo/translations.php', 'wprs_pomo_run_translations'],
    'PO::export' => ['wp-includes/pomo/po.php', 'wprs_pomo_run_po'],
    'MO::export' => ['wp-includes/pomo/mo.php', 'wprs_pomo_run_mo'],
];

[$source, $runner] = $runners[$function];
$cases = [];
foreach ($entries as $entry) {
    $cases[] = [
        'id' => $entry['id'],
        'input' => $entry['input'],
        'expected' => $runner($entry['input']),
    ];
}

wprs_write_golden($output_path, [
    'reference_version' => get_bloginfo('version'),
    'reference' => $source . '::' . $function,
    'function' => $function,
    'cases' => $cases,
]);
echo 'wrote ' . count($cases) . " cases for $function\n";
