# Importação PDF experimental no desktop Iced

## Estado

Código integrado em fonte; compilação, testes Rust e execução Iced ainda pendentes.
O ensaio anterior com Poppler e regras de referência em Python não executou este módulo Rust.
Esta documentação descreve o novo fluxo PDF; as descrições DXF anteriores nos READMEs permanecem históricas quanto à ausência de PDF.
O README principal e suas ilustrações não foram alterados nesta integração.

## Windows

Instale Poppler e coloque a pasta que contém pdftotext.exe no PATH do terminal que inicia o app.
Preserve as DLLs fornecidas na distribuição do Poppler; não copie somente o executável.
Não há instalação automática. Python não é necessário para executar o importador.
No PowerShell, confira:

```powershell
Get-Command pdftotext
pdftotext -v
```

Da raiz do repositório, com Rust/MSVC instalado:

```powershell
Set-Location .\pid2hmi\apps\pid-iced
cargo check
cargo test --bin pid-iced
cargo run --release
```

Execute cada comando separadamente; pare se houver erro. Cargo.lock não foi gerado ou validado nesta entrega.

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
