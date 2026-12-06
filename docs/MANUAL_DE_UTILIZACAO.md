# Manual de Utilização — PID2HMI (pid-desktop v0.6.0)

> Aviso: nenhuma exportação foi comissionada em planta real. Valide todo arquivo gerado no ambiente de destino antes de qualquer uso operacional. Este manual descreve o fluxo conforme a documentação do projeto; nomes de botões e abas podem variar entre versões.

## 1. Introdução

O PID2HMI converte P&IDs em telas HMI para AVEVA PI Vision e Honeywell Experion PKS. O engenheiro importa o desenho, revisa as tags extraídas e exporta o pacote.

**Público:** engenheiros de instrumentação, automação e HMI. **Fora do escopo:** lógica de controle, alarmes em runtime, SIF e conexão com a planta.

## 2. Requisitos e instalação

### 2.1 Windows (recomendado)

1. Abra a página de Releases do repositório e escolha a versão mais recente.
2. Baixe o instalador `.exe` (NSIS), o `.msi` (WiX) ou o ZIP portátil.
3. Confira o SHA-256 publicado na release.
4. Instale e abra o PID2HMI.

O OCR nativo (`Windows.Media.Ocr`) funciona no Windows 10/11 sem downloads extras.

### 2.2 Compilação a partir do código

```sh
git clone https://github.com/celloweb-ai/pid2hmi.git
cd pid2hmi/pid2hmi/apps/pid-desktop
npm ci
npm run tauri dev
```

No Linux, instale antes: `libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libssl-dev libsoup-3.0-dev libjavascriptcoregtk-4.1-dev pkg-config`. Para PDF via PDFium, disponibilize a biblioteca compartilhada do PDFium. Para OCR no Linux/macOS, instale o `tesseract` ou compile com `--features ocr`.

## 3. Preparação dos dados

| Arquivo | Formatos | Limite padrão |
|---|---|---|
| P&ID CAD | DXF (ASCII/binário), DWG | 64 MB, 20.000 candidatos (`PID2HMI_MAX_CAD_MB`, 1–1024) |
| P&ID PDF | PDF vetorial, híbrido ou com SHX | 64 MB, 100 páginas, 200.000 palavras, 2.000 candidatos (`PID2HMI_MAX_PDF_MB`) |
| P&ID escaneado | PNG, JPG, TIFF, BMP, WebP | OCR offline |
| Base de tags | `.xlsx` | — |
| Registro HMI | `.csv` | 16 MB |
| Catálogo de unidades | `.json` | 16 MB |

Os limites são salvaguardas, não resultados de benchmark. Para modelos OCR em pasta própria, use `PID2HMI_OCR_MODELS_DIR`.

**Boas práticas antes de começar:** prefira DXF/DWG ou PDF vetorial a imagens; tenha a legenda do projeto e a lista de tags (Excel) à mão; padronize colunas da planilha (tag, descrição, unidade, faixa, alarmes).

## 4. Visão da interface

O app tem quatro passos principais — **Importar, Revisar, Prévia e Exportar** — mais as áreas **Base de Tags Excel** e **Ferramentas / Auditoria UARU**. O idioma (pt-BR/en-US) e o tema (claro/escuro) são ajustáveis nas preferências.

## 5. Passo a passo

### 5.1 Importar

1. Arraste o arquivo para a janela ou use o seletor unificado.
2. Importe a planilha `.xlsx` na Base de Tags, o `registry.csv` no Registro HMI e o `units.json` em Unidades.
3. Nas preferências de importação, decida se mantém ativa a heurística ISA-5.1 (`allow_isa_heuristic`).

**Prioridade na identificação de tags:** 1) Base de Tags, 2) Registro HMI, 3) heurística ISA-5.1. A legenda do projeto prevalece sobre heurísticas genéricas.

### 5.2 Revisar

1. Percorra a lista de instrumentos extraídos (tag, símbolo, origem, confiança).
2. Marque cada item como aceito, pendente ou rejeitado.
3. Confira unidades, faixas e alarmes.
4. Dê atenção a itens de baixa confiança e a tags reconhecidas só pela sintaxe: isso não prova validade semântica.

