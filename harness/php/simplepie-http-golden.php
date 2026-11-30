<?php
namespace SimplePie {
    function time(): int {
        return $GLOBALS['wprs_simplepie_fixture_time'];
    }
}

namespace {
    require_once __DIR__ . '/golden-output.php';
    require_once ABSPATH . 'wp-includes/SimplePie/autoloader.php';

    final class WprsSimplePieHttpCache implements SimplePie\Cache\DataCache {
        private array $entries = [];

        public function get_data(string $key, $default = null) {
            return $this->entries[$key] ?? $default;
        }

        public function set_data(string $key, array $value, ?int $ttl = null): bool {
            $this->entries[$key] = $value;
            return true;
        }

        public function delete_data(string $key): bool {
            unset($this->entries[$key]);
            return true;
        }
    }

    $server = proc_open(
        ['python3', dirname(__DIR__) . '/simplepie_http_fixture.py'],
        [0 => ['pipe', 'r'], 1 => ['pipe', 'w'], 2 => STDERR],
        $pipes
    );
    if (!is_resource($server)) {
        throw new RuntimeException('Cannot start the loopback fixture');
    }
    try {
        $port = (int) fgets($pipes[1]);
        if ($port < 1 || $port > 65535) {
            throw new RuntimeException('Invalid fixture port');
        }
        $document = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
        $cases = $document['cases'];
        $build = new ReflectionProperty(SimplePie\Misc::class, 'SIMPLEPIE_BUILD');
        $cache_property = new ReflectionProperty(SimplePie\SimplePie::class, 'cache');
        foreach ($cases as &$case) {
            $input = $case['input'];
            $cache = new WprsSimplePieHttpCache();
            $case['expected'] = [];
            foreach ($input['steps'] as [$offset, $version]) {
                $GLOBALS['wprs_simplepie_fixture_time'] = 1764000000 + $offset;
                $build->setValue(null, $version);
                $feed = new SimplePie\SimplePie();
                $feed->enable_cache($input['cache']);
                $feed->set_cache_duration(60);
                $cache_property->setValue($feed, $cache);
                $feed->set_feed_url('http://127.0.0.1:' . $port . $input['path']);
                $success = $feed->init();
                $raw = $feed->get_raw_data();
                $case['expected'][] = [
                    'success' => $success,
                    'status' => $feed->status_code(),
                    'conditional' => $feed->check_modified,
                    'raw' => is_string($raw) ? bin2hex($raw) : $raw,
                    'error' => $feed->error(),
                    'data' => bin2hex(serialize($feed->data)),
                ];
            }
        }
        unset($case);
        wprs_write_golden($args[1], [
            'reference_version' => get_bloginfo('version'),
            'reference' => 'wp-includes/SimplePie/src/SimplePie.php::' . $document['function'],
            'function' => $document['function'],
            'cases' => $cases,
        ]);
    } finally {
        fclose($pipes[0]);
        fclose($pipes[1]);
        proc_terminate($server);
        proc_close($server);
    }
}
