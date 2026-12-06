# Modelos de Arquivos de Importação — PID2HMI

Esta pasta reúne **todos os arquivos-modelo oficiais** aceitos pelo **PID2HMI** (tanto no aplicativo desktop **Tauri** quanto na **CLI `pid-cli`**), validados pelos testes automatizados do repositório e livres de dados proprietários.

Você pode abrir ou arrastar qualquer um destes arquivos diretamente na **Etapa 1 — Importar P&ID** do aplicativo desktop, ou usá-los como base para montar os arquivos da sua planta.

---

## Catálogo de Modelos Disponíveis

| Arquivo | Formato | Onde importar no PID2HMI | Finalidade |
| --- | --- | --- | --- |
| [`registro_hmi_modelo.csv`](./registro_hmi_modelo.csv) | CSV (UTF-8) | **Etapa 1** (arrastar/abrir) ou **Qualidade → Registro CSV** | Tabela de mapeamento `Tag P&ID → Function Tag HMI → Unidade Canônica → Status` |
| [`catalogo_unidades_modelo.json`](./catalogo_unidades_modelo.json) | JSON | **Etapa 1** (arrastar/abrir) ou **Qualidade → Unidades** | Catálogo canônico de unidades de engenharia e seus aliases de grafia (`bar ≠ barg`) |
| [`modelo_sinotico_experion.json`](./modelo_sinotico_experion.json) | JSON (`HmiModel`) | **Etapa 1** (arrastar/abrir) ou `pid-cli experion -i` | Modelo semântico completo de um sinótico **Honeywell Experion PKS 4K / AVEVA PI Vision** (`P-101A`) |
| [`base_tags_modelo.json`](./base_tags_modelo.json) | JSON (`TagDatabase`) | **Etapa 1** (arrastar/abrir) | Snapshot JSON da **Base de Tags** com descrições, unidades e limites `LL/L/H/HH` |
| [`base_tags_modelo.xlsx`](./base_tags_modelo.xlsx) | Excel (`.xlsx`) | **Etapa 1** ou **Base Excel → Importar Excel** | Planilha oficial de tags com abas `Lista de Tags` e `Instruções`, gerada por [`generate_excel_template.sh`](./generate_excel_template.sh) (`pid-cli template-xlsx`) |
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
- **`status`** (status de engenharia do registro, distinto da decisão de revisão `accepted`/`pending`/`rejected`): aceita `active`/`ativo`, `inactive`/`inativo`, `struck`/`tachado`/`excluído` e `future`/`futuro`.
- Quando um mesmo `tag_no_norm` mapeia múltiplos `function_tag_norm`, a opção **Expandir múltiplos do registro** gera um item por par preservando a unidade canônica de cada linha.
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
- Todos os textos em `canonical` e `aliases` devem ser **não vazios**, sem espaços nas bordas e **globalmente únicos** (colisões de alias entre duas unidades canônicas são rejeitadas).
- Serve exclusivamente para **normalização de grafia de aliases** — o aplicativo **nunca** executa conversão numérica de unidades (`bar` e `barg` permanecem distintos).

### 3. Modelo Semântico Experion PKS — `modelo_sinotico_experion.json`
- Esquema `pid_pipeline::HmiModel` contendo `metadata`, `topology_confidence`, `equipment`, `nav_packages`, `valves`, `flow_elements`, `instruments`, `connectors`, `pipes`, `control_signals` e `design_specs`.
- Ao importar no desktop ou rodar:
  ```bash
  cargo run --manifest-path pid2hmi/Cargo.toml -p pid-cli -- \
    experion -i templates/modelo_sinotico_experion.json -o out/P-101A_Experion_PIVision.zip
  ```
  gera o pacote **AVEVA PI Vision** (`SVG 4K`, `PNG 4K`, `PNG 3072×1806`, `JPG 4K`, `JPG 3072×1806` e `*_overlay_map.json`), reservando caixas internas vazias (`#F2F4F6`, marcadas com `data-pi-vision-slot`) para posicionamento manual das variáveis numéricas e de status no **AVEVA PI Vision**.

### 4. Base de Tags — `base_tags_modelo.xlsx` e `base_tags_modelo.json`
- Para regenerar a planilha oficial a partir do motor Rust:
  ```bash
  ./templates/generate_excel_template.sh
  ```
- Cabeçalhos oficiais da planilha Excel:
  `Tag`, `Descrição`, `Unidade de Engenharia`, `LL`, `L`, `H`, `HH`, `Status`, `Function Tag`, `Seção` (colunas extras são preservadas automaticamente).
- Os limites `LL`, `L`, `H`, `HH` aceitam números decimais (ponto ou vírgula) **ou** o marcador `X` (alarme configurado sem setpoint numérico).
- Quando numéricos, devem obedecer estritamente **`LL < L < H < HH`**, e a `Unidade de Engenharia` é obrigatória.
- **Modo `Merge` (Mesclar):** atualiza registros existentes preservando campos já preenchidos (`Descrição`, `Unidade`, limites `LL/L/H/HH` e `Status`) sempre que a planilha recebida trouxer células vazias ou colunas não mapeadas.
- **Modo `Replace` (Substituir):** substitui toda a base local **somente** quando há ao menos 1 registro válido na planilha importada; planilhas vazias, apenas com cabeçalho ou sem linhas válidas retornam erro e **não apagam** a base existente.
- **Status de engenharia vs. decisão de revisão:** `Status` (`Active`/`Inactive`/`Struck`/`Future`) na Base de Tags controla elegibilidade operacional (a ação *Gerar Tela da Base* seleciona apenas tags `Active` quando nenhuma seleção explícita é informada); na Etapa 2 (*Revisar tags*), a decisão humana de inclusão na exportação é `accepted`/`pending`/`rejected`.
- **Limite de geração de tela a partir da Base de Tags:** no máximo **200 tags por tela**; quando a base ativa excede 200 registros, o excedente é omitido e um aviso explícito (`ATENÇÃO`) é registrado no log de eventos.

### 5. Desenho P&ID Vetorial — `pid_processo_modelo.dxf`
- DXF ASCII padrão com camadas de tubulação (`PIPING`), equipamentos (`EQUIPMENT`) e instrumentação (`INSTRUMENTS`), contendo vaso `V-101`, bomba `P-101A`, válvulas `XV-101`, `FV-103`, `PSV-101` e instrumentos `PIT-101`, `TIT-102`, `FIC-103`, `LIT-101`, `PIT-102`.

