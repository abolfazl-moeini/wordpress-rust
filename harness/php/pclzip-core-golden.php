<?php
// Offline differential oracle for PclZip core utilities, option/descriptor parsing, headers, and archive creation/listing.
require_once __DIR__ . '/golden-output.php';
require_once ABSPATH . 'wp-admin/includes/class-pclzip.php';

function wprs_pclzip_tmpdir() {
    $dir = sys_get_temp_dir() . '/wprs_pz_' . uniqid('', true);
    mkdir($dir, 0777, true);
    return $dir;
}

function wprs_pclzip_rmrf($dir) {
    if (!is_dir($dir)) {
        return;
    }
    foreach (scandir($dir) as $item) {
        if ($item === '.' || $item === '..') {
            continue;
        }
        $p = $dir . '/' . $item;
        if (is_dir($p)) {
            wprs_pclzip_rmrf($p);
        } else {
            @unlink($p);
        }
    }
    @rmdir($dir);
}

function wprs_pclzip_norm($val, $dir) {
    if (is_string($val)) {
        return str_replace($dir, '<TMP>', $val);
    }
    if (is_array($val)) {
        $out = [];
        foreach ($val as $k => $v) {
            $out[$k] = wprs_pclzip_norm($v, $dir);
        }
        return $out;
    }
    return $val;
}

function wprs_make_test_zip($zip_path, $files, $comment = '') {
    $pz = new PclZip($zip_path);
    $entries = [];
    foreach ($files as $f) {
        $entries[] = [
            PCLZIP_ATT_FILE_NAME => $f['name'],
            PCLZIP_ATT_FILE_CONTENT => $f['content'],
            PCLZIP_ATT_FILE_MTIME => $f['mtime'],
        ];
    }
    if ($comment !== '') {
        $pz->create($entries, PCLZIP_OPT_NO_COMPRESSION, PCLZIP_OPT_COMMENT, $comment);
    } else {
        $pz->create($entries, PCLZIP_OPT_NO_COMPRESSION);
    }
}

