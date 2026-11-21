"""WP-CLI-compatible commands (`wprs wp`, docs/adr/0016) against the pinned
WP-CLI 2.11.0 phar.

Each case is a list of invocations run in order on the reference
(`wp --path=<reference site> ...`) and on the target
(`wprs wp --config=<target config> --path=<checkout> ...`). A case passes
when every invocation's stdout, stderr and exit code are identical and the
whole-database snapshot comparison passes afterwards. Nothing is
normalised. The reference is saved before the suite and restored after it;
a case whose databases differ re-transfers the reference before the next.
All mutation is restricted to the named disposable fixture databases.
"""

import json
import os
from pathlib import Path
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import fixed_clock  # noqa: E402

# (case name, [invocation]); an invocation is an argv list or
# {'argv': [...], 'stdin': text, 'clock': True}; 'clock' runs both programs
# on the harness's fixed clock, for invocations that write the time.
CASES = [
    ('option:usage', [['option'], ['option', 'get'], ['option', 'update'], ['option', 'delete'],
                      ['option', 'add'], ['option', 'set-autoload', 'blogname'], ['option', 'gte', 'x'],
                      ['option', 'foo']]),
    ('option:get', [['option', 'get', 'blogname'], ['option', 'get', 'blogname', '--format=json'],
                    ['option', 'get', 'wprs_fixture_ids'], ['option', 'get', 'wprs_fixture_ids', '--format=json'],
                    ['option', 'get', 'wprs_fixture_ids', '--format=var_export'],
                    ['option', 'get', 'posts_per_page'], ['option', 'get', 'posts_per_page', '--format=json'],
                    ['option', 'get', 'home'], ['option', 'get', 'home', '--format=json'],
                    ['option', 'get', 'sticky_posts'], ['option', 'get', 'wprs_missing_option'],
                    ['option', 'get', 'blogname', '--format'], ['option', 'get', 'blogname', '--format=xml'],
                    ['option', 'get', 'blogname', '--formt=json'], ['option', 'get', 'blogname', 'extra'],
                    ['option', 'get', 'blogname', '--quiet'], ['option', 'get', 'wprs_missing_option', '--quiet']]),
    ('option:add', [['option', 'add', 'harness_cli_plain', 'plain <b>value</b> & "quotes"'],
                    ['option', 'add', 'harness_cli_plain', 'again'],
                    ['option', 'get', 'harness_cli_plain'],
                    ['option', 'add', 'harness_cli_json', '{"a":[1,2,{"b":null}],"c":"it\'s \\\\ here","d":true}',
                     '--format=json', '--autoload=no'],
                    ['option', 'get', 'harness_cli_json'], ['option', 'get', 'harness_cli_json', '--format=json'],
                    ['option', 'get-autoload', 'harness_cli_json'],
                    ['option', 'add', 'harness_cli_list', '[3,"x",false]', '--format=json', '--autoload=off'],
                    ['option', 'get', 'harness_cli_list'],
                    ['option', 'add', 'harness_cli_bad', '{nope', '--format=json'],
                    ['option', 'add', 'harness_cli_null', 'null', '--format=json'],
                    {'argv': ['option', 'add', 'harness_cli_stdin'], 'stdin': 'from\nstdin\n'},
                    ['option', 'get', 'harness_cli_stdin'],
                    ['option', 'add', 'harness_cli_quiet', 'q', '--quiet'],
                    ['option', 'add', 'harness_cli_bad_autoload', 'x', '--autoload=maybe']]),
    ('option:update', [['option', 'update', 'blogdescription', 'A new tagline'],
                       ['option', 'update', 'blogdescription', 'A new tagline'],
                       ['option', 'set', 'blogdescription', 'Through the alias'],
                       ['option', 'update', 'blogdescription', 'Through the alias', '--autoload=on'],
                       ['option', 'update', 'posts_per_page', '7'],
                       ['option', 'update', 'posts_per_page', 'seven'],
                       ['option', 'update', 'harness_cli_new', 'created by update'],
                       ['option', 'get-autoload', 'harness_cli_new'],
                       ['option', 'update', 'harness_cli_new', '{"k":"v"}', '--format=json', '--autoload=off'],
                       ['option', 'get', 'harness_cli_new'],
                       ['option', 'get-autoload', 'harness_cli_new'],
                       {'argv': ['option', 'update', 'harness_cli_stdin'], 'stdin': 'piped'},
                       ['option', 'update', 'harness_cli_x', 'y', '--format=xml'],
                       ['option', 'update', 'harness_cli_x', 'y', '--autoload=maybe']]),
    ('option:autoload', [['option', 'get-autoload', 'blogname'], ['option', 'get-autoload', 'wprs_missing_option'],
                         ['option', 'set-autoload', 'blogname', 'on'],
                         ['option', 'set-autoload', 'blogname', 'off'],
                         ['option', 'get-autoload', 'blogname'],
                         ['option', 'set-autoload', 'blogname', 'yes'],
                         ['option', 'get-autoload', 'blogname'],
                         ['option', 'set-autoload', 'wprs_missing_option', 'on'],
                         ['option', 'set-autoload', 'blogname', 'maybe']]),
    ('option:delete', [['option', 'add', 'harness_cli_gone', 'x'],
                       ['option', 'delete', 'harness_cli_gone', 'wprs_missing_option', 'harness_cli_gone'],
                       ['option', 'get', 'harness_cli_gone'],
                       ['option', 'delete', 'wprs_missing_option', '--quiet']]),
    ('option:list', [['option', 'list'], ['option', 'list', '--format=json'], ['option', 'list', '--format=csv'],
                     ['option', 'list', '--format=yaml'], ['option', 'list', '--format=count'],
                     ['option', 'list', '--format=total_bytes'], ['option', 'list', '--search=blog*'],
                     ['option', 'list', '--search=*name', '--format=csv'],
                     ['option', 'list', '--search=?ome', '--format=json'],
                     ['option', 'list', '--search=wprs_*', '--exclude=*ids', '--format=yaml'],
                     ['option', 'list', '--autoload=on', '--format=count'],
                     ['option', 'list', '--autoload=off', '--fields=option_name,autoload'],
                     ['option', 'list', '--autoload=maybe'],
                     ['option', 'list', '--transients', '--format=count'],
                     ['option', 'list', '--no-transients', '--format=count'],
                     ['option', 'list', '--search=blog*', '--fields=option_name,autoload,size_bytes', '--format=json'],
                     ['option', 'list', '--search=blog*', '--fields=option_name, size_bytes', '--format=csv'],
                     ['option', 'list', '--search=blog*', '--field=option_name'],
                     ['option', 'list', '--search=blog*', '--field=option_value', '--format=json'],
                     ['option', 'list', '--search=blog*', '--field=size_bytes', '--format=yaml'],
                     ['option', 'list', '--search=blog*', '--field=bogus'],
                     ['option', 'list', '--search=blog*', '--fields=option_name,bogus'],
                     ['option', 'list', '--search=nothing_matches_this', '--format=json'],
                     ['option', 'list', '--search=nothing_matches_this', '--format=total_bytes'],
                     ['option', 'list', '--search=nothing_matches_this', '--field=option_name', '--format=json'],
                     ['option', 'list', '--orderby=option_name', '--order=desc', '--format=csv'],
                     ['option', 'list', '--search=*_base', '--orderby=option_value', '--format=json'],
                     ['option', 'list', '--order=desc', '--format=yaml', '--search=s*'],
                     ['option', 'list', '--search=wprs_fixture*', '--unserialize', '--format=json'],
                     ['option', 'list', '--search=wprs_fixture*', '--unserialize', '--format=yaml'],
                     ['option', 'list', '--search=wprs_fixture*', '--unserialize'],
                     ['option', 'list', '--format=xml'], ['option', 'list', '--orderby=size_bytes']]),
    ('option:pluck', [['option', 'pluck', 'wprs_fixture_ids', '0'],
                      ['option', 'pluck', 'wprs_fixture_ids', '0', '--format=json'],
                      ['option', 'pluck', 'wprs_fixture_ids', '0', '--format=yaml'],
                      ['option', 'pluck', 'blogname', 'x'], ['option', 'pluck', 'wprs_missing_option', 'x'],
                      ['option', 'pluck', 'wprs_fixture_ids', 'nope'], ['option', 'pluck', 'blogname'],
                      ['option', 'add', 'harness_cli_nested', '{"a":{"b":[1,"two",{"c":null}],"5":"five","e":true}}',
                       '--format=json'],
                      ['option', 'pluck', 'harness_cli_nested', 'a'],
                      ['option', 'pluck', 'harness_cli_nested', 'a', 'b', '1'],
                      ['option', 'pluck', 'harness_cli_nested', 'a', 'b', '2', '--format=json'],
                      ['option', 'pluck', 'harness_cli_nested', 'a', 'b', '2', 'c'],
                      ['option', 'pluck', 'harness_cli_nested', 'a', '5'],
                      ['option', 'pluck', 'harness_cli_nested', 'a', '05'],
                      ['option', 'pluck', 'harness_cli_nested', 'a', 'e', '--format=yaml'],
                      ['option', 'pluck', 'harness_cli_nested', 'a', '--format=yaml'],
                      ['option', 'list', '--search=harness_cli_nested', '--format=csv'],
                      ['option', 'pluck', 'harness_cli_nested', 'a', '--format=xml']]),
    ('option:patch', [['option', 'patch'], ['option', 'patch', 'bogus', 'x', 'y', 'z'],
                      ['option', 'patch', 'update', 'harness_cli_patch'],
                      ['option', 'add', 'harness_cli_patch', '{"a":{"b":[1,2]},"c":"x","7":true}', '--format=json'],
                      ['option', 'patch', 'insert', 'harness_cli_patch', 'a', 'd', 'new'],
                      ['option', 'patch', 'insert', 'harness_cli_patch', 'a', 'b', '2', 'three'],
                      ['option', 'patch', 'insert', 'harness_cli_patch', 'a', 'b', '0', 'one'],
                      ['option', 'patch', 'update', 'harness_cli_patch', 'c', 'y'],
                      ['option', 'patch', 'update', 'harness_cli_patch', 'c', 'y'],
                      ['option', 'patch', 'update', 'harness_cli_patch', '7', 'seven'],
                      ['option', 'patch', 'update', 'harness_cli_patch', '07', 'x'],
                      ['option', 'patch', 'update', 'harness_cli_patch', 'a', 'b', '1', '{"z":[null,1.5]}',
                       '--format=json'],
                      ['option', 'patch', 'update', 'harness_cli_patch', 'missing', 'x'],
                      ['option', 'patch', 'insert', 'harness_cli_patch', 'q', 'r', 's'],
                      ['option', 'patch', 'insert', 'harness_cli_patch', 'c', 'sub', 'v'],
                      ['option', 'patch', 'update', 'harness_cli_patch', 'c', 'sub', 'v'],
                      ['option', 'patch', 'insert', 'harness_cli_patch', 'a', 'b', '5', '{bad', '--format=json'],
                      ['option', 'patch', 'update', 'harness_cli_patch', 'c'],
                      {'argv': ['option', 'patch', 'update', 'harness_cli_patch', 'c'], 'stdin': '  from stdin\n'},
                      {'argv': ['option', 'patch', 'update', 'harness_cli_patch', 'c'], 'stdin': '0'},
                      {'argv': ['option', 'patch', 'update', 'harness_cli_patch', 'c', 'arg'], 'stdin': '\n'},
                      {'argv': ['option', 'patch', 'insert', 'harness_cli_patch', 'a', 'e', 'ignored'],
                       'stdin': '{"k":[1]}'},
                      {'argv': ['option', 'patch', 'insert', 'harness_cli_patch', 'a', 'f', '--format=json'],
                       'stdin': '{"k":[1]}'},
                      ['option', 'patch', 'delete', 'harness_cli_patch', 'a', 'b', '1'],
                      ['option', 'patch', 'delete', 'harness_cli_patch', 'nope'],
                      ['option', 'patch', 'delete', 'harness_cli_patch', 'a', 'nope', 'deeper'],
                      ['option', 'patch', 'delete', 'harness_cli_patch', '7', '--quiet'],
                      ['option', 'get', 'harness_cli_patch', '--format=json'],
                      ['option', 'patch', 'update', 'wprs_missing_option', 'a', 'b'],
                      ['option', 'patch', 'insert', 'wprs_missing_option', 'a', 'b'],
                      ['option', 'patch', 'update', 'blogname', 'a', 'b'],
                      ['option', 'patch', 'update', 'harness_cli_patch', 'c', 'y', '--format=xml']]),
    ('post:get', [['post'], ['post', 'get'], ['post', 'get', '5'], ['post', 'get', '5', '--format=json'],
                  ['post', 'get', '5', '--format=csv'], ['post', 'get', '5', '--format=yaml'],
                  ['post', 'get', '2', '--fields=title,url,ID', '--format=json'],
                  ['post', 'get', '9', '--field=url'], ['post', 'get', '5', '--field=ID', '--format=json'],
                  ['post', 'get', '5', '--field=content'], ['post', 'get', '5', '--field=post_parent', '--format=yaml'],
                  ['post', 'get', '28', '--fields=guid, mime_type,parent,menu_order'],
                  ['post', 'get', '28', '--fields=guid,mime_type', '--format=csv'],
                  ['post', 'get', '12abc', '--field=title'], ['post', 'get', 'abc'], ['post', 'get', '9999'],
                  ['post', 'get', '-3'], ['post', 'get', '1e1', '--field=ID'], ['post', 'get', ' 5 ', '--field=ID'],
                  ['post', 'get', '5.9', '--field=ID'], ['post', 'get', '0'], ['post', 'get', '5', '--field=link'],
                  ['post', 'get', '5', '--fields=ID,bogus'], ['post', 'get', '5', '--fields=', '--format=json'],
                  ['post', 'get', '5', '--format=xml'], ['post', 'get', '26'], ['post', 'get', '51', '--format=json'],
                  ['post', 'get', '3', '--format=yaml'], ['post', 'get', '34', '--format=json'],
                  ['post', 'exists', '5'], ['post', 'exists', '5abc'], ['post', 'exists', '9999'],
                  ['post', 'exists', 'abc'], ['post', 'exists'], ['post', 'bogus'], ['post', 'gett', '5']]),
    ('post:list', [['post', 'list'], ['post', 'list', '--format=json'], ['post', 'list', '--format=csv'],
                   ['post', 'list', '--format=yaml', '--posts_per_page=3'], ['post', 'list', '--format=ids'],
                   ['post', 'list', '--format=count'], ['post', 'list', '--field=ID'],
                   ['post', 'list', '--post_type=page', '--fields=title,status,url'],
                   ['post', 'list', '--post_type=page,post', '--format=ids'],
                   ['post', 'list', '--post_type=any', '--format=count'],
                   ['post', 'list', '--post_type=attachment', '--fields=ID,guid,mime_type,parent', '--format=json'],
                   ['post', 'list', '--post__in=1,3,5', '--format=json'],
                   ['post', 'list', '--post__not_in=1,2', '--format=ids', '--orderby=ID', '--order=ASC'],
                   ['post', 'list', '--post_status=draft', '--fields=ID,post_status,filter'],
                   ['post', 'list', '--post_status=publish', '--format=count'],
                   ['post', 'list', '--author=1', '--posts_per_page=2', '--fields=ID,post_author,comment_count'],
                   ['post', 'list', '--s=hello', '--format=csv'], ['post', 'list', '--name=hello-world', '--field=url'],
                   ['post', 'list', '--post_type=nope', '--format=json'], ['post', 'list', '--post_type=nope'],
                   ['post', 'list', '--fields=ID,bogus'], ['post', 'list', '--format=xml'],
                   ['post', 'list', '--posts_per_page=2', '--paged=2', '--fields=ID,title', '--format=yaml']]),
    ('post:meta', [['post', 'meta'], ['post', 'meta', 'bogus'], ['post', 'meta', 'lst', '5'],
                   ['post', 'meta', 'list', '5'], ['post', 'meta', 'list', '5', '--format=json'],
                   ['post', 'meta', 'list', '5', '--unserialize', '--format=json'],
                   ['post', 'meta', 'list', '5', '--unserialize', '--format=yaml'],
                   ['post', 'meta', 'list', '5', '--format=csv', '--orderby=meta_key'],
                   ['post', 'meta', 'list', '13', '--orderby=meta_value', '--order=desc', '--format=csv'],
                   ['post', 'meta', 'list', '5', '--orderby=id', '--order=desc', '--format=yaml'],
                   ['post', 'meta', 'list', '5', '--keys=_pingme,wprs_structured', '--format=json'],
                   ['post', 'meta', 'list', '5', '--fields=id,meta_value', '--format=csv'],
                   ['post', 'meta', 'list', '5', '--fields=key,value', '--format=csv'],
                   ['post', 'meta', 'list', '5', '--field=meta_key'], ['post', 'meta', 'list', '5', '--format=count'],
                   ['post', 'meta', 'list', '1', '--format=json'], ['post', 'meta', 'list', '9999'],
                   ['post', 'meta', 'list', 'abc'], ['post', 'meta', 'list', '5', '--orderby=bogus'],
                   ['post', 'meta', 'get', '5', 'wprs_structured'],
                   ['post', 'meta', 'get', '5', 'wprs_structured', '--format=json'],
                   ['post', 'meta', 'get', '5', 'wprs_structured', '--format=yaml'],
                   ['post', 'meta', 'get', '5', 'wprs_json_string'], ['post', 'meta', 'get', '5', '_pingme'],
                   ['post', 'meta', 'get', '5', 'wprs_sql_empty'], ['post', 'meta', 'get', '5', 'wprs_sql_null'],
                   ['post', 'meta', 'get', '5', 'nope'], ['post', 'meta', 'get', '9999', 'x'],
                   ['post', 'meta', 'get', '5'],
                   ['post', 'meta', 'pluck', '5', 'wprs_structured', 'ordered', 'b'],
                   ['post', 'meta', 'pluck', '5', 'wprs_structured', 'list', '2', '--format=json'],
                   ['post', 'meta', 'pluck', '5', 'wprs_structured', 'mixed', '--format=yaml'],
                   ['post', 'meta', 'pluck', '5', 'wprs_structured', 'mixed', '3'],
                   ['post', 'meta', 'pluck', '5', 'wprs_structured', 'a'],
                   ['post', 'meta', 'pluck', '5', '_pingme', 'a'], ['post', 'meta', 'pluck', '5', 'nope', 'a'],
                   ['post', 'meta', 'delete', '5'], ['post', 'meta', 'delete', '9999', 'x'],
                   ['post', 'meta', 'clean-duplicates', '5', 'x'], ['post', 'meta', 'clean-duplicates', '13', '_wprs_cap_fixture'],
                   ['post', 'meta', 'set']]),
    ('post:meta-write', [['post', 'meta', 'add', '5', 'harness_cli_meta', 'first'],
                         ['post', 'meta', 'add', '5', 'harness_cli_meta', 'second'],
                         ['post', 'meta', 'add', '5', 'harness_cli_json', '{"a":[1,"two"],"b":{"c":null}}',
                          '--format=json'],
                         ['post', 'meta', 'add', '5', 'harness_cli_bad', '{nope', '--format=json'],
                         ['post', 'meta', 'add', '9999', 'harness_cli_meta', 'x'],
                         {'argv': ['post', 'meta', 'add', '5', 'harness_cli_stdin'], 'stdin': 'from stdin'},
                         ['post', 'meta', 'list', '5', '--format=json'],
                         ['post', 'meta', 'get', '5', 'harness_cli_meta'],
                         ['post', 'meta', 'update', '5', 'harness_cli_meta', 'first'],
                         ['post', 'meta', 'update', '5', 'harness_cli_meta', 'both'],
                         ['post', 'meta', 'list', '5', '--keys=harness_cli_meta', '--format=csv'],
                         ['post', 'meta', 'set', '5', 'harness_cli_new', 'created'],
                         ['post', 'meta', 'update', '5', 'harness_cli_new', '{"k":[true]}', '--format=json'],
                         ['post', 'meta', 'get', '5', 'harness_cli_new', '--format=json'],
                         ['post', 'meta', 'patch', 'insert', '5', 'harness_cli_json', 'b', 'd', 'new'],
                         ['post', 'meta', 'patch', 'update', '5', 'harness_cli_json', 'a', '0', 'one'],
                         ['post', 'meta', 'patch', 'update', '5', 'harness_cli_json', 'a', '0', 'one'],
                         ['post', 'meta', 'patch', 'update', '5', 'harness_cli_json', 'missing', 'x'],
                         ['post', 'meta', 'patch', 'insert', '5', 'harness_cli_meta', 'k', 'v'],
                         ['post', 'meta', 'patch', 'delete', '5', 'harness_cli_json', 'b', 'c'],
                         ['post', 'meta', 'patch', 'delete', '5', 'harness_cli_json', 'nope'],
                         {'argv': ['post', 'meta', 'patch', 'update', '5', 'harness_cli_json', 'a', '1'],
                          'stdin': '{"z":2}\n'},
                         {'argv': ['post', 'meta', 'patch', 'update', '5', 'harness_cli_json', 'a', '1',
                                   '--format=json'], 'stdin': '{"z":2}'},
                         ['post', 'meta', 'patch', 'insert', '5', 'harness_cli_json', 'n', '7'],
                         ['post', 'meta', 'get', '5', 'harness_cli_json', '--format=json'],
                         ['post', 'meta', 'list', '5', '--keys=harness_cli_json', '--unserialize', '--format=yaml'],
                         ['post', 'meta', 'delete', '5', 'harness_cli_meta', 'nope'],
                         ['post', 'meta', 'add', '5', 'harness_cli_meta', 'again'],
                         ['post', 'meta', 'delete', '5', 'harness_cli_meta', 'again'],
                         ['post', 'meta', 'list', '5', '--keys=harness_cli_meta', '--format=csv'],
                         ['post', 'meta', 'delete', '5', 'harness_cli_meta'],
                         ['post', 'meta', 'delete', '5', 'harness_cli_meta'],
                         ['post', 'meta', 'add', '19', 'harness_cli_rev', 'to parent'],
                         ['post', 'meta', 'list', '19', '--format=json'],
                         ['post', 'meta', 'list', '18', '--keys=harness_cli_rev', '--format=json'],
                         ['post', 'meta', 'update', '19', 'harness_cli_rev', 'changed'],
                         ['post', 'meta', 'get', '18', 'harness_cli_rev'],
                         ['post', 'meta', 'delete', '19', 'harness_cli_rev'],
                         ['post', 'meta', 'list', '6'],
                         ['post', 'meta', 'delete', '6', '--all'],
                         ['post', 'meta', 'delete', '6', '--all'],
                         ['post', 'meta', 'list', '6', '--format=count'],
                         ['post', 'meta', 'add', '7', 'harness_cli_dup', 'a'],
                         ['post', 'meta', 'add', '7', 'harness_cli_dup', 'b'],
                         ['post', 'meta', 'add', '7', 'harness_cli_dup', 'a'],
                         ['post', 'meta', 'add', '7', 'harness_cli_dup', 'a'],
                         ['post', 'meta', 'clean-duplicates', '7', 'harness_cli_dup'],
                         {'argv': ['post', 'meta', 'clean-duplicates', '7', 'harness_cli_dup'], 'stdin': 'n\n'},
                         {'argv': ['post', 'meta', 'clean-duplicates', '7abc', 'HARNESS_CLI_DUP'], 'stdin': 'Y\n'},
                         ['post', 'meta', 'clean-duplicates', '7', 'harness_cli_dup'],
                         ['post', 'meta', 'list', '7', '--format=csv']]),
    ('post:create', [
        {'argv': ['post', 'create', '--post_title=CLI <b>title</b>', '--post_content=<p>Body</p><script>x</script>', '--post_status=publish'], 'clock': True},
        {'argv': ['post', 'create', '--post_title=CLI draft', '--porcelain'], 'clock': True},
        {'argv': ['post', 'create', '--post_type=page', '--post_title=CLI page', '--post_status=publish', '--post_name=cli-custom-slug', '--menu_order=3', '--comment_status=open'], 'clock': True},
        {'argv': ['post', 'create', '--post_title=CLI pending', '--post_status=pending', '--post_excerpt=Short'], 'clock': True},
        {'argv': ['post', 'create', '--post_title=CLI dated', '--post_date=2020-01-02 03:04:05', '--post_status=publish', '--post_author=1'], 'clock': True},
        {'argv': ['post', 'create', '--post_title=wprs-second', '--post_status=publish'], 'clock': True},
        {'argv': ['post', 'create'], 'clock': True},
        {'argv': ['post', 'create', '--post_content=0', '--post_title=0'], 'clock': True},
        ['post', 'list', '--post_type=any', '--post_status=any', '--orderby=ID', '--order=DESC', '--posts_per_page=4', '--fields=ID,post_title,post_name,post_status,post_type,post_author,menu_order,comment_status,ping_status', '--format=csv'],
    ]),
    ('post:update', [
        {'argv': ['post', 'update', '6', '--post_title=Updated title'], 'clock': True},
        {'argv': ['post', 'update', '6', '7', '--post_excerpt=Shared excerpt', '--defer-term-counting'], 'clock': True},
        {'argv': ['post', 'update', '9', '--post_status=publish'], 'clock': True},
        {'argv': ['post', 'update', '9999', '--post_title=x'], 'clock': True},
        {'argv': ['post', 'update', '9999', '6', '--post_title=Last wins'], 'clock': True},
        {'argv': ['post', 'update', '6', '9999', '--post_title=Last fails'], 'clock': True},
        ['post', 'update', '6'],
        ['post', 'update'],
        ['post', 'get', '6', '--fields=post_title,post_excerpt,post_name', '--format=json'],
        ['post', 'get', '9', '--fields=post_status,post_name', '--format=json'],
    ]),
    ('post:delete', [
        ['post', 'delete', '9999'],
        ['post', 'delete', '9999', '--force'],
        ['post', 'delete', '28'],
        {'argv': ['post', 'delete', '7'], 'clock': True},
        {'argv': ['post', 'delete', '7'], 'clock': True},
        {'argv': ['post', 'delete', '25', '24'], 'clock': True},
        {'argv': ['post', 'delete', '6', '--force'], 'clock': True},
        {'argv': ['post', 'delete', '20', '9999'], 'clock': True},
        ['post', 'delete'],
        ['post', 'exists', '6'],
        ['post', 'get', '25', '--field=post_name'],
    ]),
    ('user:meta', [['user'], ['user', 'meta'], ['user', 'meta', 'bogus'],
                   ['user', 'meta', 'list', '1', '--format=json'],
                   ['user', 'meta', 'list', 'wprs_editor', '--keys=nickname,wp_capabilities', '--format=yaml'],
                   ['user', 'meta', 'list', 'wprs_editor@example.test', '--format=count'],
                   ['user', 'meta', 'list', 'reference@example.test', '--unserialize',
                    '--keys=wp_capabilities,wp_user_level', '--format=json'],
                   ['user', 'meta', 'list', '3', '--orderby=meta_key', '--order=desc', '--fields=meta_key',
                    '--format=csv'],
                   ['user', 'meta', 'list', '9999'], ['user', 'meta', 'list', 'nobody'],
                   ['user', 'meta', 'list', 'nobody@example.test'], ['user', 'meta', 'list', '0'],
                   ['user', 'meta', 'list', ' 2'], ['user', 'meta', 'list', 'WPRS_Author', '--format=count'],
                   ['user', 'meta', 'list', '3', '--format=xml'],
                   ['user', 'meta', 'get', 'wprs_admin', 'wp_capabilities'],
                   ['user', 'meta', 'get', '1', 'wp_capabilities', '--format=json'],
                   ['user', 'meta', 'get', '1', 'wp_capabilities', '--format=yaml'],
                   ['user', 'meta', 'get', '1', 'nickname', '--format=csv'],
                   ['user', 'meta', 'get', '1', 'nope'], ['user', 'meta', 'get', '1'],
                   ['user', 'meta', 'get', '1', 'nickname', '--format=var_export'],
                   ['user', 'meta', 'pluck', '1', 'wp_capabilities', 'administrator'],
                   ['user', 'meta', 'pluck', '1', 'wp_capabilities', 'administrator', '--format=json'],
                   ['user', 'meta', 'pluck', 'wprs_admin', 'wp_capabilities', 'administrator'],
                   ['user', 'meta', 'pluck', '1', 'nickname', 'a'],
                   ['user', 'meta', 'delete', '1'], ['user', 'meta', 'delete', '1', 'x', '--all'],
                   ['user', 'meta', 'delete', 'nobody', 'x'], ['user', 'meta', 'set']]),
    ('user:meta-write', [['user', 'meta', 'add', 'wprs_editor', 'harness_cli_meta', 'first'],
                         ['user', 'meta', 'add', '3', 'harness_cli_meta', 'second'],
                         ['user', 'meta', 'add', 'wprs_editor@example.test', 'harness_cli_json',
                          '{"a":[1,"two"],"b":{"c":null}}', '--format=json'],
                         ['user', 'meta', 'add', '3', 'harness_cli_bad', '{nope', '--format=json'],
                         ['user', 'meta', 'add', '9999', 'harness_cli_meta', 'x'],
                         ['user', 'meta', 'add', '3', 'harness_cli_meta'],
                         ['user', 'meta', 'list', '3', '--keys=harness_cli_meta,harness_cli_json', '--format=json'],
                         ['user', 'meta', 'update', '3', 'harness_cli_meta', 'first'],
                         ['user', 'meta', 'update', '3', 'harness_cli_meta', 'both'],
                         ['user', 'meta', 'set', 'wprs_editor', 'harness_cli_new', 'created'],
                         ['user', 'meta', 'update', '3', 'harness_cli_new', 'created'],
                         ['user', 'meta', 'update', '3', 'harness_cli_new', '{"k":[true]}', '--format=json'],
                         ['user', 'meta', 'update', 'nobody', 'harness_cli_new', 'x'],
                         ['user', 'meta', 'update', '3', 'nickname', 'Editor <b>nick</b>'],
                         ['user', 'meta', 'get', '3', 'harness_cli_new', '--format=json'],
                         ['user', 'meta', 'patch', 'insert', '3', 'harness_cli_json', 'b', 'd', 'new'],
                         ['user', 'meta', 'patch', 'update', '3', 'harness_cli_json', 'a', '0', 'one'],
                         ['user', 'meta', 'patch', 'update', '3', 'harness_cli_json', 'a', '0', 'one'],
                         ['user', 'meta', 'patch', 'delete', '3', 'harness_cli_json', 'b', 'c'],
                         ['user', 'meta', 'patch', 'insert', 'wprs_editor', 'harness_cli_json', 'z', '1'],
                         ['user', 'meta', 'get', '3', 'harness_cli_json', '--format=json'],
                         ['user', 'meta', 'delete', '3', 'harness_cli_meta', 'nope'],
                         ['user', 'meta', 'delete', 'wprs_editor', 'harness_cli_meta', 'both'],
                         ['user', 'meta', 'delete', '3', 'harness_cli_meta'],
                         ['user', 'meta', 'delete', '3', 'harness_cli_new'],
                         ['user', 'meta', 'list', '3', '--keys=harness_cli_meta,harness_cli_new,nickname',
                          '--format=csv']]),
]


