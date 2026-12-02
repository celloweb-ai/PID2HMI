<div align="center">

<img src="docs/img/fpso-logo.svg" alt="FPSO" width="420">

# PID2HMI

**Do P&ID em DXF, DWG ou PDF às telas de SDCD/SCADA, com rastreabilidade de ponta a ponta.**

![Rust](https://img.shields.io/badge/Rust-edition%202021-orange?logo=rust&logoColor=white)
![Status](https://img.shields.io/badge/status-prot%C3%B3tipo%20v0.1-yellow)
![Referência](https://img.shields.io/badge/refer%C3%AAncia-ISA--5.1-blue)
![Desktop](https://img.shields.io/badge/desktop-Iced%200.14-blue)
[![Licença: MIT](https://img.shields.io/badge/licen%C3%A7a-MIT-green)](LICENSE)
[![CI](https://github.com/celloweb-ai/pid2hmi/actions/workflows/ci.yml/badge.svg)](https://github.com/celloweb-ai/pid2hmi/actions/workflows/ci.yml)

</div>

> ⚠️ Protótipo em desenvolvimento. Os dois workspaces Rust compilam e passam nos testes no CI (Linux e Windows MSVC), mas nenhuma exportação foi comissionada em uma plataforma de destino real. As telas abaixo são mockups ilustrativos, não capturas de execução. Não use em projetos operacionais sem validação independente. As referências ISA não significam certificação de conformidade.

## 🎯 Objetivo

Converter P&IDs em DXF/DWG (simbologia ISA-5.1), PDF vetorial e imagem escaneada em um modelo intermediário rastreável (tag, símbolo, confiança, origem no arquivo) e, depois de uma revisão humana, gerar:

| | Destino | Formato gerado | Crate |
|---|---|---|---|
| 📊 | AVEVA PI Vision — fundo estático | `background.svg` (≤ 2 MB) + `tags.csv` + `tags.json` | `hmi-export-pivision` |
| 📊 | AVEVA PI Vision — Custom Symbol | Pacote `sym-<nome>.js` + templates HTML | `hmi-export-pivision` |
| 🖥️ | FUXA (≥ 1.3.6) | Widgets SVG dinâmicos | `hmi-export-fuxa` |
| 🖥️ | Rapid SCADA | `fundo.svg` + `esquema.xml` e `.mim` legado | `hmi-export-rapidscada` |
| 🖼️ | AVEVA InTouch / SVG genérico | SVG agrupado | `hmi-export-svg` |
| 🧩 | JointJS | JSON | `hmi-export-jointjs` |
| 🔁 | DEXPI 2.0.1 | XML | `pid-dexpi` |
| 📋 | Relatório de conferência | Tag, símbolo, origem, decisão | `pid-report` |

Todos os destinos acima estão disponíveis no app desktop; a CLI cobre sete deles (seção Exemplos de uso). Gerar o arquivo não significa que ele foi importado, validado ou comissionado na plataforma de destino.

Fora do escopo da v1: lógica de controle, alarmes, SIF e conexão com a planta.

## 🖼️ Como deve ficar

### 1. Entrada: P&ID em DXF

<img src="docs/img/pid-entrada.svg" alt="P&ID de entrada (ilustração)" width="100%">

### 2. Saída: tela para PI Vision (mockup)

<img src="docs/img/hmi-pivision-mockup.svg" alt="Mockup da tela HMI" width="100%">

### 3. Revisão humana antes de exportar (mockup)

<img src="docs/img/revisao-humana-mockup.svg" alt="Mockup do painel de revisão" width="100%">

> Valores como 128,4 m³/h e as confianças 0,52 e 0,31 são fictícios. As ilustrações não são saídas do programa.

## 🖥️ App desktop (Iced)

O app fica em `pid2hmi/apps/pid-iced/`, num workspace Cargo próprio que usa os crates locais do workspace principal. Tudo roda localmente, sem servidor de upload.

### O que o app faz hoje

- **Importação DXF/DWG** via `pid-dxf` (adaptador `acadrust`): DXF ASCII e binário, DWG (`AC10xx`) e resolução de `BLOCKS`, `INSERT` e `ATTRIB` até 8 níveis de aninhamento.
- **Importação PDF vetorial** em Rust puro com `pdf_oxide`, sem depender de Poppler no PATH. O app classifica as páginas e avisa quando o texto foi convertido em contornos e precisa de OCR.
- **Importação de imagem escaneada** (PNG, JPG, TIFF, BMP, WebP) com OCR `oar-ocr` (PP-OCRv5), incluindo tags giradas 90°/270°. É opcional: compile com `--features ocr`.
- **Processamento fora da thread da UI**: importação, OCR, rasterização e exportação usam `tokio::task::spawn_blocking`.
- **Revisão** por instrumento (pendente, aceito, rejeitado), com origem: camada, handle e coordenadas.
- **Registro HMI** em CSV e **catálogo de unidades** em JSON, com prévia confirmável do mapeamento e expansão explícita de múltiplos pares função/unidade.
- **Prévia gráfica** em canvas Iced com camadas em cache e zoom de até 8×, e símbolos SVG rasterizados por `resvg`.
- **Exportação** para os nove destinos da tabela acima, com filtro "somente aceitos" ou "não rejeitados".
- Interface en-US/pt-BR e temas claro/escuro.

### Telas

Visão geral, Projetos, Importar DXF/PDF, Revisão, Registro HMI, Unidades, Símbolos, Mapeamento, Prévia, Exportar, Qualidade, Atividade e Configurações (13 telas).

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

O workspace principal `pid2hmi/` tem 18 crates. A GUI egui legada (`pid-gui`) e o protótipo Leptos foram removidos; o único front-end é o app Iced.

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
| `pid-dexpi` | Serializador clean-room DEXPI 2.0.1 XML | `quick-xml` 0.42 |
| `pid-report` | Relatório de conferência e rastreabilidade | — |
| `hmi-core` | Trait `Exporter` e `ExportOptions` | — |
| `hmi-export-pivision` | PI Vision: fundo estático e Custom Symbol | — |
| `hmi-export-fuxa` | Widgets SVG dinâmicos para FUXA | — |
| `hmi-export-rapidscada` | Esquema Rapid SCADA e `.mim` legado | — |
| `hmi-export-svg` | SVG genérico e SVG agrupado para InTouch | — |
| `hmi-export-jointjs` | JSON JointJS | `serde_json` |
| `pid-cli` | Comandos `parse`, `convert` e `report` | `clap` 4 |
| `apps/pid-iced` | App desktop (workspace separado) | `iced` 0.14, `rfd`, `resvg`, `pdf_oxide` |

Detalhes por módulo em [MODULES.md](pid2hmi/MODULES.md).

## 🚀 Como compilar e testar

```sh
git clone https://github.com/celloweb-ai/pid2hmi.git
cd pid2hmi
```

### Workspace principal

```sh
cd pid2hmi
cargo fmt --all -- --check
cargo build --workspace --all-targets
cargo test --workspace --all-targets
```

O backend PDFium de `pid-pdf` precisa da biblioteca compartilhada do PDFium em tempo de execução.

### App desktop

```sh
cd pid2hmi/apps/pid-iced
cargo test --workspace --all-targets
cargo run --release                 # sem OCR
cargo run --release --features ocr  # com OCR oar-ocr
```

No Linux, instale antes as dependências de janela e diálogo, por exemplo: `pkg-config libx11-dev libxkbcommon-dev libwayland-dev libgtk-3-dev`.

Os dois workspaces versionam `Cargo.lock`.

### Situação verificada

| Verificação | `pid2hmi/` | `apps/pid-iced/` |
|---|---|---|
| `cargo fmt --check` | ✅ | ✅ |
| Build e testes no CI — Linux | ✅ | ✅ |
| Build e testes no CI — Windows MSVC | ✅ | ✅ |
| Testes locais (02/12/2026, Linux, rustc 1.100.1) | 164 aprovados, 0 falhas | 28 aprovados, 0 falhas |
| `cargo clippy -- -D warnings` | ❌ 1 erro em `pid-isa` (fora do CI por enquanto) | ⚠️ avisos |

## ⚙️ Integração contínua

| Workflow | Disparo | O que faz |
|---|---|---|
| [`ci.yml`](.github/workflows/ci.yml) | push, PR para `main` | fmt, build e testes dos dois workspaces em Linux e Windows MSVC; gera o executável Windows do app com SHA-256 |
| [`generate-pdfs.yml`](.github/workflows/generate-pdfs.yml) | push, PR | Gera os PDFs de especificação e conferência |
| [`installer-windows.yml`](.github/workflows/installer-windows.yml) | manual | Instaladores Windows com `cargo-packager` (NSIS e/ou WiX) |

## 💡 Exemplos de uso

### Linha de comando (`pid-cli`)

A partir de `pid2hmi/`:

```sh
mkdir -p ../out

# DXF/DWG -> modelo intermediário
cargo run -p pid-cli -- parse -i ../exemplo_fpso/PID_FPSO_Topsides.dxf -o ../out/model.json

# DXF/DWG -> destino (pivision é o padrão)
cargo run -p pid-cli -- convert -i ../exemplo_fpso/PID_FPSO_Topsides.dxf -o ../out/tela.svg -t pivision

# Modelo -> relatório de conferência
cargo run -p pid-cli -- report -m ../out/model.json -o ../out/relatorio.txt
```

| Subcomando | Opções | Função |
|---|---|---|
| `parse` | `-i/--input`, `-o/--output` | Lê o desenho, extrai tags e grava o `PidModel` em JSON |
| `convert` | `-i`, `-o`, `-t/--target` | Alvos: `pivision`, `fuxa`, `rapidscada` (`.mim`), `svg`, `intouch`, `jointjs`, `dexpi` |
| `report` | `-m/--model`, `-o/--output` | Resumo com totais e cobertura |

### Revisão no app

Com os arquivos de `pid2hmi/apps/pid-iced/examples/`:

1. Importe `minimal.dxf`.
2. Carregue `registry.csv` em Registro HMI e `units.json` em Unidades.
3. Em Mapeamento, confira o vínculo único de FIT, os dois pares de PIT e a linha futura de LIT, que não é aplicada.
4. Se quiser, habilite a expansão explícita de múltiplos pares.
5. Confirme a prévia e revise os instrumentos.
6. Em Exportar, escolha os destinos.

## 📏 Regras ISA-5.1 adotadas

- A legenda do projeto prevalece sobre o dicionário genérico.
- Reconhecer uma tag pela sintaxe não prova que ela é semanticamente válida.
- A função HMI e a unidade vêm do registro, nunca são deduzidas da geometria ou das letras da tag.
- O catálogo de símbolos é candidato de implementação, não referência normativa. Não há certificação ISA-5.1/ISA-101.

## ⚠️ Limitações conhecidas

- Nenhum destino foi comissionado em PI Vision, FUXA, Rapid SCADA, InTouch, JointJS ou ferramenta DEXPI real.
- O campo `decision` do app ainda é texto (`"accepted"`, `"pending"`, `"rejected"`); a migração para enum tipado está pendente.
- O mecanismo antigo de mapeamento (`domain::enrich`) ainda convive com o novo.
- Fechar a janela com alterações não salvas não pede confirmação.
- As listas de revisão, prévia, registro e mapeamento não são paginadas.
- Sem restauração de projeto, undo ou preferências persistentes.
- Clippy com `-D warnings` ainda não passa e não roda no CI.
- `acadrust`, usado na leitura de DXF/DWG, é licenciado sob MPL-2.0, que não é uma licença permissiva. Ver [Licença](#-licença).

## 🗺️ Roadmap

- [x] Workspace com 18 crates compilando e testado no CI (Linux e Windows MSVC)
- [x] Leitura de DXF ASCII/binário e DWG com `BLOCKS`/`INSERT`/`ATTRIB`
- [x] PDF vetorial em Rust puro no app, sem Poppler
- [x] OCR de P&IDs escaneados (opcional)
- [x] Exportadores PI Vision, FUXA, Rapid SCADA, InTouch/SVG, JointJS e DEXPI conectados ao app e à CLI
- [x] Processamento fora da thread da UI
- [x] Canvas de prévia com zoom
- [x] `Cargo.lock` versionado nos dois workspaces
- [x] Instaladores Windows via `cargo-packager`
- [ ] Zerar o clippy (`-D warnings`) e incluí-lo no CI
- [ ] Migrar `decision` e status de mapeamento para enums tipados
- [ ] Remover o mecanismo antigo de mapeamento
- [ ] Confirmar fechamento com alterações não salvas
- [ ] Paginar listas grandes
- [ ] Restauração de projeto, undo e preferências persistentes
- [ ] Validar cada exportador na plataforma de destino
- [ ] Registrar capturas reais com commit, sistema operacional e escala

## 📂 Estrutura do repositório

```text
.
├── README.md
├── LICENSE
├── pid2hmi/
│   ├── Cargo.toml / Cargo.lock     workspace principal, 18 crates
│   ├── MODULES.md
│   ├── crates/
│   ├── tests/
│   └── apps/pid-iced/              app desktop, workspace separado
│       ├── Cargo.toml / Cargo.lock
│       ├── README.md, PDF_IMPORT.md, INSTALLER.md, PLATFORM_SUPPORT.md
│       ├── src/
│       └── examples/
├── integracao/                     ponte com outros projetos
├── exemplo_fpso/                   DXF e configurações sintéticas
├── docs/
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
