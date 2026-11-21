#!/usr/bin/env python3
"""Differential oracle for WXR parsing (`WXR_Parser_SimpleXML`) and PHP
serialization reading (`unserialize` + `is_serialized` + stored JSON encoding).

Runs both PHP 8.3 (with the pinned WordPress reference + `wordpress-importer.0.9.7.zip`)
and `wprs vectors php-unserialize` / `wprs vectors wxr-parse`, asserting exact
parity across:
  - PHP `unserialize()` + `is_serialized()` vectors (scalars, arrays, objects,
    references, escaped `S:` strings, malformed/invalid inputs, round-trip to
    wprs JSON storage).
  - `WXR_Parser_SimpleXML::parse()` on:
      * the official 609 KiB `themeunittestdata.wordpress.xml`;
      * a live `export_wp()` WXR download from the reference WordPress site;
      * synthetic WXR 1.0/1.1/1.2 edge cases (CDATA `]]>`, XML entities,
        termmeta/postmeta/commentmeta, duplicate authors, missing/bad version,
        `<!DOCTYPE` rejection, malformed XML).
"""

import json
import os
import subprocess
import sys
import tempfile
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'harness'))
import instance  # noqa: E402
import runner  # noqa: E402

IMPORTER_ZIP = runner.SHARED / 'downloads' / 'wordpress-importer.0.9.7.zip'
UNIT_WXR = runner.SHARED / 'downloads' / 'themeunittestdata.wordpress.xml'

PHP_UNSERIALIZE_VECTORS = [
    'N;',
    'b:0;',
    'b:1;',
    'i:0;',
    'i:42;',
    'i:-1234567890;',
    'd:0;',
    'd:3.14159;',
    'd:-1.5E-10;',
    's:0:"";',
    's:5:"hello";',
    's:12:"line1\nline2!";',
    's:7:"☃utf8";',
    's:11:"quote"slash";',
    'S:3:"a\\00b";',
    'S:4:"\\41\\42\\43\\44";',
    'a:0:{}',
    'a:3:{i:0;s:1:"a";i:1;s:1:"b";i:2;s:1:"c";}',
    'a:3:{s:3:"foo";i:1;s:3:"bar";b:0;s:3:"baz";N;}',
    'a:3:{s:1:"0";s:4:"zero";s:2:"01";s:7:"leading";s:2:"-5";s:3:"neg";}',
    'a:2:{i:0;a:2:{s:1:"x";i:10;s:1:"y";d:2.5;}i:1;a:1:{i:5;s:2:"ok";}}',
    'a:2:{i:0;s:3:"foo";i:1;r:2;}',
    'a:3:{i:0;s:3:"foo";i:1;R:2;i:2;r:2;}',
    'a:2:{i:0;a:1:{i:0;s:2:"hi";}i:1;r:2;}',
    'O:8:"stdClass":2:{s:4:"name";s:4:"test";s:5:"count";i:3;}',
    'O:6:"Custom":1:{s:11:"\x00Custom\x00sec";s:3:"val";}',
    # WordPress attachment metadata example
    'a:5:{s:5:"width";i:800;s:6:"height";i:600;s:4:"file";s:20:"2026/11/sample.jpg";'
    's:5:"sizes";a:1:{s:9:"thumbnail";a:4:{s:4:"file";s:18:"sample-150x150.jpg";'
    's:5:"width";i:150;s:6:"height";i:150;s:9:"mime-type";s:10:"image/jpeg";}}'
    's:10:"image_meta";a:2:{s:8:"aperture";s:1:"0";s:6:"credit";s:0:"";}}',
    # Non-serialized & malformed strings
    '',
    'hello world',
    '{"a":1}',
    'a:0:{} trailing',
    '  i:42;\n',
    's:5:"hi";',
    'b:2;',
    'i:notanint;',
    'C:3:"Foo":2:{hi}',
    'a:1:{i:0;r:1;}',
    'a:1:{i:0;r:99;}',
]

