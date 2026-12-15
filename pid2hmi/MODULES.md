# Documentação dos Módulos — PID2HMI

O repositório é composto por **8 crates** no workspace principal (`pid2hmi/Cargo.toml`) e **1 aplicação desktop** em workspace independente (`pid2hmi/apps/pid-desktop/src-tauri`).

---

## Ingestão e Extração

### `pid-dxf` — Leitura de DXF e DWG
Responsável por ler arquivos DXF (ASCII e binário) e DWG (`AC10xx`) via `acadrust` em Rust seguro (zero `unsafe`), resolvendo blocos aninhados, entidades, camadas, atributos e anotações.
- `acadrust_adapter`: leitura DXF/DWG e expansão de `BLOCKS`, `INSERT`, `ATTRIB`, `MTEXT`, `LEADER`/`MULTILEADER` e `DIMENSION`
- `drawing`, `entity`, `error`: modelo de entidades CAD

### `pid-ocr` — OCR de P&IDs Escaneados
Extração de tags ISA-5.1 a partir de spans OCR, incluindo tratamento de textos rotacionados 90°/270° (feature opcional `oar-ocr` com PP-OCRv5 + classificador de orientação).

---

## Semântica ISA-5.1 e Modelo

### `pid-isa` — Tags ISA-5.1
Parser, normalizador, scanner e validador de tags conforme ISA-5.1.
- `tag`: estrutura `IsaTag`, decomposição em área/unidade/sequência e normalização
- `scan`: varredura de tags em textos técnicos e atributos CAD
- `tables`, `validator`: tabelas de letras ISA-5.1 e validação sintática

### `pid-model` — Modelo Intermediário
Modelo intermediário plataforma-agnóstico (`PidModel`, `Instrument`, `Decision`) consumido por `pid-report` e pela CLI.

### `pid-tags` — Base de Tags Excel e Regras Experion PKS / ASM
Gerenciamento da base de tags de engenharia e conformidade visual ISA-101 / ASM Silver:
- Importação/exportação `.xlsx` (`calamine` / `rust_xlsxwriter`) com detecção automática de colunas, validação `LL < L < H < HH` (inclusive pós-merge), proteção anti-zip-bomb e status (`Active`, `Inactive`, `Struck`, `Future`)
- `hmi_rules` + `assets/experion_asm_rules.json`: regras de formatação de PV (`D3`/`D2`/`D1`/`D0`), whitelist de unidades, atuadores de segurança (`ESD`/`PSD`/`FGS`) e auditoria de conformidade QA

---

## Pipeline 4K Experion PKS & AVEVA PI Vision

### `pid_pipeline` — Pipeline End-to-End em 6 Estágios
Converte P&IDs (DXF/DWG, PDF, imagem ou `HmiModel` JSON) em fundos de tela estáticos Honeywell Experion PKS 4K prontos para **AVEVA PI Vision**:
1. `stage1_ingest`: renderização de alta resolução (`>= 5600 px`) com tiles sobrepostos sem pontos cegos (PDFium opcional com verificação opcional SHA-256 `PID2HMI_PDFIUM_SHA256`) ou fallback vetorial puro em Rust (`pdf_oxide`) e imagens raster (PNG/JPG/TIFF/BMP/WebP)
2. `stage2_extract`: extração semântica paralela via VLM (JSON estruturado, suportando HTTPS remoto ou Ollama local sem API key, anti-SSRF pós-DNS) ou modo offline preservando coordenadas espaciais `(x_norm, y_norm)` + reconciliação e validação topológica
3. `stage3_layout` / `stage3_topology_layout`: normalização espacial ISA-101 em canvas 4K (`3840×2160`), raias Y canônicas, roteamento Manhattan 90° e `process_graph`
4. `stage4_collision`: solver determinístico de colisões de caixas, rótulos e sinais com `LayoutAudit`
5. `stage5_svg`: gerador SVG em 9 camadas com equipamentos 2.5D, válvulas horizontais/verticais, caixas vazias `#F2F4F6` para valores manuais no AVEVA PI Vision, validação XML (IDs únicos, ordenação de camadas, limite ≤ 2 MB) e `OverlayManifest` (`*_overlay_map.json`)
6. `stage6_export` + `qa_gate`: QA Gate bloqueante pré-gravação (incluindo metrologia estrita `bar ≠ bara ≠ barg`, segurança, bounds e bijeção SVG × manifesto), rasterização RGB8 de passo único em PNG lossless e JPG alta qualidade (`3840×2160` e `3072×1806`) via `resvg`/`tiny-skia` com fontes DejaVu embarcadas + escrita atômica e empacotamento `.zip` (6 arquivos: SVG, 2 PNGs, 2 JPGs, JSON)

### `pid-report` — Relatório de Conferência
Gera resumo de cobertura (`ConferenceReport`) e matriz de rastreabilidade (`TraceabilityMatrix`) em CSV (com proteção anti-CSV Formula Injection) e TXT.

---

## Interfaces (CLI e Desktop)

### `pid-cli` — Interface de Linha de Comando
CLI em `clap` 4 com os subcomandos:
- `parse`: lê DXF/DWG e grava `PidModel` em JSON
- `experion`: gera pacote `.zip` e/ou arquivos individuais `.svg`, `.png` e `.jpg` compatíveis com AVEVA PI Vision via `pid_pipeline`
- `report`: gera relatório de cobertura e matriz de rastreabilidade (`CSV` / `TXT`) a partir de `model.json`
- `template-xlsx`: gera a planilha Excel modelo oficial (`.xlsx`) via `pid-tags`

### `apps/pid-desktop` — App Desktop Principal (Tauri v2 + React 19)
Interface moderna (`v0.15.7`, Industrial Neumorphism Claro/Escuro) em Tauri v2 + React 19 + Tailwind + motor 100% Rust (`src-tauri`):
- Fluxo guiado em 4 passos (**Importar → Revisar → Prévia e Experion 4K → Exportar PI Vision**) + **Base Excel** + **Qualidade**
- Extração VLM opcional localizada na **Etapa 1** (antes da Etapa 2 de revisão humana) para garantir que a Etapa 4 sempre exporte fielmente o projeto revisado
- Importação unificada de PDF, DXF, DWG, imagens, Excel (`.xlsx`), Registro HMI (`.csv`) e JSON (Catálogo de Unidades, Modelo `HmiModel`, Base de Tags)
- Adição manual de tags (`+ Adicionar Tag`), tabela copiável **Boxes PI Vision** (CSV/JSON), ponte vetorial `pdfjs-dist` e OCR offline nativo (`Windows.Media.Ocr`, `oar-ocr` ou `tesseract`)
- Exportação exclusiva para fundos de tela **AVEVA PI Vision** em **SVG 4K (≤ 2 MB), PNG (`3072×1806` & `3840×2160`), JPG (`3072×1806` & `3840×2160`) e pacote `.zip`**

---

## Pastas Auxiliares

- `templates/`: modelos oficiais prontos para importação (`.csv`, `.json`, `.xlsx`, `.dxf`) com guia de validação
- `exemplo_fpso/`: DXF sintético mínimo de topsides de FPSO com script `executar.sh`
- `docs/`: manual de utilização, guia de símbolos ISA-5.1 (`simbolos-hmi-isa-5-1.md`, `simbolos_hmi_isa51.yaml`), QA e ilustrações
