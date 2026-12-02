# Politica de plataformas do PID2HMI

A plataforma suportada pelo projeto e Windows x64, alvo Rust `x86_64-pc-windows-msvc`. Linux e macOS nao fazem parte do escopo de suporte, testes ou distribuicao. Esta politica substitui referencias anteriores a suporte Linux, inclusive na documentacao historica.

## Aplicativos e bibliotecas

Os aplicativos `pid-cli`, `pid-gui` e `pid-iced` rejeitam alvos nao Windows por meio de `build.rs`. A verificacao considera o alvo, nao o sistema do host. Compilacao cruzada para Windows exige ferramentas apropriadas e nao e validada pelo CI atual.

As bibliotecas de dominio permanecem independentes de plataforma quando possivel. Nao se removem algoritmos ou dependencias transitivas apenas porque tambem podem compilar em Linux; isso nao constitui suporte oficial a outra plataforma.

## CI Rust

O workflow `ci.yml` compila e testa os dois workspaces somente no Windows/MSVC e verifica a formatacao em Windows. A retirada do job Linux e uma decisao de escopo, nao a correcao da falha Linux registrada antes da migracao.

No PowerShell, a partir da raiz do repositorio:

```powershell
cargo fmt --manifest-path pid2hmi/Cargo.toml --all -- --check
cargo build --manifest-path pid2hmi/Cargo.toml --workspace --all-targets --target x86_64-pc-windows-msvc
cargo test --manifest-path pid2hmi/Cargo.toml --workspace --all-targets --target x86_64-pc-windows-msvc
cargo fmt --manifest-path pid2hmi/apps/pid-iced/Cargo.toml --all -- --check
cargo build --manifest-path pid2hmi/apps/pid-iced/Cargo.toml --workspace --all-targets --target x86_64-pc-windows-msvc
cargo test --manifest-path pid2hmi/apps/pid-iced/Cargo.toml --workspace --all-targets --target x86_64-pc-windows-msvc
```

## Migracao ainda em andamento

Este lote nao migra os workflows auxiliares `generate-pdfs.yml`, `format-audit.yml` e `reorganize-iced-upload.yml`, que ainda precisam de revisao para retirada de runners Linux. A remocao de todos os runners Linux ainda nao esta concluida.

A mudanca de plataforma nao certifica compilacao aprovada, funcionamento da interface, importacao PDF, instalacao MSI nem encerramento dos findings da auditoria. Poppler nao e incluido automaticamente no executavel ou instalador.
