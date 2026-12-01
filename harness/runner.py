#!/usr/bin/env python3
"""Differential harness: failures stay failures, including unfinished features."""
import argparse
import atexit
import signal
from collections import deque
from contextlib import contextmanager
import hashlib
import importlib.machinery
import importlib.util
import json
import ports_store
import os
from pathlib import Path
import random
import secrets
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request

from compare import differences, normalized
import fixed_clock
import gate
import oracle_guard
from hook_corpus import programs as hook_programs
from cache_corpus import programs as cache_programs
from options_corpus import programs as option_programs
from autoload_corpus import programs as autoload_programs
from sanitize_option_corpus import programs as sanitize_option_programs, email_programs
from transient_corpus import programs as transient_programs
from entity_corpus import programs as entity_programs
from block_corpus import programs as block_programs, COUNT as BLOCK_COUNT, filter_programs as block_filter_programs, FILTER_COUNT as BLOCK_FILTER_COUNT
from kses_corpus import hair_programs, data_programs
from html_corpus import programs as html_programs, FUNCTION as HTML_FUNCTION, SOURCE as HTML_SOURCE, COUNT as HTML_COUNT
from texturize_corpus import programs as texturize_programs, FUNCTION as TEXTURIZE_FUNCTION, SOURCE as TEXTURIZE_SOURCE, COUNT as TEXTURIZE_COUNT
from feedtext_corpus import programs as feedtext_programs, FUNCTIONS as FEEDTEXT_FUNCTIONS
from strings_corpus import programs as strings_programs, FUNCTIONS as STRINGS_FUNCTIONS
from functions_corpus import programs as functions_programs, FUNCTIONS as FUNCTIONS_PHP_FUNCTIONS
from comment_corpus import programs as comment_programs, FUNCTIONS as COMMENT_FUNCTIONS
from deprecated_corpus import programs as deprecated_programs, FUNCTIONS as DEPRECATED_FUNCTIONS
import html_processor_corpus
import blocks_pure_corpus
import scripts_pure_corpus
import theme_pure_corpus
import block_processor_corpus
import wpdb_corpus
import load_env_corpus
import ftp_corpus
import ftp_ext_corpus
import pclzip_core_corpus
import pclzip_ops_corpus
import requests_ext_corpus
import requests_transport_corpus
import requests_corpus
import sodium_corpus
import block_registries_corpus
import block_objects_corpus
import page_walkers_corpus
import fonts_corpus
import checklist_walkers_corpus
import scripts_wrappers_corpus
import editor_corpus
import theme_patterns_corpus
import tinymce_corpus
import block_helpers_corpus
import interactivity_directives_corpus
import interactivity_api_corpus
import block_template_helpers_corpus
import embed_helpers_corpus
import nav_menu_registry_corpus
import block_states_editor_corpus
import block_supports_helpers_corpus
import core_block_helpers_corpus
import deprecated_pure_corpus
import media_widget_templates_corpus
import embed_template_corpus
import media_widgets_corpus
import scripts_functions_corpus
import template_corpus
import author_template_corpus
import wp_screen_corpus
import wp_plugin_api_corpus
import wp_template_misc_corpus
import wp_list_table_corpus
import wp_screen_post_corpus
import wp_dashboard_screen_corpus
import wp_list_table_subclasses_corpus
import wp_upgrader_skins_corpus
import wp_upgrader_skins_extra_corpus
import wp_posts_list_table_corpus
import rest_core_corpus
import rest_meta_fields_corpus
import rest_search_sidebars_corpus
import rest_widgets_corpus
import rest_endpoints_batch_corpus
GOLDEN_MODULES = [(ftp_corpus, ftp_corpus.SCRIPT), (ftp_ext_corpus, ftp_ext_corpus.SCRIPT), (html_processor_corpus, 'harness/php/html-processor-golden.php'), (blocks_pure_corpus, 'harness/php/blocks-pure-golden.php'), (scripts_pure_corpus, 'harness/php/scripts-pure-golden.php'), (theme_pure_corpus, 'harness/php/theme-pure-golden.php'), (block_processor_corpus, 'harness/php/block-processor-golden.php'), (requests_corpus, 'harness/php/requests-golden.php'), (sodium_corpus, 'harness/php/sodium-golden.php'), (block_registries_corpus, 'harness/php/block-registries-golden.php'), (block_objects_corpus, 'harness/php/block-objects-golden.php'), (page_walkers_corpus, 'harness/php/page-walkers-golden.php'), (fonts_corpus, 'harness/php/fonts-golden.php'), (checklist_walkers_corpus, 'harness/php/checklist-walkers-golden.php'), (scripts_wrappers_corpus, 'harness/php/scripts-wrappers-golden.php'), (editor_corpus, 'harness/php/editor-golden.php'), (theme_patterns_corpus, 'harness/php/theme-patterns-golden.php'), (tinymce_corpus, 'harness/php/tinymce-golden.php'), (block_helpers_corpus, 'harness/php/block-helpers-golden.php'), (interactivity_directives_corpus, 'harness/php/interactivity-directives-golden.php'), (interactivity_api_corpus, 'harness/php/interactivity-api-golden.php'), (block_template_helpers_corpus, 'harness/php/block-template-helpers-golden.php'), (embed_helpers_corpus, 'harness/php/embed-helpers-golden.php'), (nav_menu_registry_corpus, 'harness/php/nav-menu-registry-golden.php'), (deprecated_pure_corpus, 'harness/php/deprecated-pure-golden.php'), (block_supports_helpers_corpus, 'harness/php/block-supports-helpers-golden.php'), (block_states_editor_corpus, 'harness/php/block-states-editor-golden.php'), (core_block_helpers_corpus, 'harness/php/core-block-helpers-golden.php'), (media_widget_templates_corpus, 'harness/php/media-widget-templates-golden.php'), (embed_template_corpus, 'harness/php/embed-template-golden.php'), (media_widgets_corpus, 'harness/php/media-widgets-golden.php'), (scripts_functions_corpus, 'harness/php/scripts-functions-golden.php'), (template_corpus, 'harness/php/template-golden.php'), (author_template_corpus, 'harness/php/author-template-golden.php'), (wp_screen_corpus, 'harness/php/wp-screen-golden.php'), (wp_plugin_api_corpus, 'harness/php/wp-plugin-api-golden.php'), (wp_template_misc_corpus, 'harness/php/wp-template-misc-golden.php'), (wp_list_table_corpus, 'harness/php/wp-list-table-golden.php'), (requests_ext_corpus, requests_ext_corpus.SCRIPT), (requests_transport_corpus, requests_transport_corpus.SCRIPT), (pclzip_core_corpus, pclzip_core_corpus.SCRIPT), (pclzip_ops_corpus, pclzip_ops_corpus.SCRIPT), (wp_screen_post_corpus, 'harness/php/wp-screen-post-golden.php'), (wp_dashboard_screen_corpus, 'harness/php/wp-dashboard-screen-golden.php'), (wp_list_table_subclasses_corpus, 'harness/php/wp-list-table-subclasses-golden.php'), (wp_upgrader_skins_corpus, 'harness/php/wp-upgrader-skins-golden.php'), (wp_upgrader_skins_extra_corpus, 'harness/php/wp-upgrader-skins-extra-golden.php'), (wp_posts_list_table_corpus, 'harness/php/wp-posts-list-table-golden.php'), (rest_core_corpus, 'harness/php/rest-core-golden.php'), (rest_meta_fields_corpus, 'harness/php/rest-meta-fields-golden.php'), (rest_search_sidebars_corpus, 'harness/php/rest-search-sidebars-golden.php'), (rest_widgets_corpus, 'harness/php/rest-widgets-golden.php'), (rest_endpoints_batch_corpus, 'harness/php/rest-endpoints-batch-golden.php')]
from shortcodes_corpus import programs as shortcodes_programs, FUNCTIONS as SHORTCODES_FUNCTIONS
from autop_corpus import programs as autop_programs, FUNCTIONS as AUTOP_FUNCTIONS
from render_corpus import programs as render_programs, FUNCTION as RENDER_FUNCTION, SOURCE as RENDER_SOURCE, COUNT as RENDER_COUNT
from tag_processor_corpus import programs as tag_programs, FUNCTION as TAG_FUNCTION, SOURCE as TAG_SOURCE, COUNT as TAG_COUNT
from text_corpus import programs as text_programs, FUNCTIONS as TEXT_FUNCTIONS
from url_corpus import escape_programs, generate_protocol_requests, parser_programs, protocol_programs, PROTOCOL_FUNCTIONS
from escaping_corpus import programs as escaping_programs
from utf8_corpus import programs as utf8_programs, generate_requests as generate_utf8_requests

# Byte-preserving transport adds array/key envelopes around PHP JSON depth 512.
sys.setrecursionlimit(10000)

import instance

ROOT = Path(__file__).resolve().parents[1]
# This instance's scratch files, reports and target configuration. Credentials
# and tools are shared between instances (see instance.py).
LOCAL = instance.DIR
SHARED = instance.SHARED
REFERENCE_DB = instance.REFERENCE_DB
TARGET_DB = instance.TARGET_DB
loader = importlib.machinery.SourceFileLoader('native', str(ROOT / 'harness/native'))
spec = importlib.util.spec_from_loader(loader.name, loader)
native = importlib.util.module_from_spec(spec)
loader.exec_module(native)
PIN = json.loads((ROOT / 'reference/REFERENCE_VERSION').read_text())
BINARY = ROOT / 'target/debug/wprs'
OPTION_CASE_COUNT = 992
TRANSIENT_CASE_COUNT = 303
GOLDENS = {
    'filter_block_content': ('wp-includes/blocks.php', BLOCK_FILTER_COUNT),
    'parse_blocks': ('wp-includes/blocks.php', BLOCK_COUNT),
    '_xmlrpc_wp_die_handler': ('wp-includes/functions.php', 10),
    'wp_kses_data': ('wp-includes/kses.php', 1024),
    'wp_kses_hair': ('wp-includes/kses.php', 1024),
    HTML_FUNCTION: (HTML_SOURCE, HTML_COUNT),
    TAG_FUNCTION: (TAG_SOURCE, TAG_COUNT),
    RENDER_FUNCTION: (RENDER_SOURCE, RENDER_COUNT),
    TEXTURIZE_FUNCTION: (TEXTURIZE_SOURCE, TEXTURIZE_COUNT),
    **AUTOP_FUNCTIONS,
    **FEEDTEXT_FUNCTIONS,
    **STRINGS_FUNCTIONS,
    **FUNCTIONS_PHP_FUNCTIONS,
    **DEPRECATED_FUNCTIONS,
    **COMMENT_FUNCTIONS,
    **html_processor_corpus.GOLDENS,
    **blocks_pure_corpus.GOLDENS,
    **scripts_pure_corpus.GOLDENS,
    **theme_pure_corpus.GOLDENS,
    **block_processor_corpus.GOLDENS,
    **wpdb_corpus.GOLDENS,
    **load_env_corpus.GOLDENS,
    **ftp_corpus.GOLDENS,
    **ftp_ext_corpus.GOLDENS,
    **requests_ext_corpus.GOLDENS,
    **requests_transport_corpus.GOLDENS,
    **pclzip_core_corpus.GOLDENS,
    **pclzip_ops_corpus.GOLDENS,
    **requests_corpus.GOLDENS,
    **sodium_corpus.GOLDENS,
    **block_registries_corpus.GOLDENS,
    **block_objects_corpus.GOLDENS,
    **page_walkers_corpus.GOLDENS,
    **fonts_corpus.GOLDENS,
    **checklist_walkers_corpus.GOLDENS,
    **scripts_wrappers_corpus.GOLDENS,
    **editor_corpus.GOLDENS,
    **theme_patterns_corpus.GOLDENS,
    **tinymce_corpus.GOLDENS,
    **block_helpers_corpus.GOLDENS,
    **interactivity_directives_corpus.GOLDENS,
    **interactivity_api_corpus.GOLDENS,
    **block_template_helpers_corpus.GOLDENS,
    **embed_helpers_corpus.GOLDENS,
    **nav_menu_registry_corpus.GOLDENS,
    **block_states_editor_corpus.GOLDENS,
    **block_supports_helpers_corpus.GOLDENS,
    **core_block_helpers_corpus.GOLDENS,
    **deprecated_pure_corpus.GOLDENS,
    **media_widget_templates_corpus.GOLDENS,
    **embed_template_corpus.GOLDENS,
    **media_widgets_corpus.GOLDENS,
    **scripts_functions_corpus.GOLDENS,
    **template_corpus.GOLDENS,
    **author_template_corpus.GOLDENS,
    **wp_screen_corpus.GOLDENS,
    **wp_plugin_api_corpus.GOLDENS,
    **wp_template_misc_corpus.GOLDENS,
    **wp_list_table_corpus.GOLDENS,
    **wp_screen_post_corpus.GOLDENS,
    **wp_dashboard_screen_corpus.GOLDENS,
    **wp_list_table_subclasses_corpus.GOLDENS,
    **wp_upgrader_skins_corpus.GOLDENS,
    **wp_upgrader_skins_extra_corpus.GOLDENS,
    **wp_posts_list_table_corpus.GOLDENS,
    **rest_core_corpus.GOLDENS,
    **rest_meta_fields_corpus.GOLDENS,
    **rest_search_sidebars_corpus.GOLDENS,
    **rest_widgets_corpus.GOLDENS,
    **rest_endpoints_batch_corpus.GOLDENS,
    **SHORTCODES_FUNCTIONS,
    **{function: ('wp-includes/formatting.php', 1024) for function in TEXT_FUNCTIONS},
    'wp_allowed_protocols': ('wp-includes/functions.php', 18),
    **{function: ('wp-includes/formatting.php', 1024) for function in ('esc_url', 'sanitize_url', 'esc_url_raw')},
    **{function: ('wp-includes/formatting.php' if function == '_deep_replace' else 'wp-includes/kses.php', 512)
       for function in PROTOCOL_FUNCTIONS},
    'wp_parse_url': ('wp-includes/http.php', 4096),
    '_wp_specialchars': ('wp-includes/formatting.php', 4096),
    '_canonical_charset': ('wp-includes/functions.php', 2048),
    'esc_html': ('wp-includes/formatting.php', 2080),
    'esc_attr': ('wp-includes/formatting.php', 2080),
    'wp_kses_normalize_entities': ('wp-includes/kses.php', 2048),
    'valid_unicode': ('wp-includes/kses.php', 2048),
    'wp_check_invalid_utf8': ('wp-includes/formatting.php', 16),
    'wp_is_valid_utf8': ('wp-includes/utf8.php', 2048),
    'wp_scrub_utf8': ('wp-includes/utf8.php', 2048),
    '_is_utf8_charset': ('wp-includes/compat.php', 2048),
    'absint': ('wp-includes/load.php', 2057),
    'wp_validate_boolean': ('wp-includes/functions.php', 2048),
    'sanitize_email': ('wp-includes/formatting.php', 2048),
    'is_email': ('wp-includes/formatting.php', 2048),
}


