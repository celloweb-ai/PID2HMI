<div align="center">

<img src="docs/img/fpso-logo.svg" alt="PID2HMI" width="420">

# PID2HMI

**Do P&ID em DXF, DWG, PDF ou imagem às telas estáticas Honeywell Experion PKS / ISA-101 prontas como fundo de tela no AVEVA PI Vision (SVG, PNG e JPG).**

![Rust](https://img.shields.io/badge/Rust-edition%202021-orange?logo=rust&logoColor=white)
![Versão](https://img.shields.io/badge/vers%C3%A3o-v0.7.0-blue)
![Referência](https://img.shields.io/badge/refer%C3%AAncia-ISA--5.1%20%7C%20ISA--101-blue)
![Desktop](https://img.shields.io/badge/desktop-Tauri%20v2%20%2B%20React%2019-blue)
[![Licença: MIT](https://img.shields.io/badge/licen%C3%A7a-MIT-green)](LICENSE)
[![CI](https://github.com/celloweb-ai/pid2hmi/actions/workflows/ci.yml/badge.svg)](https://github.com/celloweb-ai/pid2hmi/actions/workflows/ci.yml)

</div>

> ⚠️ Projeto em desenvolvimento ativo (`v0.7.0`). Os dois workspaces Rust (`pid2hmi/` e `pid2hmi/apps/pid-desktop/src-tauri/`) compilam e passam nos testes, `rustfmt` e `clippy -D warnings` no CI (Linux e Windows MSVC), mas nenhuma exportação foi comissionada em planta operacional real. Não use em ambientes de produção sem validação independente. As referências ISA-5.1 / ISA-101 / ASM não constituem certificação de conformidade.

## 🎯 Proposta & Objetivo

Converter **P&IDs de processo** em **DXF/DWG** (simbologia ISA-5.1), **PDF vetorial/híbrido** (incluindo anotações AutoCAD SHX), **imagens escaneadas** (OCR offline) — enriquecidos com **Base de Tags Excel (`.xlsx`)**, **Registro HMI (`.csv`)**, **Catálogo de Unidades (`.json`)** ou **Modelo Semântico (`HmiModel` `.json`)** — em **telas sinóticas estáticas no padrão SDCD Honeywell Experion PKS / ASM Silver (`#C0C0C0`) / ISA-101**, projetadas exclusivamente para uso como **background no AVEVA PI Vision**:

| | Saída AVEVA PI Vision | Especificação | Crate |
|---|---|---|---|
| 📦 | **Pacote Completo `.zip`** | SVG 4K (`≤ 2 MB`, 9 camadas) + PNG Lossless (`3840×2160` e `3072×1806`) + JPG RGB8 Q=96 (`3840×2160` e `3072×1806`) + `*_overlay_map.json` | `pid_pipeline` |
| 🖼️ | **SVG 4K Vetorial** | `3840×2160` (`#C0C0C0`, `≤ 2 MB`, 9 camadas, 0 colisões, boxes PV/status vazios `#F2F4F6`) | `pid_pipeline` |
| 🖼️ | **PNG Lossless RGB8** | `3072×1806` (escala `0.8` PI Vision) e `3840×2160` (4K) via `resvg`/`tiny-skia` | `pid_pipeline` |
| 🖼️ | **JPG Alta Qualidade RGB8** | `3072×1806` e `3840×2160` (Q=96, sRGB sem canal alfa) | `pid_pipeline` |
| 📋 | **Relatório de Conferência (`pid-cli`)** | Tag, função, origem, decisão (`CSV` + `TXT`) | `pid-report` |

> **Caixas vazias para valores numéricos no AVEVA PI Vision:** todos os cards de instrumentos (`InstrumentValue`), válvulas (`ValveStatusChip` / `ValvePositionChip`) e status de pacotes (`PackageStatusChip`) renderizam **boxes internos 100% vazios (`#F2F4F6`)**, sem valores numéricos fictícios nem rótulos estáticos internos, acompanhados do mapa `*_overlay_map.json` (e visualizáveis/copiáveis na tabela **Boxes PI Vision** da Etapa 3) para posicionamento manual exato dos símbolos vivos no **AVEVA PI Vision**.

Fora do escopo: lógica de controle, alarmes ativos em runtime, SIF e conexão direta com a planta.

## 📁 Modelos Prontos para Importação (`templates/`)

A pasta [`templates/`](templates/README.md) disponibiliza todos os modelos oficiais prontos para abrir ou arrastar no app desktop ou CLI:

- [`templates/registro_hmi_modelo.csv`](templates/registro_hmi_modelo.csv) — Registro HMI (`tag_no_norm,function_tag_norm,unit_canonical,description,status`)
- [`templates/catalogo_unidades_modelo.json`](templates/catalogo_unidades_modelo.json) — Catálogo canônico de unidades e aliases (`bar ≠ barg`)
- [`templates/modelo_sinotico_experion.json`](templates/modelo_sinotico_experion.json) — Modelo semântico `HmiModel` completo (`P-101A`)
- [`templates/base_tags_modelo.json`](templates/base_tags_modelo.json) — Snapshot JSON da Base de Tags (`TagDatabase`)
- [`templates/base_tags_modelo.xlsx`](templates/base_tags_modelo.xlsx) — Planilha Excel oficial (abas `Lista de Tags` e `Instruções`)
- [`templates/pid_processo_modelo.dxf`](templates/pid_processo_modelo.dxf) — P&ID vetorial de processo em AutoCAD DXF

## 🖥️ App Desktop — `pid2hmi/apps/pid-desktop/` (Tauri v2 + React 19 + Rust, `v0.7.0`)

Interface moderna em 4 passos (**1. Importar P&ID → 2. Revisar tags → 3. Prévia e Experion 4K → 4. Exportar PI Vision**) + **Base Excel** + **Qualidade**, com instaladores Windows (NSIS `.exe`, WiX `.msi` e ZIP portátil) publicados automaticamente por tag:

- **Importação unificada (drag-and-drop ou seletor)**: DXF/DWG (`acadrust`), PDF vetorial/SHX (`pdf_oxide` + ponte vetorial `pdfjs-dist`), imagens escaneadas (PNG, JPG, TIFF, BMP, WebP), planilhas Excel de tags (`.xlsx`), registro HMI (`.csv`) e JSON inteligente (Catálogo de Unidades, Modelo Semântico `HmiModel` ou Base de Tags `TagDatabase`).
- **OCR offline multiplataforma**: `Windows.Media.Ocr` nativo no Windows 10/11 (zero downloads/DLLs, com passo horizontal + 90° vertical em tiles sobrepostos), `oar-ocr` (PP-OCRv5, opcional `--features ocr`) e fallback `tesseract` CLI no Linux/macOS.
- **Revisão Humana + Adição Manual**: edição inline de `Function Tag`, unidade canônica, descrição, decisão em lote e botão **+ Adicionar Tag**.
- **Prévia Visual Real + Experion 4K ao Vivo**: sobreposição alinhada de tags sobre o CAD/PDF/imagem original, diagnóstico de PDFs híbridos/traçados em curvas, prévia 4K Honeywell Experion PKS com guias de overlay (`3072×1806`), tabela copiável **Boxes PI Vision** (CSV/JSON) e auditor de colisões em tempo real.
- **Base de Tags Excel & Auditoria Experion PKS / ISA-101**: importação inteligente com mapeamento de colunas, edição CRUD, enriquecimento automático do projeto, desfazer (Undo) e verificação de conformidade QA (`experion_asm_rules.json`).
- **Exportação Exclusiva AVEVA PI Vision (6 saídas)** fora da thread da UI via `tokio::task::spawn_blocking`: Pacote Completo `.zip`, SVG 4K (`3840×2160`, ≤ 2 MB, 9 camadas), PNG RGB8 (`3072×1806` e `3840×2160`) e JPG RGB8 (`3072×1806` e `3840×2160`) via `resvg`/`tiny-skia`.
- Interface bilíngue **pt-BR / en-US** e temas claro/escuro.

### Limites de importação

| Entrada | Limite padrão | Ajuste |
|---|---|---|
| DXF / DWG | 64 MB, até 20.000 candidatos | `PID2HMI_MAX_CAD_MB` (1–1024) |
| PDF | 64 MB, 100 páginas, 200.000 palavras, 2.000 candidatos | `PID2HMI_MAX_PDF_MB` |
| CSV do registro / JSON do catálogo | 16 MB | — |
| Modelos OCR | — | `PID2HMI_OCR_MODELS_DIR` |

## 🔄 Pipeline

```mermaid
flowchart LR
  A[📄 DXF / DWG] --> B[📐 Geometria + R*-tree]
  A2[📑 PDF vetorial / SHX] --> B
  A3[🖼️ Imagem escaneada] --> O[🔤 OCR Offline]
  O --> C
  B --> C[🔎 Tags ISA-5.1 + Coordenadas]
  C --> D[🔗 Base Excel / Registro CSV / ISA-5.1]
  D --> E[🧑‍🔧 Revisão Humana]
  E --> F[🏭 Layout 4K Experion PKS + Solver 0 Colisões]
  F --> H1[SVG 4K ≤ 2 MB]
  F --> H2[PNG 3072×1806 & 4K]
  F --> H3[JPG 3072×1806 & 4K]
  F --> H4[overlay_map.json · Boxes Vazios PI Vision]
```

## 🧩 Módulos

O workspace principal `pid2hmi/` possui **13 crates** focados na engenharia de P&ID e geração de fundos de tela **Honeywell Experion PKS / AVEVA PI Vision**, além do app desktop **Tauri v2 (`apps/pid-desktop`)**:

| Crate | Função | Bibliotecas principais |
|---|---|---|
| `pid-dxf` | Leitura de DXF ASCII/binário e DWG; `BLOCKS`/`INSERT`/`ATTRIB` | `acadrust` 0.6.9 (**MPL-2.0**), `memmap2` |
| `pid-pdf` | Entrada PDF vetorial e raster (backend PDFium opcional) | `pdfium-render` 0.9 (feature `pdfium`) |
| `pid-ocr` | OCR de P&IDs escaneados, tags giradas 90°/270° | `oar-ocr` 0.11.1 (feature `oar-ocr`) |
| `pid-geom` | Geometria 2D e índice espacial | `rstar` 0.14 |
| `pid-isa` | Parsing, normalização e busca de tags ISA-5.1; registro HMI | `regex` |
| `pid-symbols` | Dicionário ISA-5.1, catálogo de shapes HMI (`hmi_catalog.yaml`) e legendas | `serde_yaml` |
| `pid-assoc` | Associação tag/símbolo com confiança | — |
| `pid-graph` | Grafo de conectividade | `petgraph` 0.8.3, `geo` 0.33.1 |
| `pid-model` | Modelo intermediário de engenharia | `serde` |
| `pid-tags` | Base de tags Excel (`.xlsx`), regras Experion PKS/ASM/ISA-101 (`experion_asm_rules.json`) e telas normalizadas | `calamine`, `rust_xlsxwriter` |
| `pid_pipeline` | Pipeline 6 estágios P&ID → Experion PKS 4K SVG (≤ 2 MB) + PNG/JPG RGB8 (`3840×2160` & `3072×1806`) + ZIP PI Vision | `resvg`, `tiny-skia`, `pdf_oxide`, `pdfium-render`, `zip` |
| `pid-report` | Relatório de conferência e rastreabilidade | — |
| `pid-cli` | Comandos `parse`, `experion` e `report` | `clap` 4 |
| `apps/pid-desktop` | App desktop principal (workspace separado, `v0.7.0`) | Tauri v2, React 19, `pdfjs-dist`, `pdf_oxide`, `Windows.Media.Ocr` |

Detalhes por módulo em [MODULES.md](pid2hmi/MODULES.md).

## 🚀 Como compilar e testar

```sh
git clone https://github.com/celloweb-ai/pid2hmi.git
cd pid2hmi
```

### Workspace principal (`pid2hmi/`)

```sh
cd pid2hmi
cargo fmt --all -- --check
cargo build --workspace --all-targets
cargo test --workspace --all-targets
cargo clippy --workspace --all-targets -- -D warnings
```

### App desktop (`pid2hmi/apps/pid-desktop/` — Tauri v2)

```sh
cd pid2hmi/apps/pid-desktop
npm ci
npm run build
cd src-tauri
cargo fmt --all -- --check
cargo test --workspace --all-targets
cargo clippy --workspace --all-targets -- -D warnings
```

Para executar em modo desenvolvimento: `npm run tauri dev` em `pid2hmi/apps/pid-desktop/`.

## ⚙️ Integração contínua

| Workflow | Disparo | O que faz |
|---|---|---|
| [`ci.yml`](.github/workflows/ci.yml) | push, PR para `main` | `fmt`, build, testes e `clippy -D warnings` de `pid2hmi/` em Linux e Windows MSVC + verificação `pid-ocr` (`ort-sys`) |
| [`tauri-desktop.yml`](.github/workflows/tauri-desktop.yml) | push, PR em `pid-desktop` / `crates` | Build frontend React/Tailwind, `fmt`, testes, `clippy -D warnings` em Linux/Windows e instaladores Tauri v2 (NSIS `.exe`, WiX `.msi` e ZIP portátil) |
| [`release-on-tag.yml`](.github/workflows/release-on-tag.yml) | push de tag `v*` ou manual | Compila e publica automaticamente GitHub Release com instaladores Windows Tauri v2 e SHA-256 |

## 💡 Exemplos de uso (`pid-cli`)

A partir de `pid2hmi/`:

```sh
mkdir -p ../out

# DXF/DWG -> modelo intermediário JSON
cargo run -p pid-cli -- parse -i ../templates/pid_processo_modelo.dxf -o ../out/model.json

# Pacote Experion PKS 4K + AVEVA PI Vision (.zip + SVG/PNG/JPG avulsos)
cargo run -p pid-cli -- experion \
  -i ../templates/modelo_sinotico_experion.json \
  -o ../out/P-101A_Experion_PIVision.zip \
  --export-svg ../out/P-101A_Experion_4K.svg \
  --export-png ../out/P-101A_Experion_3072x1806.png \
  --export-jpg ../out/P-101A_Experion_3072x1806.jpg

# Modelo -> relatório de conferência
cargo run -p pid-cli -- report -m ../out/model.json -o ../out/relatorio.txt
```

## 📂 Estrutura do repositório

```text
.
├── README.md
├── LICENSE
├── templates/                      Modelos prontos de CSV, JSON, XLSX e DXF
├── exemplo_fpso/                   Exemplo com DXF sintético de topsides de FPSO
├── docs/                           Simbologia ISA-5.1 e ilustrações
└── pid2hmi/
    ├── Cargo.toml                  Workspace principal (13 crates)
    ├── MODULES.md
    ├── README.md
    ├── crates/                     Crates de engenharia, pid-tags, pid_pipeline e pid-cli
    ├── tests/                      Fixtures de teste
    └── apps/
        └── pid-desktop/            App desktop principal (Tauri v2 + React 19 + Rust)
```

## 📄 Licença

MIT (ver [`LICENSE`](LICENSE)). A crate `pid-dxf` utiliza `acadrust` sob licença **MPL-2.0**.
