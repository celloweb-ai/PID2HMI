# Assinatura Authenticode Local para Testes no Windows — PID2HMI

Este documento descreve o fluxo automatizado de **assinatura Authenticode local com certificado autoassinado** para builds de teste do **PID2HMI** em estações Windows controladas.

---

## 1. Propósito e Limitações Fundamentais

Este fluxo existe **exclusivamente para testes locais em máquinas controladas pelo desenvolvedor ou equipe de engenharia**.

> **IMPORTANTE — O que um certificado autoassinado NÃO faz:**
> - **NÃO elimina universalmente** o aviso do Windows Defender SmartScreen;
> - **NÃO cria reputação pública** perante a Microsoft ou terceiros;
> - **NÃO torna o instalador confiável em computadores de terceiros**;
> - **NÃO substitui** um certificado de assinatura de código público (CA confiável / EV / Trusted Signing) para distribuição externa;
> - **NÃO certifica a segurança do software** nem altera regras de segurança de processo do PID2HMI.

### Distinção entre conceitos de segurança

| Conceito | O que significa | Coberto por este fluxo local? |
|---|---|---|
| **Identidade do publicador** | Quem emitiu o certificado (`Subject`) e qual autoridade (CA) o validou | Apenas identidade local autoassinada (`CN=PID2HMI - Testes Locais`), sem CA pública |
| **Validade criptográfica da assinatura** | Garantia de que o binário não foi alterado após ser assinado (hash SHA-256 + assinatura RSA) | **Sim** (verificado via `Get-AuthenticodeSignature` e `signtool verify /pa /v`) |
| **Confiança local no certificado** | O Windows do usuário atual aceita o certificado autoassinado por ele estar em `Cert:\CurrentUser\Root` | **Sim, apenas na conta do usuário atual**, após consentimento explícito |
| **Reputação do SmartScreen** | Confiança baseada em histórico global, telemetria e CA pública | **Não** — certificados autoassinados nunca constroem reputação pública |
| **Assinatura do atualizador Tauri** | Chave criptográfica do plugin updater do Tauri (`TAURI_SIGNING_PRIVATE_KEY`) para pacotes de auto-update | **Não** — são mecanismos independentes; a assinatura do atualizador Tauri **não substitui** Authenticode |

### Garantias de segurança deste fluxo
- Nunca desativa SmartScreen, Microsoft Defender, UAC, Smart App Control ou políticas corporativas.
- Nunca habilita *driver test signing* (`bcdedit /set testsigning on`).
- Nunca altera a política global de execução do PowerShell (`Set-ExecutionPolicy` não é usado de forma persistente).
- Nunca instala certificado raiz durante inicialização do app, instalação do app, atualização do app ou build comum (`npm run build` / `npx tauri build`).
- Nunca gera arquivo `.pfx`, senha ou chave privada exportável — a chave privada fica marcada como `NonExportable` em `Cert:\CurrentUser\My`.
- Nunca solicita que usuários finais instalem certificados raiz como mecanismo de distribuição.
- Nunca envia dados a serviços externos durante a preparação do certificado (e o *timestamping* no build é **opt-in**).

---

## 2. Requisitos Windows

- **Sistema operacional:** Windows 10 ou Windows 11 (x64).
- **PowerShell:** Windows PowerShell 5.1 (nativo no Windows) ou PowerShell 7+.
- **Módulo PKI do Windows:** cmdlets `New-SelfSignedCertificate`, `Export-Certificate` e `Import-Certificate` (nativos no Windows 10/11).
- **Windows 10/11 SDK (`signtool.exe`):** descoberto automaticamente em `PATH`, `PID2HMI_SIGNTOOL_PATH` ou qualquer versão instalada em `Windows Kits\10\bin\<versão>\x64\signtool.exe` (sem versão fixa hardcoded).
- **Toolchain do projeto:** Node.js + npm e Rust MSVC (os mesmos já usados no build local do PID2HMI).

> **Em Linux e macOS:** os comandos `windows:signing:*` e `windows:build:signed-local` encerram com código de saída diferente de zero e mensagem orientativa clara, sem tentar acessar `Cert:\` ou ferramentas Windows. O build normal (`npm run build` / `npx tauri build`) continua funcionando normalmente.

---

## 3. Comandos Completos (a partir da raiz do repositório)

Todos os comandos abaixo devem ser executados a partir da **raiz do repositório (`PID2HMI/`)**:

```powershell
# 1. Preparar certificado local de teste e autorizar confiança local (interativo)
npm --prefix pid2hmi/apps/pid-desktop run windows:signing:init