def discover_golden_corpora():
    """Self-registering golden corpora: a `harness/*_corpus.py` that defines
    `GOLDEN_SCRIPT` (its PHP generator) and `GOLDENS` is picked up here, so a new
    corpus needs no edit to this file. Corpora listed explicitly above keep working."""
    listed = {module.__name__ for module, _ in GOLDEN_MODULES}
    for path in sorted((ROOT / 'harness').glob('*_corpus.py')):
        if path.stem in listed or 'GOLDEN_SCRIPT' not in path.read_text():
            continue
        module = importlib.import_module(path.stem)
        if not hasattr(module, 'GOLDEN_SCRIPT'):
            continue
        clash = sorted(set(module.GOLDENS) & set(GOLDENS))
        if clash:
            raise RuntimeError(f'{path.name} redefines golden functions already registered: {clash[:5]}')
        GOLDEN_MODULES.append((module, module.GOLDEN_SCRIPT))
        GOLDENS.update(module.GOLDENS)


discover_golden_corpora()


def execute(args):
    result = subprocess.run([str(x) for x in args], cwd=ROOT, text=True, capture_output=True, env={**os.environ, 'PYTHONPATH': str(ROOT / 'harness')})
    if result.returncode:
        raise RuntimeError(f'Command failed: {args[0]}\n{result.stdout}\n{result.stderr}')
    return result.stdout


def json_write(path, data, *, compact=False):
    # Reports include deep byte-transport trees. Pretty indentation can expand
    # their size quadratically; compact streaming preserves every observation.
    with path.open('w') as output:
        json.dump(data, output, ensure_ascii=False, indent=None if compact else 2,
                  separators=(',', ':') if compact else None)
        output.write('\n')


# Wall-clock time per gate stage, printed after the summary and written to
# timings.json so slow stages can be found. Timing never affects the verdict.
STAGES = []
STARTED = time.monotonic()


@contextmanager
def stage(name):
    start = time.monotonic()
    try:
        yield
    finally:
        STAGES.append((name, time.monotonic() - start))


def report_timings():
    if not STAGES:
        return
    total = sum(seconds for _, seconds in STAGES)
    json_write(LOCAL / 'timings.json', {'total_seconds': round(total, 1),
                                        'elapsed_seconds': round(time.monotonic() - STARTED, 1),
                                        'stages': [{'stage': n, 'seconds': round(t, 1)} for n, t in STAGES]})
    wall = time.monotonic() - STARTED
    print(f'Stage timings ({wall / 60:.1f} min elapsed; stages on all instances sum to {total / 60:.1f} min):')
    for name, seconds in sorted(STAGES, key=lambda x: -x[1])[:15]:
        print(f'  {seconds:8.1f}s  {name}')


def target_config():
    credentials = json.loads((SHARED / 'credentials.json').read_text())
    path = LOCAL / 'wprs.toml'
    # The target shares the reference wp-config keys and salts so nonces, auth
    # cookies and other salted output are comparable byte for byte.
    lines = ['[database]', 'host = "127.0.0.1"', f'port = {instance.MYSQL_PORT}', f'name = "{TARGET_DB}"',
             'user = "wprs_test"', 'password = ' + json.dumps(credentials['wprs_password']),
             'charset = "utf8mb4"', 'prefix = "wp_"', 'pool_max = 1']
    # wp_mail never sends from the harness: messages are appended to this
    # instance's mail log, compared with the reference capture
    # (harness/php/mu-plugins/wprs-mail-capture.php). [wordpress] stays last:
    # checks append constants to this file.
    lines += ['[mail]', 'transport = "log"', 'log_path = ' + json.dumps(str(LOCAL / 'mail-target.jsonl')),
              '[wordpress]']
    for name in ['AUTH_KEY', 'SECURE_AUTH_KEY', 'LOGGED_IN_KEY', 'NONCE_KEY',
                 'AUTH_SALT', 'SECURE_AUTH_SALT', 'LOGGED_IN_SALT', 'NONCE_SALT']:
        lines.append(name + ' = ' + json.dumps(credentials['salts'][name]))
    # The reference wp-config defines DISABLE_WP_CRON; without it the target's
    # in-process scheduler would run due fixture events between comparisons.
    lines.append('DISABLE_WP_CRON = true')
    # ADR 0015: outbound HTTP to other hosts fails as WP_HTTP_BLOCK_EXTERNAL
    # makes it, matching the reference's offline configuration.
    lines.append('WP_HTTP_BLOCK_EXTERNAL = true')
    content = '\n'.join(lines) + '\n'
    if not path.exists() or path.read_text() != content:
        native.private_file(path, content)
    return path


def transfer():
    """Reset the disposable target database from this instance's reference."""
    print(native.wp('eval-file', str(ROOT / 'harness/php/snapshot.php'), 'transfer', str(LOCAL / 'snapshot.json')))
    if not json.loads((LOCAL / 'snapshot.json').read_text())['passed']:
        raise RuntimeError('Fixture transfer differs; inspect snapshot.json')


def prepare_instance():
    """Start this instance's reference and load this checkout's fixtures.

    Fixtures are idempotent, so this runs before every comparison: a branch
    that adds fixture rows sees them, and no run depends on what an earlier
    run left behind."""
    execute([ROOT / 'harness/native', 'start'])
    # A run killed during a REST write case leaves that write in the reference
    # database and its pristine checkpoint on disk (saved exclusively, so every
    # later write case would fail). Restore it before loading fixtures.
    stale = LOCAL / 'rest-write-checkpoint.json'
    if stale.exists():
        native.wp('eval-file', str(ROOT / 'harness/php/rest-write-state.php'), 'restore', str(stale))
        stale.unlink(missing_ok=True)
    print(native.wp('eval-file', str(ROOT / 'harness/php/fixtures.php'), str(LOCAL / 'corpus.json')))
    target_config()


