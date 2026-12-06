#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
DXF="$SCRIPT_DIR/PID_FPSO_Topsides.dxf"
OUT="$SCRIPT_DIR/saida"

mkdir -p "$OUT"

echo "[1/3] Parse DXF (modelo intermediario)..."
cargo run --manifest-path "$REPO_ROOT/pid2hmi/Cargo.toml" -p pid-cli -- \
  parse --input "$DXF" --output "$OUT/model.json"

echo "[2/3] Gerar background Honeywell Experion PKS 4K / AVEVA PI Vision (SVG + PNG + JPG + ZIP)..."
cargo run --manifest-path "$REPO_ROOT/pid2hmi/Cargo.toml" -p pid-cli -- \
  experion --input "$DXF" --output "$OUT/FPSO_Topsides_Experion_PIVision.zip" --export-svg "$OUT/background_pivision.svg"

echo "[3/3] Relatorio de conferencia (CSV)..."
cargo run --manifest-path "$REPO_ROOT/pid2hmi/Cargo.toml" -p pid-cli -- \
  report --model "$OUT/model.json" --output "$OUT/relatorio.csv"

echo "Concluido: $OUT/"
