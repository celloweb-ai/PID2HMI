# Instaladores Windows do P&Id2HMI com cargo-packager

Este guia documenta a geracao dos instaladores Windows (NSIS `.exe` e WiX `.msi`) do **P&Id2HMI** (`pid-iced`) usando `cargo-packager` `0.11.8` (licenca MIT/Apache-2.0), substituindo o `cargo-bundle` anterior.

## Geracao local

Requisitos: Windows x64, Rust MSVC estavel e ferramentas C++/Windows SDK. Na pasta `pid2hmi/apps/pid-iced`, execute:

```powershell
cargo install cargo-packager --version 0.11.8 --locked
cargo test --workspace --all-targets --target x86_64-pc-windows-msvc
cargo build --release --bin pid-iced --target x86_64-pc-windows-msvc
cargo packager --release --target x86_64-pc-windows-msvc --formats nsis,wix --out-dir target/packager --binaries-dir target/x86_64-pc-windows-msvc/release
```

Os instaladores sao gerados em `target/packager/`. O identificador `io.github.celloweb-ai.pid2hmi` em `[package.metadata.packager]` e estavel e nao deve ser alterado arbitrariamente entre versoes. O campo `productName` permanece como `PId2HMI` (sem `&`) porque o `cargo-packager 0.11.8` renderiza templates WiX XML com `handlebars::no_escape` e caminhos Windows sem `&` evitam quebras em scripts `cmd.exe`. A versao vem de `[package].version`.

Recursos adicionais e eventuais DLLs nativas (como `pdfium.dll`, se adotado no futuro) devem ser declarados na lista `resources` de `[package.metadata.packager]` em `Cargo.toml`, sendo instalados ao lado do executavel `pid-iced.exe`.

## Licenca e politicas

- `cargo-packager 0.11.8` e distribuido sob MIT/Apache-2.0.
- O empacotamento NSIS (`.exe`) e WiX v3 (`.msi`, MS-RL) nao utiliza `cargo-bundle --features windows-signing` (GPL) nem WiX v6/v7 (OSMF EULA).
- Nenhuma assinatura digital comercial e aplicada nesta entrega.

## GitHub Actions

O workflow `Windows installers (cargo-packager)` (`.github/workflows/installer-windows.yml`) e acionado manualmente via `workflow_dispatch`, com o parametro opcional `formats` (`nsis,wix`, `nsis` ou `wix`). Ele executa os testes do workspace Iced, compila o binario em release, empacota os instaladores com `cargo-packager 0.11.8`, gera checksums SHA-256 e realiza um smoke test de instalacao/desinstalacao silenciosa do `.msi` via `msiexec.exe`.

Os artefatos e logs de diagnostico ficam disponiveis na execucao por 14 dias.

## Instalacao e limites

Extraia o artefato baixado do Actions e verifique a integridade com `Get-FileHash -Algorithm SHA256` comparando com o arquivo `.sha256` correspondente.

- O instalador NSIS usa `installMode = "currentUser"` por padrao (sem exigir privilegios de administrador).
- O instalador MSI pode solicitar elevacao de privilegios conforme a politica da maquina.
- A importacao de PDF vetorial ja e nativa via `pdf_oxide 0.3.78` (sem necessidade de instalar Poppler), conforme `PDF_IMPORT.md`.
- Referencia: https://crates.io/crates/cargo-packager/0.11.8
