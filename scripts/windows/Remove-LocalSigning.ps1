<#
.SYNOPSIS
    Safely removes local test signing trust and optionally the managed personal certificate.
.DESCRIPTION
    Removes ONLY the exact thumbprint recorded in PID2HMI's local signing
    metadata from Cert:\CurrentUser\Root (and Cert:\CurrentUser\TrustedPublisher
    only if recorded as installed by this flow). Never matches certificates by
    broad subject name and never touches LocalMachine stores.

    By default, preserves the personal certificate in Cert:\CurrentUser\My.
    Pass -RemovePersonalCertificate to permanently remove the personal
    certificate and its non-exportable private key as well.
#>
[CmdletBinding()]
param(
    [switch]$RemovePersonalCertificate,
    [switch]$Force
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

if (-not (Get-Command -Name 'Get-LocalSigningDataDir' -ErrorAction SilentlyContinue)) {
    . (Join-Path $PSScriptRoot 'LocalSigning.Common.ps1')
}

function Invoke-RemoveLocalSigning {
    [CmdletBinding()]
    param(
        [switch]$RemovePersonalCertificate,
        [switch]$Force
    )

    Assert-WindowsHost

    $meta = Read-LocalSigningMetadata
    if ($null -eq $meta) {
        Write-Host "[INFO] Nenhum metadado de assinatura local gerenciada encontrado. Nenhum certificado foi alterado." -ForegroundColor Yellow
        return 0
    }

    $rawThumb = [string](Get-OptionalObjectProperty -InputObject $meta -Name 'thumbprint' -Default '')
    $thumbprint = Normalize-Thumbprint -Thumbprint $rawThumb
    $subject = [string](Get-OptionalObjectProperty -InputObject $meta -Name 'subject' -Default '')
    $trackedPubFlag = [bool](Get-OptionalObjectProperty -InputObject $meta -Name 'trustedPublisherInstalled' -Default $false)
    if ([string]::IsNullOrWhiteSpace($thumbprint)) {
        Write-Error -ErrorAction Continue "Metadado local sem thumbprint valido. Abortando sem remover nenhum certificado."
        return 1
    }

    $hasRoot = ($null -ne (Get-ManagedCertificateFromStore -StoreName 'Root' -Thumbprint $thumbprint))
    $hasTrackedPub = ($trackedPubFlag -and ($null -ne (Get-ManagedCertificateFromStore -StoreName 'TrustedPublisher' -Thumbprint $thumbprint)))
    $hasPersonal = ($null -ne (Get-ManagedCertificateFromStore -StoreName 'My' -Thumbprint $thumbprint))

    Write-Host ""
    Write-Host "=== REMOCAO SEGURA DA ASSINATURA LOCAL DE TESTE ===" -ForegroundColor Cyan
    Write-Host "Subject    : $subject"
    Write-Host "Thumbprint : $thumbprint"
    Write-Host "Acoes planejadas (somente entradas gerenciadas por este fluxo):"
    Write-Host ("  - Cert:\CurrentUser\Root             : {0}" -f $(if ($hasRoot) { 'REMOVER' } else { 'ausente' }))
    if ($trackedPubFlag) {
        Write-Host ("  - Cert:\CurrentUser\TrustedPublisher : {0}" -f $(if ($hasTrackedPub) { 'REMOVER (instalado por este fluxo)' } else { 'ausente' }))
    } else {
        Write-Host "  - Cert:\CurrentUser\TrustedPublisher : nao gerenciado (intocado)"
    }
    if ($RemovePersonalCertificate) {
        Write-Host ("  - Cert:\CurrentUser\My               : {0}" -f $(if ($hasPersonal) { 'REMOVER (chave privada NAO exportavel sera perdida permanentemente)' } else { 'ausente' })) -ForegroundColor Yellow
        Write-Host "  - Metadados locais e .cer publico    : REMOVER"
    } else {
        Write-Host "  - Cert:\CurrentUser\My               : MANTER (use -RemovePersonalCertificate para remover tambem)"
        Write-Host "  - Metadados locais                   : ATUALIZAR (confianca marcada como removida)"
    }
    Write-Host "  - Repositorios LocalMachine          : NUNCA tocados"
    Write-Host ""

    $confirmed = $false
    if ($Force) {
        $confirmed = $true
    } elseif (-not (Test-IsInteractiveSession)) {
        Write-Error -ErrorAction Continue "Sessao nao interativa detectada e -Force nao foi informado. Abortando sem remover certificados."
        return 2
    } else {
        $prompt = if ($RemovePersonalCertificate) {
            "Confirmar remocao da confianca local E do certificado pessoal (chave privada irrecuperavel) para thumbprint $thumbprint? [s/N]"
        } else {
            "Confirmar remocao da confianca local em Cert:\CurrentUser\Root para thumbprint $thumbprint? [s/N]"
        }
        $confirmed = Read-OperatorConfirmation -Prompt $prompt
    }

    if (-not $confirmed) {
        Write-Host "[CANCELADO] Remocao cancelada pelo operador. Nenhum certificado foi alterado." -ForegroundColor Yellow
        return 2
    }

    if ($hasRoot) {
        [void](Remove-ManagedCertificateFromStore -StoreName 'Root' -Thumbprint $thumbprint)
        Write-Host "[OK] Removido de Cert:\CurrentUser\Root ($thumbprint)." -ForegroundColor Green
    }

    if ($hasTrackedPub) {
        [void](Remove-ManagedCertificateFromStore -StoreName 'TrustedPublisher' -Thumbprint $thumbprint)
        Write-Host "[OK] Removido de Cert:\CurrentUser\TrustedPublisher ($thumbprint)." -ForegroundColor Green
    }

    if ($RemovePersonalCertificate) {
        if ($hasPersonal) {
            [void](Remove-ManagedCertificateFromStore -StoreName 'My' -Thumbprint $thumbprint)
            Write-Host "[OK] Certificado pessoal removido de Cert:\CurrentUser\My ($thumbprint)." -ForegroundColor Green
        }
        Remove-LocalSigningMetadata
        Write-Host "[OK] Metadados locais e arquivo publico .cer removidos." -ForegroundColor Green
    } else {
        $meta | Add-Member -NotePropertyName 'trustedRootInstalled' -NotePropertyValue $false -Force
        $meta | Add-Member -NotePropertyName 'trustedPublisherInstalled' -NotePropertyValue $false -Force
        [void](Write-LocalSigningMetadata -Metadata $meta)
        Write-Host "[OK] Confianca local removida. O certificado pessoal foi preservado em Cert:\CurrentUser\My." -ForegroundColor Green
    }

    return 0
}

if ($MyInvocation.InvocationName -ne '.') {
    try {
        $code = Invoke-RemoveLocalSigning `
            -RemovePersonalCertificate:$RemovePersonalCertificate `
            -Force:$Force
        exit $code
    } catch {
        Write-Error -ErrorAction Continue $_
        exit 1
    }
}
