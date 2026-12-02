# P&Id2HMI — exemplos visuais Iced

Entrega regenerada em 2026-12-01; não é idêntica aos ZIPs anteriores. 52 mockups PNG lossless: 13 telas × 2 idiomas × 2 temas. Resolução 1440 × 960, RGB. Há também contact-sheet.png com as 13 telas em en-US/light.

## Distinção importante

As imagens foram desenhadas por Python/Pillow. NÃO são capturas de uma execução Iced e não provam comportamento do app, conformidade ISA ou acessibilidade. Todas contêm aviso visível de mockup/dados sintéticos. Canvas gráfico e cartões de símbolos são propostas, não recursos operacionais implementados. Alguns detalhes de produto desenhados (gerenciar/restaurar projeto, descrições de unidades, layout do inspetor e critérios de qualidade) também são propostas e não estão no app atual.

As imagens usam três registros ilustrativos para manter coerência visual. Não são exportações do exemplo DXF/CSV do pacote desktop: aquele exemplo inclui LIT futuro e PIT com múltiplas funções para exercitar revisão. Nenhuma figura contém P&ID real da planta.

## Arquivos

- png/{en-US,pt-BR}/{light,dark}/*.png — 52 imagens
- contact-sheet.png — índice visual
- manifest.json — caminhos relativos a esta pasta e SHA-256 das 52 imagens
- screens.json — nomes e idiomas
- generate_mockups.py — gerador reproduzível de layouts (Python + Pillow + matplotlib)
- ../../../pid2hmi/apps/pid-iced-gallery — viewer nativo (localizar pela raiz do repositório)

## Visualizar em Iced

Da raiz do repositório:

```sh
cd pid2hmi/apps/pid-iced-gallery
cargo run --release
```

A galeria exibe PNGs dentro de janela Iced; não converte controles desenhados em widgets funcionais. Código Rust não compilado nem executado nesta entrega. O app de revisão real fica no pacote separado pid-iced.

## Regenerar PNGs

```sh
python -m pip install pillow matplotlib
python docs/examples/iced/generate_mockups.py
```

O gerador foi executado nesta entrega. Resultados podem variar entre versões Pillow/fontes. Use os hashes do manifesto para identificar os arquivos efetivamente entregues, não para prometer reprodução byte a byte em outro ambiente.

## Telas

1. Overview / Visão geral — `overview.png`
2. Projects / Projetos — `projects.png`
3. Import DXF / Importar DXF — `import.png`
4. Review workspace / Área de revisão — `review.png`
5. HMI registry / Registro HMI — `registry.png`
6. Unit catalog / Catálogo de unidades — `units.png`
7. Symbol library / Biblioteca de símbolos — `symbols.png`
8. HMI mapping / Mapeamento HMI — `mapping.png`
9. Screen preview / Prévia de tela — `preview.png`
10. Export center / Central de exportação — `export.png`
11. Quality report / Relatório de qualidade — `quality.png`
12. Activity / Atividade — `activity.png`
13. Settings & help / Configurações e ajuda — `settings.png`

## Verificação

52 PNGs decodificados e verificados quanto a tamanho, formato e modo RGB. Manifesto com SHA-256. ZIP com CRC conferido. Código Python com sintaxe verificada e executado. Não houve build/teste Rust, screenshots do SO, auditoria de acessibilidade ou comprovação de equivalência visual do app.

## Capturas reais futuras

Após compilar o app, salve capturas em pasta separada, com commit/OS/escala/data. Não renomeie estes mockups como screenshots de execução.
