# Plano de Testes Rastreável — PID2HMI

- **Repositório:** `celloweb-ai/PID2HMI`
- **Commit base auditado:** `288651c2d658264705eb847f0b8044335e07a692` (`v0.8.0`)
- **Branch de validação:** `qa/traceable-validation-suite`
- **Objetivo:** Validar, com rastreabilidade de ponta a ponta, a fidelidade semântica e topológica da conversão de P&IDs para sinóticos estáticos **Honeywell Experion PKS / ISA-101** destinados a fundo de tela (**background**) no **AVEVA PI Vision** (SVG, PNG e JPG), a propagação exata das edições de revisão, a integridade dos boxes vazios (`#F2F4F6`) para posicionamento manual de objetos numéricos e status no PI Vision, a segurança do processamento VLM opcional, os templates Excel/CSV/JSON, a neutralidade de cliente e a ausência de regressão após remoção de duplicações.

---

## 1. Premissas e Critérios de Aceitação

1. Compilação bem-sucedida ou geração visual de imagem **não** constituem prova de fidelidade de processo.
2. O aplicativo **não deve** inventar conexões nem ocultar omissões; topologia inferida offline (`TopologyConfidence::Inferred`) ou extração parcial (`TopologyConfidence::Partial`) devem ser explicitamente diferenciadas de modelos confirmados (`TopologyConfidence::Confirmed`).
3. Nenhuma fixture de demonstração (`P-101A`) pode atuar como fallback silencioso para entradas reais ou projetos vazios.
4. Todo teste recebe classificação explícita: `aprovado`, `reprovado`, `bloqueado`, `não executado` ou `não aplicável` (com justificativa).
5. Nenhum documento real ou dado confidencial é transmitido a provedores VLM externos nos testes automatizados; utiliza-se servidor HTTP mock local (`127.0.0.1`).

---

## 2. Fluxos Mapeados (Fase 1)

| Fluxo | Pontos de entrada / arquivos principais |
| --- | --- |
| Importação CAD/PDF/Imagem | `pid-dxf`, `pid-desktop/src-tauri/src/{domain,pdf,ocr,lib}.rs`, `pid_pipeline/src/stage1_ingest.rs` |
| Dados de apoio (Excel/CSV/JSON) | `pid-tags/src/{import,export,model,validation}.rs`, `pid-desktop/src-tauri/src/{domain,lib}.rs` |
| Extração → Modelo intermediário (`HmiModel`) | `pid_pipeline/src/{ir,stage2_extract}.rs` |
| Revisão → Sincronização de modelo | `pid-desktop/src/components/ReviewStep.tsx`, `pid-desktop/src-tauri/src/{lib,export}.rs` |
| Layout → Colisões → SVG 4K | `pid_pipeline/src/{stage3_layout,stage4_collision,stage5_svg}.rs` |
| Rasterização PNG/JPG → ZIP + Manifesto | `pid_pipeline/src/stage6_export.rs`, `pid-desktop/src-tauri/src/{export,lib}.rs`, `pid-cli/src/main.rs` |
| Segurança VLM e redação de erros | `pid_pipeline/src/stage2_extract.rs`, `pid-desktop/src-tauri/src/lib.rs`, `ExportStep.tsx` |
| UI, documentação, templates e neutralidade | `pid-desktop/src/`, `templates/`, `README.md`, `docs/MANUAL_DE_UTILIZACAO.md` |

---

## 3. Massa de Testes Determinística (Fase 2)

| ID | Arquivo(s) | Finalidade | Referência esperada pré-definida |
| --- | --- | --- | --- |
| **M01** | `tests/fixtures/process/M01_minimal.json` | Processo mínimo: bomba `P-201A`, válvula `XV-201`, instrumentos `PI-201`, `TI-201`, manômetro local `PG-202`, conectores entrada/saída | `tests/fixtures/expected/M01_expected.json` |
| **M02** | `tests/fixtures/process/M02_branches.json` | Mesma linha `8"-HC-30101-B2` com 5 segmentos distintos (entrada, tees, bypass, descarga e retorno) | `tests/fixtures/expected/M02_expected.json` |
| **M03** | `tests/fixtures/process/M03_unnumbered_pipes.json` | 4 segmentos distintos com `line_number` vazio ou apenas espaços | `tests/fixtures/expected/M03_expected.json` |
| **M04** | `tests/fixtures/process/M04_control_loop.json` | Malha `FIC-501A → FV-501A` com distratores `FV-501B` e indicador `PI-502` + `PV-502` | `tests/fixtures/expected/M04_expected.json` |
| **M05** | `tests/fixtures/process/M05_dense_process.json` | Trem denso de compressão (`K-601A`, `V-601`, `E-601`, `PK-601-LUBE`, 4 válvulas, 12 instrumentos com tags longas, acentos e unidades `°C`, `m³/h`, `µS/cm`) | Critérios estruturais e de bounds em `VIS-01..06` / `BOX-09..10` |
| **M06** | `tests/fixtures/process/M06_review_prefilled.json` | Modelo pré-preenchido com alarmes, unidades, funções, descrições e nó semântico extra (`GI-799`) | Critérios `REV-01..10` |
| **M07** | `tests/fixtures/imports/M07_*` + workbooks `.xlsx` gerados em teste | Casos válidos e inválidos de Excel, CSV de registro e JSON de unidades / Base de Tags | Critérios `IMP-01..16` |
| **M08** | `tests/fixtures/process/M08_partial_tiles.json` | Tiles sobrepostos com aresta duplicada real, arestas vizinhas e atributos conflitantes em `PI-801` | Critérios `TOP-03`, `TOP-06`, `EXT-01..06` |
| **M09** | `tests/fixtures/process/M09_neutrality_cases.json` | Fragmentos codificados em Base64 dos termos proibidos de clientes/projetos + controles limpos | Critérios `NEU-01..04` |
| **M10** | *(Não disponibilizado neste ambiente)* | P&ID real autorizado de planta para validação operacional externa | Pendente de fornecimento autorizado (não publicar no repo) |

