# Documentação dos Módulos — PID2HMI

O repositório é composto por **20 crates** no workspace principal (`pid2hmi/Cargo.toml`) e **2 aplicações desktop** em workspaces independentes (`pid2hmi/apps/pid-desktop/src-tauri` e `pid2hmi/apps/pid-iced`).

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
Carrega dicionários de símbolos ISA-5.1 e legendas de projeto em YAML, reconhece símbolos e fornece o catálogo de shapes HMI.
- `dictionary`, `yaml`, `pid_legends`, `hmi_catalog`: catálogos e legendas configuráveis
- `recognizer`, `confidence`: reconhecimento de símbolos e pontuação de confiança

### `pid-assoc` — Associação Tag–Símbolo
Associa tags extraídas aos símbolos identificados por proximidade espacial, com confiança e rastreabilidade (`associator`).

### `pid-graph` — Grafo de Conectividade
Constrói o grafo de conectividade de linhas e equipamentos do P&ID utilizando `petgraph` e `geo` (`connectivity`).

### `pid-model` — Modelo Intermediário
Modelo intermediário plataforma-agnóstico (`PidModel`, `Instrument`, `Decision`) consumido por todos os exportadores.

### `pid-tags` — Base de Tags Excel, Regras UARU e Telas Normalizadas
Gerenciamento da base de tags de engenharia e conformidade visual ISA-101 / ASM Silver:
- Importação/exportação `.xlsx` (`calamine` / `rust_xlsxwriter`) com detecção automática de colunas e status (`Active`, `Inactive`, `Struck`, `Future`)
- `uaru_rules` + `assets/uaru_rules.json`: regras de formatação de PV (`D3`/`D2`/`D1`/`D0`), whitelist de unidades, atuadores de segurança PROC-08 (`ESD`/`PSD`/`FGS`) e auditoria de conformidade QA
- `screen_gen`: gerador de telas HMI normalizadas em SVG (`1908×1032`, fundo `#C0C0C0`)

---

## Pipeline 4K Experion PKS & PI Vision

### `pid_pipeline` — Pipeline End-to-End em 6 Estágios
Converte P&IDs (PDF/imagem ou `HmiModel`) em pacote pronto para Honeywell Experion PKS 4K e AVEVA PI Vision:
1. `stage1_ingest`: renderização de alta resolução (`>= 5600 px`) com 8 tiles sobrepostos (PDFium) ou fallback vetorial puro em Rust (`pdf_oxide`)
2. `stage2_extract`: extração semântica paralela via VLM (JSON estruturado) ou modo offline + reconciliação e validação topológica
3. `stage3_layout`: normalização espacial ISA-101 em canvas 4K (`3840×2160`), raias Y canônicas e roteamento Manhattan 90°
4. `stage4_collision`: solver determinístico de colisões de caixas e rótulos (até 8 iterações) com `LayoutAudit`
5. `stage5_svg`: gerador SVG em 9 camadas com gradientes metálicos 2.5D, validação XML (IDs únicos, ordenação de camadas, limite ≤ 2 MB para PI Vision) e `OverlayManifest`
6. `stage6_export`: rasterização RGB8 de passo único em PNG lossless e JPG alta qualidade (`3840×2160` e `3072×1806`) via `resvg`/`tiny-skia` com fontes DejaVu embarcadas + empacotamento `.zip` (6 arquivos: SVG, 2 PNGs, 2 JPGs, JSON)

---

## Exportadores HMI e Relatórios

### `hmi-core` — Núcleo HMI
Define o trait `Exporter`, `ExportOptions` (filtragem `only_accepted` / `skip_rejected`, metadados), mapeamento de destinos (`mapping`) e bindings (`binding`).

### `hmi-export-pivision` — AVEVA PI Vision
Gera fundo estático SVG validado (≤ 2 MB) + listas `tags.csv`/`tags.json`, além do pacote **Custom Symbol** (controller AngularJS + template/config HTML).

### `hmi-export-fuxa` — FUXA (≥ 1.3.6)
Gera widgets SVG dinâmicos com bloco `//!export-start` / `//!export-end` (`_pn_`, `_ps_`, `_pc_`) e hooks `putValue`/`postValue`.

### `hmi-export-rapidscada` — Rapid SCADA
Gera o par `fundo.svg` + `esquema.xml` (`<SchemeView>`) para o Scheme Editor e mantém o formato legado `.mim`.

### `hmi-export-svg` — SVG Genérico e AVEVA InTouch
Gera SVG genérico (`SvgExporter`) e SVG agrupado por camada/símbolo para importação no AVEVA InTouch Industrial Graphics (`InTouchSvgExporter`).

### `hmi-export-jointjs` — JointJS
Exporta diagrama JSON compatível com JointJS (`JointJsExporter`).

### `pid-dexpi` — DEXPI 2.0.1 XML
Serializador clean-room em `quick-xml` para intercâmbio no padrão DEXPI 2.0.1 (`PlantModel` / `ProcessInstrumentationFunctions`).

### `pid-report` — Relatório de Conferência
Gera resumo de cobertura (`ConferenceReport`) e matriz de rastreabilidade (`TraceabilityMatrix`) em CSV e TXT.

---

## Interfaces (CLI e Desktop)

### `pid-cli` — Interface de Linha de Comando
CLI em `clap` 4 com os subcomandos:
- `parse`: lê DXF/DWG e grava `PidModel` em JSON
- `convert`: exporta para `pivision`, `fuxa`, `rapidscada`, `svg`, `intouch`, `jointjs` ou `dexpi`
- `report`: gera relatório de cobertura a partir de `model.json`
- `experion`: gera o pacote `.zip` 4K Experion PKS + AVEVA PI Vision via `pid_pipeline`

### `apps/pid-desktop` — App Desktop Principal (Tauri v2 + React)
Interface moderna (v0.5.0) em Tauri v2 + React 19 + Tailwind + motor 100% Rust (`src-tauri`):
- Fluxo guiado em 4 passos (Importar → Revisar → Prévia visual CAD/PDF/Imagem/Experion 4K com guias PI Vision → Exportar) + Base de Tags Excel e Ferramentas/Auditoria UARU
- Ponte vetorial `pdfjs-dist` + OCR offline nativo (`Windows.Media.Ocr` no Windows 10/11, `oar-ocr` opcional ou `tesseract` CLI no Linux/macOS)
- Desfazer (Undo) de alterações/importações e exportação exclusiva para fundos de tela **AVEVA PI Vision** em **SVG 4K (≤ 2 MB), PNG (`3072×1806` & `3840×2160`), JPG (`3072×1806` & `3840×2160`) e pacote `.zip`**

### `apps/pid-iced` — App Desktop Nativo (Iced 0.14)
Interface desktop alternativa em Rust puro (workspace separado `pid2hmi/apps/pid-iced`, v0.1.3), mantida para ambientes sem WebView.

---

## Pastas Auxiliares

- `integracao/`: ponte entre `PidModel` e o projeto `pi-vision-display-extractor`
- `exemplo_fpso/`: DXF sintético de topsides de FPSO com configurações YAML e referência esperada
- `docs/`: guia de símbolos ISA-5.1 (`simbolos-hmi-isa-5-1.md`, `simbolos_hmi_isa51.yaml`), tour offline da interface (`ui-tour.html`) e exemplos visuais
