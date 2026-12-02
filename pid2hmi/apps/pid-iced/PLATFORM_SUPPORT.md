# Plataformas suportadas pelo app Iced

O aplicativo desktop `pid-iced` tem suporte somente a Windows. O alvo validado pela configuracao de CI e `x86_64-pc-windows-msvc`. A aprovacao efetiva depende do resultado de cada execucao; a configuracao nao comprova funcionamento. Linux e macOS nao sao suportados.

O script `build.rs` rejeita alvos nao Windows, verificando o sistema operacional do alvo e nao o do host. Compilacao cruzada requer ferramentas apropriadas e nao e validada pelo CI atual.

## Desenvolvimento no Windows

Na pasta `pid2hmi/apps/pid-iced`, com Rust/MSVC e ferramentas de compilacao instaladas:

```powershell
cargo fmt --all -- --check
cargo build --workspace --all-targets --target x86_64-pc-windows-msvc
cargo test --workspace --all-targets --target x86_64-pc-windows-msvc
cargo run --release --target x86_64-pc-windows-msvc
```

O workspace principal tambem adota suporte Windows-only. A politica e o estado da migracao das automacoes estao em `../../../PLATFORM_SUPPORT.md`. A interface legada `pid-gui` nao foi removida.

A retirada dos testes Linux e uma mudanca de escopo, nao uma correcao dos erros anteriores. O MSI exige validacao separada. Veja `PDF_IMPORT.md` para Poppler e `INSTALLER.md` para limitacoes do instalador.
