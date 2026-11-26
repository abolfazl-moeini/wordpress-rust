"""Random programs for the theme-api:wpdb suite: query(), insert(),
replace(), update(), delete(), get_var/row/col/results and the charset and
length checks of class-wpdb.php, on scratch tables that the suite creates in
both databases and drops afterwards. `{"hex": ...}` carries bytes that are not
UTF-8."""
import random

MAIN = 'wp_wprs_scratch'
BIN = 'wp_wprs_scratch_bin'
LATIN = 'wp_wprs_scratch_l1'
SAFE = 'wp_wprs_scratch_safe'

TABLES = {
    MAIN: ("id bigint unsigned NOT NULL AUTO_INCREMENT PRIMARY KEY,"
           " name varchar(10) CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_520_ci DEFAULT NULL,"
           " code char(4) CHARACTER SET utf8mb4 COLLATE utf8mb4_bin DEFAULT NULL,"
           " legacy varchar(8) CHARACTER SET latin1 DEFAULT NULL,"
           " old varchar(6) CHARACTER SET utf8mb3 DEFAULT NULL,"
           " body text CHARACTER SET utf8mb4,"
           " note tinytext CHARACTER SET utf8mb4,"
           " post_id int DEFAULT NULL,"
           " amount decimal(8,2) DEFAULT NULL,"
           " UNIQUE KEY u (name)"),
    BIN: ("id int NOT NULL AUTO_INCREMENT PRIMARY KEY, data varbinary(8) DEFAULT NULL, blob_col blob"),
    LATIN: ("id int NOT NULL AUTO_INCREMENT PRIMARY KEY, t varchar(5) CHARACTER SET latin1 DEFAULT NULL"),
    SAFE: ("id int NOT NULL AUTO_INCREMENT PRIMARY KEY,"
           " s varchar(6) CHARACTER SET utf8mb4 COLLATE utf8mb4_general_ci DEFAULT NULL"),
}

COLUMNS = {
    MAIN: ['name', 'code', 'legacy', 'old', 'body', 'note', 'post_id', 'amount', 'NAME', 'missing'],
    BIN: ['data', 'blob_col'],
    LATIN: ['t'],
    SAFE: ['s'],
}

INVALID = [{'hex': 'ff'}, {'hex': '61c3'}, {'hex': 'e282'}, {'hex': '41ed9f8042'}, {'hex': 'f09f9880ff'}]
VALUES = ['abc', 'héllo', 'abcdefghijklm', 'ünïcødé long text', '😀x', '😀😀😀😀😀😀😀', '', '0', 'x y',
          "it's", 'ÿ', '中文字符串测试测试', 'café', None, 5, -3, 1.5, True, 'AbC', 'abc ']


# Columns where an ill-formed utf8mb4 literal reaches the server as text:
# see docs/DEVIATIONS.md, "wpdb queries with bytes that are not UTF-8".
LATIN1_COLUMNS = {'legacy', 't'}


def _value(rng, column=None):
    if rng.random() < 0.15 and column not in LATIN1_COLUMNS:
        return rng.choice(INVALID)
    return rng.choice(VALUES)


def _format(rng, n):
    r = rng.random()
    if r < 0.45:
        return None
    if r < 0.6:
        return rng.choice(['%s', '%d', '%f'])
    return [rng.choice(['%s', '%d', '%f', '%s']) for _ in range(rng.randrange(0, n + 2))]


def _data(rng, table, at_least=1):
    columns = [c for c in COLUMNS[table] if c != 'missing' or rng.random() < 0.1]
    picked = rng.sample(columns, rng.randrange(at_least, min(4, len(columns)) + 1))
    return {c: _value(rng, c) for c in picked}


def _where(rng, table):
    if rng.random() < 0.5:
        return {'id': rng.randrange(1, 5)}
    return _data(rng, table)


def _select(rng):
    table = rng.choice([MAIN, MAIN, BIN, LATIN, SAFE])
    cols = rng.choice(['*', 'id', COLUMNS[table][0], 'id, ' + COLUMNS[table][0]])
    query = f"SELECT {cols} FROM {table}"
    r = rng.random()
    if r < 0.3:
        query += f" WHERE {COLUMNS[table][0]} = '{rng.choice(['abc', 'héllo', '😀x', ''])}'"
    elif r < 0.4:
        query += ' ORDER BY id DESC'
    return rng.choice([query, query, query,
                       'SELECT 1, 2', 'SELECT 1 AS a, 2 AS a', 'SELECT NULL', "SELECT ''", "SELECT 'é' AS x",
                       'SELECT 5 AS k UNION SELECT 5 UNION SELECT 6', None, '', '0', '  SELECT 1',
                       f'SHOW FULL COLUMNS FROM {table}', f'DESCRIBE {table}'])


