# Exemplo FPSO — Topsides

DXF sintético mínimo de topsides de FPSO para testar o pipeline `pid-cli` do PID2HMI.

## Conteúdo

- `PID_FPSO_Topsides.dxf` — DXF sintético mínimo (não operacional real)
- `config/isa51_symbols.yaml` — referência documental de símbolos ISA-5.1 (não consumida diretamente pelo binário)
- `executar.sh` — script de execução do pipeline (gera saídas AVEVA PI Vision via `pid-cli`)

## Entidades incluídas no DXF

- `FT-101` (transmissor de vazão — círculo + texto na camada `INSTRUMENTS`)
- `FIC-201` (controlador indicador de vazão — círculo + texto na camada `INSTRUMENTS`)
- Linha de processo principal conectando a malha (camada `PROCESS`)

## Nota

Este DXF é sintético e mínimo, gerado apenas para testes de fumaça da CLI. Para um exemplo completo de P&ID com bomba, vaso, válvulas e múltiplos instrumentos, consulte [`../templates/pid_processo_modelo.dxf`](../templates/pid_processo_modelo.dxf) e [`../templates/modelo_sinotico_experion.json`](../templates/modelo_sinotico_experion.json).