---

## 4. Catálogo de Casos de Teste por Fase

- **Fase 3 — Topologia (`TOP-01` a `TOP-08`):** `pid2hmi/crates/pid_pipeline/tests/qa_topology_extraction_layout.rs`
- **Fase 4 — Extração VLM e falhas parciais (`EXT-01` a `EXT-06`):** `pid2hmi/crates/pid_pipeline/tests/qa_topology_extraction_layout.rs` (servidor HTTP mock local em `127.0.0.1`)
- **Fase 5 — Revisão e sincronização (`REV-01` a `REV-10`):** `pid2hmi/apps/pid-desktop/src-tauri/src/qa_tests.rs`
- **Fase 6 — Exportação e consistência (`EXP-01` a `EXP-08`):** `pid2hmi/apps/pid-desktop/src-tauri/src/qa_tests.rs`
- **Fase 7 — Boxes vazios AVEVA PI Vision (`BOX-01` a `BOX-10`):** `pid2hmi/crates/pid_pipeline/tests/qa_topology_extraction_layout.rs` (tolerância ≤ 1 px validada por inspeção real de pixels nos PNGs `3840×2160` e `3072×1806`)
- **Fase 8 — Layout, escala e qualidade visual (`VIS-01` a `VIS-06` automatizados; `VIS-07` manual/visual):** `qa_topology_extraction_layout.rs`
- **Fase 9 — Importação e templates (`IMP-01` a `IMP-16`):** `pid2hmi/apps/pid-desktop/src-tauri/src/qa_tests.rs` + `templates/generate_excel_template.sh`
- **Fase 10 — Segurança VLM (`SEG-01` a `SEG-06`):** `qa_topology_extraction_layout.rs` (`SEG-01`, `SEG-04..06`) e `qa_tests.rs` (`SEG-02`, `SEG-03`)
- **Fase 11 — Neutralidade de cliente (`NEU-01` a `NEU-04`):** `qa_topology_extraction_layout.rs`
- **Fase 12 — Regressão de refatoração/duplicações (`COD-01` a `COD-06`):** `qa_tests.rs`
- **Fase 14 — CI e comandos de verificação:** `cargo fmt`, `cargo test`, `cargo clippy -D warnings`, `npm run build`, smoke test `pid-cli`.

---

## 5. Fase 13 — Protocolo Executável de Validação Operacional no AVEVA PI Vision

> **Status neste ambiente:** `não executado` (a VM Linux de QA não possui instância do AVEVA PI Vision instalada). O protocolo abaixo é executável diretamente em bancada de testes com acesso ao AVEVA PI Vision:

| Passo | ID | Procedimento no AVEVA PI Vision | Critério objetivo de aprovação |
| --- | --- | --- | --- |
| 1 | `PIV-01` | Criar novo display no AVEVA PI Vision (`16:9` / `3072×1806` ou `4K`) e importar `*_Experion_4K.svg` como imagem de fundo (*Graphic / Image*). | SVG carrega sem erro de parser, com tamanho ≤ 2 MB, preservando fundo `#C0C0C0`, tubulações, símbolos e textos sem corte. |
| 2 | `PIV-02` | Importar `*_Experion_3072x1806.png` e `*_Experion_3072x1806.jpg` em displays separados e travar a camada de fundo (*Send to Back / Lock*). | Alinhamento nítido, proporção uniforme `0.8` ancorada no topo, barra inferior de 78 px livre em `#C0C0C0`, sem artefatos de compressão que prejudiquem leitura de tags. |
| 3 | `PIV-03` | Usando `*_overlay_map.json` (`pi_vision_x`, `pi_vision_y`, `pi_vision_width`, `pi_vision_height`), posicionar símbolos nativos *Value* sobre cada caixa `#F2F4F6` de instrumento e vincular tags PI reais/simulados. | Cada valor numérico cabe integralmente dentro da caixa vazia (tolerância ≤ 1 px), sem colidir com tag, unidade ou alarmes do cartão. |
| 4 | `PIV-04` | Posicionar símbolos *Multistate* / *Value* sobre caixas de válvulas (`XV-*`, `FV-*`) e pacotes (`PK-*`) usando o manifesto. | Estados discretos (`OPEN`/`CLOSED`) e aberturas (`%`) ficam legíveis e desobstruídos sobre os slots `#F2F4F6`. |
| 5 | `PIV-05` | Testar zoom de navegador (`75%`, `100%`, `125%`, `150%`) e redimensionamento de janela (*Fit All* vs tela cheia). | Background e objetos PI Vision escalam de forma coerente sem desalinhamento dos valores em relação às caixas. |
| 6 | `PIV-06` | Submeter a tela montada à revisão por operador de sala de controle / engenheiro HMI (contraste ISA-101, ausência de cores de alarme ativas no fundo estático, conferência topológica contra o P&ID fonte). | Parecer formal de aprovação operacional registrado sob MOC. |
