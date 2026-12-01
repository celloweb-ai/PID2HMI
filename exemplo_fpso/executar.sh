#!/usr/bin/env bash
set -euo pipefail

DXF="../PID_FPSO_Topsides.dxf"
OUT="saida"

mkdir -p "$OUT"

echo "[1/3] Parse DXF..."
cargo run --bin pid-cli -- parse --input "$DXF" --output "$OUT/model.json"

echo "[2/3] Exportar para plataformas..."
cargo run --bin pid-cli -- convert --input "$OUT/model.json" --output "$OUT/background.svg" --target pivision
cargo run --bin pid-cli -- convert --input "$OUT/model.json" --output "$OUT/tela.mim" --target rapidscada
cargo run --bin pid-cli -- convert --input "$OUT/model.json" --output "$OUT/tela_jointjs.json" --target jointjs

echo "[3/3] Relatorio de conferencia..."
cargo run --bin pid-cli -- report --model "$OUT/model.json" --output "$OUT/relatorio.csv"

echo "Concluido: $OUT/"
