"""Differential vectors for wp-includes/pomo/ (all 6 files, 12 classes, 96 methods = 108 symbols)."""

import struct

ENTRY_SRC = 'wp-includes/pomo/entry.php'
PLURAL_SRC = 'wp-includes/pomo/plural-forms.php'
STREAMS_SRC = 'wp-includes/pomo/streams.php'
TRANSLATIONS_SRC = 'wp-includes/pomo/translations.php'
PO_SRC = 'wp-includes/pomo/po.php'
MO_SRC = 'wp-includes/pomo/mo.php'


def _make_be_mo_hex():
    """Build a minimal valid big-endian MO binary containing 1 header + 1 entry."""
    orig0 = b''
    orig1 = b'Hello'
    trans0 = b'Language: es_ES\n'
    trans1 = b'Hola'
    total = 2
    orig_addr = 28
    trans_addr = orig_addr + 8 * total
    hash_addr = trans_addr + 8 * total
    cur = hash_addr
    o_table = []
    o_blobs = bytearray()
    for s in (orig0, orig1):
        o_table.append((len(s), cur))
        o_blobs += s + b'\0'
        cur += len(s) + 1
    t_table = []
    t_blobs = bytearray()
    for s in (trans0, trans1):
        t_table.append((len(s), cur))
        t_blobs += s + b'\0'
        cur += len(s) + 1
    out = bytearray()
    out += struct.pack('>IIIIIII', 0x950412de, 0, total, orig_addr, trans_addr, 0, hash_addr)
    for l, p in o_table:
        out += struct.pack('>II', l, p)
    for l, p in t_table:
        out += struct.pack('>II', l, p)
    out += o_blobs + t_blobs
    return out.hex()


