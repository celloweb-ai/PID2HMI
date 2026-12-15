# Relatório de Execução de Testes — PID2HMI

- **Repositório:** `celloweb-ai/PID2HMI`
- **Commit base auditado:** `288651c2d658264705eb847f0b8044335e07a692` (`v0.8.0`)
- **Branch de execução:** `qa/traceable-validation-suite`
- **Ambiente de execução:** Linux Ubuntu 24.04 (headless, sem instância AVEVA PI Vision nem P&ID real de cliente)
- **Política de VLM externo:** Nenhum documento ou dado foi enviado a provedor VLM externo; todos os testes VLM utilizaram servidor HTTP mock local em `127.0.0.1`.

---

## 1. Resumo dos Comandos de Verificação (Fase 14)

| # | Comando | Exit Code | Resultado Real |
| --- | --- | --- | --- |
| 1 | `cargo fmt --manifest-path pid2hmi/Cargo.toml --all -- --check` | `0` | Formatação conforme |
| 2 | `cargo clippy --manifest-path pid2hmi/Cargo.toml --workspace --all-targets -- -D warnings` | `0` | 0 warnings, 0 erros |
| 3 | `cargo test --manifest-path pid2hmi/Cargo.toml --workspace --all-targets` | `0` | **183 passed, 0 failed, 1 ignored** (`external_xlsx_import_export_reimport_roundtrip`, requer `PID2HMI_TEST_TAGS_XLSX`) |
| 4 | `cargo fmt --manifest-path pid2hmi/apps/pid-desktop/src-tauri/Cargo.toml --all -- --check` | `0` | Formatação conforme |
| 5 | `cargo clippy --manifest-path pid2hmi/apps/pid-desktop/src-tauri/Cargo.toml --workspace --all-targets -- -D warnings` | `0` | 0 warnings, 0 erros |
| 6 | `cargo test --manifest-path pid2hmi/apps/pid-desktop/src-tauri/Cargo.toml --workspace --all-targets` | `0` | **50 passed, 0 failed, 1 ignored** (`pdf::tests::local_reference_pdf`, requer PDF local não distribuído) |
| 7 | `npm --prefix pid2hmi/apps/pid-desktop run build` (`tsc -b && vite build`) | `0` | Build TypeScript + Vite concluído (1651 módulos, 6.44s) |
| 8 | Smoke test `pid-cli` + `templates/generate_excel_template.sh` (`template-xlsx`, `parse`, `report .csv`, `experion --export-svg --export-png --export-jpg`) | `0` | Gerados `tpl.xlsx` (7.4 KB), `model.json` (10 tags), `report.csv` (440 B), `P-101A.zip` (2.0 MB), `.svg` (51 KB), `.png` (259 KB), `.jpg` (880 KB), 13 overlays, 0 colisões |

---

## 2. Registro Rastreável por Caso de Teste

Legenda de status: `aprovado` · `reprovado` · `bloqueado` · `não executado` · `não aplicável`.