# 2. Gerar build local assinado (EXE + NSIS + WiX MSI + ZIP portátil) e validar assinaturas
npm --prefix pid2hmi/apps/pid-desktop run windows:build:signed-local

# 3. Revalidar assinaturas Authenticode dos artefatos gerados
npm --prefix pid2hmi/apps/pid-desktop run windows:signing:verify

# 4. Remover a confiança local (mantendo o certificado pessoal por padrão)
npm --prefix pid2hmi/apps/pid-desktop run windows:signing:remove
```

Para passar argumentos específicos aos scripts PowerShell via `npm`, utilize `--`:

```powershell
# Preparação com consentimento explícito em ambiente não interativo
npm --prefix pid2hmi/apps/pid-desktop run windows:signing:init -- -TrustCurrentUser

# Preparação apenas do certificado (sem instalar confiança em CurrentUser\Root ainda)
npm --prefix pid2hmi/apps/pid-desktop run windows:signing:init -- -NoTrustPrompt

# Build somente NSIS (sem MSI) com timestamp RFC3161 opt-in
npm --prefix pid2hmi/apps/pid-desktop run windows:build:signed-local -- -Bundles nsis -TimestampUrl http://timestamp.digicert.com

# Remoção completa (confiança local + certificado pessoal irrecuperável)
npm --prefix pid2hmi/apps/pid-desktop run windows:signing:remove -- -RemovePersonalCertificate
```

---

## 4. Preparação do Certificado e Política de Confiança Local

Script: [`scripts/windows/Initialize-LocalSigning.ps1`](../scripts/windows/Initialize-LocalSigning.ps1)

1. Cria (apenas se ainda não existir um certificado válido gerenciado por este fluxo) um certificado em `Cert:\CurrentUser\My`:
   - `Type`: `CodeSigningCert` (EKU `1.3.6.1.5.5.7.3.3`)
   - `Subject`: `CN=PID2HMI - Testes Locais`
   - `FriendlyName`: `PID2HMI - Assinatura de Teste`
   - `KeyAlgorithm`: RSA 2048 bits, `HashAlgorithm`: SHA256
   - `KeyExportPolicy`: `NonExportable` (nenhum `.pfx` é gerado)
   - Validade: 1 ano
2. Grava **somente metadados não secretos** em `%LOCALAPPDATA%\PID2HMI\LocalSigning\metadata.json` (`schemaVersion`, `managedBy`, `thumbprint`, `subject`, `createdAt`, `notAfter`, estado de confiança e caminho do `.cer` público).
3. Exporta apenas a parte pública em `%LOCALAPPDATA%\PID2HMI\LocalSigning\pid2hmi-local-test-public.cer`.
4. **Confiança local como etapa separada:**
   - Exibe o `Subject` e o `Thumbprint` exatos, explica que a confiança é limitada ao usuário atual e que não remove avisos em terceiros.
   - Em modo interativo, solicita confirmação explícita `[s/N]` antes de importar em `Cert:\CurrentUser\Root`.
   - Em modo não interativo (CI/piped stdin), **jamais consente automaticamente**: falha com código `2` orientando o uso explícito de `-TrustCurrentUser` (ou `-NoTrustPrompt` para criar apenas o certificado pessoal sem instalar confiança).
   - O script `npm run windows:signing:init` **nunca** passa `-TrustCurrentUser` automaticamente.

### Por que `Cert:\CurrentUser\Root` e não `TrustedPublisher` ou `LocalMachine\Root`?
- `Cert:\CurrentUser\Root` é suficiente para a validação criptográfica da cadeia Authenticode (`Get-AuthenticodeSignature` e `signtool verify /pa /v`) para o usuário atual, sem exigir elevação administrativa (UAC) nem afetar outras contas da máquina.
- `Cert:\CurrentUser\TrustedPublisher` **não** é adicionado por padrão porque não é necessário para validar assinaturas Authenticode de executáveis e instaladores em testes locais (seria necessário apenas em políticas explícitas de execução restrita por publicador, como `AllSigned` ou WDAC/AppLocker, fora do escopo deste fluxo).
- `Cert:\LocalMachine\Root` nunca é usado por padrão.

---

## 5. Build Local Assinado e Ordem de Empacotamento

Script: [`scripts/windows/Build-LocalSigned.ps1`](../scripts/windows/Build-LocalSigned.ps1)

1. Valida o certificado gerenciado pelo thumbprint exato (presença em `CurrentUser\My`, `HasPrivateKey`, EKU Code Signing, validade e `Subject`).
2. Verifica se a confiança local está instalada em `CurrentUser\Root`. **Se não estiver, não instala automaticamente** — encerra com erro orientativo indicando `windows:signing:init`.
3. Localiza `signtool.exe` dinamicamente.
4. Gera um arquivo JSON temporário de configuração adicional do Tauri v2 em `%LOCALAPPDATA%\PID2HMI\LocalSigning\tmp\` (removido no bloco `finally`), usando `bundle.windows.signCommand` em notação de objeto `{ cmd, args }` — **sem alterar `pid2hmi/apps/pid-desktop/src-tauri/tauri.conf.json` versionado**.
5. Invoca diretamente `node.exe` sobre `@tauri-apps/cli/tauri.js` com `--config <temp.json> --bundles <alvos>` (sem passar por `cmd.exe`/`npx.cmd`, preservando caminhos com espaços/Unicode), respeitando a ordem correta:
   - compilação do executável principal;
   - assinatura do executável interno **antes** do empacotamento (quando `-Bundles none` / `--no-bundle` é usado, o script assina explicitamente o executável com `signtool.exe` antes de gerar o ZIP);
   - criação e assinatura dos instaladores NSIS (`.exe`) e WiX (`.msi`) selecionados, copiando somente os instaladores da versão atual para `dist-local-signed/`;
   - empacotamento do ZIP portátil (`pid2hmi/apps/pid-desktop/dist-local-signed/PID2HMI_<versão>_x64-portable.zip`) contendo o executável **já assinado**, `LICENSE.txt` e `THIRD-PARTY-NOTICES.txt`;
   - validação pós-build via `Test-LocalSignatures.ps1`.
6. Em qualquer erro de `signtool` ou build, retorna código de saída não zero sem fallback silencioso para build não assinado.

### Política de Timestamp (Opt-in)
- **Padrão (sem `-TimestampUrl`):** assina sem servidor de timestamp externo (zero chamadas de rede durante o build) e emite aviso explícito de que a assinatura deixará de ser considerada válida após a data de expiração do certificado.
- **Opt-in (`-TimestampUrl <URL>`):** acrescenta `/tr <URL> /td SHA256` ao `signtool.exe` (protocolo RFC 3161 com digest SHA-256). Exemplo de endpoint público RFC 3161: `http://timestamp.digicert.com`. Se o servidor estiver indisponível quando solicitado pelo operador, o build falha explicitamente com código não zero.

