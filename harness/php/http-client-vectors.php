<?php
/**
 * Differential oracle for WordPress HTTP Client API (`wp-includes/http.php`,
 * `wp-includes/class-wp-http.php`).
 *
 * Usage: wp eval-file harness/php/http-client-vectors.php <input.json> <output.json>
 */

$input_path = $args[0] ?? '';
$output_path = $args[1] ?? '';
if ($input_path === '' || $output_path === '') {
    fwrite(STDERR, "Usage: http-client-vectors.php <input.json> <output.json>\n");
    exit(1);
}

$payload = json_decode(file_get_contents($input_path), true);
$results = [];

foreach ($payload['cases'] as $case) {
    $fn = $case['function'];
    $input = $case['input'];
    $home = $input['home'] ?? null;

    $home_filter = null;
    if (is_string($home)) {
        $home_filter = static function () use ($home) {
            return $home;
        };
        add_filter('option_home', $home_filter);
    }

    if ($fn === 'wp_http_validate_url') {
        $res = wp_http_validate_url($input['url'] ?? '');
        $results[] = ['id' => $case['id'], 'result' => $res];
    } elseif ($fn === 'WP_Http::make_absolute_url') {
        $res = WP_Http::make_absolute_url($input['relative'] ?? '', $input['base'] ?? '');
        $results[] = ['id' => $case['id'], 'result' => $res];
    } elseif ($fn === 'WP_Http::is_ip_address') {
        $res = WP_Http::is_ip_address($input['ip'] ?? '');
        $results[] = ['id' => $case['id'], 'result' => $res];
    } elseif ($fn === 'wp_remote_request') {
        $url = $input['url'] ?? '';
        $method = strtoupper($input['method'] ?? 'GET');
        $safe = !empty($input['safe']);
        $req_args = ['method' => $method];
        if (isset($input['redirection'])) {
            $req_args['redirection'] = (int) $input['redirection'];
        }
        if (isset($input['body'])) {
            $req_args['body'] = (string) $input['body'];
        }
        if (isset($input['headers']) && is_array($input['headers'])) {
            $req_args['headers'] = $input['headers'];
        }

        if ($safe) {
            $resp = match ($method) {
                'GET' => wp_safe_remote_get($url, $req_args),
                'POST' => wp_safe_remote_post($url, $req_args),
                'HEAD' => wp_safe_remote_head($url, $req_args),
                default => wp_safe_remote_request($url, $req_args),
            };
        } else {
            $resp = match ($method) {
                'GET' => wp_remote_get($url, $req_args),
                'POST' => wp_remote_post($url, $req_args),
                'HEAD' => wp_remote_head($url, $req_args),
                default => wp_remote_request($url, $req_args),
            };
        }

        if (is_wp_error($resp)) {
            $results[] = [
                'id' => $case['id'],
                'result' => [
                    'ok' => false,
                    'code' => $resp->get_error_code(),
                    'message' => $resp->get_error_message(),
                ],
            ];
        } else {
            $raw_headers = wp_remote_retrieve_headers($resp);
            $headers_arr = [];
            foreach ($raw_headers as $k => $v) {
                $headers_arr[strtolower((string) $k)] = $v;
            }
            ksort($headers_arr);
            $cookies = [];
            foreach (wp_remote_retrieve_cookies($resp) as $cookie) {
                $cookies[] = [
                    'name' => $cookie->name,
                    'value' => $cookie->value,
                    'path' => $cookie->path,
                ];
            }
            $results[] = [
                'id' => $case['id'],
                'result' => [
                    'ok' => true,
                    'code' => (int) wp_remote_retrieve_response_code($resp),
                    'message' => (string) wp_remote_retrieve_response_message($resp),
                    'body' => (string) wp_remote_retrieve_body($resp),
                    'headers' => $headers_arr,
                    'cookies' => $cookies,
                ],
            ];
        }
    } elseif ($fn === 'wp_remote_fopen') {
        $res = wp_remote_fopen($input['url'] ?? '');
        $results[] = ['id' => $case['id'], 'result' => $res];
    } elseif ($fn === 'wp_remote_retrieve_cookie') {
        $resp = wp_remote_get($input['url'] ?? '');
        $cookie = is_wp_error($resp) ? '' : wp_remote_retrieve_cookie($resp, $input['cookie_name'] ?? '');
        if ($cookie instanceof WP_Http_Cookie) {
            $res = ['name' => $cookie->name, 'value' => $cookie->value, 'path' => $cookie->path];
        } else {
            $res = null;
        }
        $results[] = ['id' => $case['id'], 'result' => $res];
    } elseif ($fn === 'wp_remote_retrieve_cookie_value') {
        $resp = wp_remote_get($input['url'] ?? '');
        $val = is_wp_error($resp) ? '' : wp_remote_retrieve_cookie_value($resp, $input['cookie_name'] ?? '');
        $results[] = ['id' => $case['id'], 'result' => $val === '' ? null : $val];
    } elseif ($fn === 'wp_oembed_add_provider') {
        $format = (string) ($input['format'] ?? '');
        $provider = (string) ($input['provider'] ?? '');
        $regex = !empty($input['regex']);
        wp_oembed_add_provider($format, $provider, $regex);
        $oembed = _wp_oembed_get_object();
        $res = $oembed->get_provider($input['url'] ?? '', ['discover' => false]);
        wp_oembed_remove_provider($format);
        $results[] = ['id' => $case['id'], 'result' => $res];
    } elseif ($fn === 'wp_oembed_remove_provider') {
        $format = (string) ($input['format'] ?? '');
        $removed = wp_oembed_remove_provider($format);
        $oembed = _wp_oembed_get_object();
        $res = $oembed->get_provider($input['url'] ?? '', ['discover' => false]);
        $results[] = ['id' => $case['id'], 'result' => ['removed' => $removed, 'provider' => $res]];
    } elseif ($fn === 'WP_oEmbed::get_provider') {
        $oembed = new WP_oEmbed();
        $res = $oembed->get_provider($input['url'] ?? '', ['discover' => $input['discover'] ?? true]);
        $results[] = ['id' => $case['id'], 'result' => $res];
    } elseif ($fn === 'WP_oEmbed::get_data') {
        $oembed = new WP_oEmbed();
        $res = $oembed->get_data($input['url'] ?? '', ['discover' => $input['discover'] ?? true]);
        $results[] = ['id' => $case['id'], 'result' => $res === false ? false : (array) $res];
    } elseif ($fn === 'WP_oEmbed::get_html') {
        $oembed = new WP_oEmbed();
        $res = $oembed->get_html($input['url'] ?? '', ['discover' => $input['discover'] ?? true]);
        $results[] = ['id' => $case['id'], 'result' => $res];
    } elseif ($fn === 'wp_oembed_get') {
        $res = wp_oembed_get($input['url'] ?? '', ['discover' => $input['discover'] ?? true]);
        $results[] = ['id' => $case['id'], 'result' => $res];
    } elseif ($fn === 'wp_oembed_ensure_format') {
        $res = wp_oembed_ensure_format($input['format'] ?? '');
        $results[] = ['id' => $case['id'], 'result' => $res];
    } elseif ($fn === 'WP_HTTP_Proxy') {
        if (!defined('WP_PROXY_HOST') && isset($input['proxy_host'])) {
            define('WP_PROXY_HOST', (string) $input['proxy_host']);
        }
        if (!defined('WP_PROXY_PORT') && isset($input['proxy_port'])) {
            define('WP_PROXY_PORT', (int) $input['proxy_port']);
        }
        if (!defined('WP_PROXY_USERNAME') && isset($input['proxy_username'])) {
            define('WP_PROXY_USERNAME', (string) $input['proxy_username']);
        }
        if (!defined('WP_PROXY_PASSWORD') && isset($input['proxy_password'])) {
            define('WP_PROXY_PASSWORD', (string) $input['proxy_password']);
        }
        if (!defined('WP_PROXY_BYPASS_HOSTS') && isset($input['proxy_bypass_hosts'])) {
            define('WP_PROXY_BYPASS_HOSTS', (string) $input['proxy_bypass_hosts']);
        }
        $site_filter = null;
        if (is_string($home)) {
            $site_filter = static function () use ($home) {
                return $home;
            };
            add_filter('option_siteurl', $site_filter);
        }
        $proxy = new WP_HTTP_Proxy();
        $res = [
            'is_enabled' => $proxy->is_enabled(),
            'use_authentication' => $proxy->use_authentication(),
            'host' => $proxy->host(),
            'port' => $proxy->port(),
            'username' => $proxy->username(),
            'password' => $proxy->password(),
            'authentication' => $proxy->authentication(),
            'authentication_header' => $proxy->authentication_header(),
            'send_through_proxy' => $proxy->send_through_proxy($input['url'] ?? ''),
        ];
        if ($site_filter !== null) {
            remove_filter('option_siteurl', $site_filter);
        }
        $results[] = ['id' => $case['id'], 'result' => $res];
    }

    if ($home_filter !== null) {
        remove_filter('option_home', $home_filter);
    }
}

file_put_contents($output_path, json_encode($results, JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE));
