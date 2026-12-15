<#
.SYNOPSIS
    Shared helper functions for PID2HMI local Windows Authenticode test signing.
.DESCRIPTION
    Provides common certificate store wrappers, strict thumbprint/EKU/subject
    validation, non-secret metadata persistence, dynamic signtool.exe discovery,
    and external process execution compatible with Windows PowerShell 5.1+.

    IMPORTANT LIMITATION:
    Self-signed local test certificates are strictly for controlled developer
    machines. They do NOT establish public SmartScreen reputation, do NOT make
    installers trusted on third-party machines, and do NOT replace public
    Authenticode distribution signing or Tauri updater signing.
#>

Set-StrictMode -Version Latest

$script:LocalSigningSchemaVersion = 1
$script:LocalSigningManagedBy = 'PID2HMI-LocalTestSigning'
$script:LocalSigningDefaultSubject = 'CN=PID2HMI - Testes Locais'
$script:LocalSigningDefaultFriendlyName = 'PID2HMI - Assinatura de Teste'
$script:LocalSigningCodeSigningOid = '1.3.6.1.5.5.7.3.3'
$script:LocalSigningExpiryWarningDays = 30

function Test-IsWindowsHost {
    if ($env:OS -eq 'Windows_NT') {
        return $true
    }
    if (Get-Variable -Name 'IsWindows' -ErrorAction SilentlyContinue) {
        return [bool]$IsWindows
    }
    return $false
}

function Assert-WindowsHost {
    if (-not (Test-IsWindowsHost)) {
        throw "A assinatura Authenticode local de teste e suportada apenas no Windows. Em Linux/macOS, utilize o build padrao sem assinatura local."
    }
}

function Test-IsInteractiveSession {
    if ($env:PID2HMI_NON_INTERACTIVE -eq '1' -or $env:PID2HMI_NON_INTERACTIVE -eq 'true') {
        return $false
    }
    if ($env:CI -eq 'true' -or $env:CI -eq '1' -or $env:GITHUB_ACTIONS -eq 'true' -or $env:TF_BUILD -eq 'True') {
        return $false
    }
    try {
        if (-not [Environment]::UserInteractive) {
            return $false
        }
        if ([Console]::IsInputRedirected) {
            return $false
        }
    } catch {
        return $false
    }
    return $true
}

function Test-PkiModuleAvailable {
    $cmd = Get-Command -Name 'New-SelfSignedCertificate' -ErrorAction SilentlyContinue
    return ($null -ne $cmd)
}

function Get-RepoRootPath {
    $scriptsWinDir = $PSScriptRoot
    return (Resolve-Path -LiteralPath (Join-Path $scriptsWinDir '..\..')).Path
}

function Get-DesktopAppDir {
    return (Join-Path (Get-RepoRootPath) 'pid2hmi\apps\pid-desktop')
}

function Get-TauriDir {
    return (Join-Path (Get-DesktopAppDir) 'src-tauri')
}

function Get-LocalSigningDataDir {
    if (-not [string]::IsNullOrWhiteSpace($env:PID2HMI_LOCAL_SIGNING_DIR)) {
        return $env:PID2HMI_LOCAL_SIGNING_DIR
    }
    $base = $env:LOCALAPPDATA
    if ([string]::IsNullOrWhiteSpace($base)) {
        $base = [Environment]::GetFolderPath('LocalApplicationData')
    }
    if ([string]::IsNullOrWhiteSpace($base)) {
        throw "Nao foi possivel determinar o diretorio LOCALAPPDATA do usuario atual."
    }
    return (Join-Path $base 'PID2HMI\LocalSigning')
}

function Get-LocalSigningMetadataPath {
    return (Join-Path (Get-LocalSigningDataDir) 'metadata.json')
}

function Get-LocalSigningPublicCerPath {
    return (Join-Path (Get-LocalSigningDataDir) 'pid2hmi-local-test-public.cer')
}

function Get-LocalSigningTempDir {
    return (Join-Path (Get-LocalSigningDataDir) 'tmp')
}

function Normalize-Thumbprint {
    param([string]$Thumbprint)
    if ([string]::IsNullOrWhiteSpace($Thumbprint)) {
        return ''
    }
    return (($Thumbprint -replace '[^0-9A-Fa-f]', '').ToUpperInvariant())
}

function Get-OptionalObjectProperty {
    param(
        [object]$InputObject,
        [Parameter(Mandatory = $true)]
        [string]$Name,
        [object]$Default = $null
    )
    if ($null -eq $InputObject) {
        return $Default
    }
    $prop = $InputObject.PSObject.Properties.Match($Name)
    if ($prop.Count -gt 0) {
        return $prop[0].Value
    }
    return $Default
}

