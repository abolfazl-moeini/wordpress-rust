"""Helpers for suites that seed rows into both databases: the AUTO_INCREMENT
counters are restored afterwards, so later suites see the ids a fresh fixture
would give them."""


def auto_increment(native, database, table):
    out = native.sql(
        "SET SESSION information_schema_stats_expiry = 0;"
        f" SELECT AUTO_INCREMENT FROM information_schema.TABLES WHERE TABLE_SCHEMA = '{database}' AND TABLE_NAME = '{table}';")
    return int(out.strip().splitlines()[-1])


def restore_auto_increment(native, database, table, value):
    # ALTER TABLE re-validates the zero-date column defaults: relax the SQL mode for it.
    native.sql(f"SET SESSION sql_mode = ''; ALTER TABLE `{database}`.{table} AUTO_INCREMENT = {value}")
