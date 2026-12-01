## Exemplos visuais — Iced

Mockups de referência, com dados sintéticos; não são capturas de execução do app. O canvas e a biblioteca visual de símbolos são propostas em desenvolvimento.

![Revisão em português — tema claro](docs/examples/iced/png/pt-BR/light/review.png)

![Revisão em português — tema escuro](docs/examples/iced/png/pt-BR/dark/review.png)

[Galeria completa, gerador e instruções](docs/examples/iced/README.md)

### Executar os exemplos

```sh
# App de revisão, parser e registro HMI
cd pid2hmi/apps/pid-iced
cargo test --bin pid-iced
cargo run --release

# Galeria de referências PNG, a partir da raiz do repositório
cd pid2hmi/apps/pid-iced-gallery
cargo run --release
```

Os dois comandos cd acima partem, separadamente, da raiz do repositório.
Código Rust não compilado nem testado nesta entrega. Os workspaces são independentes do workspace nativo. As imagens propostas não indicam paridade completa com os recursos do app.
