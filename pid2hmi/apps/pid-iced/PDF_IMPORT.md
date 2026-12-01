# Importação PDF experimental no desktop Iced

## Estado

Código integrado em fonte; compilação, testes Rust e execução Iced ainda pendentes.
O ensaio anterior com Poppler e regras de referência em Python não executou este módulo Rust.
Esta documentação descreve o novo fluxo PDF; as descrições DXF anteriores nos READMEs permanecem históricas quanto à ausência de PDF.
O README principal e suas ilustrações não foram alterados nesta integração.

## Windows: instalar o Poppler

O importador precisa encontrar `pdftotext.exe` no `PATH` do processo que inicia o app.
Não há instalação automática. Python e pacotes Python não são necessários para executar este importador.

### 1. Baixar os executáveis

Abra a [página de releases do Poppler para Windows](https://github.com/oschwartz10612/poppler-windows/releases).
Na release mais recente, expanda **Assets** e baixe o ZIP dos executáveis, com nome semelhante a `Release-XX.XX.X-X.zip`.
Não baixe **Source code**, pois esses arquivos contêm o código-fonte, não o pacote pronto para executar.

Esse repositório fornece um empacotamento de terceiros para Windows, com binários e dependências;
não é o repositório oficial do projeto Poppler. O projeto original está em https://poppler.freedesktop.org/.
Se houver política corporativa de instalação, use uma distribuição aprovada pela sua organização.

### 2. Extrair o pacote completo

Extraia o ZIP para uma pasta permanente, por exemplo `C:\Ferramentas\poppler`.
Localize `pdftotext.exe`. Dependendo da organização interna do ZIP, pode haver uma subpasta com o número da versão.
Um caminho de exemplo é:

```text
C:\Ferramentas\poppler\Library\bin\pdftotext.exe
```

Preserve as DLLs e os demais arquivos da distribuição. Não copie somente o executável.
Os caminhos abaixo são exemplos: ajuste-os para a pasta real da sua instalação.

Para localizar o executável pelo PowerShell:

```powershell
Get-ChildItem "C:\Ferramentas\poppler" -Filter pdftotext.exe -Recurse |
    Select-Object -ExpandProperty FullName
```

### 3. Testar antes de configurar o PATH

Execute pelo caminho completo:

```powershell
& "C:\Ferramentas\poppler\Library\bin\pdftotext.exe" -v
```

O operador `&` executa o programa indicado pelo caminho entre aspas.
A exibição da versão confirma que o executável inicia; não valida a importação no app Rust.

### 4. Configurar o PATH temporariamente

Para testar no PowerShell atual:

```powershell
$env:Path = "C:\Ferramentas\poppler\Library\bin;$env:Path"
Get-Command pdftotext
pdftotext -v
```

Essa alteração vale para o terminal atual e os processos iniciados por ele.
Adicione a pasta que contém `pdftotext.exe`, não o ZIP nem o caminho completo do executável.
Se houver mais de uma instalação, `Get-Command pdftotext` ajuda a identificar qual será utilizada.

### 5. Configurar o PATH permanentemente

1. No menu Iniciar, pesquise **Editar as variáveis de ambiente da sua conta**.
2. Em **Variáveis de usuário**, selecione `Path` e clique em **Editar**.
3. Clique em **Novo** e adicione a pasta que contém o executável, por exemplo `C:\Ferramentas\poppler\Library\bin`.
4. Confirme com **OK**, sem remover as entradas existentes.
5. Feche e reabra o PowerShell. Se usar terminal integrado, reinicie também o VS Code.
6. No terminal novo, execute `Get-Command pdftotext` e `pdftotext -v`.

Aplicativos que já estavam abertos podem continuar usando o ambiente anterior.
Não é necessário modificar o PATH do sistema para seguir este procedimento com o PATH do usuário.

### 6. Compilar e executar o app

Da raiz do repositório, com Rust/MSVC instalado:

```powershell
Set-Location .\pid2hmi\apps\pid-iced
cargo check
cargo test --bin pid-iced
cargo run --release
```

Execute cada comando separadamente; pare se houver erro. Cargo.lock não foi gerado ou validado nesta entrega.
Inicie o app pelo mesmo terminal em que `pdftotext -v` funcionou.

Se a raiz clonada for `C:\Projetos\pid2hmi`, o caminho completo do app será:

```powershell
Set-Location "C:\Projetos\pid2hmi\pid2hmi\apps\pid-iced"
cargo run --release
```

Existem duas pastas consecutivas chamadas `pid2hmi` nesse exemplo: repositório clonado e workspace nativo.
Com a compilação concluída, use **Importar DXF / PDF** e **Selecionar arquivo PDF**.
Não é necessário reaplicar o pacote ZIP de atualização PDF se o checkout já inclui o commit de integração `56fd7ad` ou um descendente que preserve essa implementação.

### Solução de problemas

| Situação | Verificação |
|---|---|
| O caminho completo funciona, mas `pdftotext -v` não | Confira a pasta no PATH e reabra o terminal. |
| Não encontra `pdftotext.exe` | Confira se baixou o ZIP de executáveis, não Source code; procure também em subpastas da extração. |
| Erro de DLL ausente | Reextraia o pacote completo e preserve as dependências. Não baixe DLLs avulsas de sites desconhecidos. |
| Funciona no PowerShell, mas não no app | Feche o app e inicie-o pelo terminal em que o teste funcionou; reinicie o editor se necessário. |
| `Get-Command pdftotext` aponta para outra instalação | Confira a ordem das pastas no PATH e a versão efetivamente usada. |
| `cargo check` ou `cargo run` falha | Analise o primeiro erro Rust; instalar Poppler não corrige erros de compilação. |
| O app não encontra tags no PDF | Confira se há texto extraível e se o documento se enquadra nos padrões e limites abaixo; OCR não está implementado. |

### Referências de instalação

- [Binários e dependências para Windows — empacotamento de terceiros](https://github.com/oschwartz10612/poppler-windows)
- [Releases do empacotamento Windows](https://github.com/oschwartz10612/poppler-windows/releases)
- [Projeto Poppler](https://poppler.freedesktop.org/)
- [Orientação de instalação no Windows da documentação pdf2image](https://pdf2image.readthedocs.io/en/latest/installation.html#windows) — referência para o Poppler; o app não depende de pdf2image.

## Uso e rastreabilidade

Em Importar DXF / PDF, selecione PDF. Extração e parsing rodam em worker separado.
A prévia mostra arquivo, contagem e até 12 tags; não renderiza a página.
Confirmar substitui o projeto; cancelar a prévia ou falhar na extração preserva o projeto atual.
Tags entram pendentes, sem função HMI ou unidade inferida.
Na revisão, selecione uma tag para ver página, caixa delimitadora, método e texto original.
O JSON inclui todas as ocorrências reconhecidas em pdf_sources. O campo é opcional na leitura serde;
restauração JSON pela interface continua não implementada.
Coordenadas são pontos no referencial da página emitido pelo Poppler, origem superior esquerda e Y para baixo;
não são coordenadas DXF. Rotação/crop e futura sobreposição gráfica exigem testes próprios.

## Regras e limitações

Tags inteiras precisam de separador normalizado e validade sintática em pid-isa.
Rótulos N1, VC1 e TYPE1 não são tratados como tags inteiras.
Prefixos separados usam lista conservadora explícita; o sufixo deve começar com três dígitos.
A janela espacial usa centros: deslocamento vertical de 0,6 a 2,2 alturas, horizontal até uma altura,
e proporção de alturas de 0,65 a 1,5. Associações ambíguas são omitidas; não há painel de omissões.
LG/LIT é preservada como candidata composta não resolvida, sem expansão automática.
Referências em notas podem ser candidatas: totais não são contagens de instrumentos físicos.
Sem OCR, renderização, canvas, identificação de símbolos, topologia ou conversão para DXF.
O backend PDFium do workspace nativo não é utilizado por este importador.

Limites: 2 MB, 20 páginas, 50.000 palavras, 5.000 IDs numéricos por página, 2.000 tags únicas e 16 MB de XHTML.
A página 21 é solicitada como sentinela, evitando truncamento silencioso de documentos maiores.
Poppler é chamado sem shell e sem upload; stderr é descartado. A saída usa arquivo temporário gerenciado.
Extração monitorada a cada 50 ms, com timeout de 30 s e limite de saída; não são limites rígidos de recursos.
O parser não habilita DTD e rejeita subconjunto interno. Mantenha Poppler atualizado: worker não é sandbox.

## Teste opcional com a referência local

O documento 4103-BOM20-90DP-3326-001.pdf não é distribuído nem publicado.
Na pasta do app, após conferir Poppler:

```powershell
$env:PID2HMI_TEST_PDF = "C:\Documentos\4103-BOM20-90DP-3326-001.pdf"
cargo test --bin pid-iced pdf::tests::local_reference_pdf -- --ignored
```

Há nove testes sintéticos e um teste local ignorado por padrão. Não foram executados nesta entrega.
Não adicione o PDF de engenharia ao Git sem autorização específica.
