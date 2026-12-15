# Limitações Conhecidas e Escopo Não Validado — PID2HMI

Este documento registra limitações técnicas atuais, lacunas de validação fora do ambiente automatizado e decisões conservadoras de manutenção (Regra 5 e Regra 14).

---

## 1. Validação Operacional Pendente (Ambiente Externo)

1. **AVEVA PI Vision (Fase 13 — `PIV-01` a `PIV-06`):** Nenhuma exportação (`SVG 4K`, `PNG 3072×1806/4K`, `JPG 3072×1806/4K`, `*_overlay_map.json`) foi importada ou comissionada em uma instância real do AVEVA PI Vision durante esta bateria de QA. O protocolo executável completo está em [`docs/qa/TEST_PLAN.md`](TEST_PLAN.md#5-fase-13--protocolo-executável-de-validação-operacional-no-aveva-pi-vision).
2. **P&ID real autorizado (`M10`) e comparação visual humana (`VIS-07`):** Os testes executados utilizaram exclusivamente fixtures sintéticas determinísticas (`M01`–`M09`) e os modelos oficiais de `templates/`. Validação contra P&IDs industriais reais sob autorização formal permanece pendente.
3. **Honeywell Experion PKS:** As regras visuais (`experion_asm_rules.json`) e o padrão ASM Silver (`#C0C0C0`) são aproximações de engenharia para fundo estático e **não** constituem certificação oficial Honeywell, ISA-5.1 ou ISA-101.

---

## 2. Limitações Funcionais Conhecidas do Software

1. **Topologia offline inferida (`TopologyConfidence::Inferred`):** Quando o aplicativo converte um DXF/DWG/PDF/Excel sem modelo semântico prévio e sem extração VLM, o motor offline (`model_from_simple_instruments`) sintetiza a topologia a partir de tags e coordenadas espaciais, sem reconstrução completa de grafo vetorial de tubulações. O modelo marca explicitamente `topology_confidence: "inferred"` e inclui avisos em `topology_notes` e no resumo de exportação.
2. **Colisões residuais em desenhos muito densos:** O solucionador de colisões (`stage4_collision.rs`) executa até 8 iterações determinísticas e pode reportar colisões residuais em cenários de alta densidade (por exemplo, cruzamento de linha de sinal com cartão de instrumento em `M05`). O aplicativo **não** oculta esses avisos: a contagem de colisões residuais é exibida na prévia e no resumo da exportação (`ATENÇÃO`).
3. **Limite de 200 tags na geração de tela a partir da Base Excel:** `generate_screen_from_tags` limita a geração automática a `200` tags ativos por tela, omitindo o excedente com registro explícito (`ATENÇÃO`) no log de eventos.
4. **Persistência de sessão e confirmação ao sair (RESOLVIDO na revisão pós-`v0.12.0`):** A sessão ativa agora é persistida atomicamente em `<app_data>/pid2hmi/session_project.json` (com restauração automática ao abrir e botões *Salvar* / *Nova* no cabeçalho) e fechar a janela com alterações não salvas/exportadas exibe confirmação explícita (`onCloseRequested` + `beforeunload`).
5. **Tipagem do campo `decision` (RESOLVIDO na revisão pós-`v0.12.0`):** O campo `Instrument.decision` foi migrado para o enum tipado `ReviewDecision` (`Accepted` / `Pending` / `Rejected`) em Rust e TypeScript, mantendo desserialização tolerante para dados legados.
6. **Dependência opcional `pdfium.dll` / OCR:** A renderização de alta resolução via PDFium no Stage 1 depende da biblioteca compartilhada `pdfium` em tempo de execução; sem ela, o Stage 1 usa fallback vetorial `pdf_oxide`. O OCR nativo depende de `Windows.Media.Ocr` (Windows 10/11), `tesseract` (Linux/macOS) ou compilação opcional `--features ocr`.

---

## 3. Crates Órfãos Removidos na `v0.15.7` (Decisão Arquitetural)

Os cinco crates anteriormente preservados sem consumo pelo binário desktop (`pid-pdf`, `pid-geom`, `pid-symbols`, `pid-assoc`, `pid-graph`), bem como os módulos legados mortos (`pid-tags/src/screen_gen.rs`, `pid-isa/src/registry.rs`, `pid-dxf/src/parser.rs`, `pid-dxf/src/block_resolver.rs`) e os 4 exportadores SCADA experimentais (`pid_pipeline/src/scada_export.rs`), foram **removidos na `v0.15.7`** por decisão arquitetural explícita, consolidando o monorepo em **8 crates ativos** focados exclusivamente no pipeline **Honeywell Experion PKS 4K / AVEVA PI Vision**.

---

## 4. Avisos Legais e Licenciamento (Regra 14)

- O projeto é distribuído sob licença **MIT** (`LICENSE`).
- A dependência `acadrust` (`0.6.9`, leitura de DXF/DWG) é licenciada sob **MPL-2.0** (copyleft por arquivo), aviso preservado integralmente no `README.md` e nos créditos do aplicativo.
- Nenhum aviso legal obrigatório conflitou com o requisito de neutralidade de cliente (`NEU-01`–`NEU-04`).

---

## 5. Atualização da Auditoria `v0.11.0` (`fix/semantic-safety-and-export-integrity`)

1. **AVEVA PI Vision (`PIV-01`–`PIV-06`) — `NÃO EXECUTADO`:** Continua não homologado operacionalmente em instância real do AVEVA PI Vision (ambiente Linux headless sem servidor PI Vision). Consulte o roteiro de posicionamento manual de objetos *Value* / *Multistate* sobre os boxes vazios `#F2F4F6` em [`docs/qa/TEST_PLAN.md`](TEST_PLAN.md#5-fase-13--protocolo-executável-de-validação-operacional-no-aveva-pi-vision).
2. **Escopo das verificações automatizadas do QA Gate:** A aprovação no `validate_export_pre_write` garante invariantes estruturais, semânticos e geométricos definidos no projeto (paridade de inventário/conexões, separação de domínios, caixas vazias, bijeção SVG × manifesto, escala `0.8`, limites de alarme ordenados, ausência de badges PSD/ESD não confirmados e escrita atômica), **sem** substituir revisão de engenharia de processo, matriz Causa & Efeito, estudo HAZOP/LOPA ou certificação formal ISA-101 / IEC 61511.
3. **Topologia padrão `Unverified`:** Modelos carregados sem confirmação humana explícita ou extraídos via VLM (mesmo com 100% dos tiles bem-sucedidos) iniciam como `TopologyConfidence::Unverified` e exigem ação explícita **Confirmar Topologia**; edições materiais posteriores na revisão invalidam automaticamente essa confirmação até nova revisão.
4. **Riscos residuais conhecidos (histórico `v0.11.0`):**
   - Campo `Instrument.decision` permanece como `String` na camada desktop (normalizado na entrada) para compatibilidade de serialização; migração para enum tipado fica planejada em fase futura.
   - Em P&IDs extremamente densos ou com conectividade vetorial não estruturada (importação offline CAD/PDF/OCR sem `ProcessGraph`), o layout depende de revisão manual da associação hidráulica (`AttachmentRef::Unassigned` por padrão).
   - Crates `pid-pdf`, `pid-geom`, `pid-symbols`, `pid-assoc` e `pid-graph` continuam preservados e testados no workspace sem consumo direto pelo binário `pid-desktop`.

---

## 6. Atualização da Auditoria `v0.12.0` (`feat/v012-audit-p1-p2-p3-improvements`)

1. **Itens da auditoria `v0.12.0` implementados (P1 #1–#3, P2 #4–#7, P3 #8–#10):**
   - Constantes visuais/geométricas centralizadas em `pid_pipeline::design_constants`, alinhamento tipográfico SVG ↔ raster (`DejaVu Sans`) e finalização unificada do Stage 3 (`finalize_layout_plan` com `junction_dots` e `line_hops` compartilhados entre layout plano e topológico).
   - Retry com backoff exponencial (respeitando `Retry-After`) para falhas transitórias HTTP (`408`/`429`/`5xx`) e rede no extrator VLM (`stage2_extract.rs`), sem nunca reenviar em `401`/`403` e sem vazar credenciais.
   - Migração de `decision` para enum tipado `ReviewDecision`, persistência atômica de sessão (`session_project.json`) com restauração automática, confirmação ao sair com alterações pendentes, paginação e agrupamento por camada/vínculo na Revisão, comparação lado a lado (`P&ID Original × Experion 4K`) na Prévia e validação ISA-5.1 inline via `pid-isa`.
2. **Escopo não executado / limitações remanescentes:**
   - **AVEVA PI Vision (`PIV-01`–`PIV-06`) — `NÃO EXECUTADO`:** homologação em servidor real do AVEVA PI Vision continua pendente fora do ambiente automatizado.
   - **P&ID real autorizado (`M10`) e inspeção visual humana (`VIS-07`) — `NÃO EXECUTADO`:** suíte automatizada cobre exclusivamente fixtures sintéticas e modelos oficiais de `templates/`.
   - **Reconstrução vetorial offline:** *(histórico `v0.12.0` — os 5 crates órfãos `pid-pdf`, `pid-geom`, `pid-symbols`, `pid-assoc` e `pid-graph` foram posteriormente removidos na `v0.15.7`; ver §3).*

---

## 7. Atualização da Auditoria Técnica `v0.15.4` (`fix/audit-v0.15.4`)

1. **Itens da auditoria `v0.15.4` resolvidos (`P2H-A1..A3`, `P2H-M1..M7`, `P2H-B1..B12`):**
   - **Segurança WebView, SSRF e IPC (Alta):** CSP restritiva ativada em `tauri.conf.json`, eliminação do único `dangerouslySetInnerHTML` (`ToolsView.tsx`), bloqueio de redirecionamentos HTTP 3xx (`reqwest::redirect::Policy::none()`) e validação rigorosa de URL/IP/RFC 1918/link-local/IPv4-mapped IPv6/credenciais em `stage2_extract.rs`, além de limites anti-OOM de página (`<= 100`), payload Base64 (`16 MiB`/tile, `128 MiB`/lote) e geometria finita em `ocr_pdf_tiles` e `augment_pdf_from_words`.
   - **Integridade, entradas externas, CSV e Supply Chain (Média):** escrita atômica com `sync_all()` e temporário único em `pid-tags/src/storage.rs` e `export.rs`, validação de sessão persistida (`MAX_SESSION_BYTES`, `schema_version`, erro explícito no log, bloqueio de UNC/dispositivo), helper `validate_local_import_path` para importação local/drag-and-drop, proteção anti-zip-bomb (`MAX_XLSX_UNCOMPRESSED_BYTES = 256 MiB`, `MAX_XLSX_ENTRIES = 2_000`) em `.xlsx`, neutralização anti-CSV Formula Injection em `pid-report` e `pid-cli`, registro explícito de erros de autosave sem descarte silencioso, pinning por SHA completo de todas as GitHub Actions, `cargo-deny` (`wildcards = "deny"`), `cargo-audit` (0 vulnerabilidades após migração `zip 9.9.0`) e `npm audit --audit-level=high` (0 vulnerabilidades após migração `pdfjs-dist 6.5.438`).
   - **Robustez e higiene (Baixa):** eliminação do bloco `unsafe` (`memmap2`) em `pid-dxf`, remoção de `.unwrap()` em `stage4_collision.rs` e `pdf.rs`, criação segura (`create_new(true)` + `0o600` Unix) do PNG temporário do Tesseract, verificação opcional de integridade SHA-256 (`PID2HMI_PDFIUM_SHA256`) no backend PDFium, teto `MAX_INGEST_PIXELS = 48_000_000` em `stage1_ingest.rs`, contagem por caracteres Unicode em `pid-tags/src/validation.rs`, throttle `requestAnimationFrame` + preservação de `aria-label` em `GlobalTooltipLayer.tsx`, e suporte UTF-8 correto para `"Título:"` em `extract_title_hint_from_text`.
2. **Limitações remanescentes registradas:**
   - **Assinatura Authenticode pública Windows:** releases públicos atuais no GitHub Actions permanecem sem assinatura Authenticode corporativa (CA pública / Trusted Signing), documentados em `docs/RELEASE_PROCEDURE.md`.
   - **Biblioteca externa `pdfium.dll` / `libpdfium.so`:** sem `PID2HMI_PDFIUM_SHA256` definido, o carregamento dinâmico não valida assinatura digital da DLL externa fornecida pelo operador.
   - **AVEVA PI Vision (`PIV-01`–`PIV-06`), P&ID real autorizado (`M10`) e inspeção visual humana (`VIS-07`):** permanecem `NÃO EXECUTADO` neste ambiente automatizado.
   - **Avisos `unmaintained` / `unsound` transitivos no `cargo-audit`:** `cargo-audit` reportou 0 vulnerabilidades de segurança em ambos os lockfiles; permanecem avisos informativos de crates transitivos upstream (ex.: `chrono`, `ttf-parser`, `zbus`/`zvariant`, `heapless` via ecossistema Tauri/PDFium) monitorados periodicamente.

---

## 8. Fechamento dos Resíduos da Auditoria & Melhorias HMI/OCR `v0.15.6` (`fix/audit-residuals-v0.15.6`)

1. **Itens residuais encerrados (`P2H-R1` a `P2H-R5`):**
   - **`P2H-R1` (Persistência sem descarte silencioso):** todas as gravações de `TagDatabase` (`upsert_tag_record`, `delete_tag_record`, `import_xlsx_smart_inner`, `commit_xlsx_import`, `import_json_smart_inner`) propagam falhas de I/O ao usuário sem mutar o estado em memória antes do sucesso em disco; `clear_session` e `set_auto_assign_settings` registram avisos explícitos no log e mantêm `has_unsaved_changes = true` em falha de disco.
   - **`P2H-R2` (Anti-SSRF pós-resolução DNS no VLM):** `SafeVlmDnsResolver` resolve e valida todos os `SocketAddr` com `validate_resolved_ip` antes da conexão HTTP, bloqueando DNS rebinding para metadata (`169.254.0.0/16`), RFC 1918, CGNAT, link-local, ULA, multicast, unspecified, IPv4-mapped IPv6 e loopback não autorizado.
   - **`P2H-R3` (Versionamento unificado):** todos os 13 crates do workspace `pid2hmi` herdam `version.workspace = true` (`0.15.6`) sincronizado com `pid-desktop` e `docs/RELEASE_PROCEDURE.md`.
   - **`P2H-R4` (Zero `.unwrap()` em produção + escrita atômica na CLI):** `pid-cli` utiliza `ensure_svg_tree` e `pid_pipeline::write_file_atomic`, zerando `.unwrap()` em código Rust de produção em todo o monorepo.
   - **`P2H-R5` (Gancho condicional Authenticode):** `release-on-tag.yml` assina binários e instaladores Windows com `signtool.exe` (SHA-256 + carimbo RFC 3161) antes do `SHA256SUMS.txt` quando `WINDOWS_SIGN_CERT_BASE64` e `WINDOWS_SIGN_CERT_PASSWORD` estão configurados, emitindo aviso explícito e prosseguindo sem falha quando ausentes.
2. **Melhorias de fidelidade HMI / OCR incorporadas na `v0.15.6`:**
   - Remoção automática de frases genéricas (`TITLE:`, `PIPING AND INSTRUMENTATION DIAGRAM`, `DIAGRAMA DE TUBULAÇÃO E INSTRUMENTAÇÃO`) do título exibido; preservação de conexões instrumento → linha após confirmação de topologia e OCR; supressão de duplicação do tag no rodapé dos cartões; posicionamento da legenda de PSV (`SET PEND.` / setpoint) livre da linha de flare; e extração espacial de alarmes `L`/`LL`/`H`/`HH` e sugestões `PSD`/`ESD`/`F&G` do desenho PDF/OCR com confirmação manual explícita (`SEG-P01` preservado).
3. **Limitações remanescentes:**
   - **Segredos de certificado Authenticode:** enquanto `WINDOWS_SIGN_CERT_BASE64` e `WINDOWS_SIGN_CERT_PASSWORD` não forem configurados nos Secrets do GitHub, os artefatos publicados continuarão não assinados (com aviso explícito no log do workflow).
   - **Confirmação humana obrigatória para `PSD`/`ESD`/`F&G` (`SEG-P01`):** por requisito estrito de segurança de processo, chamadas `PSD`/`ESD`/`F&G` detectadas automaticamente no desenho PDF/OCR entram como `SuggestedPending` e só renderizam badges estáticos e linhas de intertravamento após confirmação explícita do revisor (**Confirmar PSD/ESD** na Revisão, Prévia ou Exportação).
   - **AVEVA PI Vision (`PIV-01`–`PIV-06`), P&ID real autorizado (`M10`) e inspeção visual humana (`VIS-07`):** permanecem `NÃO EXECUTADO` no pipeline automatizado.

---

## 9. Auditoria Ultraprofunda & Saneamento Integral `v0.15.7` (`fix/audit-v0.15.7`)

1. **Achados resolvidos (`AUD-C01..C14`, `AUD-H01..H24`, `AUD-M01..M19`, `AUD-L01..L11`):**
   - **Segurança & Integridade:** verificação SHA-256 `PID2HMI_PDFIUM_SHA256` portada para `stage1_ingest.rs::bind_pdfium` sem carregamento implícito de `./`; sanitização de `job_id`, ampliação da blacklist SSRF IPv4/IPv6 e limite de resposta HTTP VLM; sanitização Windows (`CON`/`NUL`/etc.) em `sanitize_stem` e proteção anti-CSV Formula Injection com `trim_start()`.
   - **Arquitetura & Fluxo VLM:** remoção dos 5 crates órfãos (`pid-pdf`, `pid-graph`, `pid-assoc`, `pid-geom`, `pid-symbols`), módulos mortos (`screen_gen.rs`, `registry.rs`, `parser.rs`, `block_resolver.rs`) e 4 exportadores SCADA experimentais (`scada_export.rs`); extração opcional via VLM movida da Etapa 4 para a **Etapa 1** (com suporte a Ollama `localhost` sem API key) antes da Etapa 2 de revisão humana.
   - **Motor de Pipeline, QA Gate & OCR:** correção de `NON_INSTRUMENT_ABBREVS`, `classify_equipment_kind`, escala `PressureSetting` (MPa/kPa/bar), QA Gate de metrologia/bounds/tags mesmo com `process_graph: None`, válvulas verticais rotacionadas em `stage5_svg.rs`, eliminação de colisões/empilhamentos em layout (`* 0.0`, overflow de instrumentos, `nav_packages`, `motor_rect`, `return_to`), OCR com passe 270°, cache de engine, lotes por página e guardião `expected_source_revision`.
   - **Frontend, Templates & CI:** alinhamento de `TopologyVerification` e `OverlayBox` TS↔Rust, revalidação automática e bloqueio de botão no QA Gate (`ExportStep`), correção de `PreviewStep`/`ReviewStep`/`TagDatabaseView`/`FooterBar`/`GlobalTooltipLayer`/`ToolsView`, unificação dos templates oficiais (`VIT-101A` = `mm/s pk`, `LIT-102`), versão dinâmica em `StepperHeader`/`HelpAboutModals` e endurecimento do `release-on-tag.yml` (4 manifests + workspace principal + `THIRD-PARTY-NOTICES.txt`).
2. **Limitações remanescentes:**
   - **AVEVA PI Vision (`PIV-01`–`PIV-06`), P&ID real autorizado (`M10`) e inspeção visual humana (`VIS-07`):** permanecem `NÃO EXECUTADO` no pipeline automatizado.
   - **Assinatura Authenticode:** continua condicional aos Secrets `WINDOWS_SIGN_CERT_BASE64` e `WINDOWS_SIGN_CERT_PASSWORD`.

---

## 10. Auditoria Ultraprofunda & Remediação Integral `v0.15.8` (`fix/audit-v0.15.8`)

1. **Achados resolvidos (69 achados verificados: `V157-C01..C05`, `V157-H01..H20`, `V157-M01..M28`, `V157-L01..L16`):**
   - **Core Rust & Fidelidade P&ID → Sinótico:** correção de panic UTF-8 em `PressureSetting::parse_explicit`, guarda `SEG-P01` em desserialização/reconciliação VLM e QA Gate (`plan.signals`/`plan.nav_packages`), ampliação de `expected_tag_prefixes()` (`PIT`/`TIT`/`FIT`/`LIT`/`AIT`/`PG`/`TG`/`PAHH`/`PALL`/etc.), proteção contra panics `f64::clamp(min > max)` no layout, classificação de `ESV`/`PDV`/`PDCV` como válvulas, `ProcessGraph::from_hmi_model` preservando `OUT-RECYCLE`/`OUT-DRAIN1..3`/`DISCH-TEE`, correção de duplo stripping `MTEXT` (`pid-dxf`), `ImportMode::Merge` preservando status em células vazias, unidades canônicas (`barg`/`degC`) no template `pid-tags`, `RuptureDisc`/multi-PSV risers e limpeza de caracteres de controle XML 1.0.
   - **Backend Tauri & Segurança:** rejeição UNC/dispositivo e obrigatoriedade de `PID2HMI_PDFIUM_SHA256` em `pdfium_dir` customizado (auto-load restrito ao diretório do executável), preservação de `experion_model` e topologia confirmada em `confirm_pending_safety_suggestions_inner`, proteção anti-race cross-project (`source_revision`) + `decision = Pending` na extração VLM, erro explícito ao falhar carga de `tags_db.json`, sincronização integral `ProcessGraph`/`HmiModel` (`export.rs`), propagação de `PID2HMI_MAX_CAD_MB` (`1..=1024 MB`) até `pid-dxf`, correção de sinal `/Rotate 90`/`270` em PDF, `image::Limits` anti-decompression-bomb, validação de host loopback estrita, arquivos temporários `0o600` no OCR Linux, `Arc<SourceBackdrop>` e `block_in_place` na persistência de sessão.
   - **Frontend React/TypeScript:** correção de regressão `inspectNonce` no `ReviewStep`, lifecycle `pdfjs-dist`/OCR no `PreviewStep`, `aria-describedby` no `GlobalTooltipLayer`, drenagem de `setProjectName` antes de salvar/exportar sem consumir Undo, remoção do código morto `Golden Demo`, escape RFC-4180 no CSV de overlay, acessibilidade teclado e correções i18n.
   - **Assinatura Local Windows, CI & Licenças:** invocação direta de `node.exe` + `@tauri-apps/cli/tauri.js` em `Build-LocalSigned.ps1` (eliminando quebra `npx.cmd` e riscos `cmd.exe`), assinatura explícita para `-Bundles none`, preservação de exit codes sob `$ErrorActionPreference = 'Stop'`, limpeza segura em `-Renew`, timestamps RFC 3161 em `Test-LocalSignatures.ps1`, allowlist estrita em `run-ps.mjs`, assinatura Tauri `--config` antes do empacotamento NSIS/WiX em `release-on-tag.yml` (assinando também o `PID2HMI.exe` interno), guarda público exigindo `Status == Valid`, `THIRD-PARTY-NOTICES.txt` canônico (incluindo `option-ext 0.2.0` MPL-2.0 e atribuição CC BY 4.0) embutido em NSIS/WiX/ZIP portátil e reconciliação completa dos templates oficiais (`templates/`).
2. **Limitações remanescentes:**
   - **AVEVA PI Vision (`PIV-01`–`PIV-06`), P&ID real autorizado (`M10`) e inspeção visual humana (`VIS-07`):** permanecem `NÃO EXECUTADO` no pipeline automatizado.
   - **Assinatura Authenticode pública:** continua condicional aos Secrets `WINDOWS_SIGN_CERT_BASE64` e `WINDOWS_SIGN_CERT_PASSWORD`.


