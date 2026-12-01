<div align="center">

<img src="docs/img/fpso-logo.svg" alt="FPSO" width="420">

# PID2HMI

**Do P&ID em DXF às telas de SDCD/SCADA, com rastreabilidade de ponta a ponta.**

![Rust](https://img.shields.io/badge/Rust-edition%202021-orange?logo=rust&logoColor=white)
![Status](https://img.shields.io/badge/status-prot%C3%B3tipo%20v0.1-yellow)
![Norma](https://img.shields.io/badge/norma-ISA--5.1-blue)
[![Licença: MIT](https://img.shields.io/badge/licen%C3%A7a-MIT-green)](LICENSE)
[![CI](https://github.com/celloweb-ai/pid2hmi/actions/workflows/ci.yml/badge.svg)](https://github.com/celloweb-ai/pid2hmi/actions/workflows/ci.yml)

</div>

> ⚠️ **Protótipo em fase inicial.** Só o leitor de DXF (`pid-dxf`), o núcleo de geometria do `pid-pdf` e o exportador JointJS (`hmi-export-jointjs`) têm lógica real, e nada foi compilado ou testado em Rust até agora. As telas abaixo são **mockups ilustrativos** do resultado pretendido, não saídas reais do programa. Não use em projetos operacionais.

## 🎯 Objetivo

Converter P&IDs em DXF (simbologia ISA-5.1) e em PDF (vetorial e, no futuro, escaneado) em um modelo intermediário rastreável (tag, símbolo, confiança, origem no arquivo) e gerar a partir dele:

| | Destino | Formato |
|---|---|---|
| 📊 | AVEVA PI Vision | SVG com `data-tag` |
| 🖥️ | Rapid SCADA | `.mim` |
| 🧩 | JointJS | JSON |
| 🖼️ | SVG genérico | SVG |
| 📋 | Relatório de conferência | CSV / XLSX / PDF |

Fora do escopo da v1: DWG, lógica de controle, alarmes e SIF. Entrada por PDF vetorial está em desenvolvimento (`pid-pdf`, ainda não compilado). PDF escaneado (OCR e detecção de símbolos) está planejado e ainda não tem código.

## 🖼️ Como deve ficar

### 1. Entrada: P&ID em DXF

<img src="docs/img/pid-entrada.svg" alt="P&ID de entrada (ilustração)" width="100%">

### 2. Saída: tela para PI Vision (mockup)

<img src="docs/img/hmi-pivision-mockup.svg" alt="Mockup da tela HMI" width="100%">

### 3. Revisão humana antes de exportar (mockup)

<img src="docs/img/revisao-humana-mockup.svg" alt="Mockup do painel de revisão" width="100%">

> Valores como 128,4 m³/h e as confianças 0,52 e 0,31 são fictícios. Hoje só FT-101 e FIC-201 existem, no DXF sintético.

## 🧭 Telas do app (proposta de UX)

> Proposta de interface, **não implementada**: o `pid-gui` ainda é um placeholder. Os mockups usam dados fictícios e são gerados por script, porque os arquivos SVG ainda não estão versionados neste repositório.

| Tela | Função | Destaques |
|---|---|---|
| 1. Importar | Receber DXF e PDF e classificar cada página | Tipo detectado (DXF, PDF vetorial, PDF raster); páginas raster vão para revisão obrigatória |
| 2. Revisar | Conferir extrações com a fonte ao lado | Lista ordenada por confiança; motivo da sugestão; aceitar, corrigir ou rejeitar por atalho |
| 3. Mapear símbolos | Definir o que cada símbolo significa | Legenda do projeto prevalece; itens "a verificar" ficam fora da exportação |
| 4. Exportar | Escolher destinos e validar antes de gerar | Lista de verificação com bloqueios e avisos; pré-visualização cinza com cor só para anormal |
| 5. Relatório | Cobertura e rastreabilidade | Tag, símbolo, origem (página e posição), decisão e revisor |

Princípios adotados:

- Cinza para o estado normal e cor apenas para atenção, inspirado no ISA-101 (não validado contra o texto da norma).
- Cor nunca sozinha: cada estado combina cor, ícone e texto.
- Revisão guiada por confiança, com o motivo de cada sugestão visível.
- Rastreabilidade em toda decisão: página, posição e revisor.
- Os contrastes de cor foram calculados por nós, sem auditoria de acessibilidade.

Para gerar os SVGs na pasta `docs/img`:

```bash
python docs/img/gerar_telas.py                    # só gera os 5 SVGs
python docs/img/publicar_telas.py --dry-run       # gera e valida, sem tocar no Git
python docs/img/publicar_telas.py                 # gera, valida e faz commit só dos SVGs
```

## 🔄 Pipeline previsto

```mermaid
flowchart LR
  A[📄 DXF] --> B[📐 Geometria]
  A2[📑 PDF] --> B
  B --> C[🔎 Reconhecimento ISA-5.1]
  C --> D[🔗 Associação tag e símbolo]
  D --> E[🧠 Modelo intermediário]
  E --> F[🕸️ Grafo de conectividade]
  E --> G[🧑‍🔧 Revisão humana]
  G --> H[🖥️ Exportadores]
  E --> I[📋 Relatório de conferência]
  H --> H1[PI Vision SVG]
  H --> H2[Rapid SCADA mim]
  H --> H3[JointJS JSON]
  H --> H4[SVG genérico]
```

## 🧩 Módulos

Dependências entre crates declaradas hoje nos `Cargo.toml`:

```mermaid
flowchart TD
  isa[pid-isa] --> assoc[pid-assoc]
  isa --> model[pid-model]
  model --> core[hmi-core]
  model --> exp[hmi-export-*]
  core --> exp
  dxf[pid-dxf]
  pdf[pid-pdf]
  geom[pid-geom]
  sym[pid-symbols]
  grf[pid-graph]
  rep[pid-report]
  cli[pid-cli]
  gui[pid-gui]
```

Maturidade dos 16 crates:

```mermaid
pie showData title Maturidade dos crates
  "Parser básico" : 3
  "Esqueleto" : 8
  "Placeholder" : 5
```

| Crate | Função | Estado |
|---|---|---|
| `pid-dxf` | Leitura de DXF ASCII (LINE, CIRCLE, INSERT, ATTRIB, TEXT) | 🟡 Parser básico, 7 testes ainda não executados |
| `pid-pdf` | Entrada de PDF: classificador de páginas e geometria de caminhos; extração via PDFium atrás da feature `pdfium` | 🟡 Núcleo com 15 testes ainda não executados; backend PDFium não compilado; sem OCR |
| `hmi-export-jointjs` | Exportador JSON `{"cells": [...]}` para JointJS | 🟡 Implementado, 9 testes ainda não executados; não carregado em um JointJS real |
| `pid-isa` | Parser e validação de tags ISA-5.1 | 🟠 Esqueleto |
| `pid-geom` | Geometria 2D e índice espacial | 🟠 Esqueleto, sem R-tree real |
| `pid-symbols` | Dicionário e reconhecimento de símbolos | 🟠 Esqueleto |
| `pid-assoc` | Associação tag e símbolo | 🟠 Esqueleto |
| `pid-graph` | Grafo de conectividade (petgraph) | 🟠 Esqueleto |
| `pid-model` | Modelo intermediário | 🟠 Esqueleto |
| `hmi-core` | Trait `Exporter`, mapeamentos, bindings | 🟠 Esqueleto |
| `pid-report` | Relatório de conferência e rastreabilidade | 🟠 Esqueleto |
| demais `hmi-export-*` | Exportadores SVG, Rapid SCADA e PI Vision | 🔴 Placeholders (strings fixas) |
| `pid-cli` | Comandos `parse`, `convert`, `report` | 🔴 Apenas `println!` |
| `pid-gui` | Revisão humana (egui/eframe) | 🔴 Placeholder |

## 🚀 Como compilar e testar

O workspace está na subpasta `pid2hmi/`:

```bash
git clone https://github.com/celloweb-ai/pid2hmi.git
cd pid2hmi/pid2hmi
cargo build
cargo test -p pid-dxf
```

Ainda não validado: é provável que a primeira compilação exponha erros de dependências e de tipos entre crates.

## 💡 Exemplos de uso

> Os exemplos abaixo foram escritos a partir do código-fonte atual e **ainda não foram executados**. Os comandos partem de `pid2hmi/pid2hmi` (a pasta do workspace).

### 1. Linha de comando (`pid-cli`)

A CLI já reconhece três subcomandos, mas hoje apenas imprime os argumentos recebidos. Ela ainda não lê o DXF nem grava arquivos.

```bash
# DXF -> modelo intermediário
cargo run -p pid-cli -- parse --input ../exemplo_fpso/PID_FPSO_Topsides.dxf --output ../out/model.json

# DXF -> tela (alvo padrão: pivision)
cargo run -p pid-cli -- convert -i ../exemplo_fpso/PID_FPSO_Topsides.dxf -o ../out/tela.svg

# modelo -> relatório de conferência
cargo run -p pid-cli -- report --model ../out/model.json --output ../out/relatorio.csv
```

Saída esperada do primeiro comando, conforme o código atual:

```
Parse: ../exemplo_fpso/PID_FPSO_Topsides.dxf -> ../out/model.json
```

| Subcomando | Opções | Estado |
|---|---|---|
| `parse` | `-i/--input`, `-o/--output` | 🔴 Apenas imprime os argumentos |
| `convert` | `-i/--input`, `-o/--output`, `-t/--target` (padrão `pivision`) | 🔴 Apenas imprime; os valores aceitos em `--target` ainda não foram definidos |
| `report` | `-m/--model`, `-o/--output` | 🔴 Apenas imprime os argumentos |

### 2. Biblioteca `pid-dxf` em Rust

A leitura do DXF ASCII já existe como biblioteca. No `Cargo.toml` do seu crate, aponte para o caminho local (ajuste conforme a sua pasta):

```toml
[dependencies]
pid-dxf = { path = "pid2hmi/crates/pid-dxf" }
```

Exemplo que lê o DXF sintético, lista os blocos inseridos e as entidades da camada de processo:

```rust
use pid_dxf::parse_dxf;

fn main() {
    let conteudo = std::fs::read_to_string("exemplo_fpso/PID_FPSO_Topsides.dxf")
        .expect("não foi possível ler o DXF");
    let desenho = parse_dxf(&conteudo).expect("DXF inválido");

    println!("{} entidades lidas", desenho.entities.len());

    for ins in desenho.insert_entities() {
        println!("bloco {:?} na camada {} (handle {})", ins.block_name, ins.layer, ins.handle);
    }

    for linha in desenho.entities_by_layer("PROCESS") {
        println!("{} na camada PROCESS", linha.r#type);
    }
}
```

API usada: `parse_dxf(&str) -> Result<Drawing>`, `Drawing::entities`, `entities_by_type`, `entities_by_layer` e `insert_entities`. O parser cobre `LINE`, `CIRCLE`, `INSERT`, `ATTRIB`, `TEXT` e `MTEXT`; as demais entidades são ignoradas.

### 3. Testes do parser

```bash
cargo test -p pid-dxf -- --nocapture
```

São 7 testes. Quatro usam um DXF mínimo embutido no código e conferem: número de entidades por tipo, coordenadas de uma `LINE` na camada `PROCESS`, centro e raio de um `CIRCLE` em `INSTRUMENTS` e o nome do bloco de um `INSERT` (`FT-101`). Os outros três são de regressão: DXF truncado sem `EOF`, entidades consecutivas sem pares entre elas e conteúdo vazio.

### 4. Exportador JointJS (`hmi-export-jointjs`)

O exportador gera `{"cells": [...]}` com um círculo `standard.Circle` por instrumento. Ele foi escrito, mas **não foi compilado, testado nem carregado em um JointJS real**. O exemplo `dump.rs` imprime o JSON de três instrumentos fictícios (FT-101, FIC-201 e PT-102):

```bash
cargo test -p hmi-export-jointjs
cargo run -p hmi-export-jointjs --example dump > saida.json
```

Convenções: as coordenadas do modelo são o centro do símbolo, o eixo Y é invertido e tags duplicadas geram erro. O modelo ainda não guarda símbolo, confiança nem origem no arquivo, então o JSON não os traz.

## 📂 Estrutura do repositório

```
.
├── pid2hmi/                     Workspace Cargo (16 crates)
│   ├── Cargo.toml
│   └── crates/
├── integracao/                  Ponte com o projeto pi-vision-display-extractor
├── exemplo_fpso/                DXF sintético e configurações de exemplo
├── docs/                        Referências técnicas e imagens do README
├── .github/workflows/           ci.yml, generate-pdfs.yml
├── LICENSE
├── Especificacao_PID2HMI_v0.1.pdf
└── Relatorio_Conferencia_Tags_PID.pdf
```

## 🧪 Exemplo FPSO

`exemplo_fpso/PID_FPSO_Topsides.dxf` é **sintético** (FT-101, FIC-201 e uma linha de processo), criado só para testes. Para usar um DXF real, substitua o arquivo e ajuste `exemplo_fpso/config/isa51_symbols.yaml` à legenda do projeto.

## 📏 Regras ISA-5.1 adotadas

- A função do instrumento vem das letras da tag (FT, FIC etc.).
- Barras no círculo indicam localização/montagem, não função.
- Losango e triângulo não têm significado fixo na norma.
- A legenda do projeto prevalece sobre o dicionário genérico.

## ⚠️ Limitações conhecidas

- O CI roda de `.github/workflows/ci.yml` (com `working-directory: pid2hmi`), mas a primeira execução ainda não foi verificada e deve falhar até o workspace compilar.
- `dxf-tools-rs` e `acadrust` foram removidas do workspace: o `pid-dxf` usa parser próprio. A dependência opcional `pdfium-render` 0.9 (feature `pdfium`) não teve versão nem API verificadas, e o backend PDFium não foi compilado.
- PDF: objetos de formulário (blocos achatados) não são percorridos, curvas que não são círculos são descartadas, e não há OCR nem detecção de símbolos para PDF escaneado.
- Sem DXF binário, sem DWG e sem resolução real de blocos aninhados.
- Só o JointJS tem exportação implementada (não compilada nem carregada em um JointJS real); as demais plataformas são placeholders.

## 🗺️ Roadmap

- [x] Estrutura do workspace com 16 crates
- [x] Leitor de DXF ASCII básico
- [x] Esqueleto do `pid-pdf` (classificador de páginas e geometria de caminhos)
- [ ] Compilar o workspace e corrigir erros
- [ ] CI verde na aba Actions
- [ ] Compilar e testar o backend PDFium (feature `pdfium`)
- [ ] `pid-cli parse`: DXF → `pid-isa` → `pid-model`
- [ ] Associação tag e símbolo por proximidade
- [ ] PDF escaneado: OCR e detecção de símbolos
- [ ] Primeiro exportador real (SVG)
- [ ] Validar o exportador JointJS (escrito, ainda não compilado)
- [ ] Painel de revisão humana
- [ ] Exportadores PI Vision e Rapid SCADA

## 📚 Documentação

- [Especificação v0.1](Especificacao_PID2HMI_v0.1.pdf)
- [Relatório de conferência (exemplo ilustrativo)](Relatorio_Conferencia_Tags_PID.pdf)
- [Documentação dos módulos](pid2hmi/MODULES.md)
- [Símbolos de HMI × ISA-5.1 (referência não validada)](docs/simbolos-hmi-isa-5-1.md)
- [Dicionário de símbolos em YAML (candidato, a verificar)](docs/simbolos_hmi_isa51.yaml)
- [Gerador dos mockups das telas](docs/img/gerar_telas.py)
- [Script que gera e commita os SVGs das telas](docs/img/publicar_telas.py)

## 📄 Licença

Distribuído sob a licença [MIT](LICENSE).
