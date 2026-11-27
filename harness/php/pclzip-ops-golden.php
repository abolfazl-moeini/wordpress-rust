<?php
// Golden generator for PclZip add, extract, delete, merge, and duplicate operations.
// Invoked via `wp eval-file harness/php/pclzip-ops-golden.php <input.json> <output.json>`.

require_once ABSPATH . 'wp-admin/includes/class-pclzip.php';

$input_path  = $args[0];
$output_path = $args[1];
$spec        = json_decode( file_get_contents( $input_path ), true );
$function    = $spec['function'];

function pz_ops_rm_rf( $dir ) {
    if ( ! is_dir( $dir ) ) {
        return;
    }
    foreach ( scandir( $dir ) as $entry ) {
        if ( $entry === '.' || $entry === '..' ) {
            continue;
        }
        $p = $dir . '/' . $entry;
        if ( is_dir( $p ) ) {
            pz_ops_rm_rf( $p );
        } else {
            @chmod( $p, 0666 );
            @unlink( $p );
        }
    }
    @rmdir( $dir );
}

function pz_ops_norm( $val, $dir ) {
    if ( is_string( $val ) ) {
        return str_replace( $dir, '<TMP>', $val );
    }
    if ( is_array( $val ) ) {
        $out = array();
        foreach ( $val as $k => $v ) {
            $nk         = is_string( $k ) ? str_replace( $dir, '<TMP>', $k ) : $k;
            $out[ $nk ] = pz_ops_norm( $v, $dir );
        }
        return $out;
    }
    return $val;
}

function pz_ops_make_zip( $zip_path, $files, $comment = '', $no_comp = true ) {
    $pz      = new PclZip( $zip_path );
    $entries = array();
    foreach ( $files as $f ) {
        $entries[] = array(
            PCLZIP_ATT_FILE_NAME    => $f['name'],
            PCLZIP_ATT_FILE_CONTENT => $f['content'],
            PCLZIP_ATT_FILE_MTIME   => $f['mtime'],
        );
    }
    $extra = array();
    if ( $no_comp ) {
        $extra[] = PCLZIP_OPT_NO_COMPRESSION;
    }
    if ( $comment !== '' ) {
        $extra[] = PCLZIP_OPT_COMMENT;
        $extra[] = $comment;
    }
    if ( count( $extra ) > 0 ) {
        call_user_func_array( array( $pz, 'create' ), array_merge( array( $entries ), $extra ) );
    } else {
        $pz->create( $entries );
    }
}

function pz_ops_strip_comp_size( $list ) {
    if ( ! is_array( $list ) ) {
        return $list;
    }
    foreach ( $list as &$item ) {
        if ( is_array( $item ) && isset( $item['compressed_size'] ) ) {
            $item['compressed_size'] = $item['compressed_size'] > 0 ? 1 : 0;
        }
    }
    return $list;
}

function pz_ops_list_files_in_dir( $dir ) {
    $out = array();
    if ( ! is_dir( $dir ) ) {
        return $out;
    }
    $it = new RecursiveIteratorIterator(
        new RecursiveDirectoryIterator( $dir, FilesystemIterator::SKIP_DOTS )
    );
    foreach ( $it as $file ) {
        if ( $file->isFile() ) {
            $rel         = ltrim( str_replace( $dir, '', $file->getPathname() ), '/' );
            $out[ $rel ] = file_get_contents( $file->getPathname() );
        }
    }
    ksort( $out );
    return $out;
}

