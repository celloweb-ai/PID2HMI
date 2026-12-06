# Manual de Utilização — PID2HMI (pid-desktop v0.6.0)

> **Aviso:** nenhuma exportação foi comissionada em planta real. Valide todo arquivo gerado no ambiente de destino antes de qualquer uso operacional.
>
> **Base deste manual:** documentação do projeto e código-fonte do app (`App.tsx`, `ImportStep`, `ExportStep`, `ToolsView` e `TagDatabaseView`). As telas Revisar e Prévia foram descritas pelas funções do código; confirme os rótulos exatos no app antes de publicar capturas.

## 1. Introdução

O PID2HMI converte P&IDs em fundos de tela HMI para AVEVA PI Vision e Honeywell Experion PKS. O engenheiro importa o desenho, revisa as tags extraídas e exporta o pacote.

**Público:** engenheiros de instrumentação, automação e HMI.

**Fora do escopo:** lógica de controle, alarmes em runtime, SIF e conexão com a planta. O fundo gerado é estático (ASM Silver `#C0C0C0`), sem valores dinâmicos nem cores ativas de alarme.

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
| Base de tags | `.xlsx` com a coluna Tag (obrigatória) e, opcionalmente, Descrição, Unidade, Status, LL, L, H e HH; colunas extras são preservadas | — |
| Registro HMI | `.csv` com colunas `tag_no_norm`, `function_tag_norm`, `unit_canonical`, `description`, `status` | 16 MB |
| Catálogo de unidades | `.json` | 16 MB |

Os limites são salvaguardas, não resultados de benchmark. Para modelos OCR em pasta própria, use `PID2HMI_OCR_MODELS_DIR`.

**Boas práticas antes de começar:** prefira DXF/DWG ou PDF vetorial a imagens; tenha a legenda do projeto e a lista de tags (Excel) à mão; use o botão **Modelo** da Base de Tags para obter uma planilha com as colunas esperadas.

## 4. Visão geral da interface

O cabeçalho dá acesso às etapas **1. Importar, 2. Revisar, 3. Prévia, 4. Exportar** e às áreas **Base de Tags** (Base Excel) e **Ferramentas**. O rodapé mantém a navegação, o botão **Desfazer** e as mensagens de aviso (que somem após alguns segundos).

- **Idioma e tema:** o app inicia em português e com tema escuro; ambos são alternáveis no cabeçalho (pt-BR / en-US, claro / escuro).
- **Nome do projeto:** pode ser editado no cabeçalho e é usado no nome dos arquivos exportados.
- **Ajuda e Sobre:** a tecla **F1** abre ou fecha a Ajuda; **Esc** fecha as janelas de Ajuda e Sobre.
- **Desfazer:** reverte a última importação ou alteração.

## 5. Passo a passo

### 5.1 Importar

1. Clique em **+ Abrir P&ID / Excel**, clique na área tracejada ou arraste o arquivo para a janela. Ao arrastar, o app importa apenas o **primeiro** arquivo da seleção.
2. O tipo de arquivo é identificado automaticamente: P&ID (CAD, PDF ou imagem) ou planilha `.xlsx`.
3. Após importar um P&ID, o app vai para a **Prévia** se houver visualização da origem; caso contrário, vai para **Revisar**.
4. Para treinar sem arquivos próprios, use **+ Carregar Demo PBE-1210B** (fixture de demonstração).

**Planilha `.xlsx`:** se as colunas forem reconhecidas, a importação é automática. Se não, o app abre a **Base de Tags** com o assistente de mapeamento (ver seção 6).

**Preferências de importação** (botão **Preferências**):

| Opção | Efeito |
|---|---|
| Atribuir função HMI e unidade automaticamente ao importar | Liga a atribuição automática; as três opções abaixo dependem dela |
| Usar heurística ISA-5.1 (PIT→PI, TIT→TI, FIT→FI, LIT→LI) | Sugere função quando a tag não está na Base de Tags nem no Registro |
| Marcar tags resolvidos automaticamente como Prontos | Aceita sem revisão manual os tags resolvidos |
| Expandir múltiplos pares função/unidade do Registro CSV | Expande registros com mais de um par função/unidade |

