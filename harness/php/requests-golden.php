<?php
require_once __DIR__ . "/golden-output.php";
// SimplePie classes load through the autoloader this file registers.
require_once ABSPATH . WPINC . '/class-simplepie.php';
require_once ABSPATH . WPINC . '/ID3/getid3.lib.php';
require_once ABSPATH . WPINC . '/ID3/getid3.php';
foreach (['audio.ac3', 'audio.dts', 'audio.flac', 'audio.ogg', 'audio-video.flv', 'tag.id3v1', 'tag.id3v2', 'audio.mp3', 'audio-video.matroska', 'audio-video.riff', 'audio-video.asf', 'audio-video.quicktime'] as $wprs_id3_module) { require_once ABSPATH . WPINC . '/ID3/module.' . $wprs_id3_module . '.php'; }
require_once ABSPATH . WPINC . '/PHPMailer/PHPMailer.php';
require_once ABSPATH . WPINC . '/PHPMailer/Exception.php';
require_once ABSPATH . WPINC . '/PHPMailer/SMTP.php';
require_once ABSPATH . WPINC . '/PHPMailer/DSNConfigurator.php';
require_once ABSPATH . WPINC . '/PHPMailer/POP3.php';
require_once ABSPATH . 'wp-admin/includes/class-pclzip.php';
require_once ABSPATH . WPINC . '/class-IXR.php';
require_once ABSPATH . WPINC . '/php-ai-client/autoload.php';
// Test oracle only. Runs the real pinned classes of wp-includes/Requests/src.
class Wprs_Rq_Stringable { public function __toString(): string { return 'stringable'; } }
class Wprs_Rq_ArrayAccess implements ArrayAccess {
    public function offsetExists($o): bool { return false; }
    public function offsetGet($o): mixed { return null; }
    public function offsetSet($o, $v): void {}
    public function offsetUnset($o): void {}
}
class Wprs_Rq_Traversable implements IteratorAggregate { public function getIterator(): Iterator { return new ArrayIterator([]); } }
class Wprs_Rq_Cb {
    public $tag;
    public function __construct($tag) { $this->tag = $tag; }
    public function __invoke(...$p) { $GLOBALS['wprs_rq_log'][] = [$this->tag, $p]; }
}
function wprs_rq_cb_fn(...$p) { $GLOBALS['wprs_rq_log'][] = ['fn', $p]; }
/** A tagged JSON value decoded to PHP: {hex}, {array}, {obj}, {cb}. */
function wprs_rq_in($v) {
    if (!is_array($v)) { return $v; }
    if (isset($v['hex'])) { return hex2bin($v['hex']); }
    if (array_key_exists('hooks', $v)) { return new \WpOrg\Requests\Hooks(); }
    if (isset($v['cookie'])) {
        $c = $v['cookie'];
        return new \WpOrg\Requests\Cookie(wprs_rq_in($c['name']), wprs_rq_in($c['value']), wprs_rq_in($c['attrs']), [], $c['ref']);
    }
    if (isset($v['dict'])) { return new \WpOrg\Requests\Utility\CaseInsensitiveDictionary(wprs_rq_in($v['dict'])); }
    if (isset($v['cb'])) { return new Wprs_Rq_Cb(wprs_rq_in($v['cb'])); }
    if (array_key_exists('psr_uri', $v)) { return new \WordPress\AiClientDependencies\Nyholm\Psr7\Uri(wprs_rq_in($v['psr_uri'])); }
    if (array_key_exists('psr_stream', $v)) { return \WordPress\AiClientDependencies\Nyholm\Psr7\Stream::create(wprs_rq_in($v['psr_stream'])); }
    if (array_key_exists('ixr_date', $v)) { return new IXR_Date(wprs_rq_in($v['ixr_date'])); }
    if (array_key_exists('ixr_base64', $v)) { return new IXR_Base64(wprs_rq_in($v['ixr_base64'])); }
    if (array_key_exists('sp_val', $v)) {
        [$cls, $a] = $v['sp_val'];
        return new $cls(...array_map('wprs_rq_in', $a));
    }
    if (array_key_exists('ai_enum', $v)) {
        [$cls, $val] = $v['ai_enum'];
        return $cls::from(wprs_rq_in($val));
    }
    if (array_key_exists('ai_mime', $v)) {
        return new \WordPress\AiClient\Files\ValueObjects\MimeType(wprs_rq_in($v['ai_mime']));
    }
    if (array_key_exists('ai_fn_decl', $v)) {
        return new \WordPress\AiClient\Tools\DTO\FunctionDeclaration(...array_map('wprs_rq_in', $v['ai_fn_decl']));
    }
    if (array_key_exists('ai_web_search', $v)) {
        return new \WordPress\AiClient\Tools\DTO\WebSearch(...array_map('wprs_rq_in', $v['ai_web_search']));
    }
    if (array_key_exists('stdclass', $v)) {
        $o = new stdClass();
        foreach ($v['stdclass'] as [$name, $item]) { $o->{wprs_rq_in($name)} = wprs_rq_in($item); }
        return $o;
    }
    if (isset($v['obj'])) {
        return match ($v['obj']) {
            'stringable' => new Wprs_Rq_Stringable(),
            'arrayaccess' => new Wprs_Rq_ArrayAccess(),
            'traversable' => new Wprs_Rq_Traversable(),
            'curlhandle' => curl_init(),
            default => new stdClass(),
        };
    }
    $array = [];
    foreach ($v['array'] as [$key, $item]) { $array[wprs_rq_in($key)] = wprs_rq_in($item); }
    return $array;
}
/** A PHP value in the same tagged form. */
function wprs_rq_out($v) {
    if (is_string($v)) { return ['hex' => bin2hex($v)]; }
    if (is_array($v)) {
        $out = [];
        foreach ($v as $key => $item) { $out[] = [is_string($key) ? ['hex' => bin2hex($key)] : $key, wprs_rq_out($item)]; }
        return ['array' => $out];
    }
    if (is_float($v) && !is_finite($v)) { return ['float' => is_nan($v) ? 'NAN' : ($v < 0 ? '-INF' : 'INF')]; }
    if ($v instanceof \WpOrg\Requests\Response) {
        return wprs_rq_out(['body' => $v->body, 'raw' => $v->raw, 'headers' => $v->headers->getAll(), 'status_code' => $v->status_code, 'protocol_version' => $v->protocol_version,
            'success' => $v->success, 'redirects' => $v->redirects, 'url' => $v->url]);
    }
    if ($v instanceof \WpOrg\Requests\Cookie) { return ['cookie' => wprs_rq_out(wprs_rq_cookie_dump($v))]; }
    if ($v instanceof Wprs_Rq_Cb) { return ['cb' => wprs_rq_out($v->tag)]; }
    if (is_object($v)) { return ['object' => get_class($v)]; }
    return $v;
}
/** Runs $fn; a thrown exception is the case's result. */
function wprs_rq_run(callable $fn) {
    set_error_handler(static fn() => true);
    try {
        return ['ok' => wprs_rq_out($fn())];
    } catch (Throwable $e) {
        // A TypeError from a user function also names the call site: drop it.
        return ['thrown' => [get_class($e), preg_replace('/, called in .*$/s', '', $e->getMessage())]];
    } finally {
        restore_error_handler();
    }
}
/** One PHPMailer program: a fresh object, each op (a method call or a property write), then the object state. */
function wprs_rq_mailer_program(array $spec) {
    $cls = \PHPMailer\PHPMailer\PHPMailer::class;
    (static function () { self::$validator = 'php'; self::$language = []; self::$LE = "\r\n"; })->bindTo(null, $cls)();
    $m = new $cls(wprs_rq_in($spec['exceptions'] ?? null));
    $results = [];
    foreach ($spec['ops'] as $op) {
        if (isset($op['prop'])) {
            $value = wprs_rq_in($op['value']);
            (function () use ($op, $value) { $this->{$op['prop']} = $value; })->call($m);
            $results[] = ['ok' => null];
            continue;
        }
        $a = array_map('wprs_rq_in', $op['a'] ?? []);
        if (empty($op['norm'])) {
            $results[] = wprs_rq_run(Closure::bind(fn() => $this->{$op['m']}(...$a), $m, $cls));
            continue;
        }
        // A random value (unique id, current date): compare its shape, with the unique id masked.
        $anyNorm = true;
        $results[] = wprs_rq_run(function () use ($m, $op, $a, $cls) {
            $v = Closure::bind(fn() => $this->{$op['m']}(...$a), $m, $cls)();
            if ($op['m'] === 'generateId') { return (bool) preg_match('/^[A-Za-z0-9]{30,43}$/D', $v); }
            if ($op['m'] === 'rfcDate') { return (bool) preg_match('/^[A-Z][a-z]{2}, \d{1,2} [A-Z][a-z]{2} \d{4} \d\d:\d\d:\d\d [+-]\d{4}$/D', $v); }
            return wprs_rq_uid_norm($v, (function () { return $this->uniqueid; })->call($m));
        });
    }
    $state = wprs_rq_mailer_state($m, !empty($anyNorm));
    (static function () { self::$validator = 'php'; self::$language = []; self::$LE = "\r\n"; })->bindTo(null, $cls)();
    return ['results' => $results, 'state' => $state];
}
/** `$v` with the mailer's unique id replaced by `UNIQ` in every string. */
function wprs_rq_uid_norm($v, $uid) {
    if ($uid === '' || $uid === null) { return $v; }
    if (is_string($v)) { return str_replace($uid, 'UNIQ', $v); }
    if (is_array($v)) { foreach ($v as $k => $item) { $v[$k] = wprs_rq_uid_norm($item, $uid); } }
    return $v;
}
/** The object's properties (declared, then dynamic) and the static validator/language summary. */
function wprs_rq_mailer_state($m, $norm = false) {
    $cls = \PHPMailer\PHPMailer\PHPMailer::class;
    $state = (function () { return get_object_vars($this); })->call($m);
    if ($norm) {
        $uid = (function () { return $this->uniqueid; })->call($m);
        $state = wprs_rq_uid_norm($state, $uid);
        $state['::uid_ok'] = (bool) preg_match('/^[A-Za-z0-9]{30,43}$/D', (string) $uid);
    }
    $statics = (static function () { return [self::$validator, self::$language]; })->bindTo(null, $cls)();
    $state['::validator'] = $statics[0];
    $state['::language_count'] = count($statics[1]);
    $state['::invalid_address'] = $statics[1]['invalid_address'] ?? null;
    return wprs_rq_out($state);
}
/** A PclZip object: each op is a method call whose arguments are passed by reference; every op reports its result and its arguments afterwards. */
function wprs_rq_pclzip_program(array $spec) {
    $cls = 'PclZip';
    $oldLimit = ini_get('memory_limit');
    if (isset($spec['memory_limit'])) { ini_set('memory_limit', wprs_rq_in($spec['memory_limit'])); }
    $o = new $cls(...array_map('wprs_rq_in', $spec['ctor'] ?? ['']));
    $results = [];
    foreach ($spec['ops'] as $op) {
        $vals = array_map('wprs_rq_in', $op['a'] ?? []);
        $call = Closure::bind(function () use (&$vals, $op) { return $this->{$op['m']}(...$vals); }, $o, $cls);
        $results[] = ['result' => wprs_rq_run($call), 'args' => wprs_rq_out($vals)];
    }
    $state = (function () { return get_object_vars($this); })->call($o);
    $state['::memory_limit'] = ini_get('memory_limit');
    ini_set('memory_limit', $oldLimit);
    return ['results' => $results, 'state' => wprs_rq_out($state)];
}
/** An FLV helper object (AMFStream / AMFReader / AVC SPS reader): each op is a method call, then the object state. */
function wprs_rq_flv_program(array $spec) {
    $bytes = wprs_rq_in($spec['bytes']);
    switch ($spec['kind']) {
        case 'stream': $o = new AMFStream($bytes); break;
        case 'reader': $o = new AMFReader(new AMFStream($bytes)); break;
        default: $o = new AVCSequenceParameterSetReader($bytes); break;
    }
    $results = [];
    foreach ($spec['ops'] as $op) {
        $a = array_map('wprs_rq_in', $op['a'] ?? []);
        $results[] = wprs_rq_run(fn() => $o->{$op['m']}(...$a));
    }
    $state = get_object_vars($o);
    if (isset($state['stream'])) { $state = ['stream' => get_object_vars($state['stream'])]; }
    return ['results' => $results, 'state' => wprs_rq_out($state)];
}
/** A POP3 object: each op (a method call or a property write), then its properties. */
function wprs_rq_pop3_program(array $spec) {
    $cls = \PHPMailer\PHPMailer\POP3::class;
    $o = new $cls();
    $results = [];
    foreach ($spec as $op) {
        if (isset($op['prop'])) {
            $value = wprs_rq_in($op['value']);
            (function () use ($op, $value) { $this->{$op['prop']} = $value; })->call($o);
            $results[] = ['ok' => null];
            continue;
        }
        $a = array_map('wprs_rq_in', $op['a'] ?? []);
        $results[] = wprs_rq_run(Closure::bind(fn() => $this->{$op['m']}(...$a), $o, $cls));
    }
    return ['results' => $results, 'state' => wprs_rq_out((function () { return get_object_vars($this); })->call($o))];
}
/** A DSNConfigurator call on a fresh PHPMailer; `{"mailer_obj": 1}` arguments are that mailer. */
function wprs_rq_dsn_program(array $spec) {
    $cls = \PHPMailer\PHPMailer\DSNConfigurator::class;
    $pm = \PHPMailer\PHPMailer\PHPMailer::class;
    (static function () { self::$validator = 'php'; self::$language = []; })->bindTo(null, $pm)();
    $mailer = new $pm(wprs_rq_in($spec['exceptions'] ?? null));
    $args = array_map(fn($a) => (is_array($a) && array_key_exists('mailer_obj', $a)) ? $mailer : wprs_rq_in($a), $spec['args']);
    $cfg = new $cls();
    $call = $spec['m'] === 'mailer'
        ? static fn() => $cls::mailer(...$args)
        : Closure::bind(fn() => $this->{$spec['m']}(...$args), $cfg, $cls);
    $ret = null;
    $result = wprs_rq_run(function () use ($call, &$ret) { $ret = $call(); return $ret; });
    $obj = $ret instanceof $pm ? $ret : $mailer;
    $state = wprs_rq_mailer_state($obj);
    (static function () { self::$validator = 'php'; self::$language = []; })->bindTo(null, $pm)();
    return ['result' => $result, 'state' => $state];
}
/** One dictionary/headers program: constructor, then each op; reports every result and the final contents. */
function wprs_rq_program(array $in) {
    $cls = $in['headers'] ? \WpOrg\Requests\Response\Headers::class : \WpOrg\Requests\Utility\CaseInsensitiveDictionary::class;
    set_error_handler(static fn() => true);
    try {
        $o = new $cls(wprs_rq_in($in['data']));
    } catch (Throwable $e) {
        restore_error_handler();
        // A TypeError from a user function also names the call site: drop it.
        return ['ctor' => [get_class($e), preg_replace('/, called in .*$/s', '', $e->getMessage())]];
    }
    restore_error_handler();
    $results = [];
    foreach ($in['ops'] as $op) {
        $a = array_map('wprs_rq_in', array_slice($op, 1));
        $results[] = wprs_rq_run(static function () use ($o, $op, $a) {
            switch ($op[0]) {
                case 'set': $o[$a[0]] = $a[1]; return null;
                case 'get': return $o[$a[0]];
                case 'exists': return isset($o[$a[0]]);
                case 'unset': unset($o[$a[0]]); return null;
                case 'getall': return $o->getAll();
                case 'iter': return iterator_to_array($o->getIterator(), true);
                case 'values': return $o->getValues($a[0]);
                case 'flatten': return $o->flatten($a[0]);
            }
        });
    }
    return ['results' => $results, 'all' => wprs_rq_out($o->getAll())];
}
/** A value for an Iri program: {iri: "..."} is an Iri object. */
function wprs_rq_iri_in($v) {
    if (is_array($v) && isset($v['iri'])) { $c = $GLOBALS['wprs_rq_iri_class'] ?? \WpOrg\Requests\Iri::class; return new $c($v['iri']); }
    return wprs_rq_in($v);
}
/** The Iri's seven properties (not its normalization table). */
function wprs_rq_iri_dump($o) {
    $props = (function () { return get_object_vars($this); })->call($o);
    unset($props['normalization']);
    return $props;
}
/** One Iri program: constructor, then each op, then the final properties. */
function wprs_rq_iri_program(array $in) {
    $GLOBALS['wprs_rq_iri_class'] = !empty($in['sp']) ? \SimplePie\IRI::class : \WpOrg\Requests\Iri::class;
    $cls = $GLOBALS['wprs_rq_iri_class'];
    set_error_handler(static fn() => true);
    try {
        $o = new $cls(wprs_rq_in($in['ctor']));
    } catch (Throwable $e) {
        restore_error_handler();
        return ['ctor' => [get_class($e), preg_replace('/, called in .*$/s', '', $e->getMessage())]];
    }
    restore_error_handler();
    $call = static fn(string $method, array $args) => (function () use ($method, $args) { return $this->$method(...$args); })->call($o);
    $results = [];
    foreach ($in['ops'] as $op) {
        $a = array_map('wprs_rq_iri_in', array_slice($op, 1));
        $results[] = wprs_rq_run(static function () use ($o, $op, $a, $call, $cls) {
            switch ($op[0]) {
                case 'get': $n = $a[0]; return $o->$n;
                case 'set': $n = $a[0]; $o->$n = $a[1]; return wprs_rq_iri_dump($o);
                case 'isset': $n = $a[0]; return isset($o->$n);
                case 'unset': $n = $a[0]; unset($o->$n); return wprs_rq_iri_dump($o);
                case 'tostring': return (string) $o;
                case 'valid': return $o->is_valid();
                case 'wakeup': return unserialize(serialize($o));
                case 'pct': return $call('remove_iunreserved_percent_encoded', [[0 => $a[0]]]);
                case 'absolutize':
                    $r = $cls::absolutize($a[0], $a[1]);
                    return false === $r ? false : ['props' => wprs_rq_iri_dump($r), 'iri' => $r->iri];
                case 'call':
                    $method = $op[1] === null ? '' : $a[0];
                    $r = $call($op[1], array_slice($a, 1));
                    return in_array($op[1], ['scheme_normalization'], true) || str_starts_with($op[1], 'set_') ? ['ret' => $r, 'props' => wprs_rq_iri_dump($o)] : $r;
            }
        });
    }
    return ['results' => $results, 'all' => wprs_rq_out(wprs_rq_iri_dump($o))];
}
/** Hooks / Auth\Basic / Proxy\Http program: an object plus a Hooks registry, then each op. */
function wprs_rq_obj_program(array $in) {
    $GLOBALS['wprs_rq_log'] = [];
    $hooks = new \WpOrg\Requests\Hooks();
    $obj = null;
    set_error_handler(static fn() => true);
    try {
        if ('basic' === $in['kind']) { $obj = new \WpOrg\Requests\Auth\Basic(wprs_rq_in($in['ctor'])); }
        elseif ('proxy' === $in['kind']) { $obj = new \WpOrg\Requests\Proxy\Http(wprs_rq_in($in['ctor'])); }
    } catch (Throwable $e) {
        restore_error_handler();
        return ['ctor' => [get_class($e), $e->getMessage()]];
    }
    restore_error_handler();
    $results = [];
    foreach ($in['ops'] as $op) {
        $a = array_map('wprs_rq_in', array_slice($op, 1));
        $results[] = wprs_rq_run(static function () use ($hooks, $obj, $op, $a) {
            $before = count($GLOBALS['wprs_rq_log']);
            switch ($op[0]) {
                case 'register': $hooks->register($a[0], $a[1], $a[2]); return null;
                case 'dispatch':
                    $r = $hooks->dispatch($a[0], $a[1]);
                    return ['ret' => $r, 'log' => array_slice($GLOBALS['wprs_rq_log'], $before)];
                case 'wakeup': return unserialize(serialize($hooks));
                case 'attach': $obj->register($hooks); return null;
                case 'header': $out = $a[0]; $obj->fsockopen_header($out); return $out;
                case 'socket': $out = $a[0]; $obj->fsockopen_remote_socket($out); return $out;
                case 'hostpath': $out = $a[0]; $obj->fsockopen_remote_host_path($out, $a[1]); return $out;
                case 'auth': return $obj instanceof \WpOrg\Requests\Auth\Basic ? $obj->getAuthString() : $obj->get_auth_string();
            }
        });
    }
    $hooks_dump = (function () { return $this->hooks; })->call($hooks);
    $props = null === $obj ? null : (array) $obj;
    return ['results' => $results, 'hooks' => wprs_rq_out($hooks_dump), 'obj' => wprs_rq_out($props)];
}
class Wprs_Rq_Caller {
    public static function ia(...$a) { return \WpOrg\Requests\Exception\InvalidArgument::create($a[0], $a[1], $a[2], gettype($a[3])); }
    public static function ac(...$a) { return \WpOrg\Requests\Exception\ArgumentCount::create(...$a); }
}
/** An Exception object as the oracle dumps it. */
function wprs_rq_exc_dump(Throwable $e) {
    return ['class' => get_class($e), 'message' => $e->getMessage(), 'code' => $e->getCode(), 'type' => method_exists($e, 'getType') ? $e->getType() : null,
        'data' => method_exists($e, 'getData') ? $e->getData() : null, 'reason' => method_exists($e, 'getReason') ? $e->getReason() : null];
}
/** A value that may be a Response ({response: status_code}) or a plain value. */
function wprs_rq_resp_in($v) {
    if (is_array($v) && array_key_exists('response', $v)) {
        $r = new \WpOrg\Requests\Response();
        $r->status_code = wprs_rq_in($v['response']);
        return $r;
    }
    return wprs_rq_in($v);
}
/** One exception / create / Response program. */
function wprs_rq_misc_program(array $in) {
    set_error_handler(static fn() => true);
    try {
        if (isset($in['exc'])) {
            $e = $in['exc'];
            $args = array_map('wprs_rq_resp_in', $e['args']);
            $class = match ($e['kind']) {
                'exception' => \WpOrg\Requests\Exception::class,
                'curl' => \WpOrg\Requests\Exception\Transport\Curl::class,
                'Http' => \WpOrg\Requests\Exception\Http::class,
                default => '\\WpOrg\\Requests\\Exception\\Http\\' . $e['kind'],
            };
            return ['ok' => wprs_rq_out(wprs_rq_exc_dump(new $class(...$args)))];
        }
        if (isset($in['get_class'])) {
            return ['ok' => wprs_rq_out(\WpOrg\Requests\Exception\Http::get_class(wprs_rq_in($in['get_class'])))];
        }
        if (isset($in['create'])) {
            $a = array_map('wprs_rq_in', $in['args']);
            $e = 'ia' === $in['create'] ? Wprs_Rq_Caller::ia(...$a) : Wprs_Rq_Caller::ac(...$a);
            return ['ok' => wprs_rq_out(['class' => get_class($e), 'message' => $e->getMessage(), 'type' => $e instanceof \WpOrg\Requests\Exception ? $e->getType() : null])];
        }
        $r = new \WpOrg\Requests\Response();
        foreach ($in['response'] as $k => $v) { $r->$k = wprs_rq_in($v); }
        $results = [];
        foreach ($in['ops'] as $op) {
            $a = array_map('wprs_rq_in', array_slice($op, 1));
            $results[] = wprs_rq_run(static function () use ($r, $op, $a) {
                switch ($op[0]) {
                    case 'is_redirect': return $r->is_redirect();
                    case 'throw': $r->throw_for_status(...$a); return null;
                    case 'decode': return $r->decode_body(...$a);
                    case 'construct': $n = new \WpOrg\Requests\Response(); return ['headers' => get_class($n->headers), 'cookies' => get_class($n->cookies), 'body' => $n->body, 'status' => $n->status_code, 'redirects' => $n->redirects];
                }
            });
        }
        return ['results' => $results];
    } finally {
        restore_error_handler();
    }
}
/** A Cookie as the oracle dumps it. */
function wprs_rq_cookie_dump($c) {
    return ['name' => $c->name, 'value' => $c->value,
        'attributes' => $c->attributes instanceof \ArrayAccess ? $c->attributes->getAll() : $c->attributes,
        'persistent' => $c->flags['persistent'] ?? null, 'host-only' => $c->flags['host-only'] ?? null, 'reference_time' => abs($c->reference_time - time()) < 10 ? 'now' : $c->reference_time];
}
/** A Cookie program: construct / parse / parse_from_headers, then each op. */
function wprs_rq_cookie_program(array $in) {
    set_error_handler(static fn() => true);
    try {
        if (isset($in['pfh'])) {
            $h = new \WpOrg\Requests\Response\Headers();
            foreach ($in['pfh']['headers'] as [$n, $v]) { $h[wprs_rq_in($n)] = wprs_rq_in($v); }
            $origin = wprs_rq_iri_in($in['pfh']['origin']);
            $cookies = \WpOrg\Requests\Cookie::parse_from_headers($h, $origin, wprs_rq_in($in['pfh']['time']));
            return ['ok' => wprs_rq_out(array_map('wprs_rq_cookie_dump', $cookies))];
        }
        $cookie = isset($in['parse'])
            ? \WpOrg\Requests\Cookie::parse(...array_map('wprs_rq_in', $in['parse']))
            : new \WpOrg\Requests\Cookie(...array_map('wprs_rq_in', $in['args']));
    } catch (Throwable $e) {
        return ['ctor' => [get_class($e), $e->getMessage()]];
    } finally {
        restore_error_handler();
    }
    $results = [];
    foreach ($in['ops'] ?? [] as $op) {
        $a = array_map('wprs_rq_iri_in', array_slice($op, 1));
        $results[] = wprs_rq_run(static function () use ($cookie, $op, $a) {
            switch ($op[0]) {
                case 'str': return (string) $cookie;
                case 'expired': return $cookie->is_expired();
                case 'domain': return $cookie->domain_matches($a[0]);
                case 'path': return $cookie->path_matches($a[0]);
                case 'uri': return $cookie->uri_matches($a[0]);
                case 'normalize': return $cookie->normalize();
                case 'normalize_attribute': return (function () use ($a) { return $this->normalize_attribute($a[0], $a[1]); })->call($cookie);
                case 'header': return $cookie->format_for_header();
                case 'set_cookie': return $cookie->format_for_set_cookie();
            }
        });
    }
    return ['cookie' => wprs_rq_out(wprs_rq_cookie_dump($cookie)), 'results' => $results];
}
/** A Jar program: constructor, then each op, then the cookies and the registered hooks. */
function wprs_rq_jar_program(array $in) {
    set_error_handler(static fn() => true);
    try {
        $jar = new \WpOrg\Requests\Cookie\Jar(wprs_rq_in($in['jar']));
    } catch (Throwable $e) {
        restore_error_handler();
        return ['ctor' => [get_class($e), $e->getMessage()]];
    }
    restore_error_handler();
    $hooks = new \WpOrg\Requests\Hooks();
    $results = [];
    foreach ($in['ops'] as $op) {
        $a = array_map('wprs_rq_iri_in', array_slice($op, 1));
        $results[] = wprs_rq_run(static function () use ($jar, $hooks, $op, $a) {
            switch ($op[0]) {
                case 'set': $jar[$a[0]] = $a[1]; return null;
                case 'get': return $jar[$a[0]];
                case 'exists': return isset($jar[$a[0]]);
                case 'unset': unset($jar[$a[0]]); return null;
                case 'iter': return iterator_to_array($jar->getIterator(), true);
                case 'normalize': return $jar->normalize_cookie($a[0], $a[1]);
                case 'register': $jar->register($hooks); return null;
                case 'before_request':
                    $headers = $a[1]; $data = []; $type = 'GET'; $options = [];
                    $jar->before_request($a[0], $headers, $data, $type, $options);
                    return $headers;
                case 'redirect':
                    $r = new \WpOrg\Requests\Response();
                    $r->url = $a[0];
                    foreach ($a[1] as [$n, $v]) { $r->headers[$n] = $v; }
                    $jar->before_redirect_check($r);
                    return null;
            }
        });
    }
    $held = (function () { return $this->cookies; })->call($jar);
    $hooks_dump = (function () { return $this->hooks; })->call($hooks);
    return ['results' => $results, 'jar' => wprs_rq_out($held), 'hooks' => wprs_rq_out($hooks_dump)];
}
/** A Session program: constructor, then each op, then the session's properties. */
function wprs_rq_session_program(array $in) {
    set_error_handler(static fn() => true);
    try {
        $s = new \WpOrg\Requests\Session(...array_map('wprs_rq_in', $in['session']));
    } catch (Throwable $e) {
        restore_error_handler();
        return ['ctor' => [get_class($e), $e->getMessage()]];
    }
    restore_error_handler();
    $results = [];
    foreach ($in['ops'] as $op) {
        $a = array_map('wprs_rq_in', array_slice($op, 1));
        $results[] = wprs_rq_run(static function () use ($s, $op, $a) {
            switch ($op[0]) {
                case 'get': $n = $a[0]; return $s->$n;
                case 'set': $n = $a[0]; $s->$n = $a[1]; return null;
                case 'isset': $n = $a[0]; return isset($s->$n);
                case 'unset': $n = $a[0]; unset($s->$n); return null;
                case 'wakeup': return unserialize(serialize($s));
                case 'merge': return (function () use ($a) { return $this->merge_request($a[0], $a[1]); })->call($s);
            }
        });
    }
    return ['results' => $results, 'session' => wprs_rq_out(['url' => $s->url, 'headers' => $s->headers, 'data' => $s->data, 'options' => $s->options])];
}
/** A FilteredIterator program: constructor, then each op. */
function wprs_rq_filtered_program(array $in) {
    set_error_handler(static fn() => true);
    try {
        $it = new \WpOrg\Requests\Utility\FilteredIterator(...array_map('wprs_rq_in', $in['filtered']));
    } catch (Throwable $e) {
        restore_error_handler();
        return ['ctor' => [get_class($e), preg_replace('/, called in .*$/s', '', $e->getMessage())]];
    }
    restore_error_handler();
    $results = [];
    foreach ($in['ops'] as $op) {
        $results[] = wprs_rq_run(static function () use ($it, $op) {
            $GLOBALS['wprs_rq_log'] = [];
            switch ($op[0]) {
                case 'collect': return iterator_to_array($it);
                case 'wakeup': $it->__wakeup(); return null;
                case 'unserialize': $it->unserialize('x'); return null;
                case 'native': $it->__unserialize([]); return null;
            }
        });
    }
    return ['results' => $results, 'after' => wprs_rq_out(iterator_to_array($it))];
}
/** A SimplePie HTTP response with fixed headers (lower-case name => line) and body, for the content sniffer. */
class Wprs_Sp_Response implements \SimplePie\HTTP\Response {
    private array $headers;
    private string $body;
    public function __construct(array $headers, string $body) { $this->headers = $headers; $this->body = $body; }
    public function get_permanent_uri(): string { return ''; }
    public function get_final_requested_uri(): string { return ''; }
    public function get_status_code(): int { return 200; }
    public function get_headers(): array { return array_map(static fn($v) => [$v], $this->headers); }
    public function has_header(string $name): bool { return array_key_exists($name, $this->headers); }
    public function get_header(string $name): array { return array_key_exists($name, $this->headers) ? [$this->headers[$name]] : []; }
    public function with_header(string $name, $value) { return $this; }
    public function get_header_line(string $name): string { return $this->headers[$name] ?? ''; }
    public function get_body_content(): string { return $this->body; }
}
/** An IXR object graph in tagged form (IXR objects with their properties, other objects by class and variables). */
function wprs_ixr_dump($v) {
    if (is_object($v)) {
        $class = get_class($v);
        if (in_array($class, ['IXR_Value', 'IXR_Date', 'IXR_Base64', 'IXR_Error', 'IXR_Request'], true)) {
            return ['ixr' => $class, 'props' => wprs_ixr_dump(get_object_vars($v))];
        }
        return ['object' => $class, 'vars' => wprs_ixr_dump(get_object_vars($v))];
    }
    if (is_array($v)) {
        $out = [];
        foreach ($v as $k => $x) { $out[] = [is_string($k) ? ['hex' => bin2hex($k)] : $k, wprs_ixr_dump($x)]; }
        return ['array' => $out];
    }
    return wprs_rq_out($v);
}
/** One program over a Nyholm PSR-7 Request or Response: constructor, then each op; a returned message replaces the current one. */
function wprs_rq_psr7_program(array $in) {
    $ns = 'WordPress\\AiClientDependencies\\Nyholm\\Psr7\\';
    $cls = $ns . $in['class'];
    $streamIface = 'WordPress\\AiClientDependencies\\Psr\\Http\\Message\\StreamInterface';
    $uriIface = 'WordPress\\AiClientDependencies\\Psr\\Http\\Message\\UriInterface';
    set_error_handler(static fn() => true);
    try {
        $o = new $cls(...array_map('wprs_rq_in', $in['ctor'] ?? []));
    } catch (Throwable $e) {
        restore_error_handler();
        return ['ctor' => [get_class($e), preg_replace('/, called in .*$/s', '', $e->getMessage())]];
    }
    restore_error_handler();
    $dump = static fn($m) => wprs_rq_out((function () {
        $out = ['headers' => $this->headers, 'headerNames' => $this->headerNames, 'protocol' => $this->protocol,
                'stream' => $this->stream === null ? null : (string) $this->stream];
        if ($this instanceof \WordPress\AiClientDependencies\Psr\Http\Message\RequestInterface) {
            $out['method'] = $this->method;
            $out['requestTarget'] = $this->requestTarget;
            $out['uri'] = (string) $this->uri;
        } else {
            $out['reasonPhrase'] = $this->reasonPhrase;
            $out['statusCode'] = $this->statusCode;
        }
        return $out;
    })->call($m));
    $results = [];
    foreach ($in['ops'] as $op) {
        $method = $op[0];
        $a = [];
        foreach (array_slice($op, 1) as $arg) {
            if (is_array($arg) && isset($arg['psr_current'])) {
                $a[] = $arg['psr_current'] === 'uri' ? $o->getUri() : $o->getBody();
            } else {
                $a[] = wprs_rq_in($arg);
            }
        }
        set_error_handler(static fn() => true);
        try {
            $r = (function () use ($method, $a) { return $this->$method(...$a); })->call($o);
            if ($r instanceof $cls) {
                $same = $r === $o;
                $o = $r;
                $results[] = ['msg' => ['same' => $same, 'dump' => $dump($r)]];
            } elseif ($r instanceof $streamIface) {
                $results[] = ['stream' => wprs_rq_out((string) $r)];
            } elseif ($r instanceof $uriIface) {
                $results[] = ['uri' => wprs_rq_out((string) $r)];
            } else {
                $results[] = ['ok' => wprs_rq_out($r)];
            }
        } catch (Throwable $e) {
            $results[] = ['thrown' => [get_class($e), preg_replace('/, called in .*$/s', '', $e->getMessage())]];
        } finally {
            restore_error_handler();
        }
    }
    return ['results' => $results, 'props' => $dump($o)];
}
/** Helper: create a fresh temp dir and populate initial files. */
function wprs_psr7_tmp_init(array $files): string {
    $dir = sys_get_temp_dir() . '/wprs_psr7_' . bin2hex(random_bytes(8));
    mkdir($dir, 0700, true);
    foreach ($files as $rel => $content) {
        $path = $dir . '/' . $rel;
        $parent = dirname($path);
        if (!is_dir($parent)) { mkdir($parent, 0700, true); }
        file_put_contents($path, wprs_rq_in($content));
    }
    return $dir;
}
function wprs_psr7_tmp_cleanup(string $dir): void {
    if (!is_dir($dir)) { return; }
    foreach (scandir($dir) as $entry) {
        if ($entry === '.' || $entry === '..') { continue; }
        $p = $dir . '/' . $entry;
        if (is_dir($p)) { wprs_psr7_tmp_cleanup($p); } else { @unlink($p); }
    }
    @rmdir($dir);
}
function wprs_psr7_arg($arg, ?string $tmpDir = null) {
    if (is_array($arg) && array_key_exists('tmp_path', $arg)) {
        return $tmpDir . '/' . $arg['tmp_path'];
    }
    if (is_array($arg) && array_key_exists('psr_res', $arg)) {
        $spec = $arg['psr_res'];
        if ($spec['kind'] === 'mem') {
            $fp = fopen('php://memory', 'r+');
            $data = wprs_rq_in($spec['data']);
            if ($data !== '') { fwrite($fp, $data); fseek($fp, 0); }
            return $fp;
        }
        if ($spec['kind'] === 'file') {
            return fopen($tmpDir . '/' . $spec['file'], $spec['mode']);
        }
    }
    return wprs_rq_in($arg);
}
/** One program over a Nyholm PSR-7 ServerRequest. */
function wprs_rq_psr7_server_program(array $in) {
    $cls = 'WordPress\\AiClientDependencies\\Nyholm\\Psr7\\ServerRequest';
    set_error_handler(static fn() => true);
    try {
        $o = new $cls(...array_map('wprs_rq_in', $in['ctor'] ?? []));
    } catch (Throwable $e) {
        restore_error_handler();
        return ['ctor' => [get_class($e), preg_replace('/, called in .*$/s', '', $e->getMessage())]];
    }
    restore_error_handler();
    $dump = static fn($m) => wprs_rq_out((function () {
        return [
            'headers' => $this->headers,
            'headerNames' => $this->headerNames,
            'protocol' => $this->protocol,
            'stream' => $this->stream === null ? null : (string) $this->stream,
            'method' => $this->method,
            'requestTarget' => $this->requestTarget,
            'uri' => (string) $this->uri,
            'attributes' => $this->attributes,
            'cookieParams' => $this->cookieParams,
            'parsedBody' => $this->parsedBody,
            'queryParams' => $this->queryParams,
            'serverParams' => $this->serverParams,
            'uploadedFiles' => $this->uploadedFiles,
        ];
    })->call($m));
    $results = [];
    foreach ($in['ops'] as $op) {
        $method = $op[0];
        $a = array_map('wprs_rq_in', array_slice($op, 1));
        set_error_handler(static fn() => true);
        try {
            $r = $o->$method(...$a);
            if ($r instanceof $cls) {
                $same = $r === $o;
                $o = $r;
                $results[] = ['msg' => ['same' => $same, 'dump' => $dump($r)]];
            } else {
                $results[] = ['ok' => wprs_rq_out($r)];
            }
        } catch (Throwable $e) {
            $results[] = ['thrown' => [get_class($e), preg_replace('/, called in .*$/s', '', $e->getMessage())]];
        } finally {
            restore_error_handler();
        }
    }
    return ['results' => $results, 'props' => $dump($o)];
}
/** One program over a Nyholm PSR-7 Stream (+ StreamTrait + openZvalStream). */
function wprs_rq_psr7_stream_program(array $in) {
    $cls = 'WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Stream';
    $tmpDir = isset($in['files']) ? wprs_psr7_tmp_init($in['files']) : null;
    $cleanup = static function () use ($tmpDir) { if ($tmpDir !== null) { wprs_psr7_tmp_cleanup($tmpDir); } };
    $mode = $in['mode'] ?? 'create';
    $ctorArgs = array_map(static fn($a) => wprs_psr7_arg($a, $tmpDir), $in['ctor'] ?? []);
    set_error_handler(static fn() => true);
    try {
        if ($mode === 'new') {
            $o = new $cls(...$ctorArgs);
        } elseif ($mode === 'zval') {
            $res = (static fn($b) => $cls::openZvalStream($b))->bindTo(null, $cls)($ctorArgs[0]);
            $o = new $cls($res);
        } elseif ($mode === 'file') {
            $fp = fopen($tmpDir . '/' . $in['file'], $in['fmode']);
            $o = new $cls($fp);
        } else {
            $o = $cls::create(...$ctorArgs);
        }
    } catch (Throwable $e) {
        restore_error_handler();
        $cleanup();
        return ['ctor' => [get_class($e), preg_replace('/, called in .*$/s', '', $e->getMessage())]];
    }
    restore_error_handler();
    $dump = static fn($s) => wprs_rq_out((function () {
        $attached = isset($this->stream);
        return [
            'attached' => $attached,
            'seekable' => $this->seekable,
            'readable' => $this->readable,
            'writable' => $this->writable,
            'size' => $this->size,
            'eof' => !$attached || feof($this->stream),
            'pos' => $attached ? ftell($this->stream) : null,
        ];
    })->call($s));
    $results = [];
    foreach ($in['ops'] as $op) {
        $method = $op[0];
        $a = [];
        foreach (array_slice($op, 1) as $arg) {
            if (is_array($arg) && isset($arg['psr_current'])) {
                $a[] = $o;
            } else {
                $a[] = wprs_psr7_arg($arg, $tmpDir);
            }
        }
        set_error_handler(static fn() => true);
        try {
            if ($method === 'create_check') {
                $r = $cls::create(...$a);
                $results[] = ['same' => $r === $o, 'dump' => $dump($r)];
            } elseif ($method === 'ftruncate') {
                $res = (function () { return $this->stream ?? null; })->call($o);
                $ok = is_resource($res) ? ftruncate($res, $a[0]) : false;
                $results[] = ['ok' => wprs_rq_out($ok)];
            } elseif ($method === 'set_blocking') {
                $res = (function () { return $this->stream ?? null; })->call($o);
                $ok = is_resource($res) ? stream_set_blocking($res, (bool) $a[0]) : false;
                $results[] = ['ok' => wprs_rq_out($ok)];
            } elseif ($method === 'fstat_size') {
                $res = (function () { return $this->stream ?? null; })->call($o);
                $st = is_resource($res) ? fstat($res) : null;
                $results[] = ['ok' => wprs_rq_out($st === null ? null : $st['size'])];
            } else {
                $r = (function () use ($method, $a) { return $this->$method(...$a); })->call($o);
                if (is_resource($r)) {
                    fclose($r);
                    $results[] = ['res' => true];
                } else {
                    $results[] = ['ok' => wprs_rq_out($r)];
                }
            }
        } catch (Throwable $e) {
            $results[] = ['thrown' => [get_class($e), preg_replace('/, called in .*$/s', '', $e->getMessage())]];
        } finally {
            restore_error_handler();
        }
    }
    $out = ['results' => $results, 'props' => $dump($o)];
    $o->close();
    $cleanup();
    return $out;
}
/** One program over a Nyholm PSR-7 UploadedFile. */
function wprs_rq_psr7_upload_program(array $in) {
    $cls = 'WordPress\\AiClientDependencies\\Nyholm\\Psr7\\UploadedFile';
    $tmpDir = wprs_psr7_tmp_init($in['files'] ?? []);
    $ctorArgs = array_map(static fn($a) => wprs_psr7_arg($a, $tmpDir), $in['ctor'] ?? []);
    set_error_handler(static fn() => true);
    try {
        $o = new $cls(...$ctorArgs);
    } catch (Throwable $e) {
        restore_error_handler();
        wprs_psr7_tmp_cleanup($tmpDir);
        return ['ctor' => [get_class($e), preg_replace('/, called in .*$/s', '', $e->getMessage())]];
    }
    restore_error_handler();
    $dump = static fn($u) => wprs_rq_out((function () {
        return [
            'error' => $this->error,
            'size' => $this->size,
            'moved' => $this->moved,
            'hasFile' => $this->file !== null,
            'hasStream' => $this->stream !== null,
            'clientFilename' => $this->clientFilename,
            'clientMediaType' => $this->clientMediaType,
        ];
    })->call($u));
    $results = [];
    foreach ($in['ops'] as $op) {
        $method = $op[0];
        $a = array_map(static fn($arg) => wprs_psr7_arg($arg, $tmpDir), array_slice($op, 1));
        set_error_handler(static fn() => true);
        try {
            $r = (function () use ($method, $a) { return $this->$method(...$a); })->call($o);
            if ($r instanceof \WordPress\AiClientDependencies\Psr\Http\Message\StreamInterface) {
                $results[] = ['stream' => wprs_rq_out((string) $r)];
            } else {
                $results[] = ['ok' => wprs_rq_out($r)];
            }
        } catch (Throwable $e) {
            $results[] = ['thrown' => [get_class($e), preg_replace('/, called in .*$/s', '', $e->getMessage())]];
        } finally {
            restore_error_handler();
        }
    }
    $watch = [];
    foreach ($in['watch'] ?? [] as $rel) {
        $p = $tmpDir . '/' . $rel;
        $watch[$rel] = file_exists($p) ? wprs_rq_out(file_get_contents($p)) : null;
    }
    $out = ['results' => $results, 'props' => $dump($o), 'watch' => $watch];
    wprs_psr7_tmp_cleanup($tmpDir);
    return $out;
}
/** One program over Nyholm PSR-7 Factory\Psr17Factory. */
function wprs_rq_psr7_factory_program(array $in) {
    $factory = new \WordPress\AiClientDependencies\Nyholm\Psr7\Factory\Psr17Factory();
    $tmpDir = wprs_psr7_tmp_init($in['files'] ?? []);
    $results = [];
    foreach ($in['ops'] as $op) {
        $method = $op[0];
        $a = array_map(static fn($arg) => wprs_psr7_arg($arg, $tmpDir), array_slice($op, 1));
        error_clear_last();
        try {
            $r = $factory->$method(...$a);
            if ($r instanceof \WordPress\AiClientDependencies\Nyholm\Psr7\ServerRequest) {
                $results[] = ['server' => wprs_rq_out([
                    'method' => $r->getMethod(),
                    'uri' => (string) $r->getUri(),
                    'headers' => $r->getHeaders(),
                    'serverParams' => $r->getServerParams(),
                    'queryParams' => $r->getQueryParams(),
                ])];
            } elseif ($r instanceof \WordPress\AiClientDependencies\Nyholm\Psr7\Request) {
                $results[] = ['request' => wprs_rq_out([
                    'method' => $r->getMethod(),
                    'uri' => (string) $r->getUri(),
                    'headers' => $r->getHeaders(),
                ])];
            } elseif ($r instanceof \WordPress\AiClientDependencies\Nyholm\Psr7\Response) {
                $results[] = ['response' => wprs_rq_out([
                    'statusCode' => $r->getStatusCode(),
                    'reasonPhrase' => $r->getReasonPhrase(),
                    'protocol' => $r->getProtocolVersion(),
                ])];
            } elseif ($r instanceof \WordPress\AiClientDependencies\Nyholm\Psr7\Stream) {
                $out = [
                    'readable' => $r->isReadable(),
                    'writable' => $r->isWritable(),
                    'seekable' => $r->isSeekable(),
                    'size' => $r->getSize(),
                    'content' => $r->isReadable() ? (string) $r : null,
                ];
                $r->close();
                $results[] = ['stream' => wprs_rq_out($out)];
            } elseif ($r instanceof \WordPress\AiClientDependencies\Nyholm\Psr7\UploadedFile) {
                $results[] = ['upload' => wprs_rq_out([
                    'size' => $r->getSize(),
                    'error' => $r->getError(),
                    'clientFilename' => $r->getClientFilename(),
                    'clientMediaType' => $r->getClientMediaType(),
                    'content' => $r->getError() === UPLOAD_ERR_OK ? (string) $r->getStream() : null,
                ])];
            } elseif ($r instanceof \WordPress\AiClientDependencies\Nyholm\Psr7\Uri) {
                $results[] = ['uri' => wprs_rq_out((string) $r)];
            } else {
                $results[] = ['ok' => wprs_rq_out($r)];
            }
        } catch (Throwable $e) {
            $results[] = ['thrown' => [get_class($e), preg_replace('/, called in .*$/s', '', $e->getMessage())]];
        }
    }
    wprs_psr7_tmp_cleanup($tmpDir);
    return ['results' => $results];
}
/** One program over php-ai-client AbstractEnum and its 14 concrete subclasses. */
function wprs_rq_ai_enum_program(array $in) {
    $cls = $in['class'];
    $abstract = 'WordPress\\AiClient\\Common\\AbstractEnum';
    (static function () use ($abstract) { $abstract::$instances = []; })->bindTo(null, $abstract)();
    $dumpEnum = static fn($e) => ['enum' => wprs_rq_out(['class' => get_class($e), 'name' => $e->name, 'value' => $e->value])];
    $outVal = static function ($v) use ($abstract, $dumpEnum) {
        if ($v instanceof $abstract) { return $dumpEnum($v); }
        if (is_array($v) && isset($v[0]) && $v[0] instanceof $abstract) {
            return ['enums' => array_map($dumpEnum, $v)];
        }
        return ['ok' => wprs_rq_out($v)];
    };
    $o = null;
    if (isset($in['init'])) {
        $init = $in['init'];
        set_error_handler(static fn() => true);
        try {
            if ($init[0] === 'from') {
                $o = $cls::from(wprs_rq_in($init[1]));
            } elseif ($init[0] === 'callStatic') {
                $m = wprs_rq_in($init[1]);
                $o = $cls::$m();
            } elseif ($init[0] === 'construct') {
                $v = wprs_rq_in($init[1]);
                $n = wprs_rq_in($init[2]);
                $o = (static fn() => new $cls($v, $n))->bindTo(null, $abstract)();
            }
        } catch (Throwable $e) {
            restore_error_handler();
            return ['init' => [get_class($e), preg_replace('/, called in .*$/s', '', $e->getMessage())]];
        }
        restore_error_handler();
    }
    $results = [];
    foreach ($in['ops'] as $op) {
        $m = $op[0];
        $a = array_map('wprs_rq_in', array_slice($op, 1));
        set_error_handler(static fn() => true);
        try {
            if ($m === 'from') { $r = $cls::from(...$a); }
            elseif ($m === 'tryFrom') { $r = $cls::tryFrom(...$a); }
            elseif ($m === 'cases') { $r = $cls::cases(); }
            elseif ($m === 'getValues') { $r = $cls::getValues(); }
            elseif ($m === 'isValidValue') { $r = $cls::isValidValue(...$a); }
            elseif ($m === '__callStatic') { $r = $cls::__callStatic(...$a); }
            elseif ($m === 'getInstance') {
                $r = (static fn($v, $n) => $cls::getInstance($v, $n))->bindTo(null, $abstract)(...$a);
            } elseif ($m === 'getConstants') {
                $r = (static fn() => $cls::getConstants())->bindTo(null, $cls)();
            } elseif ($m === 'determineClassEnumerations') {
                $target = $a[0] ?? $cls;
                $r = (static fn($c) => $cls::determineClassEnumerations($c))->bindTo(null, $cls)($target);
            } elseif ($m === 'camelCaseToConstant') {
                $r = (static fn($s) => $abstract::camelCaseToConstant($s))->bindTo(null, $abstract)(...$a);
            } elseif ($m === '__get') {
                $p = $a[0];
                $r = $o->__get($p);
            } elseif ($m === '__set') {
                $o->__set($a[0], $a[1] ?? null);
                $r = null;
            } elseif ($m === '__call') {
                $r = $o->__call(...$a);
            } elseif ($m === '__toString') {
                $r = (string) $o;
            } else {
                $r = $o->$m(...$a);
            }
            $results[] = $outVal($r);
        } catch (Throwable $e) {
            $results[] = ['thrown' => [get_class($e), preg_replace('/, called in .*$/s', '', $e->getMessage())]];
        } finally {
            restore_error_handler();
        }
    }
    return ['results' => $results];
}
/** One program over php-ai-client Tools DTOs + AbstractDataTransferObject. */
function wprs_rq_ai_dto_program(array $in) {
    $cls = $in['class'];
    $abstract = 'WordPress\\AiClient\\Common\\AbstractDataTransferObject';
    $o = null;
    if (array_key_exists('ctor', $in)) {
        set_error_handler(static fn() => true);
        try {
            $o = new $cls(...array_map('wprs_rq_in', $in['ctor']));
        } catch (Throwable $e) {
            restore_error_handler();
            return ['ctor' => [get_class($e), preg_replace('/, called in .*$/s', '', $e->getMessage())]];
        }
        restore_error_handler();
    }
    $results = [];
    foreach ($in['ops'] as $op) {
        $m = $op[0];
        $a = array_map('wprs_rq_in', array_slice($op, 1));
        set_error_handler(static fn() => true);
        try {
            if ($m === 'getJsonSchema') { $r = $cls::getJsonSchema(); }
            elseif ($m === 'fromArray') {
                $obj = $cls::fromArray(...$a);
                $r = $obj->toArray();
            } elseif ($m === 'isArrayShape') {
                $r = $cls::isArrayShape(...$a);
            } elseif ($m === 'validateFromArrayData') {
                (static fn($d, $k) => $cls::validateFromArrayData($d, $k))->bindTo(null, $cls)(...$a);
                $r = true;
            } elseif ($m === 'convertEmptyArraysToObjects') {
                $r = (function ($d, $s) { return $this->convertEmptyArraysToObjects($d, $s); })->bindTo($o, $abstract)(...$a);
            } else {
                $r = $o->$m(...$a);
            }
            $results[] = ['ok' => wprs_rq_out($r)];
        } catch (Throwable $e) {
            $results[] = ['thrown' => [get_class($e), preg_replace('/, called in .*$/s', '', $e->getMessage())]];
        } finally {
            restore_error_handler();
        }
    }
    return ['results' => $results];
}
/** One program over TokenLimitReachedException. */
function wprs_rq_ai_tok_exc_program(array $in) {
    $cls = 'WordPress\\AiClient\\Common\\Exception\\TokenLimitReachedException';
    set_error_handler(static fn() => true);
    try {
        $o = new $cls(...array_map('wprs_rq_in', $in['ctor'] ?? []));
    } catch (Throwable $e) {
        restore_error_handler();
        return ['ctor' => [get_class($e), preg_replace('/, called in .*$/s', '', $e->getMessage())]];
    }
    restore_error_handler();
    return ['msg' => wprs_rq_out($o->getMessage()), 'maxTokens' => wprs_rq_out($o->getMaxTokens())];
}
/** One program over WordPress\AiClient\Files\ValueObjects\MimeType. */
function wprs_rq_ai_mime_program(array $in) {
    $cls = 'WordPress\\AiClient\\Files\\ValueObjects\\MimeType';
    $o = null;
    if (isset($in['init'])) {
        $init = $in['init'];
        set_error_handler(static fn() => true);
        try {
            if ($init[0] === 'construct') {
                $o = new $cls(wprs_rq_in($init[1]));
            } elseif ($init[0] === 'fromExtension') {
                $o = $cls::fromExtension(wprs_rq_in($init[1]));
            }
        } catch (Throwable $e) {
            restore_error_handler();
            return ['init' => [get_class($e), preg_replace('/, called in .*$/s', '', $e->getMessage())]];
        }
        restore_error_handler();
    }
    $results = [];
    foreach ($in['ops'] as $op) {
        $m = $op[0];
        $a = array_map('wprs_rq_in', array_slice($op, 1));
        set_error_handler(static fn() => true);
        try {
            if ($m === 'isValid') { $r = $cls::isValid(...$a); }
            elseif ($m === 'fromExtension') { $r = $cls::fromExtension(...$a); }
            elseif ($m === '__toString') { $r = (string) $o; }
            else { $r = $o->$m(...$a); }
            if ($r instanceof $cls) {
                $results[] = ['mime' => wprs_rq_out((string) $r)];
            } else {
                $results[] = ['ok' => wprs_rq_out($r)];
            }
        } catch (Throwable $e) {
            $results[] = ['thrown' => [get_class($e), preg_replace('/, called in .*$/s', '', $e->getMessage())]];
        } finally {
            restore_error_handler();
        }
    }
    return ['results' => $results];
}
/** One program over WordPress\AiClient\Files\DTO\File. */
function wprs_rq_ai_file_program(array $in) {
    $cls = 'WordPress\\AiClient\\Files\\DTO\\File';
    $mimeCls = 'WordPress\\AiClient\\Files\\ValueObjects\\MimeType';
    $enumCls = 'WordPress\\AiClient\\Common\\AbstractEnum';
    $tmpDir = isset($in['files']) ? wprs_psr7_tmp_init($in['files']) : null;
    $decode = static function ($v) use ($tmpDir) {
        if (is_array($v) && array_key_exists('tmp_path', $v)) {
            return $tmpDir . '/' . $v['tmp_path'];
        }
        return wprs_rq_in($v);
    };
    $o = null;
    if (array_key_exists('ctor', $in)) {
        set_error_handler(static fn() => true);
        try {
            $o = new $cls(...array_map($decode, $in['ctor']));
        } catch (Throwable $e) {
            restore_error_handler();
            if ($tmpDir !== null) { wprs_psr7_tmp_cleanup($tmpDir); }
            return ['ctor' => [get_class($e), preg_replace('/, called in .*$/s', '', $e->getMessage())]];
        }
        restore_error_handler();
    }
    $results = [];
    foreach ($in['ops'] as $op) {
        $m = $op[0];
        $a = array_map($decode, array_slice($op, 1));
        set_error_handler(static fn() => true);
        try {
            if ($m === 'getJsonSchema') { $r = $cls::getJsonSchema(); }
            elseif ($m === 'fromArray') { $r = $cls::fromArray(...$a)->toArray(); }
            elseif ($m === 'isArrayShape') { $r = $cls::isArrayShape(...$a); }
            elseif ($m === '__clone') {
                $c = clone $o;
                $results[] = ['clone' => [
                    'same_mime' => $c->getMimeTypeObject() === $o->getMimeTypeObject(),
                    'arr' => wprs_rq_out($c->toArray()),
                ]];
                continue;
            } elseif (in_array($m, ['isUrl', 'convertFileToBase64', 'determineMimeType', 'detectAndProcessFile'], true)) {
                $r = (function (...$args) use ($m) { return $this->$m(...$args); })->bindTo($o, $cls)(...$a);
            } else {
                $r = $o->$m(...$a);
            }
            if ($r instanceof $mimeCls) {
                $results[] = ['mime' => wprs_rq_out((string) $r)];
            } elseif ($r instanceof $enumCls) {
                $results[] = ['enum' => wprs_rq_out(['class' => get_class($r), 'name' => $r->name, 'value' => $r->value])];
            } else {
                $results[] = ['ok' => wprs_rq_out($r)];
            }
        } catch (Throwable $e) {
            $results[] = ['thrown' => [get_class($e), preg_replace('/, called in .*$/s', '', $e->getMessage())]];
        } finally {
            restore_error_handler();
        }
    }
    if ($tmpDir !== null) { wprs_psr7_tmp_cleanup($tmpDir); }
    return ['results' => $results];
}
/** Plain-data view of an object for the ai_http programs: class plus every non-static property, keys sorted. */
function wprs_ai_http_summary($v) {
    if ($v instanceof Throwable) {
        $req = null;
        $rp = new ReflectionObject($v);
        if ($rp->hasProperty('request')) {
            $p = $rp->getProperty('request');
            $p->setAccessible(true);
            $req = wprs_ai_http_summary($p->getValue($v));
        }
        $prev = $v->getPrevious();
        return ['class' => get_class($v), 'props' => [
            'code' => $v->getCode(),
            'message' => $v->getMessage(),
            'previous' => $prev === null ? null : ['class' => get_class($prev), 'props' => ['message' => $prev->getMessage()]],
            'request' => $req,
        ]];
    }
    if ($v instanceof WprsPsrResponseDouble) {
        $r = $v->inner;
        return ['statusCode' => $r->getStatusCode(), 'headers' => $r->getHeaders(), 'body' => (string) $r->getBody(),
            'protocol' => $r->getProtocolVersion(), 'reason' => $r->getReasonPhrase()];
    }
    if ($v instanceof \WordPress\AiClient\Providers\ProviderRegistry || $v instanceof \SimplePie\Parser) {
        return ['class' => get_class($v), 'props' => []];
    }
    if ($v instanceof WprsDummySpItem) {
        return ['class' => 'WprsDummySpItem', 'props' => ['base' => $v->base]];
    }
    if ($v instanceof WprsDummySpFeed) {
        return ['class' => 'WprsDummySpFeed', 'props' => ['base' => $v->base]];
    }
    if ($v instanceof \WordPress\AiClient\Common\AbstractEnum) {
        return ['class' => get_class($v), 'props' => ['name' => $v->name, 'value' => $v->value]];
    }
    if (is_object($v)) {
        $props = [];
        foreach ((new ReflectionObject($v))->getProperties() as $p) {
            if ($p->isStatic()) { continue; }
            $p->setAccessible(true);
            $props[$p->getName()] = wprs_ai_http_summary($p->getValue($v));
        }
        ksort($props);
        return ['class' => get_class($v), 'props' => $props];
    }
    if (is_array($v)) {
        $out = [];
        foreach ($v as $k => $item) { $out[$k] = wprs_ai_http_summary($item); }
        return $out;
    }
    return $v;
}
/** Programs over the php-ai-client Providers\Http classes: named objects, instance and static calls. */
function wprs_rq_ai_http_program(array $in) {
    if (!interface_exists('Psr\\SimpleCache\\CacheInterface', false)) {
        eval('namespace Psr\\SimpleCache { interface CacheInterface {} }');
    }
    if (!class_exists('WprsDummyPsr16Cache', false)) {
        eval('class WprsDummyPsr16Cache implements \\Psr\\SimpleCache\\CacheInterface {
            public array $store;
            public function __construct(array $store = []) { $this->store = $store; }
            public function get(string $key, mixed $default = null): mixed { return array_key_exists($key, $this->store) ? $this->store[$key] : $default; }
            public function set(string $key, mixed $value, null|int|\\DateInterval $ttl = null): bool { $this->store[$key] = $value; return true; }
            public function delete(string $key): bool { unset($this->store[$key]); return true; }
            public function clear(): bool { $this->store = []; return true; }
            public function getMultiple(iterable $keys, mixed $default = null): iterable { return []; }
            public function setMultiple(iterable $values, null|int|\\DateInterval $ttl = null): bool { return true; }
            public function deleteMultiple(iterable $keys): bool { return true; }
            public function has(string $key): bool { return array_key_exists($key, $this->store); }
            public static function prepDir(string $dir): bool { return is_dir($dir) || @mkdir($dir, 0777, true); }
            public static function setMtime(string $path, int $epoch): bool { return @touch($path, $epoch); }
            public static function resetCacheHandlers(): bool {
                $p = new \\ReflectionProperty(\\SimplePie\\Cache::class, "handlers");
                $p->setAccessible(true);
                $p->setValue(null, [
                    "mysql" => \\SimplePie\\Cache\\MySQL::class,
                    "memcache" => \\SimplePie\\Cache\\Memcache::class,
                    "memcached" => \\SimplePie\\Cache\\Memcached::class,
                    "redis" => \\SimplePie\\Cache\\Redis::class,
                ]);
                return true;
            }
            public static function makeCache(): \\SimplePie\\Cache {
                return (new \\ReflectionClass(\\SimplePie\\Cache::class))->newInstanceWithoutConstructor();
            }
        }');
    }
    if (!class_exists('WprsDummyAiModel', false)) {
        eval('class WprsDummyAiModel implements \\WordPress\\AiClient\\Providers\\Models\\Contracts\\ModelInterface {
            public string $id;
            public function __construct(string $id = "m1") { $this->id = $id; }
            public function metadata(): \\WordPress\\AiClient\\Providers\\Models\\DTO\\ModelMetadata { return new \\WordPress\\AiClient\\Providers\\Models\\DTO\\ModelMetadata($this->id, $this->id, [], []); }
            public function providerMetadata(): \\WordPress\\AiClient\\Providers\\DTO\\ProviderMetadata { return new \\WordPress\\AiClient\\Providers\\DTO\\ProviderMetadata("dummy-provider", "Dummy", \\WordPress\\AiClient\\Providers\\Enums\\ProviderTypeEnum::cloud()); }
            public function setConfig(\\WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig $config): void {}
            public function getConfig(): \\WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig { return new \\WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig(); }
        }');
    }
    if (!interface_exists('Psr\\Http\\Message\\ResponseInterface', false)) {
        eval('namespace Psr\\Http\\Message { interface ResponseInterface {} }');
    }
    if (!interface_exists('Psr\\Http\\Client\\ClientInterface', false)) {
        eval('namespace Psr\\Http\\Client { interface ClientInterface {} interface ClientExceptionInterface extends \\Throwable {} }');
    }
    if (!interface_exists('Psr\\Http\\Message\\RequestFactoryInterface', false)) {
        eval('namespace Psr\\Http\\Message { interface RequestFactoryInterface {} interface UriFactoryInterface {} }');
    }
    if (!class_exists('WprsDummyPsr18HttpClient', false)) {
        eval('class WprsDummyPsr18ClientException extends \\RuntimeException implements \\Psr\\Http\\Client\\ClientExceptionInterface {}
        class WprsDummyPsr18Request {
            public string $method;
            public string $uri;
            public array $headers = [];
            public function __construct(string $method, string $uri) { $this->method = $method; $this->uri = $uri; }
            public function withHeader(string $name, $value): self { $c = clone $this; $c->headers[$name] = $value; return $c; }
            public function withUri(string $uri): self { $c = clone $this; $c->uri = $uri; return $c; }
        }
        class WprsDummyPsr18HttpClient implements \\Psr\\Http\\Client\\ClientInterface {
            public array $responses;
            public ?string $throwMessage;
            public array $sentUrls = [];
            public function __construct(array $responses = [], ?string $throwMessage = null) {
                $this->responses = array_values($responses);
                $this->throwMessage = $throwMessage;
            }
            public function sendRequest($request) {
                $this->sentUrls[] = $request->uri;
                if ($this->throwMessage !== null) { throw new WprsDummyPsr18ClientException($this->throwMessage); }
                if (empty($this->responses)) { throw new WprsDummyPsr18ClientException("no queued response"); }
                return array_shift($this->responses);
            }
        }
        class WprsDummyPsr17ReqFactory implements \\Psr\\Http\\Message\\RequestFactoryInterface {
            public function createRequest(string $method, $uri) { return new WprsDummyPsr18Request($method, (string) $uri); }
        }
        class WprsDummyPsr17UriFactory implements \\Psr\\Http\\Message\\UriFactoryInterface {
            public function createUri(string $uri = "") { return $uri; }
        }
        class WprsDateCb {
            public static function fixed(string $d) { return 1700000000; }
            public static function miss(string $d) { return false; }
            public static function reset(): bool { return true; }
        }');
    }
    if (!class_exists('WprsDummyHttpTransporter', false)) {
        eval('
        class WprsDummyHttpTransporter implements \\WordPress\\AiClient\\Providers\\Http\\Contracts\\HttpTransporterInterface {
            public function send(\\WordPress\\AiClient\\Providers\\Http\\DTO\\Request $request, ?\\WordPress\\AiClient\\Providers\\Http\\DTO\\RequestOptions $options = null): \\WordPress\\AiClient\\Providers\\Http\\DTO\\Response {
                return new \\WordPress\\AiClient\\Providers\\Http\\DTO\\Response(200, [], "");
            }
        }
        class WprsDummyAvailability implements \\WordPress\\AiClient\\Providers\\Contracts\\ProviderAvailabilityInterface {
            public bool $configured;
            public function __construct(bool $configured = true) { $this->configured = $configured; }
            public function isConfigured(): bool { return $this->configured; }
        }
        class WprsDummyAiCache implements \\WordPress\\AiClientDependencies\\Psr\\SimpleCache\\CacheInterface {
            public function get($key, $default = null) { return $default; }
            public function set($key, $value, $ttl = null) { return true; }
            public function delete($key) { return true; }
            public function clear() { return true; }
            public function getMultiple($keys, $default = null) { return []; }
            public function setMultiple($values, $ttl = null) { return true; }
            public function deleteMultiple($keys) { return true; }
            public function has($key) { return false; }
        }
        class WprsCapableAiModel implements
            \\WordPress\\AiClient\\Providers\\Models\\Contracts\\ModelInterface,
            \\WordPress\\AiClient\\Providers\\Models\\TextGeneration\\Contracts\\TextGenerationModelInterface,
            \\WordPress\\AiClient\\Providers\\Models\\ImageGeneration\\Contracts\\ImageGenerationModelInterface,
            \\WordPress\\AiClient\\Providers\\Models\\TextToSpeechConversion\\Contracts\\TextToSpeechConversionModelInterface,
            \\WordPress\\AiClient\\Providers\\Models\\SpeechGeneration\\Contracts\\SpeechGenerationModelInterface,
            \\WordPress\\AiClient\\Providers\\Models\\VideoGeneration\\Contracts\\VideoGenerationModelInterface
        {
            public string $id;
            public string $providerId;
            public function __construct(string $id = "m-capable", string $providerId = "test-a") { $this->id = $id; $this->providerId = $providerId; }
            public function metadata(): \\WordPress\\AiClient\\Providers\\Models\\DTO\\ModelMetadata {
                return new \\WordPress\\AiClient\\Providers\\Models\\DTO\\ModelMetadata($this->id, $this->id, [], []);
            }
            public function providerMetadata(): \\WordPress\\AiClient\\Providers\\DTO\\ProviderMetadata {
                return new \\WordPress\\AiClient\\Providers\\DTO\\ProviderMetadata($this->providerId, $this->providerId, \\WordPress\\AiClient\\Providers\\Enums\\ProviderTypeEnum::cloud());
            }
            public function setConfig(\\WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig $config): void {}
            public function getConfig(): \\WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig { return new \\WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig(); }
            private function mkResult(\\WordPress\\AiClient\\Messages\\DTO\\MessagePart $part): \\WordPress\\AiClient\\Results\\DTO\\GenerativeAiResult {
                $msg = new \\WordPress\\AiClient\\Messages\\DTO\\ModelMessage([$part]);
                $cand = new \\WordPress\\AiClient\\Results\\DTO\\Candidate($msg, \\WordPress\\AiClient\\Results\\Enums\\FinishReasonEnum::stop());
                return new \\WordPress\\AiClient\\Results\\DTO\\GenerativeAiResult("res-1", [$cand], new \\WordPress\\AiClient\\Results\\DTO\\TokenUsage(1, 2, 3), $this->providerMetadata(), $this->metadata());
            }
            public function generateTextResult(array $prompt): \\WordPress\\AiClient\\Results\\DTO\\GenerativeAiResult {
                return $this->mkResult(new \\WordPress\\AiClient\\Messages\\DTO\\MessagePart("ok-text"));
            }
            public function streamGenerateTextResult(array $prompt): \\Generator { yield $this->generateTextResult($prompt); }
            public function generateImageResult(array $prompt): \\WordPress\\AiClient\\Results\\DTO\\GenerativeAiResult {
                return $this->mkResult(new \\WordPress\\AiClient\\Messages\\DTO\\MessagePart(new \\WordPress\\AiClient\\Files\\DTO\\File("https://example.com/img.png", "image/png")));
            }
            public function convertTextToSpeechResult(array $prompt): \\WordPress\\AiClient\\Results\\DTO\\GenerativeAiResult {
                return $this->mkResult(new \\WordPress\\AiClient\\Messages\\DTO\\MessagePart(new \\WordPress\\AiClient\\Files\\DTO\\File("https://example.com/audio.mp3", "audio/mpeg")));
            }
            public function generateSpeechResult(array $prompt): \\WordPress\\AiClient\\Results\\DTO\\GenerativeAiResult {
                return $this->mkResult(new \\WordPress\\AiClient\\Messages\\DTO\\MessagePart(new \\WordPress\\AiClient\\Files\\DTO\\File("https://example.com/audio.mp3", "audio/mpeg")));
            }
            public function generateVideoResult(array $prompt): \\WordPress\\AiClient\\Results\\DTO\\GenerativeAiResult {
                return $this->mkResult(new \\WordPress\\AiClient\\Messages\\DTO\\MessagePart(new \\WordPress\\AiClient\\Files\\DTO\\File("https://example.com/video.mp4", "video/mp4")));
            }
        }
        class WprsTestDirA implements \\WordPress\\AiClient\\Providers\\Contracts\\ModelMetadataDirectoryInterface {
            public function listModelMetadata(): array {
                return [
                    new \\WordPress\\AiClient\\Providers\\Models\\DTO\\ModelMetadata("m-text", "Text Model", [\\WordPress\\AiClient\\Providers\\Models\\Enums\\CapabilityEnum::textGeneration()], [new \\WordPress\\AiClient\\Providers\\Models\\DTO\\SupportedOption(\\WordPress\\AiClient\\Providers\\Models\\Enums\\OptionEnum::temperature())]),
                    new \\WordPress\\AiClient\\Providers\\Models\\DTO\\ModelMetadata("m-img", "Image Model", [\\WordPress\\AiClient\\Providers\\Models\\Enums\\CapabilityEnum::imageGeneration()], []),
                ];
            }
            public function hasModelMetadata(string $modelId): bool { return in_array($modelId, ["m-text", "m-img"], true); }
            public function getModelMetadata(string $modelId): \\WordPress\\AiClient\\Providers\\Models\\DTO\\ModelMetadata {
                foreach ($this->listModelMetadata() as $m) { if ($m->getId() === $modelId) return $m; }
                throw new \\WordPress\\AiClient\\Common\\Exception\\InvalidArgumentException("Model not found: $modelId");
            }
        }
        class WprsTestDirB implements \\WordPress\\AiClient\\Providers\\Contracts\\ModelMetadataDirectoryInterface {
            public function listModelMetadata(): array { return []; }
            public function hasModelMetadata(string $modelId): bool { return false; }
            public function getModelMetadata(string $modelId): \\WordPress\\AiClient\\Providers\\Models\\DTO\\ModelMetadata {
                throw new \\WordPress\\AiClient\\Common\\Exception\\InvalidArgumentException("Model not found: $modelId");
            }
        }
        class WprsTestProviderA implements \\WordPress\\AiClient\\Providers\\Contracts\\ProviderInterface {
            public static function metadata(): \\WordPress\\AiClient\\Providers\\DTO\\ProviderMetadata {
                return new \\WordPress\\AiClient\\Providers\\DTO\\ProviderMetadata("test-a", "Test Provider A", \\WordPress\\AiClient\\Providers\\Enums\\ProviderTypeEnum::cloud(), null, \\WordPress\\AiClient\\Providers\\Http\\Enums\\RequestAuthenticationMethod::apiKey());
            }
            public static function model(string $modelId, ?\\WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig $modelConfig = null): \\WordPress\\AiClient\\Providers\\Models\\Contracts\\ModelInterface {
                if (!in_array($modelId, ["m-text", "m-img"], true)) {
                    throw new \\WordPress\\AiClient\\Common\\Exception\\InvalidArgumentException("Model not found: $modelId");
                }
                return new WprsCapableAiModel($modelId, "test-a");
            }
            public static function availability(): \\WordPress\\AiClient\\Providers\\Contracts\\ProviderAvailabilityInterface { return new WprsDummyAvailability(true); }
            public static function modelMetadataDirectory(): \\WordPress\\AiClient\\Providers\\Contracts\\ModelMetadataDirectoryInterface { return new WprsTestDirA(); }
        }
        class WprsTestProviderB implements \\WordPress\\AiClient\\Providers\\Contracts\\ProviderInterface {
            public static function metadata(): \\WordPress\\AiClient\\Providers\\DTO\\ProviderMetadata {
                return new \\WordPress\\AiClient\\Providers\\DTO\\ProviderMetadata("test-b", "Test Provider B", \\WordPress\\AiClient\\Providers\\Enums\\ProviderTypeEnum::server(), null, null);
            }
            public static function model(string $modelId, ?\\WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig $modelConfig = null): \\WordPress\\AiClient\\Providers\\Models\\Contracts\\ModelInterface {
                throw new \\WordPress\\AiClient\\Common\\Exception\\InvalidArgumentException("Model not found: $modelId");
            }
            public static function availability(): \\WordPress\\AiClient\\Providers\\Contracts\\ProviderAvailabilityInterface { return new WprsDummyAvailability(false); }
            public static function modelMetadataDirectory(): \\WordPress\\AiClient\\Providers\\Contracts\\ModelMetadataDirectoryInterface { return new WprsTestDirB(); }
        }
        class WprsAiClientReset {
            public static function reset(): bool {
                foreach (["defaultRegistry", "eventDispatcher", "cache"] as $prop) {
                    $p = new \\ReflectionProperty(\\WordPress\\AiClient\\AiClient::class, $prop);
                    $p->setAccessible(true);
                    $p->setValue(null, null);
                }
                return true;
            }
        }
        class WprsDummySpItem extends \\SimplePie\\Item {
            public string $base;
            public function __construct(string $base = "https://example.com/feed/") {
                $this->base = $base;
            }
            public function get_base($element = []) {
                return (is_array($element) && isset($element["xml_base"])) ? (string)$element["xml_base"] : $this->base;
            }
            public function sanitize($data, $type, $base = "") {
                if (($type & \\SimplePie\\SimplePie::CONSTRUCT_IRI) !== 0) {
                    $b = $base !== "" ? $base : $this->base;
                    $r = \\SimplePie\\Misc::absolutize_url($data, $b);
                    return $r === false ? "" : $r;
                }
                return trim((string)$data);
            }
        }
        class WprsDummySpFeed extends \\SimplePie\\SimplePie {
            public string $base;
            public function __construct(string $base = "https://example.com/feed/") {
                $this->base = $base;
            }
            public function get_base($element = []) {
                return (is_array($element) && isset($element["xml_base"])) ? (string)$element["xml_base"] : $this->base;
            }
            public function sanitize($data, $type, $base = "") {
                if (($type & \\SimplePie\\SimplePie::CONSTRUCT_IRI) !== 0) {
                    $b = $base !== "" ? $base : $this->base;
                    $r = \\SimplePie\\Misc::absolutize_url($data, $b);
                    return $r === false ? "" : $r;
                }
                return trim((string)$data);
            }
            public function get_authors() { return null; }
            public function get_channel_tags($namespace, $tag) { return null; }
        }');
    }
    if (!class_exists('WprsPsrResponseDouble', false)) {
        // Test double for the unscoped Psr\\Http\\Message\\ResponseInterface that SimplePie's Psr7Response is typed against.
        eval('class WprsPsrResponseDouble implements \\Psr\\Http\\Message\\ResponseInterface {
            public $inner;
            public function __construct($inner) { $this->inner = $inner; }
            public function getStatusCode() { return $this->inner->getStatusCode(); }
            public function getHeaders() { return $this->inner->getHeaders(); }
            public function hasHeader($n) { return $this->inner->hasHeader($n); }
            public function withHeader($n, $v) { return new self($this->inner->withHeader($n, $v)); }
            public function getHeader($n) { return $this->inner->getHeader($n); }
            public function getHeaderLine($n) { return $this->inner->getHeaderLine($n); }
            public function getBody() { return $this->inner->getBody(); }
        }');
    }
    foreach (['Cache', 'Locator', 'Parser', 'File', 'Sanitize', 'Item', 'Author', 'Category', 'Enclosure', 'Caption', 'Copyright',
              'Credit', 'Rating', 'Restriction', 'Source', 'Misc'] as $short) {
        if (!class_exists("Wprs_Sp_Sub_$short", false)) { eval("class Wprs_Sp_Sub_$short extends \\SimplePie\\$short {}"); }
    }
    if (!class_exists('Wprs_Sp_Sub_Sniffer', false)) { eval('class Wprs_Sp_Sub_Sniffer extends \\SimplePie\\Content\\Type\\Sniffer {}'); }
    if (!class_exists('Wprs_Sp_Sub_DeclarationParser', false)) { eval('class Wprs_Sp_Sub_DeclarationParser extends \\SimplePie\\XML\\Declaration\\Parser {}'); }
    if (!class_exists('Wprs_Sp_Sub_Date', false)) { eval('class Wprs_Sp_Sub_Date extends \\SimplePie\\Parse\\Date {}'); }
    if (!class_exists('WprsDummyEventDispatcher', false)) {
        eval('class WprsDummyEventDispatcher implements \\WordPress\\AiClientDependencies\\Psr\\EventDispatcher\\EventDispatcherInterface {
            public function dispatch(object $event) { return $event; }
        }');
    }
    $ns = 'WordPress\\AiClient\\Providers\\Http\\';
    $map = [
        'HeadersCollection' => $ns . 'Collections\\HeadersCollection', 'RequestOptions' => $ns . 'DTO\\RequestOptions',
        'Request' => $ns . 'DTO\\Request', 'Response' => $ns . 'DTO\\Response',
        'ApiKeyRequestAuthentication' => $ns . 'DTO\\ApiKeyRequestAuthentication',
        'ClientException' => $ns . 'Exception\\ClientException', 'NetworkException' => $ns . 'Exception\\NetworkException',
        'RedirectException' => $ns . 'Exception\\RedirectException', 'ResponseException' => $ns . 'Exception\\ResponseException',
        'ServerException' => $ns . 'Exception\\ServerException', 'ErrorMessageExtractor' => $ns . 'Util\\ErrorMessageExtractor',
        'ResponseUtil' => $ns . 'Util\\ResponseUtil',
        'RequiredOption' => 'WordPress\\AiClient\\Providers\\Models\\DTO\\RequiredOption',
        'SupportedOption' => 'WordPress\\AiClient\\Providers\\Models\\DTO\\SupportedOption',
        'ModelMetadata' => 'WordPress\\AiClient\\Providers\\Models\\DTO\\ModelMetadata',
        'ProviderMetadata' => 'WordPress\\AiClient\\Providers\\DTO\\ProviderMetadata',
        'ProviderModelsMetadata' => 'WordPress\\AiClient\\Providers\\DTO\\ProviderModelsMetadata',
        'TokenUsage' => 'WordPress\\AiClient\\Results\\DTO\\TokenUsage',
        'File' => 'WordPress\\AiClient\\Files\\DTO\\File',
        'FunctionCall' => 'WordPress\\AiClient\\Tools\\DTO\\FunctionCall',
        'FunctionResponse' => 'WordPress\\AiClient\\Tools\\DTO\\FunctionResponse',
        'MessagePart' => 'WordPress\\AiClient\\Messages\\DTO\\MessagePart',
        'Message' => 'WordPress\\AiClient\\Messages\\DTO\\Message',
        'ModelMessage' => 'WordPress\\AiClient\\Messages\\DTO\\ModelMessage',
        'UserMessage' => 'WordPress\\AiClient\\Messages\\DTO\\UserMessage',
        'Candidate' => 'WordPress\\AiClient\\Results\\DTO\\Candidate',
        'GenerativeAiResult' => 'WordPress\\AiClient\\Results\\DTO\\GenerativeAiResult',
        'GenerativeAiOperation' => 'WordPress\\AiClient\\Operations\\DTO\\GenerativeAiOperation',
        'ModelConfig' => 'WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig',
        'ModelRequirements' => 'WordPress\\AiClient\\Providers\\Models\\DTO\\ModelRequirements',
        'MessageBuilder' => 'WordPress\\AiClient\\Builders\\MessageBuilder',
        'BeforeGenerateResultEvent' => 'WordPress\\AiClient\\Events\\BeforeGenerateResultEvent',
        'AfterGenerateResultEvent' => 'WordPress\\AiClient\\Events\\AfterGenerateResultEvent',
        'DummyModel' => 'WprsDummyAiModel',
        'ProviderRegistry' => 'WordPress\\AiClient\\Providers\\ProviderRegistry',
        'DummyDispatcher' => 'WprsDummyEventDispatcher',
        'SpFile' => 'SimplePie\\File',
        'SpRegistry' => 'SimplePie\\Registry',
        'SpSanitize' => 'SimplePie\\Sanitize',
        'RawTextResponse' => 'SimplePie\\HTTP\\RawTextResponse',
        'Psr7Response' => 'SimplePie\\HTTP\\Psr7Response',
        'FunctionDeclaration' => 'WordPress\\AiClient\\Tools\\DTO\\FunctionDeclaration',
        'WebSearch' => 'WordPress\\AiClient\\Tools\\DTO\\WebSearch',
        'PromptBuilder' => 'WordPress\\AiClient\\Builders\\PromptBuilder',
        'SpCache' => 'SimplePie\\Cache',
        'SpCacheFile' => 'SimplePie\\Cache\\File',
        'SpCallableNameFilter' => 'SimplePie\\Cache\\CallableNameFilter',
        'SpBaseDataCache' => 'SimplePie\\Cache\\BaseDataCache',
        'SpPsr16' => 'SimplePie\\Cache\\Psr16',
        'DummyPsr16' => 'WprsDummyPsr16Cache',
        'SpDate' => 'SimplePie\\Parse\\Date',
        'SpDecodeEntities' => 'SimplePie_Decode_HTML_Entities',
        'SpFileClient' => 'SimplePie\\HTTP\\FileClient',
        'SpPsr18Client' => 'SimplePie\\HTTP\\Psr18Client',
        'SpMisc' => 'SimplePie\\Misc',
        'DummyHttpClient' => 'WprsDummyPsr18HttpClient',
        'DummyReqFactory' => 'WprsDummyPsr17ReqFactory',
        'DummyUriFactory' => 'WprsDummyPsr17UriFactory',
        'DateCb' => 'WprsDateCb',
        'AiClient' => 'WordPress\\AiClient\\AiClient',
        'DummyTransporter' => 'WprsDummyHttpTransporter',
        'DummyAvailability' => 'WprsDummyAvailability',
        'DummyAiCache' => 'WprsDummyAiCache',
        'CapableModel' => 'WprsCapableAiModel',
        'AiClientReset' => 'WprsAiClientReset',
        'SpSource' => 'SimplePie\\Source',
        'SpItem' => 'SimplePie\\Item',
        'SpParser' => 'SimplePie\\Parser',
        'DummySpItem' => 'WprsDummySpItem',
        'DummySpFeed' => 'WprsDummySpFeed',
    ];
    $tmpDir = isset($in['files']) ? wprs_psr7_tmp_init($in['files']) : null;
    $objs = [];
    $scrub = static function ($x) use (&$scrub, $tmpDir) {
        if ($tmpDir === null) { return $x; }
        if (is_string($x)) { return str_replace($tmpDir, '{TMP}', $x); }
        if (is_array($x)) { foreach ($x as $k => $v) { $x[$k] = $scrub($v); } }
        return $x;
    };
    $dec = null;
    $dec = static function ($v) use (&$objs, &$dec, $tmpDir) {
        if (is_array($v) && array_key_exists('ref', $v)) { return $objs[$v['ref']] ?? null; }
        if (is_array($v) && array_key_exists('tmp_path', $v)) { return $tmpDir . '/' . $v['tmp_path']; }
        if (is_array($v) && array_key_exists('array', $v)) {
            $a = [];
            foreach ($v['array'] as [$k, $item]) { $a[wprs_rq_in($k)] = $dec($item); }
            return $a;
        }
        if (is_array($v) && array_key_exists('psr_request', $v)) {
            [$m, $u, $h, $b] = $v['psr_request'];
            return new \WordPress\AiClientDependencies\Nyholm\Psr7\Request(wprs_rq_in($m), wprs_rq_in($u), wprs_rq_in($h), wprs_rq_in($b));
        }
        if (is_array($v) && array_key_exists('psr_response', $v)) {
            [$st, $h, $b] = $v['psr_response'];
            return new WprsPsrResponseDouble(new \WordPress\AiClientDependencies\Nyholm\Psr7\Response(wprs_rq_in($st), wprs_rq_in($h), wprs_rq_in($b)));
        }
        if (is_array($v) && array_key_exists('psr_response_plain', $v)) {
            return new \WordPress\AiClientDependencies\Nyholm\Psr7\Response(200);
        }
        if (is_array($v) && array_key_exists('throwable', $v)) { [$c, $m] = $v['throwable']; return new $c(wprs_rq_in($m)); }
        return wprs_rq_in($v);
    };
    $results = [];
    foreach ($in['ops'] as $op) {
        $kind = $op[0];
        set_error_handler(static fn() => true);
        try {
            $r = null;
            $dest = null;
            if ($kind === 'new') {
                $cls = $map[$op[2]];
                $objs[$op[1]] = new $cls(...array_map($dec, array_slice($op, 3)));
                $results[] = ['ok' => wprs_rq_out($scrub(wprs_ai_http_summary($objs[$op[1]])))];
                continue;
            }
            if ($kind === 'clone') {
                $objs[$op[1]] = clone $objs[$op[2]];
                $results[] = ['ok' => wprs_rq_out($scrub(wprs_ai_http_summary($objs[$op[1]])))];
                continue;
            }
            if ($kind === 'call' || $kind === 'callto') {
                $o = $kind === 'callto' ? 2 : 1;
                $dest = $kind === 'callto' ? $op[1] : null;
                $obj = $objs[$op[$o]] ?? null;
                $method = $op[$o + 1];
                $args = array_map($dec, array_slice($op, $o + 2));
                if ($obj === null) { throw new Error('Call to a member function ' . $method . '() on null'); }
                if ($obj instanceof \SimplePie\Parser && $method === 'parse' && count($args) >= 1) {
                    $a0 = $args[0];
                    $r = $obj->parse($a0, ...array_slice($args, 1));
                } else {
                    $r = (function () use ($method, $args) { return $this->$method(...$args); })->bindTo($obj, get_class($obj))();
                }
            } else {
                $o = $kind === 'staticto' ? 2 : 1;
                $dest = $kind === 'staticto' ? $op[1] : null;
                $cls = $map[$op[$o]];
                $method = $op[$o + 1];
                $args = array_map($dec, array_slice($op, $o + 2));
                $r = \Closure::bind(function () use ($method, $args) { return static::$method(...$args); }, null, $cls)();
            }
            if ($dest !== null && is_object($r)) { $objs[$dest] = $r; }
            $results[] = ['ok' => wprs_rq_out($scrub(wprs_ai_http_summary($r)))];
        } catch (Throwable $e) {
            $results[] = ['thrown' => [get_class($e), $scrub(preg_replace('/, called in .*$/s', '', $e->getMessage()))]];
        } finally {
            restore_error_handler();
        }
    }
    if ($tmpDir !== null) { wprs_psr7_tmp_cleanup($tmpDir); }
    return ['results' => $results];
}
/** One program over WordPress\AiClient\Providers\Models\DTO\ModelConfig. */
function wprs_rq_ai_model_config_program(array $in) {
    $cls = 'WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig';
    $enumCls = 'WordPress\\AiClient\\Common\\AbstractEnum';
    $fdCls = 'WordPress\\AiClient\\Tools\\DTO\\FunctionDeclaration';
    $wsCls = 'WordPress\\AiClient\\Tools\\DTO\\WebSearch';
    $o = new $cls();
    $dumpEnum = static fn($e) => ['enum' => wprs_rq_out(['class' => get_class($e), 'name' => $e->name, 'value' => $e->value])];
    $results = [];
    foreach ($in['ops'] as $op) {
        $m = $op[0];
        $a = array_map('wprs_rq_in', array_slice($op, 1));
        set_error_handler(static fn() => true);
        try {
            if ($m === 'getJsonSchema') { $r = $cls::getJsonSchema(); }
            elseif ($m === 'fromArray') { $r = $cls::fromArray(...$a)->toArray(); }
            elseif ($m === 'isArrayShape') { $r = $cls::isArrayShape(...$a); }
            elseif ($m === 'validateMediaOrientationAspectRatioCompatibility') {
                (function () {
                    if ($this->outputMediaOrientation !== null && $this->outputMediaAspectRatio !== null) {
                        $this->validateMediaOrientationAspectRatioCompatibility($this->outputMediaOrientation, $this->outputMediaAspectRatio);
                    }
                })->bindTo($o, $cls)();
                $r = null;
            } elseif ($m === '__clone') {
                $c = clone $o;
                $sameWs = ($o->getWebSearch() !== null) ? ($c->getWebSearch() === $o->getWebSearch()) : null;
                $fds = $o->getFunctionDeclarations();
                $cfds = $c->getFunctionDeclarations();
                $sameFd = (!empty($fds) && !empty($cfds)) ? ($cfds[0] === $fds[0]) : null;
                $results[] = ['clone' => [
                    'same_ws' => $sameWs,
                    'same_fd0' => $sameFd,
                    'arr' => wprs_rq_out($c->toArray()),
                ]];
                continue;
            } else {
                $r = $o->$m(...$a);
            }
            if ($r instanceof $enumCls) {
                $results[] = $dumpEnum($r);
            } elseif ($r instanceof $wsCls) {
                $results[] = ['ws' => wprs_rq_out($r->toArray())];
            } elseif (is_array($r) && $m === 'getOutputModalities') {
                $results[] = ['enums' => array_map($dumpEnum, $r)];
            } elseif (is_array($r) && $m === 'getFunctionDeclarations') {
                $results[] = ['fns' => array_map(static fn($f) => $f instanceof $fdCls ? wprs_rq_out($f->toArray()) : wprs_rq_out($f), $r)];
            } else {
                $results[] = ['ok' => wprs_rq_out($r)];
            }
        } catch (Throwable $e) {
            $results[] = ['thrown' => [get_class($e), preg_replace('/, called in .*$/s', '', $e->getMessage())]];
        } finally {
            restore_error_handler();
        }
    }
    return ['results' => $results];
}
/** One program over a SimplePie\Enclosure. */
function wprs_rq_sp_enclosure_program(array $in) {
    $cls = 'SimplePie\\Enclosure';
    set_error_handler(static fn() => true);
    try {
        $o = new $cls(...array_map('wprs_rq_in', $in['ctor'] ?? []));
    } catch (Throwable $e) {
        restore_error_handler();
        return ['ctor' => [get_class($e), preg_replace('/, called in .*$/s', '', $e->getMessage())]];
    }
    restore_error_handler();
    $results = [];
    foreach ($in['ops'] as $op) {
        $method = $op[0];
        $a = array_map('wprs_rq_in', array_slice($op, 1));
        $results[] = wprs_rq_run(static fn() => $o->$method(...$a));
    }
    return ['results' => $results, 'props' => wprs_rq_out(get_object_vars($o))];
}
/** One program over a Nyholm PSR-7 Uri: the constructor, then each op, where a returned Uri replaces the current one. */
function wprs_rq_uri_program(array $in) {
    $cls = 'WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Uri';
    set_error_handler(static fn() => true);
    try {
        $o = new $cls(...array_map('wprs_rq_in', $in['ctor'] ?? []));
    } catch (Throwable $e) {
        restore_error_handler();
        return ['ctor' => [get_class($e), preg_replace('/, called in .*$/s', '', $e->getMessage())]];
    }
    restore_error_handler();
    $dump = static fn($u) => wprs_rq_out((function () { return get_object_vars($this); })->call($u));
    $results = [];
    foreach ($in['ops'] as $op) {
        $method = $op[0];
        $a = array_map('wprs_rq_in', array_slice($op, 1));
        set_error_handler(static fn() => true);
        try {
            $r = (function () use ($method, $a) { return $this->$method(...$a); })->call($o);
            if ($r instanceof $cls) {
                $same = $r === $o;
                $o = $r;
                $results[] = ['uri' => ['same' => $same, 'props' => $dump($r)]];
            } else {
                $results[] = ['ok' => wprs_rq_out($r)];
            }
        } catch (Throwable $e) {
            $results[] = ['thrown' => [get_class($e), preg_replace('/, called in .*$/s', '', $e->getMessage())]];
        } finally {
            restore_error_handler();
        }
    }
    return ['results' => $results, 'props' => $dump($o)];
}
/** One SimplePie parser program: constructor, property presets, then each op; reports every result and the final properties. */
function wprs_rq_spobj_program(array $in) {
    $kind = $in['spobj'];
    $map = ['xmldecl' => \SimplePie\XML\Declaration\Parser::class, 'httpparser' => \SimplePie\HTTP\Parser::class,
            'gzdecode' => \SimplePie\Gzdecode::class, 'sniffer' => \SimplePie\Content\Type\Sniffer::class];
    $cls = $in['class'] ?? $map[$kind];
    set_error_handler(static fn() => true);
    try {
        if ($kind === 'sniffer') {
            if (array_key_exists('bad', $in)) {
                $arg = wprs_rq_in($in['bad']);
            } else {
                $headers = [];
                foreach ($in['headers'] as [$n, $v]) { $headers[wprs_rq_in($n)] = wprs_rq_in($v); }
                $arg = new Wprs_Sp_Response($headers, wprs_rq_in($in['body']));
            }
            $o = new $cls($arg);
        } else {
            $o = new $cls(...array_map('wprs_rq_in', $in['ctor'] ?? []));
        }
    } catch (Throwable $e) {
        restore_error_handler();
        return ['ctor' => [get_class($e), preg_replace('/, called in .*$/s', '', $e->getMessage())]];
    }
    restore_error_handler();
    foreach ($in['preset'] ?? [] as $prop => $propValue) {
        $propValue = wprs_rq_in($propValue);
        (function () use ($prop, $propValue) { $this->$prop = $propValue; })->call($o);
    }
    $results = [];
    foreach ($in['ops'] as $op) {
        $method = $op[0];
        $a = array_map('wprs_rq_in', array_slice($op, 1));
        $results[] = wprs_rq_run(static function () use ($o, $method, $a) {
            if ($method === 'set_undefined') { $n = $a[0]; $o->$n = 1; return null; }
            return (function () use ($method, $a) { return $this->$method(...$a); })->call($o);
        });
    }
    $props = $kind === 'sniffer' ? null : ($kind === 'ixr' ? wprs_ixr_dump($o) : wprs_rq_out((function () { return get_object_vars($this); })->call($o)));
    return ['results' => $results, 'props' => $props];
}
$inputs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$function = $inputs['function'];
$wprsParts = explode('::', $function);
[$class, $method] = count($wprsParts) === 2 ? $wprsParts : ['pclzip_fn', $wprsParts[0]];
if ($class === \PHPMailer\PHPMailer\PHPMailer::class) {
    // Mailer programs use repository-relative fixtures so their paths are
    // stable in both the recorded inputs and PHPMailer's returned state.
    if (!chdir(dirname(__DIR__, 2))) {
        throw new RuntimeException('Cannot open the mailer fixture directory');
    }
}
$output = [];
foreach ($inputs['cases'] as $case) {
    $in = $case['input'];
    if (array_key_exists('ai_enum', $in)) {
        $value = wprs_rq_ai_enum_program($in);
        $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
        continue;
    }
    if (array_key_exists('ai_dto', $in)) {
        $value = wprs_rq_ai_dto_program($in);
        $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
        continue;
    }
    if (array_key_exists('ai_tok_exc', $in)) {
        $value = wprs_rq_ai_tok_exc_program($in);
        $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
        continue;
    }
    if (array_key_exists('ai_mime', $in)) {
        $value = wprs_rq_ai_mime_program($in);
        $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
        continue;
    }
    if (array_key_exists('ai_file', $in)) {
        $value = wprs_rq_ai_file_program($in);
        $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
        continue;
    }
    if (array_key_exists('ai_http', $in)) {
        $value = wprs_rq_ai_http_program($in);
        $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
        continue;
    }
    if (array_key_exists('ai_model_config', $in)) {
        $value = wprs_rq_ai_model_config_program($in);
        $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
        continue;
    }
    if (array_key_exists('sp_enclosure', $in)) {
        $value = wprs_rq_sp_enclosure_program($in);
        $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
        continue;
    }
    if (array_key_exists('psr7_server', $in)) {
        $value = wprs_rq_psr7_server_program($in);
        $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
        continue;
    }
    if (array_key_exists('psr7_stream', $in)) {
        $value = wprs_rq_psr7_stream_program($in);
        $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
        continue;
    }
    if (array_key_exists('psr7_upload', $in)) {
        $value = wprs_rq_psr7_upload_program($in);
        $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
        continue;
    }
    if (array_key_exists('psr7_factory', $in)) {
        $value = wprs_rq_psr7_factory_program($in);
        $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
        continue;
    }
    if (array_key_exists('psr7', $in)) {
        $value = wprs_rq_psr7_program($in);
        $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
        continue;
    }
    if (array_key_exists('uri', $in)) {
        $value = wprs_rq_uri_program($in);
        $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
        continue;
    }
    if (array_key_exists('spobj', $in)) {
        $value = wprs_rq_spobj_program($in);
        $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
        continue;
    }
    if (array_key_exists('filtered', $in)) {
        $value = wprs_rq_filtered_program($in);
        $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
        continue;
    }
    if (array_key_exists('session', $in)) {
        $value = wprs_rq_session_program($in);
        $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
        continue;
    }
    if (array_key_exists('jar', $in)) {
        $value = wprs_rq_jar_program($in);
        $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
        continue;
    }
    if (isset($in['args']) && isset($in['ops']) && !isset($in['ctor']) || isset($in['parse']) || isset($in['pfh'])) {
        $value = wprs_rq_cookie_program($in);
        $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
        continue;
    }
    if (isset($in['exc']) || isset($in['get_class']) || isset($in['create']) || isset($in['response'])) {
        $value = wprs_rq_misc_program($in);
        $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
        continue;
    }
    if (isset($in['kind'])) {
        $value = wprs_rq_obj_program($in);
        $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
        continue;
    }
    if (isset($in['ops']) && array_key_exists('ctor', $in)) {
        $value = wprs_rq_iri_program($in);
        $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
        continue;
    }
    if (isset($in['ops'])) {
        $value = wprs_rq_program($in);
        $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
        continue;
    }
    if (isset($in['flv'])) {
        $value = wprs_rq_flv_program($in['flv']);
        $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
        continue;
    }
    if (isset($in['pclzip'])) {
        $value = wprs_rq_pclzip_program($in['pclzip']);
        $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
        continue;
    }
    if (isset($in['fn'])) {
        $call = array_map('wprs_rq_in', $in['args'] ?? []);
        $value = wprs_rq_run(static fn() => $method(...$call));
        $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
        continue;
    }
    if (isset($in['byref'])) {
        $vals = array_map('wprs_rq_in', $in['byref']['args']);
        $call = Closure::bind(static function () use (&$vals, $class, $method) { return $class::$method(...$vals); }, null, $class);
        $result = wprs_rq_run($call);
        $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => ['result' => $result, 'args' => wprs_rq_out($vals)]];
        continue;
    }
    if (isset($in['pop3'])) {
        $value = wprs_rq_pop3_program($in['pop3']);
        $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
        continue;
    }
    if (isset($in['dsn'])) {
        $value = wprs_rq_dsn_program($in['dsn']);
        $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
        continue;
    }
    if (isset($in['mailexc'])) {
        $value = wprs_rq_run(fn() => (new \PHPMailer\PHPMailer\Exception(wprs_rq_in($in['mailexc'])))->errorMessage());
        $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
        continue;
    }
    if (isset($in['mailer'])) {
        $value = wprs_rq_mailer_program($in['mailer']);
        $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
        continue;
    }
    if (isset($in['gid3'])) {
        // An instance method of a getID3 module: the module is built around a fresh getID3.
        $call = array_map('wprs_rq_in', $in['args'] ?? []);
        $obj = new $class(new getID3());
        $invoke = Closure::bind(fn() => $this->$method(...$call), $obj, $class);
        $value = wprs_rq_run($invoke);
        $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
        continue;
    }
    if (isset($in['inst'])) {
        // An instance method: a fresh object with the listed properties set.
        $call = array_map('wprs_rq_in', $in['args'] ?? []);
        $obj = new $class();
        foreach ($in['inst'] as $prop => $propValue) { $obj->$prop = wprs_rq_in($propValue); }
        $invoke = Closure::bind(fn() => $this->$method(...$call), $obj, $class);
        $value = wprs_rq_run($invoke);
        $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
        continue;
    }
    $call = array_map('wprs_rq_in', $in['args'] ?? []);
    // Bound to the class so protected static helpers can be called too.
    $invoke = Closure::bind(static fn() => $class::$method(...$call), null, $class);
    $value = wprs_rq_run($invoke);
    $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => $value];
}
wprs_write_golden($args[1], ['reference_version' => get_bloginfo('version'), 'function' => $function,
    'reference' => str_replace(ABSPATH, '', ($class === 'pclzip_fn' ? new ReflectionFunction($method) : new ReflectionMethod($class, $method))->getFileName()) . '::' . $function, 'cases' => $output]);