function wprs_run_pclzip_core($function, $prog) {
    $dir = wprs_pclzip_tmpdir();
    try {
        switch ($function) {
            case 'PclZipUtilCopyBlock': {
                $src = fopen('php://memory', 'r+b');
                fwrite($src, $prog['data']);
                rewind($src);
                $dst = fopen('php://memory', 'r+b');
                $ret = PclZipUtilCopyBlock($src, $dst, $prog['size'], 0);
                rewind($dst);
                $copied = stream_get_contents($dst);
                fclose($src);
                fclose($dst);
                return ['ret' => $ret, 'copied' => $copied];
            }

            case 'PclZipUtilRename': {
                $src = $dir . '/src.txt';
                $dst = $dir . '/dst.txt';
                if ($prog['exists']) {
                    file_put_contents($src, $prog['content']);
                }
                $ret = PclZipUtilRename($src, $dst);
                return [
                    'ret' => $ret,
                    'src_exists' => file_exists($src),
                    'dst_exists' => file_exists($dst),
                    'dst_content' => file_exists($dst) ? file_get_contents($dst) : null,
                ];
            }

            case 'PclZip::privDisableMagicQuotes': {
                $pz = new PclZip($dir . '/a.zip');
                return ['ret' => $pz->privDisableMagicQuotes()];
            }

            case 'PclZip::privSwapBackMagicQuotes': {
                $pz = new PclZip($dir . '/a.zip');
                return ['ret' => $pz->privSwapBackMagicQuotes()];
            }

            case 'PclZip::privOpenFd': {
                $path = $dir . '/test.zip';
                if ($prog['exists']) {
                    file_put_contents($path, 'abc');
                }
                $pz = new PclZip($path);
                if ($prog['already_open']) {
                    $pz->privOpenFd('rb');
                }
                $ret = $pz->privOpenFd($prog['mode']);
                $err = wprs_pclzip_norm($pz->error_string, $dir);
                $code = $pz->errorCode();
                $pz->privCloseFd();
                return ['ret' => $ret, 'code' => $code, 'err' => $err];
            }

            case 'PclZip::privCloseFd': {
                $path = $dir . '/close.zip';
                $pz = new PclZip($path);
                if ($prog['open_first']) {
                    $pz->privOpenFd('wb');
                }
                $ret = $pz->privCloseFd();
                return ['ret' => $ret, 'fd' => $pz->zip_fd];
            }

            case 'PclZip::privDirCheck': {
                $pz = new PclZip($dir . '/d.zip');
                $target = $prog['rel'] === '' ? '' : $dir . '/' . $prog['rel'];
                $ret = $pz->privDirCheck($target, $prog['is_dir']);
                return [
                    'ret' => $ret,
                    'exists' => $target === '' ? true : is_dir(rtrim($target, '/')),
                ];
            }

            case 'PclZip::privParseOptions': {
                $pz = new PclZip($dir . '/o.zip');
                $args = $prog['args'];
                $res = [];
                $req = [];
                foreach ($prog['req'] as $k => $v) {
                    $req[(int) $k] = $v;
                }
                $ret = $pz->privParseOptions($args, count($args), $res, $req);
                $res_str = [];
                foreach ($res as $k => $v) {
                    $res_str[(string) $k] = $v;
                }
                return ['ret' => $ret, 'result' => $res_str, 'code' => $pz->errorCode(), 'err' => $pz->error_string];
            }

            case 'PclZip::privFileDescrParseAtt': {
                $pz = new PclZip($dir . '/a.zip');
                $atts = [];
                foreach ($prog['atts'] as $k => $v) {
                    $atts[(int) $k] = $v;
                }
                $req = [];
                foreach ($prog['req'] as $k => $v) {
                    $req[(int) $k] = $v;
                }
                $descr = [];
                $opts = [];
                $ret = $pz->privFileDescrParseAtt($atts, $descr, $opts, $req);
                return ['ret' => $ret, 'descr' => $descr, 'code' => $pz->errorCode(), 'err' => $pz->error_string];
            }

            case 'PclZip::privFileDescrExpand': {
                $pz = new PclZip($dir . '/e.zip');
                $opts = [];
                foreach ($prog['options'] as $k => $v) {
                    $opts[(int) $k] = $v;
                }
                if (isset($prog['real_file'])) {
                    $fp = $dir . '/' . $prog['real_file'];
                    file_put_contents($fp, $prog['content']);
                    $descrs = [['filename' => $fp]];
                } else {
                    $descrs = $prog['descrs'];
                }
                $ret = $pz->privFileDescrExpand($descrs, $opts);
                return [
                    'ret' => $ret,
                    'descrs' => wprs_pclzip_norm($descrs, $dir),
                    'code' => $pz->errorCode(),
                    'err' => wprs_pclzip_norm($pz->error_string, $dir),
                ];
            }

            case 'PclZip::privWriteFileHeader': {
                $path = $dir . '/lh.zip';
                $pz = new PclZip($path);
                $pz->privOpenFd('wb');
                $hdr = $prog;
                $ret = $pz->privWriteFileHeader($hdr);
                $pz->privCloseFd();
                return ['ret' => $ret, 'offset' => $hdr['offset'], 'hex' => bin2hex(file_get_contents($path))];
            }

            case 'PclZip::privWriteCentralFileHeader': {
                $path = $dir . '/cfh.zip';
                $pz = new PclZip($path);
                $pz->privOpenFd('wb');
                $hdr = $prog;
                $ret = $pz->privWriteCentralFileHeader($hdr);
                $pz->privCloseFd();
                return ['ret' => $ret, 'hex' => bin2hex(file_get_contents($path))];
            }

            case 'PclZip::privWriteCentralHeader': {
                $path = $dir . '/eocd.zip';
                $pz = new PclZip($path);
                $pz->privOpenFd('wb');
                $ret = $pz->privWriteCentralHeader($prog['nb'], $prog['size'], $prog['offset'], $prog['comment']);
                $pz->privCloseFd();
                return ['ret' => $ret, 'hex' => bin2hex(file_get_contents($path))];
            }

            case 'PclZip::privReadFileHeader': {
                $path = $dir . '/rfh.zip';
                if ($prog['valid']) {
                    wprs_make_test_zip($path, [['name' => $prog['stored_filename'], 'content' => $prog['content'], 'mtime' => $prog['mtime']]]);
                } else {
                    file_put_contents($path, $prog['raw']);
                }
                $pz = new PclZip($path);
                $pz->privOpenFd('rb');
                $hdr = [];
                $ret = $pz->privReadFileHeader($hdr);
                $pz->privCloseFd();
                return ['ret' => $ret, 'header' => $hdr, 'code' => $pz->errorCode(), 'err' => $pz->error_string];
            }

            case 'PclZip::privReadCentralFileHeader': {
                $path = $dir . '/rcfh.zip';
                if ($prog['valid']) {
                    $pz_w = new PclZip($path);
                    $pz_w->create([[
                        PCLZIP_ATT_FILE_NAME => $prog['stored_filename'],
                        PCLZIP_ATT_FILE_CONTENT => $prog['content'],
                        PCLZIP_ATT_FILE_MTIME => $prog['mtime'],
                        PCLZIP_ATT_FILE_COMMENT => $prog['comment'],
                    ]], PCLZIP_OPT_NO_COMPRESSION);
                    $pz = new PclZip($path);
                    $pz->privOpenFd('rb');
                    $cd = [];
                    $pz->privReadEndCentralDir($cd);
                    fseek($pz->zip_fd, $cd['offset']);
                } else {
                    file_put_contents($path, $prog['raw']);
                    $pz = new PclZip($path);
                    $pz->privOpenFd('rb');
                }
                $hdr = [];
                $ret = $pz->privReadCentralFileHeader($hdr);
                $pz->privCloseFd();
                return ['ret' => $ret, 'header' => $hdr, 'code' => $pz->errorCode(), 'err' => $pz->error_string];
            }

            case 'PclZip::privReadEndCentralDir': {
                $path = $dir . '/reocd.zip';
                if ($prog['valid']) {
                    wprs_make_test_zip($path, [['name' => 'a.txt', 'content' => 'hi', 'mtime' => $prog['mtime']]], $prog['comment']);
                } else {
                    file_put_contents($path, $prog['raw']);
                }
                $pz = new PclZip($path);
                $pz->privOpenFd('rb');
                $cd = [];
                $ret = $pz->privReadEndCentralDir($cd);
                $pz->privCloseFd();
                return ['ret' => $ret, 'central_dir' => $cd, 'code' => $pz->errorCode(), 'err' => $pz->error_string];
            }

            case 'PclZip::privCheckFormat': {
                $path = $dir . '/fmt.zip';
                if ($prog['exists']) {
                    file_put_contents($path, 'zip');
                }
                $pz = new PclZip($path);
                $ret = $pz->privCheckFormat();
                return ['ret' => $ret, 'code' => $pz->errorCode(), 'err' => wprs_pclzip_norm($pz->error_string, $dir)];
            }

            case 'PclZip::privCheckFileHeaders': {
                $pz = new PclZip($dir . '/chk.zip');
                $local = $prog['local'];
                $central = $prog['central'];
                $ret = $pz->privCheckFileHeaders($local, $central);
                return ['ret' => $ret, 'local' => $local];
            }

            case 'PclZip::privList': {
                $path = $dir . '/list.zip';
                if (empty($prog['missing'])) {
                    wprs_make_test_zip($path, $prog['files']);
                }
                $pz = new PclZip($path);
                $list = [];
                $ret = $pz->privList($list);
                return ['ret' => $ret, 'list' => $list, 'code' => $pz->errorCode(), 'err' => wprs_pclzip_norm($pz->error_string, $dir)];
            }

            case 'PclZip::listContent': {
                $path = $dir . '/lc.zip';
                if (empty($prog['missing'])) {
                    wprs_make_test_zip($path, $prog['files']);
                }
                $pz = new PclZip($path);
                $res = $pz->listContent();
                return ['result' => $res, 'code' => $pz->errorCode(), 'err' => wprs_pclzip_norm($pz->error_string, $dir)];
            }

            case 'PclZip::properties': {
                $path = $dir . '/prop.zip';
                if (empty($prog['missing'])) {
                    wprs_make_test_zip($path, $prog['files'], $prog['comment']);
                }
                $pz = new PclZip($path);
                $res = $pz->properties();
                return ['result' => $res, 'code' => $pz->errorCode(), 'err' => wprs_pclzip_norm($pz->error_string, $dir)];
            }

            case 'PclZip::privCreate': {
                $path = $dir . '/pcreate.zip';
                $pz = new PclZip($path);
                $descrs = [];
                foreach ($prog['files'] as $f) {
                    $descrs[] = [
                        'filename' => $f['name'],
                        'stored_filename' => $f['name'],
                        'type' => 'virtual_file',
                        'content' => $f['content'],
                        'mtime' => $f['mtime'],
                    ];
                }
                $opts = [PCLZIP_OPT_NO_COMPRESSION => true];
                if ($prog['comment'] !== '') {
                    $opts[PCLZIP_OPT_COMMENT] = $prog['comment'];
                }
                $res_list = [];
                $ret = $pz->privCreate($descrs, $res_list, $opts);
                return ['ret' => $ret, 'result' => $res_list, 'props' => $pz->properties(), 'list' => $pz->listContent()];
            }

            case 'PclZip::create': {
                $path = $dir . '/create.zip';
                $pz = new PclZip($path);
                if (isset($prog['invalid_filelist'])) {
                    $res = $pz->create($prog['invalid_filelist']);
                    return ['result' => $res, 'code' => $pz->errorCode(), 'err' => $pz->error_string];
                }
                $entries = [];
                foreach ($prog['files'] as $f) {
                    $entries[] = [
                        PCLZIP_ATT_FILE_NAME => $f['name'],
                        PCLZIP_ATT_FILE_CONTENT => $f['content'],
                        PCLZIP_ATT_FILE_MTIME => $f['mtime'],
                    ];
                }
                if ($prog['comment'] !== '') {
                    $res = $pz->create($entries, PCLZIP_OPT_NO_COMPRESSION, PCLZIP_OPT_COMMENT, $prog['comment']);
                } else {
                    $res = $pz->create($entries, PCLZIP_OPT_NO_COMPRESSION);
                }
                return ['result' => $res, 'props' => $pz->properties(), 'list' => $pz->listContent()];
            }
        }
        throw new RuntimeException("Unknown function: $function");
    } finally {
        wprs_pclzip_rmrf($dir);
    }
}

$document = json_decode(file_get_contents($args[0]), true);
$function = $document['function'];
foreach ($document['cases'] as &$case) {
    $case['expected'] = wprs_run_pclzip_core($function, $case['input']);
}
unset($case);
wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'reference' => 'wp-admin/includes/class-pclzip.php::' . $function,
    'function' => $function,
    'cases' => $document['cases'],
]);
