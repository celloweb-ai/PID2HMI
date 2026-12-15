<div align="center">

<img src="docs/img/fpso-logo.svg" alt="PID2HMI" width="360">

# PID2HMI

**Do P&ID (DXF, DWG, PDF ou imagem) à tela estática Honeywell Experion PKS / ISA-101 pronta como fundo de tela no AVEVA PI Vision (SVG, PNG e JPG), com revisão humana e rastreabilidade de ponta a ponta.**

![Rust](https://img.shields.io/badge/Rust-edition%202021-orange?logo=rust&logoColor=white)
![Versão](https://img.shields.io/badge/vers%C3%A3o-v0.15.8-blue)
![Referência](https://img.shields.io/badge/refer%C3%AAncia-ISA--5.1%20%7C%20ISA--101-blue)
![Desktop](https://img.shields.io/badge/desktop-Tauri%20v2%20%2B%20React%2019-blue)
[![Licença: MIT](https://img.shields.io/badge/licen%C3%A7a-MIT-green)](LICENSE)
[![CI](https://github.com/celloweb-ai/pid2hmi/actions/workflows/ci.yml/badge.svg)](https://github.com/celloweb-ai/pid2hmi/actions/workflows/ci.yml)

[Manual de utilização](docs/MANUAL_DE_UTILIZACAO.md) · [Modelos (`templates/`)](templates/README.md) · [Módulos](pid2hmi/MODULES.md)

</div>

> ⚠️ **Projeto em desenvolvimento ativo (`v0.15.8`).** Os dois workspaces Rust (`pid2hmi/` e `pid2hmi/apps/pid-desktop/src-tauri/`) compilam e passam em testes, `rustfmt` e `clippy -D warnings` no CI (Linux e Windows MSVC), mas **nenhuma exportação foi comissionada em planta operacional real**. Não use em produção sem validação independente. As referências ISA-5.1, ISA-101 e ASM não constituem certificação de conformidade.

## Visão geral

O PID2HMI lê P&IDs de processo, extrai tags e equipamentos ISA-5.1 preservando coordenadas espaciais, cruza com a base de tags do projeto, permite revisão humana e adição manual de tags, e gera **fundos de tela estáticos Honeywell Experion PKS 4K / ASM Silver (`#C0C0C0`)** projetados para **AVEVA PI Vision** — com **boxes internos vazios (`#F2F4F6`, `data-pi-vision-slot`)** e mapa de coordenadas (`*_overlay_map.json`) para posicionamento manual das variáveis numéricas e de status no PI Vision.

- **Entradas:** DXF/DWG, PDF vetorial ou híbrido (inclui anotações AutoCAD SHX) e imagens escaneadas (PNG, JPG, TIFF, BMP, WebP com OCR offline).
- **Dados de apoio:** Base de Tags Excel (`.xlsx`), Registro HMI (`.csv`), Catálogo de Unidades (`.json`), Modelo Semântico (`HmiModel` `.json`) e regras **Experion PKS / ASM Silver / ISA-101** (`experion_asm_rules.json`).
- **Saídas exclusivas AVEVA PI Vision:** Pacote `.zip`, SVG 4K (`≤ 2 MB`), PNG Lossless RGB8 (`3072×1806` e `3840×2160`) e JPG Alta Qualidade RGB8 Q=96 (`3072×1806` e `3840×2160`).
- **Fora do escopo:** lógica de controle, alarmes ativos em runtime, SIF e conexão direta com a planta.

## Principais recursos

- Fluxo guiado em quatro passos: **1. Importar P&ID → 2. Revisar tags → 3. Prévia e Experion 4K → 4. Exportar PI Vision**.
- Revisão humana assistida, com decisão por item (`aceito`, `pendente` ou `rejeitado`), edição inline (função, unidade, descrição e limites de alarme `LL/L/H/HH`) e botão **+ Adicionar Tag**.
- Base de Tags Excel (`.xlsx`) com mapeamento de colunas, edição CRUD, proteção contra sobrescrita por células vazias (`Merge`) e contra limpeza acidental em `Replace`, e auditoria **Experion PKS / ISA-101**.
- OCR offline: `Windows.Media.Ocr` (Windows 10/11), `oar-ocr` (PP-OCRv5, opcional) e `tesseract` (Linux/macOS).
- Prévia sobreposta ao documento original + prévia **Experion 4K** ao vivo com guias PI Vision (`3072×1806`), painel copiável **Boxes PI Vision** (CSV/JSON) e auditoria de colisões residuais por exportação.
- Interface bilíngue (**pt-BR** e **en-US**) e temas claro e escuro.
- Processamento local por padrão (com Desfazer de importação e edições de projeto); extração VLM externa é estritamente opcional na **Etapa 1 (Importar P&ID)** (antes da revisão humana na Etapa 2) e requer consentimento explícito mostrando o endpoint de destino e os dados transmitidos. Suporta HTTPS remoto ou Ollama local (`localhost` sem API key).

## Modelos prontos para importação (`templates/`)

Consulte [`templates/README.md`](templates/README.md) para detalhes e regras de validação de todos os arquivos-modelo oficiais:

- [`templates/registro_hmi_modelo.csv`](templates/registro_hmi_modelo.csv) — Registro HMI (`tag_no_norm,function_tag_norm,unit_canonical,description,status`)
- [`templates/catalogo_unidades_modelo.json`](templates/catalogo_unidades_modelo.json) — Catálogo canônico de unidades e aliases (`bar ≠ barg`)
- [`templates/modelo_sinotico_experion.json`](templates/modelo_sinotico_experion.json) — Modelo semântico `HmiModel` completo (`P-101A`)
- [`templates/base_tags_modelo.json`](templates/base_tags_modelo.json) — Snapshot JSON da Base de Tags (`TagDatabase`)
- [`templates/base_tags_modelo.xlsx`](templates/base_tags_modelo.xlsx) — Planilha Excel oficial (abas `Lista de Tags` e `Instruções`, regenerável via `templates/generate_excel_template.sh`)
- [`templates/pid_processo_modelo.dxf`](templates/pid_processo_modelo.dxf) — P&ID vetorial de processo em AutoCAD DXF

## Aplicações

| Componente | Tecnologia | Versão | Uso |
|---|---|---|---|
| `apps/pid-desktop` | Tauri v2 + React 19 + Rust | `v0.15.8` | App desktop principal, instaladores Windows (NSIS `.exe`, WiX `.msi`, ZIP portátil) |
| `pid-cli` | Rust + `clap` | `v0.15.8` | Automação em linha de comando: `parse`, `experion`, `report`, `template-xlsx` |

## Formatos de saída (Exclusivo AVEVA PI Vision)

| Saída | Especificação | Disponível em |
|---|---|---|
| Pacote completo `.zip` | SVG 4K (`≤ 2 MB`, 9 camadas) + PNG & JPG (`3840×2160` e `3072×1806`) + `*_overlay_map.json` | `pid-desktop`, `pid-cli` |
| SVG 4K vetorial | `3840×2160`, fundo `#C0C0C0`, `≤ 2 MB`, caixas PV/status vazias `#F2F4F6`, auditoria de colisões | `pid-desktop`, `pid-cli` |
| PNG Lossless RGB8 | `3072×1806` (escala `0.8` ancorada no topo + 78 px margem inferior) e `3840×2160` via `resvg`/`tiny-skia` | `pid-desktop`, `pid-cli` |
| JPG Alta Qualidade RGB8 | `3072×1806` e `3840×2160` (Q=96, sRGB sem canal alfa) | `pid-desktop`, `pid-cli` |
| Relatório de conferência | `CSV` + `TXT` (cobertura e rastreabilidade) | `pid-cli` |

Gerar o arquivo não significa que ele foi importado, validado ou comissionado na plataforma de destino. Consulte os relatórios rastreáveis de QA em [`docs/qa/`](docs/qa/TEST_PLAN.md).

## Pipeline

```mermaid
flowchart LR
  A[DXF / DWG] --> B[Parser CAD + Blocos/Atributos]
  A2[PDF vetorial / SHX] --> B
  A3[Imagem escaneada] --> O[OCR Offline]
  O --> C
  B --> C[Tags ISA-5.1 + Coordenadas]
  C --> D[Base Excel / Registro CSV / ISA-5.1]
  D --> E[Revisão humana]
  E --> F[Layout 4K Experion PKS + Auditoria de Colisões]
  F --> H1[SVG 4K ≤ 2 MB]
  F --> H2[PNG 3072×1806 & 4K]
  F --> H3[JPG 3072×1806 & 4K]
  F --> H4[overlay_map.json · Boxes Vazios PI Vision]
```

## Início rápido

**Usuário final (Windows):** baixe o instalador na página de [Releases](https://github.com/celloweb-ai/PID2HMI/releases) e siga o [manual de utilização](docs/MANUAL_DE_UTILIZACAO.md).

**Desenvolvedor:**

```sh
git clone https://github.com/celloweb-ai/PID2HMI.git
cd PID2HMI/pid2hmi
cargo test --workspace --all-targets

# App desktop principal
cd apps/pid-desktop && npm ci && npm run tauri dev

# CLI de exemplo (usando modelo oficial em templates/)
cd ../..
cargo run -p pid-cli -- experion -i ../templates/modelo_sinotico_experion.json -o ../out/P-101A_Experion_PIVision.zip
```

No Linux, instale antes as dependências WebKitGTK/GTK3 do Tauri v2. O backend PDFium opcional exige a biblioteca compartilhada do PDFium em tempo de execução. Detalhes completos no [manual](docs/MANUAL_DE_UTILIZACAO.md).

## Estrutura do repositório

```text
.
├── README.md
├── LICENSE
├── templates/               modelos oficiais prontos (CSV, JSON, XLSX, DXF)
├── pid2hmi/                 workspace principal (8 crates) e apps/pid-desktop/
├── exemplo_fpso/            DXF sintético de topsides de FPSO e script executar.sh
├── docs/                    manual de utilização, símbolos ISA-5.1 e imagens
└── .github/workflows/       ci.yml, tauri-desktop.yml, release-on-tag.yml
```

## Qualidade e CI

Os workspaces `pid2hmi/` (8 crates) e `pid2hmi/apps/pid-desktop/src-tauri/` passam em `cargo fmt --check`, `cargo test --workspace --all-targets` e `cargo clippy --workspace --all-targets -- -D warnings`, além de `npm run build` (`tsc -b && vite build`). Workflows ativos: [`ci.yml`](.github/workflows/ci.yml), [`tauri-desktop.yml`](.github/workflows/tauri-desktop.yml) e [`release-on-tag.yml`](.github/workflows/release-on-tag.yml).

## Limitações conhecidas

- Nenhum destino foi comissionado em AVEVA PI Vision ou Honeywell Experion PKS real.
- Em P&IDs sem modelo semântico prévio e sem extração VLM, a topologia offline é inferida a partir de tags e coordenadas e exige confirmação humana explícita antes de considerar a revisão concluída.
- O catálogo de símbolos exibido na aba Qualidade é referência visual ilustrativa, não certificação normativa.

## Licença

Código sob [MIT](LICENSE). Consulte [`THIRD-PARTY-NOTICES.txt`](THIRD-PARTY-NOTICES.txt) para avisos completos de terceiros embutidos nos instaladores e no pacote portátil, incluindo `acadrust` 0.6.9 (leitura de DXF/DWG) e `option-ext` 0.2.0 (transitiva via `dirs-sys`/`tauri`), ambas sob **MPL-2.0** (copyleft por arquivo: ao distribuir binários, informe a presença desse código e onde obter o fonte; modificações em arquivos MPL-2.0 devem ser publicadas sob MPL-2.0), referências visuais CC BY 4.0 e fontes DejaVu. `oar-ocr` é Apache-2.0 e é opcional. Licenças, banimentos e vulnerabilidades de todo o grafo de dependências são verificados continuamente no CI via `cargo-deny` ([`deny.toml`](deny.toml)), `cargo-audit` e `npm audit`. Isto não é aconselhamento jurídico.
