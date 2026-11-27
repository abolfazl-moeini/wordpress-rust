<?php
// Offline oracle for the base class. Only the transport methods are scripted.
require_once __DIR__ . '/golden-output.php';
require_once ABSPATH . 'wp-admin/includes/class-ftp.php';

class Wprs_Scripted_Ftp extends ftp_base {
    public $events = [];
    public $replies = [];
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

    public function _exec($command, $action = '_exec') {
        $this->events[] = ['execute', $command, $action];
        return $this->next_reply();
    }

    public function _readmsg($action = '_readmsg') {
        $this->events[] = ['read', $action];
        return $this->next_reply();
    }

    public function _data_prepare() {
        $this->events[] = ['prepare'];
        return $this->script['prepare'] ?? true;
    }

    public function _data_read() {
        $this->events[] = ['data'];
        return $this->script['data'] ?? false;
    }

    public function _data_close() {
        $this->events[] = ['close_data'];
    }

    public function _quit() {
        if ($this->_connected) {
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

$document = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$method = explode('::', $document['function'], 2)[1];
$modes = [-1 => FTP_AUTOASCII, 0 => FTP_ASCII, 1 => FTP_BINARY];
foreach ($document['cases'] as &$case) {
    $in = $case['input'];
    $umask = umask();
    $ftp = new Wprs_Scripted_Ftp($in['port_available'] ?? false);
    umask($umask);
    $ftp->script = $in;
    $ftp->replies = $in['replies'] ?? [];
    $ftp->_connected = $in['connected'] ?? false;
    $ftp->_ready = $in['ready'] ?? false;
    $ftp->_code = $in['code'] ?? 0;
    $ftp->_curtype = $modes[$in['current_type'] ?? ''] ?? null;
    foreach ($in['features'] ?? [] as [$name, $values]) {
        $ftp->_features[$name] = $values;
    }

    $before = time();
    foreach ($in['errors'] ?? [] as $error) {
        $ftp->PushError(...$error);
    }
    $ftp->Verbose = $in['verbose'] ?? true;
    ob_start();
    $results = [];
    foreach ($in['calls'] as $arguments) {
        if (in_array($method, ['SetType', '_settype'], true) && isset($arguments[0])) {
            $arguments[0] = $modes[$arguments[0]] ?? $arguments[0];
        }
        $results[] = $ftp->$method(...$arguments);
    }
    $out = ob_get_clean();
    $after = time();
    $error_time = static function ($error) use ($before, $after) {
        if ($error !== false) {
            $error['time'] = is_int($error['time']) && $error['time'] >= $before && $error['time'] <= $after;
        }
        return $error;
    };
    if ($method === 'PopError') {
        $results = array_map($error_time, $results);
    }
    if ($ftp->replies) {
        throw new RuntimeException('Unused scripted FTP replies');
    }
    $features = [];
    foreach ($ftp->_features as $name => $values) {
        $features[] = [(string) $name, $values];
    }
    $case['expected'] = [
        'results' => $results,
        'events' => $ftp->events,
        'output' => $out,
        'code' => $ftp->_code,
        'message' => $ftp->_message,
        'features' => $features,
        'errors' => array_map($error_time, $ftp->_error_array),
        'passive' => $ftp->_passive,
        'type' => array_search($ftp->_type, $modes, true),
        'current_type' => $ftp->_curtype === null ? null : array_search($ftp->_curtype, $modes, true),
        'timeout' => $ftp->_timeout,
        'connected' => $ftp->_connected,
        'ready' => $ftp->_ready,
    ];
}
unset($case);
wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'reference' => 'wp-admin/includes/class-ftp.php::' . $document['function'],
    'function' => $document['function'],
    'cases' => $document['cases'],
]);