def prepare():
    print('Preparing native oracle, fixtures, goldens and inventory...', flush=True)
    prepare_instance()
    from config_corpus import generate as generate_config
    print(f'{generate_config(native, ROOT)} configuration oracle cases generated')
    json_write(LOCAL / 'hook-inputs.json', hook_programs())
    print(native.wp('eval-file', str(ROOT / 'harness/php/hooks-golden.php'),
                    str(LOCAL / 'hook-inputs.json'), str(ROOT / 'harness/golden/hooks.json')))
    json_write(LOCAL / 'cache-inputs.json', cache_programs())
    print(native.wp('eval-file', str(ROOT / 'harness/php/cache-golden.php'),
                    str(LOCAL / 'cache-inputs.json'), str(ROOT / 'harness/golden/cache.json')))
    json_write(LOCAL / 'option-inputs.json', option_programs())
    print(native.wp('eval-file', str(ROOT / 'harness/php/options-golden.php'),
                    str(LOCAL / 'option-inputs.json'), str(ROOT / 'harness/golden/options-php-storage.json'), 'php'))
    print(native.wp('eval-file', str(ROOT / 'harness/php/options-golden.php'),
                    str(LOCAL / 'option-inputs.json'), str(ROOT / 'harness/golden/options.json'), 'SPEC5.3'))
    json_write(LOCAL / 'transient-inputs.json', transient_programs())
    print(native.wp('eval-file', str(ROOT / 'harness/php/transients-golden.php'),
                    str(LOCAL / 'transient-inputs.json'), str(ROOT / 'harness/golden/transients.json')))
    json_write(LOCAL / 'autoload-inputs.json', autoload_programs())
    print(native.wp('eval-file', str(ROOT / 'harness/php/autoload-golden.php'),
                    str(LOCAL / 'autoload-inputs.json'), str(ROOT / 'harness/golden/autoload.json')))
    json_write(LOCAL / 'sanitize-option-inputs.json', sanitize_option_programs())
    print(native.wp('eval-file', str(ROOT / 'harness/php/sanitize-option-golden.php'),
                    str(LOCAL / 'sanitize-option-inputs.json'), str(ROOT / 'harness/golden/sanitize-option.json')))
    print(native.wp('eval-file', str(ROOT / 'harness/php/database-golden.php'), str(ROOT / 'harness/golden/database.json')))
    transfer()
    # Deterministic generative corpus, supplemented by explicit PHP edge cases.
    values = [None, False, True, 0, 1, -1, 1.9, -1.9, '', '0', '-0', '  -42px',
              '1e3', '1e-3', '0x10', '0b10', '.5', '-.5', '+42', 'foo', [], [0], {}, {'a': 1},
              '9223372036854775807', '-9223372036854775808', '9223372036854775808',
              '-9223372036854775809', '1e100', '-1e100']
    rng = random.Random(20261115)
    while len(values) < 2048:
        n = rng.randint(-10**12, 10**12)
        values.append(rng.choice([n, n / 97, str(n), f'\t{n}suffix', f'{n}e2', f'x{n}', [n]]))
    values.extend(['8E374E', '8E374', '-8E374', '1e308', '1e309', '-1e309',
                   '8E374suffix', '9' * 400, '-' + '9' * 400])
    boolean_values = [None, False, True, 0, 1, -1, 0.0, -0.0, 0.5, '', '0', '00',
                      'false', 'FALSE', 'FaLsE', ' false', 'false ', 'false\0', 'true',
                      'null', 'off', 'no', [], {}, [False], {'value': False}, '\0', '０']
    for mask in range(32):
        boolean_values.append(''.join(c.upper() if mask & (1 << i) else c
                                      for i, c in enumerate('false')))
    while len(boolean_values) < 2048:
        n = rng.randint(-10**12, 10**12)
        boolean_values.append(rng.choice([n, n / 97, str(n), [n], {'value': n},
                                         rng.choice(['false', 'FALSE', '0', '']) + str(n)]))
    for function, corpus in [('absint', values), ('wp_validate_boolean', boolean_values)]:
        inputs = {'function': function, 'cases': [
            {'id': f'golden:{function}:{i:04}', 'input': value} for i, value in enumerate(corpus)]}
        input_path = LOCAL / f'{function}-inputs.json'
        json_write(input_path, inputs)
        print(native.wp('eval-file', str(ROOT / 'harness/php/golden.php'), str(input_path),
                        str(ROOT / f'harness/golden/{function}.json')))
    for function in ['sanitize_email', 'is_email', 'wp_is_valid_utf8', 'wp_scrub_utf8', '_is_utf8_charset']:
        inputs = {'function': function, 'cases': [
            {'id': f'golden:{function}:{i:04}', 'input': value} for i, value in enumerate(email_programs() if function in ['sanitize_email', 'is_email'] else utf8_programs(function))]}
        input_path = LOCAL / f'{function}-inputs.json'
        json_write(input_path, inputs)
        print(native.wp('eval-file', str(ROOT / 'harness/php/golden.php'), str(input_path),
                        str(ROOT / f'harness/golden/{function}.json')))
    for function in ['wp_kses_normalize_entities', 'valid_unicode']:
        inputs = {'function': function, 'cases': [
            {'id': f'golden:{function}:{i:04}', 'input': value}
            for i, value in enumerate(entity_programs(function))]}
        input_path = LOCAL / f'{function}-inputs.json'
        json_write(input_path, inputs)
        print(native.wp('eval-file', str(ROOT / 'harness/php/golden.php'), str(input_path),
                        str(ROOT / f'harness/golden/{function}.json')))
    for function in ['_wp_specialchars', '_canonical_charset', 'esc_html', 'esc_attr']:
        inputs = {'function': function, 'cases': [
            {'id': f'golden:{function}:{i:04}', 'input': value}
            for i, value in enumerate(escaping_programs(function))]}
        input_path = LOCAL / f'{function}-inputs.json'
        json_write(input_path, inputs)
        print(native.wp('eval-file', str(ROOT / 'harness/php/golden.php'), str(input_path),
                        str(ROOT / f'harness/golden/{function}.json')))
    inputs = {'function': 'wp_parse_url', 'cases': [
        {'id': f'golden:wp_parse_url:{i:04}', 'input': value}
        for i, value in enumerate(parser_programs())]}
    json_write(LOCAL / 'wp_parse_url-inputs.json', inputs)
    print(native.wp('eval-file', str(ROOT / 'harness/php/golden.php'),
                    str(LOCAL / 'wp_parse_url-inputs.json'), str(ROOT / 'harness/golden/wp_parse_url.json')))
    for function in PROTOCOL_FUNCTIONS:
        inputs = {'function': function, 'cases': [
            {'id': f'golden:{function}:{i:04}', 'input': value}
            for i, value in enumerate(protocol_programs(function))]}
        input_path = LOCAL / f'{function}-inputs.json'
        json_write(input_path, inputs)
        print(native.wp('eval-file', str(ROOT / 'harness/php/golden.php'), str(input_path),
                        str(ROOT / f'harness/golden/{function}.json')))
    for function in ('esc_url', 'sanitize_url', 'esc_url_raw'):
        inputs = {'function': function, 'cases': [
            {'id': f'golden:{function}:{i:04}', 'input': value}
            for i, value in enumerate(escape_programs())]}
        input_path = LOCAL / f'{function}-inputs.json'
        json_write(input_path, inputs)
        print(native.wp('eval-file', str(ROOT / 'harness/php/golden.php'), str(input_path),
                        str(ROOT / f'harness/golden/{function}.json')))
    for function in ['filter_block_content', 'parse_blocks', 'wp_kses_data', 'wp_kses_hair', HTML_FUNCTION, TAG_FUNCTION, RENDER_FUNCTION, TEXTURIZE_FUNCTION, *AUTOP_FUNCTIONS, *FEEDTEXT_FUNCTIONS, *TEXT_FUNCTIONS]:
        inputs = {'function': function, 'cases': [
            {'id': f'golden:{function}:{i:04}', 'input': value}
            for i, value in enumerate(block_filter_programs() if function == 'filter_block_content' else block_programs() if function == 'parse_blocks' else data_programs() if function == 'wp_kses_data' else hair_programs() if function == 'wp_kses_hair' else html_programs() if function == HTML_FUNCTION else tag_programs() if function == TAG_FUNCTION else render_programs() if function == RENDER_FUNCTION else texturize_programs() if function == TEXTURIZE_FUNCTION else autop_programs(function) if function in AUTOP_FUNCTIONS else feedtext_programs(function) if function in FEEDTEXT_FUNCTIONS else text_programs(function))]}
        input_path = LOCAL / f'{function}-inputs.json'
        json_write(input_path, inputs)
        print(native.wp('eval-file', str(ROOT / 'harness/php/golden.php'), str(input_path),
                        str(ROOT / f'harness/golden/{function}.json')))
    for function in STRINGS_FUNCTIONS:
        inputs = {'function': function, 'cases': [
            {'id': f'golden:{function}:{i:04}', 'input': value} for i, value in enumerate(strings_programs(function))]}
        input_path = LOCAL / f'{function}-inputs.json'
        json_write(input_path, inputs)
        print(native.wp('eval-file', str(ROOT / 'harness/php/strings-golden.php'), str(input_path),
                        str(ROOT / f'harness/golden/{function}.json')))
    for function in FUNCTIONS_PHP_FUNCTIONS:
        inputs = {'function': function, 'cases': [
            {'id': f'golden:{function}:{i:04}', 'input': value} for i, value in enumerate(functions_programs(function))]}
        input_path = LOCAL / f'{function}-inputs.json'
        json_write(input_path, inputs)
        print(native.wp('eval-file', str(ROOT / 'harness/php/functions-golden.php'), str(input_path),
                        str(ROOT / f'harness/golden/{function}.json')))
    for module, script in GOLDEN_MODULES:
        for function in module.GOLDENS:
            inputs = {'function': function, 'cases': [
                {'id': f'golden:{function}:{i:04}', 'input': value}
                for i, value in enumerate(module.programs_for(function))]}
            input_path = LOCAL / f'{function}-inputs.json'
            json_write(input_path, inputs)
            print(native.wp('eval-file', str(ROOT / script), str(input_path),
                            str(ROOT / f'harness/golden/{function}.json')))
    for function in DEPRECATED_FUNCTIONS:
        inputs = {'function': function, 'cases': [
            {'id': f'golden:{function}:{i:04}', 'input': value} for i, value in enumerate(deprecated_programs(function))]}
        input_path = LOCAL / f'{function}-inputs.json'
        json_write(input_path, inputs)
        print(native.wp('eval-file', str(ROOT / 'harness/php/deprecated-golden.php'), str(input_path),
                        str(ROOT / f'harness/golden/{function}.json')))
    for function, (source, _count) in COMMENT_FUNCTIONS.items():
        inputs = {'function': function, 'source': source, 'cases': [
            {'id': f'golden:{function}:{i:04}', 'input': value} for i, value in enumerate(comment_programs(function))]}
        input_path = LOCAL / f'{function}-inputs.json'
        json_write(input_path, inputs)
        print(native.wp('eval-file', str(ROOT / 'harness/php/comment-golden.php'), str(input_path),
                        str(ROOT / f'harness/golden/{function}.json')))
    for function in SHORTCODES_FUNCTIONS:
        inputs = {'function': function, 'cases': [
            {'id': f'golden:{function}:{i:04}', 'input': value} for i, value in enumerate(shortcodes_programs(function))]}
        input_path = LOCAL / f'{function}-inputs.json'
        json_write(input_path, inputs)
        print(native.wp('eval-file', str(ROOT / 'harness/php/shortcodes-golden.php'), str(input_path),
                        str(ROOT / f'harness/golden/{function}.json')))
    print(f'{generate_protocol_requests(native, ROOT)} request-scoped protocol oracle programs generated')
    print(f'{generate_utf8_requests(native, ROOT)} request-scoped UTF-8 oracle programs generated')
    storage_values = [None, False, True, 0, 1, -1, 0.0, -0.0, 0.00001, 0.0001,
                      1e13, 1e14, 1.2345678901234567, 1e100, -1e-100,
                      '', '0', 'false', 'null', '[]', '{}', '"text"', '[1] trailing',
                      ' [1]', '[1] ', '{"0":"zero","01":"leading"}', '"\\u0000"',
                      'a:0:{}', 's:4:"text";', '[NaN]', '[1e400]', [], {}, [1, False, None],
                      {'2': 'two', '0': 'zero', '01': 'leading', '-1': 'negative'},
                      {'nested': {'z': 1, 'a': 2}, 'looks_json': '[1]'}]
    while len(storage_values) < 2048:
        n = rng.randint(-10**12, 10**12)
        text = rng.choice(['[', '{', '"', '', '☃']) + str(n)
        storage_values.append(rng.choice([text, n, n / 97, [text, n, False, None],
                                         {str(n): text, 'nested': [True, n / 97]}]))
    json_write(LOCAL / 'storage-inputs.json', storage_values)
    print(native.wp('eval-file', str(ROOT / 'harness/php/storage-golden.php'),
                    str(LOCAL / 'storage-inputs.json'), str(ROOT / 'harness/golden/storage.json')))
    prepare_inventory()


def inventory_is_current():
    path = LOCAL / 'inventory.json'
    if not path.exists():
        return False
    inventory = json.loads(path.read_text())
    parser = ROOT / 'harness/php/inventory.php'
    return (inventory.get('reference_version') == PIN['version']
            and inventory.get('static_parser_sha256') == hashlib.sha256(parser.read_bytes()).hexdigest())


def prepare_inventory():
    # A failed runtime scan must leave the previous inventory available for retry.
    with tempfile.TemporaryDirectory(prefix='.inventory-', dir=LOCAL) as scratch:
        path = Path(scratch) / 'inventory.json'
        print(execute([native.PHP, ROOT / 'harness/php/inventory.php',
                       ROOT / 'reference/wordpress', path]).strip())
        print(native.wp('eval-file', str(ROOT / 'harness/php/runtime-inventory.php'), str(path)))
        commands = json.loads(native.wp('cli', 'cmd-dump'))
        inventory = json.loads(path.read_text())

        def walk(command, prefix=''):
            name = (prefix + ' ' + command.get('name', '')).strip()
            if name and name != 'wp':
                inventory['symbols'].append({'id': f'cli-command:WP-CLI:{name}', 'kind': 'cli-command',
                                             'name': name, 'source': 'WP-CLI 2.11.0'})
            for child in command.get('subcommands', []):
                walk(child, name)

        walk(commands)
        inventory['symbols'].sort(key=lambda s: s['id'])
        json_write(path, inventory)
        path.replace(LOCAL / 'inventory.json')


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, request, fp, code, message, headers, newurl):
        return None


def fetch(base, path, extra_headers=None, method=None, data=None):
    headers = {'Host': instance.HOST, 'User-Agent': 'wprs-differential/0.1', **(extra_headers or {})}
    request = urllib.request.Request(base + path, headers=headers, method=method, data=data)
    # Ignore proxy environment variables for the local test services.
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}), NoRedirect())
    try:
        response = opener.open(request, timeout=120)
    except urllib.error.HTTPError as error:
        response = error
    with response:
        body = response.read()
        return {'status': response.status, 'headers': list(response.headers.items()),
                'body': body.decode(response.headers.get_content_charset() or 'utf-8', errors='strict')}


@contextmanager
def http_fixture_options(overrides):
    # Supported overrides, on the two named disposable fixture databases:
    # visibility and the static front page settings. Restore exact stored
    # bytes, preserving IDs/autoload.
    allowed = {'blog_public': lambda v: v in ('0', '1'),
               'show_on_front': lambda v: v in ('posts', 'page'),
               'page_on_front': str.isdigit, 'page_for_posts': str.isdigit}
    if any(name not in allowed or not allowed[name](value) for name, value in overrides.items()):
        raise RuntimeError('Unsupported HTTP fixture option override')
    saved = []
    try:
        for name, value in overrides.items():
            for database in (REFERENCE_DB, TARGET_DB):
                old = native.sql(f"SELECT COUNT(*), COALESCE(MAX(HEX(option_value)), '') FROM {database}.wp_options WHERE option_name='{name}'")
                count, _, old_hex = old.partition('\t')
                if count != '1' or any(c not in '0123456789ABCDEFabcdef' for c in old_hex):
                    raise RuntimeError('Missing or invalid HTTP fixture option')
                saved.append((database, name, old_hex))
                value_hex = value.encode().hex()
                native.sql(f"UPDATE {database}.wp_options SET option_value=UNHEX('{value_hex}') WHERE option_name='{name}'")
        yield
    finally:
        for database, name, old_hex in reversed(saved):
            native.sql(f"UPDATE {database}.wp_options SET option_value=UNHEX('{old_hex}') WHERE option_name='{name}'")


def case_headers(case):
    """Request headers for a case. A `wp_nonce` names a logged-out nonce action
    computed when the case runs, so it stays inside its validity window."""
    headers = dict(case.get('headers', {}))
    if 'wp_nonce' in case:
        action = case['wp_nonce']
        if not all(c.isalnum() or c in '_-' for c in action):
            raise RuntimeError('Unsupported nonce action in HTTP case')
        headers['X-WP-Nonce'] = native.wp('eval', f"echo wp_create_nonce('{action}');").strip()
    if 'wp_nonce_user' in case:
        # A nonce for the case's logged-in cookie session, computed at run time.
        user = int(case['wp_nonce_user'])
        action = case['wp_nonce_user_action']
        cookie = headers['Cookie'].split('=', 1)[1]
        if not all(c.isalnum() or c in '_-' for c in action) or not all(c.isalnum() or c in '%_.-' for c in cookie):
            raise RuntimeError('Unsupported nonce inputs in HTTP case')
        code = (f"wp_set_current_user({user}); $_COOKIE[LOGGED_IN_COOKIE] = rawurldecode('{cookie}'); "
                f"echo wp_create_nonce('{action}');")
        headers['X-WP-Nonce'] = native.wp('eval', code).strip()
    return headers


def case_path(case):
    """A `query_nonce` names a logged-out nonce action appended as _wpnonce
    when the case runs, so it stays inside its validity window."""
    path = case['path']
    if 'query_nonce' in case:
        action = case['query_nonce']
        if not all(c.isalnum() or c in '_-' for c in action):
            raise RuntimeError('Unsupported nonce action in HTTP case')
        nonce = native.wp('eval', f"echo wp_create_nonce('{action}');").strip()
        path += ('&' if '?' in path else '?') + '_wpnonce=' + nonce
    return path


from live_clock import align_live_clock


def align_cookie_clear_expiry(reference, actual):
    """Live-clock contract (NORMALISE.md): the two servers are requested one
    after the other, so a cookie-clearing Set-Cookie (Max-Age=0, Expires =
    time() - YEAR_IN_SECONDS) can stamp one second apart. Pairwise, when both
    headers clear the same cookie and both Expires values parse within two
    seconds, the wprs Expires is replaced with the reference one. Everything
    else, including every non-clearing cookie, stays exact."""
    from email.utils import parsedate_to_datetime
    expected = reference['headers'].get('set-cookie', [])
    got = actual['headers'].get('set-cookie', [])
    if not got or len(expected) != len(got):
        return actual
    aligned = []
    for want, have in zip(expected, got):
        if ('Max-Age=0' in want and 'Max-Age=0' in have and '; expires=' in want and '; expires=' in have
                and want.split('=', 1)[0] == have.split('=', 1)[0]):
            want_exp = want.split('; expires=', 1)[1].split(';', 1)[0]
            have_exp = have.split('; expires=', 1)[1].split(';', 1)[0]
            try:
                close = abs((parsedate_to_datetime(want_exp) - parsedate_to_datetime(have_exp)).total_seconds()) <= 2
            except (TypeError, ValueError):
                close = False
            if close:
                have = have.replace('; expires=' + have_exp, '; expires=' + want_exp, 1)
        aligned.append(have)
    if aligned == got:
        return actual
    return {**actual, 'headers': {**actual['headers'], 'set-cookie': aligned}}


