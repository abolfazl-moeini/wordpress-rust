<?php
// Offline differential oracle for remaining ftp_base, ftp_pure, and ftp_sockets methods.
require_once __DIR__ . '/golden-output.php';
require_once ABSPATH . 'wp-admin/includes/class-ftp.php';
require_once ABSPATH . 'wp-admin/includes/class-ftp-pure.php';
require_once ABSPATH . 'wp-admin/includes/class-ftp-sockets.php';

class Wprs_Scripted_Ftp_Ext extends ftp_base {
    public $events = [];
    public $replies = [];
    public $data_queue = [];
    public $script = [];

    private function next_reply() {
        if (!$this->replies) {
            throw new RuntimeException('Missing scripted FTP reply');
        }
        $reply = array_shift($this->replies);
        if ($reply === null) {
            return false;
        }
        [$this->_code, $this->_message] = $reply;
        return true;
    }

    public function _connect($host, $port) {
        $this->events[] = ['connect', $host, $port];
        if ($this->script['connect_ok'] ?? false) {
            $this->_connected = true;
            return true;
        }
        return false;
    }

    public function _exec($command, $action = '_exec') {
        $this->events[] = ['execute', $command, $action];
        return $this->next_reply();
    }

    public function _readmsg($action = '_readmsg') {
        $this->events[] = ['read', $action];
        return $this->next_reply();
    }

    private static function norm_mode($mode) {
        if ($mode === FTP_BINARY) {
            return 1;
        }
        if ($mode === FTP_ASCII) {
            return 0;
        }
        if ($mode === FTP_AUTOASCII) {
            return -1;
        }
        return $mode;
    }

    public function _data_prepare($mode = FTP_ASCII) {
        $this->events[] = ['prepare', self::norm_mode($mode)];
        return $this->script['prepare'] ?? true;
    }

    public function _data_read($mode = FTP_ASCII, $fp = null) {
        $this->events[] = ['data_read', self::norm_mode($mode)];
        $chunk = $this->data_queue ? array_shift($this->data_queue) : ($this->script['data'] ?? false);
        if ($chunk === false) {
            return false;
        }
        if (is_resource($fp)) {
            return fwrite($fp, $chunk, strlen($chunk));
        }
        return $chunk;
    }

    public function _data_write($mode = FTP_ASCII, $fp = null) {
        $contents = is_resource($fp) ? stream_get_contents($fp) : (string) $fp;
        $this->events[] = ['data_write', self::norm_mode($mode), $contents];
        return $this->script['write_ok'] ?? true;
    }

    public function _data_close() {
        $this->events[] = ['close_data'];
    }

    public function _quit($force = false) {
        if ($this->_connected || $force) {
            $this->events[] = ['close'];
            $this->_connected = false;
            $this->SendMSG('Socket closed');
        }
    }

    public function _settimeout($socket) {
        $this->events[] = ['timeout', $this->_timeout];
        return $this->script['timeout_ok'] ?? true;
    }
}

function wprs_rm_rf($dir) {
    if (!is_dir($dir)) {
        return;
    }
    foreach (scandir($dir) as $item) {
        if ($item === '.' || $item === '..') {
            continue;
        }
        $p = $dir . '/' . $item;
        if (is_dir($p)) {
            wprs_rm_rf($p);
        } else {
            @unlink($p);
        }
    }
    @rmdir($dir);
}

function wprs_snapshot_dir($base, $rel = '') {
    $out = [];
    $dir = $rel === '' ? $base : $base . '/' . $rel;
    if (!is_dir($dir)) {
        return $out;
    }
    $items = scandir($dir);
    sort($items);
    foreach ($items as $item) {
        if ($item === '.' || $item === '..') {
            continue;
        }
        $r = $rel === '' ? $item : $rel . '/' . $item;
        $p = $base . '/' . $r;
        if (is_dir($p)) {
            $out[$r] = null;
            $out = array_merge($out, wprs_snapshot_dir($base, $r));
        } else {
            $out[$r] = file_get_contents($p);
        }
    }
    ksort($out);
    return $out;
}

