# Documentação dos Módulos — PID2HMI

O repositório é composto por **13 crates** no workspace principal (`pid2hmi/Cargo.toml`) e **1 aplicação desktop** em workspace independente (`pid2hmi/apps/pid-desktop/src-tauri`).

---

## Ingestão e Extração

### `pid-dxf` — Leitura de DXF e DWG
Responsável por ler arquivos DXF (ASCII e binário) e DWG (`AC10xx`) via `acadrust` e `memmap2`, resolvendo blocos aninhados, entidades, camadas e atributos.
- `acadrust_adapter`: leitura DXF/DWG e expansão de `BLOCKS`, `INSERT` e `ATTRIB`
- `parser`, `drawing`, `entity`, `block_resolver`, `error`: modelo de entidades CAD e resolução hierárquica

### `pid-pdf` — Entrada PDF (vetorial e raster)
Abstração para leitura de texto vetorial e rasterização de páginas PDF (com backend opcional `pdfium-render` via feature `pdfium`).

### `pid-ocr` — OCR de P&IDs Escaneados
Extração de tags ISA-5.1 a partir de spans OCR, incluindo tratamento de textos rotacionados 90°/270° (feature opcional `oar-ocr` com PP-OCRv5 + classificador de orientação).

### `pid-geom` — Geometria 2D
Primitivas geométricas 2D (`point`, `segment`) e índice espacial R\*-tree (`rtree` sobre `rstar`) para consultas de proximidade.

---

## Semântica ISA-5.1, Símbolos e Modelo

### `pid-isa` — Tags ISA-5.1 e Registro HMI
Parser, normalizador, scanner e registro de mapeamento HMI conforme ISA-5.1.
- `tag`: estrutura `IsaTag`, decomposição em área/unidade/sequência e normalização
- `scan`: varredura de tags em textos técnicos e atributos CAD
- `tables`, `validator`: tabelas de letras ISA-5.1 e validação sintática
- `registry`: registro CSV de mapeamento tag → função HMI / unidade

### `pid-symbols` — Dicionário de Símbolos e Catálogo HMI
Carrega dicionários de símbolos ISA-5.1 e legendas de projeto em YAML, reconhece símbolos e fornece o catálogo de shapes HMI (`data/hmi_catalog.yaml`).
- `dictionary`, `yaml`, `pid_legends`, `hmi_catalog`: catálogos e legendas configuráveis
- `recognizer`, `confidence`: reconhecimento de símbolos e pontuação de confiança

### `pid-assoc` — Associação Tag–Símbolo
Associa tags extraídas aos símbolos identificados por proximidade espacial, com confiança e rastreabilidade (`associator`).

### `pid-graph` — Grafo de Conectividade
Constrói o grafo de conectividade de linhas e equipamentos do P&ID utilizando `petgraph` e `geo` (`connectivity`).

### `pid-model` — Modelo Intermediário
Modelo intermediário plataforma-agnóstico (`PidModel`, `Instrument`, `Decision`) consumido por `pid-report` e pela pipeline de conversão.

### `pid-tags` — Base de Tags Excel, Regras Experion PKS / ASM e Telas Normalizadas
Gerenciamento da base de tags de engenharia e conformidade visual ISA-101 / ASM Silver:
- Importação/exportação `.xlsx` (`calamine` / `rust_xlsxwriter`) com detecção automática de colunas, validação `LL < L < H < HH` e status (`Active`, `Inactive`, `Struck`, `Future`)
- `hmi_rules` + `assets/experion_asm_rules.json`: regras de formatação de PV (`D3`/`D2`/`D1`/`D0`), whitelist de unidades, atuadores de segurança (`ESD`/`PSD`/`FGS`) e auditoria de conformidade QA
- `screen_gen`: gerador de telas HMI normalizadas em SVG (`1908×1032`, fundo `#C0C0C0`) com caixas PV vazias (`data-pv-slot="true"`) prontas para inserção manual no AVEVA PI Vision

---