def http_case(case):
    overrides = case.get('option_overrides', {})
    headers = case_headers(case)
    case = {**case, 'path': case_path(case)}
    method = case.get('method', 'GET')
    data = None
    if 'json' in case:
        data = json.dumps(case['json'], ensure_ascii=False).encode()
        headers['Content-Type'] = 'application/json'
    if 'form' in case:
        from urllib.parse import urlencode
        data = urlencode(case['form']).encode()
        headers['Content-Type'] = 'application/x-www-form-urlencoded'
    state = None
    checkpoint = LOCAL / 'rest-write-checkpoint.json'
    with http_fixture_options(overrides):
        if method != 'GET':
            native.wp('eval-file', str(ROOT / 'harness/php/rest-write-state.php'), 'save', str(checkpoint))
        try:
            if method != 'GET':
                native.wp('eval-file', str(ROOT / 'harness/php/snapshot.php'), 'transfer', str(LOCAL / 'rest-write-before.json'))
                if not json.loads((LOCAL / 'rest-write-before.json').read_text())['passed']:
                    raise RuntimeError('REST write precondition snapshots differ')
                time.sleep(1.05 - time.time() % 1)
            elif case.get('same_second'):
                # The response carries time()-derived headers (Expires on an
                # unapproved-comment preview): start both requests at the top
                # of a second so they share it. The comparison is unchanged.
                time.sleep(1.05 - time.time() % 1)
            # families.normalize compares a body that does not parse as its
            # declared type (an empty XML feed) as raw text instead of aborting.
            import families
            runner = sys.modules[__name__]
            reference = families.normalize(runner, fetch(instance.reference_base(), case['path'], headers, method, data))
            actual = families.normalize(runner, fetch(instance.wprs_base(), case['path'], headers, method, data))
            if method != 'GET':
                native.wp('eval-file', str(ROOT / 'harness/php/snapshot.php'), 'compare', str(LOCAL / 'rest-write-after.json'))
                state = json.loads((LOCAL / 'rest-write-after.json').read_text())
        finally:
            if method != 'GET':
                native.wp('eval-file', str(ROOT / 'harness/php/rest-write-state.php'), 'restore', str(checkpoint))
                native.wp('eval-file', str(ROOT / 'harness/php/snapshot.php'), 'transfer', str(LOCAL / 'snapshot.json'))
    actual = align_live_clock(case['path'], reference, actual)
    diffs = differences(reference, align_cookie_clear_expiry(reference, actual))
    if state is not None and not state['passed']:
        diffs.append({'field': 'database-state', 'differences': state['differences']})
    return {'id': case['id'], 'kind': 'http', 'passed': not diffs, 'path': case['path'],
            'option_overrides': overrides,
            **({'state': state, 'method': method} if state is not None else {}),
            'reference_status': reference['status'], 'wprs_status': actual['status'], 'differences': diffs}


def golden_cases(selected):
    ports = ports_store.load(ROOT)
    results = []
    for function, (source, required_count) in GOLDENS.items():
        document = json.loads((ROOT / f'harness/golden/{function}.json').read_text())
        corpus = document['cases']
        expected_ids = {f'golden:{function}:{i:04}' for i in range(required_count)}
        if (document['reference_version'] != PIN['version'] or document['function'] != function
                or document['reference'] != f'{source}::{function}'
                or len(corpus) != required_count or {c['id'] for c in corpus} != expected_ids):
            raise RuntimeError(f'Incomplete or mismatched golden corpus: {function}')
        cases = [c for c in corpus if selected is None or c['id'] == selected
                 or selected == f'suite:{function}']
        if not cases:
            continue
        if f"{'method' if '::' in function else 'function'}:{source}:{function}" in ports:
            # JSON-lines test transport; the Rust replayer never invokes PHP.
            process = subprocess.run([str(BINARY), 'vectors', function],
                                     input=''.join(json.dumps(c['input']) + '\n' for c in cases),
                                     cwd=ROOT, text=True, capture_output=True)
            if process.returncode:
                raise RuntimeError('Rust golden replayer failed: ' + process.stderr)
            actuals = [json.loads(line) for line in process.stdout.splitlines()]
            if len(actuals) != len(cases):
                raise RuntimeError('Rust golden replayer returned the wrong vector count')
        else:
            actuals = [{'error': f'{function} not implemented'} for _ in cases]
        vectors = [{'id': c['id'], 'kind': 'golden',
                    'passed': json.dumps(actual, sort_keys=True) == json.dumps(c['expected'], sort_keys=True),
                    'input': c['input'], 'expected': c['expected'], 'actual': actual}
                   for c, actual in zip(cases, actuals)]
        results.extend(vectors)
        if selected is None or selected == f'suite:{function}':
            results.append({'id': f'suite:{function}', 'kind': 'golden-suite',
                            'vector_count': len(vectors),
                            'passed': len(vectors) == required_count and all(v['passed'] for v in vectors)})
    return results


def storage_cases(selected):
    document = json.loads((ROOT / 'harness/golden/storage.json').read_text())
    corpus = document['cases']
    if (document['reference_version'] != PIN['version'] or document['contract'] != 'SPEC.md §5.3'
            or len(corpus) != 2048 or {c['id'] for c in corpus} != {f'storage:{i:04}' for i in range(2048)}):
        raise RuntimeError('Incomplete or mismatched storage corpus')
    cases = [c for c in corpus if selected is None or c['id'] == selected]
    if not cases:
        return []
    process = subprocess.run([str(BINARY), 'vectors', 'stored_value'],
                             input=''.join(json.dumps(c['input']) + '\n' for c in cases),
                             text=True, capture_output=True)
    if process.returncode:
        raise RuntimeError('Rust storage replayer failed: ' + process.stderr)
    actuals = [json.loads(line) for line in process.stdout.splitlines()]
    if len(actuals) != len(cases) or not all(isinstance(value, str) for value in actuals):
        raise RuntimeError('Rust storage replayer returned invalid results')
    def invalid_constant(value):
        raise ValueError(f'Invalid JSON constant: {value}')
    def decoded(value):
        if value and value[0] in '{["':
            try:
                return json.loads(value, parse_constant=invalid_constant)
            except ValueError:
                pass
        return value
    # JSON representation is compared semantically, with order and scalar types
    # retained. Plain scalar database strings must match byte for byte.
    def canonical(value):
        return json.dumps(value, ensure_ascii=False, separators=(',', ':'))
    return [{'id': case['id'], 'kind': 'storage',
             'passed': canonical(decoded(actual)) == canonical(case['decoded']),
             'input': case['input'], 'expected': case['decoded'], 'actual': decoded(actual),
             'reference_stored': case['stored'], 'wprs_stored': actual}
            for case, actual in zip(cases, actuals)]


def database_vectors(selected):
    document = json.loads((ROOT / 'harness/golden/database.json').read_text())
    corpus = document['cases']
    expected_ids = ({f'db-vector:charset:{i:04}' for i in range(48)}
                    | {f'db-vector:sql-mode:{i:04}' for i in range(1024)})
    if (document['reference_version'] != PIN['version'] or document['source'] != 'wp-includes/class-wpdb.php'
            or len(corpus) != len(expected_ids) or {c['id'] for c in corpus} != expected_ids):
        raise RuntimeError('Incomplete or mismatched database oracle corpus')
    results = []
    for function in ['db_determine_charset', 'db_sql_modes']:
        cases = [case for case in corpus if case['function'] == function and
                 (selected is None or case['id'] == selected or
                  selected == 'suite:wpdb-determine-charset' and function == 'db_determine_charset')]
        if not cases:
            continue
        process = subprocess.run([str(BINARY), 'vectors', function],
                                 input=''.join(json.dumps(c['input']) + '\n' for c in cases),
                                 text=True, capture_output=True)
        if process.returncode:
            raise RuntimeError('Rust database vector replayer failed: ' + process.stderr)
        actuals = [json.loads(line) for line in process.stdout.splitlines()]
        if len(actuals) != len(cases):
            raise RuntimeError('Database replayer returned the wrong vector count')
        vectors = [{'id': case['id'], 'kind': 'db-vector', 'passed': actual == case['expected'],
                    'input': case['input'], 'expected': case['expected'], 'actual': actual}
                   for case, actual in zip(cases, actuals)]
        results.extend(vectors)
        if function == 'db_determine_charset' and (selected is None or selected == 'suite:wpdb-determine-charset'):
            results.append({'id': 'suite:wpdb-determine-charset', 'kind': 'golden-suite',
                            'vector_count': len(vectors), 'passed': len(vectors) == 48 and all(c['passed'] for c in vectors)})
    return results


def auth_cases(selected):
    """Live salts/hashes/nonces/auth-cookie comparison with the shared secrets."""
    if selected is not None and not selected.startswith(('auth:', 'suite:auth')):
        return []
    lines = native.wp('eval-file', str(ROOT / 'harness/php/auth-oracle.php')).splitlines()
    corpus = [json.loads(line) for line in lines if line.strip()]
    process = subprocess.run([str(BINARY), 'auth-check', '--config', str(target_config())],
                             input=''.join(json.dumps(c['request']) + '\n' for c in corpus),
                             text=True, capture_output=True)
    if process.returncode:
        raise RuntimeError('Rust auth checker failed: ' + process.stderr)
    actuals = [json.loads(line) for line in process.stdout.splitlines()]
    if len(actuals) != len(corpus):
        raise RuntimeError('Rust auth checker returned the wrong vector count')
    results = []
    for i, (case, actual) in enumerate(zip(corpus, actuals)):
        request = {k: v for k, v in case['request'].items() if k not in ('pass', 'token', 'now')}
        results.append({'id': f"auth:{case['request']['op']}:{i:04}", 'kind': 'auth',
                        'passed': actual == case['expected'], 'request': request,
                        'matches': actual == case['expected']})
    results.append({'id': 'suite:auth', 'kind': 'auth-suite', 'vector_count': len(results),
                    'passed': bool(results) and all(r['passed'] for r in results)})
    return results


CAP_OPTIONS = ('page_for_posts', 'page_on_front', 'wp_page_for_privacy_policy', 'link_manager_enabled')


@contextmanager
def capability_fixture_options(overrides):
    # Integer option values on the two disposable fixture databases only;
    # restore the exact stored bytes afterwards, preserving IDs/autoload.
    if set(overrides) - set(CAP_OPTIONS) or any(not str(v).isdigit() for v in overrides.values()):
        raise RuntimeError('Unsupported capability fixture option override')
    saved = []
    try:
        for name, value in overrides.items():
            for database in (REFERENCE_DB, TARGET_DB):
                old = native.sql(f"SELECT COUNT(*), COALESCE(MAX(HEX(option_value)), '') FROM {database}.wp_options WHERE option_name='{name}'")
                count, _, old_hex = old.partition('\t')
                if count != '1' or any(c not in '0123456789ABCDEFabcdef' for c in old_hex):
                    raise RuntimeError('Missing or invalid capability fixture option')
                saved.append((database, name, old_hex))
                native.sql(f"UPDATE {database}.wp_options SET option_value=UNHEX('{str(value).encode().hex()}') WHERE option_name='{name}'")
        yield
    finally:
        for database, name, old_hex in reversed(saved):
            native.sql(f"UPDATE {database}.wp_options SET option_value=UNHEX('{old_hex}') WHERE option_name='{name}'")


def capability_cases(selected):
    """Live map_meta_cap/user_can matrix: PHP oracle against `wprs cap-check`,
    both reading the transferred fixture. The `options` variant temporarily sets
    the page/privacy/link options that map_meta_cap consults."""
    if selected is not None and not selected.startswith(('caps:', 'suite:caps')):
        return []
    ids = json.loads(native.wp('eval', 'echo wp_json_encode(get_option("wprs_cap_fixture_ids"));'))
    variants = {'base': {}, 'options': {'page_for_posts': ids['posts']['author-page-publish'], 'page_on_front': 2,
                                        'wp_page_for_privacy_policy': ids['posts']['editor-page-draft'], 'link_manager_enabled': 1}}
    results = []
    for variant, overrides in variants.items():
        with capability_fixture_options(overrides):
            lines = native.wp('eval-file', str(ROOT / 'harness/php/caps-oracle.php'), variant).splitlines()
            corpus = [json.loads(line) for line in lines if line.strip()]
            process = subprocess.run([str(BINARY), 'cap-check', '--config', str(target_config())],
                                     input=''.join(json.dumps(c['request']) + '\n' for c in corpus),
                                     text=True, capture_output=True)
        if process.returncode:
            raise RuntimeError('Rust capability checker failed: ' + process.stderr)
        actuals = [json.loads(line) for line in process.stdout.splitlines()]
        if len(actuals) != len(corpus):
            raise RuntimeError('Rust capability checker returned the wrong vector count')
        for i, (case, actual) in enumerate(zip(corpus, actuals)):
            passed = actual == case['expected']
            result = {'id': f"caps:{variant}:{case['request']['op']}:{i:05}", 'kind': 'caps', 'passed': passed,
                      'request': case['request']}
            if not passed:
                result.update(expected=case['expected'], actual=actual)
            results.append(result)
    results.append({'id': 'suite:caps', 'kind': 'caps-suite', 'vector_count': len(results),
                    'passed': bool(results) and all(r['passed'] for r in results)})
    return results


