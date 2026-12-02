# Plataformas suportadas pelo app Iced

O app desktop `pid-iced` compila e passa nos testes em **Windows** e **Linux**. As duas plataformas são verificadas a cada push e pull request pelo workflow [`ci.yml`](../../../.github/workflows/ci.yml).

| Plataforma | Alvo | CI (build + testes) | Distribuição |
|---|---|---|---|
| Windows x64 | `x86_64-pc-windows-msvc` | ✅ | Executável release com SHA-256 no CI; instaladores NSIS/WiX via [`INSTALLER.md`](INSTALLER.md) |
| Linux x64 | `x86_64-unknown-linux-gnu` | ✅ | Sem pacote; compile a partir do código-fonte |
| macOS | — | Não verificado | Não suportado no momento |

O antigo `build.rs`, que rejeitava alvos que não fossem Windows, foi removido. Não há mais bloqueio de plataforma na compilação.

## Windows

Na pasta `pid2hmi/apps/pid-iced`, com Rust MSVC estável e as ferramentas C++/Windows SDK instaladas:

```powershell
cargo fmt --all -- --check
cargo build --workspace --all-targets --target x86_64-pc-windows-msvc
cargo test --workspace --all-targets --target x86_64-pc-windows-msvc
cargo run --release --target x86_64-pc-windows-msvc
```

## Linux

Instale as dependências de janela, renderização e diálogos (exemplo para Debian/Ubuntu, o mesmo conjunto usado no CI):

```sh
sudo apt-get install -y pkg-config libx11-dev libxi-dev libxcursor-dev libxrandr-dev \
  libxinerama-dev libxkbcommon-dev libwayland-dev libgl1-mesa-dev libegl1-mesa-dev libgtk-3-dev
```

Depois, na pasta `pid2hmi/apps/pid-iced`:

```sh
cargo fmt --all -- --check
cargo build --workspace --all-targets
cargo test --workspace --all-targets
cargo run --release
```

## O que a verificação cobre

- Compilação de todos os alvos e execução dos testes automatizados nas duas plataformas.
- A interface gráfica não é exercitada pelo CI: abrir janelas, diálogos nativos e renderização em GPU dependem do sistema operacional e do driver de vídeo e devem ser conferidos manualmente.
- A importação de PDF não depende do Poppler em nenhuma das plataformas (ver [`PDF_IMPORT.md`](PDF_IMPORT.md)).
- O OCR é opcional (`--features ocr`) e exige os modelos ONNX em `PID2HMI_OCR_MODELS_DIR`.

## Licença

O código do PID2HMI, incluindo este app, é distribuído sob a licença [MIT](../../../LICENSE).

### Dependências de terceiros

| Dependência | Licença | Uso no app | Observação |
|---|---|---|---|
| [`acadrust`](https://crates.io/crates/acadrust/0.6.9) 0.6.9 | **MPL-2.0** | Leitura de DXF/DWG, via `pid-dxf` | Copyleft fraco, por arquivo; entra em todos os binários do app |
| `oar-ocr` 0.11.1 | Apache-2.0 (conforme a documentação do `pid-ocr`) | OCR opcional (`--features ocr`), via `pid-ocr` | Só entra no binário se a feature for habilitada |
| Demais dependências diretas (`iced`, `rfd`, `resvg`, `pdf_oxide`, `tokio`, `serde`, `serde_json`, `csv`, `rstar` e outras) | MIT, Apache-2.0, MIT OR Apache-2.0 ou Unlicense/MIT | — | Conferidas pelo `cargo metadata` |

A tabela cobre só as dependências diretas. Dependências transitivas não foram auditadas; use `cargo deny check licenses` para essa verificação.

#### O que a MPL-2.0 exige

A MPL-2.0 é copyleft por arquivo. O `acadrust` é usado como dependência sem modificações, e o código do PID2HMI continua sob MIT. Mesmo assim, ao distribuir o executável Windows, os instaladores NSIS/WiX ou um binário Linux:

- informe que o binário contém código sob MPL-2.0 e indique onde obter o código-fonte do `acadrust`;
- se algum arquivo do `acadrust` for modificado, essas modificações precisam ser publicadas sob MPL-2.0.

Hoje, a lista `resources` de `[package.metadata.packager]` no `Cargo.toml` inclui só o `LICENSE` do projeto e o `PDF_IMPORT.md`. Os instaladores ainda não trazem um aviso de licenças de terceiros.

Isto não é aconselhamento jurídico. Para uso comercial ou redistribuição, confirme com o responsável jurídico do projeto.
