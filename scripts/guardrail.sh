#!/bin/sh
set -eu
script_dir=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd -P)
repo_root=$(CDPATH='' cd -- "$script_dir/.." && pwd -P)
cd "$repo_root"
# AGENTS.md invariant 4: no AI service, LLM, inference runtime, ML framework,
# tokenizer or vector database. Each family also covers its `-`/`_` sub-crates
# (candle-core, rig-core, ...). A dependency is matched as `name = ...`,
# `name.workspace = ...`, `[dependencies.name]` or `package = "name"`.
forbidden='(surrealdb|rig|qdrant|lancedb|candle|onnx|onnxruntime|ort|tokenizers|fastembed|model2vec|hf-hub|tract|burn|llama|llama_cpp|openai|async-openai)([-_][a-z0-9_-]+)?'
exit_code=0
if ! find . -name Cargo.toml -not -path '*/reference/*' -not -path '*/.cargo/*' \
    -exec sh -c '
        pattern=$1
        shift
        status=0
        for toml do
            match="^($pattern)[[:space:]]*[=.]|dependencies\.($pattern)[[:space:]]*\]|package[[:space:]]*=[[:space:]]*\"($pattern)\""
            if grep -E "$match" "$toml" >/dev/null 2>&1; then
                echo "FORBIDDEN CRATE: $(grep -E "$match" "$toml" | head -1) at $toml" >&2
                status=1
            fi
        done
        exit "$status"
    ' sh "$forbidden" {} +; then
    exit_code=1
fi
for gate in check-action-pins.sh check-asset-names.sh check-ci-gate.sh; do
    if ! bash "$script_dir/$gate" "$repo_root"; then
        echo "guardrail: $gate failed" >&2
        exit_code=1
    fi
done
exit "$exit_code"