def config_cases(selected):
    case_id = 'config:serve-refuses-multisite'
    if selected is not None and selected != case_id:
        return []
    # No site rows or running service settings are changed. Keep the copied
    # credentials private and remove the temporary configuration on every exit.
    path = LOCAL / 'multisite-refusal.toml'
    try:
        native.private_file(path, target_config().read_text() + '\nMULTISITE = true\n')
        process = subprocess.run([str(BINARY), 'serve', '--config', str(path),
                                  '--listen', '127.0.0.1:0'],
                                 text=True, capture_output=True, timeout=10)
        return [{'id': case_id, 'kind': 'config',
                 'passed': process.returncode == 1
                 and 'multisite network tables are missing' in process.stderr,
                 'exit_code': process.returncode}]
    finally:
        path.unlink(missing_ok=True)


def database_cases(selected):
    ids = ['database:session', 'database:reuse', 'database:zero-date',
           'database:missing-marker', 'database:marker-version', 'database:schema-version',
           'database:serve-refuses-unmarked']
    wanted = [case for case in ids if selected is None or case == selected]
    if not wanted:
        return []
    config = target_config()
    process = subprocess.run([str(BINARY), 'db-check', '--config', str(config)], text=True, capture_output=True)
    if process.returncode:
        raise RuntimeError('Database startup probe failed: ' + process.stderr)
    actual = json.loads(process.stdout)
    oracle = json.loads((ROOT / 'harness/golden/database.json').read_text())['session']
    cases = [
        {'id': 'database:session', 'passed': actual['initial'] == oracle, 'expected': oracle, 'actual': actual['initial']},
        {'id': 'database:reuse', 'passed': actual['reused'] == oracle and actual['same_connection'] and actual['request_variable_cleared'], 'actual': actual},
        {'id': 'database:zero-date', 'passed': actual['zero_date_roundtrip']},
    ]
    # Deliberately corrupt only the disposable target options; restore each exact
    # value before proceeding. SQL text and credentials are never printed.
    original = native.sql(f"SELECT option_name,HEX(option_value) FROM {TARGET_DB}.wp_options WHERE option_name IN ('wprs_db_version','db_version')")
    saved = dict(line.split('\t', 1) for line in original.splitlines())
    for case_id, option, replacement, message in [
        ('database:missing-marker', 'wprs_db_version', None, 'Databases made by PHP WordPress are not supported'),
        ('database:marker-version', 'wprs_db_version', '999', 'Unsupported wprs_db_version'),
        ('database:schema-version', 'db_version', '1', 'does not match the pinned WordPress schema'),
        ('database:serve-refuses-unmarked', 'wprs_db_version', None, 'Databases made by PHP WordPress are not supported'),
    ]:
        if case_id not in wanted:
            continue
        try:
            # Renaming the marker models absence without changing option IDs,
            # autoload flags, row counts or auto_increment metadata.
            if replacement is None:
                native.sql(f"UPDATE {TARGET_DB}.wp_options SET option_name='wprs_harness_hidden_marker' WHERE option_name='{option}'")
            else:
                native.sql(f"UPDATE {TARGET_DB}.wp_options SET option_value='{replacement}' WHERE option_name='{option}'")
            command = 'serve' if case_id == 'database:serve-refuses-unmarked' else 'db-check'
            probe = subprocess.run([str(BINARY), command, '--config', str(config)], text=True, capture_output=True, timeout=15)
            cases.append({'id': case_id, 'passed': probe.returncode != 0 and message in probe.stderr,
                          'exit_code': probe.returncode, 'expected_error': message,
                          'actual_error': probe.stderr.strip()})
        finally:
            if replacement is None:
                native.sql(f"UPDATE {TARGET_DB}.wp_options SET option_name='{option}' WHERE option_name='wprs_harness_hidden_marker'")
            else:
                native.sql(f"UPDATE {TARGET_DB}.wp_options SET option_value=UNHEX('{saved[option]}') WHERE option_name='{option}'")
    return [{'kind': 'database', **case} for case in cases if case['id'] in wanted]


def hook_cases(selected):
    document = json.loads((ROOT / 'harness/golden/hooks.json').read_text())
    corpus = document['cases']
    required_count = 212
    if (document['reference_version'] != PIN['version']
            or document['source'] != 'wp-includes/plugin.php; wp-includes/class-wp-hook.php'
            or len(corpus) != required_count or {c['id'] for c in corpus} != {f'hooks:{i:04}' for i in range(required_count)}):
        raise RuntimeError('Incomplete or mismatched hook corpus')
    cases = [c for c in corpus if selected is None or selected == 'suite:hooks' or c['id'] == selected]
    if not cases:
        return []
    process = subprocess.run([str(BINARY), 'vectors', 'hooks'],
                             input=''.join(json.dumps(c['input']) + '\n' for c in cases),
                             text=True, capture_output=True)
    if process.returncode:
        raise RuntimeError('Rust hook replayer failed: ' + process.stderr)
    actuals = [json.loads(line) for line in process.stdout.splitlines()]
    if len(actuals) != len(cases):
        raise RuntimeError('Rust hook replayer returned the wrong program count')
    results = [{'id': case['id'], 'kind': 'hooks',
                'passed': json.dumps(actual, sort_keys=True) == json.dumps(case['expected'], sort_keys=True),
                'input': case['input'], 'expected': case['expected'], 'actual': actual}
               for case, actual in zip(cases, actuals)]
    if selected is None or selected == 'suite:hooks':
        results.append({'id': 'suite:hooks', 'kind': 'golden-suite', 'program_count': len(results),
                        'passed': len(results) == required_count and all(c['passed'] for c in results)})
    return results


def cache_cases(selected):
    document = json.loads((ROOT / 'harness/golden/cache.json').read_text())
    corpus = document['cases']
    required_count = 256
    if (document['reference_version'] != PIN['version']
            or document['source'] != 'wp-includes/cache.php; wp-includes/class-wp-object-cache.php'
            or len(corpus) != required_count or {c['id'] for c in corpus} != {f'cache:{i:04}' for i in range(required_count)}):
        raise RuntimeError('Incomplete or mismatched cache corpus')
    cases = [c for c in corpus if selected is None or selected == 'suite:cache' or c['id'] == selected]
    if not cases:
        return []
    process = subprocess.run([str(BINARY), 'vectors', 'cache'],
                             input=''.join(json.dumps(c['input']) + '\n' for c in cases),
                             text=True, capture_output=True)
    if process.returncode:
        raise RuntimeError('Rust cache replayer failed: ' + process.stderr)
    actuals = [json.loads(line) for line in process.stdout.splitlines()]
    if len(actuals) != len(cases):
        raise RuntimeError('Rust cache replayer returned the wrong program count')
    results = [{'id': case['id'], 'kind': 'cache',
                'passed': json.dumps(actual, sort_keys=True) == json.dumps(case['expected'], sort_keys=True),
                'input': case['input'], 'expected': case['expected'], 'actual': actual}
               for case, actual in zip(cases, actuals)]
    if selected is None or selected == 'suite:cache':
        results.append({'id': 'suite:cache', 'kind': 'golden-suite', 'program_count': len(results),
                        'passed': len(results) == required_count and all(c['passed'] for c in results)})
    return results


def option_cases(selected, native_storage=False):
    filename = 'options-php-storage.json' if native_storage else 'options.json'
    prefix = 'native-options' if native_storage else 'options'
    suite = 'suite:' + prefix
    document = json.loads((ROOT / 'harness/golden' / filename).read_text())
    corpus = document['cases']
    required_count = OPTION_CASE_COUNT
    if (document['reference_version'] != PIN['version']
            or document['source'] != 'wp-includes/option.php'
            or document['stored_format_contract'] != ('php' if native_storage else 'SPEC5.3')
            or len(corpus) != required_count or {c['id'] for c in corpus} != {f'options:{i:04}' for i in range(required_count)}):
        raise RuntimeError('Incomplete or mismatched options corpus')
    if native_storage:
        contract = json.loads((ROOT / 'harness/golden/options.json').read_text())['cases']
        if len(contract) != len(corpus) or any(
                left['id'] != right['id'] or json.dumps(left['input'], sort_keys=True) != json.dumps(right['input'], sort_keys=True)
                for left, right in zip(corpus, contract)):
            raise RuntimeError('Native and JSON option corpora must contain identical programs')
    cases = [c for c in corpus if selected is None or selected == suite or c['id'].replace('options:', prefix + ':', 1) == selected]
    if not cases:
        return []
    process = subprocess.run([str(BINARY), 'vectors', 'options'],
                             input=''.join(json.dumps(c['input']) + '\n' for c in cases),
                             text=True, capture_output=True)
    if process.returncode:
        raise RuntimeError('Rust options replayer failed: ' + process.stderr)
    actuals = [json.loads(line) for line in process.stdout.splitlines()]
    if len(actuals) != len(cases):
        raise RuntimeError('Rust options replayer returned the wrong program count')
    results = [{'id': case['id'].replace('options:', prefix + ':', 1), 'kind': 'options-native-storage' if native_storage else 'options',
                'passed': json.dumps(actual, sort_keys=True) == json.dumps(case['expected'], sort_keys=True),
                'input': case['input'], 'expected': case['expected'], 'actual': actual}
               for case, actual in zip(cases, actuals)]
    if selected is None or selected == suite:
        results.append({'id': suite, 'kind': 'native-storage-suite' if native_storage else 'golden-suite', 'program_count': len(results),
                        'passed': len(results) == required_count and all(c['passed'] for c in results)})
    return results


def autoload_cases(selected):
    document = json.loads((ROOT / 'harness/golden/autoload.json').read_text())
    corpus = document['cases']
    required_count = 192
    if (document['reference_version'] != PIN['version']
            or document['source'] != 'wp-includes/option.php'
            or len(corpus) != required_count or {c['id'] for c in corpus} != {f'autoload:{i:04}' for i in range(required_count)}):
        raise RuntimeError('Incomplete or mismatched autoload corpus')
    cases = [c for c in corpus if selected is None or selected == 'suite:autoload' or c['id'] == selected]
    if not cases:
        return []
    process = subprocess.run([str(BINARY), 'vectors', 'autoload'],
                             input=''.join(json.dumps(c['input']) + '\n' for c in cases),
                             text=True, capture_output=True)
    if process.returncode:
        raise RuntimeError('Rust autoload replayer failed: ' + process.stderr)
    actuals = [json.loads(line) for line in process.stdout.splitlines()]
    if len(actuals) != len(cases):
        raise RuntimeError('Rust autoload replayer returned the wrong program count')
    results = [{'id': case['id'], 'kind': 'autoload',
                'passed': json.dumps(actual, sort_keys=True) == json.dumps(case['expected'], sort_keys=True),
                'input': case['input'], 'expected': case['expected'], 'actual': actual}
               for case, actual in zip(cases, actuals)]
    if selected is None or selected == 'suite:autoload':
        results.append({'id': 'suite:autoload', 'kind': 'golden-suite', 'program_count': len(results),
                        'passed': len(results) == required_count and all(c['passed'] for c in results)})
    return results


def sanitize_option_cases(selected):
    document = json.loads((ROOT / 'harness/golden/sanitize-option.json').read_text())
    corpus = document['cases']
    required_count = 2976
    if (document['reference_version'] != PIN['version']
            or document['source'] != 'wp-includes/formatting.php::sanitize_option'
            or len(corpus) != required_count or {c['id'] for c in corpus} != {f'sanitize-option:{i:04}' for i in range(required_count)}):
        raise RuntimeError('Incomplete or mismatched option sanitizer corpus')
    cases = [c for c in corpus if selected is None or selected == 'suite:sanitize-option' or c['id'] == selected]
    if not cases:
        return []
    process = subprocess.run([str(BINARY), 'vectors', 'sanitize-option'],
                             input=''.join(json.dumps(c['input']) + '\n' for c in cases),
                             text=True, capture_output=True)
    if process.returncode:
        raise RuntimeError('Rust option sanitizer replayer failed: ' + process.stderr)
    actuals = [json.loads(line) for line in process.stdout.splitlines()]
    if len(actuals) != len(cases):
        raise RuntimeError('Rust option sanitizer replayer returned the wrong program count')
    results = [{'id': case['id'], 'kind': 'sanitize-option',
                'passed': json.dumps(actual, sort_keys=True) == json.dumps(case['expected'], sort_keys=True),
                'input': case['input'], 'expected': case['expected'], 'actual': actual}
               for case, actual in zip(cases, actuals)]
    if selected is None or selected == 'suite:sanitize-option':
        results.append({'id': 'suite:sanitize-option', 'kind': 'golden-suite', 'program_count': len(results),
                        'passed': len(results) == required_count and all(c['passed'] for c in results)})
    return results


