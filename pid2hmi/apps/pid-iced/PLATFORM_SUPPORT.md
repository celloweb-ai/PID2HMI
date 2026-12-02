# Plataformas suportadas pelo app Iced

O aplicativo desktop `pid-iced` tem suporte somente a Windows. O alvo de compilacao e testes do CI e `x86_64-pc-windows-msvc`. Linux e macOS nao sao plataformas suportadas por este app.

O script `build.rs` rejeita alvos que nao sejam Windows. A verificacao usa o sistema operacional do alvo, nao o do host: compilacao cruzada para Windows nao e bloqueada por esta politica, mas exige uma toolchain apropriada e nao e validada pelo CI atual.

## Desenvolvimento no Windows

Na pasta `pid2hmi/apps/pid-iced`, com Rust/MSVC e as ferramentas de compilacao necessarias instaladas:

```powershell
cargo fmt --all -- --check
cargo build --workspace --all-targets --target x86_64-pc-windows-msvc
cargo test --workspace --all-targets --target x86_64-pc-windows-msvc
cargo run --release --target x86_64-pc-windows-msvc
```

A formatacao do codigo pode continuar sendo verificada em um runner Linux; isso nao compila nem executa o app e nao representa suporte Linux.

## Limites da mudanca

Esta politica aplica-se apenas a `pid2hmi/apps/pid-iced`. O workspace principal `pid2hmi` e suas bibliotecas continuam com compilacao e testes Linux e Windows no CI. A interface legada `pid-gui` nao e removida nesta alteracao.

A retirada do job Linux do Iced e uma mudanca de escopo, nao uma correcao dos erros do workspace principal nem uma certificacao de funcionamento no Windows. O empacotamento MSI continua sujeito a validacao separada. Veja `PDF_IMPORT.md` para requisitos de Poppler e `INSTALLER.md` para limitacoes do instalador.
