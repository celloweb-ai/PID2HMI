# Manual de Utilização — PID2HMI (`pid-desktop v0.15.7`)

> Aviso: nenhuma exportação foi comissionada em planta real. Valide todo arquivo gerado no ambiente de destino antes de qualquer uso operacional. Este manual descreve o fluxo atual do projeto; nomes de botões e abas podem variar entre versões.

## 1. Introdução

O **PID2HMI** converte P&IDs de processo em telas sinóticas estáticas no padrão **Honeywell Experion PKS / ASM Silver (`#C0C0C0`) / ISA-101**, projetadas exclusivamente como fundo de tela (**background**) no **AVEVA PI Vision** (em **SVG**, **PNG** e **JPG**).

Cada card de instrumento, válvula ou pacote é gerado com **caixas internas vazias (`#F2F4F6`)**, acompanhadas de um mapa de coordenadas (`*_overlay_map.json`) para que o engenheiro finalize a tela posicionando manualmente os valores numéricos e símbolos multiestado vivos no AVEVA PI Vision.

**Público:** engenheiros de instrumentação, automação e HMI. **Fora do escopo:** lógica de controle, alarmes ativos em runtime, SIF e conexão direta com a planta.

## 2. Requisitos e instalação

### 2.1 Windows (recomendado)

1. Abra a página de [Releases](https://github.com/celloweb-ai/PID2HMI/releases) do repositório e escolha a versão mais recente.
2. Baixe o instalador `.exe` (NSIS), o `.msi` (WiX) ou o ZIP portátil.
3. Confira o `SHA256SUMS.txt` publicado na release.
4. Instale e abra o PID2HMI.

O OCR nativo (`Windows.Media.Ocr`) funciona no Windows 10/11 sem downloads extras.

### 2.2 Compilação a partir do código

```sh
git clone https://github.com/celloweb-ai/PID2HMI.git
cd PID2HMI/pid2hmi/apps/pid-desktop
npm ci
npm run tauri dev
```

No Linux, instale antes: `libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libssl-dev libsoup-3.0-dev libjavascriptcoregtk-4.1-dev pkg-config`. Para PDF via PDFium opcional, disponibilize a biblioteca compartilhada do PDFium. Para OCR no Linux/macOS, instale o `tesseract` ou compile com `--features ocr`.

## 3. Preparação dos dados e modelos (`templates/`)

A pasta [`templates/`](../templates/README.md) do repositório contém arquivos-modelo prontos e validados para todos os formatos importáveis pelo PID2HMI:

| Arquivo | Formatos | Modelo oficial | Limite padrão |
|---|---|---|---|
| P&ID CAD | DXF (ASCII/binário), DWG | `templates/pid_processo_modelo.dxf` | 64 MB, 20.000 candidatos (`PID2HMI_MAX_CAD_MB`, 1–1024) |
| P&ID PDF | PDF vetorial, híbrido ou com SHX | — | 64 MB, 100 páginas, 200.000 palavras, 2.000 candidatos (`PID2HMI_MAX_PDF_MB`) |
| P&ID escaneado | PNG, JPG, TIFF, BMP, WebP | — | OCR offline |
| Base de tags | `.xlsx` ou `.json` (`TagDatabase`) | `templates/base_tags_modelo.xlsx` / `.json` | — |
| Registro HMI | `.csv` | `templates/registro_hmi_modelo.csv` | 16 MB (até 10.000 linhas) |
| Catálogo de unidades | `.json` | `templates/catalogo_unidades_modelo.json` | 16 MB (até 1.000 unidades) |
| Modelo sinótico Experion | `.json` (`HmiModel`) | `templates/modelo_sinotico_experion.json` | 16 MB |

Os limites são salvaguardas, não resultados de benchmark. Para modelos OCR em pasta própria, use `PID2HMI_OCR_MODELS_DIR`.

**Boas práticas antes de começar:** prefira DXF/DWG ou PDF vetorial a imagens; tenha a legenda do projeto e a lista de tags (Excel `.xlsx` ou CSV) à mão; padronize cabeçalhos da planilha (`Tag`, `Descrição`, `Unidade de Engenharia`, `LL`, `L`, `H`, `HH`, `Status`, `Function Tag`).

## 4. Visão da interface

O app tem quatro passos principais — **1. Importar P&ID**, **2. Revisar tags**, **3. Prévia e Experion 4K** e **4. Exportar PI Vision** — além das abas auxiliares **Base Excel** e **Qualidade**. O idioma (`pt-BR` / `en-US`) e o tema (`Claro` / `Escuro`) ficam no cabeçalho. Pressione `F1` a qualquer momento para abrir o guia rápido.

## 5. Passo a passo

### 5.1 Importar P&ID

1. Arraste qualquer arquivo suportado (`.pdf`, `.dxf`, `.dwg`, imagem, `.xlsx`, `.csv`, `.json`) diretamente para a janela ou clique em **+ Abrir P&ID / Arquivo**.
2. Para testar o fluxo completo sem arquivo próprio, clique em **+ Carregar Demo (P-101A)**.
3. Em **Preferências**, ajuste se deseja manter ativa a atribuição automática, a heurística ISA-5.1 (`PIT→PI`, `TIT→TI`, `FIT→FI`, `LIT→LI`) e a aprovação automática de tags resolvidos.
4. *(Opcional — Extração Assistida por VLM)* Quando o arquivo aberto for um PDF ou imagem raster, você pode configurar um endpoint **VLM** (HTTPS remoto ou Ollama local em `localhost` sem API key) ainda na **Etapa 1** para extrair topologia/tags e carregar o resultado na **Etapa 2 (Revisar tags)** antes da exportação, sempre mediante consentimento explícito exibindo o endpoint de destino e os dados transmitidos.

**Prioridade na identificação de tags:** 1) Base de Tags Excel, 2) Registro HMI CSV, 3) heurística ISA-5.1. A legenda e a base do projeto sempre prevalecem sobre heurísticas genéricas.