def transient_cases(selected):
    document = json.loads((ROOT / 'harness/golden/transients.json').read_text())
    corpus = document['cases']
    if (document['reference_version'] != PIN['version']
            or document['source'] != 'wp-includes/option.php::transient APIs'
            or document['clock'] != 'observed PHP time(), retry on boundary'
            or len(corpus) != TRANSIENT_CASE_COUNT or {c['id'] for c in corpus} != {f'transients:{i:04}' for i in range(TRANSIENT_CASE_COUNT)}
            or any(type(c['input'].get('oracle_time')) is not int
                   or any(type(c.get(k)) is not int for k in ['clock_before', 'clock_after', 'clock_retries'])
                   or not 0 <= c['clock_retries'] < 10
                   or c['clock_before'] != c['input']['oracle_time'] or c['clock_after'] != c['input']['oracle_time']
                   for c in corpus)):
        raise RuntimeError('Incomplete or unstable-clock transient corpus')
    cases = [c for c in corpus if selected is None or selected == 'suite:transients' or c['id'] == selected]
    if not cases:
        return []
    process = subprocess.run([str(BINARY), 'vectors', 'transients'],
                             input=''.join(json.dumps(c['input']) + '\n' for c in cases),
                             text=True, capture_output=True)
    if process.returncode:
        raise RuntimeError('Rust transient replayer failed: ' + process.stderr)
    actuals = [json.loads(line) for line in process.stdout.splitlines()]
    if len(actuals) != len(cases):
        raise RuntimeError('Rust transient replayer returned the wrong program count')
    results = [{'id': case['id'], 'kind': 'transients',
                'passed': json.dumps(actual, sort_keys=True) == json.dumps(case['expected'], sort_keys=True),
                'input': case['input'], 'expected': case['expected'], 'actual': actual}
               for case, actual in zip(cases, actuals)]
    if selected is None or selected == 'suite:transients':
        results.append({'id': 'suite:transients', 'kind': 'golden-suite', 'program_count': len(results),
                        'passed': len(results) == TRANSIENT_CASE_COUNT and all(c['passed'] for c in results)})
    return results


def option_live_cases(selected):
    case_id = 'options:live-reads'
    if selected is not None and selected != case_id:
        return []
    expected = json.loads(native.wp('eval-file', str(ROOT / 'harness/php/options-check.php')))
    process = subprocess.run([str(BINARY), 'options-check', '--config', str(target_config())],
                             text=True, capture_output=True)
    if process.returncode:
        raise RuntimeError('Live option probe failed: ' + process.stderr)
    actual = json.loads(process.stdout)
    reads = actual['reads']
    observed = {'reads': [{'name': row['name'], 'value': row['value']} for row in reads],
                'bulk': actual['bulk']}
    passed = (actual['write_sql_probe'] is True and len(reads) == 6 and all(row['cached_matches'] and row['fresh_matches'] for row in reads)
              and json.dumps(observed, sort_keys=True) == json.dumps(expected, sort_keys=True))
    return [{'id': case_id, 'kind': 'options-live', 'passed': passed,
             'expected': expected, 'actual': actual}]


def registry_cases(selected):
    case_id = 'query:registry'
    if selected is not None and selected not in (case_id, 'query:main'):
        return []
    expected = json.loads(native.wp('eval-file', str(ROOT / 'harness/php/registry-check.php')))
    process = subprocess.run([str(BINARY), 'registry-dump'], text=True, capture_output=True)
    if process.returncode:
        raise RuntimeError('Registry dump failed: ' + process.stderr)
    actual = json.loads(process.stdout)
    return [{'id': case_id, 'kind': 'query', 'passed': actual == expected,
             'differences': {k: {'reference': expected[k], 'wprs': actual.get(k)} for k in expected if expected[k] != actual.get(k)}}]


def block_registry_cases(selected):
    case_id = 'blocks:registry'
    if selected is not None and selected != case_id:
        return []
    reference = json.loads(native.wp('eval-file', str(ROOT / 'harness/php/block-registry.php')))
    expected = {name: {'dynamic': t['dynamic'], 'supports': t['supports'] if t['supports'] else [],
                       'style_handles': t['style_handles']} for name, t in reference.items()}
    process = subprocess.run([str(BINARY), 'block-registry-dump'], text=True, capture_output=True)
    if process.returncode:
        raise RuntimeError('Block registry dump failed: ' + process.stderr)
    actual = json.loads(process.stdout)
    differences = {name: {'reference': expected.get(name), 'wprs': actual.get(name)}
                   for name in sorted(set(expected) | set(actual)) if expected.get(name) != actual.get(name)}
    return [{'id': case_id, 'kind': 'blocks', 'passed': not differences, 'differences': differences}]


def query_cases(selected):
    """WP::parse_request + main WP_Query + handle_404 for anonymous GET paths.

    PHP runs against the reference install, Rust against the transferred
    fixture; every reported field (request vars, conditional flags, SQL with
    placeholder escapes removed, post/comment IDs and counts) must match."""
    paths = json.loads((ROOT / 'harness/query_paths.json').read_text())
    ids = {f'query:{path}': path for path in paths}
    if selected is not None and selected != 'query:main' and selected not in ids:
        return []
    chosen = [path for case_id, path in ids.items() if selected in (None, 'query:main', case_id)]
    inputs = LOCAL / 'query-inputs.json'
    json_write(inputs, chosen)
    expected = json.loads(native.wp('eval-file', str(ROOT / 'harness/php/query-check.php'), str(inputs)))
    process = subprocess.run([str(BINARY), 'query-check', '--config', str(target_config()), str(inputs)],
                             text=True, capture_output=True, timeout=300)
    if process.returncode:
        raise RuntimeError('Query probe failed: ' + process.stderr)
    actual = json.loads(process.stdout)
    results = []
    for want, got in zip(expected, actual):
        diffs = {key: {'reference': want[key], 'wprs': got.get(key)} for key in want if got.get(key) != want[key]}
        if 'error' in got:
            diffs['error'] = got['error']
        results.append({'id': f"query:{want['path']}", 'kind': 'query', 'passed': not diffs,
                        'differences': diffs})
    if selected in (None, 'query:main'):
        # Aggregate evidence the parity ledger cites for the ported query symbols.
        results.append({'id': 'query:main', 'kind': 'query-suite',
                        'passed': len(results) == len(paths) and all(r['passed'] for r in results)})
    return results


def query_args_cases(selected):
    """`new WP_Query( $args )` for argument arrays no URL reaches (meta
    queries, array orderby): request SQL, post IDs and counts must match."""
    cases = json.loads((ROOT / 'harness/query_args.json').read_text())
    ids = {f"query-args:{case['id']}" for case in cases}
    if selected is not None and selected != 'query-args:main' and selected not in ids:
        return []
    chosen = [case for case in cases if selected in (None, 'query-args:main', f"query-args:{case['id']}")]
    inputs = LOCAL / 'query-args-inputs.json'
    json_write(inputs, chosen)
    expected = json.loads(native.wp('eval-file', str(ROOT / 'harness/php/query-args-check.php'), str(inputs)))
    process = subprocess.run([str(BINARY), 'query-check', '--config', str(target_config()), str(inputs)],
                             text=True, capture_output=True, timeout=300)
    if process.returncode:
        raise RuntimeError('Query arguments probe failed: ' + process.stderr)
    actual = json.loads(process.stdout)
    results = []
    for want, got in zip(expected, actual):
        diffs = {key: {'reference': want[key], 'wprs': got.get(key)} for key in want if got.get(key) != want[key]}
        if 'error' in got:
            diffs['error'] = got['error']
        results.append({'id': f"query-args:{want['id']}", 'kind': 'query', 'passed': not diffs,
                        'differences': diffs})
    if selected in (None, 'query-args:main'):
        results.append({'id': 'query-args:main', 'kind': 'query-suite',
                        'passed': len(results) == len(cases) and all(r['passed'] for r in results)})
    return results


def transient_live_cases(selected):
    case_id = 'transients:live-ctx'
    if selected is not None and selected != case_id:
        return []
    # Earlier checks legitimately make the reference write rows (a first-use
    # widget option, an expired theme cache). Reset the target here so the
    # comparison below measures only what the two probes themselves leave behind.
    transfer()
    expected = json.loads(native.wp('eval-file', str(ROOT / 'harness/php/transients-check.php')))
    process = subprocess.run([str(BINARY), 'transients-check', '--config', str(target_config()),
                              '--cleanup-now', str(expected['cleanup']['now'])],
                             text=True, capture_output=True)
    if process.returncode:
        raise RuntimeError('Live transient probe failed: ' + process.stderr)
    actual = json.loads(process.stdout)
    native.wp('eval-file', str(ROOT / 'harness/php/snapshot.php'), 'compare', str(LOCAL / 'transient-live-state.json'))
    state = json.loads((LOCAL / 'transient-live-state.json').read_text())
    passed = (actual['ttl_in_range'] is True and actual['timeout_preserved'] is True
              and actual['only_anchor_left'] is True and actual['expired'] is False
              and state['passed'] and json.dumps(actual, sort_keys=True) == json.dumps(expected, sort_keys=True))
    return [{'id': case_id, 'kind': 'transients-live', 'passed': passed,
             'expected': expected, 'actual': actual, 'fixture_state': state}]


def nullable_state_cases(selected):
    case_id = 'state:null-vs-empty'
    if selected is not None and selected != case_id:
        return []
    rows = native.sql(f"SELECT meta_id,meta_value IS NULL FROM {TARGET_DB}.wp_postmeta WHERE meta_key='wprs_sql_null'").splitlines()
    if len(rows) != 1:
        raise RuntimeError('Prepare the nullable metadata fixture before replaying this case')
    row_id, was_null = rows[0].split('\t')
    row_id = int(row_id)
    if was_null != '1':
        raise RuntimeError('Nullable target fixture is not SQL NULL; refusing to overwrite unknown state')
    try:
        native.sql(f"UPDATE {TARGET_DB}.wp_postmeta SET meta_value='' WHERE meta_id={row_id}")
        native.wp('eval-file', str(ROOT / 'harness/php/snapshot.php'), 'compare', str(LOCAL / 'null-negative.json'))
        corrupted = json.loads((LOCAL / 'null-negative.json').read_text())
    finally:
        native.sql(f"UPDATE {TARGET_DB}.wp_postmeta SET meta_value=NULL WHERE meta_id={row_id}")
    native.wp('eval-file', str(ROOT / 'harness/php/snapshot.php'), 'compare', str(LOCAL / 'null-restored.json'))
    restored = json.loads((LOCAL / 'null-restored.json').read_text())
    passed = (not corrupted['passed'] and any(d['kind'] == 'rows' and d.get('table') == 'wp_postmeta'
                                              for d in corrupted['differences']) and restored['passed'])
    return [{'id': case_id, 'kind': 'state', 'passed': passed,
             'corruption_detected': corrupted, 'restored': restored}]


MINIMUM_FREE_GIB = 8


def build_and_tests():
    # A build that runs out of disk fails half way through linking and leaves a
    # confusing error. Refuse early instead, with the way out.
    free = shutil.disk_usage(ROOT).free / 2**30
    if free < MINIMUM_FREE_GIB:
        raise RuntimeError(f'Only {free:.1f} GiB free; the build needs {MINIMUM_FREE_GIB} GiB. '
                           'Run `cargo clean` in worktrees that are finished, then retry.')
    with stage('build: cargo fmt'):
        execute(['cargo', 'fmt', '--all', '--check'])
    with stage('build: cargo clippy'):
        execute(['cargo', 'clippy', '--workspace', '--all-targets', '--', '-D', 'warnings'])
    with stage('build: cargo test'):
        execute(['cargo', 'test', '--workspace'])
    with stage('build: cargo build'):
        execute(['cargo', 'build'])
    with stage('build: harness comparator tests'):
        result = execute([sys.executable, '-m', 'unittest', 'discover', '-s', 'harness/tests', '-v'])
    print('Rust formatting, clippy, tests and build: passed; harness comparator tests: passed')


def update_parity_report(cases):
    """Merge freshly run differential case results into this instance's parity report."""
    path = LOCAL / 'parity-report.json'
    by_id = {}
    if path.exists():
        saved = json.loads(path.read_text())
        if saved.get('reference_version') == PIN['version']:
            for case in saved.get('cases', []):
                by_id[case['id']] = {'id': case['id'], 'kind': case.get('kind', ''), 'passed': bool(case['passed'])}
    for case in cases:
        by_id[case['id']] = {'id': case['id'], 'kind': case.get('kind', ''), 'passed': bool(case['passed'])}
    json_write(path, {'reference_version': PIN['version'], 'cases': [by_id[k] for k in sorted(by_id)]}, compact=True)


def parity_reports():
    reports = []
    for family in ('unit', 'scale'):
        candidate = SHARED / 'instances' / f'{instance.CHECKOUT}_{family}' / 'report.json'
        if candidate.exists():
            reports.append(candidate)
    for name in ('report.json', 'parity-report.json'):
        candidate = LOCAL / name
        if candidate.exists():
            reports.append(candidate)
    return reports or [LOCAL / 'report.json']


def parity():
    command = [BINARY, 'parity', '--inventory', LOCAL / 'inventory.json']
    for report in parity_reports():
        command.extend(['--report', report])
    return execute(command)