| ID | Requisito | Entrada | Config. | Procedimento | Esperado | Obtido | Status | Evidência | Defeito | Resp. | Revisor |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| **TOP-01** | Preservar múltiplos segmentos com mesmo `line_number` | `M02_branches.json` | Reconciliador Stage 2 | Executar `reconcile_and_validate_models` | 5 segmentos preservados | 5 segmentos preservados, 0 conflitos | **aprovado** | `qa_topology_extraction_layout::top_01_*` | A1 (corrigido) | QA/Dev | Pendente PR |
| **TOP-02** | Ausência de colisão em chave vazia (`line_number=""`) | `M03_unnumbered_pipes.json` | Reconciliador Stage 2 | Executar `reconcile_and_validate_models` | 4 segmentos preservados (`UN-1`..`UN-4`) | 4 segmentos preservados | **aprovado** | `qa_topology_extraction_layout::top_02_*` | A2 (corrigido) | QA/Dev | Pendente PR |
| **TOP-03** | Deduplicação em tiles sobrepostos preservando vizinhos | `M08_partial_tiles.json` | Reconciliador Stage 2 | Reconciliar `tile_0` + `tile_1` | 1 duplicata removida, 2 vizinhos preservados (total 3) | Exatamente 3 tubulações preservadas | **aprovado** | `qa_topology_extraction_layout::top_03_*` | A1 (corrigido) | QA/Dev | Pendente PR |
| **TOP-04** | Grafo de tees, bypasses, retornos e destinos | `M02_branches.json`, `M02_expected.json` | Reconciliador Stage 2 | Comparar conjunto `(line, from, to)` com `M02_expected.json` | Igualdade exata com referência | Conjunto de arestas idêntico à referência | **aprovado** | `qa_topology_extraction_layout::top_04_*` | A1 (corrigido) | QA/Dev | Pendente PR |
| **TOP-05** | Associação instrumento–controlador–válvula sem falsa similaridade | `M04_control_loop.json`, `M04_expected.json` | Stage 2 + `model_from_simple_instruments` | Validar `FIC-501A → FV-501A` e ausência de `FIC-501A → FV-501B` e `PI-502 → PV-502` | Somente malha legítima | Somente `FIC-501A → FV-501A` gerado | **aprovado** | `qa_topology_extraction_layout::top_05_*` | A6 (corrigido) | QA/Dev | Pendente PR |
| **TOP-06** | Conflito explícito para mesma tag com atributos divergentes | `M08_partial_tiles.json` | Reconciliador Stage 2 | Reconciliar `PI-801` (`barg` vs `bar`, PSD `false` vs `true`) | Conflito em `entity_conflicts` e `topology_warnings`, OR conservador em PSD | Conflito registrado, `is_psd=true`, união `PAH`+`PAHH` | **aprovado** | `qa_topology_extraction_layout::top_06_*` | A5 (corrigido) | QA/Dev | Pendente PR |
| **TOP-07** | Modo offline informa limitação e marca topologia inferida | Ingest sintético offline | `extract_offline_from_ingest` | Executar extração offline | `TopologyConfidence::Inferred`, `is_complete=false`, aviso em `topology_warnings` | `Inferred`, `tiles_processed=0`, aviso explícito | **aprovado** | `qa_topology_extraction_layout::top_07_*` | A3 (corrigido) | QA/Dev | Pendente PR |
| **TOP-08** | Reconciliação de inventário e conexões | `M01_minimal.json`, `M01_expected.json` | Reconciliador Stage 2 | Comparar equipamentos, instrumentos, arestas e sinais com `M01_expected.json` | 0 omissões, 0 invenções | Inventário e conexões idênticos à referência | **aprovado** | `qa_topology_extraction_layout::top_08_*` | — | QA/Dev | Pendente PR |
| **EXT-01** | Falha parcial em tile identifica região incompleta | `M08_partial_tiles.json` (3 tiles, 1 falha HTTP 500) | Mock VLM local `127.0.0.1` | Executar `extract_from_ingest_with_vlm` com `require_complete_tiles=false` | `tile_top_right` em `failed_tiles`, `is_complete=false`, `Partial` | `tiles_processed=2/3`, `failed_tiles` contém `tile_top_right` | **aprovado** | `qa_topology_extraction_layout::ext_01_*` | A4 (corrigido) | QA/Dev | Pendente PR |
| **EXT-02** | Somente 1 tile com sucesso não apresentado como completo | `M08` (3 tiles, 2 falham HTTP 503) | Mock VLM local `127.0.0.1` | Executar `extract_from_ingest_with_vlm` | `is_complete=false`, `TopologyConfidence::Partial`, `topology_notes` não vazio | `tiles_processed=1`, `failed_tiles.len()=2`, `Partial` | **aprovado** | `qa_topology_extraction_layout::ext_02_*` | A4 (corrigido) | QA/Dev | Pendente PR |
| **EXT-03** | Todos os tiles falham → erro controlado | 2 tiles HTTP 500 | Mock VLM local `127.0.0.1` | Executar `extract_from_ingest_with_vlm` | `Err` controlado sem saída válida nem vazamento de API key | `Err` retornado sem API key | **aprovado** | `qa_topology_extraction_layout::ext_03_*` | A4/E2 (corrigido) | QA/Dev | Pendente PR |
| **EXT-04** | JSON inválido ou resposta vazia → erro controlado | 2 tiles (JSON quebrado + conteúdo vazio) | Mock VLM local `127.0.0.1` | Executar `extract_from_ingest_with_vlm` | `Err` controlado sem modelo inconsistente | `Err` retornado | **aprovado** | `qa_topology_extraction_layout::ext_04_*` | A4 (corrigido) | QA/Dev | Pendente PR |
| **EXT-05** | Determinismo independente da ordem de conclusão dos tiles | `M08` (atraso alternado 0ms/80ms) | 2 mocks locais `127.0.0.1` | Comparar JSON serializado do `HmiModel` e `entity_conflicts` | Saída byte-a-byte idêntica | JSON e conflitos 100% idênticos | **aprovado** | `qa_topology_extraction_layout::ext_05_*` | A5 (corrigido) | QA/Dev | Pendente PR |
| **EXT-06** | Bloqueio estrito quando `require_complete_tiles=true` | 2 tiles (1 falha HTTP 500) | Mock VLM local `127.0.0.1` | Executar com `require_complete_tiles=true` | `Err(ExtractError::IncompleteExtraction)` | `IncompleteExtraction { succeeded: 1, expected: 2 }` | **aprovado** | `qa_topology_extraction_layout::ext_06_*` | A4 (corrigido) | QA/Dev | Pendente PR |
| **REV-01..07** | Edição e limpeza de unidade, descrição, função e alarmes | `M06_review_prefilled.json` | `apply_instrument_update` + `project_to_hmi_model` | Alterar `PI-701` (inclusive alarmes) e limpar todos os campos + alarmes de `TI-702` | Alterações e limpezas propagadas ao `HmiModel` e SVG | `PI-701` atualizado (`kPa`, `PAH/PAHH`); `TI-702` limpo (`""`, `None`, `[]`) | **aprovado** | `qa_tests::rev_01_to_rev_07_*` | B1/B2 (corrigido) | QA/Dev | Pendente PR |
| **REV-08..10** | Rejeição, equivalência em lote, poda de não correspondidos e adição manual | `M06_review_prefilled.json` + `PI-777` | `apply_bulk_decision` + `project_to_hmi_model` | Rejeitar `FIC-701` (unitário vs lote), omitir `GI-799`, adicionar `PI-777` | Lote = unitário, sinal órfão removido, `GI-799` podado, `PI-777` incluído | Modelo idêntico nos dois caminhos; poda e adição confirmadas | **aprovado** | `qa_tests::rev_08_rev_09_rev_10_*` | B3 (corrigido) | QA/Dev | Pendente PR |
| **EXP-01..08** | Escopo aceitos/todos, estruturais pendentes, auditoria, ZIP × standalone e stem | Projeto misto (`P-101A` pend., `PI-101` aceito, `TI-102` pend., `FI-103` rej.) | `build_artifacts_with_audit` + `QualityReport` | Comparar escopo, `structural_pending_count`, `LayoutAudit`, bytes ZIP vs avulsos e `stem` | Contagem reconciliada, auditoria propagada, SVG/PNG idênticos byte-a-byte, stem único `P-101A` | Todos os critérios satisfeitos | **aprovado** | `qa_tests::exp_01_to_exp_08_*` | B4/B5/C1 (corrigido) | QA/Dev | Pendente PR |
| **BOX-01..06** | Elegibilidade PV/válvula/local gauge, interior vazio, bijeção SVG×manifesto, bounds | `M01_minimal.json`, `M01_expected.json` | Stage 3–5 | Inspecionar `OverlayManifest`, `data-pi-vision-slot` e bounds no canvas | `PI-201`/`TI-201` PV, `XV-201` válvula, `PG-202` excluído, 0 placeholders, bijeção 3=3 | 3 slots = 3 overlays, 0 colisões residuais | **aprovado** | `qa_topology_extraction_layout::box_01_to_box_06_*` | D1 (corrigido) | QA/Dev | Pendente PR |
| **BOX-07..08 / VIS-05** | Verificação de pixels em PNG `3840×2160` e `3072×1806`, escala `0.8`, âncora topo, ≤ 1 px | `M01_minimal.json` | Stage 6 (`resvg`/`tiny-skia`) | Rasterizar PNGs 4K e 3072×1806; ler pixels dos centros dos boxes e da faixa inferior 78 px | Centros limpos `#F2F4F6`, escala `0.8` ≤ 1 px, margem inferior `1730..1806` sólida `#C0C0C0` | Dimensões, pixels e escala exatos dentro de ≤ 1 px | **aprovado** | `qa_topology_extraction_layout::box_07_box_08_vis_05_*` | D2 (verificado) | QA/Dev | Pendente PR |
| **BOX-09..10 / VIS-01..04,06** | Desenho denso `M05`, tags longas, acentos/unidades, XML, 9 camadas, ZIP 6 arquivos | `M05_dense_process.json` | Stage 3–6 | Executar layout, colisões, SVG, XML e empacotamento ZIP | 12/12 boxes PV dentro do canvas, 9 camadas, `°C`/`m³/h`/`µS/cm`, SVG ≤ 2 MB, ZIP 6 entradas | Todos os critérios atendidos (0 sobreposição equip×nav após fix `TopMid`) | **aprovado** | `qa_topology_extraction_layout::box_09_box_10_vis_01_to_vis_06_*` | D3 (corrigido) | QA/Dev | Pendente PR |
| **VIS-07** | Inspeção visual humana comparativa contra telas de referência aprovadas por cliente | Tela de referência real | Revisão visual humana | Comparação lado a lado por engenheiro HMI | Aprovação visual formal | Não executado (sem tela de referência externa neste ambiente) | **não executado** | `docs/qa/KNOWN_LIMITATIONS.md` | R-02 | — | Pendente cliente |
| **IMP-01..09** | Excel: template, auto-mapeamento, vírgula decimal, `X`, ordem `LL<L<H<HH`, `Merge`, guarda `Replace` | `generate_template_xlsx` + workbooks sintéticos | `pid-tags` | Importar template, testar decimais/ordem, testar `Merge` esparso e `Replace` vazio | `Merge` preserva não-vazios; `Replace` vazio retorna erro sem apagar DB | Todos os 9 cenários validados | **aprovado** | `qa_tests::imp_01_to_imp_09_*` | D4 (corrigido) | QA/Dev | Pendente PR |
| **IMP-10..16** | CSV válido/inválido, expansão múltipla, catálogo aliases sem conversão, TagDB JSON, limite 200 tags, `templates/` | `M07_*` + `templates/*` | `domain` + `pid-tags` + `lib.rs` | Testar parsers reais, expansão `PIT-101`, colisão de alias, 205 tags ativos + 1 tachado | Expansão preserva unidades e 2 funções; `bar ≠ barg`; 200 incluídos + 5 omitidos reportados | Todos os 7 cenários validados | **aprovado** | `qa_tests::imp_10_to_imp_16_*` | D4 (corrigido) | QA/Dev | Pendente PR |
| **SEG-01** | Modo offline realiza 0 requisições de rede | Ingest sintético | `extract_offline_from_ingest` + listener local | Rodar offline com socket escutando | 0 conexões | 0 conexões | **aprovado** | `qa_topology_extraction_layout::seg_01_*` | — | QA/Dev | Pendente PR |
| **SEG-02..03** | Consentimento explícito obrigatório antes de envio VLM; cancelar bloqueia | `VlmConfig` válido | `validate_vlm_export_request` + modal `ExportStep.tsx` | Testar `consent=false` vs `consent=true` e modo offline | `false` retorna `Err`; `true` permite; offline dispensa | Trava backend + modal UI validados | **aprovado** | `qa_tests::seg_02_seg_03_*`, `npm run build` | E1 (corrigido) | QA/Dev | Pendente PR |
| **SEG-04** | Política de endpoint bloqueia HTTP remoto, `file://` e IPs metadata | URLs válidas e maliciosas | `validate_vlm_endpoint` | Testar HTTPS, localhost, HTTP remoto, `file://`, `169.254.169.254`, `metadata.google.internal` | Permitir apenas HTTPS remoto e loopback local | Todos os endpoints inválidos bloqueados | **aprovado** | `qa_topology_extraction_layout::seg_04_*` | E1 (corrigido) | QA/Dev | Pendente PR |
| **SEG-05..06** | Redação de API key em `Debug` e remoção de corpo HTTP/chaves em erros | Mock HTTP 500 com corpo confidencial + API key | `VlmConfig::Debug` + `extract_from_ingest_with_vlm` | Formatar `Debug` e forçar erro HTTP 500 | Zero API key e zero corpo sensível em erro/log | `[REDACTED]` em `Debug`; 0 vazamento em erro HTTP | **aprovado** | `qa_topology_extraction_layout::seg_05_seg_06_*` | E2 (corrigido) | QA/Dev | Pendente PR |
| **NEU-01..04** | Ausência de nomes proibidos em código, nomes de arquivo, docs, templates, `.xlsx` e SVGs/JSONs gerados | Repositório inteiro + `M09_neutrality_cases.json` + saídas `M01`/demo | Detector com padrões montados de fragmentos Base64 | Autoteste positivo/negativo + varredura completa do repo, XML interno `.xlsx` e outputs gerados | 0 ocorrências em todo conteúdo distribuído e 0 falsos positivos | 0 violações encontradas | **aprovado** | `qa_topology_extraction_layout::neu_01_to_neu_04_*` | E3 (coberto) | QA/Dev | Pendente PR |
| **COD-01..06** | Regressão após eliminação de duplicações (`union_rect`, `parse_tag_status`, stem único, sem fallback demo) | Projeto vazio + projeto renomeado + `ALL_TARGETS` | `qa_tests` + `cargo test --workspace` | Validar `TagStatus::parse_str`, paridade `resolved_export_stem`, projeto vazio sem demo, targets exclusivos PI Vision | Zero duplicação, projeto vazio sem fallback demo, targets apenas ZIP/SVG/PNG/JPG | Todos os critérios atendidos | **aprovado** | `qa_tests::cod_01_to_cod_06_*` | C1/COD-03 (corrigido) | QA/Dev | Pendente PR |
| **M10** | Conversão de P&ID real autorizado | *(Não fornecido)* | — | — | Validação com P&ID real autorizado | Não executado (documento real não fornecido neste ambiente) | **não executado** | `docs/qa/KNOWN_LIMITATIONS.md` | R-02 | — | Pendente cliente |
| **PIV-01..06** | Fase 13 — Validação operacional no AVEVA PI Vision | Artefatos gerados (SVG/PNG/JPG/JSON) | Ambiente AVEVA PI Vision real | Executar protocolo em `docs/qa/TEST_PLAN.md` §5 | Importação, sobreposição de objetos *Value*/*Multistate* ≤ 1 px e revisão operacional | Não executado (sem instância AVEVA PI Vision no ambiente Linux de QA) | **não executado** | `docs/qa/TEST_PLAN.md` §5 | R-01 | — | Pendente bancada PI Vision |

---

## 3. Ciclo de Auditoria `v0.11.0` — Semântica de Segurança, QA Gate, Exportação e Templates

- **Commit base auditado:** `1f65b7069971a0994c99a9b9de822a65c3f2807b` (`v0.11.0`)
- **Branch de execução:** `fix/semantic-safety-and-export-integrity`
- **Ambiente de execução:** Linux Ubuntu 24.04 headless (Rust `cargo` / Node 22 / Vite 6.4.6; sem instância AVEVA PI Vision, sem P&ID real de cliente e sem chamadas VLM externas — todos os cenários VLM usam mocks locais `127.0.0.1`)
- **Nota de preservação histórica:** Os resultados da Seção 1 e Seção 2 acima pertencem exclusivamente ao ciclo `v0.8.0` (`288651c2d658264705eb847f0b8044335e07a692`) e foram preservados integralmente.

### 3.1. Comandos Executados no Ciclo `v0.11.0`

| # | Comando | Exit Code | Resultado Real |
| --- | --- | --- | --- |
| 1 | `cargo fmt --manifest-path pid2hmi/Cargo.toml --all -- --check` | `0` | Formatação conforme |
| 2 | `cargo clippy --manifest-path pid2hmi/Cargo.toml --workspace --all-targets -- -D warnings` | `0` | 0 warnings, 0 erros |
| 3 | `cargo test --manifest-path pid2hmi/Cargo.toml --workspace --all-targets` | `0` | **208 passed, 0 failed, 1 ignored** (`external_xlsx_import_export_reimport_roundtrip`, requer `PID2HMI_TEST_TAGS_XLSX`) |
| 4 | `cargo fmt --manifest-path pid2hmi/apps/pid-desktop/src-tauri/Cargo.toml --all -- --check` | `0` | Formatação conforme |
| 5 | `cargo clippy --manifest-path pid2hmi/apps/pid-desktop/src-tauri/Cargo.toml --workspace --all-targets -- -D warnings` | `0` | 0 warnings, 0 erros |
| 6 | `cargo test --manifest-path pid2hmi/apps/pid-desktop/src-tauri/Cargo.toml --workspace --all-targets` | `0` | **55 passed, 0 failed, 1 ignored** (`pdf::tests::local_reference_pdf`, requer PDF local não distribuído) |
| 7 | `npm --prefix pid2hmi/apps/pid-desktop run build` (`tsc -b && vite build`) | `0` | Build TypeScript + Vite concluído (1651 módulos, 6.76s) |
| 8 | Smoke test `pid-cli` (`parse exemplo_fpso/PID_FPSO_Topsides.dxf` + `experion -i templates/modelo_sinotico_experion.json --export-svg --export-png --export-jpg`) | `0` | `parse` extraiu 2 instrumentos (`FT-101`, `FIC-201`); `experion` gerou ZIP (2.0 MB) + SVG (51 KB), 13 overlays, 0 colisões residuais, QA Gate aprovado |
| 9 | Varredura local de neutralidade (Python + `neu_01_to_neu_04`, detector com variantes de caixa e separadores) | `0` | 179 arquivos de texto + 11 entradas XML internas de `.xlsx` + SVGs/JSONs gerados: **0 violações** |

### 3.2. Resultados Rastreáveis por Finding (`v0.11.0`)

| ID | Commit / Branch | Ambiente | Entrada | Esperado | Obtido | Comando | Status | Evidência | Risco Residual |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| **SEG-P01** | `fix/semantic-safety-and-export-integrity` (base `1f65b706`) | Linux Ubuntu 24.04 headless | Instrumentos com HH/LL, tags `XV`/`ZSC`/`ZSO`, descrições/camadas sugestivas, PSD explícito e migração legada | HH/LL/prefixo/heurística nunca confirmam PSD nem geram badge definitivo; evidência explícita preservada; sugestão confirmável/rejeitável | 100% conforme nas 2 suítes dedicadas (6 testes em `qa_safety_and_integrity`) | `cargo test --manifest-path pid2hmi/Cargo.toml --test qa_safety_and_integrity` | **aprovado** | `qa_safety_and_integrity::seg_p01_*` | Inferências heurísticas continuam exigindo confirmação humana explícita na UI |
| **SEG-P02** | `fix/semantic-safety-and-export-integrity` (base `1f65b706`) | Linux Ubuntu 24.04 headless | Projeto revisado com alteração, limpeza, manutenção, edição em lote (`bulk_set_safety`) e adição manual | Modelo, SVG e manifesto sincronizam `SafetyClassification` revisada sem recalcular a partir de alarmes | Alteração, limpeza, manutenção, lote e adição manual refletidos no modelo e manifesto | `cargo test --manifest-path pid2hmi/apps/pid-desktop/src-tauri/Cargo.toml qa_tests::seg_p02` | **aprovado** | `qa_tests::seg_p02_safety_classification_syncs_on_alter_clear_keep_batch_and_manual_add` | Depende de revisão disciplinada quando origem é importação legada sem campo explícito |
| **SEG-P03** | `fix/semantic-safety-and-export-integrity` (base `1f65b706`) | Linux Ubuntu 24.04 headless | Válvulas `MOV`, `SOV` 2/3 vias, `BDV`, `XV` e moduladoras com e sem fail mode explícito | Zero invenção de `FC`/`FO`/`I/P`; preservação de `MOV`/`SOV`/`XV`/moduladoras; `FailMode::Unknown` sem evidência | Tipos e `FailMode` preservados; posição normal separada de modo de falha | `cargo test --manifest-path pid2hmi/Cargo.toml --test qa_safety_and_integrity` | **aprovado** | `qa_safety_and_integrity::seg_p03_*` | Válvulas sem fail mode explícito permanecem com pendência de engenharia |
| **SEG-P04** | `fix/semantic-safety-and-export-integrity` (base `1f65b706`) | Linux Ubuntu 24.04 headless | PSV com somente unidade (`barg`), setpoint+unidade, texto legado (`RELIEF`/`N/S`), vazio e disco de ruptura com burst pressure | Nunca renderizar unidade isolada ou texto inválido como setpoint; separar PSV vs disco de ruptura | `PressureSetting` preservou valor/unidade/texto legado sem fabricar setpoint no SVG ou manifesto | `cargo test --manifest-path pid2hmi/Cargo.toml --test qa_safety_and_integrity` | **aprovado** | `qa_safety_and_integrity::seg_p04_*` | Textos legados não numéricos permanecem preservados sem interpretação automática |
| **TOP-P01** | `fix/semantic-safety-and-export-integrity` (base `1f65b706`) | Linux Ubuntu 24.04 headless | JSON sem `topology_confidence`, mock VLM 100% tiles com erro/conflito PSD, offline, confirmação explícita e edição posterior | Default `Unverified`; sucesso de tiles VLM não gera `Confirmed`; conflito PSD rebaixa para pendente; edição invalida confirmação | Todas as transições e `TopologyVerification` multi-dimensional validados; sync VLM→`s.project` confirmado | `cargo test` (`qa_safety_and_integrity::top_p01_*` + `qa_tests::top_p01_*`) | **aprovado** | `qa_safety_and_integrity::top_p01_*`, `qa_tests::top_p01_*` | Confirmação topológica continua exigindo avaliação do engenheiro |
| **TOP-P02** | `fix/semantic-safety-and-export-integrity` (base `1f65b706`) | Linux Ubuntu 24.04 headless | Adição manual sem vínculo, com sucção, descarga, equipamento e alteração posterior | Default `AttachmentRef::Unassigned`; zero associação silenciosa a `MainDischarge` e sem tomada hidráulica inventada | Todos os modos de vínculo e ausência de tomada fantasma verificados | `cargo test` (`qa_safety_and_integrity::top_p02_*` + `qa_tests::top_p02_*`) | **aprovado** | `qa_safety_and_integrity::top_p02_*`, `qa_tests::top_p02_*` | Itens `Unassigned` permanecem visíveis como pendência até vinculação manual |
| **TOP-P03** | `fix/semantic-safety-and-export-integrity` (base `1f65b706`) | Linux Ubuntu 24.04 headless | Revisão não iniciada vs lista revisada vazia vs todos rejeitados/excluídos vs equipamentos legítimos | Lista revisada vazia não ressuscita instrumentos do modelo base nem deixa `process_graph` híbrido; equipamentos legítimos preservados | `review_initialized` distinguiu ambos os estados e sincronizou `process_graph` corretamente | `cargo test --manifest-path pid2hmi/apps/pid-desktop/src-tauri/Cargo.toml qa_tests::top_p03` | **aprovado** | `qa_tests::top_p03_*` | Cancelamento sem salvar em disco mantém estado em memória da sessão |
| **QA-P01..04** | `fix/semantic-safety-and-export-integrity` (base `1f65b706`) | Linux Ubuntu 24.04 headless | Grafos sintéticos com simplificações individuais/inválidas, trocas de tipo de mesma contagem, 2 linhas para mesma folha e retornos sem `RECYC`/`RETURN` | Simplificação escopada por entidade; bijeção `(tag, tipo)` + conexões; chave composta de conector; direção por DFS estrutural + `is_return_path` | 5/5 testes passaram em `qa_gate_parity_integrity` + 6/6 em `qa_topology_driven_layout` | `cargo test --manifest-path pid2hmi/Cargo.toml --test qa_gate_parity_integrity --test qa_topology_driven_layout` | **aprovado** | `qa_gate_parity_integrity::qa_p00..p04_*` | Regras cobrem invariantes estruturais e geométricos do grafo, não validação termodinâmica |
| **EXP-P01 / ALM-P01** | `fix/semantic-safety-and-export-integrity` (base `1f65b706`) | Linux Ubuntu 24.04 headless | Modelos válidos e inválidos (colisão bloqueante, valor embutido no box, cor ativa de alarme, badge não confirmado, bijeção quebrada, escala inválida, alarmes `LL>=L`, escrita atômica) | Falhas bloqueantes abortam antes de gravar arquivo; `write_file_atomic` evita parcial; `StructuredAlarmLimits` preserva numéricos/`Configured`/unidade/origem | 6/6 testes em `qa_export_gate` + `qa_tests::alm_p01_and_exp_p01_*` aprovados | `cargo test --manifest-path pid2hmi/Cargo.toml --test qa_export_gate` + desktop `qa_tests::alm_p01_and_exp_p01` | **aprovado** | `qa_export_gate::*`, `qa_tests::alm_p01_and_exp_p01_*` | Avisos não bloqueantes (ex.: topologia `Unverified`) ainda requerem conferência humana |
| **TPL-P01** | `fix/semantic-safety-and-export-integrity` (base `1f65b706`) | Linux Ubuntu 24.04 headless | Todos os 6 arquivos de `templates/` + `M07_*` + CSV legado 5 colunas + CSV 7 colunas com segurança + round-trip XLSX | `bar ≠ bara ≠ barg`, `mm/s ≠ mm/s pk ≠ mm/s rms ≠ mm/s p-p`, `m3/h ≠ Nm3/h`; parse real dos 6 templates sem erro; segurança do CSV consumida | Todos os parsers reais e round-trip XLSX aprovados | `cargo test --manifest-path pid2hmi/apps/pid-desktop/src-tauri/Cargo.toml imp_10_to_imp_16` + `template_tests` | **aprovado** | `qa_tests::imp_10_to_imp_16_*`, `template_tests::all_repo_templates_parse_and_validate_cleanly` | Usuários com scripts antigos usando `bara` como sinônimo de `bar` verão agora referência explícita preservada |
| **UX-P01** | `fix/semantic-safety-and-export-integrity` (base `1f65b706`) | Linux Ubuntu 24.04 headless | Frontend TypeScript/React + `.github/workflows/tauri-desktop.yml` + `exemplo_fpso/*` + `docs/MANUAL_DE_UTILIZACAO.md` | Build limpo sem declaração automática de conformidade/certificação ISA-101; rótulos e tooltips coerentes; `exemplo_fpso` executável e parseável | `tsc -b && vite build` verde (1651 módulos); `pid-cli parse exemplo_fpso/PID_FPSO_Topsides.dxf` retornou 2 tags | `npm --prefix pid2hmi/apps/pid-desktop run build` + smoke test `pid-cli` | **aprovado** | Output build Vite + smoke test `pid-cli` | Sem teste E2E visual em janela Tauri/WebView2 neste ambiente headless |
| **NEU-P01** | `fix/semantic-safety-and-export-integrity` (base `1f65b706`) | Linux Ubuntu 24.04 headless | Árvore completa do repositório (179 arquivos), 11 XMLs internos de `.xlsx`, nomes de arquivo, templates, docs e saídas geradas | 0 ocorrências de referências corporativas proibidas (incluindo caixa e separadores `-`, `_`, `.`, `/`, espaço composto) | 0 violações no teste automatizado `neu_01_to_neu_04` e na varredura Python independente | `cargo test --manifest-path pid2hmi/Cargo.toml --test qa_topology_extraction_layout neu_01_to_neu_04` | **aprovado** | `qa_topology_extraction_layout::neu_01_to_neu_04_*` | Binários/PDFs externos futuros não versionados devem ser escaneados antes de distribuição |
| **PIV-01..06 / M10 / VIS-07** | `fix/semantic-safety-and-export-integrity` | Linux Ubuntu 24.04 headless | Instância real AVEVA PI Vision + P&ID real autorizado + revisão visual humana | Homologação operacional no AVEVA PI Vision e revisão visual contra P&ID real | Não executado por indisponibilidade de servidor AVEVA PI Vision e documento real autorizado neste ambiente | *(Não executado)* | **não executado** | `docs/qa/TEST_PLAN.md` §5, `docs/qa/KNOWN_LIMITATIONS.md` §5 | Compatibilidade operacional real no PI Vision permanece pendente de execução em bancada |
| **IGN-01 / IGN-02** | `fix/semantic-safety-and-export-integrity` | Linux Ubuntu 24.04 headless | `external_xlsx_import_export_reimport_roundtrip` (`PID2HMI_TEST_TAGS_XLSX`) e `pdf::tests::local_reference_pdf` | Round-trip em XLSX externo real e extração em PDF de referência local | Ignorados automaticamente por ausência dos arquivos proprietários locais não distribuídos | `cargo test --workspace --all-targets` | **não executado** (`ignored`) | Saída `cargo test` (`2 ignored`) | Cobertura com planilhas/PDFs reais externos requer execução local com variáveis de ambiente |

---

## 4. Ciclo de Auditoria `v0.12.0` → Revisão `v0.13.0` (P1 #1–#3, P2 #4–#7, P3 #8–#10)

- **Commit base:** `584df89` (`v0.12.0`)
- **Branch de execução:** `feat/v012-audit-p1-p2-p3-improvements` (PR #33)
- **Ambiente de execução:** Linux Ubuntu 24.04 headless (Rust `cargo --locked` / Node 22 / Vite 6.4.6; mocks HTTP locais `127.0.0.1` para testes de retry VLM; sem instância AVEVA PI Vision)
- **Nota de preservação histórica:** As Seções 1–3 acima permanecem inalteradas em seus respectivos commits históricos.

### 4.1. Comandos Executados no Ciclo `v0.13.0`

| # | Comando | Exit Code | Resultado Real |
| --- | --- | --- | --- |
| 1 | `cargo fmt --manifest-path pid2hmi/Cargo.toml --all -- --check` | `0` | Formatação conforme |
| 2 | `cargo clippy --locked --manifest-path pid2hmi/Cargo.toml --workspace --all-targets -- -D warnings` | `0` | 0 warnings, 0 erros |
| 3 | `cargo test --locked --manifest-path pid2hmi/Cargo.toml --workspace --all-targets` | `0` | **194 passed, 0 failed, 1 ignored** (`external_xlsx_import_export_reimport_roundtrip`) |
| 4 | `cargo fmt --manifest-path pid2hmi/apps/pid-desktop/src-tauri/Cargo.toml --all -- --check` | `0` | Formatação conforme |
| 5 | `cargo clippy --locked --manifest-path pid2hmi/apps/pid-desktop/src-tauri/Cargo.toml --workspace --all-targets -- -D warnings` | `0` | 0 warnings, 0 erros |
| 6 | `cargo test --locked --manifest-path pid2hmi/apps/pid-desktop/src-tauri/Cargo.toml --workspace --all-targets` | `0` | **58 passed, 0 failed, 1 ignored** (`pdf::tests::local_reference_pdf`) |
| 7 | `npm --prefix pid2hmi/apps/pid-desktop run build` (`tsc -b && vite build`) | `0` | Build TypeScript + Vite concluído (1651 módulos, 6.87s) |

### 4.2. Resultados Rastreáveis por Item (`v0.13.0`)

| ID | Commit / Branch | Ambiente | Entrada | Esperado | Obtido | Comando | Status | Evidência | Risco Residual |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| **P1 #1–#3** | `e3d90e1` | Linux Ubuntu 24.04 headless | Modelo topológico + plano, `design_constants`, SVG 4K e raster `resvg` | Constantes centralizadas, `DejaVu Sans` alinhada em SVG/raster e `finalize_layout_plan` unificado (`junction_dots`/`line_hops`) | Aprovado sem drift tipográfico nem duplicação no Stage 3 | `cargo test --locked --manifest-path pid2hmi/Cargo.toml p1_design_constants` | **aprovado** | `qa_topology_extraction_layout::p1_design_constants_font_alignment_and_unified_layout_finalization` | Fontes ausentes no SO alvo ainda dependem de fallback do `fontdb` |
| **P2 #4 / #5** | `d8943ed`, `be99310` | Linux Ubuntu 24.04 headless | `PersistedSession` com `Project`, `HmiModel`, `SafetyClassification`, `AttachmentRef` e `ReviewDecision` + hook de saída | Escrita atômica em `session_project.json`, reload fiel, `clear_session` limpo e confirmação ao sair quando `has_unsaved_changes == true` | Round-trip atômico + limpeza aprovados; build TS/React aprovado | `cargo test --locked --manifest-path pid2hmi/apps/pid-desktop/src-tauri/Cargo.toml p2_session_persistence` | **aprovado** | `qa_tests::p2_session_persistence_atomic_roundtrip_and_clear` + `App.tsx` | Interação visual do diálogo nativo de fechamento no Windows depende de validação em WebView2 |
| **P2 #6** | `d8943ed`, `be99310` | Linux Ubuntu 24.04 headless | Enum `ReviewDecision` + JSONs legados PT-BR/EN e strings desconhecidas | Serialização canônica (`accepted`/`pending`/`rejected`) e fallback seguro `Pending` para legados | 100% conforme em backend Rust e tipagem TypeScript | `cargo test --locked --manifest-path pid2hmi/apps/pid-desktop/src-tauri/Cargo.toml p2_review_decision` | **aprovado** | `qa_tests::p2_review_decision_enum_roundtrip_and_legacy_deserialization` | Nenhum |
| **P2 #7** | `e3d90e1` | Linux Ubuntu 24.04 headless | Mock VLM local `127.0.0.1` simulando `429` (`Retry-After`), `503` e `401` | Retry com backoff em `429`/`503` recuperando com sucesso; zero retry em `401`; sem vazamento de chave | Recuperou de `429`+`503` em 3 tentativas e abortou `401` na 1ª chamada | `cargo test --locked --manifest-path pid2hmi/Cargo.toml p2_vlm_retry` | **aprovado** | `qa_topology_extraction_layout::p2_vlm_retry_recovers_from_transient_429_503_and_never_retries_401` | Falhas persistentes além de `max_retries` seguem marcando tile como falho |
| **P3 #8–#10** | `d8943ed`, `be99310` | Linux Ubuntu 24.04 headless | Tags válidos (`PIT-101`), alarmes (`PAHH-201`), user-choice (`DT-301`), inválidos (`123-INVALID`) + UI `ReviewStep`/`PreviewStep` | Validação ISA-5.1 inline determinística, paginação/agrupamento e modo Lado a Lado compilando sem erro | Teste Rust aprovado e `tsc -b && vite build` limpo | `cargo test --locked --manifest-path pid2hmi/apps/pid-desktop/src-tauri/Cargo.toml p3_inline_isa` + `npm run build` | **aprovado** | `qa_tests::p3_inline_isa_tag_validation_reports_valid_warnings_and_errors` | Teste visual interativo de zoom/scroll em WebView2 Windows pendente de bancada |
| **NEU-01..04** | `092b59b` | Linux Ubuntu 24.04 headless | Varredura completa da árvore distribuída | 0 ocorrências de referências corporativas proibidas | 0 violações | `cargo test --locked --manifest-path pid2hmi/Cargo.toml neu_01_to_neu_04` | **aprovado** | `qa_topology_extraction_layout::neu_01_to_neu_04_neutrality_self_test_and_full_distributed_scan` | Novos arquivos futuros continuam cobertos pela CI |
| **PIV-01..06 / M10 / VIS-07** | `092b59b` | Linux Ubuntu 24.04 headless | Instância real AVEVA PI Vision + P&ID real autorizado | Homologação operacional e revisão visual humana | Não executado neste ambiente Linux headless | *(Não executado)* | **não executado** | `docs/qa/TEST_PLAN.md` §5, `docs/qa/KNOWN_LIMITATIONS.md` §6 | Pendente de validação em bancada Windows + AVEVA PI Vision |

---

## 5. Revisão `v0.14.0` — Refatoração UX Industrial Neumorphism (Soft UI Claro & Escuro)

- **Commit base:** `4ca2e6f` (merge do PR #34 `feat/neumorphism-ux-redesign` sobre `v0.13.0` `83ee9e2`)
- **Escopo:** Refatoração exclusiva da camada frontend desktop (`pid2hmi/apps/pid-desktop/src/` e `index.html`) para o sistema visual Industrial Neumorphism (Light Soft-Clay `#e6edf5` e Dark Obsidian-Slate `#1c232d`), sem alteração no motor Rust de layout/QA Gate nem na saída estática Honeywell Experion PKS / AVEVA PI Vision (`#C0C0C0`, boxes vazios `#F2F4F6`).
- **Ambiente de execução:** Linux Ubuntu 24.04 headless (Rust `cargo --locked` / Node 22 / Vite 6.4.6; sem janela WebView2 Windows nem instância AVEVA PI Vision).
- **Nota de preservação histórica:** As Seções 1–4 acima permanecem inalteradas em seus respectivos commits históricos.

### 5.1. Comandos Executados no Ciclo `v0.14.0`

| # | Comando | Exit Code | Resultado Real |
| --- | --- | --- | --- |
| 1 | `cargo fmt --manifest-path pid2hmi/Cargo.toml --all -- --check` | `0` | Formatação conforme |
| 2 | `cargo clippy --locked --manifest-path pid2hmi/Cargo.toml --workspace --all-targets -- -D warnings` | `0` | 0 warnings, 0 erros |
| 3 | `cargo test --locked --manifest-path pid2hmi/Cargo.toml --workspace --all-targets` | `0` | **214 passed, 0 failed, 1 ignored** (`external_xlsx_import_export_reimport_roundtrip`) |
| 4 | `cargo fmt --manifest-path pid2hmi/apps/pid-desktop/src-tauri/Cargo.toml --all -- --check` | `0` | Formatação conforme |
| 5 | `cargo clippy --locked --manifest-path pid2hmi/apps/pid-desktop/src-tauri/Cargo.toml --workspace --all-targets -- -D warnings` | `0` | 0 warnings, 0 erros |
| 6 | `cargo test --locked --manifest-path pid2hmi/apps/pid-desktop/src-tauri/Cargo.toml --workspace --all-targets` | `0` | **58 passed, 0 failed, 1 ignored** (`pdf::tests::local_reference_pdf`) |
| 7 | `npm --prefix pid2hmi/apps/pid-desktop run build` (`tsc -b && vite build`) | `0` | Build TypeScript + Vite concluído (1651 módulos, 6.74s) |

### 5.2. Escopo Não Executado (`v0.14.0`)

- **Renderização visual nativa Windows Tauri WebView2:** compilação e empacotamento validados via workflow `Release on Tag (Tauri v2)` em `windows-latest`, sem inspeção visual humana interativa em monitor físico neste ambiente headless.
- **AVEVA PI Vision (`PIV-01`–`PIV-06`), P&ID real autorizado (`M10`) e inspeção visual humana (`VIS-07`):** permanecem `não executado`, conforme `docs/qa/TEST_PLAN.md` §5 e `docs/qa/KNOWN_LIMITATIONS.md`.

---

## 6. Revisão `v0.14.1` — Alocador Multi-Zona Denso, Filtro AutoCAD SHX, Inspetor QA & Novo Ícone

- **Commit base:** `d924e4f` (merge do PR #35 `fix/dense-pid-layout-shx-notes-and-app-icon` sobre `1335514`)
- **Escopo:**
  - Alocador multi-zona consciente de obstáculos (`stage3_layout.rs`), limites verticais por zona (`stage4_collision.rs`) e cards proporcionais compactos (`stage5_svg.rs`) para P&IDs densos offline com dezenas de tags `Unassigned` (mantendo boxes `#F2F4F6` vazios e alinhados 1:1 com `overlay_manifest`).
  - Filtro de notas narrativas AutoCAD SHX (`NOTES:`, `HOLDS:`, carimbos `.DWG`) e limitação de altura em callouts multi-linha embrulhados (`src-tauri/src/pdf.rs` e `src/pdfExtract.ts`).
  - Painel expansível de diagnóstico de violações bloqueantes e avisos do QA Gate na Prévia (`PreviewStep.tsx`).
  - Novo ícone industrial de alta resolução (`.png` 32/128/256/512, `.ico` multi-tamanho e ícone da UI).
- **Ambiente de execução:** Linux Ubuntu 24.04 headless (Rust `cargo --locked` / Node 22 / Vite 6.4.6; sem janela WebView2 Windows nem instância AVEVA PI Vision).
- **Nota de preservação histórica:** As Seções 1–5 acima permanecem inalteradas em seus respectivos commits históricos.

### 6.1. Comandos Executados no Ciclo `v0.14.1`

| # | Comando | Exit Code | Resultado Real |
| --- | --- | --- | --- |
| 1 | `cargo fmt --manifest-path pid2hmi/Cargo.toml --all -- --check` | `0` | Formatação conforme |
| 2 | `cargo clippy --locked --manifest-path pid2hmi/Cargo.toml --workspace --all-targets -- -D warnings` | `0` | 0 warnings, 0 erros |
| 3 | `cargo test --locked --manifest-path pid2hmi/Cargo.toml --workspace --all-targets` | `0` | **215 passed, 0 failed, 1 ignored** (inclui novo `dense_offline_80_unassigned_tags_zero_overlaps_and_qa_gate_passes` e `neu_01_to_neu_04`) |
| 4 | `cargo fmt --manifest-path pid2hmi/apps/pid-desktop/src-tauri/Cargo.toml --all -- --check` | `0` | Formatação conforme |
| 5 | `cargo clippy --locked --manifest-path pid2hmi/apps/pid-desktop/src-tauri/Cargo.toml --workspace --all-targets -- -D warnings` | `0` | 0 warnings, 0 erros |
| 6 | `cargo test --locked --manifest-path pid2hmi/apps/pid-desktop/src-tauri/Cargo.toml --workspace --all-targets` | `0` | **59 passed, 0 failed, 1 ignored** (inclui novo `shx_narrative_notes_and_wrapped_callouts_do_not_emit_false_tags_or_tall_bboxes`) |
| 7 | `npm --prefix pid2hmi/apps/pid-desktop run build` (`tsc -b && vite build`) | `0` | Build TypeScript + Vite concluído (1651 módulos) |

### 6.2. Escopo Não Executado (`v0.14.1`)

- **Workflows GitHub Actions (`CI`, `PID2HMI Desktop`, `Release on Tag`):** sujeitos à disponibilidade de cota de minutos de runners GitHub Actions na conta para gerar e anexar os instaladores Windows (`.exe`, `.msi`, `-portable.zip`).
- **AVEVA PI Vision (`PIV-01`–`PIV-06`), P&ID real homologado em bancada (`M10`) e inspeção visual humana (`VIS-07`):** permanecem `não executado`, conforme `docs/qa/TEST_PLAN.md` §5 e `docs/qa/KNOWN_LIMITATIONS.md`.

---

## 7. Revisão `v0.15.0` — Limpeza SHX, Equipamentos 3 Letras & Colisões em Linhas Multi-Válvulas

- **Commit base:** `e3c0bbe` (merge do PR #36 `fix/shx-clean-tags-3letter-equip-and-layout-10of10` sobre `v0.14.1` `ff36b8a`)
- **Escopo:**
  - Roteamento pelo topo de sinais/tomadas de impulso quando o alvo está acima do card (`stage3_layout.rs`), evitando cruzamento sobre o interior da caixa de PV.
  - Ampliação da grade de escalonamento de rótulos `valve-tag` horizontais em linhas densas com múltiplas válvulas atuadas (`stage4_collision.rs`).
  - Reconhecimento de prefixos industriais de equipamentos de 3 letras (`HBG`, `HPL`, `HBE`, `HBC`, `HBA`, `HCA`, `MBD`, `MBK`, `MBS`, `MBA`, `MBV`, `MBF`, `PBA..PBG`, `KBA..KBE`) e promoção de equipamentos principais acima de filtros/itens especiais (`SPS`) e genéricos (`ir.rs`, `export.rs`).
  - Separação determinística de sufixos colados de alarme/nota/pressão em AutoCAD SHX (`PAL`, `PALL`, `TAL`, `LAL`, `FAL`, `FALL`, `NOTE`, `VC*`, `BARG`, `*X`) preservando `AlarmLimits` estruturados sem confirmar PSD (`SEG-P01`), e filtro de materiais, reduções (`<d>X<d>`), classes de tubulação (`*-A2N-2RBC` / `*-A5DN-2RNX`) e marcadores de 1 letra fora da lista de equipamentos (`pdf.rs`).
- **Ambiente de execução:** Linux Ubuntu 24.04 headless (Rust `cargo --locked`, cross-compile `x86_64-pc-windows-gnu` + `nsis` v3.09 / Node 22 / Vite 6.4.6; sem instância AVEVA PI Vision).
- **Nota de preservação histórica:** As Seções 1–6 acima permanecem inalteradas em seus respectivos commits históricos.

### 7.1. Comandos Executados no Ciclo `v0.15.0`

| # | Comando | Exit Code | Resultado Real |
| --- | --- | --- | --- |
| 1 | `cargo fmt --manifest-path pid2hmi/Cargo.toml --all -- --check` | `0` | Formatação conforme |
| 2 | `cargo clippy --locked --manifest-path pid2hmi/Cargo.toml --workspace --all-targets -- -D warnings` | `0` | 0 warnings, 0 erros |
| 3 | `cargo test --locked --manifest-path pid2hmi/Cargo.toml --workspace --all-targets` | `0` | **216 passed, 0 failed, 1 ignored** (inclui `dense_multi_valve_3letter_equipment_and_upward_fe_signal_passes_qa_gate` e `neu_01_to_neu_04`) |
| 4 | `cargo fmt --manifest-path pid2hmi/apps/pid-desktop/src-tauri/Cargo.toml --all -- --check` | `0` | Formatação conforme |
| 5 | `cargo clippy --locked --manifest-path pid2hmi/apps/pid-desktop/src-tauri/Cargo.toml --workspace --all-targets -- -D warnings` | `0` | 0 warnings, 0 erros |
| 6 | `cargo test --locked --manifest-path pid2hmi/apps/pid-desktop/src-tauri/Cargo.toml --workspace --all-targets` | `0` | **60 passed, 0 failed, 1 ignored** (inclui `strips_glued_alarms_notes_and_rejects_piping_materials_specs_and_single_letter_noise`) |
| 7 | `npm --prefix pid2hmi/apps/pid-desktop run build` (`tsc -b && vite build`) | `0` | Build TypeScript + Vite concluído |

### 7.2. Escopo Não Executado (`v0.15.0`)

- **Instalador WiX `.msi` nativo em runner Windows MSVC:** depende da disponibilidade de minutos/runners `windows-latest` no GitHub Actions; os artefatos Windows x64 publicados na release (`-setup.exe` NSIS + `-portable.zip`) foram compilados via cross-compile `x86_64-pc-windows-gnu` + `makensis`.
- **AVEVA PI Vision (`PIV-01`–`PIV-06`) e inspeção visual humana em planta (`VIS-07`):** permanecem `não executado`, conforme `docs/qa/TEST_PLAN.md` §5 e `docs/qa/KNOWN_LIMITATIONS.md`.

---

## 8. Revisão `v0.15.1` — Equipamentos Rotativos/Vasos 3 Letras (`CBA`/`PAT`/`MAJ`/`MPC`), Limpeza de 3ª Linha & Separação `VMS`

- **Commit base:** `cfaca22` (merge do PR #37 `fix/lote2-shx-3rd-line-1letter-and-3letter-equip` sobre `v0.15.0` `67f49a9`)
- **Escopo:**
  - Reconhecimento de equipamentos industriais `CBA..CBE` (`Compressor`), `PAT` (`CentrifugalPump`), `MAJ` (`VerticalVessel`) e `MPC` (`Generic`), com promoção de equipamentos físicos acima de pacotes `ZZZ-*` (`ir.rs`, `export.rs`, `pdf.rs`).
  - Exigência de `>= 2` dígitos iniciais para prefixos de 1 letra (`whole_word_tag`, eliminando referências de grade/detalhe como `D-2`) e para sequências de 3ª linha (`is_third_line_sequence`, evitando anexar diâmetros isolados `-2`/`-6` ou ordinais de estágio `-1ST`).
  - Proteção contra fusão de siglas de sistema (`VMS`, `DCS`, `UCP`, `SIS`, `PLC`, `ICSS`) em bolhas compostas (`VMSTI/VI/KI-12` → `TI/VI/KI-12`) e filtro de utilidade `ASU` em `NON_INSTRUMENT_ABBREVS`.
- **Ambiente de execução:** Linux Ubuntu 24.04 headless (Rust `cargo --locked`, cross-compile `x86_64-pc-windows-gnu` + `nsis` v3.09 / Node 22 / Vite 6.4.6; sem instância AVEVA PI Vision).
- **Nota de preservação histórica:** As Seções 1–7 acima permanecem inalteradas em seus respectivos commits históricos.

### 8.1. Comandos Executados no Ciclo `v0.15.1`

| # | Comando | Exit Code | Resultado Real |
| --- | --- | --- | --- |
| 1 | `cargo fmt --manifest-path pid2hmi/Cargo.toml --all -- --check` | `0` | Formatação conforme |
| 2 | `cargo clippy --locked --manifest-path pid2hmi/Cargo.toml --workspace --all-targets -- -D warnings` | `0` | 0 warnings, 0 erros |
| 3 | `cargo test --locked --manifest-path pid2hmi/Cargo.toml --workspace --all-targets` | `0` | **217 passed, 0 failed, 1 ignored** (inclui `rotating_and_vessel_3letter_equipment_promoted_over_zzz_packages` e `neu_01_to_neu_04`) |
| 4 | `cargo fmt --manifest-path pid2hmi/apps/pid-desktop/src-tauri/Cargo.toml --all -- --check` | `0` | Formatação conforme |
| 5 | `cargo clippy --locked --manifest-path pid2hmi/apps/pid-desktop/src-tauri/Cargo.toml --workspace --all-targets -- -D warnings` | `0` | 0 warnings, 0 erros |
| 6 | `cargo test --locked --manifest-path pid2hmi/apps/pid-desktop/src-tauri/Cargo.toml --workspace --all-targets` | `0` | **61 passed, 0 failed, 1 ignored** (inclui `rejects_single_digit_detail_refs_pipe_sizes_stage_ordinals_and_cleans_vms_compound`) |
| 7 | `npx tauri build --target x86_64-pc-windows-gnu --bundles nsis -- --locked` | `0` | Instalador Windows x64 NSIS + executável compilados (zero DLLs externas MinGW) |

### 8.2. Escopo Não Executado (`v0.15.1`)

- **Instalador WiX `.msi` nativo em runner Windows MSVC:** depende da disponibilidade de minutos/runners `windows-latest` no GitHub Actions.
- **AVEVA PI Vision (`PIV-01`–`PIV-06`) e inspeção visual humana em planta (`VIS-07`):** permanecem `não executado`, conforme `docs/qa/TEST_PLAN.md` §5 e `docs/qa/KNOWN_LIMITATIONS.md`.

---

## 9. Revisão `v0.15.2` — Segurança de Processo (`ESD`/`PSD`/`FGS` em Válvulas e Sinais) & Setpoints `LL`/`L`/`H`/`HH`

- **Commit base:** `b3af2f7` (merge do PR #38 `feat/experion-esd-psd-valves-and-alarm-setpoints` sobre `v0.15.1` `72774bc`)
- **Escopo:**
  - Badges confirmados `ESD`/`PSD`/`FGS` (e combinações como `ESD/PSD`) em **válvulas de segurança**, alocados no Stage 3 (`safety_badge_rect` incorporado à `actuator_rect` para proteção contra colisões no Stage 4), renderizados no Stage 5 (`data-safety-badge`, `data-safety-status`) e reconciliados pelo QA Gate bloqueante (`nav_packages` + `instruments` + `valves`), sem nunca renderizar sugestões heurísticas não confirmadas.
  - Diferenciação visual ISA-101/ASM neutra entre `ESD` (`#4E3E40`/`#352B2D`, linha traço-ponto `#3D2F31` `14,4,4,4`), `PSD` (`#6A5A5A`/`#463C3C`, linha `#5A4B4B` `10,5`), `FGS` (`#535E66`, linha `#4B5860` `6,4`) e BPCS normal (`#555F69`, `#4A525A` `10,7`) via `SignalSafetyKind` em ambos os motores de layout (`stage3_layout.rs` e `stage3_topology_layout.rs`), preservando zero cores vivas de alarme no fundo estático.
  - Exibição dos setpoints numéricos estruturados `LL`/`L`/`H`/`HH` no rodapé dos cards Experion 4K (`PALL:1.5/PAL:3/PAH:12/PAHH:15`, com fallback automático compacto `LL:1.5/L:3/H:12/HH:15` em cards estreitos e atributo `data-alarm-limits`), preservando siglas puras quando configurados sem setpoint numérico, além de sugestões heurísticas não-confirmantes em `project_from_tag_records` (`domain.rs`).
  - Higiene do repositório: `.gitignore` raiz para `/Releases/` e correção de `clippy::needless_range_loop` em `crates/pid-ocr/src/postprocess.rs`.
- **Ambiente de execução:** Windows x64 (`stable-x86_64-pc-windows-gnu` com `-C link-self-contained=yes` + NSIS 3.13 / Node + Vite 6.4.6; sem instância AVEVA PI Vision).
- **Nota de preservação histórica:** As Seções 1–8 acima permanecem inalteradas em seus respectivos commits históricos.

### 9.1. Comandos Executados no Ciclo `v0.15.2`

| # | Comando | Exit Code | Resultado Real |
| --- | --- | --- | --- |
| 1 | `cargo fmt --manifest-path pid2hmi/Cargo.toml --all -- --check` | `0` | Formatação conforme |
| 2 | `cargo clippy --locked --manifest-path pid2hmi/Cargo.toml --workspace --all-targets -- -D warnings` | `0` | 0 warnings, 0 erros |
| 3 | `cargo test --locked --manifest-path pid2hmi/Cargo.toml --workspace --all-targets` | `0` | **218 passed, 0 failed, 1 ignored** (inclui novo `seg_p05_valve_badges_esd_psd_visual_distinction_and_numeric_alarm_setpoints` e `neu_01_to_neu_04`) |
| 4 | `cargo fmt --manifest-path pid2hmi/apps/pid-desktop/src-tauri/Cargo.toml --all -- --check` | `0` | Formatação conforme |
| 5 | `cargo clippy --locked --manifest-path pid2hmi/apps/pid-desktop/src-tauri/Cargo.toml --workspace --all-targets -- -D warnings` | `0` | 0 warnings, 0 erros |
| 6 | `cargo test --locked --manifest-path pid2hmi/apps/pid-desktop/src-tauri/Cargo.toml --workspace --all-targets` | `0` | **61 passed, 0 failed, 1 ignored** (inclui `seg_p02`, `alm_p01_and_exp_p01`, `exp_01_to_exp_08`) |
| 7 | `npm --prefix pid2hmi/apps/pid-desktop run build` (`tsc -b && vite build`) | `0` | Build TypeScript + Vite concluído (1651 módulos, 8.71s) |
| 8 | `npx tauri build --bundles nsis -- --locked` (`-C link-self-contained=yes`) | `0` | Instalador NSIS `PID2HMI_0.15.2_x64-setup.exe` (22.76 MiB) + `PID2HMI_0.15.2_x64-portable.zip` (34.57 MiB) compilados (0 DLLs externas MinGW) |

### 9.2. Escopo Não Executado (`v0.15.2`)

- **Instalador WiX `.msi` nativo em runner Windows MSVC:** depende da disponibilidade de minutos/runners `windows-latest` no GitHub Actions.
- **AVEVA PI Vision (`PIV-01`–`PIV-06`) e inspeção visual humana em planta (`VIS-07`):** permanecem `não executado`, conforme `docs/qa/TEST_PLAN.md` §5 e `docs/qa/KNOWN_LIMITATIONS.md`.

---

## 10. Auditoria Técnica Completa `v0.15.4` — 22 Achados (`P2H-A1..A3`, `P2H-M1..M7`, `P2H-B1..B12`)

- **Commit base auditado:** `b4461d25d154b384b8bf5e684d70246516a1e65e` (`v0.15.4`)
- **Branch de execução:** `fix/audit-v0.15.4` (commit verificado `639325b90076d1cbbe6e579c7e64d3995f6a9fe1`)
- **Escopo:** Remediação integral dos 22 achados técnicos de segurança, integridade, robustez e supply chain em 3 fases (`P2H-A1..A3`, `P2H-M1..M7`, `P2H-B1..B12`), além da eliminação das vulnerabilidades de supply chain descobertas pelos novos gates (`pdfjs-dist` `GHSA-hq66-cqwq-w95j` → `6.5.438` e `zip 2.6.1` `RUSTSEC-2026-0367/0368/0369/0429/0545/0548` → `9.9.0`).
- **Ambiente de execução:**
  - Local (Windows x64): `cargo fmt --check`, `cargo clippy --locked` (`pid2hmi`), `npm audit --audit-level=high` e `npm run build` (testes binários locais do workspace Rust enfrentam restrição `0xc0000005` do sandbox local e foram executados integralmente nos runners GitHub Actions Linux + Windows MSVC).
  - GitHub Actions CI (`#49373452166` e `#49373461160`): `ubuntu-latest` + `windows-latest` MSVC com `--locked`, `cargo-deny`, `cargo-audit`, `npm audit` e geração completa de instaladores Tauri v2 (NSIS `.exe`, WiX `.msi`, `-portable.zip`, `SHA256SUMS.txt`).
- **Nota de preservação histórica:** As Seções 1–9 acima permanecem inalteradas em seus respectivos ciclos históricos.

### 10.1. Comandos Executados no Ciclo de Auditoria `v0.15.4`

| # | Comando | Exit Code | Ambiente / Evidência | Resultado Real |
| --- | --- | --- | --- | --- |
| 1 | `cargo fmt --manifest-path pid2hmi/Cargo.toml --all -- --check` | `0` | Local + CI `#49373452166` (Linux & Windows) | Formatação conforme |
| 2 | `cargo clippy --locked --manifest-path pid2hmi/Cargo.toml --workspace --all-targets -- -D warnings` | `0` | Local + CI `#49373452166` (Linux & Windows) | 0 warnings, 0 erros |
| 3 | `cargo test --locked --manifest-path pid2hmi/Cargo.toml --workspace --all-targets` | `0` | CI `#49373452166` (Linux & Windows MSVC) | **229 passed, 0 failed, 1 ignored** (`external_xlsx_import_export_reimport_roundtrip`, requer `PID2HMI_TEST_TAGS_XLSX`); inclui `ssrf_tests::*`, `atomic_save_roundtrip_*`, `zip_security_tests::*`, `csv_escape_neutralizes_formula_injection_*`, `tag_length_limit_counts_unicode_chars_*`, `sha256_matches_fips_180_4_vector`, `extract_title_hint_handles_unicode_portuguese_accented_prefix`, `neu_01_to_neu_04` |
| 4 | `cargo fmt --manifest-path pid2hmi/apps/pid-desktop/src-tauri/Cargo.toml --all -- --check` | `0` | Local + CI `#49373461160` (Linux) | Formatação conforme |
| 5 | `cargo clippy --locked --manifest-path pid2hmi/apps/pid-desktop/src-tauri/Cargo.toml --workspace --all-targets -- -D warnings` | `0` | CI `#49373461160` (Linux & Windows MSVC) | 0 warnings, 0 erros |
| 6 | `cargo test --locked --manifest-path pid2hmi/apps/pid-desktop/src-tauri/Cargo.toml --workspace --all-targets` | `0` | CI `#49373461160` (Linux & Windows MSVC) | **70 passed, 0 failed, 1 ignored** (`pdf::tests::local_reference_pdf`); inclui `ocr_pdf_tiles_rejects_huge_page_number_without_oom`, `ocr_pdf_tiles_rejects_oversized_base64_payload`, `ocr_pdf_tiles_rejects_non_finite_geometry`, `load_session_rejects_future_schema_corrupted_json_and_unc_paths` |
| 7 | `npm --prefix pid2hmi/apps/pid-desktop run build` (`tsc -b && vite build`) | `0` | Local + CI `#49373461160` (Linux & Windows) | Build concluído (1652 módulos, `pdfjs-dist 6.5.438`) |
| 8 | `cargo deny --locked --config deny.toml check bans licenses sources` (ambos workspaces) | `0` | CI `#49373452166` + `#49373461160` | 0 erros (`wildcards = "deny"`, `allow-wildcard-paths = true`) |
| 9 | `cargo audit --file pid2hmi/Cargo.lock` + `src-tauri/Cargo.lock` | `0` | CI `#49373452166` + `#49373461160` | **0 vulnerabilidades** (após migração `zip 2.6.1` → `9.9.0`) |
| 10 | `npm --prefix pid2hmi/apps/pid-desktop audit --audit-level=high` | `0` | Local + CI `#49373452166` + `#49373461160` | **0 vulnerabilidades** (após migração `pdfjs-dist 5.7.284` → `6.5.438`) |

### 10.2. Escopo Não Executado (`v0.15.4` Auditoria)

- **AVEVA PI Vision (`PIV-01`–`PIV-06`), P&ID real autorizado (`M10`) e inspeção visual humana (`VIS-07`):** permanecem `não executado`, conforme `docs/qa/TEST_PLAN.md` §5 e `docs/qa/KNOWN_LIMITATIONS.md`.
- **Teste interativo de CSP em janela WebView2 Windows ao vivo:** a política CSP foi ativada em `tauri.conf.json` com diretivas compatíveis com Vite, Tailwind, worker local de `pdfjs-dist` (`worker-src 'self' blob:`), `wasm-unsafe-eval`, `data:`/`blob:` e `ipc:`; recomenda-se conferência visual rápida na abertura do binário Windows gerado.

---

## 11. Fechamento Residual da Auditoria & Correções Visuais/OCR `v0.15.6` (`P2H-R1..R5`)

- **Commit base:** `3f768a7` (`v0.15.5`)
- **Branch de execução:** `fix/audit-residuals-v0.15.6` (código verificado em `73f0243bc3578f98d79e4a40271f885469e49a70`)
- **Escopo:**
  - **Itens residuais da auditoria (`P2H-R1..R5`):**
    - `P2H-R1` (Média): eliminação das 7 ocorrências de `let _ =` em persistência de base de tags e sessão em `pid2hmi/apps/pid-desktop/src-tauri/src/lib.rs`, propagando falhas de gravação em `tags_db.json` e registrando aviso explícito + `has_unsaved_changes = true` em falhas de sessão (`persistence_tests::*`).
    - `P2H-R2` (Média): extração de `validate_resolved_ip` e implementação de `SafeVlmDnsResolver` (`reqwest::dns::Resolve`) em `pid2hmi/crates/pid_pipeline/src/stage2_extract.rs`, validando todos os `SocketAddr` pós-DNS e fixando o IP validado contra DNS rebinding / metadata / RFC 1918 / link-local / ULA / IPv4-mapped IPv6.
    - `P2H-R3` (Baixa): adoção da Opção A de versionamento unificado do monorepo (`[workspace.package] version = "0.15.6"` em `pid2hmi/Cargo.toml` e `version.workspace = true` nos 13 crates internos, alinhado ao desktop Tauri v2 e `docs/RELEASE_PROCEDURE.md`).
    - `P2H-R4` (Baixa): eliminação dos 2 últimos `.unwrap()` em `pid2hmi/crates/pid-cli/src/main.rs` via `ensure_svg_tree` e adoção de `pid_pipeline::write_file_atomic` em `Parse` e `Report` (**contagem global de `.unwrap()` em Rust de produção = `0`**; **contagem de `unsafe` em produção = `0`**).
    - `P2H-R5` (Baixa): passo condicional de assinatura Authenticode (`signtool.exe` SHA-256 + RFC 3161) em `.github/workflows/release-on-tag.yml` antes do empacotamento ZIP portátil e do `SHA256SUMS.txt`, com fallback limpo (`Unsigned build — Authenticode secrets not configured`) e documentação em `docs/RELEASE_PROCEDURE.md`.
  - **Correções visuais, OCR, alarmes e segurança na tela Experion 4K:**
    - Limpeza automática de cabeçalhos/rótulos genéricos (`TITLE:`, `PIPING AND INSTRUMENTATION DIAGRAM`, `DIAGRAMA DE TUBULAÇÃO E INSTRUMENTAÇÃO`, `P&ID`) via `clean_pid_display_title` no extrator de selo PDF, exportador e cabeçalho SVG.
    - Preservação de conexões hidráulicas instrumento → linha (`PROCESS_LINE`) após `confirm_topology` e após `ocr_pdf_tiles` / `augment_pdf_from_words`, além de independência por eixo em `project_coord_bounds` e separação de `suction_row0_max_x` em `stage3_layout.rs`.
    - Supressão de repetição do identificador completo do instrumento no rodapé dos cartões (`format_card_transmitter_label` em `stage5_svg.rs`) e reposicionamento da legenda de PSV (`SET PEND.` / setpoint em `PSV_CAPTION_DY = 34.0`) abaixo da linha horizontal de flare (`Y_FLARE`), com rótulos de tubulação renderizados ao final de `layer-pipes`.
    - Extração espacial de chamadas adjacentes de alarme (`L`, `LL`, `H`, `HH`, `PAL`, `PAH`, `PALL`, `PAHH`, `PSH`, `PSHH`, etc., com propagação entre tags irmãos da mesma malha) e chamadas de segurança (`PSD`, `ESD`, `FGS`/`F&G` como `SuggestedPending`, respeitando `SEG-P01`), roteamento automático de linhas tracejadas de intertravamento confirmado para válvulas de bloqueio da mesma malha (`SDV`/`ESDV`/`BDV`/`XV`/`SOV`) e ação explícita de confirmação manual **Confirmar PSD/ESD** na Revisão, Prévia e Exportação.
- **Nota de preservação histórica:** As Seções 1–10 acima permanecem integralmente preservadas.

### 11.1. Comandos e Gates Executados (`v0.15.6`)

| # | Comando / Gate | Exit Code | Ambiente / Evidência | Resultado Real |
| --- | --- | --- | --- | --- |
| 1 | `cargo fmt --manifest-path pid2hmi/Cargo.toml --all -- --check` | `0` | Local + CI `#49415629657` | Formatação conforme |
| 2 | `cargo clippy --locked --manifest-path pid2hmi/Cargo.toml --workspace --all-targets -- -D warnings` | `0` | Local + CI `#49415629657` (Linux & Windows MSVC) | 0 warnings, 0 erros |
| 3 | `cargo test --locked --manifest-path pid2hmi/Cargo.toml --workspace --all-targets` | `0` | CI `#49415629657` (Linux & Windows MSVC) | **235 passed, 0 failed, 1 ignored** (inclui `validate_resolved_ip_*`, `custom_dns_resolver_blocks_*`, `clean_pid_display_title_*`, `svg_suppresses_duplicate_card_tags_*`, `multi_row_suction_*`, `confirmed_psd_and_esd_route_interlock_signals_*`) |
| 4 | `cargo fmt --manifest-path pid2hmi/apps/pid-desktop/src-tauri/Cargo.toml --all -- --check` | `0` | Local + CI `#49415637403` | Formatação conforme |
| 5 | `cargo clippy --locked --manifest-path pid2hmi/apps/pid-desktop/src-tauri/Cargo.toml --workspace --all-targets -- -D warnings` | `0` | CI `#49415637403` (Linux & Windows MSVC) | 0 warnings, 0 erros |
| 6 | `cargo test --locked --manifest-path pid2hmi/apps/pid-desktop/src-tauri/Cargo.toml --workspace --all-targets` | `0` | CI `#49415637403` (Linux & Windows MSVC) | **77 passed, 0 failed, 1 ignored** (inclui `persistence_tests::*`, `extracts_titleblock_stripping_*`, `extracts_nearby_l_ll_h_hh_alarms_*`, `confirm_topology_and_post_ocr_augment_*`, `confirm_pending_safety_suggestions_*`, `seg_p02_*`, `top_p02_*`, `alm_p01_and_exp_p01_*`) |
| 7 | `npm --prefix pid2hmi/apps/pid-desktop run build` (`tsc -b && vite build`) | `0` | Local + CI `#49415637403` | Build concluído (`pid2hmi-desktop@0.15.6`, 1652 módulos) |
| 8 | `cargo deny --locked` + `cargo audit` + `npm audit --audit-level=high` | `0` | Local + CI `#49415629657` & `#49415637403` | **0 vulnerabilidades** em ambos os lockfiles Rust e em `package-lock.json` |
| 9 | Build instaladores Windows Tauri v2 (NSIS `.exe`, WiX `.msi`, `-portable.zip`, `SHA256SUMS.txt`) | `0` | CI `#49415637403` (`windows-latest`) | Artefatos `0.15.6` gerados com sucesso |
| 10 | Auditoria estática global de `.unwrap()` e `unsafe` em Rust de produção (fora de `#[cfg(test)]`) | `0` | Local (`pid2hmi/**/*.rs`) | **`.unwrap()` em produção = `0`** · **`unsafe` em produção = `0`** |

### 11.2. Escopo Não Executado (`v0.15.6`)

- **AVEVA PI Vision (`PIV-01`–`PIV-06`), P&ID real autorizado (`M10`) e inspeção visual humana em planta (`VIS-07`):** permanecem `não executado` em ambiente automatizado, conforme `docs/qa/TEST_PLAN.md` §5 e `docs/qa/KNOWN_LIMITATIONS.md`.
- **Execução real de assinatura Authenticode com certificado corporativo:** o gancho condicional `signtool.exe` em `release-on-tag.yml` foi validado estruturalmente e opera em modo degradado seguro (`::warning::Unsigned build — Authenticode secrets not configured`) até que os segredos `WINDOWS_SIGN_CERT_BASE64` e `WINDOWS_SIGN_CERT_PASSWORD` sejam provisionados no repositório.

---

## 12. Remediação Integral da Auditoria Ultraprofunda `v0.15.7` — 68 Achados (`AUD-C01..C14`, `AUD-H01..H24`, `AUD-M01..M19`, `AUD-L01..L11`)

- **Commit base auditado:** `1bf3c08` (`v0.15.6`, release oficial concluído no run `#49422598652`)
- **Branch de execução:** `fix/audit-v0.15.7` (código verificado em `22194bf`)
- **Escopo consolidado (68 achados resolvidos):**
  - **Remoção de código morto, crates órfãos e exportadores experimentais (`AUD-C14`, `AUD-M11`, `AUD-M15`):** removidos os 5 crates órfãos (`pid-pdf`, `pid-graph`, `pid-assoc`, `pid-geom`, `pid-symbols`), módulos mortos (`screen_gen.rs`, `registry.rs`, `parser.rs`, `block_resolver.rs`) e os 4 exportadores SCADA experimentais (`scada_export.rs`, `qa_scada_dexpi_export.rs` e flags CLI), consolidando o workspace em 8 crates ativos e foco exclusivo em AVEVA PI Vision (`SVG 4K`, `PNG/JPG 4K & 3072×1806`, `ZIP` com QA Gate bloqueante).
  - **Fluxo VLM antes da Etapa 2 (`AUD-C09`):** extração VLM opcional movida da Etapa 4 (`ExportStep`) para a Etapa 1 (`ImportStep`), garantindo que a Etapa 4 exporte fielmente o `project` revisado na Etapa 2 (`ReviewStep`).
  - **Core Rust, Layout, QA Gate e Segurança (`AUD-C01..C13`, `AUD-H01..H24`):** endurecimento de `write_file_atomic`, `SafeVlmDnsResolver` / SSRF, validação estrita de geometry/base64 em `ocr_pdf_tiles`, exclusão completa dos códigos de equipamento de 3 letras (`PAT`, `CBA`, `MAJ`, `MPC`, `ZZZ`, etc.) em `is_known_isa_instrument_prefix`, roteamento sem colisão do riser vertical de flare sem PSV (`pipe-flare-riser` pelo corredor `recycle_tee_x`), reconciliação de modelos/templates e eliminação de divergências entre `pid-desktop` e `pid_pipeline`.
  - **Frontend React/TypeScript & Tauri v2 (`AUD-M01..M19`, `AUD-L01..L11`):** modularização (`FooterBar.tsx`, `GlobalTooltipLayer.tsx`, `StepperHeader.tsx`, `HelpAboutModals.tsx`, `ToolsView.tsx`), saneamento de ciclo de vida do `PDFDocumentProxy` (`pdfjs-dist v6`), endurecimento de workflows Windows (`$PSNativeCommandUseErrorActionPreference = $true` / steps separados) e inclusão de `THIRD-PARTY-NOTICES.txt` (MPL-2.0, CC BY 4.0, DejaVu) nos pacotes portáteis e de release.
  - **Higiene do repositório e templates (`AUD-C02`, `NEU-01..04`):** arquivos locais não rastreados na raiz (`ocr_rename.py`, `renomear_arquivos.py`, `ocr_results.txt`, `renomeacao_log.txt`, `TITLE_EXTRACTION_PROMPT.md`) auditados, confirmados sem utilidade no PID2HMI e adicionados ao `.gitignore` sem exclusão local; removido duplicado `templates/Base_Excel_Padrao_PID2HMI.xlsx` e alinhados `templates/` e `docs/`.
