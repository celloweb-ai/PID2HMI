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
4. **Persistência de sessão:** O projeto P&ID aberto em memória não é persistido automaticamente ao fechar a janela, e fechar a janela com edições não exportadas não exibe diálogo de confirmação. A Base de Tags (`.json` local) é persistida separadamente.
5. **Tipagem do campo `decision`:** Na camada desktop (`domain::Instrument`), o campo `decision` ainda é representado como `String` (`"accepted"` / `"pending"` / `"rejected"`), com normalização centralizada na entrada.
6. **Dependência opcional `pdfium.dll` / OCR:** A renderização de alta resolução via PDFium no Stage 1 depende da biblioteca compartilhada `pdfium` em tempo de execução; sem ela, o Stage 1 usa fallback vetorial `pdf_oxide`. O OCR nativo depende de `Windows.Media.Ocr` (Windows 10/11), `tesseract` (Linux/macOS) ou compilação opcional `--features ocr`.

---

## 3. Crates do Workspace Preservados sem Consumo Direto pelo Desktop (Regra 5)

Os cinco crates abaixo possuem testes unitários/de integração ativos no workspace `pid2hmi/`, porém não são chamados diretamente pelo binário `pid-desktop`:

- `pid-pdf` (classificação de páginas PDF e extração de caminhos vetoriais)
- `pid-geom` (primitivas geométricas e índice espacial)
- `pid-symbols` (dicionário de 43 famílias ISA-5.1 e catálogo de 80 shapes HMI)
- `pid-assoc` (associação geométrica de tags e elementos)
- `pid-graph` (estrutura de grafo topológico de tubulações)

Conforme a **Regra 5**, estes crates **não** foram removidos nesta entrega porque preservam blocos testados relevantes para evolução futura (em particular, recuperação real de conectividade vetorial offline via `pid-graph`/`pid-geom`/`pid-assoc`). Uma eventual remoção ou consolidação exige decisão explícita de arquitetura.

---

## 4. Avisos Legais e Licenciamento (Regra 14)

- O projeto é distribuído sob licença **MIT** (`LICENSE`).
- A dependência `acadrust` (`0.6.9`, leitura de DXF/DWG) é licenciada sob **MPL-2.0** (copyleft por arquivo), aviso preservado integralmente no `README.md` e nos créditos do aplicativo.
- Nenhum aviso legal obrigatório conflitou com o requisito de neutralidade de cliente (`NEU-01`–`NEU-04`).