function pz_ops_run( $function, $prog ) {
    $dir = rtrim( sys_get_temp_dir(), '/' ) . '/wprs_pzops_' . getmypid() . '_' . mt_rand( 100000, 999999 );
    mkdir( $dir, 0777, true );
    try {
        switch ( $function ) {
            case 'PclZip::privAddFileUsingTempFile':
                $zip = $dir . '/t.zip';
                $pz  = new PclZip( $zip );
                $pz->privOpenFd( 'wb' );
                $fpath = $dir . '/' . $prog['name'];
                if ( empty( $prog['missing'] ) ) {
                    file_put_contents( $fpath, $prog['content'] );
                }
                $descr = array( 'filename' => $fpath, 'stored_filename' => $prog['name'], 'type' => 'file' );
                $hdr   = array(
                    'version' => 20, 'version_extracted' => 10, 'flag' => 0, 'compression' => 0,
                    'crc' => 0, 'compressed_size' => 0, 'size' => empty( $prog['missing'] ) ? strlen( $prog['content'] ) : 0,
                    'filename_len' => strlen( $prog['name'] ), 'extra_len' => 0, 'comment_len' => 0,
                    'disk' => 0, 'internal' => 0, 'external' => 0, 'offset' => 0,
                    'filename' => $fpath, 'stored_filename' => $prog['name'], 'extra' => '', 'comment' => '',
                    'mtime' => isset( $prog['mtime'] ) ? $prog['mtime'] : 0, 'status' => 'ok', 'index' => -1,
                );
                $opts = array();
                $ret  = $pz->privAddFileUsingTempFile( $descr, $hdr, $opts );
                $pz->privCloseFd();
                return pz_ops_norm( array(
                    'ret'         => $ret,
                    'code'        => $pz->errorCode(),
                    'err'         => $pz->error_string,
                    'compression' => $hdr['compression'],
                    'crc'         => $hdr['crc'],
                    'has_comp'    => $hdr['compressed_size'] > 0,
                ), $dir );

            case 'PclZip::privAddFile':
                $zip = $dir . '/af.zip';
                $pz  = new PclZip( $zip );
                $pz->privOpenFd( 'wb' );
                $fname = $prog['name'];
                if ( $prog['type'] === 'file' ) {
                    $fname = $dir . '/' . $prog['name'];
                    file_put_contents( $fname, $prog['content'] );
                } elseif ( $prog['type'] === 'folder' ) {
                    $fname = $dir . '/' . $prog['name'];
                    mkdir( $fname, 0777, true );
                }
                $descr = array(
                    'filename'        => $fname,
                    'stored_filename' => $prog['stored'],
                    'type'            => $prog['type'],
                );
                if ( isset( $prog['content'] ) && $prog['type'] === 'virtual_file' ) {
                    $descr['content'] = $prog['content'];
                }
                if ( isset( $prog['mtime'] ) ) {
                    $descr['mtime'] = $prog['mtime'];
                }
                $opts = array();
                if ( ! empty( $prog['no_comp'] ) ) {
                    $opts[ PCLZIP_OPT_NO_COMPRESSION ] = true;
                }
                if ( ! empty( $prog['temp_on'] ) ) {
                    $opts[ PCLZIP_OPT_TEMP_FILE_ON ] = true;
                }
                $hdr = array();
                $ret = $pz->privAddFile( $descr, $hdr, $opts );
                $pz->privCloseFd();
                return pz_ops_norm( array(
                    'ret'             => $ret,
                    'code'            => $pz->errorCode(),
                    'err'             => $pz->error_string,
                    'status'          => isset( $hdr['status'] ) ? $hdr['status'] : null,
                    'stored_filename' => isset( $hdr['stored_filename'] ) ? $hdr['stored_filename'] : null,
                    'size'            => isset( $hdr['size'] ) ? $hdr['size'] : null,
                    'compression'     => isset( $hdr['compression'] ) ? $hdr['compression'] : null,
                    'crc'             => isset( $hdr['crc'] ) ? $hdr['crc'] : null,
                ), $dir );

            case 'PclZip::privAddFileList':
                $zip = $dir . '/afl.zip';
                $pz  = new PclZip( $zip );
                $pz->privOpenFd( 'wb' );
                $descrs = array();
                if ( ! empty( $prog['missing_real'] ) ) {
                    $descrs[] = array( 'filename' => $dir . '/' . $prog['missing_real'], 'stored_filename' => $prog['missing_real'], 'type' => 'file' );
                } else {
                    foreach ( $prog['files'] as $f ) {
                        $descrs[] = array( 'filename' => $f['name'], 'stored_filename' => $f['name'], 'type' => 'virtual_file', 'content' => $f['content'], 'mtime' => $f['mtime'] );
                    }
                }
                $opts = array();
                if ( ! empty( $prog['no_comp'] ) ) {
                    $opts[ PCLZIP_OPT_NO_COMPRESSION ] = true;
                }
                $res_list = array();
                $ret      = $pz->privAddFileList( $descrs, $res_list, $opts );
                $pz->privCloseFd();
                $names = array();
                foreach ( $res_list as $h ) {
                    $names[] = array( 'stored_filename' => $h['stored_filename'], 'size' => $h['size'], 'status' => $h['status'] );
                }
                return pz_ops_norm( array( 'ret' => $ret, 'code' => $pz->errorCode(), 'err' => $pz->error_string, 'items' => $names ), $dir );

            case 'PclZip::privAddList':
                $zip = $dir . '/al.zip';
                $pz  = new PclZip( $zip );
                $pz->privOpenFd( 'wb' );
                $descrs = array();
                foreach ( $prog['files'] as $f ) {
                    $descrs[] = array( 'filename' => $f['name'], 'stored_filename' => $f['name'], 'type' => 'virtual_file', 'content' => $f['content'], 'mtime' => $f['mtime'] );
                }
                $opts = array( PCLZIP_OPT_NO_COMPRESSION => true );
                if ( ! empty( $prog['comment'] ) ) {
                    $opts[ PCLZIP_OPT_COMMENT ] = $prog['comment'];
                }
                $res_list = array();
                $ret      = $pz->privAddList( $descrs, $res_list, $opts );
                $pz->privCloseFd();
                return pz_ops_norm( array(
                    'ret'   => $ret,
                    'props' => $pz->properties(),
                    'list'  => $pz->listContent(),
                ), $dir );

            case 'PclZip::privAdd':
                $zip = $dir . '/pa.zip';
                if ( $prog['initial'] !== null ) {
                    pz_ops_make_zip( $zip, $prog['initial'], isset( $prog['initial_comment'] ) ? $prog['initial_comment'] : '', true );
                }
                $pz     = new PclZip( $zip );
                $descrs = array();
                foreach ( $prog['add'] as $f ) {
                    $descrs[] = array( 'filename' => $f['name'], 'stored_filename' => $f['name'], 'type' => 'virtual_file', 'content' => $f['content'], 'mtime' => $f['mtime'] );
                }
                $opts = array( PCLZIP_OPT_NO_COMPRESSION => true );
                if ( ! empty( $prog['add_comment'] ) ) {
                    $opts[ PCLZIP_OPT_ADD_COMMENT ] = $prog['add_comment'];
                }
                if ( ! empty( $prog['comment'] ) ) {
                    $opts[ PCLZIP_OPT_COMMENT ] = $prog['comment'];
                }
                $res_list = array();
                $ret      = $pz->privAdd( $descrs, $res_list, $opts );
                return pz_ops_norm( array(
                    'ret'   => $ret,
                    'props' => $pz->properties(),
                    'list'  => $pz->listContent(),
                ), $dir );

            case 'PclZip::add':
                $zip = $dir . '/add.zip';
                if ( isset( $prog['invalid_filelist'] ) ) {
                    $pz  = new PclZip( $zip );
                    $ret = $pz->add( $prog['invalid_filelist'] );
                    return pz_ops_norm( array( 'ret' => $ret, 'code' => $pz->errorCode(), 'err' => $pz->error_string ), $dir );
                }
                if ( $prog['initial'] !== null ) {
                    pz_ops_make_zip( $zip, $prog['initial'], 'base', true );
                }
                $pz      = new PclZip( $zip );
                $entries = array();
                foreach ( $prog['add'] as $f ) {
                    $entries[] = array(
                        PCLZIP_ATT_FILE_NAME    => $f['name'],
                        PCLZIP_ATT_FILE_CONTENT => $f['content'],
                        PCLZIP_ATT_FILE_MTIME   => $f['mtime'],
                    );
                }
                $extra = array( PCLZIP_OPT_NO_COMPRESSION );
                if ( ! empty( $prog['prepend_comment'] ) ) {
                    $extra[] = PCLZIP_OPT_PREPEND_COMMENT;
                    $extra[] = $prog['prepend_comment'];
                }
                if ( ! empty( $prog['comment'] ) ) {
                    $extra[] = PCLZIP_OPT_COMMENT;
                    $extra[] = $prog['comment'];
                }
                $ret = call_user_func_array( array( $pz, 'add' ), array_merge( array( $entries ), $extra ) );
                return pz_ops_norm( array(
                    'ret_count' => is_array( $ret ) ? count( $ret ) : $ret,
                    'props'     => $pz->properties(),
                    'list'      => $pz->listContent(),
                ), $dir );

            case 'PclZip::privExtractFileUsingTempFile':
                $zip = $dir . '/etf.zip';
                pz_ops_make_zip( $zip, array( $prog ), '', false );
                $pz = new PclZip( $zip );
                $pz->privOpenFd( 'rb' );
                $cdir = array();
                $pz->privReadEndCentralDir( $cdir );
                fseek( $pz->zip_fd, $cdir['offset'] );
                $hdr = array();
                $pz->privReadCentralFileHeader( $hdr );
                fseek( $pz->zip_fd, $hdr['offset'] );
                $lhdr = array();
                $pz->privReadFileHeader( $lhdr );
                $dest            = $dir . '/out.txt';
                $hdr['filename'] = $dest;
                $opts            = array();
                $ret             = $pz->privExtractFileUsingTempFile( $hdr, $opts );
                $pz->privCloseFd();
                return pz_ops_norm( array(
                    'ret'     => $ret,
                    'status'  => $hdr['status'],
                    'content' => file_exists( $dest ) ? file_get_contents( $dest ) : null,
                ), $dir );

            case 'PclZip::privExtractFileInOutput':
                $zip = $dir . '/eio.zip';
                pz_ops_make_zip( $zip, array( $prog ), '', ! empty( $prog['no_comp'] ) );
                $pz = new PclZip( $zip );
                $pz->privOpenFd( 'rb' );
                $cdir = array();
                $pz->privReadEndCentralDir( $cdir );
                fseek( $pz->zip_fd, $cdir['offset'] );
                $hdr = array();
                $pz->privReadCentralFileHeader( $hdr );
                fseek( $pz->zip_fd, $hdr['offset'] );
                $opts = array();
                ob_start();
                $ret = $pz->privExtractFileInOutput( $hdr, $opts );
                $out = ob_get_clean();
                $pz->privCloseFd();
                return array( 'ret' => $ret, 'status' => $hdr['status'], 'output' => $out );

            case 'PclZip::privExtractFileAsString':
                $zip = $dir . '/eas.zip';
                pz_ops_make_zip( $zip, array( $prog ), '', ! empty( $prog['no_comp'] ) );
                $pz = new PclZip( $zip );
                $pz->privOpenFd( 'rb' );
                $cdir = array();
                $pz->privReadEndCentralDir( $cdir );
                fseek( $pz->zip_fd, $cdir['offset'] );
                $hdr = array();
                $pz->privReadCentralFileHeader( $hdr );
                fseek( $pz->zip_fd, $hdr['offset'] );
                $str  = '';
                $opts = array();
                $ret  = $pz->privExtractFileAsString( $hdr, $str, $opts );
                $pz->privCloseFd();
                return array( 'ret' => $ret, 'status' => $hdr['status'], 'content' => $str );

            case 'PclZip::privExtractFile':
                $zip = $dir . '/ef.zip';
                pz_ops_make_zip( $zip, array( $prog ), '', ! empty( $prog['no_comp'] ) );
                $out_dir = $dir . '/out';
                mkdir( $out_dir, 0777, true );
                if ( ! empty( $prog['pre_existing_newer'] ) ) {
                    mkdir( $out_dir . '/sub', 0777, true );
                    file_put_contents( $out_dir . '/sub/doc.txt', 'EXISTING NEWER' );
                    touch( $out_dir . '/sub/doc.txt', $prog['mtime'] + 3600 );
                }
                if ( ! empty( $prog['pre_existing_dir'] ) ) {
                    mkdir( $out_dir . '/sub/doc.txt', 0777, true );
                }
                $pz = new PclZip( $zip );
                $pz->privOpenFd( 'rb' );
                $cdir = array();
                $pz->privReadEndCentralDir( $cdir );
                fseek( $pz->zip_fd, $cdir['offset'] );
                $hdr = array();
                $pz->privReadCentralFileHeader( $hdr );
                fseek( $pz->zip_fd, $hdr['offset'] );
                $opts = array();
                if ( ! empty( $prog['replace_newer'] ) ) {
                    $opts[ PCLZIP_OPT_REPLACE_NEWER ] = true;
                }
                $remove_path = isset( $prog['remove_path'] ) ? $prog['remove_path'] : '';
                $remove_all  = ! empty( $prog['remove_all'] );
                $ret         = $pz->privExtractFile( $hdr, $out_dir, $remove_path, $remove_all, $opts );
                $pz->privCloseFd();
                return pz_ops_norm( array(
                    'ret'      => $ret,
                    'status'   => $hdr['status'],
                    'filename' => $hdr['filename'],
                    'files'    => pz_ops_list_files_in_dir( $out_dir ),
                ), $dir );

            case 'PclZip::privExtractByRule':
                $zip = $dir . '/ebr.zip';
                pz_ops_make_zip( $zip, $prog['files'], '', true );
                $out_dir = $dir . '/out';
                mkdir( $out_dir, 0777, true );
                $pz   = new PclZip( $zip );
                $opts = array( PCLZIP_OPT_EXTRACT_AS_STRING => false );
                if ( $prog['mode'] === 'by_name' ) {
                    $opts[ PCLZIP_OPT_BY_NAME ] = $prog['names'];
                } elseif ( $prog['mode'] === 'by_preg' ) {
                    $opts[ PCLZIP_OPT_BY_PREG ] = $prog['preg'];
                } elseif ( $prog['mode'] === 'by_index' ) {
                    $dummy = array( PCLZIP_OPT_BY_INDEX, $prog['index'] );
                    $pz->privParseOptions( $dummy, 2, $opts, array( PCLZIP_OPT_BY_INDEX => 'optional' ) );
                } elseif ( $prog['mode'] === 'as_string' ) {
                    $opts[ PCLZIP_OPT_EXTRACT_AS_STRING ] = true;
                } elseif ( $prog['mode'] === 'in_output' ) {
                    $opts[ PCLZIP_OPT_EXTRACT_IN_OUTPUT ] = true;
                    $opts[ PCLZIP_OPT_BY_NAME ]           = $prog['names'];
                }
                $list = array();
                ob_start();
                $ret = $pz->privExtractByRule( $list, $out_dir, '', false, $opts );
                $out = ob_get_clean();
                return pz_ops_norm( array(
                    'ret'    => $ret,
                    'list'   => $list,
                    'output' => $out,
                    'files'  => pz_ops_list_files_in_dir( $out_dir ),
                ), $dir );

            case 'PclZip::extract':
                $zip = $dir . '/ex.zip';
                if ( ! empty( $prog['missing'] ) ) {
                    $pz  = new PclZip( $zip );
                    $ret = $pz->extract();
                    return pz_ops_norm( array( 'ret' => $ret, 'code' => $pz->errorCode() ), $dir );
                }
                pz_ops_make_zip( $zip, $prog['files'], '', true );
                $out_dir = $dir . '/out';
                mkdir( $out_dir, 0777, true );
                $pz = new PclZip( $zip );
                ob_start();
                if ( $prog['args'] === 'all_to_dir' ) {
                    $ret = $pz->extract( PCLZIP_OPT_PATH, $out_dir );
                } elseif ( $prog['args'] === 'as_string_by_name' ) {
                    $ret = $pz->extract( PCLZIP_OPT_BY_NAME, $prog['name'], PCLZIP_OPT_EXTRACT_AS_STRING );
                } elseif ( $prog['args'] === 'in_output_by_index' ) {
                    $ret = $pz->extract( PCLZIP_OPT_BY_INDEX, $prog['index'], PCLZIP_OPT_EXTRACT_IN_OUTPUT );
                } elseif ( $prog['args'] === 'remove_all_path' ) {
                    $ret = $pz->extract( PCLZIP_OPT_PATH, $out_dir, PCLZIP_OPT_REMOVE_ALL_PATH );
                } else {
                    $ret = $pz->extract( $out_dir, 'sub' );
                }
                $out = ob_get_clean();
                return pz_ops_norm( array(
                    'ret'    => $ret,
                    'output' => $out,
                    'files'  => pz_ops_list_files_in_dir( $out_dir ),
                ), $dir );

            case 'PclZip::extractByIndex':
                $zip = $dir . '/ebi.zip';
                if ( ! empty( $prog['missing'] ) ) {
                    $pz  = new PclZip( $zip );
                    $ret = $pz->extractByIndex( 0 );
                    return pz_ops_norm( array( 'ret' => $ret, 'code' => $pz->errorCode() ), $dir );
                }
                pz_ops_make_zip( $zip, $prog['files'], '', true );
                $out_dir = $dir . '/out';
                mkdir( $out_dir, 0777, true );
                $pz = new PclZip( $zip );
                if ( ! empty( $prog['as_string'] ) ) {
                    $ret = $pz->extractByIndex( $prog['index'], PCLZIP_OPT_EXTRACT_AS_STRING );
                } else {
                    $ret = $pz->extractByIndex( $prog['index'], PCLZIP_OPT_PATH, $out_dir );
                }
                return pz_ops_norm( array(
                    'ret'   => $ret,
                    'code'  => $pz->errorCode(),
                    'files' => pz_ops_list_files_in_dir( $out_dir ),
                ), $dir );

            case 'PclZip::privDeleteByRule':
                $zip = $dir . '/dbr.zip';
                pz_ops_make_zip( $zip, $prog['files'], '', true );
                $pz   = new PclZip( $zip );
                $opts = array();
                if ( $prog['mode'] === 'by_name' ) {
                    $opts[ PCLZIP_OPT_BY_NAME ] = $prog['names'];
                } elseif ( $prog['mode'] === 'by_preg' ) {
                    $opts[ PCLZIP_OPT_BY_PREG ] = $prog['preg'];
                } elseif ( $prog['mode'] === 'by_index' ) {
                    $dummy = array( PCLZIP_OPT_BY_INDEX, $prog['index'] );
                    $pz->privParseOptions( $dummy, 2, $opts, array( PCLZIP_OPT_BY_INDEX => 'optional' ) );
                }
                $list = array();
                $ret  = $pz->privDeleteByRule( $list, $opts );
                return pz_ops_norm( array(
                    'ret'   => $ret,
                    'kept'  => $list,
                    'after' => $pz->listContent(),
                ), $dir );

            case 'PclZip::delete':
                $zip = $dir . '/del.zip';
                if ( ! empty( $prog['missing'] ) ) {
                    $pz  = new PclZip( $zip );
                    $ret = $pz->delete( PCLZIP_OPT_BY_INDEX, 0 );
                    return pz_ops_norm( array( 'ret' => $ret, 'code' => $pz->errorCode() ), $dir );
                }
                pz_ops_make_zip( $zip, $prog['files'], '', true );
                $pz = new PclZip( $zip );
                if ( $prog['mode'] === 'by_name' ) {
                    $ret = $pz->delete( PCLZIP_OPT_BY_NAME, $prog['names'] );
                } elseif ( $prog['mode'] === 'by_index' ) {
                    $ret = $pz->delete( PCLZIP_OPT_BY_INDEX, $prog['index'] );
                } else {
                    $ret = $pz->delete();
                }
                return pz_ops_norm( array(
                    'ret'   => $ret,
                    'after' => $pz->listContent(),
                ), $dir );

            case 'PclZip::deleteByIndex':
                $zip = $dir . '/dbi.zip';
                pz_ops_make_zip( $zip, $prog['files'], '', true );
                $pz  = new PclZip( $zip );
                $ret = $pz->deleteByIndex( $prog['index'] );
                return pz_ops_norm( array(
                    'ret'   => $ret,
                    'after' => $pz->listContent(),
                ), $dir );

            case 'PclZip::privDuplicate':
                $src = $dir . '/src.zip';
                $dst = $dir . '/dst.zip';
                if ( ! empty( $prog['src_exists'] ) ) {
                    pz_ops_make_zip( $src, $prog['files'], 'dup', true );
                }
                $pz  = new PclZip( $dst );
                $ret = $pz->privDuplicate( $src );
                return pz_ops_norm( array(
                    'ret'        => $ret,
                    'dst_exists' => is_file( $dst ),
                    'props'      => is_file( $dst ) ? $pz->properties() : null,
                    'list'       => is_file( $dst ) ? $pz->listContent() : null,
                ), $dir );

            case 'PclZip::duplicate':
                $src = $dir . '/src.zip';
                $dst = $dir . '/dst.zip';
                $pz  = new PclZip( $dst );
                if ( $prog['kind'] === 'path' ) {
                    pz_ops_make_zip( $src, $prog['files'], '', true );
                    $ret = $pz->duplicate( $src );
                } elseif ( $prog['kind'] === 'object' ) {
                    pz_ops_make_zip( $src, $prog['files'], '', true );
                    $ret = $pz->duplicate( new PclZip( $src ) );
                } elseif ( $prog['kind'] === 'missing_path' ) {
                    $ret = $pz->duplicate( $src );
                } else {
                    $ret = $pz->duplicate( 999 );
                }
                return pz_ops_norm( array(
                    'ret'   => $ret,
                    'code'  => $pz->errorCode(),
                    'err'   => $pz->error_string,
                    'list'  => is_file( $dst ) ? $pz->listContent() : null,
                ), $dir );

            case 'PclZip::privMerge':
                $base = $dir . '/base.zip';
                $add  = $dir . '/add.zip';
                if ( $prog['base'] !== null ) {
                    pz_ops_make_zip( $base, $prog['base'], isset( $prog['base_comment'] ) ? $prog['base_comment'] : '', true );
                }
                if ( $prog['add'] !== null ) {
                    pz_ops_make_zip( $add, $prog['add'], isset( $prog['add_comment'] ) ? $prog['add_comment'] : '', true );
                }
                $pz1 = new PclZip( $base );
                $pz2 = new PclZip( $add );
                $ret = $pz1->privMerge( $pz2 );
                return pz_ops_norm( array(
                    'ret'   => $ret,
                    'props' => $pz1->properties(),
                    'list'  => $pz1->listContent(),
                ), $dir );

            case 'PclZip::merge':
                $base = $dir . '/base.zip';
                $add  = $dir . '/add.zip';
                pz_ops_make_zip( $base, $prog['base'], 'b', true );
                $pz1 = new PclZip( $base );
                if ( $prog['kind'] === 'path' ) {
                    pz_ops_make_zip( $add, $prog['add'], 'a', true );
                    $ret = $pz1->merge( $add );
                } elseif ( $prog['kind'] === 'object' ) {
                    pz_ops_make_zip( $add, $prog['add'], 'a', true );
                    $ret = $pz1->merge( new PclZip( $add ) );
                } else {
                    $ret = $pz1->merge( 123 );
                }
                return pz_ops_norm( array(
                    'ret'   => $ret,
                    'code'  => $pz1->errorCode(),
                    'err'   => $pz1->error_string,
                    'props' => $pz1->properties(),
                    'list'  => $pz1->listContent(),
                ), $dir );
        }
        throw new RuntimeException( "Unknown function: $function" );
    } finally {
        pz_ops_rm_rf( $dir );
    }
}

$out_cases = array();
foreach ( $spec['cases'] as $c ) {
    $out_cases[] = array(
        'id'       => $c['id'],
        'input'    => $c['input'],
        'expected' => pz_ops_run( $function, $c['input'] ),
    );
}
file_put_contents( $output_path, json_encode( array( 'reference_version' => get_bloginfo( 'version' ), 'function' => $function, 'reference' => 'wp-admin/includes/class-pclzip.php::' . $function, 'cases' => $out_cases ), JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES ) . "\n" );
