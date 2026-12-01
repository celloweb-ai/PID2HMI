# PID2HMI

Prototipo Rust para converter P&IDs em modelos HMI/SCADA, com revisao humana.

## Estado da entrega

O app desktop adotado nesta entrega utiliza Iced. O codigo ainda nao foi compilado, executado ou validado por testes nesta entrega. Nao ha afirmacao de CI verde, conformidade ISA ou adequacao operacional.

## Organizacao

```text
.github/workflows/              automacoes
pid2hmi/
  Cargo.toml                    workspace nativo preservado
  crates/                       bibliotecas, CLI e GUI egui legada
  tests/                        testes e fixtures existentes
  apps/pid-iced/                app Iced, workspace independente
docs/
  examples/iced/                52 mockups, manifesto e gerador
  archive/root-upload/          arquivo download preservado
  img/                          ilustracoes historicas existentes
exemplo_fpso/                   exemplos sinteticos existentes
integracao/                     integracoes existentes
```

A raiz nao possui workspace Cargo: o workspace nativo permanece em pid2hmi/. Os manifests dos apps ficam nas respectivas pastas. O pid-gui legado nao foi removido nem migrado.

## Executar o desktop Iced

Da raiz do repositorio:

```sh
cd pid2hmi/apps/pid-iced
cargo fmt --all
cargo test --bin pid-iced
cargo run --release
```

O app depende dos crates locais pid-dxf/pid-isa e dos requisitos nativos do sistema para janela, renderizacao e dialogos. Nao ha Cargo.lock validado nesta entrega. Os comandos acima ainda precisam ser executados em ambiente Rust.

Funcionalidades em fonte: en-US/pt-BR, claro/escuro, importacao DXF local, revisao pendente/aceito/rejeitado, registro HMI CSV, catalogo de unidades JSON, mapeamento explicito com confirmacao e exportacao do DTO desktop em JSON.

[Instrucoes completas, exemplos e limites do desktop](pid2hmi/apps/pid-iced/README.md)

## Exemplos visuais

Mockups com dados sinteticos, desenhados por Python/Pillow. Nao sao capturas de execucao Iced. Canvas e biblioteca visual de simbolos sao propostas, nao recursos operacionais implementados.

![Revisao pt-BR, tema claro](docs/examples/iced/png/pt-BR/light/review.png)

![Revisao pt-BR, tema escuro](docs/examples/iced/png/pt-BR/dark/review.png)

![Indice dos 13 mockups em ingles, tema claro](docs/examples/iced/contact-sheet.png)

Sao 52 PNGs lossless: 13 telas, dois idiomas e dois temas. A reorganizacao identifica cada arquivo pelo SHA-256 do manifesto, sem deduzir idioma ou tema pelos sufixos dos uploads.

[Documentacao dos exemplos](docs/examples/iced/README.md)

```sh
# Da raiz do repositorio; requer Pillow e matplotlib
python docs/examples/iced/generate_mockups.py
```

O codigo da galeria nativa pid-iced-gallery nao estava entre os arquivos de codigo identificados nesta reorganizacao; nao e incluido nem anunciado como disponivel.

## Workspace nativo

```sh
# Da raiz do repositorio
cd pid2hmi
cargo test -p pid-dxf -p pid-isa
```

A reorganizacao nao modifica crates, testes, dependencias ou membros do workspace nativo. O app Iced e isolado e nao participa automaticamente do CI desse workspace.

## Limitacoes

- Sem compilacao, testes Rust, screenshots reais ou auditoria de acessibilidade nesta entrega.
- DXF desktop: UTF-8 ASCII, ate 2 MB, ate 2000 tags unicas; binario e secao BLOCKS rejeitados.
- Tags sao candidatas sintaticas, nao uma certificacao semantica ISA.
- Somente registros HMI ativos sao aplicados. Multiplos pares funcao/unidade exigem expansao explicita. VInculos existentes sao preservados.
- Aliases normalizam rotulos, nao valores. bar e barg sao distintos.
- Canvas, zoom, editor de simbolos, restore JSON e exportadores de destino nao estao conectados ao app.
- JSON desktop usa DTO proprio, nao PidModel do CLI nem JSON Leptos anterior. Registro e catalogo devem ser guardados separadamente.
- Parsing e enriquecimento no thread de UI; sem benchmark ou tabelas virtualizadas.
- Sem controle ao vivo ou trilha de auditoria persistente. Nao usar em planta sem validacao independente.

## Documentacao

- [Modulos: documento historico](pid2hmi/MODULES.md)
- [Especificacao v0.1](Especificacao_PID2HMI_v0.1.pdf)
- [Relatorio ilustrativo](Relatorio_Conferencia_Tags_PID.pdf)
- [Licenca MIT](LICENSE)
