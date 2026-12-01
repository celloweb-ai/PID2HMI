# Integracao PID2HMI + pi-vision-display-extractor

Ponte entre o modelo `PidModel` do PID2HMI e o projeto existente `pi-vision-display-extractor`.

## Arquivos

- `bridge.rs` — conversao de `PidModel` para SVG e extracao de lista mestre/rastreabilidade
- `merge_pipeline.sh` — script que executa o pipeline completo (DXF → SVG + relatorio)
- `.gitignore` — arquivos ignorados pelo Git

## Uso

```bash
./merge_pipeline.sh entrada.dxf saida/
```