function wprs_norm_tmp($val, $tmp, $real_tmp) {
    if (is_string($val)) {
        if ($real_tmp && $real_tmp !== $tmp) {
            $val = str_replace($real_tmp, '<TMP>', $val);
        }
        return str_replace($tmp, '<TMP>', $val);
    }
    if (is_array($val)) {
        $out = [];
        foreach ($val as $k => $v) {
            $out[$k] = wprs_norm_tmp($v, $tmp, $real_tmp);
        }
        return $out;
    }
    return $val;
}

function wprs_replace_tmp($val, $tmp) {
    if (is_string($val)) {
        return str_replace('$TMP', $tmp, $val);
    }
    if (is_array($val)) {
        return array_map(static function ($v) use ($tmp) {
            return wprs_replace_tmp($v, $tmp);
        }, $val);
    }
    return $val;
}

function wprs_run_base($method, $in) {
    $umask = umask();
    $tmp = sys_get_temp_dir() . '/wprs-ftp-' . uniqid('', true);
    mkdir($tmp, 0777, true);
    $real_tmp = realpath($tmp);
    foreach ($in['files'] ?? [] as $rel => $content) {
        $full = $tmp . '/' . $rel;
        if ($content === null) {
            mkdir($full, 0777, true);
        } else {
            $parent = dirname($full);
            if (!is_dir($parent)) {
                mkdir($parent, 0777, true);
            }
            file_put_contents($full, $content);
        }
    }

    $modes = [-1 => FTP_AUTOASCII, 0 => FTP_ASCII, 1 => FTP_BINARY];
    $before = time();
    ob_start();
    $results = [];
    if ($method === '__construct' || $method === 'ftp_base') {
        $args = $in['calls'][0] ?? [];
        if ($method === '__construct') {
            $ftp = new Wprs_Scripted_Ftp_Ext(...$args);
        } else {
            $ftp = new Wprs_Scripted_Ftp_Ext(false, false, false);
            $ftp->ftp_base(...$args);
        }
        $results[] = true;
    } else {
        $ftp = new Wprs_Scripted_Ftp_Ext($in['port_available'] ?? false);
        $ftp->script = $in;
        $ftp->replies = $in['replies'] ?? [];
        $ftp->data_queue = $in['data_queue'] ?? [];
        $ftp->_connected = $in['connected'] ?? false;
        $ftp->_ready = $in['ready'] ?? false;
        $ftp->_code = $in['code'] ?? 0;
        $ftp->_can_restore = $in['can_restore'] ?? false;
        $ftp->OS_remote = $in['os_remote'] ?? FTP_OS_Unix;
        if (isset($in['host'])) {
            $ftp->_host = $in['host'];
        }
        if (isset($in['fullhost'])) {
            $ftp->_fullhost = $in['fullhost'];
        }
        if (isset($in['port'])) {
            $ftp->_port = $in['port'];
        }
        $ftp->_curtype = $modes[$in['current_type'] ?? ''] ?? null;
        foreach ($in['features'] ?? [] as [$name, $values]) {
            $ftp->_features[$name] = $values;
        }
        $ftp->Verbose = $in['verbose'] ?? true;
        $fp_contents = null;
        foreach ($in['calls'] as $raw_args) {
            $arguments = wprs_replace_tmp($raw_args, $tmp);
            if ($method === 'fget') {
                $fp = fopen('php://memory', 'r+');
                if (isset($in['initial_fp'])) {
                    fwrite($fp, $in['initial_fp']);
                    rewind($fp);
                }
                $results[] = $ftp->fget($fp, $arguments[0], $arguments[1] ?? 0);
                rewind($fp);
                $fp_contents = stream_get_contents($fp);
                fclose($fp);
            } elseif ($method === 'fput') {
                $fp = fopen('php://memory', 'r+');
                if (isset($in['initial_fp'])) {
                    fwrite($fp, $in['initial_fp']);
                    rewind($fp);
                }
                $results[] = $ftp->fput($arguments[0], $fp, $arguments[1] ?? 0);
                fclose($fp);
            } else {
                $results[] = $ftp->$method(...$arguments);
            }
        }
    }
    $out = ob_get_clean();
    $after = time();
    umask($umask);

    $error_time = static function ($error) use ($before, $after) {
        if ($error !== false) {
            $error['time'] = is_int($error['time']) && $error['time'] >= $before && $error['time'] <= $after;
        }
        return $error;
    };

    if ($ftp->replies) {
        wprs_rm_rf($tmp);
        throw new RuntimeException('Unused scripted FTP replies');
    }

    $files_after = wprs_snapshot_dir($tmp);
    wprs_rm_rf($tmp);

    $features = [];
    foreach ($ftp->_features as $name => $values) {
        $features[] = [(string) $name, $values];
    }

    $res = [
        'results' => wprs_norm_tmp($results, $tmp, $real_tmp),
        'events' => wprs_norm_tmp($ftp->events, $tmp, $real_tmp),
        'output' => wprs_norm_tmp($out, $tmp, $real_tmp),
        'code' => $ftp->_code,
        'message' => $ftp->_message,
        'features' => $features,
        'errors' => wprs_norm_tmp(array_map($error_time, $ftp->_error_array), $tmp, $real_tmp),
        'passive' => $ftp->_passive,
        'type' => array_search($ftp->_type, $modes, true),
        'current_type' => $ftp->_curtype === null ? null : array_search($ftp->_curtype, $modes, true),
        'timeout' => $ftp->_timeout,
        'umask' => $ftp->_umask,
        'host' => $ftp->_host ?? '',
        'fullhost' => $ftp->_fullhost ?? '',
        'port' => $ftp->_port ?? 0,
        'dataport' => $ftp->_dataport ?? 0,
        'os_remote' => $ftp->OS_remote,
        'connected' => $ftp->_connected,
        'ready' => $ftp->_ready,
        'files' => $files_after,
    ];
    if (isset($fp_contents)) {
        $res['fp'] = $fp_contents;
    }
    return $res;
}