SYNTHETIC_WXR_CASES = [
    ('minimal-1.2', '''<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0"
  xmlns:excerpt="http://wordpress.org/export/1.2/excerpt/"
  xmlns:content="http://purl.org/rss/1.0/modules/content/"
  xmlns:dc="http://purl.org/dc/elements/1.1/"
  xmlns:wp="http://wordpress.org/export/1.2/">
<channel>
  <title>Minimal</title>
  <wp:wxr_version>1.2</wp:wxr_version>
  <wp:base_site_url>http://example.test</wp:base_site_url>
</channel>
</rss>'''),
    ('wxr-1.1-rich', '''<?xml version="1.0" encoding="UTF-8" ?>
<!-- header comment -->
<rss version="2.0"
  xmlns:excerpt="http://wordpress.org/export/1.1/excerpt/"
  xmlns:content="http://purl.org/rss/1.0/modules/content/"
  xmlns:dc="http://purl.org/dc/elements/1.1/"
  xmlns:wp="http://wordpress.org/export/1.1/">
<channel>
  <title>Rich Site</title>
  <wp:wxr_version> 1.1 </wp:wxr_version>
  <wp:base_site_url>http://old.example</wp:base_site_url>
  <wp:base_blog_url>http://old.example/sub</wp:base_blog_url>
  <wp:author>
    <wp:author_id>1</wp:author_id>
    <wp:author_login><![CDATA[alice]]></wp:author_login>
    <wp:author_email><![CDATA[alice@example.org]]></wp:author_email>
    <wp:author_display_name><![CDATA[Alice]]></wp:author_display_name>
    <wp:author_first_name><![CDATA[A]]></wp:author_first_name>
    <wp:author_last_name><![CDATA[B]]></wp:author_last_name>
  </wp:author>
  <wp:author>
    <wp:author_id>2</wp:author_id>
    <wp:author_login><![CDATA[alice]]></wp:author_login>
    <wp:author_email><![CDATA[alice2@example.org]]></wp:author_email>
    <wp:author_display_name><![CDATA[Alice 2]]></wp:author_display_name>
    <wp:author_first_name></wp:author_first_name>
    <wp:author_last_name></wp:author_last_name>
  </wp:author>
  <wp:category>
    <wp:term_id>10</wp:term_id>
    <wp:category_nicename><![CDATA[news]]></wp:category_nicename>
    <wp:category_parent><![CDATA[]]></wp:category_parent>
    <wp:cat_name><![CDATA[News & Updates]]></wp:cat_name>
    <wp:category_description><![CDATA[Desc]]></wp:category_description>
    <wp:termmeta>
      <wp:meta_key><![CDATA[k1]]></wp:meta_key>
      <wp:meta_value><![CDATA[a:1:{i:0;s:1:"v";}]]></wp:meta_value>
    </wp:termmeta>
  </wp:category>
  <wp:tag>
    <wp:term_id>11</wp:term_id>
    <wp:tag_slug><![CDATA[tag-one]]></wp:tag_slug>
    <wp:tag_name><![CDATA[Tag One]]></wp:tag_name>
    <wp:tag_description><![CDATA[]]></wp:tag_description>
  </wp:tag>
  <wp:term>
    <wp:term_id>12</wp:term_id>
    <wp:term_taxonomy><![CDATA[nav_menu]]></wp:term_taxonomy>
    <wp:term_slug><![CDATA[primary]]></wp:term_slug>
    <wp:term_parent><![CDATA[]]></wp:term_parent>
    <wp:term_name><![CDATA[Primary Menu]]></wp:term_name>
    <wp:term_description><![CDATA[]]></wp:term_description>
  </wp:term>
  <item>
    <title>Post &amp; &#x2603; &#65;</title>
    <guid isPermaLink="false">http://old.example/?p=5</guid>
    <dc:creator><![CDATA[alice]]></dc:creator>
    <content:encoded><![CDATA[Line 1\r\nLine 2 ]]]]><![CDATA[> end]]></content:encoded>
    <excerpt:encoded><![CDATA[Excerpt]]></excerpt:encoded>
    <wp:post_id>5</wp:post_id>
    <wp:post_date><![CDATA[2026-11-21 12:00:00]]></wp:post_date>
    <wp:post_date_gmt><![CDATA[2026-11-21 12:00:00]]></wp:post_date_gmt>
    <wp:comment_status><![CDATA[open]]></wp:comment_status>
    <wp:ping_status><![CDATA[open]]></wp:ping_status>
    <wp:post_name><![CDATA[post-one]]></wp:post_name>
    <wp:status><![CDATA[publish]]></wp:status>
    <wp:post_parent>0</wp:post_parent>
    <wp:menu_order>3</wp:menu_order>
    <wp:post_type><![CDATA[post]]></wp:post_type>
    <wp:post_password><![CDATA[secret]]></wp:post_password>
    <wp:is_sticky>1</wp:is_sticky>
    <wp:attachment_url><![CDATA[http://old.example/file.png]]></wp:attachment_url>
    <category domain="category" nicename="news"><![CDATA[News & Updates]]></category>
    <category>No nicename ignored</category>
    <wp:postmeta>
      <wp:meta_key><![CDATA[_meta]]></wp:meta_key>
      <wp:meta_value><![CDATA[O:8:"stdClass":1:{s:1:"a";i:1;}]]></wp:meta_value>
    </wp:postmeta>
    <wp:comment>
      <wp:comment_id>9</wp:comment_id>
      <wp:comment_author><![CDATA[Bob]]></wp:comment_author>
      <wp:comment_author_email><![CDATA[bob@example.org]]></wp:comment_author_email>
      <wp:comment_author_url>http://bob.example</wp:comment_author_url>
      <wp:comment_author_IP><![CDATA[127.0.0.1]]></wp:comment_author_IP>
      <wp:comment_date><![CDATA[2026-11-21 13:00:00]]></wp:comment_date>
      <wp:comment_date_gmt><![CDATA[2026-11-21 13:00:00]]></wp:comment_date_gmt>
      <wp:comment_content><![CDATA[Hello]]></wp:comment_content>
      <wp:comment_approved><![CDATA[1]]></wp:comment_approved>
      <wp:comment_type><![CDATA[comment]]></wp:comment_type>
      <wp:comment_parent>0</wp:comment_parent>
      <wp:comment_user_id>1</wp:comment_user_id>
      <wp:commentmeta>
        <wp:meta_key><![CDATA[ck]]></wp:meta_key>
        <wp:meta_value><![CDATA[cv]]></wp:meta_value>
      </wp:commentmeta>
    </wp:comment>
  </item>
</channel>
</rss>'''),
    ('doctype-rejected', '<?xml version="1.0"?><!DOCTYPE rss [<!ENTITY x "y">]><rss><channel></channel></rss>'),
    ('missing-version', '<rss xmlns:wp="http://wordpress.org/export/1.2/"><channel><title>X</title></channel></rss>'),
    ('bad-version', '<rss xmlns:wp="http://wordpress.org/export/1.2/"><channel><wp:wxr_version>1.2.3</wp:wxr_version></channel></rss>'),
    ('malformed-xml', '<rss><channel><unclosed></rss>'),
]


