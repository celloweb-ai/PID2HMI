# Instalador Windows com cargo-bundle

Este empacotamento e experimental. A configuracao nao comprova um build bem-sucedido: confira a primeira execucao do workflow antes de distribuir o MSI.

## Geracao local

Requisitos: Windows x64, Rust MSVC estavel e ferramentas C++/Windows SDK. Na pasta `pid2hmi/apps/pid-iced`, execute:

```powershell
cargo install cargo-bundle --version 0.12.0 --locked
cargo test --workspace --all-targets --target x86_64-pc-windows-msvc
cargo build --release --bin pid-iced --target x86_64-pc-windows-msvc
cargo bundle --release --bin pid-iced --target x86_64-pc-windows-msvc --format msi --binary-path target/x86_64-pc-windows-msvc/release/pid-iced.exe
```

Procure o `.msi` em `target/x86_64-pc-windows-msvc/release/bundle/`. O identificador `io.github.celloweb-ai.pid2hmi` e estavel e nao deve ser alterado arbitrariamente entre versoes. A versao vem de `[package].version`.

## GitHub Actions

O workflow `Windows MSI installer (experimental)` executa em pushes e pull requests para `main`, e tambem aceita disparo manual. Ele roda os testes do workspace Iced, compila em release, gera o MSI e verifica os codigos de saida de uma instalacao e desinstalacao silenciosas em um runner descartavel.

Somente depois dessas etapas passarem, publica o MSI, seu checksum SHA-256 e este guia como artefato da execucao, com retencao de 14 dias. Os logs do Windows Installer sao enviados separadamente quando existirem, inclusive em caso de falha.

Esse smoke test nao verifica a interface, atalhos, importacao PDF, atualizacao de versoes anteriores, todos os arquivos instalados ou compatibilidade em outra maquina. Ele tambem nao exige que os jobs do workflow CI separado tenham passado.

## Instalacao e limites

Extraia o artefato baixado do Actions. Antes de executar o instalador, compare o resultado de `Get-FileHash -Algorithm SHA256` com o arquivo `.sha256`. O checksum verifica integridade, nao autentica o publicador.

Execute o `.msi` no Windows e acompanhe as instrucoes. A elevacao de privilegios pode ser solicitada. A primeira versao ainda precisa de validacao manual de instalacao, abertura, desinstalacao e atualizacao em uma maquina de teste.

O instalador e o executavel nao possuem assinatura digital; o Windows pode exibir avisos de publicador desconhecido. Nao desative mecanismos de seguranca para contornar avisos.

Poppler nao e incluido nem instalado automaticamente e o PATH nao e alterado para ele. Para importar PDF textual, instale `pdftotext` e suas DLLs conforme `PDF_IMPORT.md`. Nenhum PDF de engenharia e distribuido.

O workflow existente `CI` e seu ZIP continuam separados e inalterados. Este workflow nao cria tags, nao publica GitHub Releases e nao inclui certificado de assinatura ou segredos.

Referencia da ferramenta: https://docs.rs/crate/cargo-bundle/0.12.0
