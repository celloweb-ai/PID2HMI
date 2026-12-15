<#
.SYNOPSIS
    Builds PID2HMI locally on Windows with Authenticode test signing integrated into Tauri v2.
.DESCRIPTION
    Uses a temporary Tauri v2 --config JSON file stored under the user's local
    app data directory (never modifying versioned tauri.conf.json) to configure
    bundle.windows.signCommand natively. Preserves the proper Tauri packaging
    order: build -> sign inner executable -> package & sign NSIS/WiX installers
    -> package portable ZIP containing the already-signed executable -> verify.

    Never installs local root trust automatically, never falls back silently to
    an unsigned build on error, and keeps external timestamping strictly opt-in.
#>
[CmdletBinding()]
param(
    [string[]]$Bundles = @('nsis', 'msi'),
    [switch]$SkipPortable,
    [string]$TimestampUrl = '',
    [switch]$SkipVerify,
    [string]$OutputDir = ''
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

if (-not (Get-Command -Name 'Get-LocalSigningDataDir' -ErrorAction SilentlyContinue)) {
    . (Join-Path $PSScriptRoot 'LocalSigning.Common.ps1')
}
if (-not (Get-Command -Name 'Invoke-TestLocalSignatures' -ErrorAction SilentlyContinue)) {
    . (Join-Path $PSScriptRoot 'Test-LocalSignatures.ps1')
}

function New-TemporaryTauriSigningConfig {
    param(
        [Parameter(Mandatory = $true)]
        [string]$SignToolPath,
        [Parameter(Mandatory = $true)]
        [string]$Thumbprint,
        [string]$TimestampUrl = ''
    )

    $tmpDir = Get-LocalSigningTempDir
    if (-not (Test-Path -LiteralPath $tmpDir -PathType Container)) {
        New-Item -ItemType Directory -Path $tmpDir -Force | Out-Null
    }

    $signArgs = @('sign', '/sha1', $Thumbprint, '/fd', 'SHA256')
    if (-not [string]::IsNullOrWhiteSpace($TimestampUrl)) {
        $signArgs += @('/tr', $TimestampUrl, '/td', 'SHA256')
    }
    $signArgs += '%1'

    $configObj = [ordered]@{
        bundle = [ordered]@{
            windows = [ordered]@{
                signCommand = [ordered]@{
                    cmd  = $SignToolPath
                    args = $signArgs
                }
            }
        }
    }

    $tempPath = Join-Path $tmpDir ("tauri-local-sign-" + [guid]::NewGuid().ToString('N') + '.json')
    $json = $configObj | ConvertTo-Json -Depth 6
    $utf8NoBom = New-Object System.Text.UTF8Encoding($false)
    [System.IO.File]::WriteAllText($tempPath, $json + "`n", $utf8NoBom)
    return $tempPath
}

function New-LocalSignedPortablePackage {
    param(
        [Parameter(Mandatory = $true)]
        [string]$DesktopDir,
        [Parameter(Mandatory = $true)]
        [string]$TargetReleaseDir,
        [Parameter(Mandatory = $true)]
        [string]$OutputDir
    )

    $tauriConfPath = Join-Path $DesktopDir 'src-tauri\tauri.conf.json'
    $conf = ([System.IO.File]::ReadAllText($tauriConfPath, [System.Text.Encoding]::UTF8)) | ConvertFrom-Json
    $version = [string]$conf.version
    if ([string]::IsNullOrWhiteSpace($version)) {
        throw "Nao foi possivel ler 'version' em '$tauriConfPath'."
    }

    $exeSource = Join-Path $TargetReleaseDir 'pid-desktop.exe'
    if (-not (Test-Path -LiteralPath $exeSource -PathType Leaf)) {
        $exeSource = Join-Path $TargetReleaseDir 'PID2HMI.exe'
    }
    if (-not (Test-Path -LiteralPath $exeSource -PathType Leaf)) {
        throw "Executavel assinado nao encontrado em '$TargetReleaseDir'."
    }

    if (-not (Test-Path -LiteralPath $OutputDir -PathType Container)) {
        New-Item -ItemType Directory -Path $OutputDir -Force | Out-Null
    }

    $portableFolderName = "PID2HMI_${version}_x64-portable"
    $stagingRoot = Join-Path ([System.IO.Path]::GetTempPath()) ("pid2hmi-portable-" + [guid]::NewGuid().ToString('N'))
    $stagingDir = Join-Path $stagingRoot $portableFolderName
    $portableZip = Join-Path $OutputDir "${portableFolderName}.zip"

    try {
        New-Item -ItemType Directory -Path $stagingDir -Force | Out-Null
        # Copy the ALREADY-SIGNED executable without modifying or re-signing it
        Copy-Item -LiteralPath $exeSource -Destination (Join-Path $stagingDir 'PID2HMI.exe') -Force

        $webviewDll = Join-Path $TargetReleaseDir 'WebView2Loader.dll'
        if (Test-Path -LiteralPath $webviewDll -PathType Leaf) {
            Copy-Item -LiteralPath $webviewDll -Destination (Join-Path $stagingDir 'WebView2Loader.dll') -Force
        }

        $licenseFile = Join-Path (Get-RepoRootPath) 'LICENSE'
        if (Test-Path -LiteralPath $licenseFile -PathType Leaf) {
            Copy-Item -LiteralPath $licenseFile -Destination (Join-Path $stagingDir 'LICENSE.txt') -Force
        }

        $noticesFile = Join-Path (Get-RepoRootPath) 'THIRD-PARTY-NOTICES.txt'
        if (Test-Path -LiteralPath $noticesFile -PathType Leaf) {
            Copy-Item -LiteralPath $noticesFile -Destination (Join-Path $stagingDir 'THIRD-PARTY-NOTICES.txt') -Force
        }

        $readmeLines = @(
            "PID2HMI v$version - Build Local de Teste Assinado (Windows x64)"
            "================================================================"
            ""
            "AVISO: Este pacote foi assinado com um certificado autoassinado de TESTE LOCAL."
            "Nao distribua como release publica nem espere confianca em maquinas de terceiros."
        )
        $utf8NoBom = New-Object System.Text.UTF8Encoding($false)
        [System.IO.File]::WriteAllText((Join-Path $stagingDir 'README-LOCAL-SIGNED.txt'), ($readmeLines -join "`r`n") + "`r`n", $utf8NoBom)

        if (Test-Path -LiteralPath $portableZip -PathType Leaf) {
            Remove-Item -LiteralPath $portableZip -Force
        }
        Compress-Archive -Path $stagingDir -DestinationPath $portableZip -CompressionLevel Optimal -Force
        return $portableZip
    } finally {
        if (Test-Path -LiteralPath $stagingRoot) {
            Remove-Item -LiteralPath $stagingRoot -Recurse -Force -ErrorAction SilentlyContinue
        }
    }
}

function Invoke-BuildLocalSigned {
    [CmdletBinding()]
    param(
        [string[]]$Bundles = @('nsis', 'msi'),
        [switch]$SkipPortable,
        [string]$TimestampUrl = '',
        [switch]$SkipVerify,
        [string]$OutputDir = ''
    )

    Assert-WindowsHost
    Write-LocalSigningNotice

    $status = Get-ManagedCertificateStatus
    if (-not $status.IsValid) {
        Write-Error -ErrorAction Continue "$($status.Message) Execute primeiro: npm --prefix pid2hmi/apps/pid-desktop run windows:signing:init"
        return 1
    }

    if ($status.IsExpiringSoon) {
        Write-Warning $status.Message
    }

    if (-not $status.IsTrustedInRoot) {
        Write-Error -ErrorAction Continue ("A confianca local em Cert:\CurrentUser\Root NAO esta instalada para o thumbprint $($status.Thumbprint). " +
            "O build nunca instala certificados raiz automaticamente. " +
            "Execute o comando de preparacao para autorizar explicitamente: " +
            "npm --prefix pid2hmi/apps/pid-desktop run windows:signing:init")
        return 3
    }

    $signToolPath = Find-SignToolPath
    if ([string]::IsNullOrWhiteSpace($signToolPath)) {
        Write-Error -ErrorAction Continue "signtool.exe nao encontrado no PATH nem no Windows SDK (Windows Kits\10\bin). Instale o Windows 10/11 SDK (Signing Tools) ou defina PID2HMI_SIGNTOOL_PATH."
        return 1
    }

    if ([string]::IsNullOrWhiteSpace($TimestampUrl)) {
        Write-Warning ("Assinatura configurada SEM timestamp externo (padrao para testes locais). " +
            "A assinatura permanecera valida apenas ate a expiracao do certificado ($($status.NotAfter.ToString('yyyy-MM-dd'))). " +
            "Para ativar timestamp explicitamente, informe -TimestampUrl <endpoint_rfc3161>.")
    } else {
        Write-Host "[INFO] Timestamp RFC3161 opt-in habilitado: $TimestampUrl (algoritmo /td SHA256)" -ForegroundColor Cyan
        Write-Host "       Se o servico estiver indisponivel, o build falhara explicitamente sem fallback sem assinatura."
    }

    # Normalize bundle targets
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

    $desktopDir = Get-DesktopAppDir
    $targetReleaseDir = Join-Path (Get-TauriDir) 'target\release'
    $resolvedOutputDir = if (-not [string]::IsNullOrWhiteSpace($OutputDir)) {
        $OutputDir
    } else {
        Join-Path $desktopDir 'dist-local-signed'
    }

    $tempConfigPath = New-TemporaryTauriSigningConfig `
        -SignToolPath $signToolPath `
        -Thumbprint $status.Thumbprint `
        -TimestampUrl $TimestampUrl

    $portableZipPath = ''

    try {
        Write-Host "[INFO] Executando build Tauri v2 assinado localmente..." -ForegroundColor Cyan
        Write-Host "       Thumbprint    : $($status.Thumbprint)"
        Write-Host "       signtool.exe  : $signToolPath"
        Write-Host "       Config temp   : $tempConfigPath (tauri.conf.json versionado permanece inalterado)"

        $nodeExe = Find-NodeExePath
        if ([string]::IsNullOrWhiteSpace($nodeExe)) {
            Write-Error -ErrorAction Continue "node.exe nao encontrado no PATH. Instale Node.js 20+ antes de executar o build local assinado."
            return 1
        }
        $tauriCliJs = Join-Path $desktopDir 'node_modules\@tauri-apps\cli\tauri.js'
        if (-not (Test-Path -LiteralPath $tauriCliJs -PathType Leaf)) {
            Write-Error -ErrorAction Continue "CLI do Tauri nao encontrada em '$tauriCliJs'. Execute primeiro: npm --prefix pid2hmi/apps/pid-desktop ci"
            return 1
        }

        $tauriArgs = @($tauriCliJs, 'build', '--config', $tempConfigPath)
        if ($normalizedBundles.Count -gt 0) {
            $tauriArgs += @('--bundles', ($normalizedBundles -join ','))
        } else {
            $tauriArgs += '--no-bundle'
        }

        $buildResult = Invoke-ExternalProcess -FilePath $nodeExe -ArgumentList $tauriArgs -WorkingDirectory $desktopDir
        if ($buildResult.ExitCode -ne 0) {
            Write-Error -ErrorAction Continue "Build Tauri / assinatura Authenticode falhou com codigo de saida $($buildResult.ExitCode). Nenhum fallback sem assinatura foi executado."
            return $buildResult.ExitCode
        }

        # When --no-bundle (-Bundles none) is used, Tauri skips bundle.windows.signCommand;
        # sign the built executable explicitly before packaging or verification.
        if ($normalizedBundles.Count -eq 0) {
            $builtExe = Join-Path $targetReleaseDir 'pid-desktop.exe'
            if (-not (Test-Path -LiteralPath $builtExe -PathType Leaf)) {
                $builtExe = Join-Path $targetReleaseDir 'PID2HMI.exe'
            }
            if (-not (Test-Path -LiteralPath $builtExe -PathType Leaf)) {
                Write-Error -ErrorAction Continue "Executavel compilado nao encontrado em '$targetReleaseDir' para assinatura explicita."
                return 1
            }
            Write-Host "[INFO] Assinando executavel principal diretamente via signtool.exe (--no-bundle)..." -ForegroundColor Cyan
            $signRes = Invoke-SignToolSign `
                -SignToolPath $signToolPath `
                -Thumbprint $status.Thumbprint `
                -FilePath $builtExe `
                -TimestampUrl $TimestampUrl
            if ($signRes.ExitCode -ne 0) {
                $detail = if (-not [string]::IsNullOrWhiteSpace($signRes.StdErr)) { $signRes.StdErr.Trim() } else { $signRes.StdOut.Trim() }
                Write-Error -ErrorAction Continue "Falha ao assinar '$builtExe' via signtool.exe (exit $($signRes.ExitCode)): $detail"
                return $signRes.ExitCode
            }
        } else {
            $tauriConfPath = Join-Path $desktopDir 'src-tauri\tauri.conf.json'
            $conf = ([System.IO.File]::ReadAllText($tauriConfPath, [System.Text.Encoding]::UTF8)) | ConvertFrom-Json
            $version = [string]$conf.version
            if (-not (Test-Path -LiteralPath $resolvedOutputDir -PathType Container)) {
                New-Item -ItemType Directory -Path $resolvedOutputDir -Force | Out-Null
            }
            if ($normalizedBundles -contains 'nsis') {
                $nsisDir = Join-Path $targetReleaseDir 'bundle\nsis'
                if (Test-Path -LiteralPath $nsisDir -PathType Container) {
                    Get-ChildItem -LiteralPath $nsisDir -Filter "*_${version}_*.exe" -File -ErrorAction SilentlyContinue | ForEach-Object {
                        Copy-Item -LiteralPath $_.FullName -Destination (Join-Path $resolvedOutputDir $_.Name) -Force
                    }
                }
            }
            if ($normalizedBundles -contains 'msi') {
                $msiDir = Join-Path $targetReleaseDir 'bundle\msi'
                if (Test-Path -LiteralPath $msiDir -PathType Container) {
                    Get-ChildItem -LiteralPath $msiDir -Filter "*_${version}_*.msi" -File -ErrorAction SilentlyContinue | ForEach-Object {
                        Copy-Item -LiteralPath $_.FullName -Destination (Join-Path $resolvedOutputDir $_.Name) -Force
                    }
                }
            }
        }

        if (-not $SkipPortable) {
            Write-Host "[INFO] Empacotando ZIP portatil com o executavel ja assinado..." -ForegroundColor Cyan
            $portableZipPath = New-LocalSignedPortablePackage `
                -DesktopDir $desktopDir `
                -TargetReleaseDir $targetReleaseDir `
                -OutputDir $resolvedOutputDir
            Write-Host "[OK] ZIP portatil gerado em: $portableZipPath" -ForegroundColor Green
        }
    } finally {
        if (-not [string]::IsNullOrWhiteSpace($tempConfigPath) -and (Test-Path -LiteralPath $tempConfigPath -PathType Leaf)) {
            Remove-Item -LiteralPath $tempConfigPath -Force -ErrorAction SilentlyContinue
        }
    }

    if (-not $SkipVerify) {
        $verifyCode = Invoke-TestLocalSignatures `
            -Bundles $normalizedBundles `
            -SkipPortable:$SkipPortable `
            -ExpectedThumbprint $status.Thumbprint `
            -TargetReleaseDir $targetReleaseDir `
            -PortableZipPath $portableZipPath

        if ($verifyCode -ne 0) {
            Write-Error -ErrorAction Continue "A verificacao pos-build das assinaturas falhou (codigo $verifyCode)."
            return $verifyCode
        }
    }

    Write-Host "[OK] Build local assinado e validado com sucesso (exclusivo para testes locais)." -ForegroundColor Green
    return 0
}

if ($MyInvocation.InvocationName -ne '.') {
    try {
        $code = Invoke-BuildLocalSigned `
            -Bundles $Bundles `
            -SkipPortable:$SkipPortable `
            -TimestampUrl $TimestampUrl `
            -SkipVerify:$SkipVerify `
            -OutputDir $OutputDir
        exit $code
    } catch {
        Write-Error -ErrorAction Continue $_
        exit 1
    }
}