def cases(native, root, local, binary, config, selected, fetch):
    prefix = 'cli:'
    wanted = [(name, steps) for name, steps in CASES
              if selected is None or selected in ('cli', prefix + name)]
    if not wanted:
        return []
    pristine = local / 'cli-fixture-checkpoint.json'
    state = local / 'cli-state-check.json'
    checkpoint_php = str(root / 'harness/php/rest-write-state.php')
    snapshot_php = str(root / 'harness/php/snapshot.php')
    cache = local / 'opcache'
    cache.mkdir(exist_ok=True)

    def snapshot(mode):
        native.wp('eval-file', snapshot_php, mode, str(state))
        result = json.loads(state.read_text())
        if mode == 'transfer' and not result['passed']:
            raise RuntimeError('CLI fixture transfer differs')
        return result

    def invoke(command, step):
        argv, stdin = (step['argv'], step.get('stdin', '')) if isinstance(step, dict) else (step, '')
        dated = isinstance(step, dict) and step.get('clock')
        if dated and command[0] == native.PHP:
            command = [fixed_clock.php(native.PHP)] + command[1:]
        env = {**os.environ, **fixed_clock.env()} if dated else None
        result = subprocess.run([str(x) for x in command + argv], input=stdin, text=True,
                                capture_output=True, timeout=120, cwd=root, env=env)
        return {'stdout': result.stdout, 'stderr': result.stderr, 'exit': result.returncode}

    reference = [native.PHP, '-d', 'opcache.enable_cli=1', '-d', f'opcache.file_cache={cache}',
                 '-d', 'opcache.file_cache_only=1', native.WP, f'--path={native.SITE}']
    target = [binary, 'wp', f'--config={config}', f'--path={root}']
    rows = []
    native.wp('eval-file', checkpoint_php, 'save', str(pristine))
    try:
        snapshot('transfer')
        for name, steps in wanted:
            differences = []
            for step in steps:
                if isinstance(step, dict) and step.get('clock'):
                    # Both programs stamp the same second (harness/fixed_clock.py).
                    fixed_clock.step()
                want, got = invoke(reference, step), invoke(target, step)
                if want != got:
                    differences.append({'invocation': step, 'reference': want, 'wprs': got})
            database = snapshot('compare')
            if not database['passed']:
                differences.append({'database': database})
                snapshot('transfer')
            rows.append({'id': prefix + name, 'kind': 'cli', 'passed': not differences,
                         'programs': len(steps), 'differences': differences})
    finally:
        native.wp('eval-file', checkpoint_php, 'restore', str(pristine))
        snapshot('transfer')
        state.unlink(missing_ok=True)
    return rows
