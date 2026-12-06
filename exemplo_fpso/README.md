# Exemplo FPSO — Topsides

DXF sintetico de topsides de FPSO para testar o pipeline PID2HMI.

## Conteudo

- `PID_FPSO_Topsides.dxf` — DXF sintetico (nao operacional real)
- `config/isa51_symbols.yaml` — dicionario de simbolos ISA-5.1
- `executar.sh` — script de execucao do pipeline (gera saidas AVEVA PI Vision via `pid-cli`)

## Tags incluidas

- FT-101 (transmissor de vazao)
- FIC-201 (controlador de vazao)
- Valvula, bomba, linhas de processo e sinal

## Nota

Este DXF e sintetico, gerado para teste. Para usar com DXF real de FPSO, substitua o arquivo e ajuste os configs a legenda do projeto.
