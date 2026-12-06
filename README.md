<div align="center">

<img src="docs/img/fpso-logo.svg" alt="FPSO" width="420">

# PID2HMI

**Do P&ID em DXF, DWG ou PDF às telas de SDCD/SCADA, com rastreabilidade de ponta a ponta.**

![Rust](https://img.shields.io/badge/Rust-edition%202021-orange?logo=rust&logoColor=white)
![Versão](https://img.shields.io/badge/vers%C3%A3o-v0.5.0-blue)
![Referência](https://img.shields.io/badge/refer%C3%AAncia-ISA--5.1%20%7C%20ISA--101-blue)
![Desktop](https://img.shields.io/badge/desktop-Tauri%20v2%20%2B%20Iced%200.14-blue)
[![Licença: MIT](https://img.shields.io/badge/licen%C3%A7a-MIT-green)](LICENSE)
[![CI](https://github.com/celloweb-ai/pid2hmi/actions/workflows/ci.yml/badge.svg)](https://github.com/celloweb-ai/pid2hmi/actions/workflows/ci.yml)

</div>

> ⚠️ Projeto em desenvolvimento ativo (`v0.5.0`). Os três workspaces Rust (`pid2hmi/`, `apps/pid-desktop/src-tauri/` e `apps/pid-iced/`) compilam e passam nos testes, `rustfmt` e `clippy -D warnings` no CI (Linux e Windows MSVC), mas nenhuma exportação foi comissionada em planta operacional real. Não use em ambientes de produção sem validação independente. As referências ISA-5.1/ISA-101 não constituem certificação de conformidade.

## 🎯 Objetivo

Converter P&IDs em **DXF/DWG** (simbologia ISA-5.1), **PDF vetorial/híbrido** (incluindo anotações AutoCAD SHX) e **imagens escaneadas** (OCR offline) — combinados com bases de tags Excel (`.xlsx`) e regras ASM Silver / UARU — em um modelo intermediário rastreável e, após revisão humana, gerar:

| | Destino | Formato gerado | Crate |
|---|---|---|---|
| 🏭 | Honeywell Experion PKS 4K + AVEVA PI Vision Bundle (`pid-desktop` & `pid-cli`) | `.zip` (SVG 4K ≤ 2 MB + PNG & JPG `3840×2160` e `3072×1806` + `overlay_map.json`) | `pid_pipeline` |
| 🖥️ | Tela HMI Normalizada (UARU ASM Silver / ISA-101 — `pid-tags`) | SVG `1908×1032` (`#C0C0C0`) | `pid-tags` |
| 📊 | AVEVA PI Vision — fundo estático (`pid-cli` / `pid-iced`) | `background.svg` (≤ 2 MB) + `tags.csv` + `tags.json` | `hmi-export-pivision` |
| 📊 | AVEVA PI Vision — Custom Symbol (`pid-cli` / `pid-iced`) | Pacote `sym-<nome>.js` + templates HTML | `hmi-export-pivision` |
| 🖥️ | FUXA (≥ 1.3.6 — `pid-cli` / `pid-iced`) | Widgets SVG dinâmicos | `hmi-export-fuxa` |
| 🖥️ | Rapid SCADA (`pid-cli` / `pid-iced`) | `fundo.svg` + `esquema.xml` e `.mim` legado | `hmi-export-rapidscada` |
| 🖼️ | AVEVA InTouch / SVG genérico (`pid-cli` / `pid-iced`) | SVG agrupado | `hmi-export-svg` |
| 🧩 | JointJS (`pid-cli` / `pid-iced`) | JSON | `hmi-export-jointjs` |
| 🔁 | DEXPI 2.0.1 (`pid-cli` / `pid-iced`) | XML clean-room (`quick-xml`) | `pid-dexpi` |
| 📋 | Relatório de conferência (`pid-cli` / `pid-iced`) | Tag, símbolo, origem, decisão (`CSV` + `TXT`) | `pid-report` |

No app desktop principal (`apps/pid-desktop`), todas as saídas são focadas exclusivamente em fundos de tela Honeywell Experion PKS / ISA-101 compatíveis com **AVEVA PI Vision** (**SVG 4K ≤ 2 MB, PNG `3072×1806` / `3840×2160`, JPG `3072×1806` / `3840×2160` e `.zip` completo**). A CLI (`pid-cli`) e o app legado (`pid-iced`) continuam mantendo os demais exportadores do workspace. Gerar o arquivo não significa que ele foi importado, validado ou comissionado na plataforma de destino.

Fora do escopo da v1: lógica de controle, alarmes ativos em runtime, SIF e conexão direta com a planta.

## 🖼️ Como deve ficar

### 1. Entrada: P&ID em DXF

<img src="docs/img/pid-entrada.svg" alt="P&ID de entrada (ilustração)" width="100%">

### 2. Saída: tela para PI Vision (mockup)

<img src="docs/img/hmi-pivision-mockup.svg" alt="Mockup da tela HMI" width="100%">

### 3. Revisão humana antes de exportar (mockup)

<img src="docs/img/revisao-humana-mockup.svg" alt="Mockup do painel de revisão" width="100%">

> Valores como 128,4 m³/h e as confianças 0,52 e 0,31 são fictícios. As ilustrações acima são mockups de referência; para um tour offline da interface Tauri v2, abra [docs/ui-tour.html](docs/ui-tour.html).

## 🖥️ Apps Desktop (`pid-desktop` Tauri v2 & `pid-iced`)

### App principal — `pid2hmi/apps/pid-desktop/` (Tauri v2 + React 19 + Rust, `v0.5.0`)

Interface moderna em 4 passos (**Importar → Revisar → Prévia → Exportar**) + **Base de Tags Excel** + **Ferramentas / Auditoria UARU**, com instaladores Windows (NSIS `.exe`, WiX `.msi` e ZIP portátil) publicados automaticamente por tag:

- **Importação unificada (drag-and-drop ou seletor)**: DXF/DWG (`acadrust`), PDF vetorial/SHX (`pdf_oxide` + ponte vetorial `pdfjs-dist`), imagens escaneadas (PNG, JPG, TIFF, BMP, WebP), planilhas Excel de tags (`.xlsx`), registro HMI (`.csv`) e catálogo de unidades (`.json`).
- **OCR offline multiplataforma**: `Windows.Media.Ocr` nativo no Windows 10/11 (zero downloads/DLLs, com passo horizontal + 90° vertical em tiles sobrepostos), `oar-ocr` (PP-OCRv5, opcional `--features ocr`) e fallback `tesseract` CLI no Linux/macOS.
- **Prévia visual real + Experion 4K ao vivo**: sobreposição alinhada de tags sobre o CAD/PDF/imagem original, diagnóstico de PDFs híbridos/traçados em curvas, prévia 4K Honeywell Experion PKS com guias de overlay do AVEVA PI Vision (`3072×1806`) e auditor de colisões ao vivo.
- **Base de Tags Excel & Auditoria UARU/ISA-101**: importação inteligente com mapeamento de colunas, edição CRUD, enriquecimento automático do projeto, desfazer (Undo) de alterações e verificação de conformidade QA (`uaru_rules.json`).
- **Exportação exclusiva AVEVA PI Vision (6 saídas)** fora da thread da UI via `tokio::task::spawn_blocking`: Pacote Completo `.zip`, SVG 4K (`3840×2160`, ≤ 2 MB, 9 camadas), PNG RGB8 (`3072×1806` e `3840×2160`) e JPG RGB8 (`3072×1806` e `3840×2160`) via `resvg`/`tiny-skia`.
- Interface bilíngue **pt-BR / en-US** e temas claro/escuro.

### App alternativo nativo — `pid2hmi/apps/pid-iced/` (Iced 0.14, `v0.1.3`)

Workspace Cargo independente em Rust puro (13 telas: Visão geral, Projetos, Importar, Revisão, Registro HMI, Unidades, Símbolos, Mapeamento, Prévia, Exportar, Qualidade, Atividade e Configurações), mantido para ambientes sem WebView. Tudo roda localmente, sem servidor de upload.

### Limites de importação

| Entrada | Limite padrão | Ajuste |
|---|---|---|
| DXF / DWG | 64 MB, até 20.000 candidatos | `PID2HMI_MAX_CAD_MB` (1–1024) |
| PDF | 64 MB, 100 páginas, 200.000 palavras, 2.000 candidatos | `PID2HMI_MAX_PDF_MB` |
| CSV do registro / JSON do catálogo | 16 MB | — |
| Modelos OCR | — | `PID2HMI_OCR_MODELS_DIR` |

Os limites são salvaguardas contra arquivos fora do esperado, não resultados de benchmark.

### Exemplos visuais (mockups PNG)

As imagens abaixo foram desenhadas com Python/Pillow e não são capturas do app.

#### Revisão em português — tema claro

![Mockup da revisão em português, tema claro](docs/examples/iced/png/pt-BR/light/review.png)

#### Revisão em português — tema escuro

![Mockup da revisão em português, tema escuro](docs/examples/iced/png/pt-BR/dark/review.png)

#### Índice das 13 telas

![Índice dos 13 mockups em inglês, tema claro](docs/examples/iced/contact-sheet.png)

São 52 PNGs (13 telas × 2 idiomas × 2 temas), 1440 × 960 px, com dados sintéticos. [Documentação e manifesto](docs/examples/iced/README.md).

```sh
python -m pip install pillow matplotlib
python docs/examples/iced/generate_mockups.py
```

## 🔄 Pipeline

```mermaid
flowchart LR
  A[📄 DXF / DWG] --> B[📐 Geometria + R*-tree]
  A2[📑 PDF vetorial] --> B
  A3[🖼️ Imagem escaneada] --> O[🔤 OCR]
  O --> C
  B --> C[🔎 Tags ISA-5.1]
  C --> D[🔗 Associação tag e símbolo]
  D --> E[🧠 Modelo intermediário]
  E --> F[🕸️ Grafo de conectividade]
  E --> G[🧑‍🔧 Revisão humana]
  G --> H[🖥️ Exportadores]
  E --> I[📋 Relatório de conferência]
  H --> H1[PI Vision]
  H --> H2[FUXA]
  H --> H3[Rapid SCADA]
  H --> H4[InTouch / SVG]
  H --> H5[JointJS]
  H --> H6[DEXPI XML]
```

## 🧩 Módulos

O workspace principal `pid2hmi/` tem **20 crates**. A interface principal é o app **Tauri v2 (`apps/pid-desktop`)**, acompanhado do app nativo alternativo **Iced (`apps/pid-iced`)**. A GUI egui legada (`pid-gui`) e o protótipo Leptos foram removidos.

| Crate | Função | Bibliotecas principais |
|---|---|---|
| `pid-dxf` | Leitura de DXF ASCII/binário e DWG; `BLOCKS`/`INSERT`/`ATTRIB` | `acadrust` 0.6.9 (**MPL-2.0**), `memmap2` |
| `pid-pdf` | Entrada PDF vetorial e raster (backend PDFium) | `pdfium-render` 0.9 (feature `pdfium`) |
| `pid-ocr` | OCR de P&IDs escaneados, tags giradas 90°/270° | `oar-ocr` 0.11.1 (feature `oar-ocr`) |
| `pid-geom` | Geometria 2D e índice espacial | `rstar` 0.14 |
| `pid-isa` | Parsing, normalização e busca de tags ISA-5.1; registro HMI | `regex` |
| `pid-symbols` | Dicionário ISA-5.1, catálogo de shapes HMI (`hmi_catalog.yaml`) e legendas de projeto | `serde_yaml` |
| `pid-assoc` | Associação tag/símbolo com confiança | — |
| `pid-graph` | Grafo de conectividade | `petgraph` 0.8.3, `geo` 0.33.1 |
| `pid-model` | Modelo intermediário de engenharia | `serde` |
| `pid-tags` | Base de tags Excel (`.xlsx`), regras UARU/ASM Silver (`uaru_rules.json`) e telas HMI normalizadas | `calamine`, `rust_xlsxwriter` |
| `pid_pipeline` | Pipeline 6 estágios P&ID → Experion PKS 4K SVG + PNG lossless (`3840×2160` & `3072×1806`) + ZIP PI Vision | `resvg`, `tiny-skia`, `pdf_oxide`, `pdfium-render`, `zip` |
| `pid-dexpi` | Serializador clean-room DEXPI 2.0.1 XML | `quick-xml` 0.42 |
| `pid-report` | Relatório de conferência e rastreabilidade | — |
| `hmi-core` | Trait `Exporter` e `ExportOptions` | — |
| `hmi-export-pivision` | PI Vision: fundo estático e Custom Symbol | — |
| `hmi-export-fuxa` | Widgets SVG dinâmicos para FUXA | — |
| `hmi-export-rapidscada` | Esquema Rapid SCADA e `.mim` legado | — |
| `hmi-export-svg` | SVG genérico e SVG agrupado para InTouch | — |
| `hmi-export-jointjs` | JSON JointJS | `serde_json` |
| `pid-cli` | Comandos `parse`, `convert`, `report` e `experion` | `clap` 4 |
| `apps/pid-desktop` | App desktop principal (workspace separado, `v0.5.0`) | Tauri v2, React 19, `pdfjs-dist`, `pdf_oxide`, `Windows.Media.Ocr` |
| `apps/pid-iced` | App desktop nativo alternativo (workspace separado, `v0.1.3`) | `iced` 0.14, `rfd`, `resvg`, `pdf_oxide` |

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

O backend PDFium de `pid-pdf` precisa da biblioteca compartilhada do PDFium em tempo de execução.

### App desktop principal (`pid2hmi/apps/pid-desktop/` — Tauri v2)

```sh
cd pid2hmi/apps/pid-desktop
npm ci
npm run build
cd src-tauri
cargo fmt --all -- --check
cargo test --workspace --all-targets
cargo clippy --workspace --all-targets -- -D warnings
```

Para executar em modo desenvolvimento: `npm run tauri dev` em `pid2hmi/apps/pid-desktop/`. No Linux, instale antes as dependências WebKitGTK/GTK3 do Tauri v2 (`libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libssl-dev libsoup-3.0-dev libjavascriptcoregtk-4.1-dev pkg-config`).

### App desktop alternativo (`pid2hmi/apps/pid-iced/` — Iced)

```sh
cd pid2hmi/apps/pid-iced
cargo test --workspace --all-targets
cargo run --release                 # sem OCR
cargo run --release --features ocr  # com OCR oar-ocr
```

No Linux, instale antes as dependências de janela e diálogo, por exemplo: `pkg-config libx11-dev libxkbcommon-dev libwayland-dev libgtk-3-dev`.

O workspace `apps/pid-iced/` versiona `Cargo.lock`; `pid2hmi/` e `apps/pid-desktop/src-tauri/` geram `Cargo.lock` localmente no build.

### Situação verificada

| Verificação | `pid2hmi/` | `apps/pid-desktop/` | `apps/pid-iced/` |
|---|---|---|---|
| `cargo fmt --check` | ✅ | ✅ | ✅ |
| Build e testes no CI — Linux | ✅ | ✅ | ✅ |
| Build e testes no CI — Windows MSVC | ✅ | ✅ | ✅ |
| `cargo clippy -- -D warnings` | ✅ | ✅ | ✅ |
| Testes locais (Linux) | 188 aprovados, 0 falhas | 43 aprovados, 0 falhas | 41 aprovados, 0 falhas |

## ⚙️ Integração contínua

| Workflow | Disparo | O que faz |
|---|---|---|
| [`ci.yml`](.github/workflows/ci.yml) | push, PR para `main` | `fmt`, build, testes e `clippy -D warnings` de `pid2hmi` e `pid-iced` em Linux e Windows MSVC + verificação `pid-ocr` (`ort-sys`) |
| [`tauri-desktop.yml`](.github/workflows/tauri-desktop.yml) | push, PR em `pid-desktop` / `crates` | Build frontend React/Tailwind, `fmt`, testes, `clippy -D warnings` em Linux/Windows e instaladores Tauri v2 (NSIS `.exe`, WiX `.msi` e ZIP portátil) |
| [`release-on-tag.yml`](.github/workflows/release-on-tag.yml) | push de tag `v*` ou manual | Compila e publica automaticamente GitHub Release com instaladores Windows Tauri v2 e SHA-256 |
| [`generate-pdfs.yml`](.github/workflows/generate-pdfs.yml) | push, PR | Gera os PDFs de especificação e conferência |
| [`installer-windows.yml`](.github/workflows/installer-windows.yml) | manual | Instaladores Windows do app Iced via `cargo-packager` |

## 💡 Exemplos de uso

### Linha de comando (`pid-cli`)

A partir de `pid2hmi/`:

```sh
mkdir -p ../out

# DXF/DWG -> modelo intermediário
cargo run -p pid-cli -- parse -i ../exemplo_fpso/PID_FPSO_Topsides.dxf -o ../out/model.json

# DXF/DWG ou model.json -> destino (pivision é o padrão)
cargo run -p pid-cli -- convert -i ../exemplo_fpso/PID_FPSO_Topsides.dxf -o ../out/tela.svg -t pivision

# Modelo -> relatório de conferência
cargo run -p pid-cli -- report -m ../out/model.json -o ../out/relatorio.txt

# Pacote Experion PKS 4K + AVEVA PI Vision (.zip) a partir de PDF, HmiModel JSON ou fixture PBE-1210B
cargo run -p pid-cli -- experion -o ../out/PBE-1210B_Experion_PIVision_Bundle.zip
```

| Subcomando | Opções | Função |
|---|---|---|
| `parse` | `-i/--input`, `-o/--output` | Lê DXF/DWG, extrai tags e grava o `PidModel` em JSON |
| `convert` | `-i`, `-o`, `-t/--target`, `--only-accepted` | Aceita DXF/DWG ou `model.json`; alvos: `pivision`, `fuxa`, `rapidscada` (`.mim`), `svg`, `intouch`, `jointjs`, `dexpi` |
| `report` | `-m/--model`, `-o/--output` | Resumo com totais e cobertura |
| `experion` | `-i/--input` (opcional), `-o/--output` | Gera `.zip` Experion PKS 4K + PI Vision (SVG 4K + PNG 3840×2160 + PNG 3072×1806 + `overlay_map.json`) |

### Revisão no app

Com os arquivos de `pid2hmi/apps/pid-iced/examples/`:

1. Importe `minimal.dxf` (no `pid-desktop`, arraste direto para a janela ou use o seletor unificado).
2. Carregue `registry.csv` em Registro HMI e `units.json` em Unidades (ou importe uma planilha `.xlsx` na aba Base de Tags).
3. Revise os instrumentos extraídos, confira unidades e alarmes e valide na aba Prévia (incluindo a prévia Experion 4K).
4. Em Exportar, escolha o destino SCADA/HMI desejado.

## 📏 Regras ISA-5.1 adotadas

- A legenda do projeto e a Base de Tags / Registro HMI prevalecem sobre heurísticas genéricas.
- Reconhecer uma tag pela sintaxe não prova que ela é semanticamente válida.
- No `pid-desktop`, a heurística ISA-5.1 opcional (`allow_isa_heuristic`) pode sugerir função/unidade padrão quando a tag não existe na Base de Tags nem no Registro HMI, mas pode ser desativada nas preferências de importação (prioridade: Base de Tags → Registro HMI → Heurística ISA-5.1).
- O catálogo de símbolos é candidato de implementação, não referência normativa. Não há certificação ISA-5.1/ISA-101.

## ⚠️ Limitações conhecidas

- Nenhum destino foi comissionado em PI Vision, FUXA, Rapid SCADA, InTouch, JointJS, Experion PKS ou ferramenta DEXPI real.
- O campo `decision` nos apps desktop ainda é texto (`"accepted"`, `"pending"`, `"rejected"`); a migração para enum tipado está pendente.
- Fechar a janela com alterações não salvas não pede confirmação.
- O `pid-desktop` possui desfazer (Undo) da última alteração/importação e paginação na Base de Tags, mas ainda não persiste o projeto aberto entre sessões.
- `acadrust`, usado na leitura de DXF/DWG, é licenciado sob MPL-2.0, que não é uma licença permissiva. Ver [Licença](#-licença).

## 🗺️ Roadmap

- [x] Workspace com 20 crates compilando e testado no CI (Linux e Windows MSVC)
- [x] Clippy com `-D warnings` zerado e ativo no CI nos três workspaces
- [x] Leitura de DXF ASCII/binário e DWG com `BLOCKS`/`INSERT`/`ATTRIB`
- [x] PDF vetorial/SHX em Rust puro + ponte `pdfjs-dist` e OCR offline (`Windows.Media.Ocr`, `oar-ocr`, `tesseract`)
- [x] Base de Tags Excel (`.xlsx`), regras UARU/ASM Silver e telas normalizadas ISA-101
- [x] Pipeline 6 estágios Experion PKS 4K + AVEVA PI Vision (`pid_pipeline`)
- [x] App desktop principal Tauri v2 + React (`apps/pid-desktop`) com instaladores Windows automáticos por tag
- [x] Exportadores PI Vision, FUXA, Rapid SCADA, InTouch/SVG, JointJS e DEXPI conectados aos apps e à CLI
- [x] Processamento fora da thread da UI e Undo no `pid-desktop`
- [ ] Migrar `decision` e status de mapeamento para enums tipados
- [ ] Unificar módulos duplicados (`pdf.rs`) entre `pid-desktop` e `pid-iced` em crate compartilhada
- [ ] Confirmar fechamento com alterações não salvas e persistir estado do projeto entre sessões
- [ ] Validar cada exportador na plataforma de destino real
- [ ] Registrar capturas reais com commit, sistema operacional e escala

## 📂 Estrutura do repositório

```text
.
├── README.md
├── LICENSE
├── pid2hmi/
│   ├── Cargo.toml                  workspace principal, 20 crates
│   ├── MODULES.md
│   ├── README.md
│   ├── crates/                     20 crates (engenharia, pid-tags, pid_pipeline, exportadores, CLI)
│   ├── tests/
│   └── apps/
│       ├── pid-desktop/            app desktop principal (Tauri v2 + React + Rust, v0.5.0)
│       └── pid-iced/               app desktop nativo Iced (workspace separado, v0.1.3)
├── integracao/                     ponte com outros projetos
├── exemplo_fpso/                   DXF e configurações sintéticas
├── docs/
│   ├── ui-tour.html                tour interativo offline da interface Tauri v2
│   ├── img/                        logo, ilustrações e scripts SVG
│   ├── examples/iced/              PNGs, manifesto e gerador
│   └── archive/
├── .github/workflows/
├── Especificacao_PID2HMI_v0.1.pdf
└── Relatorio_Conferencia_Tags_PID.pdf
```

## 🧪 Exemplo FPSO

`exemplo_fpso/PID_FPSO_Topsides.dxf` é **sintético** (FT-101, FIC-201 e uma linha de processo) e serve só para testes. Para um DXF real, troque o arquivo e ajuste `exemplo_fpso/config/isa51_symbols.yaml` à legenda do projeto.

## 📚 Documentação

- [App Iced](pid2hmi/apps/pid-iced/README.md)
- [Importação PDF](pid2hmi/apps/pid-iced/PDF_IMPORT.md)
- [Instalador Windows](pid2hmi/apps/pid-iced/INSTALLER.md)
- [Plataformas suportadas](pid2hmi/apps/pid-iced/PLATFORM_SUPPORT.md)
- [Módulos](pid2hmi/MODULES.md)
- [Exemplos visuais e manifesto](docs/examples/iced/README.md)
- [Símbolos HMI × ISA-5.1 (referência não validada)](docs/simbolos-hmi-isa-5-1.md)
- [Dicionário de símbolos em YAML (candidato)](docs/simbolos_hmi_isa51.yaml)
- [Especificação v0.1](Especificacao_PID2HMI_v0.1.pdf)
- [Relatório de conferência (exemplo ilustrativo)](Relatorio_Conferencia_Tags_PID.pdf)

## 📄 Licença

O código do PID2HMI é distribuído sob a licença [MIT](LICENSE).

### Dependências de terceiros

| Dependência | Licença | Uso | Observação |
|---|---|---|---|
| [`acadrust`](https://crates.io/crates/acadrust/0.6.9) 0.6.9 | **MPL-2.0** | Leitura de DXF/DWG em `pid-dxf` | Copyleft fraco, por arquivo |
| `oar-ocr` 0.11.1 | Apache-2.0 (conforme a documentação do `pid-ocr`) | OCR opcional (`--features ocr`) | Não compilado por padrão |
| Demais dependências diretas (`iced`, `rfd`, `resvg`, `pdf_oxide`, `pdfium-render`, `petgraph`, `geo`, `rstar`, `quick-xml`, `regex`, `serde`, `tokio`, `clap`, `csv` e outras) | MIT, Apache-2.0, MIT OR Apache-2.0 ou Unlicense/MIT | — | Conferidas pelo `cargo metadata` |

A tabela cobre só as dependências diretas. Dependências transitivas não foram auditadas; use `cargo deny check licenses` para essa verificação.

#### O que a MPL-2.0 exige

A MPL-2.0 é copyleft por arquivo. O `acadrust` é usado como dependência sem modificações, e o código do PID2HMI continua sob MIT. Mesmo assim, ao distribuir binários que incluam o `acadrust`:

- informe que o binário contém código sob MPL-2.0 e indique onde obter o código-fonte do `acadrust`;
- se algum arquivo do `acadrust` for modificado, essas modificações precisam ser publicadas sob MPL-2.0.

Isto não é aconselhamento jurídico. Para uso comercial ou redistribuição, confirme com o responsável jurídico do projeto.
