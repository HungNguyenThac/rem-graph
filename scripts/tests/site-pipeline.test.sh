#!/usr/bin/env bash
set -euo pipefail
root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd -P)"
python3 -m unittest discover -s "$root/scripts/tests" -p 'test_site_pipeline.py' -v
node --test "$root/scripts/tests/blueprint-world.test.mjs" "$root/scripts/tests/layer-lens-compare.test.mjs" "$root/scripts/tests/hero-demo.test.mjs"
