# PID2HMI Desktop — Iced

App desktop do PID2HMI para importar P&IDs, revisar as tags extraídas, mapear funções HMI e exportar telas para plataformas SDCD/SCADA. Fica em `pid2hmi/apps/pid-iced`, num workspace Cargo próprio que usa os crates locais do workspace principal (`pid-dxf`, `pid-isa`, `pid-model`, `pid-dexpi`, `pid-ocr`, `pid-report`, `hmi-core` e os exportadores `hmi-export-*`).

## Situação

O app compila e passa nos testes em Windows MSVC e Linux, verificado pelo CI a cada push e pull request. O `Cargo.lock` está versionado. A interface gráfica em si não é exercitada pelo CI. Detalhes em [`PLATFORM_SUPPORT.md`](PLATFORM_SUPPORT.md).

Não use em planta sem validação independente: nenhuma exportação foi comissionada em uma plataforma de destino real.

## Compilar e executar

```sh
cd pid2hmi/apps/pid-iced
cargo fmt --all -- --check
cargo test --workspace --all-targets
cargo run --release                  # sem OCR
cargo run --release --features ocr   # com OCR (oar-ocr)
```

No Windows, acrescente `--target x86_64-pc-windows-msvc`. No Linux, instale antes as dependências listadas em [`PLATFORM_SUPPORT.md`](PLATFORM_SUPPORT.md). Para instaladores Windows, veja [`INSTALLER.md`](INSTALLER.md).

## Telas

13 telas: Visão geral, Projetos, Importar DXF/PDF, Revisão, Registro HMI, Unidades, Símbolos, Mapeamento, Prévia, Exportar, Qualidade, Atividade e Configurações. Interface em en-US e pt-BR, com temas claro e escuro.

## O que o app faz

- **DXF e DWG** via `pid-dxf` (`acadrust`): DXF ASCII e binário, DWG `AC10xx`, resolução de `BLOCKS`, `INSERT` e `ATTRIB` até 8 níveis de aninhamento.
- **PDF vetorial** em Rust puro com `pdf_oxide`, sem Poppler. Páginas escaneadas ou com texto em contornos são sinalizadas para OCR. Ver [`PDF_IMPORT.md`](PDF_IMPORT.md).
- **Imagem escaneada** (PNG, JPG, TIFF, BMP, WebP) com OCR `oar-ocr` PP-OCRv5, incluindo tags giradas 90°/270° (feature `ocr`).
- **Processamento em segundo plano**: importação, OCR, rasterização da prévia e exportação rodam em `tokio::task::spawn_blocking`, fora da thread da UI.
- **Revisão** por instrumento (pendente, aceito, rejeitado), com origem: camada, handle e coordenadas.
- **Registro HMI** (CSV) e **catálogo de unidades** (JSON), com prévia confirmável do mapeamento.
- **Prévia gráfica** em canvas com camadas em cache e zoom até 8×; símbolos SVG rasterizados por `resvg`.
- **Exportação** para FUXA, PI Vision (fundo estático e Custom Symbol), InTouch SVG, Rapid SCADA, DEXPI XML, JointJS, relatório de conferência e JSON do projeto, com filtro "somente aceitos" ou "não rejeitados".

## Exemplo sintético

Use os arquivos de `examples/`:

1. Importe `minimal.dxf` e confirme a substituição do projeto.
2. Carregue `registry.csv` em Registro HMI e, se quiser, `units.json` em Unidades.
3. Em Mapeamento: FIT tem vínculo único, PIT tem dois pares distintos e LIT tem uma linha futura, que não é aplicada.
4. Por padrão, PIT fica sem vínculo. Ao marcar a expansão, ele vira dois registros.
5. Prepare e confirme a prévia. Vínculos novos voltam para pendente.
6. Revise os instrumentos e exporte para os destinos desejados.

## Contratos de dados e salvaguardas

### Limites de importação

| Entrada | Limite padrão | Ajuste |
|---|---|---|
| DXF / DWG | 64 MB, até 20.000 candidatos | `PID2HMI_MAX_CAD_MB` (1–1024) |
| PDF | 64 MB, 100 páginas, 200.000 palavras, 2.000 candidatos | `PID2HMI_MAX_PDF_MB` |
| CSV do registro / JSON do catálogo | 16 MB | — |

Os limites são salvaguardas, não resultados de benchmark. Uma importação com falha preserva o projeto atual.

### Registro HMI (CSV)

Colunas obrigatórias: `tag_no_norm,function_tag_norm,unit_canonical,description,status`. Até 10.000 linhas.

- Tag e função são normalizadas por `pid-isa` (`parse_tag` / `full_code`).
- `Active`/`Ativo` é aplicado. `Struck`/`Tachado`/`Excluído` e `Future`/`Future Scope` ficam visíveis, mas não são aplicados.
- Pares função/unidade idênticos são agrupados; múltiplos pares distintos só são expandidos de forma explícita.
- Vínculos já preenchidos são preservados.
- Função HMI e unidade nunca são deduzidas da geometria ou das letras da tag.

### Catálogo de unidades (JSON)

Objeto `units` com `canonical` e `aliases`, entre 1 e 1.000 unidades, com rótulos e aliases únicos e não vazios. A correspondência diferencia maiúsculas e minúsculas e remove espaços nas pontas. Não há conversão numérica: `bar` e `barg` são distintos, e unidade vazia significa "não especificada". O catálogo inicial é ilustrativo, não normativo. Substituir o catálogo limpa o registro carregado.

### JSON do projeto

O JSON do desktop usa DTOs próprios e não é o mesmo formato do `PidModel` da CLI. Registro, catálogo e histórico não entram no JSON salvo; guarde os arquivos de origem separadamente.

## Limitações conhecidas

- O campo `decision` ainda é texto (`"accepted"`, `"pending"`, `"rejected"`); a migração para enum tipado está pendente.
- O mecanismo antigo de mapeamento (`domain::enrich`) ainda convive com o novo.
- Fechar a janela com alterações não salvas não pede confirmação.
- Listas de revisão, prévia, registro e mapeamento não são paginadas.
- Sem restauração de projeto, undo ou preferências persistentes de idioma e tema.
- Histórico de atividade só em memória, sem autenticação nem auditoria persistente.
- Sem conexão com a planta, controle ao vivo ou telemetria.