function Read-LocalSigningMetadata {
    $metaPath = Get-LocalSigningMetadataPath
    if (-not (Test-Path -LiteralPath $metaPath -PathType Leaf)) {
        return $null
    }
    $raw = [System.IO.File]::ReadAllText($metaPath, [System.Text.Encoding]::UTF8)
    if ([string]::IsNullOrWhiteSpace($raw)) {
        return $null
    }
    $obj = $raw | ConvertFrom-Json
    if ($null -eq $obj) {
        return $null
    }
    $managedBy = [string](Get-OptionalObjectProperty -InputObject $obj -Name 'managedBy' -Default '')
    if ($managedBy -ne $script:LocalSigningManagedBy) {
        throw "Metadados em '$metaPath' nao pertencem ao fluxo gerenciado '$($script:LocalSigningManagedBy)'."
    }
    return $obj
}

function Write-LocalSigningMetadata {
    param(
        [Parameter(Mandatory = $true)]
        [psobject]$Metadata
    )
    $dir = Get-LocalSigningDataDir
    if (-not (Test-Path -LiteralPath $dir -PathType Container)) {
        New-Item -ItemType Directory -Path $dir -Force | Out-Null
    }
    $metaPath = Get-LocalSigningMetadataPath
    $json = $Metadata | ConvertTo-Json -Depth 6
    $utf8NoBom = New-Object System.Text.UTF8Encoding($false)
    [System.IO.File]::WriteAllText($metaPath, $json + "`n", $utf8NoBom)
    return $metaPath
}

function Remove-LocalSigningMetadata {
    $metaPath = Get-LocalSigningMetadataPath
    if (Test-Path -LiteralPath $metaPath -PathType Leaf) {
        Remove-Item -LiteralPath $metaPath -Force
    }
    $cerPath = Get-LocalSigningPublicCerPath
    if (Test-Path -LiteralPath $cerPath -PathType Leaf) {
        Remove-Item -LiteralPath $cerPath -Force
    }
}

function Get-ManagedCertificateFromStore {
    param(
        [Parameter(Mandatory = $true)]
        [ValidateSet('My', 'Root', 'TrustedPublisher')]
        [string]$StoreName,
        [Parameter(Mandatory = $true)]
        [string]$Thumbprint
    )
    Assert-WindowsHost
    $norm = Normalize-Thumbprint -Thumbprint $Thumbprint
    if ([string]::IsNullOrWhiteSpace($norm)) {
        return $null
    }
    $certPath = "Cert:\CurrentUser\$StoreName\$norm"
    if (Test-Path -LiteralPath $certPath) {
        return (Get-Item -LiteralPath $certPath -ErrorAction SilentlyContinue)
    }
    return $null
}