No estado inicial do código, as três primeiras vêm marcadas e a última desmarcada; o backend pode sobrescrever esses valores.

**Prioridade na identificação de tags:** 1) Base de Tags, 2) Registro HMI, 3) heurística ISA-5.1. A legenda do projeto prevalece sobre heurísticas genéricas.

**Cartão do projeto ativo:** mostra o nome, a origem (tipo de fonte) e os totais **Total**, **Prontos** e **Revisar**, com atalhos para as etapas 2 e 3.

### 5.2 Revisar

1. Percorra a lista de instrumentos extraídos (tag, símbolo, origem, confiança) e selecione um para editar.
2. Marque cada item como aceito, pendente ou rejeitado, individualmente ou em lote.
3. Use a **atribuição ISA-5.1** para reaplicar as regras; o app informa quantos tags ficaram prontos e quantos precisam de revisão.
4. Confira unidades, faixas e alarmes.
5. Dê atenção a itens de baixa confiança e a tags reconhecidas só pela sintaxe: isso não prova validade semântica.

### 5.3 Prévia

1. Confira o alinhamento das tags sobre o CAD, PDF ou imagem original.
2. Abra a prévia Experion 4K com as guias de overlay do PI Vision (3072×1806).
3. Use o auditor de colisões ao vivo para achar sobreposições.
4. Em PDFs híbridos ou com texto em curvas, consulte o diagnóstico de PDF.
5. Selecionar um tag na Prévia o seleciona também na etapa Revisar, e é possível editá-lo nas duas telas.

### 5.4 Exportar

**Escopo:** a opção **Somente tags aceitos** vem marcada. Desmarque-a para exportar também os pendentes (os rejeitados nunca entram). Se não houver nenhum tag pronto, o app avisa; importe um P&ID, aprove tags na etapa 2 ou desmarque a opção.

Escolha um dos formatos e clique no botão de exportação (**Exportar Pacote (.zip)** ou **Exportar** seguido do formato):

| Formato | Conteúdo |
|---|---|
| ZIP (SVG+PNG+JPG) | `<projeto>_Experion_4K.svg`, `_PIVision_3072x1806.png`, `_Experion_4K.png`, `_PIVision_3072x1806.jpg`, `_Experion_4K.jpg` e `_overlay_map.json` |
| SVG 4K | 3840×2160, ≤ 2 MB, 9 camadas |
| PNG 3072×1806 | RGB8 sem perdas, fundo `#C0C0C0` |
| PNG 4K | RGB8 sem perdas, 3840×2160 |
| JPG 3072×1806 | RGB8, qualidade 96 |
| JPG 4K | RGB8, qualidade 96, 3840×2160 |

Para máxima nitidez em textos pequenos e linhas finas, prefira SVG 4K ou PNG sem perdas; o JPG gera arquivos menores. O nome do projeto é sanitizado (somente letras, números, `_` e `-`, até 40 caracteres).

**Acompanhamento:** a exportação do pacote ZIP mostra uma barra de progresso por estágio e roda em segundo plano, sem travar a interface.

**Painéis de apoio:**

- **Resumo da exportação:** quantos tags estão prontos em relação ao total.
- **Alertas QA:** número de conflitos de unidade; o link **Auditar** abre Ferramentas.
- **Faixa UARU AB1:** quando disponível, mostra o status de conformidade, o número e a revisão do documento e os limites de objetos vinculados a dados e de objetos totais. É uma checagem de apoio e não certifica conformidade.

**VLM / PDFium (opcional):** o botão abre campos para endpoint VLM compatível com OpenAI (padrão `https://api.openai.com/v1/chat/completions`), modelo (padrão `gpt-4o`), API Key e pasta do `pdfium.dll`. Pelo código, a API Key vazia mantém o processamento offline, e o tempo limite é de 90 s.

> **Atenção de confidencialidade:** ao preencher a API Key, o app passa a usar um serviço VLM externo. Não verifiquei quais dados são enviados; trate P&IDs como informação sensível e consulte a política de segurança e confidencialidade da sua organização antes de ativar esse recurso.