- **Nota de preservação histórica:** As Seções 1–11 acima permanecem integralmente preservadas.

### 12.1. Comandos e Gates Executados (`v0.15.7`)

| # | Comando / Gate | Exit Code | Ambiente / Evidência | Resultado Real |
| --- | --- | --- | --- | --- |
| 1 | `cargo fmt --manifest-path pid2hmi/Cargo.toml --all -- --check` | `0` | Local + CI `#49441024826` (Linux & Windows MSVC) | Formatação conforme |
| 2 | `cargo clippy --locked --manifest-path pid2hmi/Cargo.toml --workspace --all-targets -- -D warnings` | `0` | Local + CI `#49441024826` (Linux & Windows MSVC) | 0 warnings, 0 erros |
| 3 | `cargo test --locked --manifest-path pid2hmi/Cargo.toml --workspace --all-targets` | `0` | CI `#49441024826` (Linux & Windows MSVC) | **159 passed, 0 failed, 1 ignored** (`external_xlsx_import_export_reimport_roundtrip`, workspace enxuto de 8 crates; todos os suites `qa_export_gate`, `qa_gate_parity_integrity`, `qa_safety_and_integrity`, `qa_signal_rerouting_and_attachments`, `qa_topology_driven_layout` e `qa_topology_extraction_layout` aprovados) |
| 4 | `cargo test --locked -p pid-ocr --features oar-ocr` (`ort-sys`) | `0` | CI `#49441024826` (`ubuntu-latest` & `windows-latest`) | Build e testes `pid-ocr` aprovados em Linux e Windows |
| 5 | `cargo fmt --manifest-path pid2hmi/apps/pid-desktop/src-tauri/Cargo.toml --all -- --check` | `0` | Local + CI `#49441029285` (Linux) | Formatação conforme |
| 6 | `cargo clippy --locked --manifest-path pid2hmi/apps/pid-desktop/src-tauri/Cargo.toml --workspace --all-targets -- -D warnings` | `0` | CI `#49441029285` (Linux & Windows MSVC) | 0 warnings, 0 erros |
| 7 | `cargo test --locked --manifest-path pid2hmi/apps/pid-desktop/src-tauri/Cargo.toml --workspace --all-targets` | `0` | CI `#49441029285` (Linux & Windows MSVC) | **78 passed, 0 failed, 1 ignored** (`pdf::tests::local_reference_pdf`) |
| 8 | `npm --prefix pid2hmi/apps/pid-desktop run build` (`tsc -b && vite build`) | `0` | Local + CI `#49441029285` (Linux & Windows) | Build concluído (`pid2hmi-desktop@0.15.7`, 1653 módulos) |
| 9 | `cargo deny --locked` + `cargo audit` + `npm audit --audit-level=high` | `0` | CI `#49441024826` & `#49441029285` | **0 vulnerabilidades**, 0 infrações de licença/bans |
| 10 | Build instaladores Windows Tauri v2 (NSIS `.exe`, WiX `.msi`, `-portable.zip`, `SHA256SUMS.txt`) | `0` | CI `#49441029285` (`windows-latest`) | Artefatos `0.15.7` (com `THIRD-PARTY-NOTICES.txt`) gerados e validados |
| 11 | Auditoria estática global de `.unwrap()` e `unsafe` em Rust de produção | `0` | Local (`pid2hmi/**/*.rs`) | **`.unwrap()` em produção = `0`** · **`unsafe` em produção = `0`** |

