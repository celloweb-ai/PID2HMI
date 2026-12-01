# Documentacao dos Modulos — PID2HMI

## pid-dxf — Leitura de DXF

Responsavel por ler arquivos DXF (ASCII e binario), resolver blocos, entidades, camadas e atributos.

- `drawing`: representacao do desenho DXF
- `entity`: entidades DXF (LINE, CIRCLE, INSERT, ATTRIB, etc.)
- `block_resolver`: resolucao de blocos aninhados
- `error`: tipos de erro do parser DXF

## pid-geom — Geometria 2D

Fornece primitivas geometricas e indice espacial para consultas de proximidade.

- `point`: ponto 2D
- `segment`: segmento de reta
- `rtree`: indice espacial R-tree para consultas espaciais

## pid-isa — Tags ISA-5.1

Parser e validador de tags de instrumentacao conforme ISA-5.1.

- `tag`: estrutura da tag (letra da funcao, modificadores, numero)
- `tables`: tabelas de letras da ISA-5.1 (variavel medida, modificador, etc.)
- `validator`: validacao de tags conforme a norma

## pid-symbols — Dicionario de Simbolos

Carrega dicionario de simbolos ISA-5.1 a partir de YAML e reconhece simbolos no desenho.

- `dictionary`: carregamento do dicionario YAML
- `recognizer`: reconhecimento de simbolos por forma e posicao
- `confidence`: pontuacao de confianca do reconhecimento

## pid-assoc — Associacao Tag-Simbolo

Associa tags extraidas a simbolos identificados, com confianca e rastreabilidade.

- `associator`: algoritmo de associacao por proximidade e sobreposicao

## pid-graph — Grafo de Conectividade

Constrói grafo de conectividade do P&ID usando petgraph.

- `connectivity`: construcao do grafo e analise de conectividade

## pid-model — Modelo Intermediario

Modelo intermediario de engenharia que representa o P&ID de forma plataforma-agnostica.

- `instrument`: instrumentos e tags
- `model`: estrutura principal `PidModel`

## hmi-core — Nucleo HMI

Define o trait `Exporter` e mapeamentos para plataformas alvo.

- `exporter`: trait `Exporter` com metodos de exportacao
- `mapping`: mapeamento de alvos (PI Vision, Rapid SCADA, JointJS)
- `binding`: vinculacao de elementos a tags

## hmi-export-svg / rapidscada / jointjs / pivision

Exportadores concretos para cada plataforma alvo.

## pid-report — Relatorio de Conferencia

Gera relatorio de conferencia de tags e matriz de rastreabilidade.

- `report`: relatorio de conferencia (CSV, XLSX, PDF)
- `traceability`: matriz de rastreabilidade tag → simbolo → tela

## pid-cli — Interface de Linha de Comando

CLI com subcomandos `parse`, `convert`, `report`.

## pid-gui — Interface Grafica

Painel de revisao humana usando egui/eframe para validar associacoes antes da exportacao.

## Integracao com pi-vision-display-extractor

Pasta `integracao/`: ponte entre `PidModel` e o extrator de telas PI Vision existente.

## Exemplo FPSO

Pasta `exemplo_fpso/`: DXF sintetico de topsides de FPSO com configs e resultado esperado.