## 6. Base de Tags Excel

A Base de Tags guarda, para cada tag, a descrição, a unidade de engenharia, os limites de alarme (LL, L, H, HH) e o status. Ela tem a maior prioridade na identificação de tags (seção 5.1). O cabeçalho da tela mostra quantas tags estão cadastradas e quando foi a última importação.

### 6.1 Importar planilha

Há dois botões:

- **Importar Excel:** importação automática quando as colunas são reconhecidas; caso contrário, abre o assistente.
- **Mapear colunas…:** abre sempre o assistente, para você escolher a planilha e ajustar o mapeamento manualmente.

No assistente (janela **Importar Planilha Excel**):

| Item | Descrição |
|---|---|
| Aba da planilha | Seletor da aba a importar; ao trocar, o mapeamento sugerido é recalculado |
| Modo de importação | **Mesclar (seguro)** ou **Substituir base** |
| Mapeamento de colunas | Tag (obrigatória), Descrição, Unidade, Status, LL, L, H e HH; cada campo aceita uma coluna da planilha ou Ignorar; colunas extras são preservadas |
| Prévia | Total de linhas detectadas e amostra das 4 primeiras linhas (7 primeiras colunas) |
| Ações | **Cancelar** ou **Confirmar importação** (desabilitado enquanto a coluna Tag não estiver mapeada) |

> **Atenção:** pelo rótulo e pelo estilo de alerta do botão, trate **Substituir base** como destrutivo. Exporte um `.xlsx` de backup antes de usá-lo. Prefira **Mesclar** no uso normal.

Quando uma importação tem erros, a tela mostra um aviso com o nome do arquivo e as contagens de tags incluídas, atualizadas e rejeitadas, além das 10 primeiras falhas (número da linha, tag e mensagem). Corrija a planilha e importe de novo.

### 6.2 Consultar e filtrar

- **Busca:** filtra por tag, descrição, unidade ou status.
- **Filtros de status:** Todos, Ativos, Inativos, Tachados e Futuro.
- **Tabela:** colunas Tag, Descrição, Unidade, LL, L, H, HH, Status e Ações, com 50 itens por página e setas de navegação.

Se a base estiver vazia, a tela mostra o aviso **Base de Tags vazia** e orienta a importar a planilha.

### 6.3 Criar, editar e excluir

- **Novo Tag:** abre o formulário com Tag (obrigatório), descrição, unidade de engenharia, Function Tag, limites LL, L, H e HH, status (padrão Ativo) e colunas extras.
- **Editar** (ícone de lápis na linha): abre o mesmo formulário com os dados da tag. O Function Tag é guardado nas colunas extras.
- **Excluir** (ícone de lixeira na linha): remove a tag da base; o app mantém um estado de confirmação antes de excluir.
- Erros de validação aparecem dentro do formulário.

### 6.4 Exportar e modelo

- **Exportar .xlsx:** grava a base atual em planilha; fica desabilitado quando a base está vazia.
- **Modelo:** salva uma planilha de modelo para você preencher e importar.

### 6.5 Enriquecer o projeto e gerar tela

- **Enriquecer Projeto:** aplica os dados da base aos instrumentos do projeto aberto. O botão só aparece quando há instrumentos no projeto e tags na base.
- **Gerar Tela Experion:** cria uma tela Experion PKS a partir da base e leva à **Prévia**. Não há seleção manual: o botão usa a lista **filtrada** (busca e status em vigor) e envia no máximo as **200 primeiras** tags. Em bases maiores, filtre antes para controlar quais tags entram. O botão só aparece quando a lista filtrada tem itens.

## 7. Ferramentas

A tela Ferramentas tem cinco abas:

