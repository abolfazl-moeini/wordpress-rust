"""Offline differential suites for PclZip core utilities, option/descriptor parsing, headers, and archive creation/listing."""

SCRIPT = 'harness/php/pclzip-core-golden.php'
SRC = 'wp-admin/includes/class-pclzip.php'

MTIME = 1700000000  # 2023-11-14 22:13:20 UTC

PROGRAMS = {
    'PclZipUtilCopyBlock': [
        {'data': 'hello world!', 'size': 5},
        {'data': 'abcdefghij', 'size': 10},
        {'data': 'x' * 5000, 'size': 4500},
    ],
    'PclZipUtilRename': [
        {'exists': True, 'content': 'rename me'},
        {'exists': False},
    ],
    'PclZip::privDisableMagicQuotes': [
        {'op': 'disable'},
    ],
    'PclZip::privSwapBackMagicQuotes': [
        {'op': 'swap'},
    ],
    'PclZip::privOpenFd': [
        {'mode': 'wb', 'already_open': False, 'exists': False},
        {'mode': 'rb', 'already_open': False, 'exists': True},
        {'mode': 'rb', 'already_open': False, 'exists': False},
        {'mode': 'rb', 'already_open': True, 'exists': True},
    ],
    'PclZip::privCloseFd': [
        {'open_first': True},
        {'open_first': False},
    ],
    'PclZip::privDirCheck': [
        {'rel': 'sub/nested/dir', 'is_dir': False},
        {'rel': 'with_slash/', 'is_dir': True},
        {'rel': '', 'is_dir': False},
    ],
    'PclZip::privParseOptions': [
        {'args': [77001, '/out/dir', 77007], 'req': {77001: 'optional', 77007: 'optional'}},
        {'args': [77002, 'prefix', 77003, 'strip'], 'req': {77002: 'optional', 77003: 'optional'}},
        {'args': [77008, 'a.txt'], 'req': {77008: 'optional'}},
        {'args': [77008, ['a.txt', 'b.txt']], 'req': {77008: 'optional'}},
        {'args': [77009, '0, 2-4'], 'req': {77009: 'optional'}},
        {'args': [77009, 3], 'req': {77009: 'optional'}},
        {'args': [77009, '5, 1'], 'req': {77009: 'optional'}},
        {'args': [77012, 'my comment'], 'req': {77012: 'optional'}},
        {'args': [77020, 2], 'req': {77020: 'optional', 77022: 'optional'}},
        {'args': [77021, 77022], 'req': {77021: 'optional', 77022: 'optional'}},
        {'args': [77001], 'req': {77001: 'optional'}},
        {'args': [77001, '/x'], 'req': {77007: 'optional'}},
        {'args': [], 'req': {77001: 'mandatory'}},
        {'args': [78003, 'nonexistent_fn_xyz'], 'req': {78003: 'optional'}},
    ],
    'PclZip::privFileDescrParseAtt': [
        {'atts': {79001: 'dir/file.txt', 79005: 'abc', 79004: MTIME, 79006: 'note'}, 'req': {79001: 'mandatory', 79005: 'optional', 79004: 'optional', 79006: 'optional'}},
        {'atts': {79001: 'a/b.txt', 79002: 'c.txt'}, 'req': {79001: 'mandatory', 79002: 'optional'}},
        {'atts': {79001: ''}, 'req': {79001: 'mandatory'}},
        {'atts': {79001: 123}, 'req': {79001: 'mandatory'}},
        {'atts': {79004: 'not_int'}, 'req': {79001: 'mandatory', 79004: 'optional'}},
        {'atts': {79005: 'only_content'}, 'req': {79001: 'mandatory', 79005: 'optional'}},
        {'atts': {99999: 'bad'}, 'req': {79001: 'mandatory'}},
    ],
    'PclZip::privFileDescrExpand': [
        {'descrs': [{'filename': 'virt.txt', 'content': 'hello'}], 'options': {}},
        {'descrs': [{'filename': 'missing_file_xyz.txt'}], 'options': {}},
        {'real_file': 'sample.txt', 'content': 'real data', 'options': {77004: True}},
    ],
    'PclZip::privWriteFileHeader': [
        {'stored_filename': 'a.txt', 'size': 5, 'compressed_size': 5, 'crc': 907060870, 'mtime': MTIME, 'compression': 0, 'flag': 0, 'version_extracted': 10, 'extra': '', 'extra_len': 0},
    ],
    'PclZip::privWriteCentralFileHeader': [
        {'stored_filename': 'a.txt', 'size': 5, 'compressed_size': 5, 'crc': 907060870, 'mtime': MTIME, 'compression': 0, 'flag': 0, 'version': 20, 'version_extracted': 10, 'extra': '', 'extra_len': 0, 'comment': 'hi', 'comment_len': 2, 'disk': 0, 'internal': 0, 'external': 0, 'offset': 0},
    ],
    'PclZip::privWriteCentralHeader': [
        {'nb': 2, 'size': 100, 'offset': 50, 'comment': 'zip comment'},
        {'nb': 0, 'size': 0, 'offset': 0, 'comment': ''},
    ],
    'PclZip::privReadFileHeader': [
        {'valid': True, 'stored_filename': 'hello.txt', 'content': 'hello', 'mtime': MTIME},
        {'valid': False, 'raw': 'NOT_A_ZIP_HEADER'},
    ],
    'PclZip::privReadCentralFileHeader': [
        {'valid': True, 'stored_filename': 'hello.txt', 'content': 'hello', 'mtime': MTIME, 'comment': 'c1'},
        {'valid': False, 'raw': 'BAD_CENTRAL'},
    ],
    'PclZip::privReadEndCentralDir': [
        {'valid': True, 'comment': 'archive note', 'mtime': MTIME},
        {'valid': True, 'comment': '', 'mtime': MTIME},
        {'valid': False, 'raw': 'CORRUPT_FILE_WITHOUT_EOCD'},
    ],
    'PclZip::privCheckFormat': [
        {'exists': True},
        {'exists': False},
    ],
    'PclZip::privCheckFileHeaders': [
        {'local': {'filename': 'a.txt', 'version_extracted': 10, 'flag': 8, 'compression': 8, 'mtime': MTIME, 'filename_len': 5, 'size': 0, 'compressed_size': 0, 'crc': 0},
         'central': {'filename': 'a.txt', 'version_extracted': 10, 'flag': 8, 'compression': 8, 'mtime': MTIME, 'filename_len': 5, 'size': 100, 'compressed_size': 60, 'crc': 12345}},
        {'local': {'filename': 'b.txt', 'version_extracted': 10, 'flag': 0, 'compression': 0, 'mtime': MTIME, 'filename_len': 5, 'size': 5, 'compressed_size': 5, 'crc': 99},
         'central': {'filename': 'b.txt', 'version_extracted': 10, 'flag': 0, 'compression': 0, 'mtime': MTIME, 'filename_len': 5, 'size': 50, 'compressed_size': 50, 'crc': 88}},
    ],
    'PclZip::privList': [
        {'files': [{'name': 'a.txt', 'content': 'hello', 'mtime': MTIME}, {'name': 'sub/b.txt', 'content': 'world!', 'mtime': MTIME}]},
        {'missing': True},
    ],
    'PclZip::listContent': [
        {'files': [{'name': 'one.txt', 'content': 'first', 'mtime': MTIME}, {'name': 'two.txt', 'content': 'second', 'mtime': MTIME}]},
        {'missing': True},
    ],
    'PclZip::properties': [
        {'files': [{'name': 'a.txt', 'content': 'abc', 'mtime': MTIME}], 'comment': 'my zip'},
        {'files': [{'name': 'a.txt', 'content': 'abc', 'mtime': MTIME}, {'name': 'b.txt', 'content': 'def', 'mtime': MTIME}], 'comment': ''},
        {'missing': True},
    ],
    'PclZip::privCreate': [
        {'files': [{'name': 'v1.txt', 'content': 'hello', 'mtime': MTIME}], 'comment': 'created'},
        {'files': [{'name': 'v1.txt', 'content': 'alpha', 'mtime': MTIME}, {'name': 'dir/v2.txt', 'content': 'beta', 'mtime': MTIME}], 'comment': ''},
    ],
    'PclZip::create': [
        {'files': [{'name': 'a.txt', 'content': 'hello world', 'mtime': MTIME}], 'comment': 'zip1', 'no_comp': True},
        {'files': [{'name': 'a.txt', 'content': 'one', 'mtime': MTIME}, {'name': 'b.txt', 'content': 'two', 'mtime': MTIME}], 'comment': '', 'no_comp': True},
        {'invalid_filelist': 12345},
    ],
}

GOLDENS = {name: (SRC, len(progs)) for name, progs in PROGRAMS.items()}


def programs_for(function):
    return PROGRAMS[function]
