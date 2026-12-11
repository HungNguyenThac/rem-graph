#!/usr/bin/env bash
set -euo pipefail
root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd -P)"
python3 -m unittest discover -s "$root/scripts/tests" -p 'test_site_*.py' -v
node --test "$root/scripts/tests/site-seo.test.mjs" "$root/scripts/tests/qa-site-browser.test.mjs" "$root/scripts/tests/cloudflare-worker.test.mjs" "$root/scripts/tests/home-i18n.test.mjs"
