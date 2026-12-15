# Modelos de Arquivos de Importação — PID2HMI

Esta pasta reúne **todos os arquivos-modelo oficiais** aceitos pelo **PID2HMI** (tanto no aplicativo desktop **Tauri** quanto na **CLI `pid-cli`**), validados pelos testes automatizados do repositório com exemplos **exclusivamente sintéticos** (nenhum setpoint operacional recomendado, nenhum dado proprietário).

Você pode abrir ou arrastar qualquer um destes arquivos diretamente na **Etapa 1 — Importar P&ID** do aplicativo desktop, ou usá-los como base para montar os arquivos da sua planta.

---

## Catálogo de Modelos Disponíveis

| Arquivo | Formato | Onde importar no PID2HMI | Finalidade |
| --- | --- | --- | --- |
| [`registro_hmi_modelo.csv`](./registro_hmi_modelo.csv) | CSV (UTF-8) | **Etapa 1** (arrastar/abrir) ou **Qualidade → Registro CSV** | Tabela de mapeamento `Tag P&ID → Function Tag HMI → Unidade Canônica → Status` + colunas opcionais de segurança (`safety_class`, `safety_provenance`) |
| [`catalogo_unidades_modelo.json`](./catalogo_unidades_modelo.json) | JSON | **Etapa 1** (arrastar/abrir) ou **Qualidade → Unidades** | Catálogo canônico de unidades de engenharia e seus aliases de grafia (`bar ≠ bara ≠ barg`; `mm/s ≠ mm/s pk ≠ mm/s rms ≠ mm/s p-p`) |
| [`modelo_sinotico_experion.json`](./modelo_sinotico_experion.json) | JSON (`HmiModel`) | **Etapa 1** (arrastar/abrir) ou `pid-cli experion -i` | Modelo semântico sintético de um sinótico **Honeywell Experion PKS 4K / AVEVA PI Vision** (`P-101A`) |
| [`base_tags_modelo.json`](./base_tags_modelo.json) | JSON (`TagDatabase`) | **Etapa 1** (arrastar/abrir) | Snapshot JSON da **Base de Tags** com descrições, unidades e limites `LL/L/H/HH` |
| [`base_tags_modelo.xlsx`](./base_tags_modelo.xlsx) | Excel (`.xlsx`) | **Etapa 1** ou **Base Excel → Importar Excel** | Planilha oficial de tags com abas `Lista de Tags` e `Instruções`, gerada por [`generate_excel_template.sh`](./generate_excel_template.sh) (`pid-cli template-xlsx`) |
| [`pid_processo_modelo.dxf`](./pid_processo_modelo.dxf) | AutoCAD DXF (ASCII) | **Etapa 1** ou `pid-cli parse` / `pid-cli experion` | P&ID vetorial de processo (bomba `P-101A`, vaso `V-102`, válvulas e instrumentos ISA-5.1) |

---

## Regras de Validação por Formato

### 1. Registro HMI — `registro_hmi_modelo.csv`
Cabeçalho completo suportado (compatível também com o formato **legado de 5 colunas** sem `safety_class` / `safety_provenance`):
```csv
tag_no_norm,function_tag_norm,unit_canonical,description,status,safety_class,safety_provenance
```
- **Obrigatórios:** `tag_no_norm`, `function_tag_norm`, `status`.
- **Opcionais:** `unit_canonical` (vazio `""` para sinais discretos/válvulas on-off), `description`, `safety_class`, `safety_provenance`.
- **`tag_no_norm`** e **`function_tag_norm`**: tags ISA-5.1 válidos iniciando com letra maiúscula (ex.: `PIT-101`, `PI-101`, `FIC-103`, `XV-101`).
- **`unit_canonical`**: deve constar no catálogo canônico de unidades (ou em um de seus aliases) — preserva estritamente referências de pressão (`bar`, `bara`, `barg`), vazão (`m3/h`, `Nm3/h`, `Sm3/h`) e convenções de vibração (`mm/s`, `mm/s pk`, `mm/s rms`, `mm/s p-p`).
- **`status`** (status de engenharia do registro, distinto da decisão de revisão `accepted`/`pending`/`rejected`): aceita `active`/`ativo`, `inactive`/`inativo`, `struck`/`tachado`/`excluído` e `future`/`futuro`.
- **`safety_class`** (opcional; padrão = vazio / `unknown`, **nunca inferido como confirmado**): aceita `unknown`, `process_control`, `alarm`, `relief`, `psd`, `esd`, `fire_and_gas` ou combinações com `+` (ex.: `alarm+psd`).
- **`safety_provenance`** (opcional; padrão = vazio / `unknown`): aceita `unknown`, `source_document`, `explicit_import`, `manual_review` (confirmam a classificação declarada) e `heuristic_pending` (mantém como sugestão pendente sem emitir badge PSD/ESD). Se `safety_class` for informado sem proveniência confirmada, o registro entra como **sugestão pendente**, nunca como PSD/ESD confirmado.
- **Retrocompatibilidade:** arquivos CSV legados de 5 colunas (`tag_no_norm,function_tag_norm,unit_canonical,description,status`) continuam sendo aceitos integralmente com segurança padrão `unknown` / `unverified`.
- **Exemplos de erro rejeitados pelo parser:** `tag_no_norm` vazio, unidade inexistente no catálogo (`barX`), `status` inválido (`obsoleto`), `safety_class` inválido (`sil3_auto`) ou arquivo excedendo **10.000 linhas** / **16 MB**.