| Aba | Função |
|---|---|
| Qualidade | Totais (Total, Aceitos, Pendentes, Órfãos sem função) e lista de conflitos de unidade, com botão **Revisar** que abre a tag na etapa 2 |
| Símbolos | Biblioteca de símbolos ISA-101 / Honeywell Experion PKS (CC BY 4.0), em paleta neutra para PI Vision |
| Unidades (embutido) | Catálogo canônico de unidades; **Substituir JSON** carrega um catálogo próprio |
| Registro CSV (opcional) | **Carregar CSV** do Registro HMI e **Aplicar somente Registro** ao projeto; a tabela exibe até 200 linhas |
| Atividade & Sobre | Registro de atividade da sessão e créditos de terceiros |

**Conflitos de unidade detectados:** tag aceito sem unidade, ambiguidade no registro, divergência com o registro e unidade fora do catálogo.

O catálogo de unidades faz apenas normalização de grafia (aliases). Não há conversão numérica, e `bar` é diferente de `barg`.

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
| Importei vários arquivos e só um entrou | O arrastar importa só o primeiro | Importe um arquivo por vez |
| Poucas tags no PDF | PDF com texto em curvas ou escaneado | Veja o diagnóstico de PDF; use OCR ou o DXF original |
| Tags erradas ou ausentes | Legenda ou base de tags incompleta | Complete a Base de Tags e o Registro HMI |
| Linhas rejeitadas na importação da planilha | Coluna Tag vazia ou dados inválidos | Leia o aviso de erros (linha e mensagem), corrija a planilha e importe de novo |
| Confirmar importação desabilitado | Coluna Tag não mapeada | Selecione a coluna Tag no mapeamento |
| Gerar Tela Experion não inclui todas as tags | Limite de 200 tags e uso da lista filtrada | Filtre a base e gere por partes |
| Botão de exportar desabilitado ou aviso de nenhum tag pronto | Nenhum tag aceito | Aprove tags na etapa 2 ou desmarque Somente tags aceitos |
| Alertas QA acima de zero | Conflitos de unidade | Abra Ferramentas > Qualidade e use Revisar em cada item |
| OCR não funciona no Linux/macOS | `tesseract` ausente | Instale o `tesseract` ou compile com `--features ocr` |
| PDF não abre no backend PDFium | Biblioteca PDFium ausente | Instale a biblioteca ou informe a pasta do `pdfium.dll` em VLM / PDFium |
| SVG acima de 2 MB | Desenho muito denso | Reduza o escopo da página e reexporte |
| Perdi alterações ao fechar | Sem confirmação nem persistência (limitação conhecida) | Exporte com frequência |

## 10. Boas práticas e governança

- Registre origem do P&ID, revisão e versão da base de tags usadas em cada exportação.
- Exporte um `.xlsx` da Base de Tags antes de usar o modo Substituir base.
- Faça revisão por segundo engenheiro antes de usar a tela em ambiente real.
- Valide o pacote no PI Vision ou Experion de teste; trate mudanças como Gestão de Mudanças (MOC).
- Avalie a política de segurança da informação antes de usar o recurso VLM com API externa.
- Mantenha o app atualizado e confira o SHA-256 dos instaladores.

## 11. Limitações conhecidas

- Nenhum destino foi comissionado em plataforma real.
- `decision` ainda é texto; o projeto aberto não persiste entre sessões e fechar a janela não pede confirmação.
- A faixa de versões de DXF/DWG aceitas pelo `acadrust` não está documentada; teste com seus arquivos.
- Todas as saídas do app principal são fundos estáticos para PI Vision; os demais exportadores (FUXA, Rapid SCADA, InTouch, JointJS, DEXPI) estão na CLI e no `pid-iced`.

## 12. Glossário

- **P&ID:** diagrama de tubulação e instrumentação.
- **ISA-5.1:** norma de simbologia e identificação de instrumentos.
- **ISA-101:** norma de interfaces homem-máquina.
- **UARU / ASM Silver:** regras de padronização de telas usadas no projeto.
- **LL / L / H / HH:** limites de alarme muito baixo, baixo, alto e muito alto.
- **VLM:** modelo de linguagem com visão, usado de forma opcional na exportação.
- **DEXPI:** formato de intercâmbio de dados de P&ID.
- **OCR:** reconhecimento óptico de caracteres.