function wprs_unused_port() {
    $srv = stream_socket_server('tcp://127.0.0.1:0');
    $name = stream_socket_get_name($srv, false);
    fclose($srv);
    return (int) explode(':', $name)[1];
}

function wprs_run_pure($in) {
    $umask = umask();
    $op = $in['op'];
    $before = time();
    ob_start();
    $result = null;
    $peer_received = '';
    $ports_to_norm = [];

    if ($op === '__construct') {
        $args = $in['args'] ?? [];
        $ftp = new ftp_pure(...$args);
        $result = [
            'port_available' => $ftp->_port_available,
            'passive' => $ftp->_passive,
            'verbose' => $ftp->Verbose,
            'local_echo' => $ftp->LocalEcho,
        ];
    } else {
        $modes = [-1 => FTP_AUTOASCII, 0 => FTP_ASCII, 1 => FTP_BINARY];
        $mode_arg = $modes[$in['mode'] ?? 0] ?? FTP_ASCII;
        $ftp = new ftp_pure(true, $in['local_echo'] ?? false);
        ob_clean(); // Discard constructor banner for method-focused tests.
        $ftp->_timeout = $in['timeout'] ?? 30;
        if (isset($in['passive'])) {
            $ftp->_passive = $in['passive'];
        }
        if (isset($in['current_type'])) {
            $ftp->_curtype = $modes[$in['current_type']] ?? $in['current_type'];
        }
        if ($op === '_settimeout') {
            $srv = stream_socket_server('tcp://127.0.0.1:0');
            $addr = stream_socket_get_name($srv, false);
            $sock = stream_socket_client('tcp://' . $addr);
            $peer = stream_socket_accept($srv, 1);
            $ftp->_ftp_control_sock = $sock;
            $ftp->_connected = true;
            $result = $ftp->_settimeout($sock);
            fclose($sock);
            fclose($peer);
            fclose($srv);
        } elseif ($op === '_connect') {
            if ($in['server'] === 'listen') {
                $srv = stream_socket_server('tcp://127.0.0.1:0');
                $port = (int) explode(':', stream_socket_get_name($srv, false))[1];
                $ports_to_norm[] = $port;
                $sock = $ftp->_connect('127.0.0.1', $port);
                $result = is_resource($sock);
                if (is_resource($sock)) {
                    fclose($sock);
                }
                fclose($srv);
            } else {
                $port = wprs_unused_port();
                $ports_to_norm[] = $port;
                $sock = $ftp->_connect('127.0.0.1', $port);
                $result = ($sock !== false);
            }
        } elseif ($op === '_readmsg') {
            if ($in['connected'] ?? false) {
                $srv = stream_socket_server('tcp://127.0.0.1:0');
                $addr = stream_socket_get_name($srv, false);
                $sock = stream_socket_client('tcp://' . $addr);
                $peer = stream_socket_accept($srv, 1);
                if (($in['wire'] ?? '') !== '') {
                    fwrite($peer, $in['wire']);
                }
                fclose($peer);
                $ftp->_ftp_control_sock = $sock;
                $ftp->_connected = true;
                $result = $ftp->_readmsg($in['action'] ?? '_readmsg');
                fclose($sock);
                fclose($srv);
            } else {
                $ftp->_connected = false;
                $result = $ftp->_readmsg($in['action'] ?? '_readmsg');
            }
        } elseif ($op === '_exec') {
            if ($in['ready'] ?? false) {
                $srv = stream_socket_server('tcp://127.0.0.1:0');
                $addr = stream_socket_get_name($srv, false);
                $sock = stream_socket_client('tcp://' . $addr);
                $peer = stream_socket_accept($srv, 1);
                fwrite($peer, $in['wire']);
                $ftp->_ftp_control_sock = $sock;
                $ftp->_connected = true;
                $ftp->_ready = true;
                $result = $ftp->_exec($in['cmd'], $in['action'] ?? '_exec');
                stream_set_blocking($peer, false);
                $peer_received = (string) fread($peer, 4096);
                fclose($sock);
                fclose($peer);
                fclose($srv);
            } else {
                $ftp->_ready = false;
                $result = $ftp->_exec($in['cmd'], $in['action'] ?? '_exec');
            }
        } elseif ($op === '_data_prepare') {
            $ftp->_ready = $in['ready'] ?? false;
            if (!$ftp->_ready || !($in['passive'] ?? true)) {
                $result = $ftp->_data_prepare($mode_arg);
            } else {
                $ctrl_srv = stream_socket_server('tcp://127.0.0.1:0');
                $ctrl_sock = stream_socket_client('tcp://' . stream_socket_get_name($ctrl_srv, false));
                $ctrl_peer = stream_socket_accept($ctrl_srv, 1);
                $ftp->_ftp_control_sock = $ctrl_sock;
                $ftp->_connected = true;
                if (($in['pasv'] ?? '') === 'ok') {
                    $data_srv = stream_socket_server('tcp://127.0.0.1:0');
                    $dport = (int) explode(':', stream_socket_get_name($data_srv, false))[1];
                    $ports_to_norm[] = $dport;
                    fwrite($ctrl_peer, sprintf("227 Entering Passive Mode (127,0,0,1,%d,%d).\r\n", $dport >> 8, $dport & 255));
                    $result = $ftp->_data_prepare($mode_arg);
                    if (is_resource($ftp->_ftp_data_sock)) {
                        fclose($ftp->_ftp_data_sock);
                    }
                    fclose($data_srv);
                } else {
                    fwrite($ctrl_peer, "500 PASV failed\r\n");
                    $result = $ftp->_data_prepare($mode_arg);
                }
                fclose($ctrl_sock);
                fclose($ctrl_peer);
                fclose($ctrl_srv);
            }
        } elseif ($op === '_data_read') {
            if (!($in['passive'] ?? true)) {
                $result = $ftp->_data_read($mode_arg);
            } else {
                $srv = stream_socket_server('tcp://127.0.0.1:0');
                $sock = stream_socket_client('tcp://' . stream_socket_get_name($srv, false));
                $peer = stream_socket_accept($srv, 1);
                fwrite($peer, $in['payload']);
                fclose($peer);
                $ftp->_ftp_data_sock = $sock;
                $result = $ftp->_data_read($mode_arg);
                fclose($sock);
                fclose($srv);
            }
        } elseif ($op === '_data_write' || $op === '_data_write_block') {
            if ($op === '_data_write' && !($in['passive'] ?? true)) {
                $result = $ftp->_data_write($mode_arg, $in['payload']);
            } else {
                $srv = stream_socket_server('tcp://127.0.0.1:0');
                $sock = stream_socket_client('tcp://' . stream_socket_get_name($srv, false));
                $peer = stream_socket_accept($srv, 1);
                $ftp->_ftp_data_sock = $sock;
                if ($op === '_data_write') {
                    $result = $ftp->_data_write($mode_arg, $in['payload']);
                } else {
                    $result = $ftp->_data_write_block($mode_arg, $in['payload']);
                }
                fclose($sock);
                $peer_received = stream_get_contents($peer);
                fclose($peer);
                fclose($srv);
            }
        } elseif ($op === '_data_close') {
            $srv = stream_socket_server('tcp://127.0.0.1:0');
            $sock = stream_socket_client('tcp://' . stream_socket_get_name($srv, false));
            $peer = stream_socket_accept($srv, 1);
            $ftp->_ftp_data_sock = $sock;
            $result = $ftp->_data_close();
            fclose($peer);
            fclose($srv);
        } elseif ($op === '_quit') {
            if ($in['connected'] ?? false) {
                $srv = stream_socket_server('tcp://127.0.0.1:0');
                $sock = stream_socket_client('tcp://' . stream_socket_get_name($srv, false));
                $peer = stream_socket_accept($srv, 1);
                $ftp->_ftp_control_sock = $sock;
                $ftp->_connected = true;
                $ftp->_quit($in['force'] ?? false);
                fclose($peer);
                fclose($srv);
            } else {
                $ftp->_connected = false;
                $ftp->_quit($in['force'] ?? false);
            }
            $result = !$ftp->_connected;
        }
    }
    $out = ob_get_clean();
    $after = time();
    umask($umask);

    foreach ($ports_to_norm as $p) {
        $out = str_replace(':' . $p, ':<PORT>', $out);
        $ftp->_message = preg_replace('/\((127,0,0,1),\d+,\d+\)/', '($1,<HI>,<LO>)', $ftp->_message);
    }
    $out = preg_replace('/socket connect failed \([^\r\n]+\)/', 'socket connect failed (<ERR>)', $out);

    $errors = array_map(static function ($e) use ($before, $after) {
        $e['time'] = is_int($e['time']) && $e['time'] >= $before && $e['time'] <= $after;
        // Normalize OS-specific connect error string to boolean presence
        if ($e['fctname'] === '_connect' && $e['msg'] === 'socket connect failed') {
            $e['desc'] = is_string($e['desc']) && $e['desc'] !== '';
        }
        return $e;
    }, $ftp->_error_array);

    return [
        'result' => $result,
        'output' => $out,
        'code' => $ftp->_code,
        'message' => $ftp->_message,
        'connected' => $ftp->_connected,
        'errors' => $errors,
        'peer_received' => $peer_received,
    ];
}

