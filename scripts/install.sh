#!/bin/sh
# Install rem-graph from a GitHub Release after mandatory SHA-256 verification.
#
# Then fetch the potion-code-16M-v2 model for semantic search, pinned by
# revision and SHA-256. A failed model fetch only warns: rem-graph runs
# without it, with semantic search on BM25 alone.
#
# Environment:
#   REM_GRAPH_VERSION      release version, with or without v (default: latest)
#   REM_GRAPH_INSTALL_DIR  destination (default: $HOME/.local/bin)
#   REM_GRAPH_MODEL_PATH   model directory
#                         (default: ${XDG_DATA_HOME:-$HOME/.local/share}/rem-graph/models/potion-code-16M-v2)
#   REM_GRAPH_NO_MODEL=1   skip the model
set -eu

REPO="HungNguyenThac/rem-graph"
BIN="rem-graph"
SUMS="SHA256SUMS"

err() { printf 'error: %s\n' "$1" >&2; exit 1; }
info() { printf '%s\n' "$1" >&2; }
warn() { printf 'warning: %s\n' "$1" >&2; }

if command -v curl >/dev/null 2>&1; then
	download() { curl -fsSL "$1" -o "$2"; }
	fetch() { curl -fsSL "$1"; }
elif command -v wget >/dev/null 2>&1; then
	download() { wget -qO "$2" "$1"; }
	fetch() { wget -qO - "$1"; }
else
	err "curl or wget is required"
fi
command -v tar >/dev/null 2>&1 || err "tar is required"

if command -v sha256sum >/dev/null 2>&1; then
	sha256_of() { sha256sum "$1" | cut -d' ' -f1; }
elif command -v shasum >/dev/null 2>&1; then
	sha256_of() { shasum -a 256 "$1" | cut -d' ' -f1; }
else
	err "sha256sum or shasum is required; refusing an unverified install"
fi

case "$(uname -s)" in
Linux) os_part="unknown-linux-musl" ;;
Darwin) os_part="apple-darwin" ;;
MINGW* | MSYS* | CYGWIN*)
	# A Windows POSIX shell (Git Bash, MSYS2, Cygwin): the Windows build is
	# installed by the PowerShell installer.
	info "rem-graph: on Windows, open PowerShell and run:"
	info "  irm https://raw.githubusercontent.com/${REPO}/main/scripts/install.ps1 | iex"
	exit 1
	;;
*) err "unsupported OS: $(uname -s) (supported: Linux, Darwin)" ;;
esac
case "$(uname -m)" in
x86_64 | amd64) arch_part="x86_64" ;;
arm64 | aarch64) arch_part="aarch64" ;;
*) err "unsupported architecture: $(uname -m)" ;;
esac

target="${arch_part}-${os_part}"
ext="tar.gz"
if [ -n "${REM_GRAPH_VERSION:-}" ]; then
	version=$(printf '%s' "$REM_GRAPH_VERSION" | sed 's/^v//')
