# Modelos de Arquivos de Importação — PID2HMI

Esta pasta reúne **todos os arquivos-modelo oficiais** aceitos pelo **PID2HMI** (tanto no aplicativo desktop **Tauri** quanto na **CLI `pid-cli`**), 100% validados por testes automatizados e livres de dados proprietários.

Você pode abrir ou arrastar qualquer um destes arquivos diretamente na **Etapa 1 — Importar P&ID** do aplicativo desktop, ou usá-los como base para montar os arquivos da sua planta.

---

## Catálogo de Modelos Disponíveis

| Arquivo | Formato | Onde importar no PID2HMI | Finalidade |
| --- | --- | --- | --- |
| [`registro_hmi_modelo.csv`](./registro_hmi_modelo.csv) | CSV (UTF-8) | **Etapa 1** (arrastar/abrir) ou **Qualidade → Registro CSV** | Tabela de mapeamento `Tag P&ID → Function Tag HMI → Unidade Canônica → Status` |
| [`catalogo_unidades_modelo.json`](./catalogo_unidades_modelo.json) | JSON | **Etapa 1** (arrastar/abrir) ou **Qualidade → Unidades** | Catálogo canônico de unidades de engenharia e seus aliases de grafia (`bar ≠ barg`) |
| [`modelo_sinotico_experion.json`](./modelo_sinotico_experion.json) | JSON (`HmiModel`) | **Etapa 1** (arrastar/abrir) ou `pid-cli experion -i` | Modelo semântico completo de um sinótico **Honeywell Experion PKS 4K / AVEVA PI Vision** (`P-101A`) |
| [`base_tags_modelo.json`](./base_tags_modelo.json) | JSON (`TagDatabase`) | **Etapa 1** (arrastar/abrir) | Snapshot JSON completo da **Base de Tags** com descrições, unidades e limites `LL/L/H/HH` |
| [`base_tags_modelo.xlsx`](./base_tags_modelo.xlsx) | Excel (`.xlsx`) | **Etapa 1** ou **Base Excel → Importar Excel** | Planilha oficial de tags com abas `Lista de Tags` e `Instruções`, pronta para edição |
| [`pid_processo_modelo.dxf`](./pid_processo_modelo.dxf) | AutoCAD DXF (ASCII) | **Etapa 1** ou `pid-cli parse` / `pid-cli experion` | P&ID vetorial de processo (bomba `P-101A`, vaso `V-101`, válvulas e instrumentos ISA-5.1) |

---

## Regras de Validação por Formato

### 1. Registro HMI — `registro_hmi_modelo.csv`
Cabeçalho exato obrigatório:
```csv
tag_no_norm,function_tag_norm,unit_canonical,description,status
```
- **`tag_no_norm`** e **`function_tag_norm`**: tags ISA-5.1 válidos iniciando com letra maiúscula (ex.: `PIT-101`, `PI-101`, `FIC-103`, `XV-101`).
- **`unit_canonical`**: deve constar no catálogo canônico de unidades (ou em um de seus aliases) — diferencia `bar` (absoluto/diferencial) de `barg` (manométrico). Pode ficar vazio `""` para sinais discretos/válvulas on-off.
- **`status`**: aceita `active` (ou `ativo`), `struck` (ou `tachado / excluído`) e `future` (ou `future scope`).
- Máximo de **10.000 linhas** por arquivo.

### 2. Catálogo de Unidades — `catalogo_unidades_modelo.json`
Estrutura:
```json
{
  "units": [
    { "canonical": "barg", "aliases": ["bar g", "bar(g)", "Barg"] },
    { "canonical": "bar",  "aliases": ["bara", "bar(a)", "barA"] }
  ]
}
```
- Entre **1 e 1.000** entradas em `units`.
- Todos os textos em `canonical` e `aliases` devem ser **não vazios**, sem espaços nas bordas e **globalmente únicos** (sensíveis a maiúsculas/minúsculas).
- Serve exclusivamente para normalização de grafia (**nunca** faz conversão numérica de unidades).

### 3. Modelo Semântico Experion PKS — `modelo_sinotico_experion.json`
- Esquema `pid_pipeline::HmiModel` contendo `metadata`, `equipment`, `nav_packages`, `valves`, `flow_elements`, `instruments`, `connectors`, `pipes`, `control_signals` e `design_specs`.
- Ao importar no desktop ou rodar:
  ```bash
  cargo run --manifest-path pid2hmi/Cargo.toml -p pid-cli -- \
    experion -i templates/modelo_sinotico_experion.json -o out/P-101A_Experion_PIVision.zip
  ```
  gera o pacote completo **AVEVA PI Vision** (`SVG 4K`, `PNG 4K`, `PNG 3072×1806`, `JPG 4K`, `JPG 3072×1806` e `*_overlay_map.json`), com **todas as caixas de PV e status 100% vazias** (`#F2F4F6`) para posicionamento manual das variáveis numéricas vivas no **AVEVA PI Vision**.

### 4. Base de Tags — `base_tags_modelo.xlsx` e `base_tags_modelo.json`
- Cabeçalhos oficiais da planilha Excel:
  `Tag`, `Descrição`, `Unidade de Engenharia`, `LL`, `L`, `H`, `HH`, `Status`, `Function Tag`, `Seção` (colunas extras são preservadas automaticamente).
- Os limites `LL`, `L`, `H`, `HH` aceitam números decimais (ponto ou vírgula) **ou** o marcador `X` (alarme configurado sem setpoint numérico).
- Quando numéricos, devem obedecer estritamente: **`LL < L < H < HH`**, e a `Unidade de Engenharia` é obrigatória.

### 5. Desenho P&ID Vetorial — `pid_processo_modelo.dxf`
- DXF ASCII padrão com camadas de tubulação (`PIPING`), equipamentos (`EQUIPMENT`) e instrumentação (`INSTRUMENTS`), contendo vaso `V-101`, bomba `P-101A`, válvulas `XV-101`, `FV-103`, `PSV-101` e instrumentos `PIT-101`, `TIT-102`, `FIT-103`, `LIT-101`, `PIT-102`.
