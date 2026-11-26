"""Random requests for the theme-api:vars suite: vars.php's $pagenow,
browser and server globals, wp_is_mobile(), user_can_richedit(),
wp_default_editor() and _wp_customize_loader_settings()."""
import random

SELF = [None, '', '/index.php', '/wp-admin/', '/wp-admin/index.php', '/wp-admin/edit.php', '/wp-admin/Post-New.PHP',
        '/wp-admin/network/', '/wp-admin/network/sites.php', '/wp-admin/user/profile.php', '/wp-admin/themes/index.php',
        '/wp-admin/edit.php?x=1', '/blog/wp-login.php', '/wp-login.php/extra', '/x/y', '/WP-ADMIN/Options.php',
        '/wp-admin/index', '/a.php/b.php', '/wp-admin//tools.php/', '/feed.PHP?x', '/wp-admin/network']
UA = [None, '', 'Lynx/2.8.9', 'Mozilla/5.0 (Windows NT 10.0) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0 Safari/537.36',
      'Mozilla/5.0 (Windows NT 10.0) AppleWebKit/537.36 Chrome/120.0 Safari/537.36 Edg/120.0',
      'Opera/9.80 (Windows NT 6.1) Presto/2.12', 'Mozilla/5.0 Chrome/99 OPR/85.0', 'Opera/9.80 (Android; Opera Mini/7.6)',
      'Mozilla/5.0 (Macintosh) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Safari/605.1.15',
      'Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X) AppleWebKit/605.1.15 Mobile/15E148 Safari/604.1',
      'Mozilla/5.0 (iPad; CPU OS 9_0) AppleWebKit/533.1 Mobile Safari/533.1',
      'Mozilla/5.0 (Linux; Android 14) AppleWebKit/537.36 Chrome/120 Mobile Safari/537.36',
      'Mozilla/5.0 (compatible; MSIE 10.0; Windows NT 6.1; Trident/6.0)', 'Mozilla/5.0 (Windows NT 6.1; Trident/7.0; rv:11.0) like Gecko',
      'Mozilla/4.0 (compatible; MSIE 5.2; Mac_PowerPC)', 'Mozilla/5.0 (X11; Linux x86_64; rv:120.0) Gecko/20100101 Firefox/120.0',
      'Mozilla/4.08 [en] (WinNT; Nav)', 'Mozilla/5.0 (Kindle Fire) Silk/3.0 Safari', 'BlackBerry9700', 'curl/8.0',
      'Mozilla/5.0 (Windows) AppleWebKit Chrome/30 chromeframe/30', 'SAFARI mobile', 'Mozilla/5.0 Safari AppleWebKit/533']
SOFTWARE = [None, '', 'Apache/2.4.58', 'nginx/1.25', 'Microsoft-IIS/10.0', 'Microsoft-IIS/6.0', 'ExpressionDevServer/1.0',
            'LiteSpeed', 'Caddy', 'FrankenPHP', 'PHP 8.4 Development Server', 'Apache Microsoft-IIS/8']
HINT = [None, None, None, '?1', '?0', '']


def program(rng):
    user = rng.choice([0, 0, 1, 1, 2])
    cookies = {}
    if user and rng.random() < 0.6:
        cookies[f'wp-settings-{user}'] = rng.choice(['editor=html', 'editor=tinymce&hidetb=1', 'editor=test', 'editor=bogus',
                                                      'editor=html&x[]=1', 'noeq', '', 'editor=html%20'])
    return {'ops': [{'op': 'vars', 'php_self': rng.choice(SELF), 'ua': rng.choice(UA), 'software': rng.choice(SOFTWARE),
                     'mobile_hint': rng.choice(HINT), 'area': rng.choice([None, None, 'site', 'network', 'user']),
                     'user': user, 'cookies': cookies,
                     'loader_data': rng.choice([None, None, 'var a = 1;', '0'])}]}


def programs(count=800, seed=7117):
    rng = random.Random(seed)
    return [program(rng) for _ in range(count)] + [{'ops': [{'op': 'default_supports'}]}]