else
	info "Resolving latest release..."
	api="https://api.github.com/repos/${REPO}/releases/latest"
	tag=$(fetch "$api" | sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' | head -1)
	[ -n "$tag" ] || err "could not resolve latest release"
	version=$(printf '%s' "$tag" | sed 's/^v//')
fi

asset="${BIN}-${version}-${target}.${ext}"
base_url="https://github.com/${REPO}/releases/download/v${version}"
install_dir="${REM_GRAPH_INSTALL_DIR:-$HOME/.local/bin}"
tmp=$(mktemp -d 2>/dev/null || mktemp -d -t rem-graph)
trap 'rm -rf "$tmp"' EXIT INT TERM

info "Downloading ${asset}"
download "${base_url}/${asset}" "$tmp/$asset" || err "download failed: ${asset}"
download "${base_url}/${SUMS}" "$tmp/$SUMS" || err "could not download ${SUMS}; refusing an unverified install"

expected=$(tr -d '\r' <"$tmp/$SUMS" | awk -v want="$asset" '
	{ name=$2; sub(/^\*/, "", name); if (name == want) { print $1; exit } }')
[ -n "$expected" ] || err "${SUMS} has no entry for ${asset}; refusing an unverified install"
actual=$(sha256_of "$tmp/$asset")
[ "$actual" = "$expected" ] || err "checksum mismatch for ${asset}; refusing a corrupted or tampered archive"
info "sha256: OK (${actual})"

tar -xzf "$tmp/$asset" -C "$tmp" || err "failed to extract ${asset}"
[ -f "$tmp/$BIN" ] || err "archive did not contain ${BIN}"
mkdir -p "$install_dir"
mv "$tmp/$BIN" "$install_dir/$BIN"
chmod +x "$install_dir/$BIN"
info "Installed ${BIN} to ${install_dir}/${BIN}"
"$install_dir/$BIN" --version

MODEL_REPO="minishlab/potion-code-16M-v2"
MODEL_REV="e9d2a44ca6a05ac6685f3b23709ea57eb7352d5b"
MODEL_FILES="config.json:148e5691a6fcc553437156859701fba017a1ba5d340b170f17e0f3668fb861a7
tokenizer.json:107bbdcbad4bff1d299b7a4c3a2fb17c52890688b7dd0e4c9deab79d3c4f3d45
model.safetensors:75cf7a6c2171b230ad19b1e7d8e0b1aee86da5a02af8e7cacedd9921d227623c"

# Every pinned file is present in $1 with its pinned SHA-256.
model_ok() {
	for entry in $MODEL_FILES; do
		f=${entry%%:*}
		[ -f "$1/$f" ] && [ "$(sha256_of "$1/$f")" = "${entry#*:}" ] || return 1
	done
}

# Download and verify every file before placing any, so a failed or tampered
# download never reaches the directory rem-graph loads from.
install_model() {
	model_dir="${REM_GRAPH_MODEL_PATH:-${XDG_DATA_HOME:-$HOME/.local/share}/rem-graph/models/potion-code-16M-v2}"
	hf_snapshot="${HF_HUB_CACHE:-${HF_HOME:-$HOME/.cache/huggingface}/hub}/models--minishlab--potion-code-16M-v2/snapshots/${MODEL_REV}"
	if model_ok "$model_dir"; then
		info "Model: already installed in ${model_dir}"
		return 0
	fi
	if model_ok "$hf_snapshot"; then
		info "Model: using the Hugging Face cache copy in ${hf_snapshot}"
		return 0
	fi
	info "Downloading model ${MODEL_REPO} (~32 MB) to ${model_dir}"
	mkdir -p "$tmp/model" || return 1
	for entry in $MODEL_FILES; do
		f=${entry%%:*}
		download "https://huggingface.co/${MODEL_REPO}/resolve/${MODEL_REV}/${f}" "$tmp/model/$f" \
			|| { warn "model download failed: ${f}"; return 1; }
		[ "$(sha256_of "$tmp/model/$f")" = "${entry#*:}" ] \
			|| { warn "checksum mismatch for model file ${f}"; return 1; }
	done
	mkdir -p "$model_dir" || { warn "cannot create ${model_dir}"; return 1; }
	for entry in $MODEL_FILES; do
		f=${entry%%:*}
		mv "$tmp/model/$f" "$model_dir/$f" || { warn "cannot write ${model_dir}/${f}"; return 1; }
	done
	info "Model: sha256 OK, installed in ${model_dir}"
}

if [ "${REM_GRAPH_NO_MODEL:-}" = 1 ]; then
	info "Model: skipped (REM_GRAPH_NO_MODEL=1)"
elif ! install_model; then
	warn "rem-graph is installed without its model; semantic search runs on BM25 alone. Re-run the installer to retry."
fi

case ":$PATH:" in
*":$install_dir:"*) ;;
*) info "Add ${install_dir} to PATH" ;;
esac
