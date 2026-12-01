# PID2HMI

Conversor de P&ID em DXF (simbologia ISA-5.1) para telas de SDCD/SCADA, escrito em Rust.

> **Status: protótipo em fase inicial (v0.1).** A arquitetura e os módulos estão definidos, mas apenas o leitor de DXF (`pid-dxf`) tem lógica real. Nada foi compilado ou testado em Rust até o momento. Não use em projetos operacionais.

## Objetivo

Converter P&IDs vetoriais em um modelo intermediário rastreável (tag, símbolo, confiança, origem no DXF) e, a partir dele, gerar telas para:

- AVEVA PI Vision (SVG com `data-tag`)
- Rapid SCADA (`.mim`)
- JointJS (JSON)
- SVG genérico

Fora do escopo da v1: DWG, PDF raster/OCR, lógica de controle, alarmes e SIF.

## Pipeline previsto

```
DXF -> geometria -> reconhecimento ISA-5.1 -> associação tag/símbolo
    -> modelo intermediário -> grafo de conectividade
    -> exportadores (SVG / .mim / JointJS / PI Vision) + relatório de conferência
```

## Estado dos módulos

| Crate | Função | Estado |
|---|---|---|
| `pid-dxf` | Leitura de DXF ASCII (LINE, CIRCLE, INSERT, ATTRIB, TEXT) | Parser básico com 4 testes, ainda não executados |
| `pid-isa` | Parser e validação de tags ISA-5.1 | Esqueleto |
| `pid-geom` | Geometria 2D e índice espacial | Esqueleto (sem R-tree real) |
| `pid-symbols` | Dicionário e reconhecimento de símbolos | Esqueleto |
| `pid-assoc` | Associação tag-símbolo | Esqueleto |
| `pid-graph` | Grafo de conectividade (petgraph) | Esqueleto |
| `pid-model` | Modelo intermediário | Esqueleto |
| `hmi-core` | Trait `Exporter`, mapeamentos, bindings | Esqueleto |
| `hmi-export-*` | Exportadores SVG, Rapid SCADA, JointJS, PI Vision | Placeholders (retornam strings fixas) |
| `pid-report` | Relatório de conferência e rastreabilidade | Esqueleto |
| `pid-cli` | Comandos `parse`, `convert`, `report` | Apenas `println!`, não chama as demais crates |
| `pid-gui` | Revisão humana (egui/eframe) | Placeholder |

## Estrutura do repositório

```
.
├── pid2hmi/                     Workspace Cargo (15 crates)
│   ├── Cargo.toml
│   └── crates/
├── integracao/                  Ponte com o projeto pi-vision-display-extractor
├── exemplo_fpso/                DXF sintético e configurações de exemplo
├── .github/workflows/           ci.yml, generate-pdfs.yml
├── Especificacao_PID2HMI_v0.1.pdf
└── Relatorio_Conferencia_Tags_PID.pdf
```

## Como compilar e testar

O workspace está na subpasta `pid2hmi/`:

```bash
git clone https://github.com/celloweb-ai/pid2hmi.git
cd pid2hmi/pid2hmi
cargo build
cargo test -p pid-dxf
```

Ainda não validado: é provável que a primeira compilação exponha erros de dependências e de tipos entre crates. Corrija-os antes de avançar.

## Exemplo FPSO

`exemplo_fpso/PID_FPSO_Topsides.dxf` é um arquivo **sintético** (FT-101, FIC-201, uma linha de processo), criado apenas para testes. Não é um desenho operacional real. Para usar um DXF real, substitua o arquivo e ajuste `exemplo_fpso/config/isa51_symbols.yaml` à legenda do projeto.

## Regras ISA-5.1 adotadas

- A função do instrumento vem das letras da tag (FT, FIC etc.).
- Barras no círculo indicam localização/montagem, não função.
- Losango e triângulo não têm significado fixo na norma.
- A legenda do projeto prevalece sobre o dicionário genérico.

## Limitações conhecidas

- O CI roda a partir de `.github/workflows/ci.yml` na raiz (com `working-directory: pid2hmi`), mas o resultado da primeira execução ainda não foi verificado e deve falhar até o workspace compilar.
- O `Cargo.toml` do workspace lista dependências (`dxf-tools-rs`, `acadrust` etc.) cujas versões e APIs não foram verificadas.
- Sem DXF binário, sem DWG, sem resolução real de blocos aninhados.
- Não há exportação real para nenhuma plataforma alvo.

## Próximos passos sugeridos

1. Compilar o workspace e corrigir erros.
2. Conferir o resultado do CI na aba Actions e corrigir as falhas de build.
3. Conectar `pid-dxf` -> `pid-isa` -> `pid-model` no `pid-cli parse`.
4. Implementar associação tag-símbolo por proximidade.
5. Implementar o primeiro exportador real (SVG).

## Documentação

- [Especificação v0.1](Especificacao_PID2HMI_v0.1.pdf)
- [Relatório de conferência (exemplo ilustrativo)](Relatorio_Conferencia_Tags_PID.pdf)
- [Documentação dos módulos](pid2hmi/MODULES.md)
