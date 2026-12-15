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

O monorepo adota **versionamento unificado** (`[workspace.package].version` em `pid2hmi/Cargo.toml`, herdado pelos 8 crates internos via `version.workspace = true` e alinhado ao aplicativo desktop `pid-desktop`). O workflow `.github/workflows/release-on-tag.yml` valida estritamente que a tag `vX.Y.Z` coincide com todos os **4 manifests** (`pid2hmi/Cargo.toml`, `package.json`, `src-tauri/Cargo.toml` e `tauri.conf.json`). `StepperHeader.tsx` e `HelpAboutModals.tsx` leem a versão automaticamente de `package.json`. Para manter consistência em todo o repositório, atualize os **11 arquivos** abaixo:

1. `pid2hmi/Cargo.toml` (`[workspace.package].version` — herdado automaticamente por todos os `pid2hmi/crates/*/Cargo.toml`)
2. `pid2hmi/Cargo.lock` (pacotes internos do workspace — validar com `cargo metadata --locked`)
3. `pid2hmi/apps/pid-desktop/src-tauri/tauri.conf.json` (`"version"`)
4. `pid2hmi/apps/pid-desktop/src-tauri/Cargo.toml` (`version`)
5. `pid2hmi/apps/pid-desktop/src-tauri/Cargo.lock` (pacote `pid-desktop` e crates internos — validar com `cargo metadata --locked`)
6. `pid2hmi/apps/pid-desktop/package.json` (`"version"`)
7. `pid2hmi/apps/pid-desktop/package-lock.json` (`"version"` raiz e `packages[""].version`)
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

1. Verifica `v<version> == <tag>` nos 4 manifests (`pid2hmi/Cargo.toml`, `package.json`, `src-tauri/Cargo.toml` e `tauri.conf.json`).
2. Executa `npm ci && npm run build`, `cargo fmt --check`, `cargo test --locked` e `cargo clippy --locked -D warnings` em Windows MSVC tanto no workspace principal (`pid2hmi/`) quanto no desktop Tauri (`src-tauri/`).
3. Prepara a assinatura Authenticode condicional via `--config` (`bundle.windows.signCommand`, quando os segredos estão configurados) e compila os instaladores Tauri v2 (`npx tauri build --bundles nsis,msi`), garantindo assinatura tanto do `PID2HMI.exe` interno empacotado dentro dos instaladores quanto dos próprios arquivos `.exe` (NSIS) e `.msi` (WiX), seguido de verificação `signtool verify /pa /v` e limpeza `if: always()` dos temporários.
4. Empacota `PID2HMI_<version>_x64-portable.zip` (com `PID2HMI.exe`, `LICENSE.txt`, `THIRD-PARTY-NOTICES.txt` canônico da raiz e `README-PORTABLE.txt`) e gera `SHA256SUMS.txt` (LF Unix), validando a presença obrigatória dos instaladores NSIS e WiX.
5. Valida o isolamento de assinatura pública (exigindo `Status == Valid` em todos os artefatos quando assinado, e rejeitando qualquer certificado autoassinado, corrompido ou certificado local de teste antes de publicar; caso não haja assinatura pública configurada, registra a ausência de assinatura de forma honesta). Para testes locais de assinatura Authenticode no Windows, consulte [`docs/WINDOWS_LOCAL_SIGNING.md`](WINDOWS_LOCAL_SIGNING.md) — fluxo estritamente local, jamais usado em releases públicas.
6. Valida todos os checksums via `sha256sum -c` e publica diretamente o **GitHub Release** com os 4 artefatos (`.exe`, `.msi`, `-portable.zip`, `SHA256SUMS.txt`) **sem depender da cota de Actions Artifacts**.

> **Republicação manual de tag existente:** caso precise reconstruir uma tag já publicada, execute *Actions → Release on Tag (Tauri v2) → Run workflow* informando a tag (ex.: `v0.15.8`).

### Status e Gancho de Assinatura Digital Authenticode (Windows)
- **Gancho condicional no CI (`release-on-tag.yml`):** antes do build Tauri v2, o step `Preparar assinatura digital Authenticode condicional (P2H-R5)` verifica os segredos de repositório abaixo:
  - `WINDOWS_SIGN_CERT_BASE64` *(obrigatório para assinar)*: certificado Authenticode PKCS#12 (`.pfx`) emitido por CA pública confiável, codificado em Base64.
  - `WINDOWS_SIGN_CERT_PASSWORD` *(obrigatório para assinar)*: senha do arquivo `.pfx`.
  - `WINDOWS_SIGN_TIMESTAMP_URL` *(opcional)*: servidor RFC 3161 de *timestamp* (padrão: `http://timestamp.digicert.com`).
- **Quando os segredos estão configurados:** o workflow decodifica o `.pfx` em arquivo temporário dentro de `RUNNER_TEMP`, gera um `--config` Tauri temporário apontando `bundle.windows.signCommand` para um helper PowerShell que lê a senha apenas por variável de ambiente (nunca em arquivo/linha de comando), assina o `PID2HMI.exe` interno, o instalador NSIS (`.exe`) e o instalador WiX (`.msi`) durante o `tauri build` via `signtool.exe sign /fd SHA256 /tr <url> /td SHA256`, valida cada artefato com `signtool.exe verify /pa /v` e remove os temporários em um step `if: always()` antes de empacotar o `-portable.zip` e calcular `SHA256SUMS.txt`.
- **Quando os segredos não estão configurados:** o workflow registra aviso explícito (`Unsigned build — Authenticode secrets not configured`), conclui a publicação sem interromper o pipeline e marca a nota de release como build não assinado para revisão de engenharia.
- **Integridade verificável:** todo release inclui `SHA256SUMS.txt` validado no CI (`sha256sum -c`) e passa previamente por `cargo deny check`, `cargo audit` e `npm audit --audit-level=high`.
- **Política de segurança:** nunca utilize certificados autoassinados nos segredos de release público. Certificados de produção devem ser emitidos por CA pública confiável (EV/OV ou Azure Trusted Signing).

---

## 5. Validação Pós-Publicação

1. Acompanhar `gh run list --workflow "Release on Tag (Tauri v2)" --limit 3` até conclusão `success`.
2. Conferir os 4 assets no GitHub Release (`gh release view vX.Y.Z --json url,assets`).
3. Validar em bancada Windows / AVEVA PI Vision conforme `docs/qa/TEST_PLAN.md` §5 antes de qualquer uso operacional.
