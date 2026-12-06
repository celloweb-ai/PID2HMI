#!/usr/bin/env bash
set -euo pipefail

# Gera a planilha Excel modelo oficial (.xlsx) diretamente pelo motor Rust `pid-cli` (`pid-tags`).
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
OUT_PATH="${1:-${SCRIPT_DIR}/base_tags_modelo.xlsx}"

cargo run --manifest-path "${SCRIPT_DIR}/../pid2hmi/Cargo.toml" \
  -p pid-cli -- template-xlsx -o "${OUT_PATH}"

echo "Template Excel gerado com sucesso em: ${OUT_PATH}"