function New-ManagedSelfSignedCertificate {
    param(
        [string]$Subject = $script:LocalSigningDefaultSubject,
        [string]$FriendlyName = $script:LocalSigningDefaultFriendlyName,
        [int]$ValidYears = 1
    )
    Assert-WindowsHost
    if (-not (Test-PkiModuleAvailable)) {
        throw "Modulo PKI do Windows (New-SelfSignedCertificate) nao encontrado neste host."
    }
    $notAfter = (Get-Date).AddYears($ValidYears)
    return (New-SelfSignedCertificate `
        -Type CodeSigningCert `
        -Subject $Subject `
        -FriendlyName $FriendlyName `
        -CertStoreLocation 'Cert:\CurrentUser\My' `
        -KeyAlgorithm RSA `
        -KeyLength 2048 `
        -HashAlgorithm SHA256 `
        -KeyExportPolicy NonExportable `
        -NotAfter $notAfter)
}

function Export-ManagedPublicCertificate {
    param(
        [Parameter(Mandatory = $true)]
        [object]$Certificate,
        [Parameter(Mandatory = $true)]
        [string]$FilePath
    )
    Assert-WindowsHost
    $parent = Split-Path -Parent $FilePath
    if (-not [string]::IsNullOrWhiteSpace($parent) -and -not (Test-Path -LiteralPath $parent -PathType Container)) {
        New-Item -ItemType Directory -Path $parent -Force | Out-Null
    }
    Export-Certificate -Cert $Certificate -FilePath $FilePath -Type CERT -Force | Out-Null
    return $FilePath
}

function Install-ManagedCertificateToCurrentUserRoot {
    param(
        [Parameter(Mandatory = $true)]
        [string]$PublicCerPath
    )
    Assert-WindowsHost
    if (-not (Test-Path -LiteralPath $PublicCerPath -PathType Leaf)) {
        throw "Arquivo de certificado publico (.cer) nao encontrado em '$PublicCerPath'."
    }
    Import-Certificate -FilePath $PublicCerPath -CertStoreLocation 'Cert:\CurrentUser\Root' | Out-Null
}

function Remove-ManagedCertificateFromStore {
    param(
        [Parameter(Mandatory = $true)]
        [ValidateSet('My', 'Root', 'TrustedPublisher')]
        [string]$StoreName,
        [Parameter(Mandatory = $true)]
        [string]$Thumbprint
    )
    Assert-WindowsHost
    $norm = Normalize-Thumbprint -Thumbprint $Thumbprint
    if ([string]::IsNullOrWhiteSpace($norm)) {
        return $false
    }
    $certPath = "Cert:\CurrentUser\$StoreName\$norm"
    if (Test-Path -LiteralPath $certPath) {
        Remove-Item -LiteralPath $certPath -Force
        return $true
    }
    return $false
}

function Test-CertificateCodeSigningEku {
    param([object]$Certificate)
    if ($null -eq $Certificate) {
        return $false
    }
    if ($Certificate.PSObject.Properties.Match('EnhancedKeyUsageList').Count -gt 0 -and $null -ne $Certificate.EnhancedKeyUsageList) {
        foreach ($eku in $Certificate.EnhancedKeyUsageList) {
            if ($null -eq $eku) { continue }
            if ($eku -is [string] -and $eku -eq $script:LocalSigningCodeSigningOid) {
                return $true
            }
            if ($eku.PSObject.Properties.Match('ObjectId').Count -gt 0 -and $eku.ObjectId -eq $script:LocalSigningCodeSigningOid) {
                return $true
            }
            if ($eku.PSObject.Properties.Match('Value').Count -gt 0 -and $eku.Value -eq $script:LocalSigningCodeSigningOid) {
                return $true
            }
        }
    }
    if ($Certificate.PSObject.Properties.Match('Extensions').Count -gt 0 -and $null -ne $Certificate.Extensions) {
        foreach ($ext in $Certificate.Extensions) {
            if ($ext -is [System.Security.Cryptography.X509Certificates.X509EnhancedKeyUsageExtension]) {
                foreach ($oid in $ext.EnhancedKeyUsages) {
                    if ($oid.Value -eq $script:LocalSigningCodeSigningOid) {
                        return $true
                    }
                }
            }
        }
    }
    return $false
}

function Get-ManagedCertificateStatus {
    param(
        [psobject]$Metadata,
        [datetime]$Now = (Get-Date)
    )
    if ($null -eq $Metadata) {
        $Metadata = Read-LocalSigningMetadata
    }
    if ($null -eq $Metadata) {
        return [pscustomobject]@{
            State              = 'NotConfigured'
            IsValid            = $false
            IsExpiringSoon     = $false
            DaysUntilExpiry    = $null
            IsTrustedInRoot    = $false
            IsTrustedPublisher = $false
            Thumbprint         = ''
            Subject            = ''
            ExpectedSubject    = $script:LocalSigningDefaultSubject
            NotBefore          = $null
            NotAfter           = $null
            Message            = 'Nenhum certificado local de teste configurado. Execute Initialize-LocalSigning.ps1.'
            Certificate        = $null
            Metadata           = $null
        }
    }

    $rawThumb = [string](Get-OptionalObjectProperty -InputObject $Metadata -Name 'thumbprint' -Default '')
    $thumbprint = Normalize-Thumbprint -Thumbprint $rawThumb
    $rawSubject = [string](Get-OptionalObjectProperty -InputObject $Metadata -Name 'subject' -Default '')
    $expectedSubject = if (-not [string]::IsNullOrWhiteSpace($rawSubject)) {
        $rawSubject
    } else {
        $script:LocalSigningDefaultSubject
    }

    $cert = Get-ManagedCertificateFromStore -StoreName 'My' -Thumbprint $thumbprint
    $rootCert = Get-ManagedCertificateFromStore -StoreName 'Root' -Thumbprint $thumbprint
    $pubCert = Get-ManagedCertificateFromStore -StoreName 'TrustedPublisher' -Thumbprint $thumbprint
    $isTrustedRoot = ($null -ne $rootCert)
    $isTrustedPub = ($null -ne $pubCert)

    if ($null -eq $cert) {
        return [pscustomobject]@{
            State              = 'MissingFromStore'
            IsValid            = $false
            IsExpiringSoon     = $false
            DaysUntilExpiry    = $null
            IsTrustedInRoot    = $isTrustedRoot
            IsTrustedPublisher = $isTrustedPub
            Thumbprint         = $thumbprint
            Subject            = ''
            ExpectedSubject    = $expectedSubject
            NotBefore          = $null
            NotAfter           = $null
            Message            = "Certificado com thumbprint '$thumbprint' nao encontrado em Cert:\CurrentUser\My."
            Certificate        = $null
            Metadata           = $Metadata
        }
    }

    $actualThumb = Normalize-Thumbprint -Thumbprint ([string]$cert.Thumbprint)
    if ($actualThumb -ne $thumbprint) {
        return [pscustomobject]@{
            State              = 'MissingFromStore'
            IsValid            = $false
            IsExpiringSoon     = $false
            DaysUntilExpiry    = $null
            IsTrustedInRoot    = $isTrustedRoot
            IsTrustedPublisher = $isTrustedPub
            Thumbprint         = $thumbprint
            Subject            = [string]$cert.Subject
            ExpectedSubject    = $expectedSubject
            NotBefore          = $cert.NotBefore
            NotAfter           = $cert.NotAfter
            Message            = "Thumbprint retornado ('$actualThumb') diverge do thumbprint configurado ('$thumbprint')."
            Certificate        = $cert
            Metadata           = $Metadata
        }
    }

    if ([string]$cert.Subject -ne $expectedSubject) {
        return [pscustomobject]@{
            State              = 'WrongSubject'
            IsValid            = $false
            IsExpiringSoon     = $false
            DaysUntilExpiry    = $null
            IsTrustedInRoot    = $isTrustedRoot
            IsTrustedPublisher = $isTrustedPub
            Thumbprint         = $thumbprint
            Subject            = [string]$cert.Subject
            ExpectedSubject    = $expectedSubject
            NotBefore          = $cert.NotBefore
            NotAfter           = $cert.NotAfter
            Message            = "Subject do certificado ('$($cert.Subject)') diverge do esperado ('$expectedSubject')."
            Certificate        = $cert
            Metadata           = $Metadata
        }
    }

    if (-not [bool]$cert.HasPrivateKey) {
        return [pscustomobject]@{
            State              = 'MissingPrivateKey'
            IsValid            = $false
            IsExpiringSoon     = $false
            DaysUntilExpiry    = $null
            IsTrustedInRoot    = $isTrustedRoot
            IsTrustedPublisher = $isTrustedPub
            Thumbprint         = $thumbprint
            Subject            = [string]$cert.Subject
            ExpectedSubject    = $expectedSubject
            NotBefore          = $cert.NotBefore
            NotAfter           = $cert.NotAfter
            Message            = "Certificado '$thumbprint' nao possui chave privada disponivel em Cert:\CurrentUser\My."
            Certificate        = $cert
            Metadata           = $Metadata
        }
    }

    if (-not (Test-CertificateCodeSigningEku -Certificate $cert)) {
        return [pscustomobject]@{
            State              = 'WrongPurpose'
            IsValid            = $false
            IsExpiringSoon     = $false
            DaysUntilExpiry    = $null
            IsTrustedInRoot    = $isTrustedRoot
            IsTrustedPublisher = $isTrustedPub
            Thumbprint         = $thumbprint
            Subject            = [string]$cert.Subject
            ExpectedSubject    = $expectedSubject
            NotBefore          = $cert.NotBefore
            NotAfter           = $cert.NotAfter
            Message            = "Certificado '$thumbprint' nao possui finalidade Code Signing (EKU $($script:LocalSigningCodeSigningOid))."
            Certificate        = $cert
            Metadata           = $Metadata
        }
    }

    $notBefore = [datetime]$cert.NotBefore
    $notAfter = [datetime]$cert.NotAfter
    $daysLeft = [math]::Floor(($notAfter - $Now).TotalDays)

    if ($Now -lt $notBefore -or $Now -ge $notAfter) {
        return [pscustomobject]@{
            State              = 'Expired'
            IsValid            = $false
            IsExpiringSoon     = $false
            DaysUntilExpiry    = $daysLeft
            IsTrustedInRoot    = $isTrustedRoot
            IsTrustedPublisher = $isTrustedPub
            Thumbprint         = $thumbprint
            Subject            = [string]$cert.Subject
            ExpectedSubject    = $expectedSubject
            NotBefore          = $notBefore
            NotAfter           = $notAfter
            Message            = "Certificado '$thumbprint' fora do periodo de validade (NotBefore: $($notBefore.ToString('yyyy-MM-dd')), NotAfter: $($notAfter.ToString('yyyy-MM-dd'))). Execute Initialize-LocalSigning.ps1 -Renew."
            Certificate        = $cert
            Metadata           = $Metadata
        }
    }

    $expiringSoon = ($daysLeft -le $script:LocalSigningExpiryWarningDays)
    $msg = if ($expiringSoon) {
        "Certificado valido, mas expira em $daysLeft dia(s) ($($notAfter.ToString('yyyy-MM-dd'))). Considere renovar com -Renew."
    } else {
        "Certificado valido ate $($notAfter.ToString('yyyy-MM-dd')) ($daysLeft dias restantes)."
    }

    return [pscustomobject]@{
        State              = 'Valid'
        IsValid            = $true
        IsExpiringSoon     = $expiringSoon
        DaysUntilExpiry    = $daysLeft
        IsTrustedInRoot    = $isTrustedRoot
        IsTrustedPublisher = $isTrustedPub
        Thumbprint         = $thumbprint
        Subject            = [string]$cert.Subject
        ExpectedSubject    = $expectedSubject
        NotBefore          = $notBefore
        NotAfter           = $notAfter
        Message            = $msg
        Certificate        = $cert
        Metadata           = $Metadata
    }
}

function Find-SignToolPath {
    Assert-WindowsHost
    if (-not [string]::IsNullOrWhiteSpace($env:PID2HMI_SIGNTOOL_PATH)) {
        if (Test-Path -LiteralPath $env:PID2HMI_SIGNTOOL_PATH -PathType Leaf) {
            return (Resolve-Path -LiteralPath $env:PID2HMI_SIGNTOOL_PATH).Path
        }
    }

    $inPath = Get-Command -Name 'signtool.exe' -ErrorAction SilentlyContinue
    if ($null -ne $inPath -and -not [string]::IsNullOrWhiteSpace($inPath.Source)) {
        return $inPath.Source
    }

    $kitRoots = @()
    foreach ($envVar in @('ProgramFiles(x86)', 'ProgramFiles')) {
        $val = [Environment]::GetEnvironmentVariable($envVar)
        if (-not [string]::IsNullOrWhiteSpace($val)) {
            $kitRoots += (Join-Path $val 'Windows Kits\10\bin')
            $kitRoots += (Join-Path $val 'Windows Kits\8.1\bin')
        }
    }

    $candidates = @()
    foreach ($root in ($kitRoots | Select-Object -Unique)) {
        if (-not (Test-Path -LiteralPath $root -PathType Container)) {
            continue
        }
        $versionDirs = Get-ChildItem -LiteralPath $root -Directory -ErrorAction SilentlyContinue |
            Where-Object { $_.Name -match '^\d+\.\d+\.\d+\.\d+$' } |
            Sort-Object { [version]$_.Name } -Descending

        foreach ($vDir in $versionDirs) {
            foreach ($arch in @('x64', 'x86', 'arm64')) {
                $candidate = Join-Path $vDir.FullName "$arch\signtool.exe"
                if (Test-Path -LiteralPath $candidate -PathType Leaf) {
                    $candidates += $candidate
                }
            }
        }

        foreach ($arch in @('x64', 'x86')) {
            $direct = Join-Path $root "$arch\signtool.exe"
            if (Test-Path -LiteralPath $direct -PathType Leaf) {
                $candidates += $direct
            }
        }
    }

    if ($candidates.Count -gt 0) {
        return $candidates[0]
    }
    return $null
}

function Read-OperatorConfirmation {
    param(
        [Parameter(Mandatory = $true)]
        [string]$Prompt
    )
    $reply = Read-Host -Prompt $Prompt
    if ([string]::IsNullOrWhiteSpace($reply)) {
        return $false
    }
    $norm = $reply.Trim().ToUpperInvariant()
    return ($norm -eq 'S' -or $norm -eq 'SIM' -or $norm -eq 'Y' -or $norm -eq 'YES')
}

function Format-WindowsArgument {
    param([string]$Arg)
    if ($null -eq $Arg) { return '""' }
    if ($Arg.Length -eq 0) { return '""' }
    if ($Arg -notmatch '[\s"]') { return $Arg }
    $escaped = $Arg -replace '(\\*)"', '$1$1\"'
    $escaped = $escaped -replace '(\\+)$', '$1$1'
    return '"' + $escaped + '"'
}

function Invoke-ExternalProcess {
    param(
        [Parameter(Mandatory = $true)]
        [string]$FilePath,
        [string[]]$ArgumentList = @(),
        [string]$WorkingDirectory = '',
        [switch]$CaptureOutput
    )
    $psi = New-Object System.Diagnostics.ProcessStartInfo
    $psi.FileName = $FilePath
    $psi.UseShellExecute = $false
    if (-not [string]::IsNullOrWhiteSpace($WorkingDirectory)) {
        $psi.WorkingDirectory = $WorkingDirectory
    }
    $formattedArgs = @()
    foreach ($a in $ArgumentList) {
        $formattedArgs += (Format-WindowsArgument -Arg $a)
    }
    $psi.Arguments = ($formattedArgs -join ' ')

    if ($CaptureOutput) {
        $psi.RedirectStandardOutput = $true
        $psi.RedirectStandardError = $true
        $psi.StandardOutputEncoding = [System.Text.Encoding]::UTF8
        $psi.StandardErrorEncoding = [System.Text.Encoding]::UTF8
    }

    $proc = New-Object System.Diagnostics.Process
    $proc.StartInfo = $psi
    [void]$proc.Start()

    $stdout = ''
    $stderr = ''
    if ($CaptureOutput) {
        $stdoutTask = $proc.StandardOutput.ReadToEndAsync()
        $stderrTask = $proc.StandardError.ReadToEndAsync()
        $proc.WaitForExit()
        $stdout = $stdoutTask.Result
        $stderr = $stderrTask.Result
    } else {
        $proc.WaitForExit()
    }

    return [pscustomobject]@{
        ExitCode = [int]$proc.ExitCode
        StdOut   = $stdout
        StdErr   = $stderr
    }
}

function Find-NodeExePath {
    Assert-WindowsHost
    $cmd = Get-Command -Name 'node.exe' -ErrorAction SilentlyContinue
    if ($null -ne $cmd -and -not [string]::IsNullOrWhiteSpace($cmd.Source)) {
        return $cmd.Source
    }
    $cmdFallback = Get-Command -Name 'node' -ErrorAction SilentlyContinue
    if ($null -ne $cmdFallback -and -not [string]::IsNullOrWhiteSpace($cmdFallback.Source)) {
        return $cmdFallback.Source
    }
    return $null
}

function Invoke-AuthenticodeCheck {
    param(
        [Parameter(Mandatory = $true)]
        [string]$FilePath
    )
    Assert-WindowsHost
    return (Get-AuthenticodeSignature -LiteralPath $FilePath)
}

function Invoke-SignToolSign {
    param(
        [Parameter(Mandatory = $true)]
        [string]$SignToolPath,
        [Parameter(Mandatory = $true)]
        [string]$Thumbprint,
        [Parameter(Mandatory = $true)]
        [string]$FilePath,
        [string]$TimestampUrl = ''
    )
    Assert-WindowsHost
    $signArgs = @('sign', '/sha1', $Thumbprint, '/fd', 'SHA256')
    if (-not [string]::IsNullOrWhiteSpace($TimestampUrl)) {
        $signArgs += @('/tr', $TimestampUrl, '/td', 'SHA256')
    }
    $signArgs += $FilePath
    return (Invoke-ExternalProcess -FilePath $SignToolPath -ArgumentList $signArgs -CaptureOutput)
}

function Invoke-SignToolVerify {
    param(
        [Parameter(Mandatory = $true)]
        [string]$SignToolPath,
        [Parameter(Mandatory = $true)]
        [string]$FilePath
    )
    Assert-WindowsHost
    return (Invoke-ExternalProcess -FilePath $SignToolPath -ArgumentList @('verify', '/pa', '/v', $FilePath) -CaptureOutput)
}

function Write-LocalSigningNotice {
    Write-Host ""
    Write-Host "[AVISO] Certificado autoassinado de TESTE LOCAL (maquinas controladas apenas)." -ForegroundColor Yellow
    Write-Host "  - NAO elimina universalmente avisos do Windows SmartScreen nem cria reputacao publica." -ForegroundColor Yellow
    Write-Host "  - NAO torna instaladores confiaveis em computadores de terceiros." -ForegroundColor Yellow
    Write-Host "  - NAO substitui assinatura Authenticode publica nem assinatura do atualizador Tauri." -ForegroundColor Yellow
    Write-Host ""
}
