#!/usr/bin/env bash
# guardrail.sh rejects AI/inference/tokenizer/vector crates in every Cargo.toml
# form (AGENTS.md invariant 4) and accepts the workspace's own dependencies.
set -euo pipefail
root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd -P)"
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
pass=0; fail=0

# A throwaway repo holding the real guardrail.sh, with the other gates stubbed.
repo="$work/repo"; mkdir -p "$repo/scripts" "$repo/crates/x"
cp "$root/scripts/guardrail.sh" "$repo/scripts/"
for gate in check-action-pins.sh check-asset-names.sh check-ci-gate.sh; do
  printf 'exit 0\n' >"$repo/scripts/$gate"
done

# expect NAME blocked|allowed DEPENDENCY-LINES
expect() {
  local name=$1 want=$2 deps=$3 rc
  printf '[package]\nname = "x"\nversion = "0.1.0"\n\n%s\n' "$deps" >"$repo/crates/x/Cargo.toml"
  set +e; sh "$repo/scripts/guardrail.sh" >/dev/null 2>"$work/err"; rc=$?; set -e
  if { [ "$want" = blocked ] && [ "$rc" -ne 0 ] && grep -q 'FORBIDDEN CRATE' "$work/err"; } \
    || { [ "$want" = allowed ] && [ "$rc" -eq 0 ]; }; then
    echo "PASS: $name"; pass=$((pass+1))
  else
    echo "FAIL: $name (want $want, exit $rc)" >&2; cat "$work/err" >&2; fail=$((fail+1))
  fi
}

expect plain_name        blocked $'[dependencies]\ncandle = "0.8"'
expect prefix_family     blocked $'[dependencies]\ncandle-core = "0.8"'
expect rig_family        blocked $'[dependencies]\nrig-core = "0.5"'
expect workspace_key     blocked $'[dependencies]\ncandle-nn.workspace = true'
expect no_space_equals   blocked $'[dependencies]\nort="2"'
expect dev_dependency    blocked $'[dev-dependencies]\ntokenizers = "0.20"'
expect table_header      blocked $'[dependencies.fastembed]\nversion = "4"'
expect renamed_package   blocked $'[dependencies]\nemb = { package = "model2vec-rs", version = "0.1" }'
expect llm_client        blocked $'[dependencies]\nasync-openai = "0.28"'
expect hf_hub            blocked $'[dependencies]\nhf-hub = "0.4"'
expect workspace_deps    allowed $'[dependencies]\nserde_json = { workspace = true }\nthiserror.workspace = true\ntree-sitter = "0.27"\nunicode-normalization = "0.1"'
expect similar_names     allowed $'[dependencies]\northo = "1"\nportable-atomic = "1"\nsupport = "1"\nburntsushi-regex = "1"'

echo "guardrail-forbidden harness: $pass passed, $fail failed"
[ "$fail" -eq 0 ]