### 12.2. Escopo Não Executado (`v0.15.7`)

- **AVEVA PI Vision (`PIV-01`–`PIV-06`), P&ID real autorizado (`M10`) e inspeção visual humana em planta (`VIS-07`):** permanecem `não executado` em ambiente automatizado, conforme `docs/qa/TEST_PLAN.md` §5 e `docs/qa/KNOWN_LIMITATIONS.md`.
- **Execução real de assinatura Authenticode com certificado corporativo:** depende da provisão dos segredos `WINDOWS_SIGN_CERT_BASE64` e `WINDOWS_SIGN_CERT_PASSWORD` no repositório.

---

## 13. Remediação Integral da Auditoria Ultraprofunda `v0.15.8` — 69 Achados (`V157-C01..C05`, `V157-H01..H20`, `V157-M01..M28`, `V157-L01..L16`)

- **Commit base auditado:** `1323e20` (`v0.15.7`, release oficial concluído no run `#49442774857` — `https://github.com/celloweb-ai/PID2HMI/releases/tag/v0.15.7`)
- **Branch de execução:** `fix/audit-v0.15.8` (código verificado em `2b18e9f`)
- **Escopo consolidado (69 achados verificados resolvidos em 5 ondas):**
  - **Onda 1 — Core Rust (`pid2hmi/crates/`):** correção de panic UTF-8 em `PressureSetting::parse_explicit` (`V157-C01`), endurecimento `SEG-P01` na desserialização/reconciliação VLM e QA Gate (`V157-H01`), ampliação de `expected_tag_prefixes()` (`V157-H02`), guarda contra panics `f64::clamp(min > max)` (`V157-H03`), classificação de `ESV`/`PDV`/`PDCV` como válvulas (`V157-H04`), preservação de `OUT-RECYCLE`/`OUT-DRAIN1..3`/`DISCH-TEE` em `ProcessGraph::from_hmi_model` (`V157-H05`), propagação de `PID2HMI_MAX_CAD_MB` até `pid-dxf` (`V157-H08`), correção de duplo stripping `MTEXT` (`V157-M01`), preservação de status em `ImportMode::Merge` (`V157-M02`), unidades canônicas `barg`/`degC` no template Excel (`V157-M03`), reconciliação VLM/RuptureDisc/multi-PSV (`V157-M04..M06`), limpeza XML 1.0 e demais correções (`V157-L01..L06`, `V157-M26`).
  - **Onda 2 — Backend Tauri v2 (`src-tauri/`):** rejeição UNC/dispositivo + exigência de `PID2HMI_PDFIUM_SHA256` em `pdfium_dir` customizado (`V157-C03`), preservação de `experion_model` e topologia confirmada em `confirm_pending_safety_suggestions_inner` (`V157-C04`), anti-race `source_revision` + `decision = Pending` no fluxo VLM (`V157-C05`), proteção contra perda silenciosa de `tags_db.json` (`V157-H06`), sincronização `ProcessGraph`/`HmiModel` (`V157-H07`), guarda UNC/tamanho + `PID2HMI_MAX_CAD_MB` (`V157-H08`), correção de `auto_assign_hmi_and_units` (`V157-H09`), isolamento de `undo_last_import` (`V157-H10`), correção `/Rotate 90`/`270` (`V157-H11`), `image::Limits` anti-OOM (`V157-H12`), `THIRD-PARTY-NOTICES.txt` canônico (incluindo `option-ext 0.2.0` MPL-2.0) embutido em NSIS/WiX (`V157-H20`) e correções médias/baixas (`V157-M07..M13`, `V157-L07..L09`).
  - **Onda 3 — Frontend React/TypeScript (`apps/pid-desktop/src/`):** bloqueio de navegação e drag-and-drop durante `busy` (`V157-C05`), correção de `inspectNonce` em `ReviewStep` (`V157-H13`), lifecycle `pdfjs-dist`/OCR em `PreviewStep` (`V157-H14`), `aria-describedby` e limpeza em unmount no `GlobalTooltipLayer` (`V157-H15`), alinhamento de textos/debounce/overlay CSV/modais/i18n/acessibilidade (`V157-M14..M19`, `V157-L10..L13`).
  - **Onda 4 — Assinatura Local Windows (`scripts/windows/*`, `tests/windows/LocalSigning.Tests.ps1`):** invocação direta de `node.exe` + `@tauri-apps/cli/tauri.js` (`V157-C02`), preservação de exit codes sob `$ErrorActionPreference = 'Stop'` (`V157-H16`), assinatura explícita via `signtool` para `-Bundles none` (`V157-H17`), filtragem por versão + `THIRD-PARTY-NOTICES.txt` no ZIP portátil (`V157-M20`), criação/validação antes da limpeza em `-Renew` (`V157-M21`), distinção `HashMismatch`/`InvalidSignature` e validação RFC 3161 (`V157-M22`), `StrictMode` seguro (`V157-M23`), allowlist estrita em `run-ps.mjs` (`V157-L14`) e suíte Pester expandida para 23 cenários (`V157-L15`).
  - **Onda 5 — CI/CD, Templates, Documentação & Versão `0.15.8`:** assinatura Tauri `--config` antes do empacotamento NSIS/WiX em `release-on-tag.yml` (`V157-H18`), guarda público exigindo `Status == Valid` (`V157-H19`), endurecimento de `tauri-desktop.yml` e `ci.yml` (`V157-M28`, `V157-L16`), atualização de `templates/base_tags_modelo.xlsx` (`V157-M24`) e reconciliação integral dos templates `P-101A` (`V157-M25`), atualização de docs/licenças (`V157-H20`, `V157-M26..M27`, `V157-L16`) e bump sincronizado para `0.15.8`.