# Self-contained state suites: each sets up, transfers and restores its own
# fixture state, so they need no earlier suite. In report order.
STATE_SUITES = ['login_post_check', 'admin_screens_check', 'comment_post_check', 'login_reset_check',
                'login_mail_check', 'register_check', 'preview_check', 'editor_check', 'site_editor_check',
                'media_upload_check', 'image_edit_check', 'cron_check', 'admin_comment_check', 'admin_terms_check',
                'admin_users_check', 'admin_settings_check', 'confirm_action_check', 'privacy_requests_check',
                'admin_core_check', 'rest_user_create_check', 'rest_permission_matrix_check', 'admin_nav_menus_check', 'cli_check',
                'media_blocks_check', 'synced_blocks_check', 'http_client_check', 'post_api_check', 'taxonomy_api_check',
                'xmlrpc_check', 'upgrade_api_check']
# A complete quick gate runs them on helper instances of this checkout (their
# own databases, reference server and ports, named <instance>s1..s4) while
# this instance runs everything else. WPRS_SHARDS=0 runs them here instead.
# Balanced by measured seconds on an idle machine (gate of 2026-11-20): the
# gate takes as long as its slowest instance, and each list sums to about
# 850-890 s. Re-balance when a suite grows; `./harness/run quick` prints the
# per-suite stage timings.
SHARD_PLAN = [['site_editor_check', 'login_post_check', 'register_check', 'login_mail_check',
               'confirm_action_check', 'media_blocks_check', 'taxonomy_api_check'],
              ['media_upload_check', 'image_edit_check', 'cron_check', 'admin_settings_check', 'login_reset_check',
                'preview_check', 'xmlrpc_check', 'upgrade_api_check'],
              ['admin_core_check', 'admin_screens_check', 'comment_post_check', 'rest_user_create_check',
               'rest_permission_matrix_check', 'cli_check', 'synced_blocks_check'],
              ['admin_terms_check', 'editor_check', 'admin_users_check', 'privacy_requests_check',
               'admin_comment_check', 'admin_nav_menus_check', 'http_client_check', 'post_api_check']]


def state_suite(module, selected):
    # Suites create their fixture checkpoints and private payloads
    # exclusively. A killed run leaves them behind, and its suite's writes
    # stay in the reference database (fixtures.php only adds rows). The
    # pristine `*-fixture-checkpoint.json` holds the state from before those
    # writes: restore it, reload this checkout's fixtures and transfer, then
    # remove every leftover file.
    stale = sorted(LOCAL.glob('*-fixture-checkpoint.json'))
    if stale:
        native.wp('eval-file', str(ROOT / 'harness/php/rest-write-state.php'), 'restore', str(stale[0]))
    for pattern in ('*-checkpoint.json', '*-private.json'):
        for leftover in LOCAL.glob(pattern):
            leftover.unlink(missing_ok=True)
    if stale:
        prepare_instance()
        transfer()
    cases = importlib.import_module(module).cases
    # A shard runs several suites in this one process, and a suite that steps
    # the fixed clock leaves it slowed until release(). Release it around each
    # suite, so a suite that does not step it (login_post_check compares
    # cookie expirations with this process's time.time()) reads the real
    # clock, and one killed mid-step cannot freeze the next.
    fixed_clock.release()
    try:
        return cases(native, ROOT, LOCAL, BINARY, target_config(), selected, fetch)
    finally:
        fixed_clock.release()


def shard_dir(name):
    return SHARED / 'instances' / name


def start_shards():
    count = int(os.environ.get('WPRS_SHARDS', str(len(SHARD_PLAN))))
    if count <= 0 or os.environ.get('WPRS_SHARD_OF') or instance.FAMILY != 'smoke':
        return None
    count = min(count, len(SHARD_PLAN))
    plan = [[] for _ in range(count)]
    for i, modules in enumerate(SHARD_PLAN):
        plan[i % count].extend(modules)
    if sorted(m for modules in plan for m in modules) != sorted(STATE_SUITES):
        raise RuntimeError('SHARD_PLAN must list every state suite once')
    shards = []
    # A parent error or a partly launched gate must stop its own children.
    atexit.register(stop_shards, shards)
    log_directory = os.environ.get('WPRS_SHARD_LOG_DIR')
    if log_directory:
        Path(log_directory).mkdir(parents=True, exist_ok=True)
    for i, modules in enumerate(plan, 1):
        name = f'{instance.CHECKOUT}s{i}'
        directory = shard_dir(name)
        directory.mkdir(parents=True, exist_ok=True)
        (directory / 'shard-report.json').unlink(missing_ok=True)
        env = {**os.environ, 'WPRS_INSTANCE': name, 'WPRS_SHARD_OF': instance.NAME}
        env.pop('WPRS_INSTANCE_DIR', None)
        log_path = Path(log_directory) / f'{name}.log' if log_directory else directory / 'shard.log'
        with log_path.open('w') as log:
            process = subprocess.Popen([sys.executable, '-u', str(ROOT / 'harness/runner.py'), 'shard', ','.join(modules)],
                                       cwd=ROOT, env=env, stdout=log, stderr=subprocess.STDOUT)
        shards.append((name, modules, process, log_path))
    print('State suites running on shard instances: ' + ', '.join(n for n, *_ in shards), flush=True)
    return shards


def stop_shards(shards):
    for _name, _modules, process, _log in shards:
        if process.poll() is None:
            process.terminate()
    for _name, _modules, process, _log in shards:
        try:
            process.wait(timeout=30)
        except subprocess.TimeoutExpired:
            process.kill()


def shard_failure(name, modules, log_path, reason):
    # The queue can direct output outside its resettable instances from the
    # start, keeping lines written even if the whole gate is killed. Other
    # callers get an archived copy when the parent observes the failure.
    evidence = log_path
    try:
        if log_path.parent == shard_dir(name):
            archive = SHARED / 'shard-failures'
            archive.mkdir(parents=True, exist_ok=True)
            copy = Path(tempfile.mkdtemp(prefix=f'{name}-', dir=archive)) / log_path.name
            shutil.copyfile(log_path, copy)
            evidence = copy
    except OSError as error:
        print(f'Could not archive shard {name} log: {error}', file=sys.stderr)
    try:
        with evidence.open(errors='replace') as log:
            for line in deque(log, maxlen=32):
                print(f'[{name}] {line.rstrip()}', file=sys.stderr)
    except OSError as error:
        print(f'Could not read shard {name} log: {error}', file=sys.stderr)
    return RuntimeError(f'Shard {name} ({", ".join(modules)}) failed ({reason}); log: {evidence}')


def join_shards(shards):
    cases = []
    for name, modules, process, log_path in shards:
        code = process.wait()
        if code:
            raise shard_failure(name, modules, log_path, f'exit status {code}')
        report = shard_dir(name) / 'shard-report.json'
        try:
            data = json.loads(report.read_text())
        except (OSError, ValueError) as error:
            raise shard_failure(name, modules, log_path, str(error)) from error
        cases.extend(data['cases'])
        STAGES.extend((f'[{name}] {stage_name}', seconds) for stage_name, seconds in data['stages'])
    return cases


def run_shard(modules):
    """One helper instance's part of a quick gate: fresh fixtures and target,
    then the named state suites, written to shard-report.json."""
    if not os.environ.get('WPRS_SHARD_OF'):
        raise RuntimeError('shard runs only as part of a quick gate')
    unknown = set(modules) - set(STATE_SUITES)
    if unknown:
        raise RuntimeError('Unknown state suites: ' + ', '.join(sorted(unknown)))
    print('Shard: starting reference and loading fixtures')
    with stage('prepare_instance (reference start + fixtures)'):
        prepare_instance()
    print('Shard: transferring fixture to target')
    with stage('transfer (target DB reset)'):
        transfer()
    cases = []
    for module in modules:
        print(f'Shard: running {module}')
        with stage(f'cases: {module}'):
            cases.extend(state_suite(module, None))
    json_write(LOCAL / 'shard-report.json', {'cases': cases, 'stages': STAGES})
    return 0


def http_run(cases):
    """Run HTTP corpus cases against a fresh Rust server; results in input order."""
    # The process exists only for this run; never reuse another listener.
    native.available(instance.ports()[1])
    with (LOCAL / 'wprs.log').open('w') as log:
        server = subprocess.Popen([str(BINARY), 'serve', '--config', str(target_config()), '--listen', instance.wprs_listen()], cwd=ROOT, stdout=log, stderr=log)
        try:
            for _ in range(100):
                if server.poll() is not None:
                    raise RuntimeError(f'Rust server exited; inspect {LOCAL / "wprs.log"}')
                try:
                    health = fetch(instance.wprs_base(), '/__wprs/health')
                    if server.poll() is None and health['status'] == 200:
                        break
                except OSError:
                    pass
                time.sleep(.05)
            else:
                raise RuntimeError('Rust server did not become ready')
            # Plain GETs leave no state behind, so they run in parallel
            # first. Writes and option overrides change the databases,
            # and wp-login.php responses carry time()-based cookie
            # expiries that must land in the same second on both
            # servers, so those run one at a time afterwards. Report
            # order is kept.
            from concurrent.futures import ThreadPoolExecutor
            workers = max(1, int(os.environ.get('WPRS_HTTP_WORKERS', '8')))
            parallel = [i for i, c in enumerate(cases)
                        if c.get('method', 'GET') == 'GET' and not c.get('option_overrides')
                        and not c.get('same_second')
                        and not c['path'].startswith('/wp-login.php')]
            results = [None] * len(cases)
            with ThreadPoolExecutor(workers) as pool:
                for i, result in zip(parallel, pool.map(lambda i: http_case(cases[i]), parallel)):
                    results[i] = result
            for i, c in enumerate(cases):
                if results[i] is None:
                    results[i] = http_case(c)
            return results
        finally:
            server.terminate()
            try:
                server.wait(timeout=10)
            except subprocess.TimeoutExpired:
                server.kill()
                server.wait()


# `./harness/run suite <name>[,<name>...]`: the fast development check. It
# builds, resets this instance's fixtures and target, runs only the named
# groups and compares their failures with the baseline (a baseline case that
# was not run is not reported). It never writes report.json or gate.json, so
# it cannot stand in for the gate. Names: a state suite module
# (site_editor_check), an in-process group (see SUITE_GROUPS), or
# http:<prefix> for HTTP corpus cases whose ID starts with that prefix.
def suite_groups():
    from schema_check import cases as schema
    from install_check import cases as install
    import theme_check
    from comment_check import cases as comment_block
    from media_check import cases as media
    from template_tags_check import cases as template_tags_cases
    from link_template_check import cases as link_template
    from theme_api_check import cases as theme_api
    from assets_check import cases as assets
    from admin_check import cases as admin
    config = target_config()
    return {
        'auth': lambda: auth_cases(None), 'capability': lambda: capability_cases(None),
        'config': lambda: config_cases(None), 'database': lambda: database_cases(None),
        'schema': lambda: schema(native, ROOT, LOCAL, BINARY, config, None),
        'install': lambda: install(native, ROOT, LOCAL, BINARY, config, None),
        'option_live': lambda: option_live_cases(None), 'transient_live': lambda: transient_live_cases(None),
        'registry': lambda: registry_cases(None), 'block_registry': lambda: block_registry_cases(None),
        'query': lambda: query_cases(None), 'query_args': lambda: query_args_cases(None),
        'theme': lambda: (theme_check.cases(native, ROOT, LOCAL, BINARY, config, None)
                          + theme_check.block_cases(native, ROOT, LOCAL, BINARY, config, None)
                          + theme_check.pattern_cases(native, ROOT, LOCAL, BINARY, None)
                          + theme_check.json_cases(native, ROOT, LOCAL, BINARY, None)
                          + theme_check.canvas_cases(native, ROOT, LOCAL, BINARY, config, None)),
        'template_tags': lambda: template_tags_cases(native, ROOT, LOCAL, BINARY, config, None),
        'comment_block': lambda: comment_block(native, ROOT, LOCAL, BINARY, config, None),
        'media': lambda: media(native, ROOT, LOCAL, BINARY, config, None),
        'link_template': lambda: link_template(native, ROOT, LOCAL, BINARY, config, None),
        'theme_api': lambda: theme_api(native, ROOT, LOCAL, BINARY, config, None),
        'assets': lambda: assets(config, None),
        'admin': lambda: admin(native, ROOT, LOCAL, BINARY, config, None, fetch),
        'golden': lambda: golden_cases(None), 'storage': lambda: storage_cases(None),
        'database_vectors': lambda: database_vectors(None),
        'hook': lambda: hook_cases(None), 'cache': lambda: cache_cases(None),
        'option': lambda: option_cases(None), 'autoload': lambda: autoload_cases(None),
        'sanitize_option': lambda: sanitize_option_cases(None), 'transient': lambda: transient_cases(None),
    }


SUITE_GROUPS = ['auth', 'capability', 'config', 'database', 'database_vectors', 'schema', 'install',
                'option_live', 'transient_live', 'registry', 'block_registry', 'query', 'query_args',
                'theme', 'template_tags', 'comment_block', 'media', 'link_template', 'theme_api', 'assets', 'admin', 'golden', 'storage', 'hook',
                'cache', 'option', 'autoload', 'sanitize_option', 'transient']


