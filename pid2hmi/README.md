# PID2HMI — Workspace Rust

Conversor de P&IDs (DXF, DWG, PDF vetorial/escaneado, imagens e planilhas Excel de tags) em padrão ISA-5.1/ISA-101 para telas de SDCD/SCADA, em Rust.

## Visão Geral

O PID2HMI extrai tags e elementos de P&IDs em **DXF/DWG**, **PDF** (vetorial, anotações SHX ou OCR offline) e **imagens**, cruza com bases de tags Excel (`.xlsx`), registro HMI (`.csv`) e regras UARU/ASM Silver (`ISA-101`), e gera artefatos rastreáveis para múltiplos destinos:

- **Honeywell Experion PKS 4K + AVEVA PI Vision Bundle (`.zip`)** via `pid_pipeline` (SVG 4K ≤ 2 MB 9 camadas, PNG lossless e JPG RGB8 em `3840×2160` e `3072×1806` via `resvg`/`tiny-skia`, + `*_overlay_map.json`) — **saídas exclusivas do `apps/pid-desktop`**
- **Tela HMI Normalizada (UARU ASM Silver / ISA-101)** via `pid-tags`
- **AVEVA PI Vision** (fundo estático ≤ 2 MB + tags CSV/JSON e pacote Custom Symbol AngularJS/HTML — `pid-cli`/`pid-iced`)
- **FUXA** (≥ 1.3.6, widgets SVG dinâmicos — `pid-cli`/`pid-iced`)
- **Rapid SCADA** (`fundo.svg` + `esquema.xml` e formato legado `.mim` — `pid-cli`/`pid-iced`)
- **AVEVA InTouch / SVG genérico** (`pid-cli`/`pid-iced`)
- **JointJS** (JSON) e **DEXPI 2.0.1** (XML clean-room via `quick-xml` — `pid-cli`/`pid-iced`)
- **Relatório de Conferência e Rastreabilidade** (CSV + resumo TXT — `pid-cli`/`pid-iced`)

## Workspace Cargo (20 crates + 2 apps desktop)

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
| `pid-tags` | Base de tags Excel (`.xlsx`), regras UARU/ASM Silver (`uaru_rules.json`) e gerador de telas normalizadas |
| `pid_pipeline` | Pipeline 6 estágios P&ID → Experion PKS 4K SVG (≤ 2 MB) + PNG/JPG RGB8 (`3840×2160` & `3072×1806`) + ZIP PI Vision |
| `hmi-core` | Trait `Exporter`, `ExportOptions` e mapeamento de destinos |
| `hmi-export-svg` | Exportação SVG genérico e SVG agrupado para AVEVA InTouch |
| `hmi-export-fuxa` | Widgets SVG dinâmicos para FUXA (≥ 1.3.6) |
| `hmi-export-rapidscada` | Par `fundo.svg` + `esquema.xml` e formato legado `.mim` para Rapid SCADA |
| `hmi-export-jointjs` | Exportação JSON JointJS |
| `hmi-export-pivision` | Fundo estático PI Vision (≤ 2 MB) + lista de tags e pacote Custom Symbol |
| `pid-dexpi` | Serializador clean-room DEXPI 2.0.1 XML (`quick-xml`) |
| `pid-report` | Relatório de conferência e matriz de rastreabilidade |
| `pid-cli` | CLI principal (`parse`, `convert`, `report`, `experion`) |

### Aplicações Desktop (workspaces independentes em `pid2hmi/apps/`)

| App | Stack | Versão |
|---|---|---|
| `apps/pid-desktop` (**principal**) | Tauri v2 + React 19 + TypeScript + Tailwind + `pdfjs-dist` + `Windows.Media.Ocr` / `oar-ocr` / Tesseract | `0.5.0` |
| `apps/pid-iced` (alternativo nativo) | Iced 0.14 + `resvg` + `pdf_oxide` | `0.1.3` |

Detalhes de cada módulo em [MODULES.md](MODULES.md).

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
cargo run -p pid-cli -- parse -i ../exemplo_fpso/PID_FPSO_Topsides.dxf -o ../out/model.json

# DXF/DWG -> destino SCADA/HMI (pivision, fuxa, rapidscada, svg, intouch, jointjs, dexpi)
cargo run -p pid-cli -- convert -i ../exemplo_fpso/PID_FPSO_Topsides.dxf -o ../out/tela.svg -t pivision

# Modelo JSON -> relatório de conferência
cargo run -p pid-cli -- report -m ../out/model.json -o ../out/relatorio.txt

# Pacote Experion PKS 4K + AVEVA PI Vision (.zip) a partir de PDF, HmiModel JSON ou fixture golden PBE-1210B
cargo run -p pid-cli -- experion -o ../out/PBE-1210B_Experion_PIVision_Bundle.zip
```

### App Desktop principal (`apps/pid-desktop` — Tauri v2)

```bash
cd apps/pid-desktop
npm ci
npm run build
npm run tauri dev
```

## Estrutura do repositório

```text
.github/workflows/          CI, builds Tauri v2, release automática por tag e PDFs
pid2hmi/                    Workspace Cargo principal (20 crates)
├── Cargo.toml
├── MODULES.md
├── README.md
├── crates/                 20 crates de engenharia, pipeline e exportação
├── tests/                  Testes de integração
└── apps/
    ├── pid-desktop/        App desktop principal (Tauri v2 + React + Rust)
    └── pid-iced/           App desktop nativo Iced (workspace separado)
docs/                       Símbolos ISA-5.1, tour interativo (ui-tour.html) e exemplos
integracao/                 Integração com pi-vision-display-extractor
exemplo_fpso/               Exemplo com DXF sintético de topsides de FPSO
```

## Notas importantes

- O DXF do exemplo FPSO (`exemplo_fpso/PID_FPSO_Topsides.dxf`) é sintético, não um arquivo operacional real.
- Para DXF/P&IDs reais, ajuste a legenda/dicionário (`exemplo_fpso/config/isa51_symbols.yaml`) e valide o resultado no fluxo de revisão humana antes de importar no supervisório.

## Licença

MIT (ver `LICENSE` na raiz do repositório; `acadrust` em `pid-dxf` é licenciado sob MPL-2.0).