- **Nota de preservação histórica:** As Seções 1–12 acima permanecem integralmente preservadas.

### 13.1. Comandos e Gates Executados (`v0.15.8`)

| # | Comando / Gate | Exit Code | Ambiente / Evidência | Resultado Real |
| --- | --- | --- | --- | --- |
| 1 | `cargo fmt --manifest-path pid2hmi/Cargo.toml --all -- --check` | `0` | Local + CI `#49452310774` (Linux & Windows MSVC) | Formatação conforme |
| 2 | `cargo clippy --locked --manifest-path pid2hmi/Cargo.toml --workspace --all-targets -- -D warnings` | `0` | Local + CI `#49452310774` (Linux & Windows MSVC) | 0 warnings, 0 erros |
| 3 | `cargo test --locked --manifest-path pid2hmi/Cargo.toml --workspace --all-targets` | `0` | CI `#49452310774` (Linux & Windows MSVC) | **162 passed, 0 failed, 1 ignored** (`external_xlsx_import_export_reimport_roundtrip`, +3 testes de regressão sobre `v0.15.7`) |
| 4 | `cargo test --locked -p pid-ocr --features oar-ocr` (`ort-sys`) | `0` | CI `#49452310774` (`ubuntu-latest` & `windows-latest`) | Build e testes `pid-ocr` aprovados em Linux e Windows |
| 5 | `cargo fmt --manifest-path pid2hmi/apps/pid-desktop/src-tauri/Cargo.toml --all -- --check` | `0` | Local + CI `#49452806005` (Linux & Windows MSVC) | Formatação conforme |
| 6 | `cargo clippy --locked --manifest-path pid2hmi/apps/pid-desktop/src-tauri/Cargo.toml --workspace --all-targets -- -D warnings` | `0` | CI `#49452806005` (Linux & Windows MSVC) | 0 warnings, 0 erros |
| 7 | `cargo test --locked --manifest-path pid2hmi/apps/pid-desktop/src-tauri/Cargo.toml --workspace --all-targets` | `0` | CI `#49452806005` (Linux & Windows MSVC) | **78 passed, 0 failed, 1 ignored** (`pdf::tests::local_reference_pdf`) |
| 8 | `npm --prefix pid2hmi/apps/pid-desktop run build` (`tsc -b && vite build`) | `0` | Local + CI `#49452806005` (Linux & Windows) | Build concluído (`pid2hmi-desktop@0.15.8`, 1653 módulos) |
| 9 | `cargo deny --locked` + `cargo audit` + `npm audit --audit-level=high` | `0` | CI `#49452310774` & `#49452806005` | **0 vulnerabilidades**, 0 infrações de licença/bans |
| 10 | Build instaladores Windows Tauri v2 (NSIS `.exe`, WiX `.msi`, `-portable.zip`, `SHA256SUMS.txt` LF) | `0` | CI `#49452806005` (`windows-latest`) | Artefatos `0.15.8` (com `THIRD-PARTY-NOTICES.txt` canônico) gerados e enviados |
| 11 | `Invoke-Pester tests/windows/LocalSigning.Tests.ps1 -EnableExit` + validação 7-bit ASCII & AST | `0` | Local (Windows PowerShell 5.1, Pester 3.4.0) | **23 passed, 0 failed** (+5 novos cenários de segurança/regressão) |
| 12 | Auditoria estática global de `.unwrap()` e `unsafe` em Rust de produção | `0` | Local (`pid2hmi/**/*.rs`) | **`.unwrap()` em produção = `0`** · **`unsafe` em produção = `0`** |

### 13.2. Escopo Não Executado (`v0.15.8`)

- **AVEVA PI Vision (`PIV-01`–`PIV-06`), P&ID real autorizado (`M10`) e inspeção visual humana em planta (`VIS-07`):** permanecem `não executado` em ambiente automatizado, conforme `docs/qa/TEST_PLAN.md` §5 e `docs/qa/KNOWN_LIMITATIONS.md`.
- **Execução real de assinatura Authenticode com certificado corporativo:** depende da provisão dos segredos `WINDOWS_SIGN_CERT_BASE64` e `WINDOWS_SIGN_CERT_PASSWORD` no repositório.