## Pipeline 4K Experion PKS & AVEVA PI Vision

### `pid_pipeline` — Pipeline End-to-End em 6 Estágios
Converte P&IDs (DXF/DWG, PDF, imagem ou `HmiModel` JSON) em fundos de tela estáticos Honeywell Experion PKS 4K prontos para **AVEVA PI Vision**:
1. `stage1_ingest`: renderização de alta resolução (`>= 5600 px`) com 8 tiles sobrepostos (PDFium) ou fallback vetorial puro em Rust (`pdf_oxide`) e imagens raster (PNG/JPG/TIFF/BMP/WebP)
2. `stage2_extract`: extração semântica paralela via VLM (JSON estruturado) ou modo offline preservando coordenadas espaciais `(x_norm, y_norm)` + reconciliação e validação topológica
3. `stage3_layout`: normalização espacial ISA-101 em canvas 4K (`3840×2160`), raias Y canônicas e roteamento Manhattan 90°
4. `stage4_collision`: solver determinístico de colisões de caixas e rótulos (até 8 iterações) com `LayoutAudit`
5. `stage5_svg`: gerador SVG em 9 camadas com equipamentos 2.5D, caixas vazias `#F2F4F6` para valores manuais no AVEVA PI Vision, validação XML (IDs únicos, ordenação de camadas, limite ≤ 2 MB) e `OverlayManifest` (`*_overlay_map.json`)
6. `stage6_export`: rasterização RGB8 de passo único em PNG lossless e JPG alta qualidade (`3840×2160` e `3072×1806`) via `resvg`/`tiny-skia` com fontes DejaVu embarcadas + empacotamento `.zip` (6 arquivos: SVG, 2 PNGs, 2 JPGs, JSON)

### `pid-report` — Relatório de Conferência
Gera resumo de cobertura (`ConferenceReport`) e matriz de rastreabilidade (`TraceabilityMatrix`) em CSV e TXT.

---

## Interfaces (CLI e Desktop)

### `pid-cli` — Interface de Linha de Comando
CLI em `clap` 4 com os subcomandos:
- `parse`: lê DXF/DWG e grava `PidModel` em JSON
- `experion`: gera pacote `.zip` e/ou arquivos individuais `.svg`, `.png` e `.jpg` compatíveis com AVEVA PI Vision via `pid_pipeline`
- `report`: gera relatório de cobertura a partir de `model.json`

### `apps/pid-desktop` — App Desktop Principal (Tauri v2 + React 19)
Interface moderna (`v0.15.3`, Industrial Neumorphism Claro/Escuro) em Tauri v2 + React 19 + Tailwind + motor 100% Rust (`src-tauri`):
- Fluxo guiado em 4 passos (**Importar → Revisar → Prévia e Experion 4K → Exportar PI Vision**) + **Base Excel** + **Qualidade**
- Importação unificada de PDF, DXF, DWG, imagens, Excel (`.xlsx`), Registro HMI (`.csv`) e JSON (Catálogo de Unidades, Modelo `HmiModel`, Base de Tags)
- Adição manual de tags (`+ Adicionar Tag`), tabela copiável **Boxes PI Vision** (CSV/JSON), ponte vetorial `pdfjs-dist` e OCR offline nativo (`Windows.Media.Ocr`, `oar-ocr` ou `tesseract`)
- Exportação exclusiva para fundos de tela **AVEVA PI Vision** em **SVG 4K (≤ 2 MB), PNG (`3072×1806` & `3840×2160`), JPG (`3072×1806` & `3840×2160`) e pacote `.zip`**

---

## Pastas Auxiliares

- `templates/`: modelos oficiais prontos para importação (`.csv`, `.json`, `.xlsx`, `.dxf`) com guia de validação
- `exemplo_fpso/`: DXF sintético de topsides de FPSO com script `executar.sh` e configurações YAML
- `docs/`: guia de símbolos ISA-5.1 (`simbolos-hmi-isa-5-1.md`, `simbolos_hmi_isa51.yaml`) e ilustrações
