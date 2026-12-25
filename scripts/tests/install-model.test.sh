#!/usr/bin/env bash
# install.sh fetches potion-code-16M-v2 after the binary: verified against the
# pinned SHA-256, placed only when every file matches, skipped when a verified
# copy exists, and never fatal to the binary install.
# check runs its condition with eval after the install, so the single-quoted
# conditions are deliberate.
# shellcheck disable=SC2016
set -euo pipefail
root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd -P)"
installer="$root/scripts/install.sh"; version=9.9.9
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
case "$(uname -s)" in Linux) os=unknown-linux-musl;; Darwin) os=apple-darwin;; *) exit 2;; esac
case "$(uname -m)" in x86_64|amd64) arch=x86_64;; arm64|aarch64) arch=aarch64;; *) exit 2;; esac
asset="rem-graph-${version}-${arch}-${os}.tar.gz"
model_files="config.json tokenizer.json model.safetensors"
pass=0; fail=0

# The real model, for the cases that need files matching the pinned hashes.
real_model="${REM_GRAPH_TEST_MODEL_DIR:-$HOME/.cache/huggingface/hub/models--minishlab--potion-code-16M-v2/snapshots/e9d2a44ca6a05ac6685f3b23709ea57eb7352d5b}"
have_real=yes
for f in $model_files; do [ -f "$real_model/$f" ] || have_real=no; done

# A release that serves the binary, and the model files from $2 (none if empty).
make_release() {
  local dir=$1 model=${2:-} f; mkdir -p "$dir/stage"
  printf '#!/bin/sh\necho "rem-graph 9.9.9"\n' >"$dir/stage/rem-graph"; chmod +x "$dir/stage/rem-graph"
  tar -czf "$dir/$asset" -C "$dir/stage" rem-graph
  (cd "$dir" && sha256sum "$asset") >"$dir/SHA256SUMS"
  if [ -n "$model" ]; then for f in $model_files; do cat "$model/$f" >"$dir/$f"; done; fi
}

bin="$work/bin"; mkdir -p "$bin"
for tool in sh tar gzip uname sed head mktemp cut awk tr rm mkdir mv chmod cat sha256sum; do
  ln -s "$(command -v "$tool")" "$bin/$tool"
done
cat >"$bin/curl" <<'SH'
#!/bin/sh
url= out=
while [ "$#" -gt 0 ]; do case "$1" in -o) out=$2; shift 2;; http*) url=$1; shift;; *) shift;; esac; done
echo "$url" >>"$CG_DOWNLOADS"
src="$CG_RELEASE/${url##*/}"; [ -f "$src" ] || exit 22
[ -n "$out" ] && cat "$src" >"$out" || cat "$src"
SH
chmod +x "$bin/curl"

# run NAME RELEASE [VAR=VALUE...]: install into a fresh HOME.
run() {
  local name=$1 rel=$2; shift 2
  home="$work/$name.home"; dest="$work/$name.dest"; mkdir -p "$home" "$dest"
  model_dir="$home/.local/share/rem-graph/models/potion-code-16M-v2"
  downloads="$work/$name.downloads"; : >"$downloads"
  set +e
  env -i PATH="$bin" HOME="$home" CG_RELEASE="$rel" CG_DOWNLOADS="$downloads" \
    REM_GRAPH_VERSION="$version" REM_GRAPH_INSTALL_DIR="$dest" "$@" \
    /bin/sh "$installer" >"$work/$name.out" 2>"$work/$name.err"
  rc=$?; set -e
}
check() {
  local name=$1; shift
  if "$@"; then echo "PASS: $name"; pass=$((pass+1));
  else echo "FAIL: $name (exit $rc)" >&2; cat "$work/$name.err" >&2; fail=$((fail+1)); fi
}
installed_ok() { [ "$rc" -eq 0 ] && [ -x "$dest/rem-graph" ]; }
no_model() { [ ! -e "$model_dir" ] || [ -z "$(ls -A "$model_dir")" ]; }
err_has() { grep -Eq -- "$1" "$work/$name.err"; }
model_fetches() { grep -c 'huggingface.co/.*/resolve/' "$downloads" || true; }

# The model is unreachable: the binary still installs, with a warning.
name=A_unreachable; R=$work/A; make_release "$R"; run $name "$R"
check $name eval 'installed_ok && no_model && err_has "model download failed: config.json" && err_has "runs on BM25 alone"'

