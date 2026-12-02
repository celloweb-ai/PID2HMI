<div align="center">

<img src="docs/img/fpso-logo.svg" alt="FPSO" width="420">

# P&Id2HMI

**Do P&ID em DXF às telas de SDCD/SCADA, com rastreabilidade de ponta a ponta.**

![Rust](https://img.shields.io/badge/Rust-edition%202021-orange?logo=rust&logoColor=white)
![Status](https://img.shields.io/badge/status-prot%C3%B3tipo%20v0.1-yellow)
![Referência](https://img.shields.io/badge/refer%C3%AAncia-ISA--5.1-blue)
![Desktop](https://img.shields.io/badge/desktop-Iced-blue)
[![Licença: MIT](https://img.shields.io/badge/licen%C3%A7a-MIT-green)](LICENSE)
[![CI](https://github.com/celloweb-ai/pid2hmi/actions/workflows/ci.yml/badge.svg)](https://github.com/celloweb-ai/pid2hmi/actions/workflows/ci.yml)

</div>

> ⚠️ Protótipo em desenvolvimento. Há código para parser DXF, extração e normalização de tags, modelos nativos, CLI, exportadores experimentais e o novo desktop Iced. A compilação e os testes Rust não foram executados nesta entrega. As telas abaixo são mockups ilustrativos, não capturas de execução. Não use em projetos operacionais sem validação independente.

Esta revisão preserva a apresentação do README original e incorpora as entregas Iced e a reorganização dos arquivos. O badge de CI não representa validação do app desktop, que possui workspace independente. As referências ISA não significam certificação de conformidade.

## 🎯 Objetivo

Converter P&IDs em DXF (simbologia ISA-5.1) e em PDF (vetorial e, no futuro, escaneado) em um modelo intermediário rastreável (tag, símbolo, confiança, origem no arquivo) e gerar a partir dele:

| | Destino | Formato |
|---|---|---|
| 📊 | AVEVA PI Vision | SVG com `data-tag` |
| 🖥️ | Rapid SCADA | `.mim` |
| 🧩 | JointJS | JSON |
| 🖼️ | SVG genérico | SVG |
| 📋 | Relatório de conferência | CSV / XLSX / PDF |

Os destinos e formatos da tabela são objetivos do projeto, não uma afirmação de exportação validada. O app Iced atual salva somente o seu DTO em JSON; os exportadores nativos ainda não estão conectados ao desktop.

Fora do escopo da v1: DWG, lógica de controle, alarmes e SIF. Entrada por PDF vetorial está em desenvolvimento (`pid-pdf`, ainda não compilado). PDF escaneado (OCR e detecção de símbolos) está planejado e ainda não tem código.

## 🖼️ Como deve ficar

### 1. Entrada: P&ID em DXF

<img src="docs/img/pid-entrada.svg" alt="P&ID de entrada (ilustração)" width="100%">

### 2. Saída: tela para PI Vision (mockup)

<img src="docs/img/hmi-pivision-mockup.svg" alt="Mockup da tela HMI" width="100%">

### 3. Revisão humana antes de exportar (mockup)

<img src="docs/img/revisao-humana-mockup.svg" alt="Mockup do painel de revisão" width="100%">

> Valores como 128,4 m³/h e as confianças 0,52 e 0,31 são fictícios. As ilustrações históricas não são saídas do programa. Há exemplos sintéticos distintos na pasta `exemplo_fpso/` e em `pid2hmi/apps/pid-iced/examples/`; eles não devem ser confundidos com as imagens de referência.

## 🧭 Telas do app (proposta de UX)

> A tabela abaixo preserva a proposta de UX original. Ela descreve a direção de evolução, não os recursos completos do app atual. O novo desktop utiliza Iced; o `pid-gui` em egui/eframe permanece como legado. Os SVGs históricos estão em `docs/img/`, e a nova coleção PNG está em `docs/examples/iced/`. Ambos usam dados fictícios.

| Tela | Função | Destaques |
|---|---|---|
| 1. Importar | Receber DXF e PDF e classificar cada página | Tipo detectado (DXF, PDF vetorial, PDF raster); páginas raster vão para revisão obrigatória |
| 2. Revisar | Conferir extrações com a fonte ao lado | Lista ordenada por confiança; motivo da sugestão; aceitar, corrigir ou rejeitar por atalho |
| 3. Mapear símbolos | Definir o que cada símbolo significa | Legenda do projeto prevalece; itens "a verificar" ficam fora da exportação |
| 4. Exportar | Escolher destinos e validar antes de gerar | Lista de verificação com bloqueios e avisos; pré-visualização cinza com cor só para anormal |
| 5. Relatório | Cobertura e rastreabilidade | Tag, símbolo, origem (página e posição), decisão e revisor |

Princípios de design pretendidos (não constituem auditoria da implementação):

- Cinza para o estado normal e cor apenas para atenção, inspirado no ISA-101 (não validado contra o texto da norma).
- Cor nunca sozinha: cada estado combina cor, ícone e texto.
- Revisão guiada por confiança, com o motivo de cada sugestão visível.
- Rastreabilidade em toda decisão: página, posição e revisor.
- Acessibilidade, contraste, navegação por teclado e uso de cor exigem validação na aplicação em execução.

Para gerar os SVGs na pasta `docs/img`:

```bash
python docs/img/gerar_telas.py                    # gera os mockups SVG históricos
python docs/img/publicar_telas.py --dry-run       # gera e valida, sem tocar no Git
python docs/img/publicar_telas.py                 # gera, valida e faz commit só dos SVGs
```

## Interface desktop Iced

O app está em `pid2hmi/apps/pid-iced/`, com workspace independente e dependências locais de `pid-dxf` e `pid-isa`. Ele substitui a proposta anterior em Leptos, sem remover a GUI egui/eframe legada.

### Recursos presentes em código

- Interface en-US/pt-BR e temas light/dark.
- Diálogos nativos e processamento local, sem servidor de upload.
- Extração de tags candidatas de texto DXF e deduplicação por código normalizado.
- Identificação da primeira origem retida: camada, handle e coordenadas.
- Revisão por instrumento: pendente, aceito e rejeitado.
- Registro HMI CSV e catálogo JSON de unidades.
- Prévia confirmável de importação e mapeamento.
- Expansão opcional de múltiplos pares função/unidade.
- Salvamento do DTO desktop em JSON, com opção de somente aceitos.

Esses recursos estão implementados em fonte, mas ainda não foram compilados ou executados nesta entrega.

### Situação das telas

| Tela | Situação |
|---|---|
| Visão geral | Resumo do projeto e contadores |
| Projetos | Nome do projeto em memória; sem restauração persistente |
| Importar | Seleção e parsing DXF local |
| Revisão | Lista e decisões por instrumento; sem canvas de origem |
| Registro HMI | Importação e consulta de CSV |
| Unidades | Consulta e substituição do catálogo JSON; sem editor visual |
| Símbolos | Tela informativa; integração pendente |
| Mapeamento | Prévia dos pares explícitos função/unidade |
| Prévia | Tabela; canvas gráfico e zoom pendentes |
| Exportar | JSON próprio; exportadores HMI não conectados |
| Qualidade | Contadores; não é validação semântica ISA |
| Atividade | Eventos em memória; sem auditoria persistente |
| Configurações e ajuda | Idioma e tema por sessão; sem persistência |

### Novos exemplos visuais — PNG lossless

As imagens seguintes foram desenhadas por Python/Pillow. Não são capturas de execução do Iced. Canvas, biblioteca visual de símbolos e alguns controles desenhados permanecem propostas de design.

#### Revisão em português — tema claro

![Mockup da revisão em português, tema claro](docs/examples/iced/png/pt-BR/light/review.png)

#### Revisão em português — tema escuro

![Mockup da revisão em português, tema escuro](docs/examples/iced/png/pt-BR/dark/review.png)

#### Índice das 13 telas

![Índice dos 13 mockups em inglês, tema claro](docs/examples/iced/contact-sheet.png)

São 52 PNGs lossless em RGB, com 1440 × 960 pixels: 13 telas × dois idiomas × dois temas. Os dados são sintéticos e não são exportações do exemplo DXF/CSV usado para exercitar o parser. O manifesto registra os hashes SHA-256 das imagens entregues.

[Documentação e manifesto dos exemplos visuais](docs/examples/iced/README.md)

Para regenerar os PNGs, a partir da raiz do repositório:

```sh
python -m pip install pillow matplotlib
python docs/examples/iced/generate_mockups.py
```

A galeria nativa `pid-iced-gallery` foi entregue em pacote separado, mas seu código não foi incluído na reorganização confirmada do repositório. Os PNGs podem ser visualizados diretamente no GitHub.

## Registro HMI e catálogo de unidades

### Registro CSV do desktop

```csv
tag_no_norm,function_tag_norm,unit_canonical,description,status
PIT-9001-41,PI-9001-41,bar g,Exemplo sintético,Ativo
PIT-9001-41,PK-9001-41,bar/min,Exemplo sintético,Ativo
```

- Somente registros ativos são aplicados; futuros e tachados ficam visíveis, mas excluídos do enriquecimento.
- Pares função/unidade idênticos são deduplicados na consulta.
- Múltiplos pares distintos exigem expansão explícita.
- Vínculos preenchidos são preservados; vínculos novos retornam à revisão pendente.
- Função HMI e unidade não são inferidas automaticamente da geometria ou de uma heurística de nomes.

O desktop utiliza DTOs próprios e ainda não chama diretamente o `TagRegistry` nativo. O carregamento CSV do desktop admite até 10.000 registros e arquivos de até 2 MB; são salvaguardas, não resultados de benchmark.

### Catálogo de unidades

O catálogo inicial é ilustrativo. Seus aliases normalizam rótulos, não valores. A correspondência é sensível a caixa e remove espaços nas extremidades da entrada.

- `bar` e `barg` são distintos.
- Unidade vazia significa não especificada, não adimensional.
- Não há conversão numérica nem validação de equivalência dimensional.
- Substituir o catálogo limpa o registro carregado, sem revalidar vínculos existentes no projeto.

Registro, catálogo e histórico não entram no JSON salvo: preserve os arquivos de origem separadamente. O DTO desktop não é automaticamente compatível com o `PidModel` da CLI nem com o JSON Leptos anterior. Não há migração automática ou restauração JSON implementada no app.

## 🔄 Pipeline previsto

O diagrama a seguir preserva a arquitetura pretendida do projeto. PDF, associação visual, conectividade e exportação de destino ainda não formam um fluxo ponta a ponta validado no desktop.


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

Visão histórica simplificada dos módulos nativos; não é um grafo completo de dependências atualizado. O novo app Iced depende diretamente de `pid-dxf` e `pid-isa`, fora do workspace nativo:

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

O workspace nativo mantém 16 crates. A classificação e o gráfico de maturidade antigos foram substituídos abaixo para não apresentar contagens desatualizadas como uma auditoria atual.

| Componente | Função | Estado documentado |
|---|---|---|
| `pid-dxf` | Parser DXF ASCII e texto de TEXT/MTEXT/ATTRIB | Implementação existente; testes não executados nesta entrega |
| `pid-pdf` | Entrada PDF e geometria vetorial | Em desenvolvimento; backend e integração pendentes de validação |
| `hmi-export-jointjs` | Exportação JSON JointJS | Código existente, sem validação em destino real nesta entrega |
| `pid-isa` | Parsing, normalização e busca de tags; registro HMI nativo | Implementação existente, sem certificação semântica ISA |
| `pid-geom` | Geometria 2D | Em desenvolvimento |
| `pid-symbols` | Catálogo de símbolos | Em desenvolvimento |
| `pid-assoc` | Associação tag/símbolo | Em desenvolvimento; não integrada ao canvas desktop |
| `pid-graph` | Conectividade | Em desenvolvimento |
| `pid-model` | Modelo intermediário nativo | Distinto do DTO desktop |
| `hmi-core` | Contratos de exportação e vínculos | Integração desktop pendente |
| `pid-report` | Conferência e métricas | A CLI grava resumo textual básico |
| Demais `hmi-export-*` | SVG, Rapid SCADA e PI Vision | Experimentais; não conectados ao desktop nem validados nos destinos nesta entrega |
| `pid-cli` | Comandos parse, convert e report | Leitura e gravação implementadas em fonte, não apenas println |
| `pid-gui` | GUI egui/eframe legada | Preservada, distinta do desktop Iced |
| `apps/pid-iced` | Revisão desktop Iced | Workspace isolado; build e testes pendentes |

Não há contagem de testes aprovados nesta revisão. Código e exemplos disponíveis não significam execução bem-sucedida.

## 🚀 Como compilar e testar

### Obter o repositório

```sh
git clone https://github.com/celloweb-ai/pid2hmi.git
cd pid2hmi
```

A pasta atual é a raiz do repositório. Execute os blocos seguintes a partir dessa raiz, separadamente.

### Desktop Iced

```sh
cd pid2hmi/apps/pid-iced
cargo fmt --all
cargo test --bin pid-iced
cargo run --release
```

O app declara Iced 0.14 e rfd 0.15. São necessários toolchain Rust compatível com as dependências resolvidas e requisitos nativos do SO para janela, renderização e diálogos. Ainda não há lockfile validado nesta entrega; gere e versione o `Cargo.lock` após validar a resolução e a compilação.

### Workspace nativo

Em outro terminal, a partir da raiz do repositório:

```sh
cd pid2hmi
cargo build
cargo test -p pid-dxf -p pid-isa
```

Os comandos são instruções de validação, não resultados de execução. A compilação pode expor incompatibilidades de tipos e dependências. O CI do workspace nativo não inclui automaticamente o workspace isolado do desktop.

## 💡 Exemplos de uso

> Os exemplos abaixo foram escritos a partir do código-fonte atual e **ainda não foram executados**. Os comandos partem de `pid2hmi/pid2hmi` (a pasta do workspace).

### 1. Linha de comando (`pid-cli`)

A CLI contém leitura de DXF, busca de tags em texto e gravação de arquivos. A descrição antiga de que ela apenas imprimia argumentos ficou desatualizada. O adaptador cria candidatas pendentes, sem inferir função HMI ou unidade e sem usar nomes de INSERT como tags.

No workspace nativo, crie a pasta de saída e execute:

```sh
mkdir -p ../out

# DXF -> modelo intermediário nativo
cargo run -p pid-cli -- parse --input ../exemplo_fpso/PID_FPSO_Topsides.dxf --output ../out/model.json

# Conversão experimental; não validada na plataforma de destino
cargo run -p pid-cli -- convert -i ../exemplo_fpso/PID_FPSO_Topsides.dxf -o ../out/jointjs.json -t jointjs

# Modelo -> resumo textual básico, não CSV/XLSX/PDF
cargo run -p pid-cli -- report --model ../out/model.json --output ../out/relatorio.txt
```

| Subcomando | Opções | Implementação em fonte |
|---|---|---|
| `parse` | `-i/--input`, `-o/--output` | Lê DXF, extrai tags e grava `PidModel` JSON |
| `convert` | `-i/--input`, `-o/--output`, `-t/--target` | Seleciona exportador e grava o resultado; alvos jointjs, svg, rapidscada e pivision; padrão pivision |
| `report` | `-m/--model`, `-o/--output` | Lê o modelo e grava resumo textual com totais/cobertura |

Esses comandos não foram executados nesta entrega. Reconhecer um destino não significa que o formato foi validado, importado ou comissionado nessa plataforma. O carregamento CLI usa UTF-8 com substituição, diferentemente da validação estrita do desktop; não assuma os mesmos limites e salvaguardas nos dois fluxos.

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

O parser possui testes de entidades, geometria e casos de regressão. Há também testes fornecidos para extração de tags e para o domínio desktop. Esta revisão não apresenta uma contagem atualizada nem resultados: os testes Rust não foram executados nesta entrega.

### 4. Exportador JointJS (`hmi-export-jointjs`)

O exportador gera `{"cells": [...]}` com um círculo `standard.Circle` por instrumento. Ele foi escrito, mas **não foi compilado, testado nem carregado em um JointJS real**. O exemplo `dump.rs` imprime o JSON de três instrumentos fictícios (FT-101, FIC-201 e PT-102):

```bash
cargo test -p hmi-export-jointjs
cargo run -p hmi-export-jointjs --example dump > saida.json
```

As convenções e os campos de saída do exportador devem ser conferidos no código atual e validados no JointJS. O modelo nativo evoluiu desde o texto original; não se mantém aqui a afirmação antiga de ausência de símbolo, confiança ou origem. O DTO do desktop é separado e seu salvamento JSON não chama esse exportador.

### 5. Revisão no app Iced

Use os arquivos de `pid2hmi/apps/pid-iced/examples/`:

1. Importe `minimal.dxf` e confirme a substituição do projeto.
2. Carregue `registry.csv` na tela de registro HMI.
3. Consulte o vínculo único de FIT, os múltiplos pares de PIT e a linha futura de LIT, excluída da aplicação.
4. Se necessário, habilite a expansão explícita de múltiplos pares.
5. Prepare e confirme a prévia; revise os registros resultantes.
6. Salve o JSON. Por padrão, somente registros aceitos são exportados.

[Instruções e limitações do desktop](pid2hmi/apps/pid-iced/README.md)

## 📂 Estrutura do repositório

```text
.
├── README.md
├── LICENSE
├── pid2hmi/
│   ├── Cargo.toml                  workspace nativo, 16 crates
│   ├── MODULES.md
│   ├── crates/
│   ├── tests/
│   └── apps/pid-iced/              workspace desktop independente
│       ├── Cargo.toml
│       ├── README.md
│       ├── src/
│       └── examples/
├── integracao/                     ponte com outros projetos
├── exemplo_fpso/                   DXF e configurações sintéticas
├── docs/
│   ├── img/                        apresentação original e scripts SVG
│   ├── examples/iced/              PNGs, manifesto e gerador
│   └── archive/root-upload/        arquivo download preservado
├── .github/workflows/
├── Especificacao_PID2HMI_v0.1.pdf
└── Relatorio_Conferencia_Tags_PID.pdf
```

A raiz não contém workspace Cargo. A reorganização preservou o workspace nativo, os crates e a GUI egui legada. Os 52 PNGs enviados incorretamente à raiz foram classificados pelos hashes SHA-256 do manifesto, sem deduzir idioma/tema pelos sufixos dos uploads. O arquivo `download`, ainda não identificado, foi arquivado sem execução.

## 🧪 Exemplo FPSO

`exemplo_fpso/PID_FPSO_Topsides.dxf` é **sintético** (FT-101, FIC-201 e uma linha de processo), criado só para testes. Para usar um DXF real, substitua o arquivo e ajuste `exemplo_fpso/config/isa51_symbols.yaml` à legenda do projeto.

## 📏 Regras ISA-5.1 adotadas

A interpretação de tags e símbolos é orientada pela legenda e pelas convenções do projeto. A identificação sintática de uma tag não comprova sua validade semântica, e a função HMI do registro é um vínculo explícito, não apenas uma conclusão a partir das letras da tag.

- A legenda do projeto prevalece sobre o dicionário genérico.
- Símbolo, função, localização e montagem devem ser conferidos separadamente durante a revisão de engenharia.
- O catálogo de símbolos e as referências ISA deste repositório são candidatos de implementação, não referências normativas certificadas.
- Não há certificação ISA-5.1/ISA-101 nem auditoria de acessibilidade concluída nesta entrega.

## ⚠️ Limitações conhecidas

- Compilação, testes Rust e execução do app Iced pendentes nesta entrega; sem afirmação de CI verde. O workflow de migração reorganiza arquivos, não valida o build.
- Desktop: DXF ASCII UTF-8 até 2 MB e 2.000 tags únicas; rejeita binário, NUL e seção BLOCKS, mesmo vazia. Sem resolução de transformações de instâncias/blocos aninhados.
- Fonte desktop limitada à primeira ocorrência retida por tag: camada, handle e posição; sem todas as ocorrências, spans, revisor autenticado ou auditoria persistente.
- PDF, OCR e DWG não integrados ao desktop; o backend PDFium do workspace nativo ainda exige validação separada.
- Parsing/enriquecimento no thread de UI; sem worker, benchmark ou tabelas virtualizadas. Os limites são salvaguardas, não garantias medidas de desempenho ou alocação.
- Canvas, zoom e editor de símbolos pendentes; prévia atual em tabela.
- Um projeto em memória, sem restauração JSON, undo ou preferências persistentes.
- Exportadores de destino não conectados ao desktop, nem comissionados nas plataformas nesta entrega.
- Sem conexão com planta, controle ao vivo ou autenticação.
- Integridade dos ZIPs, PNGs e arquivos movidos não substitui testes funcionais, auditoria de acessibilidade ou validação de engenharia.

## 🗺️ Roadmap

Itens marcados indicam código ou artefatos disponíveis, não aprovação em testes.

- [x] Estrutura do workspace nativo com 16 crates
- [x] Leitor de DXF ASCII e extração de texto de entidades
- [x] Busca e normalização de tags com `pid-isa`
- [x] Fonte de `pid-cli parse`: DXF → `pid-isa` → `pid-model`
- [x] Núcleo inicial do `pid-pdf`
- [x] Fonte do desktop Iced com revisão e mapeamento explícito
- [x] Registro HMI CSV e catálogo JSON no desktop
- [x] Exemplos visuais lossless organizados por idioma e tema
- [ ] Compilar os workspaces, corrigir incompatibilidades e executar os testes
- [ ] Validar o CI e incluir o workspace Iced na automação
- [ ] Gerar e versionar lockfile validado do desktop
- [ ] Integrar o `TagRegistry` nativo e ampliar os testes de mapeamento
- [ ] Implementar restore JSON, persistência de preferências e undo
- [ ] Implementar canvas e revisão visual vinculada à origem
- [ ] Validar associação tag/símbolo e conectividade ponta a ponta
- [ ] Compilar e testar o backend PDFium; avaliar PDF/OCR no desktop
- [ ] Validar exportadores em JointJS, PI Vision, Rapid SCADA e SVG
- [ ] Conectar os exportadores de destino ao desktop
- [ ] Registrar capturas reais com commit, sistema operacional e escala

## 📚 Documentação

- [App Iced: instalação, dados e limitações](pid2hmi/apps/pid-iced/README.md)
- [Exemplos visuais Iced e manifesto](docs/examples/iced/README.md)
- [Gerador dos mockups PNG Iced](docs/examples/iced/generate_mockups.py)
- [Especificação v0.1](Especificacao_PID2HMI_v0.1.pdf)
- [Relatório de conferência (exemplo ilustrativo)](Relatorio_Conferencia_Tags_PID.pdf)
- [Documentação dos módulos — histórica, sujeita a revisão](pid2hmi/MODULES.md)
- [Símbolos de HMI × ISA-5.1 (referência não validada)](docs/simbolos-hmi-isa-5-1.md)
- [Dicionário de símbolos em YAML (candidato, a verificar)](docs/simbolos_hmi_isa51.yaml)
- [Gerador dos mockups das telas](docs/img/gerar_telas.py)
- [Script que gera e commita os SVGs das telas](docs/img/publicar_telas.py)

## 📄 Licença

Distribuído sob a licença [MIT](LICENSE).