### 5.2 Revisar tags

1. Percorra a lista de instrumentos e equipamentos extraídos (tag, função HMI, unidade canônica, classificação de segurança, vínculo hidráulico, origem e status). Use os controles de **paginação** (`25`/`50`/`100`/`Todos`) e **agrupamento** (*Lista plana*, *Por Camada* ou *Por Vínculo*) para navegar projetos grandes com facilidade.
2. Edite inline `Function Tag` (com **validação ISA-5.1 em tempo real** pelo motor `pid-isa`, exibindo avisos de letras de escolha do usuário ou erros de sintaxe), unidade de engenharia (`bar ≠ bara ≠ barg`; `mm/s ≠ mm/s pk ≠ mm/s rms ≠ mm/s p-p`), descrição e **limites de alarme (`LL`, `L`, `H`, `HH` — validados quanto à ordem `LL < L < H < HH`, incluindo o botão *Limpar alarmes*)**.
3. Revise explicitamente a **Classificação de Segurança** (`Processo`, `Alarme`, `PSD`, `ESD`, `F&G` ou `Limpar`, individual ou em lote): alarmes `HH`/`LL` ou prefixos como `XV`/`ZS` **nunca** confirmam PSD/ESD automaticamente.
4. Defina a **Associação Hidráulica** (padrão = *Não associado / pendente*; o aplicativo não conecta instrumentos manuais silenciosamente à descarga principal).
5. Caso algum instrumento de campo não tenha sido lido no desenho original, clique em **+ Adicionar Tag** (com validação ISA-5.1 inline e sugestões opcionais de função/unidade) para incluí-lo manualmente.

### 5.3 Prévia e Experion 4K

1. Em **Original + Tags** / **Somente Original**, confira o alinhamento espacial dos tags sobre o CAD, PDF ou imagem. Em PDFs híbridos ou com texto AutoCAD SHX traçado em curvas, clique em **Ler via OCR**.
2. Alterne para **Experion 4K (PI Vision)** para inspecionar o sinótico normalizado (`3840×2160`, fundo `#C0C0C0`, 9 camadas), o resultado do **QA Gate bloqueante** (colisões, paridade SVG ↔ manifesto, caixas vazias, escala `0.8`, limites de alarme) e o status de **Topologia** (*Não verificada* por padrão até confirmação humana explícita via botão **Confirmar Topologia**).
3. Use o modo **Lado a Lado** para comparar visualmente o **P&ID Original** e o sinótico **Experion PKS 4K / PI Vision** simultaneamente com zoom e pan sincronizados.
4. Ative **Guias PI Vision** para destacar as caixas vazias onde os valores vivos serão inseridos no AVEVA PI Vision.
5. Abra o painel **Boxes PI Vision** para visualizar a tabela de coordenadas (`PI Vision X, Y, W × H` em `3072×1806`) e copiar em **CSV** ou **JSON** para agilizar a montagem final no PI Vision.

### 5.4 Exportar PI Vision

| Saída (Exclusivo AVEVA PI Vision) | Resolução / limite |
|---|---|
| Pacote completo `.zip` | SVG 4K + PNG (4K & 3072×1806) + JPG (4K & 3072×1806) + `*_overlay_map.json` |
| SVG 4K | `3840×2160`, `≤ 2 MB`, 9 camadas, boxes PV/status vazios `#F2F4F6` (`data-pi-vision-slot`) |
| PNG Lossless RGB8 | `3072×1806` (escala uniforme `0.8`, ancorada no topo + 78 px de margem inferior) e `3840×2160` |
| JPG Alta Qualidade RGB8 | `3072×1806` e `3840×2160` (Q=96) |

A exportação roda fora da thread da interface com barra de progresso em tempo real e exporta fielmente o projeto revisado na Etapa 2, reportando colisões residuais, conflitos de entidade ou extração parcial (quando aplicável). O botão de exportação permanece bloqueado enquanto houver violações bloqueantes no QA Gate. Ao abrir o fundo no AVEVA PI Vision, posicione os objetos *Value* / *Multistate* sobre as caixas vazias `#F2F4F6` usando o arquivo `*_overlay_map.json` como referência.