### 5.3 Prévia

1. Confira o alinhamento das tags sobre o CAD, PDF ou imagem original.
2. Abra a prévia Experion 4K com as guias de overlay do PI Vision (3072×1806).
3. Use o auditor de colisões ao vivo para achar sobreposições.
4. Em PDFs híbridos ou com texto em curvas, consulte o diagnóstico de PDF.

### 5.4 Exportar

| Saída | Resolução / limite |
|---|---|
| Pacote completo `.zip` | SVG + PNG + JPG + `overlay_map.json` |
| SVG 4K | 3840×2160, ≤ 2 MB, 9 camadas |
| PNG RGB8 | 3072×1806 e 3840×2160 |
| JPG RGB8 | 3072×1806 e 3840×2160 |

A exportação roda em segundo plano e não trava a interface. Guarde o `.zip` e, se desejar, gere o relatório de conferência pela CLI.

## 6. Base de Tags Excel

- Importação com mapeamento de colunas.
- Criar, editar e excluir tags, com paginação.
- Desfazer (Undo) da última alteração ou importação.
- Enriquecimento automático do projeto a partir da base.

## 7. Auditoria UARU / ISA-101

A aba Ferramentas verifica a conformidade da tela com as regras definidas em `uaru_rules.json` (UARU/ASM Silver, ISA-101). A auditoria é uma checagem de apoio e não substitui a revisão do projeto nem certifica conformidade.

## 8. Uso pela linha de comando

Execute a partir de `pid2hmi/`:

```sh
cargo run -p pid-cli -- parse -i entrada.dxf -o model.json
cargo run -p pid-cli -- convert -i model.json -o tela.svg -t pivision --only-accepted
cargo run -p pid-cli -- report -m model.json -o relatorio.txt
cargo run -p pid-cli -- experion -o Bundle.zip
```

Alvos de `convert`: `pivision`, `fuxa`, `rapidscada`, `svg`, `intouch`, `jointjs`, `dexpi`. A opção `--only-accepted` exporta apenas itens aceitos.

## 9. Solução de problemas

| Sintoma | Causa provável | Ação |
|---|---|---|
| Arquivo recusado | Excede limite de tamanho ou páginas | Aumente `PID2HMI_MAX_CAD_MB` ou `PID2HMI_MAX_PDF_MB`, ou divida o arquivo |
| Poucas tags no PDF | PDF com texto em curvas ou escaneado | Veja o diagnóstico de PDF; use OCR ou o DXF original |
| Tags erradas ou ausentes | Legenda ou base de tags incompleta | Complete a Base de Tags e o Registro HMI |
| OCR não funciona no Linux/macOS | `tesseract` ausente | Instale o `tesseract` ou compile com `--features ocr` |
| PDF não abre no backend PDFium | Biblioteca PDFium ausente | Instale a biblioteca compartilhada |
| SVG acima de 2 MB | Desenho muito denso | Reduza o escopo da página e reexporte |
| Perdi alterações ao fechar | Sem confirmação nem persistência (limitação conhecida) | Exporte com frequência |

## 10. Boas práticas e governança

- Registre origem do P&ID, revisão e versão da base de tags usadas em cada exportação.
- Faça revisão por segundo engenheiro antes de usar a tela em ambiente real.
- Valide o pacote no PI Vision ou Experion de teste; trate mudanças como Gestão de Mudanças (MOC).
- Mantenha o app atualizado e confira o SHA-256 dos instaladores.

## 11. Limitações conhecidas

- Nenhum destino foi comissionado em plataforma real.
- `decision` ainda é texto; o projeto aberto não persiste entre sessões.
- A faixa de versões de DXF/DWG aceitas pelo `acadrust` não está documentada; teste com seus arquivos.

## 12. Glossário

- **P&ID:** diagrama de tubulação e instrumentação.
- **ISA-5.1:** norma de simbologia e identificação de instrumentos.
- **ISA-101:** norma de interfaces homem-máquina.
- **UARU / ASM Silver:** regras de padronização de telas usadas no projeto.
- **DEXPI:** formato de intercâmbio de dados de P&ID.
- **OCR:** reconhecimento óptico de caracteres.