def _query(rng):
    return rng.choice([
        _select(rng),
        f"INSERT INTO {MAIN} (name) VALUES ('q{rng.randrange(9)}')",
        f"REPLACE INTO {MAIN} (id, name) VALUES ({rng.randrange(1, 4)}, 'r')",
        f"UPDATE {MAIN} SET note = 'n' WHERE id > {rng.randrange(3)}",
        f"DELETE FROM {MAIN} WHERE id = {rng.randrange(1, 4)}",
        f"INSERT INTO {MAIN} (nope) VALUES (1)",
        'SELEC 1',
        f"INSERT INTO {SAFE} (s) VALUES ('😀')",
        f"INSERT INTO {MAIN} (name) VALUES ('😀')",
        f"SELECT * FROM {MAIN} WHERE name = 'ü'",
        f"SELECT * FROM {LATIN} WHERE t = 'ü'",
        f"SELECT * FROM {BIN} WHERE data = 'ü'",
        {'hex': '53454c45435420' + "27ff27".encode().hex()},
        {'hex': ('SELECT * FROM ' + MAIN + " WHERE name = '").encode().hex() + 'c3' + "'".encode().hex()},
        {'hex': ('INSERT INTO ' + BIN + " (data) VALUES ('").encode().hex() + 'e9ff' + "')".encode().hex()},
        "SELECT 'x' FROM wp_wprs_missing",
        f"  insert into {MAIN} (name) values ('lower')",
        "SET @a = 1",
        "SELECT 'a' UNION SELECT 'é'",
    ])


def _step(rng):
    r = rng.random()
    table = rng.choice([MAIN, MAIN, MAIN, BIN, LATIN, SAFE])
    if r < 0.2:
        data = _data(rng, table)
        return [rng.choice(['insert', 'replace']), table, data, _format(rng, len(data))]
    if r < 0.3:
        data = _data(rng, table)
        where = _where(rng, table)
        return ['update', table, data, where, _format(rng, len(data)), _format(rng, len(where))]
    if r < 0.36:
        where = _where(rng, table)
        return ['delete', table, where, _format(rng, len(where))]
    if r < 0.46:
        return ['query', _query(rng)]
    if r < 0.54:
        return ['get_var', _select(rng), rng.randrange(3), rng.randrange(3)]
    if r < 0.62:
        return ['get_row', _select(rng), rng.choice(['OBJECT', 'ARRAY_A', 'ARRAY_N', 'object', 'bogus']), rng.randrange(3)]
    if r < 0.68:
        return ['get_col', _select(rng), rng.randrange(3)]
    if r < 0.78:
        return ['get_results', _select(rng), rng.choice(['OBJECT', 'OBJECT_K', 'ARRAY_A', 'ARRAY_N', 'object', 'x'])]
    table = rng.choice([MAIN, MAIN, BIN, LATIN, SAFE, 'wp_wprs_missing', 'WP_WPRS_SCRATCH'])
    column = rng.choice(COLUMNS.get(table, ['x']) + ['missing'])
    which = rng.choice(['table_charset', 'col_charset', 'col_length', 'strip_col', 'strip_col'])
    if which == 'table_charset':
        return [which, table]
    if which == 'strip_col':
        return [which, table, column, _value(rng)]
    return [which, table, column]


def program(rng):
    steps = [['query', f'TRUNCATE TABLE {t}'] for t in TABLES]
    steps += [_step(rng) for _ in range(rng.randrange(3, 12))]
    steps.append(['get_results', f'SELECT * FROM {MAIN} ORDER BY id', 'ARRAY_A'])
    steps.append(['get_results', f'SELECT id, HEX(data), HEX(blob_col) FROM {BIN} ORDER BY id', 'ARRAY_N'])
    return {'op': 'wpdb', 'steps': steps}


def programs(count=600, seed=4242):
    rng = random.Random(seed)
    return [program(rng) for _ in range(count)]


def setup(native, create):
    import instance
    for database in (instance.REFERENCE_DB, instance.TARGET_DB):
        for table, columns in TABLES.items():
            native.sql(f'DROP TABLE IF EXISTS `{database}`.`{table}`')
            if create:
                native.sql(f'CREATE TABLE `{database}`.`{table}` ({columns}) DEFAULT CHARSET=utf8mb4')