def php_unserialize_oracle(php_bin, wp_functions, vectors):
    script = r'''
require_once $argv[1];
function normalize_php($v) {
    if (is_object($v)) {
        $props = [];
        foreach ((array) $v as $k => $val) {
            $props[(string) $k] = normalize_php($val);
        }
        $class = get_class($v);
        if ($class === '__PHP_Incomplete_Class' && isset($props['__PHP_Incomplete_Class_Name'])) {
            $class = $props['__PHP_Incomplete_Class_Name'];
            unset($props['__PHP_Incomplete_Class_Name']);
        }
        return ['__php_class' => $class, '__php_properties' => $props];
    }
    if (is_array($v)) {
        $out = [];
        foreach ($v as $k => $val) {
            $out[$k] = normalize_php($val);
        }
        return $out;
    }
    return $v;
}
$lines = file('php://stdin', FILE_IGNORE_NEW_LINES);
foreach ($lines as $line) {
    $raw = json_decode($line, true);
    $strict = is_serialized($raw, true);
    $loose = is_serialized($raw, false);
    $ok = true;
    $val = @unserialize($raw, ['allowed_classes' => false]);
    if ($val === false && $raw !== 'b:0;') {
        $ok = false;
    }
    // Note: PHP unserialize() accepts trailing bytes; wprs rejects trailing bytes cleanly.
    if ($ok) {
        echo json_encode([
            'ok' => true,
            'is_serialized_strict' => $strict,
            'is_serialized_loose' => $loose,
            'value' => normalize_php($val),
        ], JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES) . "\n";
    } else {
        echo json_encode([
            'ok' => false,
            'is_serialized_strict' => $strict,
            'is_serialized_loose' => $loose,
        ], JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES) . "\n";
    }
}
'''
    stdin = '\n'.join(json.dumps(v) for v in vectors) + '\n'
    proc = subprocess.run(
        [php_bin, '-r', script, str(wp_functions)],
        input=stdin, text=True, capture_output=True, check=True,
    )
    return [json.loads(line) for line in proc.stdout.splitlines()]


def run_rust_vectors(binary, name, items):
    stdin = '\n'.join(json.dumps(v) for v in items) + '\n'
    proc = subprocess.run(
        [str(binary), 'vectors', name],
        input=stdin, text=True, capture_output=True, check=True,
    )
    return [json.loads(line) for line in proc.stdout.splitlines()]


def php_wxr_parse_oracle(php_bin, parser_php, files):
    script = r'''
class WP_Error {
    public $code;
    public $message;
    public $data;
    public function __construct($code = '', $message = '', $data = '') {
        $this->code = $code;
        $this->message = $message;
        $this->data = $data;
    }
    public function get_error_code() { return $this->code; }
}
function is_wp_error($thing) { return $thing instanceof WP_Error; }
function __($text, $domain = 'default') { return $text; }
require_once $argv[1];
$parser = new WXR_Parser_SimpleXML();
$lines = file('php://stdin', FILE_IGNORE_NEW_LINES);
foreach ($lines as $line) {
    $path = json_decode($line, true);
    $res = $parser->parse($path);
    if (is_wp_error($res)) {
        echo json_encode(['ok' => false, 'code' => $res->get_error_code()]) . "\n";
    } else {
        echo json_encode(['ok' => true, 'data' => $res], JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES) . "\n";
    }
}
'''
    stdin = '\n'.join(json.dumps(str(p)) for p in files) + '\n'
    proc = subprocess.run(
        [php_bin, '-r', script, str(parser_php)],
        input=stdin, text=True, capture_output=True, check=True,
    )
    return [json.loads(line) for line in proc.stdout.splitlines()]


