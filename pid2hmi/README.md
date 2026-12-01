# PID2HMI

Conversor de P&ID DXF (ISA-5.1) para telas de SDCD/SCADA, em Rust.

## Visao Geral

O PID2HMI converte um P&ID vetorial (DXF) que siga a simbologia ISA-5.1 em um modelo intermediario de engenharia rastreavel e em telas de SDCD/SCADA para plataformas alvo (AVEVA PI Vision, Rapid SCADA, JointJS).

## Workspace Cargo (15 crates)

| Crate | Responsabilidade |
|---|---|
| `pid-dxf` | Leitura de DXF, resolucao de blocos, entidades e camadas |
| `pid-geom` | Geometria 2D, indice espacal R-tree |
| `pid-isa` | Parser e validacao de tags ISA-5.1 |
| `pid-symbols` | Dicionario de simbolos YAML, reconhecedor, confianca |
| `pid-assoc` | Associacao tag-simbolo |
| `pid-graph` | Grafo de conectividade (petgraph) |
| `pid-model` | Modelo intermediario de engenharia |
| `hmi-core` | Trait `Exporter`, mapeamento alvo, bindings |
| `hmi-export-svg` | Exportacao SVG generico |
| `hmi-export-rapidscada` | Exportacao `.mim` Rapid SCADA |
| `hmi-export-jointjs` | Exportacao JSON JointJS |
| `hmi-export-pivision` | Exportacao SVG PI Vision |
| `pid-report` | Relatorio de conferencia, rastreabilidade |
| `pid-cli` | CLI principal (`parse`, `convert`, `report`) |
| `pid-gui` | Revisao humana (egui/eframe) |

## Como usar

```bash
cargo build --release
cargo run -- parse --input pid.dxf --output model.json
cargo run -- convert --input model.json --output tela.svg --target pivision
cargo run -- report --model model.json --output relatorio.csv
```

## Estrutura do repositorio

```
pid2hmi/                Workspace Cargo
├── crates/             15 crates
├── .github/workflows/  CI (GitHub Actions)
├── Cargo.toml
└── README.md

Especificacao_PID2HMI_v0.1.pdf      Especificacao de software
Relatorio_Conferencia_Tags_PID.pdf  Relatorio de conferencia de tags (exemplo)
integracao/                         Integracao com pi-vision-display-extractor
exemplo_fpso/                       Exemplo com DXF de FPSO (sintetico)
```

## Notas importantes

- Todas as 15 crates foram criadas como placeholders/esqueleto. A integracao real de DXF, PDF, links JointJS e relatorio PDF ainda precisa ser implementada/verificada.
- O DXF do exemplo FPSO e sintetico, nao um arquivo operacional real.
- Para DXF reais, substitua o arquivo e ajuste `config/isa51_symbols.yaml` a legenda do projeto.

## Licenca

MIT
