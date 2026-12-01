#!/usr/bin/env bash
set -euo pipefail

DXF_INPUT="${1:?Informe o arquivo DXF de entrada}"
OUTPUT_DIR="${2:?Informe o diretorio de saida}"

mkdir -p "$OUTPUT_DIR"

echo "[1/3] Parse DXF..."
cargo run --bin pid-cli -- parse --input "$DXF_INPUT" --output "$OUTPUT_DIR/model.json"

echo "[2/3] Converter para PI Vision SVG..."
cargo run --bin pid-cli -- convert --input "$OUTPUT_DIR/model.json" --output "$OUTPUT_DIR/background.svg" --target pivision

echo "[3/3] Gerar relatorio de conferencia..."
cargo run --bin pid-cli -- report --model "$OUTPUT_DIR/model.json" --output "$OUTPUT_DIR/relatorio.csv"

echo "Concluido: $OUTPUT_DIR"