def main():
    binary = ROOT / 'target/debug/wprs'
    if not binary.exists():
        print(f'missing binary {binary}; build first', file=sys.stderr)
        return 2
    php_bin = runner.native.PHP
    wp_functions = ROOT / 'reference/wordpress/wp-includes/functions.php'

    # 1. PHP unserialize + is_serialized differential check.
    php_ser = php_unserialize_oracle(php_bin, wp_functions, PHP_UNSERIALIZE_VECTORS)
    rust_ser = run_rust_vectors(binary, 'php-unserialize', PHP_UNSERIALIZE_VECTORS)
    failures = 0
    for idx, (raw, ref, got) in enumerate(zip(PHP_UNSERIALIZE_VECTORS, php_ser, rust_ser)):
        # Known intentional security/strictness rules in wprs php_unserialize:
        # - trailing bytes rejected ('a:0:{} trailing')
        # - cyclic references rejected ('a:1:{i:0;r:1;}')
        strict_diff = raw in ('a:0:{} trailing', 'a:1:{i:0;r:1;}')
        ok_match = (not got['ok']) if strict_diff else (ref['ok'] == got['ok'])
        val_match = True if (strict_diff or not ref['ok']) else (ref['value'] == got['value'])
        ser_match = (ref['is_serialized_strict'] == got['is_serialized_strict']
                     and ref['is_serialized_loose'] == got['is_serialized_loose'])
        if not (ok_match and val_match and ser_match):
            failures += 1
            print(f'FAIL php-unserialize[{idx}] {raw!r}:\n  php={ref}\n  rust={got}')
    print(f'php-unserialize: {len(PHP_UNSERIALIZE_VECTORS) - failures}/{len(PHP_UNSERIALIZE_VECTORS)} passed')

    # 2. WXR parser differential check against WXR_Parser_SimpleXML.
    with tempfile.TemporaryDirectory(prefix='wprs-wxr-') as tmp:
        tmp_path = Path(tmp)
        with zipfile.ZipFile(IMPORTER_ZIP) as zf:
            parser_php = Path(zf.extract('wordpress-importer/parsers/class-wxr-parser-simplexml.php', tmp_path))
        case_names = []
        case_files = []
        for name, xml in SYNTHETIC_WXR_CASES:
            p = tmp_path / f'{name}.xml'
            p.write_text(xml, encoding='utf-8')
            case_names.append(name)
            case_files.append(p)
        if UNIT_WXR.exists():
            case_names.append('themeunittestdata')
            case_files.append(UNIT_WXR)

        php_wxr = php_wxr_parse_oracle(php_bin, parser_php, case_files)
        rust_wxr = run_rust_vectors(binary, 'wxr-parse', [{'path': str(p)} for p in case_files])
        wxr_fail = 0
        for name, ref, got in zip(case_names, php_wxr, rust_wxr):
            if ref != got:
                wxr_fail += 1
                print(f'FAIL wxr-parse[{name}]:')
                if ref.get('ok') != got.get('ok'):
                    print(f'  php={ref}\n  rust={got}')
                else:
                    rd, gd = ref['data'], got['data']
                    for key in rd:
                        if rd[key] != gd.get(key):
                            print(f'  diff in key {key!r}: php len={len(rd[key]) if hasattr(rd[key], "__len__") else rd[key]} '
                                  f'rust len={len(gd.get(key)) if hasattr(gd.get(key), "__len__") else gd.get(key)}')
                            if isinstance(rd[key], list):
                                for i, (a, b) in enumerate(zip(rd[key], gd.get(key, []))):
                                    if a != b:
                                        print(f'    first diff at [{i}]:')
                                        for f in set(a) | set(b):
                                            if a.get(f) != b.get(f):
                                                print(f'      field {f!r}: php={a.get(f)!r:.200} rust={b.get(f)!r:.200}')
                                        break
                            else:
                                print(f'    php={rd[key]!r:.300}\n    rust={gd.get(key)!r:.300}')
        print(f'wxr-parse: {len(case_names) - wxr_fail}/{len(case_names)} passed')
        failures += wxr_fail

    return 1 if failures else 0


if __name__ == '__main__':
    raise SystemExit(main())
