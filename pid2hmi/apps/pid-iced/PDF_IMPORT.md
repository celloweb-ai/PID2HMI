# Importação nativa de PDF vetorial no P&Id2HMI (`pdf_oxide 0.3.78`)

A importação de PDF no **P&Id2HMI** (`pid-iced`) utiliza a biblioteca pura em Rust `pdf_oxide 0.3.78` (`MIT OR Apache-2.0`), sem dependência externa de Poppler (`pdftotext`) no PATH em Windows ou Linux.

## Capacidades atuais (Fase 2.1)

- Leitura de PDFs vetoriais diretamente em memória ou disco (limite padrão de 64 MB, configurável via `PID2HMI_MAX_PDF_MB`, até 100 páginas).
- Extração nativa de spans de texto com bounding boxes (`extract_spans`) normalizados para coordenadas topo-esquerda (`pt`, eixo Y para baixo).
- Contabilização de caminhos vetoriais por página (`extract_paths`) para suporte à classificação de conteúdo.
- Detecção automática de necessidade de OCR:
  - Páginas escaneadas ou mistas via classificador nativo `classify_page` do `pdf_oxide`.
  - **Texto traçado (contornos vetoriais)**: páginas sem texto extraído e com 1.000 ou mais caminhos vetoriais curtos (≤ 18 pt) sinalizam explicitamente a necessidade de OCR.
- Associação espacial de tags divididas em duas linhas dentro da bolha (ex.: `PIT` acima de `3326-41`) com descarte conservador de casos ambíguos e preservação de tags compostas para revisão humana.
- Execução assíncrona fora da thread principal da UI (`tokio::task::spawn_blocking`).

## Limites conhecidos

- OCR para PDFs escaneados ou texto traçado está previsto para a Fase 3 (`oar-ocr`).
- Tags extraídas permanecem no estado `pending` para conferência de engenharia; função HMI e unidade nunca são inferidas automaticamente.
- Referência da biblioteca: https://crates.io/crates/pdf_oxide/0.3.78