PROGRAMS = {
    'Translation_Entry::key': [
        {
            'steps': [
                ['construct', {}],
                ['construct', {'singular': 'Hello', 'translations': ['Bonjour']}],
                ['construct', {'singular': 'Post', 'context': 'verb', 'translations': ['Publier']}],
                ['construct', {'singular': 'line1\r\nline2\rline3', 'context': 'ctx\r\n2'}],
                ['construct', {'singular': '%d item', 'plural': '%d items', 'translations': ['%d objet', '%d objets']}],
                ['construct_php4', {'singular': 'Old', 'context': 'php4', 'flags': ['php-format']}],
                [
                    'merge',
                    {
                        'singular': 'Hello',
                        'flags': ['php-format', 'fuzzy'],
                        'references': ['a.php:1', 'b.php:2'],
                        'extracted_comments': 'first ',
                    },
                    {
                        'singular': 'Hello',
                        'flags': ['fuzzy', 'c-format'],
                        'references': ['b.php:2', 'c.php:3'],
                        'extracted_comments': 'second',
                    },
                ],
                [
                    'merge',
                    {'singular': 'Same', 'extracted_comments': 'identical'},
                    {'singular': 'Same', 'extracted_comments': 'identical'},
                ],
            ],
        },
    ],
    'Plural_Forms::execute': [
        {
            'steps': [
                {'expr': 'n != 1', 'nums': [0, 1, 2, 10]},
                {'expr': '0', 'nums': [0, 1, 5]},
                {'expr': '(n > 1)', 'nums': [0, 1, 2]},
                {'expr': '(n%10==1 && n%100!=11 ? 0 : n%10>=2 && n%10<=4 && (n%100<10 || n%100>=20) ? 1 : 2)', 'nums': [0, 1, 2, 3, 4, 5, 11, 12, 21, 22, 25, 101, 111]},
                {'expr': 'n==0 ? 0 : n==1 ? 1 : n==2 ? 2 : n%100>=3 && n%100<=10 ? 3 : n%100>=11 ? 4 : 5', 'nums': [0, 1, 2, 3, 10, 11, 99, 100, 101, 103]},
                {'expr': '(n == 1) == 1', 'nums': [0, 1]},
                {'expr': '(n != 1', 'nums': [1]},
                {'expr': 'n != 1)', 'nums': [1]},
                {'expr': 'n : 1', 'nums': [1]},
                {'expr': 'n @@ 1', 'nums': [1]},
                {'expr': 'n $ 1', 'nums': [1]},
                {'expr': '1 2', 'nums': [1]},
            ],
        },
    ],
    'POMO_Reader::readint32': [
        {
            'steps': [
                ['base_reader'],
                ['string_reader', (struct.pack('<I', 0x11223344) + struct.pack('>I', 0x55667788) + struct.pack('<II', 100, 200) + b'tail').hex()],
                ['file_readers', (struct.pack('<II', 0x01020304, 0x05060708) + b'hello!').hex()],
            ],
        },
    ],
    'Translations::translate': [
        {
            'steps': [
                [
                    'base_translations',
                    {'singular': 'Hello', 'translations': ['Bonjour'], 'flags': ['f1'], 'references': ['a.php:1']},
                    {'singular': 'Hello', 'translations': ['Ignored'], 'flags': ['f2'], 'references': ['b.php:2']},
                    {'singular': '%d item', 'plural': '%d items', 'translations': ['%d objet', '%d objets']},
                    {'singular': 'Hello', 'translations': ['Salut'], 'flags': ['f3'], 'references': ['c.php:3']},
                ],
                [
                    'gettext_translations',
                    'Project-Id-Version: WP 7.1\\nPlural-Forms: nplurals=3; plural=(n%10==1 && n%100!=11 ? 0 : n%10>=2 && n%10<=4 && (n%100<10 || n%100>=20) ? 1 : 2);\\nInvalidLineNoColon\\nLanguage: ru_RU\\n',
                ],
                ['noop_translations'],
            ],
        },
    ],
    'PO::export': [
        {
            'steps': [
                [
                    'static_helpers',
                    ['simple', 'with "quotes" and \\slash\tand tab', 'line1\nline2', 'line1\nline2\n', 'trailing\n'],
                    ['"simple"', '"with \\"quotes\\" and \\\\slash\\t\\nend"', '""\n"multi"\n"line"', '"cr\\r\\nfix"'],
                    ['"quoted"', '"leading', 'trailing"', 'plain'],
                ],
                [
                    'export_and_import',
                    [
                        {
                            'singular': 'Hello',
                            'translations': ['Bonjour'],
                            'translator_comments': 'Greeting note',
                            'extracted_comments': 'Shown on home page',
                            'references': ['index.php:10', 'header.php:5'],
                            'flags': ['php-format'],
                        },
                        {
                            'singular': 'Post',
                            'context': 'verb',
                            'translations': ['Publier'],
                        },
                        {
                            'singular': '%d item',
                            'plural': '%d items',
                            'translations': ['%d objet', '%d objets'],
                        },
                        {
                            'singular': 'Untranslated',
                            'translations': [],
                        },
                        {
                            'singular': '\nSurrounded\n',
                            'translations': ['Entoure'],
                        },
                    ],
                ],
            ],
        },
    ],
    'MO::export': [
        {
            'steps': [
                [
                    'roundtrip',
                    [
                        {'singular': 'Hello', 'translations': ['Privet']},
                        {'singular': 'Post', 'context': 'noun', 'translations': ['Zapis']},
                        {'singular': '%d file', 'plural': '%d files', 'translations': ['%d fajl', '%d fajla', '%d fajlov']},
                        {'singular': 'EmptyTrans', 'translations': ['']},
                        {'singular': 'ZeroTrans', 'translations': ['0']},
                        {'singular': 'NoTrans', 'translations': []},
                    ],
                    _make_be_mo_hex(),
                ],
            ],
        },
    ],
}

GOLDEN_SCRIPT = 'harness/php/pomo-golden.php'

GOLDENS = {
    'Translation_Entry::key': (ENTRY_SRC, len(PROGRAMS['Translation_Entry::key'])),
    'Plural_Forms::execute': (PLURAL_SRC, len(PROGRAMS['Plural_Forms::execute'])),
    'POMO_Reader::readint32': (STREAMS_SRC, len(PROGRAMS['POMO_Reader::readint32'])),
    'Translations::translate': (TRANSLATIONS_SRC, len(PROGRAMS['Translations::translate'])),
    'PO::export': (PO_SRC, len(PROGRAMS['PO::export'])),
    'MO::export': (MO_SRC, len(PROGRAMS['MO::export'])),
}


def programs_for(function):
    return PROGRAMS[function]