---

## 6. Validação das Assinaturas

Script: [`scripts/windows/Test-LocalSignatures.ps1`](../scripts/windows/Test-LocalSignatures.ps1)

Valida cada artefato esperado conforme os alvos do build:
- Executável principal (`src-tauri/target/release/pid-desktop.exe` ou `PID2HMI.exe`);
- Instalador NSIS (`bundle/nsis/*.exe`, quando `nsis` selecionado);
- Instalador WiX (`bundle/msi/*.msi`, quando `msi` selecionado);
- Executável interno extraído temporariamente do ZIP portátil (`dist-local-signed/*-portable.zip -> PID2HMI.exe`; o contêiner `.zip` não requer assinatura Authenticode).

Critérios verificados (nunca apenas presença de bloco de assinatura):
- `Get-AuthenticodeSignature -LiteralPath` com `Status == Valid`;
- `signtool.exe verify /pa /v` com código de saída `0` (quando `signtool.exe` está disponível; caso contrário emite aviso explícito e valida via `Get-AuthenticodeSignature`);
- Thumbprint do signatário **exatamente igual** ao certificado configurado;
- Período de validade do certificado signatário (honrando assinaturas válidas com carimbo de tempo RFC 3161 mesmo após a expiração do certificado);
- Distinção clara entre `MissingFile`, `Skipped`, `Unsigned`, `WrongSigner`, `Untrusted`, `ExpiredCertificate`, `InvalidSignature` e `Valid`.