def run_suite(spec):
    names = [name.strip() for name in (spec or '').split(',') if name.strip()]
    unknown = [n for n in names if n not in STATE_SUITES and n not in SUITE_GROUPS and not n.startswith('http:')]
    if not names or unknown:
        raise RuntimeError('suite needs names from: ' + ', '.join(STATE_SUITES + SUITE_GROUPS)
                           + ', http:<prefix>' + (f' (unknown: {", ".join(unknown)})' if unknown else ''))
    with stage('build: cargo build'):
        execute(['cargo', 'build'])
    with stage('prepare_instance (reference start + fixtures)'):
        prepare_instance()
    with stage('transfer (target DB reset)'):
        transfer()
    if not inventory_is_current():
        prepare_inventory()
    groups = suite_groups()
    corpus = json.loads((LOCAL / 'corpus.json').read_text())
    cases = []
    for name in names:
        with stage(f'cases: {name}'):
            if name in STATE_SUITES:
                cases.extend(state_suite(name, None))
            elif name.startswith('http:'):
                selected = [c for c in corpus['cases'] if c['id'].startswith(name)]
                if not selected:
                    raise RuntimeError(f'No HTTP corpus case ID starts with {name}')
                cases.extend(http_run(selected))
            else:
                cases.extend(groups[name]())
    verdict = gate.evaluate(cases, gate.load(instance.FAMILY), complete=False)
    path = LOCAL / 'suite-report.json'
    json_write(path, {'reference_version': PIN['version'], 'suites': names, 'cases': cases, 'verdict': verdict},
                compact=True)
    update_parity_report(cases)
    new = set(verdict['regressions'])
    failures = sorted((c for c in cases if not c['passed']), key=lambda c: c['id'] not in new)
    for failure in [f for f in failures if f['id'] in new][:10]:
        if failure.get('differences'):
            print('NEW', failure['id'], failure['differences'][0].get('diff', json.dumps(failure['differences'][0]))[:2000])
        else:
            print('NEW', failure['id'], 'expected:', failure.get('expected'), 'actual:', failure.get('actual'))
    print(f'{len(cases)} case(s) run, {len(failures)} failing ({verdict["known_failures"]} in the baseline).')
    print(gate.describe(verdict, instance.FAMILY).replace('Gate: ', 'Suite check: ', 1))
    report_timings()
    print('Full report:', path)
    return int(not verdict['passed'])


def run(command, selected=None):
    if command == 'baseline-propose':
        import families
        return families.propose(sys.modules[__name__])
    if instance.FAMILY != 'smoke':
        # The unit and scale families have their own instance, fixture and
        # generated HTTP corpus; the smoke-only checks below do not apply.
        import families
        return families.run(sys.modules[__name__], command, selected)
    if command == 'shard':
        return run_shard(selected.split(','))
    if command == 'suite':
        return run_suite(selected)
    if command == 'parity':
        if not BINARY.exists():
            with stage('build: cargo build'):
                execute(['cargo', 'build'])
        if not inventory_is_current():
            with stage('prepare_instance (reference start + fixtures)'):
                prepare_instance()
            prepare_inventory()
        print(parity().strip())
        return 0
    if command in ('prepare', 'full'):
        with stage('prepare'):
            prepare()
    elif command == 'quick' or not (LOCAL / 'corpus.json').exists():
        # Committed golden vectors are reused. Fixtures and the target snapshot
        # are rebuilt, so a stale or foreign snapshot cannot cause a failure.
        with stage('prepare_instance (reference start + fixtures)'):
            prepare_instance()
        with stage('transfer (target DB reset)'):
            transfer()
        if not inventory_is_current():
            prepare_inventory()
    elif command == 'case' and fixed_clock.marker() and not fixed_clock.active():
        # The queue's isolated precheck can reuse fixtures created by the
        # previous checkout. Refresh PHP when its clock shim has changed.
        with stage('refresh reference clock'):
            execute([ROOT / 'harness/native', 'start'])
    if command == 'prepare':
        return 0
    target_config()
    if command != 'case':
        build_and_tests()
    if not selected and command in ('quick', 'full'):
        with stage('checking linked Rust reachability'):
            import ports_reachability
            entries, findings = ports_reachability.audit(ROOT, full_binary=BINARY)
            if ports_reachability.summarize(entries, findings, enforce=True):
                raise RuntimeError('Ledger claims name functions absent from the application build')
    shards = start_shards() if command == 'quick' and selected is None else None
    corpus = json.loads((LOCAL / 'corpus.json').read_text())
    http_start = None
    report = {'reference_version': PIN['version'], 'fixture_family': corpus['family'], 'cases': []}
    if command != 'golden':
        if selected is None or selected == 'state:fixture-transfer':
            native.wp('eval-file', str(ROOT / 'harness/php/snapshot.php'), 'compare', str(LOCAL / 'snapshot.json'))
            snapshot = json.loads((LOCAL / 'snapshot.json').read_text())
            report['cases'].append({'id': 'state:fixture-transfer', 'kind': 'state', **snapshot})
        with stage('cases: nullable_state_cases'):
            report['cases'].extend(nullable_state_cases(selected))
        with stage('cases: auth_cases'):
            report['cases'].extend(auth_cases(selected))
        with stage('cases: capability_cases'):
            report['cases'].extend(capability_cases(selected))
        with stage('cases: config_cases'):
            report['cases'].extend(config_cases(selected))
        with stage('cases: database_cases'):
            report['cases'].extend(database_cases(selected))
        from schema_check import cases as schema_cases
        with stage('cases: schema_cases'):
            report['cases'].extend(schema_cases(native, ROOT, LOCAL, BINARY, target_config(), selected))
        from install_check import cases as install_cases
        with stage('cases: install_cases'):
            report['cases'].extend(install_cases(native, ROOT, LOCAL, BINARY, target_config(), selected))
        with stage('cases: option_live_cases'):
            report['cases'].extend(option_live_cases(selected))
        with stage('cases: transient_live_cases'):
            report['cases'].extend(transient_live_cases(selected))
        with stage('cases: registry_cases'):
            report['cases'].extend(registry_cases(selected))
        with stage('cases: block_registry_cases'):
            report['cases'].extend(block_registry_cases(selected))
        with stage('cases: query_cases'):
            report['cases'].extend(query_cases(selected))
        with stage('cases: query_args_cases'):
            report['cases'].extend(query_args_cases(selected))
        from theme_check import cases as theme_cases, block_cases as theme_block_cases, pattern_cases as theme_pattern_cases, json_cases as theme_json_cases, canvas_cases as theme_canvas_cases
        with stage('cases: theme_cases'):
            report['cases'].extend(theme_cases(native, ROOT, LOCAL, BINARY, target_config(), selected))
        with stage('cases: theme_block_cases'):
            report['cases'].extend(theme_block_cases(native, ROOT, LOCAL, BINARY, target_config(), selected))
        with stage('cases: theme_pattern_cases'):
            report['cases'].extend(theme_pattern_cases(native, ROOT, LOCAL, BINARY, selected))
        with stage('cases: theme_json_cases'):
            report['cases'].extend(theme_json_cases(native, ROOT, LOCAL, BINARY, selected))
        with stage('cases: theme_canvas_cases'):
            report['cases'].extend(theme_canvas_cases(native, ROOT, LOCAL, BINARY, target_config(), selected))
        from comment_check import cases as comment_block_cases
        with stage('cases: comment_block_cases'):
            report['cases'].extend(comment_block_cases(native, ROOT, LOCAL, BINARY, target_config(), selected))

        from media_check import cases as media_cases
        with stage('cases: media_cases'):
            report['cases'].extend(media_cases(native, ROOT, LOCAL, BINARY, target_config(), selected))
        from link_template_check import cases as link_template_cases
        with stage('cases: link_template_cases'):
            report['cases'].extend(link_template_cases(native, ROOT, LOCAL, BINARY, target_config(), selected))
        from theme_api_check import cases as theme_api_cases
        with stage('cases: theme_api_cases'):
            report['cases'].extend(theme_api_cases(native, ROOT, LOCAL, BINARY, target_config(), selected))
        from assets_check import cases as asset_cases
        with stage('cases: asset_cases'):
            report['cases'].extend(asset_cases(target_config(), selected))
        from admin_check import cases as admin_cases
        with stage('cases: admin_cases'):
            report['cases'].extend(admin_cases(native, ROOT, LOCAL, BINARY, target_config(), selected, fetch))
        if shards is None:
            for module in STATE_SUITES:
                with stage(f'cases: {module}'):
                    report['cases'].extend(state_suite(module, selected))
        cases = [c for c in corpus['cases'] if selected is None or c['id'] == selected]
        http_start = time.monotonic()
        if cases:
            report['cases'].extend(http_run(cases))
    if http_start is not None:
        STAGES.append((f'cases: HTTP corpus ({len(cases)})', time.monotonic() - http_start))
    with stage('cases: golden_cases'):
        report['cases'].extend(golden_cases(selected))
    with stage('cases: storage_cases'):
        report['cases'].extend(storage_cases(selected))
    with stage('cases: database_vectors'):
        report['cases'].extend(database_vectors(selected))
    with stage('cases: hook_cases'):
        report['cases'].extend(hook_cases(selected))
    with stage('cases: cache_cases'):
        report['cases'].extend(cache_cases(selected))
    with stage('cases: option_cases'):
        report['cases'].extend(option_cases(selected))
    with stage('cases: option_cases (native storage)'):
        report['cases'].extend(option_cases(selected, native_storage=True))
    with stage('cases: autoload_cases'):
        report['cases'].extend(autoload_cases(selected))
    with stage('cases: sanitize_option_cases'):
        report['cases'].extend(sanitize_option_cases(selected))
    with stage('cases: transient_cases'):
        report['cases'].extend(transient_cases(selected))
    if shards is not None:
        with stage('waiting for shard instances'):
            report['cases'].extend(join_shards(shards))
    if not report['cases']:
        raise RuntimeError('Unknown case ID: ' + str(selected))
    report['summary'] = {}
    for case in report['cases']:
        count = report['summary'].setdefault(case['kind'], {'passed': 0, 'failed': 0})
        count['passed' if case['passed'] else 'failed'] += 1
    # Preserve the comprehensive report when reproducing a single failure.
    path = LOCAL / ('case-report.json' if selected else 'golden-report.json' if command == 'golden' else 'report.json')
    json_write(path, report, compact=True)
    if not selected and command in ('quick', 'full'):
        with stage('checking ledger claims'):
            import families
            # Unit and scale reports supply these separately from the smoke gate.
            variants = {variant['name'] for group in families.VARIANTS.values() for variant in group}
            prefixes = tuple(f'{kind}:{name}:' for name in sorted(variants) for kind in ('http', 'state'))
            case_ids = {case['id'] for case in report['cases']}
            case_ids.update(suite for suites in families.FAMILY_STATE_SUITES.values() for suite in suites)
            ports_store.check(ROOT, case_ids=case_ids, outside_report=prefixes)
    update_parity_report(report['cases'])
    if not selected and command != 'golden':
        with stage('parity ledger'):
            print(parity().strip())
    for kind, count in report['summary'].items():
        print(f"{kind}: {count['passed']} passed, {count['failed']} failed")
    failures = [c for c in report['cases'] if not c['passed']]
    if selected:
        # Reproducing one case reports that case as it is, baseline or not.
        for failure in failures[:3]:
            print(json.dumps(failure, ensure_ascii=False, indent=2))
        print('Full report:', path)
        report_timings()
        return int(bool(failures))
    return finish(report, path, complete=command in ('quick', 'full'))


def finish(report, path, complete):
    """Print the summary and return the gate's exit code for a suite run."""
    failures = [c for c in report['cases'] if not c['passed']]
    verdict = gate.evaluate(report['cases'], gate.load(instance.FAMILY), complete)
    # Show regressions first: they are what this change has to fix.
    new = set(verdict['regressions'])
    for failure in sorted(failures, key=lambda c: c['id'] not in new)[:3]:
        label = 'NEW ' if failure['id'] in new else 'known '
        if failure.get('differences'):
            print(label + failure['id'], failure['differences'][0].get('diff', json.dumps(failure['differences'][0])))
        else:
            print(label + failure['id'], 'expected:', failure.get('expected'), 'actual:', failure.get('actual'))
    with stage('oracle guard'):
        guard = oracle_guard.check() if complete else None
    json_write(LOCAL / 'gate.json', {'family': instance.FAMILY, 'gate': verdict, 'oracle_guard': guard})
    print(f'{len(failures)} failing case(s) in total; every one stays listed in the report.')
    print(gate.describe(verdict, instance.FAMILY))
    blocked = False
    if guard:
        print(oracle_guard.report(guard))
        blocked = bool(guard['blocked']) and not guard['approval']
    report_timings()
    print('Full report:', path)
    return int(not verdict['passed'] or blocked)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('command', choices=['prepare', 'quick', 'full', 'case', 'suite', 'golden', 'baseline-propose', 'shard', 'parity'], nargs='?', default='quick')
    parser.add_argument('case_id', nargs='?')
    args = parser.parse_args()
    if args.command == 'case' and not args.case_id:
        parser.error('case requires an ID, for example http:home')
    return run(args.command, args.case_id)


if __name__ == '__main__':
    # SIGTERM unwinds like an exception, so `finally` blocks stop the wprs
    # servers this run started instead of orphaning them on fixed ports.
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(143))
    try:
        sys.exit(main())
    except (RuntimeError, OSError, ValueError, subprocess.CalledProcessError) as error:
        if isinstance(error, subprocess.CalledProcessError):
            detail = error.stderr or str(error)
            credentials = SHARED / 'credentials.json'
            if credentials.exists():
                for value in json.loads(credentials.read_text()).values():
                    if isinstance(value, str):
                        detail = detail.replace(value, '[redacted]')
            print('ORACLE ERROR:', detail, file=sys.stderr)
        else:
            print('HARNESS ERROR:', error, file=sys.stderr)
        sys.exit(2)
