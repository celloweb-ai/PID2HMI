<#
.SYNOPSIS
    Validates Authenticode signatures of locally signed PID2HMI Windows artifacts.
.DESCRIPTION
    Checks the main executable, NSIS installer, WiX MSI, and the executable
    inside the portable ZIP (never requiring Authenticode on the ZIP container
    itself). Uses both Get-AuthenticodeSignature and signtool verify /pa /v,
    compares the exact signer thumbprint against the configured local test
    certificate, and differentiates missing, unsigned, untrusted, wrong-signer,
    expired, and invalid signatures.
#>
[CmdletBinding()]
param(
    [string[]]$Bundles = @('nsis', 'msi'),
    [switch]$SkipPortable,
    [string]$ExpectedThumbprint = '',
    [string]$TargetReleaseDir = '',
    [string]$PortableZipPath = '',
    [switch]$Json
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

if (-not (Get-Command -Name 'Get-LocalSigningDataDir' -ErrorAction SilentlyContinue)) {
    . (Join-Path $PSScriptRoot 'LocalSigning.Common.ps1')
}

function Test-SingleArtifactSignature {
    param(
        [Parameter(Mandatory = $true)]
        [string]$ArtifactType,
        [Parameter(Mandatory = $true)]
        [string]$FilePath,
        [Parameter(Mandatory = $true)]
        [string]$ExpectedThumbprint,
        [string]$SignToolPath = '',
        [datetime]$Now = (Get-Date)
    )

    if (-not (Test-Path -LiteralPath $FilePath -PathType Leaf)) {
        return [pscustomobject]@{
            ArtifactType     = $ArtifactType
            Path             = $FilePath
            Status           = 'MissingFile'
            Passed           = $false
            SignerThumbprint = ''
            SignerSubject    = ''
            SignToolExitCode = $null
            Message          = "Artefato esperado nao encontrado em '$FilePath'."
        }
    }

    $sig = Invoke-AuthenticodeCheck -FilePath $FilePath
    $sigStatus = if ($null -ne $sig) { [string]$sig.Status } else { 'Unknown' }
    $sigMsg = if ($null -ne $sig) { [string]$sig.StatusMessage } else { 'Falha ao ler assinatura Authenticode.' }
    $signerCert = if ($null -ne $sig) { Get-OptionalObjectProperty -InputObject $sig -Name 'SignerCertificate' -Default $null } else { $null }
    $timeStamperCert = if ($null -ne $sig) { Get-OptionalObjectProperty -InputObject $sig -Name 'TimeStamperCertificate' -Default $null } else { $null }
    $actualThumb = if ($null -ne $signerCert) { Normalize-Thumbprint -Thumbprint ([string]$signerCert.Thumbprint) } else { '' }
    $actualSubject = if ($null -ne $signerCert) { [string]$signerCert.Subject } else { '' }

    if ($sigStatus -eq 'HashMismatch' -or $sigStatus -eq 'NotSupportedFileFormat' -or $sigStatus -eq 'Incompatible') {
        return [pscustomobject]@{
            ArtifactType     = $ArtifactType
            Path             = $FilePath
            Status           = 'InvalidSignature'
            Passed           = $false
            SignerThumbprint = $actualThumb
            SignerSubject    = $actualSubject
            SignToolExitCode = $null
            Message          = "Assinatura criptograficamente invalida ($sigStatus): $sigMsg"
        }
    }

    if ($sigStatus -eq 'NotSigned') {
        return [pscustomobject]@{
            ArtifactType     = $ArtifactType
            Path             = $FilePath
            Status           = 'Unsigned'
            Passed           = $false
            SignerThumbprint = ''
            SignerSubject    = ''
            SignToolExitCode = $null
            Message          = "Artefato sem assinatura Authenticode ($sigStatus): $sigMsg"
        }
    }

    if ($null -eq $signerCert) {
        return [pscustomobject]@{
            ArtifactType     = $ArtifactType
            Path             = $FilePath
            Status           = 'InvalidSignature'
            Passed           = $false
            SignerThumbprint = ''
            SignerSubject    = ''
            SignToolExitCode = $null
            Message          = "Assinatura corrompida ou certificado signatario ausente ($sigStatus): $sigMsg"
        }
    }

    if ($actualThumb -ne $ExpectedThumbprint) {
        return [pscustomobject]@{
            ArtifactType     = $ArtifactType
            Path             = $FilePath
            Status           = 'WrongSigner'
            Passed           = $false
            SignerThumbprint = $actualThumb
            SignerSubject    = $actualSubject
            SignToolExitCode = $null
            Message          = "Signatario diverge do certificado configurado (esperado: $ExpectedThumbprint; obtido: $actualThumb)."
        }
    }

    $hasValidTimestamp = ($sigStatus -eq 'Valid' -and $null -ne $timeStamperCert)
    if (-not $hasValidTimestamp -and $signerCert.PSObject.Properties.Match('NotBefore').Count -gt 0 -and $signerCert.PSObject.Properties.Match('NotAfter').Count -gt 0) {
        $nb = [datetime]$signerCert.NotBefore
        $na = [datetime]$signerCert.NotAfter
        if ($Now -lt $nb -or $Now -ge $na) {
            return [pscustomobject]@{
                ArtifactType     = $ArtifactType
                Path             = $FilePath
                Status           = 'ExpiredCertificate'
                Passed           = $false
                SignerThumbprint = $actualThumb
                SignerSubject    = $actualSubject
                SignToolExitCode = $null
                Message          = "Certificado signatario fora do periodo de validade ($($nb.ToString('yyyy-MM-dd')) ate $($na.ToString('yyyy-MM-dd')))."
            }
        }
    }

    if ($sigStatus -ne 'Valid') {
        return [pscustomobject]@{
            ArtifactType     = $ArtifactType
            Path             = $FilePath
            Status           = 'Untrusted'
            Passed           = $false
            SignerThumbprint = $actualThumb
            SignerSubject    = $actualSubject
            SignToolExitCode = $null
            Message          = "Assinatura presente, mas nao confiavel localmente ($sigStatus): $sigMsg"
        }
    }

    $stExit = $null
    if (-not [string]::IsNullOrWhiteSpace($SignToolPath)) {
        $stResult = Invoke-SignToolVerify -SignToolPath $SignToolPath -FilePath $FilePath
        $stExit = $stResult.ExitCode
        if ($stExit -ne 0) {
            $detail = if (-not [string]::IsNullOrWhiteSpace($stResult.StdErr)) { $stResult.StdErr.Trim() } else { $stResult.StdOut.Trim() }
            $mappedStatus = if ($detail -match 'untrusted|root|chain|0x800B0109') { 'Untrusted' } else { 'InvalidSignature' }
            return [pscustomobject]@{
                ArtifactType     = $ArtifactType
                Path             = $FilePath
                Status           = $mappedStatus
                Passed           = $false
                SignerThumbprint = $actualThumb
                SignerSubject    = $actualSubject
                SignToolExitCode = $stExit
                Message          = "signtool verify /pa /v falhou (exit $stExit): $detail"
            }
        }
    }

    return [pscustomobject]@{
        ArtifactType     = $ArtifactType
        Path             = $FilePath
        Status           = 'Valid'
        Passed           = $true
        SignerThumbprint = $actualThumb
        SignerSubject    = $actualSubject
        SignToolExitCode = $stExit
        Message          = "Assinatura Authenticode valida e confiavel localmente (thumbprint $actualThumb)."
    }
}

function Invoke-TestLocalSignatures {
    [CmdletBinding()]
    param(
        [string[]]$Bundles = @('nsis', 'msi'),
        [switch]$SkipPortable,
        [string]$ExpectedThumbprint = '',
        [string]$TargetReleaseDir = '',
        [string]$PortableZipPath = '',
        [switch]$Json
    )

    Assert-WindowsHost

    # Normalize comma-separated bundle input (e.g. "nsis,msi")
    $normalizedBundles = @()
    foreach ($b in $Bundles) {
        if ([string]::IsNullOrWhiteSpace($b)) { continue }
        foreach ($part in ($b -split ',')) {
            $p = $part.Trim().ToLowerInvariant()
            if (-not [string]::IsNullOrWhiteSpace($p) -and $p -ne 'none') {
                $normalizedBundles += $p
            }
        }
    }

    $thumb = Normalize-Thumbprint -Thumbprint $ExpectedThumbprint
    if ([string]::IsNullOrWhiteSpace($thumb)) {
        $meta = Read-LocalSigningMetadata
        if ($null -eq $meta) {
            Write-Error -ErrorAction Continue "Nenhum certificado local de teste configurado. Execute Initialize-LocalSigning.ps1 ou informe -ExpectedThumbprint."
            return 1
        }
        $certStatus = Get-ManagedCertificateStatus -Metadata $meta
        $thumb = $certStatus.Thumbprint
        if (-not $certStatus.IsValid) {
            Write-Warning "Aviso sobre o certificado configurado: $($certStatus.Message)"
        }
    }

    $desktopDir = Get-DesktopAppDir
    if ([string]::IsNullOrWhiteSpace($TargetReleaseDir)) {
        $TargetReleaseDir = Join-Path (Get-TauriDir) 'target\release'
    }

    $signToolPath = Find-SignToolPath
    if ([string]::IsNullOrWhiteSpace($signToolPath)) {
        Write-Warning "signtool.exe nao encontrado; validando apenas via Get-AuthenticodeSignature."
    }

    $results = @()

    # 1. Main executable
    $mainExe = Join-Path $TargetReleaseDir 'pid-desktop.exe'
    if (-not (Test-Path -LiteralPath $mainExe -PathType Leaf)) {
        $altExe = Join-Path $TargetReleaseDir 'PID2HMI.exe'
        if (Test-Path -LiteralPath $altExe -PathType Leaf) {
            $mainExe = $altExe
        }
    }
    $results += (Test-SingleArtifactSignature -ArtifactType 'MainExecutable' -FilePath $mainExe -ExpectedThumbprint $thumb -SignToolPath $signToolPath)

    # 2. NSIS installer
    if ($normalizedBundles -contains 'nsis') {
        $nsisDir = Join-Path $TargetReleaseDir 'bundle\nsis'
        $nsisFiles = @()
        if (Test-Path -LiteralPath $nsisDir -PathType Container) {
            $nsisFiles = @(Get-ChildItem -LiteralPath $nsisDir -Filter '*.exe' -File -ErrorAction SilentlyContinue | Sort-Object LastWriteTime -Descending)
        }
        if ($nsisFiles.Count -eq 0) {
            $results += [pscustomobject]@{
                ArtifactType     = 'NsisInstaller'
                Path             = $nsisDir
                Status           = 'MissingFile'
                Passed           = $false
                SignerThumbprint = ''
                SignerSubject    = ''
                SignToolExitCode = $null
                Message          = "Nenhum instalador NSIS (.exe) encontrado em '$nsisDir'."
            }
        } else {
            $results += (Test-SingleArtifactSignature -ArtifactType 'NsisInstaller' -FilePath $nsisFiles[0].FullName -ExpectedThumbprint $thumb -SignToolPath $signToolPath)
        }
    } else {
        $results += [pscustomobject]@{
            ArtifactType     = 'NsisInstaller'
            Path             = '(nao solicitado)'
            Status           = 'Skipped'
            Passed           = $true
            SignerThumbprint = ''
            SignerSubject    = ''
            SignToolExitCode = $null
            Message          = 'Alvo NSIS nao selecionado para este build.'
        }
    }

    # 3. WiX MSI installer
    if ($normalizedBundles -contains 'msi') {
        $msiDir = Join-Path $TargetReleaseDir 'bundle\msi'
        $msiFiles = @()
        if (Test-Path -LiteralPath $msiDir -PathType Container) {
            $msiFiles = @(Get-ChildItem -LiteralPath $msiDir -Filter '*.msi' -File -ErrorAction SilentlyContinue | Sort-Object LastWriteTime -Descending)
        }
        if ($msiFiles.Count -eq 0) {
            $results += [pscustomobject]@{
                ArtifactType     = 'MsiInstaller'
                Path             = $msiDir
                Status           = 'MissingFile'
                Passed           = $false
                SignerThumbprint = ''
                SignerSubject    = ''
                SignToolExitCode = $null
                Message          = "Nenhum instalador MSI (.msi) encontrado em '$msiDir'."
            }
        } else {
            $results += (Test-SingleArtifactSignature -ArtifactType 'MsiInstaller' -FilePath $msiFiles[0].FullName -ExpectedThumbprint $thumb -SignToolPath $signToolPath)
        }
    } else {
        $results += [pscustomobject]@{
            ArtifactType     = 'MsiInstaller'
            Path             = '(nao solicitado)'
            Status           = 'Skipped'
            Passed           = $true
            SignerThumbprint = ''
            SignerSubject    = ''
            SignToolExitCode = $null
            Message          = 'Alvo MSI nao selecionado para este build.'
        }
    }

    # 4. Executable inside portable ZIP (never require Authenticode on the .zip container itself)
    if ($SkipPortable) {
        $results += [pscustomobject]@{
            ArtifactType     = 'PortableZipExecutable'
            Path             = '(nao solicitado)'
            Status           = 'Skipped'
            Passed           = $true
            SignerThumbprint = ''
            SignerSubject    = ''
            SignToolExitCode = $null
            Message          = 'Pacote portatil ignorado (-SkipPortable).'
        }
    } else {
        $resolvedZip = $PortableZipPath
        if ([string]::IsNullOrWhiteSpace($resolvedZip)) {
            $localSignedDir = Join-Path $desktopDir 'dist-local-signed'
            if (Test-Path -LiteralPath $localSignedDir -PathType Container) {
                $zips = @(Get-ChildItem -LiteralPath $localSignedDir -Filter '*-portable.zip' -File -ErrorAction SilentlyContinue | Sort-Object LastWriteTime -Descending)
                if ($zips.Count -gt 0) {
                    $resolvedZip = $zips[0].FullName
                }
            }
        }

        if ([string]::IsNullOrWhiteSpace($resolvedZip) -or -not (Test-Path -LiteralPath $resolvedZip -PathType Leaf)) {
            $results += [pscustomobject]@{
                ArtifactType     = 'PortableZipExecutable'
                Path             = if ([string]::IsNullOrWhiteSpace($resolvedZip)) { '(dist-local-signed/*-portable.zip)' } else { $resolvedZip }
                Status           = 'MissingFile'
                Passed           = $false
                SignerThumbprint = ''
                SignerSubject    = ''
                SignToolExitCode = $null
                Message          = 'ZIP portatil esperado nao encontrado.'
            }
        } else {
            $extractTemp = Join-Path ([System.IO.Path]::GetTempPath()) ("pid2hmi-sigverify-" + [guid]::NewGuid().ToString('N'))
            try {
                New-Item -ItemType Directory -Path $extractTemp -Force | Out-Null
                Expand-Archive -LiteralPath $resolvedZip -DestinationPath $extractTemp -Force
                $innerExes = @(Get-ChildItem -LiteralPath $extractTemp -Recurse -Filter '*.exe' -File -ErrorAction SilentlyContinue)
                if ($innerExes.Count -eq 0) {
                    $results += [pscustomobject]@{
                        ArtifactType     = 'PortableZipExecutable'
                        Path             = $resolvedZip
                        Status           = 'MissingFile'
                        Passed           = $false
                        SignerThumbprint = ''
                        SignerSubject    = ''
                        SignToolExitCode = $null
                        Message          = "Nenhum executavel (.exe) encontrado dentro de '$resolvedZip'."
                    }
                } else {
                    $innerRes = Test-SingleArtifactSignature -ArtifactType 'PortableZipExecutable' -FilePath $innerExes[0].FullName -ExpectedThumbprint $thumb -SignToolPath $signToolPath
                    $innerRes.Path = "$resolvedZip -> $($innerExes[0].Name)"
                    $results += $innerRes
                }
            } finally {
                if (Test-Path -LiteralPath $extractTemp) {
                    Remove-Item -LiteralPath $extractTemp -Recurse -Force -ErrorAction SilentlyContinue
                }
            }
        }
    }

    if ($Json) {
        $results | ConvertTo-Json -Depth 5 | Write-Output
    } else {
        Write-Host ""
        Write-Host "=== VALIDACAO DE ASSINATURAS AUTHENTICODE (TESTE LOCAL) ===" -ForegroundColor Cyan
        Write-Host "Thumbprint esperado : $thumb"
        foreach ($r in $results) {
            $color = if ($r.Status -eq 'Valid') { 'Green' } elseif ($r.Status -eq 'Skipped') { 'DarkGray' } else { 'Red' }
            Write-Host ("[{0}] {1} :: {2}" -f $r.Status, $r.ArtifactType, $r.Path) -ForegroundColor $color
            Write-Host ("       {0}" -f $r.Message)
        }
        Write-Host ""
    }

    $failed = @($results | Where-Object { -not $_.Passed })
    if ($failed.Count -gt 0) {
        return 1
    }
    return 0
}

if ($MyInvocation.InvocationName -ne '.') {
    try {
        $code = Invoke-TestLocalSignatures `
            -Bundles $Bundles `
            -SkipPortable:$SkipPortable `
            -ExpectedThumbprint $ExpectedThumbprint `
            -TargetReleaseDir $TargetReleaseDir `
            -PortableZipPath $PortableZipPath `
            -Json:$Json
        exit $code
    } catch {
        Write-Error -ErrorAction Continue $_
        exit 1
    }
}