# A model file that does not match its pinned hash is never placed.
name=B_tampered; R=$work/B; make_release "$R"
for f in $model_files; do printf 'tampered' >"$R/$f"; done
run $name "$R"
check $name eval 'installed_ok && no_model && err_has "checksum mismatch for model file config.json"'

# REM_GRAPH_NO_MODEL=1 makes no model request at all.
name=C_opt_out; run $name "$work/A" REM_GRAPH_NO_MODEL=1
check $name eval 'installed_ok && no_model && [ "$(model_fetches)" -eq 0 ] && err_has "skipped \(REM_GRAPH_NO_MODEL=1\)"'

# The default install names the add-on and fetches nothing of it.
name=I_blink_hint; run $name "$work/A"
check $name eval 'installed_ok && err_has "Optional add-on" && ! grep -q blink-code-16M "$downloads"'

# REM_GRAPH_BLINK=1 asks for it; a failed fetch keeps the install.
name=J_blink_requested; run $name "$work/B" REM_GRAPH_BLINK=1
check $name eval 'installed_ok && grep -q "minishlab/blink-code-16M/resolve/7cdb353564dc53be1fb7e039f4bb9ad793cec015/config.json" "$downloads" && err_has "keeps using potion" && [ ! -e "$home/.local/share/rem-graph/models/blink-code-16M/model.safetensors" ]'

if [ "$have_real" = yes ]; then
  # Fetch from the pinned revision, verify and place every file.
  name=D_fetch; R=$work/D; make_release "$R" "$real_model"; run $name "$R"
  check $name eval 'installed_ok && [ "$(model_fetches)" -eq 3 ] && grep -q "/resolve/e9d2a44ca6a05ac6685f3b23709ea57eb7352d5b/model.safetensors" "$downloads" && cmp -s "$real_model/model.safetensors" "$model_dir/model.safetensors" && err_has "Model: sha256 OK"'

  # A verified copy already in place: no download.
  name=E_reinstall; home_keep="$work/D_fetch.home"
  set +e
  env -i PATH="$bin" HOME="$home_keep" CG_RELEASE="$R" CG_DOWNLOADS="$work/$name.downloads" \
    REM_GRAPH_VERSION="$version" REM_GRAPH_INSTALL_DIR="$work/$name.dest" \
    /bin/sh "$installer" >"$work/$name.out" 2>"$work/$name.err"
  rc=$?; set -e; downloads="$work/$name.downloads"; dest="$work/$name.dest"
  check $name eval 'installed_ok && [ "$(model_fetches)" -eq 0 ] && err_has "already installed"'

  # A verified Hugging Face cache copy (e.g. from Semble) is used as is.
  name=F_hf_cache; R=$work/F; make_release "$R" "$real_model"
  hf="$work/hf"; snap="$hf/hub/models--minishlab--potion-code-16M-v2/snapshots/e9d2a44ca6a05ac6685f3b23709ea57eb7352d5b"
  mkdir -p "$snap"; for f in $model_files; do cat "$real_model/$f" >"$snap/$f"; done
  run $name "$R" HF_HOME="$hf"
  check $name eval 'installed_ok && no_model && [ "$(model_fetches)" -eq 0 ] && err_has "Hugging Face cache"'

  # REM_GRAPH_MODEL_PATH picks the destination.
  name=G_model_path; R=$work/D; custom="$work/custom-model"; run $name "$R" REM_GRAPH_MODEL_PATH="$custom"
  check $name eval 'installed_ok && no_model && cmp -s "$real_model/tokenizer.json" "$custom/tokenizer.json"'

  # A corrupted copy in place is replaced, not trusted because it exists.
  name=H_corrupt_copy; R=$work/D; stale="$work/stale-model"; mkdir -p "$stale"
  for f in $model_files; do printf 'corrupt' >"$stale/$f"; done
  run $name "$R" REM_GRAPH_MODEL_PATH="$stale"
  check $name eval 'installed_ok && [ "$(model_fetches)" -eq 3 ] && cmp -s "$real_model/model.safetensors" "$stale/model.safetensors"'
else
  echo "SKIP: D-G need potion-code-16M-v2 (set REM_GRAPH_TEST_MODEL_DIR)"
fi

echo "model installer harness: $pass passed, $fail failed"
[ "$fail" -eq 0 ]
