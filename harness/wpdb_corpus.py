"""The pure methods of wp-includes/class-wpdb.php; results always come from the pinned PHP."""
import random

SOURCE = 'wp-includes/class-wpdb.php'
SCRIPT = 'harness/php/wpdb-golden.php'
COUNTS = {
    'wpdb::prepare': 2048,
    'wpdb::esc_like': 128,
    'wpdb::_real_escape': 128,
    'wpdb::_escape': 64,
    'wpdb::escape': 64,
    'wpdb::_weak_escape': 64,
    'wpdb::escape_by_ref': 64,
    'wpdb::quote_identifier': 64,
    'wpdb::get_table_from_query': 512,
    'wpdb::check_ascii': 64,
}
GOLDENS = {name: (SOURCE, count) for name, count in COUNTS.items()}

PIECES = ['SELECT * FROM t WHERE a = ', '%s', '%d', '%f', '%F', '%i', '%1$s', '%2$d', '%1$i', '%3$s', "'%s'", '"%s"', '%%',
          '%', ' LIKE ', "'%%s'", '%05d', '%-5s', "%'#8s", '%.2f', '%+d', '%x', '%5.1F', '%10.3f', '%%%f', '%%%%f', '%%%s',
          ' AND b IN (%s, %s)', ' %', '%_', '%1$d', '%2$s', '%%f', '%.f', '%u', ' OR c = %s', '\n', '%3$i', '%-08.2f']
ARGS = ['abc', "O'Brien", 'a"b', 'back\\slash', 'nul\x00', 'nl\nr\r', 'ctrl\x1a', '%x%', '`tick`', '', 'é', 5, -3, 0, 1.5, -0.25,
        1e20, 2.5e-7, True, False, None, [1, 2], {'k': 'v'}, '12abc', '3.9', 'tab\t']
STRINGS = ['plain', "O'Reilly", 'a_b%c\\d', '`x`', 'x"y', '\x00\n\r\x1a', 'é_ü%', '', '100%', '__init__', 'C:\\dir\\_x']
QUERIES = [
    'SELECT * FROM wp_posts', 'SELECT a FROM `wp_posts` WHERE x', 'select count(*) from wp_options', 'INSERT INTO wp_users VALUES (1)',
    'INSERT LOW_PRIORITY IGNORE INTO `wp_x` (a) VALUES (b)', 'REPLACE DELAYED wp_meta SET a=1', 'UPDATE wp_posts SET a=1',
    'UPDATE LOW_PRIORITY IGNORE wp_p SET x', 'DELETE FROM wp_comments WHERE 1', 'DELETE QUICK IGNORE wp_a FROM wp_b WHERE',
    "SHOW TABLE STATUS WHERE Name = 'wp_posts'", 'SHOW FULL TABLES WHERE Name = "wp_x"', "SHOW TABLES LIKE 'wp\\_123\\_%'",
    "SHOW TABLE STATUS LIKE 'wp_users'", 'DESCRIBE wp_posts', 'DESC `wp_terms`', 'EXPLAIN SELECT * FROM wp_posts',
    'EXPLAIN EXTENDED SELECT x FROM wp_y', 'HANDLER wp_h OPEN', 'LOCK TABLES wp_posts WRITE', 'UNLOCK TABLE wp_x',
    'OPTIMIZE TABLE wp_options', 'CHECKSUM TABLE wp_z', 'TRUNCATE wp_t', 'TRUNCATE TABLE wp_t2', 'CREATE TEMPORARY TABLE IF NOT EXISTS wp_tmp (a int)',
    'ALTER IGNORE TABLE wp_alt ADD x', 'DROP TABLE IF EXISTS wp_drop', 'CREATE UNIQUE INDEX idx ON wp_idx (a)', 'DROP INDEX i ON wp_i',
    "LOAD DATA LOCAL INFILE 'f' INTO TABLE wp_load", 'GRANT ALL ON TABLE wp_g TO u', 'SHOW COLUMNS FROM wp_cols', 'SHOW CREATE TABLE wp_ct',
    'SET STATEMENT max_statement_time=1 FOR SELECT * FROM wp_set', '  (SELECT a FROM wp_paren)', 'SELECT (SELECT 1) FROM wp_sub',
    'SELECT a FROM wp_x;', 'SELECT * FROM wp_é_tbl', 'SELECT * FROM wp_\xe9', 'SELECT 1', 'DO SOMETHING', '', ';;--#', '\t\n(SELECT * FROM wp_q',
    'SELECT * FROM (wp_a, wp_b)', 'select * from wp_posts where id in (select id from wp_x)', 'INSERT INTO wp_t(a,b) VALUES(1,2)',
]


def _jsonable(value):
    return value


def programs_for(function):
    rng = random.Random(f'wpdb-{function}')
    count = COUNTS[function]
    out = []
    if function == 'wpdb::prepare':
        while len(out) < count:
            query = ''.join(rng.choice(PIECES) for _ in range(rng.randrange(0, 7)))
            n = query.count('%')
            nargs = rng.choice([max(0, n // 2), n, rng.randrange(0, 5), 1])
            args = [rng.choice(ARGS) for _ in range(nargs)]
            mode = rng.choice(['spread', 'spread', 'array'])
            out.append({'query': query.encode('latin-1', 'replace').hex() if rng.random() < 0.02 else query.encode().hex(),
                        'args': args, 'mode': mode, 'unsafe': rng.random() < 0.8})
        out[0] = {'query': None, 'args': [], 'mode': 'spread', 'unsafe': True}
    elif function in ('wpdb::esc_like', 'wpdb::quote_identifier', 'wpdb::check_ascii'):
        while len(out) < count:
            out.append({'text': ''.join(rng.choice(STRINGS) for _ in range(rng.randrange(0, 3))).encode().hex()})
    elif function == 'wpdb::get_table_from_query':
        while len(out) < count:
            q = rng.choice(QUERIES)
            if rng.random() < 0.3:
                q = q.lower() if rng.random() < 0.5 else '  \n' + q + rng.choice([';', ' -- x', '#', '/'])
            out.append({'query': q.encode('latin-1') .hex() if all(ord(c) < 256 for c in q) else q.encode().hex()})
    else:
        values = ARGS + [[1, 'a\'b', [2, 'c"']], {'x': "y'z"}, [None, True]]
        while len(out) < count:
            out.append({'value': rng.choice(values)})
    return out[:count]
