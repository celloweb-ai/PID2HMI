<div align="center">

<img src="docs/img/fpso-logo.svg" alt="FPSO" width="360">

# PID2HMI

**Do P&ID (DXF, DWG, PDF ou imagem) à tela de SDCD/SCADA, com revisão humana e rastreabilidade de ponta a ponta.**

![Rust](https://img.shields.io/badge/Rust-edition%202021-orange?logo=rust&logoColor=white)
![Versão](https://img.shields.io/badge/vers%C3%A3o-v0.6.0-blue)
![Referência](https://img.shields.io/badge/refer%C3%AAncia-ISA--5.1%20%7C%20ISA--101-blue)
![Desktop](https://img.shields.io/badge/desktop-Tauri%20v2%20%2B%20Iced%200.14-blue)
[![Licença: MIT](https://img.shields.io/badge/licen%C3%A7a-MIT-green)](LICENSE)
[![CI](https://github.com/celloweb-ai/pid2hmi/actions/workflows/ci.yml/badge.svg)](https://github.com/celloweb-ai/pid2hmi/actions/workflows/ci.yml)

[Manual de utilização](docs/MANUAL_DE_UTILIZACAO.md) · [Especificação v0.1](Especificacao_PID2HMI_v0.1.pdf) · [Módulos](pid2hmi/MODULES.md) · [Tour da interface](docs/ui-tour.html)

</div>

> ⚠️ **Projeto em desenvolvimento ativo (v0.6.0).** Os três workspaces Rust compilam e passam em testes, `rustfmt` e `clippy -D warnings` no CI (Linux e Windows MSVC), mas **nenhuma exportação foi comissionada em planta operacional real**. Não use em produção sem validação independente. As referências ISA-5.1 e ISA-101 não constituem certificação de conformidade.

## Visão geral

O PID2HMI lê P&IDs, extrai tags e símbolos ISA-5.1, cruza com a base de tags do projeto, deixa o engenheiro revisar cada item e só então gera as telas para o sistema de destino.

- **Entradas:** DXF/DWG, PDF vetorial ou híbrido (inclui anotações AutoCAD SHX) e imagens escaneadas (OCR offline).
- **Dados de apoio:** base de tags Excel (`.xlsx`), registro HMI (`.csv`), catálogo de unidades (`.json`) e regras UARU/ASM Silver.
- **Saída principal:** pacote Honeywell Experion PKS 4K + AVEVA PI Vision (`.zip`).
- **Fora do escopo da v1:** lógica de controle, alarmes ativos em runtime, SIF e conexão direta com a planta.

## Principais recursos

- Fluxo guiado em quatro passos: **Importar → Revisar → Prévia → Exportar**.
- Revisão humana obrigatória, com decisão por item (aceito, pendente ou rejeitado) e nível de confiança.
- Base de Tags Excel com mapeamento de colunas, edição, desfazer e auditoria UARU/ISA-101.
- OCR offline: `Windows.Media.Ocr` (Windows 10/11), `oar-ocr` (PP-OCRv5, opcional) e `tesseract` (Linux/macOS).
- Prévia sobreposta ao original e prévia Experion 4K com guias do PI Vision.
- Interface bilíngue (pt-BR e en-US) e temas claro e escuro.
- Processamento fora da thread da interface; tudo roda localmente, sem servidor de upload.

## Aplicações

| Componente | Tecnologia | Versão | Uso |
|---|---|---|---|
| `apps/pid-desktop` | Tauri v2 + React 19 + Rust | v0.6.0 | App principal, instaladores Windows (NSIS, MSI, ZIP) |
| `apps/pid-iced` | Iced 0.14 (Rust puro) | v0.1.3 | App nativo alternativo, sem WebView |
| `pid-cli` | Rust + clap | — | Automação: `parse`, `convert`, `report`, `experion` |

## Formatos de saída

| Destino | Formato | Disponível em |
|---|---|---|
| Experion PKS 4K + AVEVA PI Vision | `.zip` com SVG 4K (≤ 2 MB), PNG e JPG (3840×2160 e 3072×1806) e `overlay_map.json` | pid-desktop, pid-cli |
| PI Vision (fundo estático) | `background.svg` + `tags.csv` + `tags.json` | pid-cli, pid-iced |
| PI Vision (Custom Symbol) | `sym-<nome>.js` + templates HTML | pid-cli, pid-iced |
| FUXA (≥ 1.3.6) | Widgets SVG dinâmicos | pid-cli, pid-iced |
| Rapid SCADA | `fundo.svg` + `esquema.xml` e `.mim` legado | pid-cli, pid-iced |
| InTouch / SVG genérico | SVG agrupado | pid-cli, pid-iced |
| JointJS | JSON | pid-cli, pid-iced |
| DEXPI 2.0.1 | XML | pid-cli, pid-iced |
| Relatório de conferência | CSV + TXT | pid-cli, pid-iced |

Gerar o arquivo não significa que ele foi importado, validado ou comissionado na plataforma de destino.

## Pipeline

```mermaid
flowchart LR
  A[DXF / DWG] --> B[Geometria + R*-tree]
  A2[PDF vetorial] --> B
  A3[Imagem escaneada] --> O[OCR]
  O --> C
  B --> C[Tags ISA-5.1]
  C --> D[Associação tag e símbolo]
  D --> E[Modelo intermediário]
  E --> F[Grafo de conectividade]
  E --> G[Revisão humana]
  G --> H[Exportadores]
  E --> I[Relatório de conferência]
```

## Início rápido

**Usuário final (Windows):** baixe o instalador na página de [Releases](https://github.com/celloweb-ai/pid2hmi/releases) e siga o [manual](docs/MANUAL_DE_UTILIZACAO.md).

**Desenvolvedor:**

```sh
git clone https://github.com/celloweb-ai/pid2hmi.git
cd pid2hmi/pid2hmi
cargo test --workspace --all-targets

# App principal
cd apps/pid-desktop && npm ci && npm run tauri dev

# CLI de exemplo
cargo run -p pid-cli -- convert -i ../exemplo_fpso/PID_FPSO_Topsides.dxf -o ../out/tela.svg -t pivision
```

No Linux, instale antes as dependências WebKitGTK/GTK3 do Tauri v2. O backend PDFium exige a biblioteca compartilhada do PDFium em tempo de execução. Detalhes completos no manual.

## Estrutura do repositório

```text
.
├── README.md
├── pid2hmi/                 workspace principal (20 crates) e apps/
│   └── apps/{pid-desktop,pid-iced}
├── exemplo_fpso/            DXF e configurações sintéticas
├── integracao/              ponte com outros projetos
├── docs/                    manual, imagens, tour da UI, exemplos
├── .github/workflows/       CI, release por tag, PDFs, instalador
├── Especificacao_PID2HMI_v0.1.pdf
└── Relatorio_Conferencia_Tags_PID.pdf
```

## Qualidade e CI

Testes locais (Linux): 188 em `pid2hmi`, 43 em `pid-desktop` e 41 em `pid-iced`. Workflows: `ci.yml`, `tauri-desktop.yml`, `release-on-tag.yml` (publica instaladores e SHA-256 em tags `v*`), `generate-pdfs.yml` e `installer-windows.yml`.

## Limitações conhecidas

- Nenhum destino foi comissionado em PI Vision, FUXA, Rapid SCADA, InTouch, JointJS, Experion PKS ou ferramenta DEXPI real.
- O campo `decision` ainda é texto; a migração para enum tipado está pendente.
- Fechar a janela com alterações não salvas não pede confirmação, e o projeto aberto não persiste entre sessões.
- O catálogo de símbolos é candidato de implementação, não referência normativa.

## Roadmap

- [ ] Migrar `decision` e status de mapeamento para enums tipados
- [ ] Unificar `pdf.rs` duplicado entre `pid-desktop` e `pid-iced`
- [ ] Confirmar fechamento com alterações não salvas e persistir o projeto
- [ ] Validar cada exportador na plataforma de destino real
- [ ] Registrar capturas reais com commit, sistema operacional e escala

## Licença

Código sob [MIT](LICENSE). A dependência `acadrust` 0.6.9 (leitura de DXF/DWG) é **MPL-2.0**, copyleft por arquivo: ao distribuir binários, informe a presença desse código e onde obter o fonte; modificações em arquivos do `acadrust` devem ser publicadas sob MPL-2.0. `oar-ocr` é Apache-2.0 e é opcional. Dependências transitivas não foram auditadas; use `cargo deny check licenses`. Isto não é aconselhamento jurídico.
