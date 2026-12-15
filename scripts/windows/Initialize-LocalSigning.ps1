<#
.SYNOPSIS
    Prepares or reuses the PID2HMI local Windows Authenticode test certificate.
.DESCRIPTION
    Creates (or reuses) a non-exportable RSA-2048 SHA256 Code Signing certificate
    in Cert:\CurrentUser\My for local testing only. Never generates a PFX file
    and never installs trust silently.

    Trust installation into Cert:\CurrentUser\Root is a separate, explicit step
    requiring interactive operator confirmation or the explicit -TrustCurrentUser
    switch.
#>
[CmdletBinding()]
param(
    [switch]$TrustCurrentUser,
    [switch]$Renew,
    [switch]$NoTrustPrompt
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

if (-not (Get-Command -Name 'Get-LocalSigningDataDir' -ErrorAction SilentlyContinue)) {
    . (Join-Path $PSScriptRoot 'LocalSigning.Common.ps1')
}

function Invoke-InitializeLocalSigning {
    [CmdletBinding()]
    param(
        [switch]$TrustCurrentUser,
        [switch]$Renew,
        [switch]$NoTrustPrompt
    )

    Assert-WindowsHost

    if (-not (Test-PkiModuleAvailable)) {
        Write-Error "O modulo PKI do Windows (New-SelfSignedCertificate) nao esta disponivel neste ambiente."
        return 1
    }

    Write-LocalSigningNotice

    $existingMeta = Read-LocalSigningMetadata
    $status = Get-ManagedCertificateStatus -Metadata $existingMeta

    $activeCert = $null
    $activeMeta = $null
    $createdNew = $false

    if ($null -ne $existingMeta -and -not $Renew) {
        switch ($status.State) {
            'Valid' {
                Write-Host "[OK] Reutilizando certificado local de teste existente:" -ForegroundColor Green
                Write-Host "     Subject    : $($status.Subject)"
                Write-Host "     Thumbprint : $($status.Thumbprint)"
                Write-Host "     Validade   : $($status.NotBefore.ToString('yyyy-MM-dd')) ate $($status.NotAfter.ToString('yyyy-MM-dd'))"
                if ($status.IsExpiringSoon) {
                    Write-Warning $status.Message
                }
                $activeCert = $status.Certificate
                $activeMeta = $existingMeta
            }
            'Expired' {
                Write-Error "$($status.Message) Para renovar explicitamente, execute: Initialize-LocalSigning.ps1 -Renew"
                return 1
            }
            default {
                Write-Error "$($status.Message) Para recriar um novo certificado de teste, execute: Initialize-LocalSigning.ps1 -Renew"
                return 1
            }
        }
    }

    if ($null -eq $activeCert) {
        if ($Renew -and $null -ne $existingMeta -and -not [string]::IsNullOrWhiteSpace([string]$existingMeta.thumbprint)) {
            $oldThumb = Normalize-Thumbprint -Thumbprint ([string]$existingMeta.thumbprint)
            if ($null -ne (Get-ManagedCertificateFromStore -StoreName 'Root' -Thumbprint $oldThumb)) {
                Write-Host "[RENOVACAO] Removendo confianca antiga de Cert:\CurrentUser\Root para thumbprint $oldThumb..." -ForegroundColor Yellow
                [void](Remove-ManagedCertificateFromStore -StoreName 'Root' -Thumbprint $oldThumb)
            }
            if ([bool]$existingMeta.trustedPublisherInstalled -and $null -ne (Get-ManagedCertificateFromStore -StoreName 'TrustedPublisher' -Thumbprint $oldThumb)) {
                Write-Host "[RENOVACAO] Removendo entrada antiga de Cert:\CurrentUser\TrustedPublisher para thumbprint $oldThumb..." -ForegroundColor Yellow
                [void](Remove-ManagedCertificateFromStore -StoreName 'TrustedPublisher' -Thumbprint $oldThumb)
            }
        }

        Write-Host "[INFO] Criando novo certificado autoassinado de teste em Cert:\CurrentUser\My..." -ForegroundColor Cyan
        Write-Host "       Subject        : $($script:LocalSigningDefaultSubject)"
        Write-Host "       FriendlyName   : $($script:LocalSigningDefaultFriendlyName)"
        Write-Host "       Algoritmo      : RSA 2048 bits / SHA256 / Chave privada NAO exportavel"
        Write-Host "       Validade       : 1 ano (sem geracao de PFX)"

        $newCert = New-ManagedSelfSignedCertificate `
            -Subject $script:LocalSigningDefaultSubject `
            -FriendlyName $script:LocalSigningDefaultFriendlyName `
            -ValidYears 1

        if ($null -eq $newCert) {
            Write-Error "Falha ao criar o certificado autoassinado de teste."
            return 1
        }

        $newThumb = Normalize-Thumbprint -Thumbprint ([string]$newCert.Thumbprint)
        $publicCerPath = Get-LocalSigningPublicCerPath
        [void](Export-ManagedPublicCertificate -Certificate $newCert -FilePath $publicCerPath)

        $activeMeta = [pscustomobject]@{
            schemaVersion             = $script:LocalSigningSchemaVersion
            managedBy                 = $script:LocalSigningManagedBy
            thumbprint                = $newThumb
            subject                   = [string]$newCert.Subject
            friendlyName              = $script:LocalSigningDefaultFriendlyName
            createdAt                 = (Get-Date).ToUniversalTime().ToString('o')
            notBefore                 = ([datetime]$newCert.NotBefore).ToUniversalTime().ToString('o')
            notAfter                  = ([datetime]$newCert.NotAfter).ToUniversalTime().ToString('o')
            trustedRootInstalled      = $false
            trustedPublisherInstalled = $false
            publicCerPath             = $publicCerPath
        }
        [void](Write-LocalSigningMetadata -Metadata $activeMeta)
        $createdNew = $true

        # Re-validate the newly stored certificate strictly
        $status = Get-ManagedCertificateStatus -Metadata $activeMeta
        if (-not $status.IsValid) {
            Write-Error "Certificado recem-criado falhou na validacao rigorosa: $($status.Message)"
            return 1
        }
        $activeCert = $status.Certificate
        Write-Host "[OK] Certificado criado e validado (thumbprint: $newThumb)." -ForegroundColor Green
        Write-Host "     Parte publica (.cer): $publicCerPath"
    }

    # Ensure public .cer exists for trust installation if needed
    $cerPath = if (-not [string]::IsNullOrWhiteSpace([string]$activeMeta.publicCerPath)) {
        [string]$activeMeta.publicCerPath
    } else {
        Get-LocalSigningPublicCerPath
    }
    if (-not (Test-Path -LiteralPath $cerPath -PathType Leaf)) {
        [void](Export-ManagedPublicCertificate -Certificate $activeCert -FilePath $cerPath)
    }

    # Refresh trust status
    $status = Get-ManagedCertificateStatus -Metadata $activeMeta
    if ($status.IsTrustedInRoot) {
        if (-not [bool]$activeMeta.trustedRootInstalled) {
            $activeMeta.trustedRootInstalled = $true
            [void](Write-LocalSigningMetadata -Metadata $activeMeta)
        }
        Write-Host "[OK] Confianca local em Cert:\CurrentUser\Root ja esta instalada para o thumbprint $($status.Thumbprint)." -ForegroundColor Green
        return 0
    }

    Write-Host ""
    Write-Host "=== CONFIANCA LOCAL NO CERTIFICADO (ACAO SEPARADA) ===" -ForegroundColor Cyan
    Write-Host "Certificado : $($status.Subject)"
    Write-Host "Thumbprint  : $($status.Thumbprint)"
    Write-Host "Destino     : Cert:\CurrentUser\Root (somente usuario atual; NAO usa LocalMachine\Root)"
    Write-Host "Escopo      : Permite validacao Authenticode local apenas nesta conta Windows."
    Write-Host "Limitacao   : NAO remove avisos do SmartScreen em outras maquinas nem substitui assinatura publica."
    Write-Host "Impacto     : Altera a lista de autoridades raiz confiaveis do Windows para o usuario atual."
    if ($createdNew -and $Renew) {
        Write-Host "Nota        : Certificado substituido; novo consentimento explicito e obrigatorio." -ForegroundColor Yellow
    }
    Write-Host ""

    if ($NoTrustPrompt) {
        Write-Host "[INFO] -NoTrustPrompt informado. Certificado preparado SEM instalar confianca local." -ForegroundColor Yellow
        Write-Host "       Para autorizar confianca posteriormente, execute:"
        Write-Host "       powershell -NoProfile -ExecutionPolicy Bypass -File scripts/windows/Initialize-LocalSigning.ps1 -TrustCurrentUser"
        return 0
    }

    $consentGranted = $false
    if ($TrustCurrentUser) {
        $consentGranted = $true
    } elseif (-not (Test-IsInteractiveSession)) {
        Write-Error "Sessao nao interativa detectada e -TrustCurrentUser nao foi informado. A confianca local NUNCA e instalada automaticamente. Execute manualmente com -TrustCurrentUser para autorizar explicitamente."
        return 2
    } else {
        $consentGranted = Read-OperatorConfirmation -Prompt "Deseja instalar a confianca local em Cert:\CurrentUser\Root para o thumbprint $($status.Thumbprint)? [s/N]"
    }

    if (-not $consentGranted) {
        Write-Host "[CANCELADO] Confianca local NAO foi instalada. O certificado permanece apenas em Cert:\CurrentUser\My." -ForegroundColor Yellow
        return 2
    }

    Install-ManagedCertificateToCurrentUserRoot -PublicCerPath $cerPath
    $activeMeta.trustedRootInstalled = $true
    $activeMeta.trustedPublisherInstalled = $false
    [void](Write-LocalSigningMetadata -Metadata $activeMeta)

    Write-Host "[OK] Confianca local instalada em Cert:\CurrentUser\Root para o usuario atual (thumbprint: $($status.Thumbprint))." -ForegroundColor Green
    Write-Host "     Para remover a confianca a qualquer momento, execute Remove-LocalSigning.ps1."
    return 0
}

if ($MyInvocation.InvocationName -ne '.') {
    try {
        $code = Invoke-InitializeLocalSigning `
            -TrustCurrentUser:$TrustCurrentUser `
            -Renew:$Renew `
            -NoTrustPrompt:$NoTrustPrompt
        exit $code
    } catch {
        Write-Error $_
        exit 1
    }
}