### 2. Catálogo de Unidades — `catalogo_unidades_modelo.json`
Estrutura:
```json
{
  "units": [
    { "canonical": "barg", "aliases": ["bar g", "bar(g)", "Barg"] },
    { "canonical": "bara", "aliases": ["bar a", "bar(a)", "barA"] },
    { "canonical": "bar",  "aliases": [] },
    { "canonical": "mm/s", "aliases": [] },
    { "canonical": "mm/s pk", "aliases": ["mm/s p", "mm/s peak"] },
    { "canonical": "mm/s rms", "aliases": ["mm/s RMS"] },
    { "canonical": "mm/s p-p", "aliases": ["mm/s pk-pk"] }
  ]
}
```
- **Limites:** entre **1 e 1.000** entradas em `units`, máximo **16 MB**.
- **Metrologia estrita:** `bar` (diferencial/genérico), `bara` (absoluto) e `barg` (manométrico) são entradas canônicas **distintas**; o mesmo vale para `m3/h` vs `Nm3/h` vs `Sm3/h` e para `mm/s` vs `mm/s pk` vs `mm/s rms` vs `mm/s p-p`.
- Todos os textos em `canonical` e `aliases` devem ser **não vazios**, sem espaços nas bordas e **globalmente únicos** (colisões de alias entre duas unidades canônicas são rejeitadas).
- Serve exclusivamente para **normalização de grafia de aliases equivalentes** — o aplicativo **nunca** executa conversão numérica implícita.

### 3. Modelo Semântico Experion PKS — `modelo_sinotico_experion.json`
- Esquema `pid_pipeline::HmiModel` contendo `metadata`, `topology_confidence` (padrão seguro = `"unverified"` quando ausente no JSON), `topology_verification`, `equipment`, `nav_packages`, `valves`, `flow_elements`, `instruments`, `connectors`, `pipes`, `control_signals` e `design_specs`.
- Classificação de segurança (`safety`) é explícita e separada dos alarmes (`alarms` / `alarm_limits`): presença de `HH`/`LL` **não** confirma PSD/ESD.
- Ao importar no desktop ou rodar:
  ```bash
  cargo run --manifest-path pid2hmi/Cargo.toml -p pid-cli -- \
    experion -i templates/modelo_sinotico_experion.json -o out/P-101A_Experion_PIVision.zip
  ```
  executa o **QA Gate bloqueante** antes de gravar qualquer arquivo e gera o pacote **AVEVA PI Vision** (`SVG 4K`, `PNG 4K`, `PNG 3072×1806`, `JPG 4K`, `JPG 3072×1806` e `*_overlay_map.json`), reservando caixas internas vazias (`#F2F4F6`, marcadas com `data-pi-vision-slot`) para posicionamento manual das variáveis numéricas e de status no **AVEVA PI Vision**.

### 4. Base de Tags — `base_tags_modelo.xlsx` e `base_tags_modelo.json`
- Para regenerar e reexportar a planilha oficial a partir do motor Rust:
  ```bash
  ./templates/generate_excel_template.sh
  ```
- Cabeçalhos oficiais da planilha Excel:
  `Tag`, `Descrição`, `Unidade de Engenharia`, `LL`, `L`, `H`, `HH`, `Status`, `Function Tag`, `Seção` (colunas extras são preservadas no round-trip de importação e reexportação).
- Os limites `LL`, `L`, `H`, `HH` aceitam números decimais (ponto ou vírgula, inclusive negativos) **ou** o marcador `X` (alarme configurado sem setpoint numérico). Os valores presentes nos modelos são **meramente sintéticos** — nunca utilize valores de modelo como setpoint operacional.
- Quando numéricos, devem obedecer estritamente **`LL < L < H < HH`**, e a `Unidade de Engenharia` é obrigatória.
- **Modo `Merge` (Mesclar):** atualiza registros existentes preservando campos já preenchidos (`Descrição`, `Unidade`, limites `LL/L/H/HH` e `Status`) sempre que a planilha recebida trouxer células vazias ou colunas não mapeadas.
- **Modo `Replace` (Substituir):** substitui toda a base local **somente** quando há ao menos 1 registro válido na planilha importada; planilhas vazias, apenas com cabeçalho ou sem linhas válidas retornam erro e **não apagam** a base existente.
- **Distinção de conceitos:**
  - *Status de engenharia* (`Active`/`Inactive`/`Struck`/`Future`): controla elegibilidade operacional na Base de Tags.
  - *Decisão de revisão* (`accepted`/`pending`/`rejected`): controla inclusão na tela exportada na Etapa 2 (*Revisar tags*).
  - *Alarmes* (`LL`/`L`/`H`/`HH`): níveis de alarme de processo; **não** implicam participação em PSD/ESD.
  - *Classificação de segurança* (`PSD`/`ESD`/`F&G`): informação de engenharia rastreável que exige proveniência explícita ou confirmação manual.
- **Limite de geração de tela a partir da Base de Tags:** no máximo **200 tags por tela**; quando a base ativa excede 200 registros, o excedente é omitido com aviso explícito (`ATENÇÃO`) no log de eventos.

### 5. Desenho P&ID Vetorial — `pid_processo_modelo.dxf`
- DXF ASCII padrão com camadas de tubulação (`PIPING`), equipamentos (`EQUIPMENT`), válvulas (`VALVES`) e instrumentação (`INSTRUMENTS`), contendo vaso `V-102`, bomba `P-101A`, válvulas `XV-101`, `FV-103`, `PSV-101` e instrumentos `PIT-101`, `TIT-102`, `FIC-103`, `LIT-102`, `PIT-102`.
