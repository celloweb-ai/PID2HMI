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

## OCR para P&IDs escaneados (`oar-ocr 0.11.1`, Apache-2.0)

- Suporte opcional habilitado via feature flag `--features ocr` (no `pid-iced`) ou `--features oar-ocr` (no crate `pid-ocr`).
- Pipeline configurado para **PP-OCRv5** (`PP-OCRv5_mobile_det.onnx`, `PP-OCRv5_mobile_rec.onnx`, `ppocrv5_dict.txt`) combinado com **PP-LCNet_x1_0_textline_ori** (`PP-LCNet_x1_0_textline_ori.onnx`) para leitura de tags rotacionados em **90°/270°**.
- Defina `PID2HMI_OCR_MODELS_DIR` apontando para o diretório contendo os arquivos ONNX e o dicionário.
- Tags extraídas permanecem no estado `pending` para conferência de engenharia; função HMI e unidade nunca são inferidas automaticamente.
- Referências: https://crates.io/crates/pdf_oxide/0.3.78 · https://crates.io/crates/oar-ocr/0.11.1