function wprs_run_sockets($in) {
    $umask = umask();
    $op = $in['op'];
    $before = time();
    ob_start();
    $result = null;
    $peer_received = '';
    $ports_to_norm = [];

    if ($op === '__construct') {
        $args = $in['args'] ?? [];
        $ftp = new ftp_sockets(...$args);
        $result = [
            'port_available' => $ftp->_port_available,
            'passive' => $ftp->_passive,
            'verbose' => $ftp->Verbose,
            'local_echo' => $ftp->LocalEcho,
        ];
    } else {
        $modes = [-1 => FTP_AUTOASCII, 0 => FTP_ASCII, 1 => FTP_BINARY];
        $mode_arg = $modes[$in['mode'] ?? 0] ?? FTP_ASCII;
        $ftp = new ftp_sockets(true, $in['local_echo'] ?? false);
        ob_clean();
        $ftp->_timeout = $in['timeout'] ?? 30;
        if (isset($in['passive'])) {
            $ftp->_passive = $in['passive'];
        }
        if (isset($in['current_type'])) {
            $ftp->_curtype = $modes[$in['current_type']] ?? $in['current_type'];
        }
        if ($op === '_settimeout') {
            $sock = socket_create(AF_INET, SOCK_STREAM, SOL_TCP);
            $result = $ftp->_settimeout($sock);
            socket_close($sock);
        } elseif ($op === '_connect') {
            if ($in['server'] === 'listen') {
                $srv = stream_socket_server('tcp://127.0.0.1:0');
                $port = (int) explode(':', stream_socket_get_name($srv, false))[1];
                $ports_to_norm[] = $port;
                $sock = $ftp->_connect('127.0.0.1', $port);
                $result = ($sock !== false);
                if ($sock !== false) {
                    socket_close($sock);
                }
                fclose($srv);
            } else {
                $port = wprs_unused_port();
                $ports_to_norm[] = $port;
                $sock = $ftp->_connect('127.0.0.1', $port);
                $result = ($sock !== false);
            }
        } elseif ($op === '_readmsg') {
            if ($in['connected'] ?? false) {
                $srv = stream_socket_server('tcp://127.0.0.1:0');
                $port = (int) explode(':', stream_socket_get_name($srv, false))[1];
                $sock = socket_create(AF_INET, SOCK_STREAM, SOL_TCP);
                socket_connect($sock, '127.0.0.1', $port);
                $peer = stream_socket_accept($srv, 1);
                fwrite($peer, $in['wire']);
                fclose($peer);
                $ftp->_ftp_control_sock = $sock;
                $ftp->_connected = true;
                $result = $ftp->_readmsg($in['action'] ?? '_readmsg');
                socket_close($sock);
                fclose($srv);
            } else {
                $ftp->_connected = false;
                $result = $ftp->_readmsg($in['action'] ?? '_readmsg');
            }
        } elseif ($op === '_exec') {
            if ($in['ready'] ?? false) {
                $srv = stream_socket_server('tcp://127.0.0.1:0');
                $port = (int) explode(':', stream_socket_get_name($srv, false))[1];
                $sock = socket_create(AF_INET, SOCK_STREAM, SOL_TCP);
                socket_connect($sock, '127.0.0.1', $port);
                $peer = stream_socket_accept($srv, 1);
                fwrite($peer, $in['wire']);
                $ftp->_ftp_control_sock = $sock;
                $ftp->_connected = true;
                $ftp->_ready = true;
                $result = $ftp->_exec($in['cmd'], $in['action'] ?? '_exec');
                stream_set_blocking($peer, false);
                $peer_received = (string) fread($peer, 4096);
                socket_close($sock);
                fclose($peer);
                fclose($srv);
            } else {
                $ftp->_ready = false;
                $result = $ftp->_exec($in['cmd'], $in['action'] ?? '_exec');
            }
        } elseif ($op === '_data_prepare') {
            $ftp->_ready = $in['ready'] ?? false;
            if (!$ftp->_ready) {
                $result = $ftp->_data_prepare($mode_arg);
            } else {
                $ctrl_srv = stream_socket_server('tcp://127.0.0.1:0');
                $cport = (int) explode(':', stream_socket_get_name($ctrl_srv, false))[1];
                $ctrl_sock = socket_create(AF_INET, SOCK_STREAM, SOL_TCP);
                socket_connect($ctrl_sock, '127.0.0.1', $cport);
                $ctrl_peer = stream_socket_accept($ctrl_srv, 1);
                $ftp->_ftp_control_sock = $ctrl_sock;
                $ftp->_connected = true;
                if ($in['passive'] ?? true) {
                    if (($in['pasv'] ?? '') === 'ok') {
                        $data_srv = stream_socket_server('tcp://127.0.0.1:0');
                        $dport = (int) explode(':', stream_socket_get_name($data_srv, false))[1];
                        $ports_to_norm[] = $dport;
                        fwrite($ctrl_peer, sprintf("227 Entering Passive Mode (127,0,0,1,%d,%d).\r\n", $dport >> 8, $dport & 255));
                        $result = $ftp->_data_prepare($mode_arg);
                        if ($result) {
                            @socket_close($ftp->_ftp_data_sock);
                        }
                        fclose($data_srv);
                    } else {
                        fwrite($ctrl_peer, "500 PASV failed\r\n");
                        $result = $ftp->_data_prepare($mode_arg);
                    }
                } else {
                    fwrite($ctrl_peer, $in['port_reply']);
                    $result = $ftp->_data_prepare($mode_arg);
                    stream_set_blocking($ctrl_peer, false);
                    $peer_received = preg_replace('/PORT 127,0,0,1,\d+,\d+/', 'PORT 127,0,0,1,<HI>,<LO>', (string) fread($ctrl_peer, 4096));
                    if ($result) {
                        @socket_close($ftp->_ftp_data_sock);
                    }
                }
                socket_close($ctrl_sock);
                fclose($ctrl_peer);
                fclose($ctrl_srv);
            }
        } elseif ($op === '_data_read') {
            if ($in['passive'] ?? true) {
                $srv = stream_socket_server('tcp://127.0.0.1:0');
                $port = (int) explode(':', stream_socket_get_name($srv, false))[1];
                $sock = socket_create(AF_INET, SOCK_STREAM, SOL_TCP);
                socket_connect($sock, '127.0.0.1', $port);
                $peer = stream_socket_accept($srv, 1);
                fwrite($peer, $in['payload']);
                fclose($peer);
                $ftp->_ftp_temp_sock = $sock;
                $result = $ftp->_data_read($mode_arg);
                socket_close($sock);
                fclose($srv);
            } else {
                $listener = socket_create(AF_INET, SOCK_STREAM, SOL_TCP);
                socket_bind($listener, '127.0.0.1', 0);
                socket_listen($listener);
                socket_getsockname($listener, $addr, $dport);
                $ports_to_norm[] = $dport;
                $ftp->_ftp_data_sock = $listener;
                $ftp->_datahost = $addr;
                $ftp->_dataport = $dport;
                $peer = stream_socket_client("tcp://127.0.0.1:$dport");
                fwrite($peer, $in['payload']);
                fclose($peer);
                $result = $ftp->_data_read($mode_arg);
                @socket_close($ftp->_ftp_temp_sock);
                socket_close($listener);
            }
        } elseif ($op === '_data_write' || $op === '_data_write_block') {
            if (($in['passive'] ?? true) || $op === '_data_write_block') {
                $srv = stream_socket_server('tcp://127.0.0.1:0');
                $port = (int) explode(':', stream_socket_get_name($srv, false))[1];
                $sock = socket_create(AF_INET, SOCK_STREAM, SOL_TCP);
                socket_connect($sock, '127.0.0.1', $port);
                $peer = stream_socket_accept($srv, 1);
                $ftp->_ftp_temp_sock = $sock;
                if ($op === '_data_write') {
                    $result = $ftp->_data_write($mode_arg, $in['payload']);
                } else {
                    $result = $ftp->_data_write_block($mode_arg, $in['payload']);
                }
                socket_close($sock);
                $peer_received = stream_get_contents($peer);
                fclose($peer);
                fclose($srv);
            } else {
                $listener = socket_create(AF_INET, SOCK_STREAM, SOL_TCP);
                socket_bind($listener, '127.0.0.1', 0);
                socket_listen($listener);
                socket_getsockname($listener, $addr, $dport);
                $ports_to_norm[] = $dport;
                $ftp->_ftp_data_sock = $listener;
                $ftp->_datahost = $addr;
                $ftp->_dataport = $dport;
                $peer = stream_socket_client("tcp://127.0.0.1:$dport");
                $result = $ftp->_data_write($mode_arg, $in['payload']);
                @socket_close($ftp->_ftp_temp_sock);
                socket_close($listener);
                $peer_received = stream_get_contents($peer);
                fclose($peer);
            }
        } elseif ($op === '_data_close') {
            $s1 = socket_create(AF_INET, SOCK_STREAM, SOL_TCP);
            $s2 = socket_create(AF_INET, SOCK_STREAM, SOL_TCP);
            $ftp->_ftp_temp_sock = $s1;
            $ftp->_ftp_data_sock = $s2;
            $result = $ftp->_data_close();
        } elseif ($op === '_quit') {
            if ($in['connected'] ?? false) {
                $s = socket_create(AF_INET, SOCK_STREAM, SOL_TCP);
                $ftp->_ftp_control_sock = $s;
                $ftp->_connected = true;
                $ftp->_quit();
            } else {
                $ftp->_connected = false;
                $ftp->_quit();
            }
            $result = !$ftp->_connected;
        }
    }
    $out = ob_get_clean();
    $after = time();
    umask($umask);

    foreach ($ports_to_norm as $p) {
        $out = str_replace(':' . $p, ':<PORT>', $out);
        $ftp->_message = preg_replace('/\((127,0,0,1),\d+,\d+\)/', '($1,<HI>,<LO>)', $ftp->_message);
    }
    $out = preg_replace('/socket connect failed \([^\r\n]+\)/', 'socket connect failed (<ERR>)', $out);

    $errors = array_map(static function ($e) use ($before, $after) {
        $e['time'] = is_int($e['time']) && $e['time'] >= $before && $e['time'] <= $after;
        if ($e['fctname'] === '_connect' && $e['msg'] === 'socket connect failed') {
            $e['desc'] = is_string($e['desc']) && $e['desc'] !== '';
        }
        return $e;
    }, $ftp->_error_array);

    return [
        'result' => $result,
        'output' => $out,
        'code' => $ftp->_code,
        'message' => $ftp->_message,
        'connected' => $ftp->_connected,
        'errors' => $errors,
        'peer_received' => $peer_received,
    ];
}

$document = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
[$cls, $method] = explode('::', $document['function'], 2);
foreach ($document['cases'] as &$case) {
    if ($cls === 'ftp_base') {
        $case['expected'] = wprs_run_base($method, $case['input']);
    } elseif ($cls === 'ftp_pure') {
        $case['expected'] = wprs_run_pure($case['input']);
    } elseif ($cls === 'ftp_sockets') {
        $case['expected'] = wprs_run_sockets($case['input']);
    } else {
        throw new RuntimeException('Unknown FTP class: ' . $cls);
    }
}
unset($case);
$source_map = [
    'ftp_base' => 'wp-admin/includes/class-ftp.php',
    'ftp_pure' => 'wp-admin/includes/class-ftp-pure.php',
    'ftp_sockets' => 'wp-admin/includes/class-ftp-sockets.php',
];
wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'reference' => $source_map[$cls] . '::' . $document['function'],
    'function' => $document['function'],
    'cases' => $document['cases'],
]);