## 6. Base de Tags Excel

- Importação inteligente `.xlsx` com detecção automática ou mapeamento manual de colunas (colunas extras são preservadas).
- Validação automática de consistência de alarmes (`LL < L < H < HH`) e unidade obrigatória para setpoints numéricos.
- Modo `Merge` preserva campos já preenchidos quando a planilha recebida contém células vazias; modo `Replace` exige ao menos um registro válido para evitar limpeza acidental da base.
- Criação, edição e exclusão de tags (CRUD), download do modelo Excel oficial (`Modelo`), exportação `.xlsx` e enriquecimento automático do projeto aberto (com Desfazer disponível para alterações aplicadas ao projeto).

## 7. Auditoria de Qualidade (Experion PKS / ISA-101)

A aba **Qualidade** exibe conflitos de unidade (`bar ≠ barg`), órfãos sem função HMI e o painel de **Auditoria de Conformidade HMI / ISA-101** com limites definidos em `experion_asm_rules.json` (Honeywell Experion PKS / ASM Silver / ISA-101). Trata-se de verificação de apoio à engenharia e não substitui a revisão formal do projeto.

## 8. Uso pela linha de comando (`pid-cli`)

Execute a partir de `pid2hmi/`:

```sh
# Extrair modelo intermediário de DXF/DWG
cargo run -p pid-cli -- parse -i ../templates/pid_processo_modelo.dxf -o ../out/model.json

# Gerar pacote AVEVA PI Vision (.zip + SVG/PNG/JPG avulsos)
cargo run -p pid-cli -- experion \
  -i ../templates/modelo_sinotico_experion.json \
  -o ../out/P-101A_Experion_PIVision.zip \
  --export-svg ../out/P-101A_Experion_4K.svg \
  --export-png ../out/P-101A_Experion_3072x1806.png \
  --export-jpg ../out/P-101A_Experion_3072x1806.jpg

# Relatório de conferência e rastreabilidade (.txt ou .csv)
cargo run -p pid-cli -- report -m ../out/model.json -o ../out/relatorio.csv

# Gerar planilha Excel modelo oficial (.xlsx)
cargo run -p pid-cli -- template-xlsx -o ../templates/base_tags_modelo.xlsx
```

## 9. Solução de problemas

| Sintoma | Causa provável | Ação |
|---|---|---|
| Arquivo recusado | Excede limite de tamanho ou páginas | Aumente `PID2HMI_MAX_CAD_MB` ou `PID2HMI_MAX_PDF_MB`, ou divida o arquivo |
| Poucas tags no PDF | PDF com texto em curvas (SHX) ou escaneado | Use o botão **Ler via OCR** na Etapa 3 ou importe o DXF/DWG original |
| Tags erradas ou ausentes | Legenda ou base de tags incompleta | Complete a Base de Tags / Registro CSV ou adicione via **+ Adicionar Tag** |
| OCR não funciona no Linux/macOS | `tesseract` ausente | Instale o `tesseract` ou compile com `--features ocr` |
| PDF não abre no backend PDFium | Biblioteca PDFium ausente | Informe a pasta da `pdfium.dll` / biblioteca compartilhada |
| SVG acima de 2 MB | Desenho muito denso | Reduza o escopo de tags aprovados e reexporte |
| Sessão restaurada indesejada | Sessão anterior persistida em `session_project.json` | Clique em **Nova** no cabeçalho superior para limpar a sessão ativa |

## 10. Boas práticas e governança

- Registre origem do P&ID, revisão e versão da Base de Tags usadas em cada exportação.
- Faça revisão por segundo engenheiro antes de publicar o fundo de tela no AVEVA PI Vision.
- Valide o pacote em ambiente de teste do PI Vision e trate mudanças sob Gestão de Mudanças (MOC).
- Mantenha o app atualizado e confira o `SHA256SUMS.txt` dos instaladores.

## 11. Limitações conhecidas

- Nenhum artefato foi comissionado em ambiente produtivo real nem homologado em instância ativa do AVEVA PI Vision.
- A persistência automática de sessão salva o projeto, o modelo sinótico, o registro e o catálogo em `session_project.json`, sem duplicar arquivos binários pesados de PDF/imagem (reabra o arquivo original caso deseje visualizar o fundo PDF/imagem após reiniciar).
- A faixa de versões de DXF/DWG aceitas pelo `acadrust` varia conforme recursos proprietários do CAD; teste com seus arquivos.

## 12. Glossário

- **P&ID:** diagrama de tubulação e instrumentação.
- **ISA-5.1:** norma de simbologia e identificação de instrumentos.
- **ISA-101:** norma de interfaces homem-máquina (HMI).
- **ASM Silver / Experion PKS:** diretrizes de telas estáticas em fundo cinza (`#C0C0C0`) e alto desempenho operacional.
- **AVEVA PI Vision:** plataforma web de visualização de dados de processo onde o sinótico gerado atua como background.
- **OCR:** reconhecimento óptico de caracteres.
