# PID2HMI — Workspace Rust

Conversor de P&IDs (DXF, DWG, PDF vetorial/escaneado, imagens e planilhas Excel de tags) em padrão ISA-5.1 / ISA-101 para fundos de tela estáticos **Honeywell Experion PKS 4K** compatíveis com **AVEVA PI Vision** (SVG, PNG e JPG), em Rust.

## Visão Geral

O PID2HMI extrai tags e elementos de P&IDs em **DXF/DWG**, **PDF** (vetorial, anotações SHX ou OCR offline) e **imagens**, cruza com bases de tags Excel (`.xlsx`), registro HMI (`.csv`), catálogo de unidades (`.json`) e regras **Experion PKS / ASM Silver / ISA-101**, e gera saídas exclusivas compatíveis com **AVEVA PI Vision**:

- **Honeywell Experion PKS 4K + AVEVA PI Vision Bundle (`.zip`)** via `pid_pipeline` (SVG 4K ≤ 2 MB 9 camadas, PNG lossless e JPG RGB8 em `3840×2160` e `3072×1806` via `resvg`/`tiny-skia`, + `*_overlay_map.json` com coordenadas exatas das caixas vazias `#F2F4F6` para inserção manual dos valores no PI Vision)
- **Telas HMI Normalizadas (ASM Silver `#C0C0C0` / ISA-101)** via `pid-tags` com slots PV vazios para overlay no PI Vision
- **Relatório de Conferência e Rastreabilidade** (CSV + resumo TXT via `pid-report` / `pid-cli`)

## Workspace Cargo (13 crates + app desktop Tauri v2)

### Crates do workspace principal (`pid2hmi/Cargo.toml`)

| Crate | Responsabilidade |
|---|---|
| `pid-dxf` | Leitura de DXF ASCII/binário e DWG (`acadrust`), resolução de `BLOCKS`/`INSERT`/`ATTRIB` |
| `pid-pdf` | Entrada PDF vetorial e raster (backend opcional `pdfium`) |
| `pid-ocr` | OCR de P&IDs escaneados e tags rotacionadas 90°/270° (feature opcional `oar-ocr`) |
| `pid-geom` | Geometria 2D e índice espacial R\*-tree (`rstar`) |
| `pid-isa` | Parser, scanner, normalização e registro HMI de tags ISA-5.1 |
| `pid-symbols` | Dicionário ISA-5.1 YAML, catálogo de shapes HMI e legendas de projeto |
| `pid-assoc` | Associação tag ↔ símbolo com pontuação de confiança |
| `pid-graph` | Grafo de conectividade de linhas e nós (`petgraph`, `geo`) |
| `pid-model` | Modelo intermediário de engenharia plataforma-agnóstico (`PidModel`) |
| `pid-tags` | Base de tags Excel (`.xlsx`), regras Experion PKS / ASM Silver (`experion_asm_rules.json`) e gerador de telas normalizadas |
| `pid_pipeline` | Pipeline 6 estágios P&ID → Experion PKS 4K SVG (≤ 2 MB) + PNG/JPG RGB8 (`3840×2160` & `3072×1806`) + ZIP PI Vision |
| `pid-report` | Relatório de conferência e matriz de rastreabilidade |
| `pid-cli` | CLI principal (`parse`, `experion`, `report`) |

### Aplicação Desktop (`pid2hmi/apps/pid-desktop`)

| App | Stack | Versão |
|---|---|---|
| `apps/pid-desktop` | Tauri v2 + React 19 + TypeScript + Tailwind + `pdfjs-dist` + `Windows.Media.Ocr` / `oar-ocr` / Tesseract | `0.11.0` |

Detalhes de cada módulo em [MODULES.md](MODULES.md). Modelos prontos para importação em [`../templates/`](../templates/README.md).

## Como usar

### Build e testes do workspace principal

```bash
cargo fmt --all -- --check
cargo build --workspace --all-targets
cargo test --workspace --all-targets
cargo clippy --workspace --all-targets -- -D warnings
```

### Linha de comando (`pid-cli`)

```bash
# DXF/DWG -> modelo intermediário JSON
cargo run -p pid-cli -- parse -i ../templates/pid_processo_modelo.dxf -o ../out/model.json

# Pacote Experion PKS 4K + AVEVA PI Vision (.zip + SVG/PNG/JPG) a partir de DXF, PDF, imagem, HmiModel JSON ou demo P-101A
cargo run -p pid-cli -- experion -i ../templates/modelo_sinotico_experion.json -o ../out/P-101A_Experion_PIVision.zip

# Modelo JSON -> relatório de conferência
cargo run -p pid-cli -- report -m ../out/model.json -o ../out/relatorio.txt
```

### App Desktop (`apps/pid-desktop` — Tauri v2)

```bash
cd apps/pid-desktop
npm ci
npm run build
npm run tauri dev
```

## Licença

MIT (ver `LICENSE` na raiz do repositório; `acadrust` em `pid-dxf` é licenciado sob MPL-2.0).
