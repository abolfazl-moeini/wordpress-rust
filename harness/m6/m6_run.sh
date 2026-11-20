#!/bin/sh
# Run the Gutenberg e2e suite against one M6 site: m6_run.sh php|wprs [playwright args...]
# Results: <instance>/m6/results-<target>/results.json and setup-report.json.
set -eu
target=$1; shift
here=$(cd "$(dirname "$0")" && pwd)
m6=$(cd "$here/../.." && WPRS_HARNESS_SHARED=${WPRS_HARNESS_SHARED:-} python3 -c 'import sys; sys.path.insert(0,"harness"); import instance; print(instance.DIR / "m6")')
e2e="$m6/src/gutenberg-8daba429215ef3dce75da4360156b1a2f39897c6/test/e2e"
[ -e "$m6/src/gutenberg-8daba429215ef3dce75da4360156b1a2f39897c6/node_modules" ] || ln -s "$m6/runner/node_modules" "$m6/src/gutenberg-8daba429215ef3dce75da4360156b1a2f39897c6/node_modules"
cp "$here/wprs-m6.config.js" "$here/wprs-m6-global-setup.js" "$e2e/"
# M6_THEME_ALIAS="from=to,...": activateTheme( from ) activates `to` instead
# (a measurement aid, off by default: e.g. the suite's reset theme
# Twenty Twenty-One, which wprs does not ship, as Twenty Twenty-Five).
themes="$m6/runner/node_modules/@wordpress/e2e-test-utils-playwright/build/request-utils/themes.js"
if ! grep -q M6_THEME_ALIAS "$themes"; then
    python3 - "$themes" <<'PY'
import sys
path = sys.argv[1]
text = open(path).read()
old = "async function activateTheme(themeSlug) {\n"
new = old + ("    for (const pair of (process.env.M6_THEME_ALIAS || '').split(',')) {\n"
             "        const [from, to] = pair.split('=');\n"
             "        if (from && to && themeSlug === from) { themeSlug = to; }\n"
             "    }\n")
assert old in text
open(path, 'w').write(text.replace(old, new, 1))
PY
fi
port=$(python3 -c "import json; print(json.load(open('$m6/env.json'))['${target}_port'])")
export M6_TARGET=$target WP_BASE_URL="http://127.0.0.1:$port" WP_ARTIFACTS_PATH="$m6/results-$target"
rm -rf "$WP_ARTIFACTS_PATH"; mkdir -p "$WP_ARTIFACTS_PATH"
cd "$e2e"
exec "$m6/runner/node_modules/.bin/playwright" test --config wprs-m6.config.js "$@"
