# Procedimento de Subida de Revisão e Release — PID2HMI

Este documento padroniza todas as etapas obrigatórias para preparar, validar, promover na branch `main` e publicar uma nova versão (`vX.Y.Z`) do **PID2HMI** no GitHub, com geração automática de instaladores Windows x64 (`.exe`, `.msi`, `-portable.zip` e `SHA256SUMS.txt`).

---

## 1. Pré-requisitos e Validação Local Obrigatória

Execute toda a bateria abaixo antes de mesclar qualquer PR ou criar tag de release (no Linux/CI local use `CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0` para evitar crescimento excessivo de `target/`):

```bash
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0

# 1. Workspace principal (crates + CLI + QA Gate + neutralidade)
cargo fmt --manifest-path pid2hmi/Cargo.toml --all -- --check
cargo clippy --locked --manifest-path pid2hmi/Cargo.toml --workspace --all-targets -- -D warnings
cargo test --locked --manifest-path pid2hmi/Cargo.toml --workspace --all-targets

# 2. Backend desktop Tauri v2 (src-tauri)
cargo fmt --manifest-path pid2hmi/apps/pid-desktop/src-tauri/Cargo.toml --all -- --check
cargo clippy --locked --manifest-path pid2hmi/apps/pid-desktop/src-tauri/Cargo.toml --workspace --all-targets -- -D warnings
cargo test --locked --manifest-path pid2hmi/apps/pid-desktop/src-tauri/Cargo.toml --workspace --all-targets

# 3. Frontend React + TypeScript + Vite
npm --prefix pid2hmi/apps/pid-desktop run build
```

> **Atenção ao `--locked` e `cargo-deny`:** Ambos os `Cargo.lock` (`pid2hmi/Cargo.lock` e `pid2hmi/apps/pid-desktop/src-tauri/Cargo.lock`) são versionados e verificados pela CI (incluindo `cargo-deny` com `deny.toml`). Sempre atualize o lockfile correspondente se alterar qualquer versão ou dependência.

---

## 2. Checklist de Bump de Versão (`vX.Y.Z`)

O workflow `.github/workflows/release-on-tag.yml` valida estritamente que a tag `vX.Y.Z` coincide com `pid2hmi/apps/pid-desktop/src-tauri/tauri.conf.json`. Para manter consistência em todo o repositório, atualize os **11 arquivos** abaixo:

1. `pid2hmi/apps/pid-desktop/src-tauri/tauri.conf.json` (`"version"`)
2. `pid2hmi/apps/pid-desktop/src-tauri/Cargo.toml` (`version`)
3. `pid2hmi/apps/pid-desktop/src-tauri/Cargo.lock` (pacote `pid-desktop` — validar com `cargo metadata --locked`)
4. `pid2hmi/apps/pid-desktop/package.json` (`"version"`)
5. `pid2hmi/apps/pid-desktop/package-lock.json` (`"version"` raiz e `packages[""].version`)
6. `pid2hmi/apps/pid-desktop/src/components/StepperHeader.tsx` (`RUST / vX.Y.Z`)
7. `pid2hmi/apps/pid-desktop/src/components/HelpAboutModals.tsx` (`PID2HMI vX.Y.Z`)
8. `README.md` (badge, aviso de status e tabela de componentes)
9. `pid2hmi/README.md` (tabela de apps)
10. `pid2hmi/MODULES.md` (seção `apps/pid-desktop`)
11. `docs/MANUAL_DE_UTILIZACAO.md` (título `# Manual de Utilização — PID2HMI (pid-desktop vX.Y.Z)`)

### Documentação de QA
- Preservar os resultados históricos de versões anteriores em `docs/qa/TEST_RESULTS.md` e acrescentar nova seção com os comandos executados, contagens reais de testes e escopo não executado (`PIV-01..06`, `M10`, `VIS-07`).
- Atualizar `docs/qa/KNOWN_LIMITATIONS.md` mantendo a distinção clara entre itens resolvidos e limitações remanescentes.

---

## 3. Fluxo Git e Publicação no GitHub

1. **Pull Request:** manter o desenvolvimento em branch dedicada (`feat/...` ou `fix/...`), verificar CI (`CI` + `PID2HMI Desktop (Tauri v2)`) e mesclar na `main`.
2. **Commit de bump na `main` (ou no PR final):**
   ```bash
   git checkout main && git pull --ff-only
   git commit -m "release: bump PID2HMI Desktop version to vX.Y.Z"
   git push origin main
   ```
3. **Tag anotada (dispara build + publicação automática):**
   ```bash
   git tag -a vX.Y.Z -m "PID2HMI vX.Y.Z — <resumo curto>"
   git push origin vX.Y.Z
   ```

---

## 4. Pipeline Automatizado de Release (`release-on-tag.yml`)

Ao receber o push da tag `vX.Y.Z`, o workflow **Release on Tag (Tauri v2)** executa em `windows-latest`:

1. Verifica `v<tauri.conf.json.version> == <tag>`.
2. Executa `npm ci && npm run build`, `cargo fmt --check`, `cargo test --locked` e `cargo clippy --locked -D warnings` em Windows MSVC.
3. Compila instaladores Tauri v2 (`npx tauri build --bundles nsis,msi`).
4. Empacota `PID2HMI_<version>_x64-portable.zip` (com `PID2HMI.exe`, `LICENSE.txt` e `README-PORTABLE.txt`) e gera `SHA256SUMS.txt` (LF Unix).
5. Valida todos os checksums via `sha256sum -c` e publica diretamente o **GitHub Release** com os 4 artefatos (`.exe`, `.msi`, `-portable.zip`, `SHA256SUMS.txt`) **sem depender da cota de Actions Artifacts**.

> **Republicação manual de tag existente:** caso precise reconstruir uma tag já publicada, execute *Actions → Release on Tag (Tauri v2) → Run workflow* informando a tag (ex.: `v0.13.0`).

### Status de Assinatura Digital Authenticode (Windows)
- **Releases públicas atuais (`release-on-tag.yml`):** os binários e instaladores Windows (`.exe`, `.msi`, `PID2HMI.exe` no ZIP portátil) são distribuídos **sem assinatura Authenticode pública** (sem certificado EV/OV ou Azure Trusted Signing configurado no CI), destinados à revisão de engenharia em ambientes controlados.
- **Integridade verificável:** todo release inclui `SHA256SUMS.txt` validado no CI (`sha256sum -c`) e passa previamente por `cargo deny check`, `cargo audit` e `npm audit --audit-level=high`.
- **Requisito para distribuição externa / produção:** antes de qualquer distribuição corporativa a terceiros, configure um certificado Authenticode emitido por CA pública confiável (ou Trusted Signing) em segredos protegidos do CI, com *timestamp* RFC 3161 (`/tr ... /td SHA256`). Nunca utilize certificados autoassinados em releases públicas.

---

## 5. Validação Pós-Publicação

1. Acompanhar `gh run list --workflow "Release on Tag (Tauri v2)" --limit 3` até conclusão `success`.
2. Conferir os 4 assets no GitHub Release (`gh release view vX.Y.Z --json url,assets`).
3. Validar em bancada Windows / AVEVA PI Vision conforme `docs/qa/TEST_PLAN.md` §5 antes de qualquer uso operacional.