---

## 7. Renovação e Remoção Segura

### Renovação (`-Renew`)
- Certificado válido: reutilizado automaticamente.
- Próximo da expiração (<= 30 dias): exibe aviso orientando renovação.
- Expirado: o build e a preparação padrão bloqueiam o uso e orientam renovação explícita:
  ```powershell
  npm --prefix pid2hmi/apps/pid-desktop run windows:signing:init -- -Renew
  ```
- Ao renovar com `-Renew`, o novo certificado é criado, exportado e validado rigorosamente **antes** da limpeza; somente após sucesso o certificado substituído e sua confiança antiga em `Cert:\CurrentUser\Root` (e `Cert:\CurrentUser\My`) são removidos automaticamente, e o novo thumbprint exige novo consentimento explícito.

### Remoção (`Remove-LocalSigning.ps1`)
- Remove **somente** o thumbprint exato registrado em `metadata.json`, jamais fazendo correspondência ampla por nome (`Subject`) e jamais tocando em `Cert:\LocalMachine`.
- Padrão (mantém o certificado pessoal em `CurrentUser\My`, remove a confiança em `CurrentUser\Root`):
  ```powershell
  npm --prefix pid2hmi/apps/pid-desktop run windows:signing:remove
  ```
- Remoção total (remove também o certificado pessoal em `CurrentUser\My`, os metadados e o `.cer` público — **atenção: como a chave privada é não exportável, ela não poderá ser recuperada**):
  ```powershell
  npm --prefix pid2hmi/apps/pid-desktop run windows:signing:remove -- -RemovePersonalCertificate
  ```

---

## 8. Isolamento das Releases Públicas

- Nenhum certificado de teste, `.pfx`, `.p12`, senha ou configuração local é versionado (`.gitignore` bloqueia `*.pfx`, `*.p12`, `*.local-signing.json`, `tauri.local-signing.conf.json`, `*.signing-password`, `dist-local-signed/`).
- O `tauri.conf.json` versionado não contém `certificateThumbprint` nem `signCommand`.
- O workflow [`.github/workflows/release-on-tag.yml`](../.github/workflows/release-on-tag.yml) executa a etapa **Validar isolamento de assinatura pública** antes de publicar qualquer GitHub Release:
  - Rejeita imediatamente qualquer artefato assinado com `CN=PID2HMI - Testes Locais`, `Assinatura de Teste`, thumbprint configurado em `vars.PID2HMI_LOCAL_TEST_THUMBPRINT` ou qualquer certificado autoassinado (`Subject == Issuer`).
  - Quando não há assinatura pública configurada, registra a ausência de assinatura de forma honesta sem quebrar o fluxo atual de release.

---

## 9. Solução de Erros Comuns

| Sintoma / Mensagem | Causa provável | Ação recomendada |
|---|---|---|
| `signtool.exe nao encontrado` | Windows 10/11 SDK (Signing Tools) não instalado | Instale o Windows 10/11 SDK ou defina `PID2HMI_SIGNTOOL_PATH` apontando para o `signtool.exe` |
| `A confianca local em Cert:\CurrentUser\Root NAO esta instalada` | Certificado foi criado sem autorizar confiança local, ou confiança foi removida | Execute `npm --prefix pid2hmi/apps/pid-desktop run windows:signing:init` e confirme a instalação |
| `Sessao nao interativa detectada e -TrustCurrentUser nao foi informado` | Execução sem terminal interativo (pipeline/script) | Passe `-TrustCurrentUser` explicitamente somente quando autorizado pelo operador |
| `Certificado fora do periodo de validade` | Certificado de teste passou de 1 ano | Execute `npm --prefix pid2hmi/apps/pid-desktop run windows:signing:init -- -Renew` |
| `Signatario diverge do certificado configurado` | Binário antigo na pasta `target/release` ou assinado por outro certificado | Refaça o build com `npm --prefix pid2hmi/apps/pid-desktop run windows:build:signed-local` |
| `O comando de assinatura Authenticode local e exclusivo para Windows` | Executado em Linux ou macOS | Use o build normal (`npm run build` / `npx tauri build`) na plataforma atual |
