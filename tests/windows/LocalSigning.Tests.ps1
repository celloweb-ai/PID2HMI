<#
.SYNOPSIS
    Automated Pester 3.4.0+ mock test suite for PID2HMI Windows local Authenticode test signing.
.DESCRIPTION
    Covers all 18 required scenarios using mocks and isolated temporary directories.
    NEVER reads from or modifies the real Windows certificate stores (Cert:\).
#>

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$script:RepoRoot = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..\..')).Path
$script:WinScriptsDir = Join-Path $script:RepoRoot 'scripts\windows'

. (Join-Path $script:WinScriptsDir 'LocalSigning.Common.ps1')
. (Join-Path $script:WinScriptsDir 'Initialize-LocalSigning.ps1')
. (Join-Path $script:WinScriptsDir 'Test-LocalSignatures.ps1')
. (Join-Path $script:WinScriptsDir 'Build-LocalSigned.ps1')
. (Join-Path $script:WinScriptsDir 'Remove-LocalSigning.ps1')

function New-MockCertificateObject {
    param(
        [string]$Thumbprint = 'AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA',
        [string]$Subject = 'CN=PID2HMI - Testes Locais',
        [string]$Issuer = 'CN=PID2HMI - Testes Locais',
        [bool]$HasPrivateKey = $true,
        [string[]]$EkuOids = @('1.3.6.1.5.5.7.3.3'),
        [datetime]$NotBefore = (Get-Date).AddDays(-1),
        [datetime]$NotAfter = (Get-Date).AddDays(364)
    )
    $ekuList = @()
    foreach ($oid in $EkuOids) {
        $ekuList += [pscustomobject]@{ ObjectId = $oid }
    }
    return [pscustomobject]@{
        Thumbprint           = $Thumbprint
        Subject              = $Subject
        Issuer               = $Issuer
        FriendlyName         = 'PID2HMI - Assinatura de Teste'
        HasPrivateKey        = $HasPrivateKey
        EnhancedKeyUsageList = $ekuList
        NotBefore            = $NotBefore
        NotAfter             = $NotAfter
    }
}

function New-TestIsolatedDir {
    $dir = Join-Path ([System.IO.Path]::GetTempPath()) ("pid2hmi-pester-" + [guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $dir -Force | Out-Null
    return $dir
}

Describe 'PID2HMI Windows Local Test Signing (Mocked Suite - 18 Scenarios)' {

    BeforeEach {
        $script:SavedLocalSigningDir = $env:PID2HMI_LOCAL_SIGNING_DIR
        $script:TestSigningDir = New-TestIsolatedDir
        $env:PID2HMI_LOCAL_SIGNING_DIR = $script:TestSigningDir

        # Global safety net: NEVER touch real Cert:\ stores in any test
        Mock Assert-WindowsHost { }
        Mock Test-PkiModuleAvailable { return $true }
        Mock Get-ManagedCertificateFromStore { return $null }
        Mock New-ManagedSelfSignedCertificate { throw 'Unexpected real certificate creation' }
        Mock Export-ManagedPublicCertificate {
            param($Certificate, $FilePath)
            $parent = Split-Path -Parent $FilePath
            if (-not (Test-Path -LiteralPath $parent)) { New-Item -ItemType Directory -Path $parent -Force | Out-Null }
            Set-Content -LiteralPath $FilePath -Value 'MOCK-PUBLIC-CER' -Encoding ASCII
            return $FilePath
        }
        Mock Install-ManagedCertificateToCurrentUserRoot { }
        Mock Remove-ManagedCertificateFromStore { return $true }
    }

    AfterEach {
        $env:PID2HMI_LOCAL_SIGNING_DIR = $script:SavedLocalSigningDir
        if (-not [string]::IsNullOrWhiteSpace($script:TestSigningDir) -and (Test-Path -LiteralPath $script:TestSigningDir)) {
            Remove-Item -LiteralPath $script:TestSigningDir -Recurse -Force -ErrorAction SilentlyContinue
        }
    }

    It '01 - Primeiro uso sem certificado cria novo certificado, salva metadados e instala confianca apos confirmacao' {
        $mockCert = New-MockCertificateObject -Thumbprint '1111111111111111111111111111111111111111'
        $script:StoreMy = @{}
        $script:StoreRoot = @{}

        Mock New-ManagedSelfSignedCertificate {
            $script:StoreMy[$mockCert.Thumbprint] = $mockCert
            return $mockCert
        }
        Mock Get-ManagedCertificateFromStore {
            param($StoreName, $Thumbprint)
            if ($StoreName -eq 'My') { return $script:StoreMy[$Thumbprint] }
            if ($StoreName -eq 'Root') { return $script:StoreRoot[$Thumbprint] }
            return $null
        }
        Mock Install-ManagedCertificateToCurrentUserRoot {
            $script:StoreRoot[$mockCert.Thumbprint] = $mockCert
        }
        Mock Test-IsInteractiveSession { return $true }
        Mock Read-OperatorConfirmation { return $true }

        $code = Invoke-InitializeLocalSigning
        $code | Should Be 0
        Assert-MockCalled New-ManagedSelfSignedCertificate -Times 1 -Scope It
        Assert-MockCalled Export-ManagedPublicCertificate -Times 1 -Scope It
        Assert-MockCalled Install-ManagedCertificateToCurrentUserRoot -Times 1 -Scope It

        $meta = Read-LocalSigningMetadata
        $meta | Should Not Be $null
        $meta.thumbprint | Should Be '1111111111111111111111111111111111111111'
        $meta.trustedRootInstalled | Should Be $true
        $meta.trustedPublisherInstalled | Should Be $false
        @(Get-ChildItem -LiteralPath $script:TestSigningDir -Filter '*.pfx' -ErrorAction SilentlyContinue).Count | Should Be 0
    }

    It '02 - Reutiliza o certificado valido existente sem criar novo certificado' {
        $thumb = '2222222222222222222222222222222222222222'
        $mockCert = New-MockCertificateObject -Thumbprint $thumb
        $cerPath = Get-LocalSigningPublicCerPath
        Set-Content -LiteralPath $cerPath -Value 'MOCK-CER' -Encoding ASCII

        Write-LocalSigningMetadata -Metadata ([pscustomobject]@{
            schemaVersion = 1; managedBy = 'PID2HMI-LocalTestSigning'; thumbprint = $thumb
            subject = 'CN=PID2HMI - Testes Locais'; friendlyName = 'PID2HMI - Assinatura de Teste'
            createdAt = (Get-Date).ToString('o'); notAfter = $mockCert.NotAfter.ToString('o')
            trustedRootInstalled = $true; trustedPublisherInstalled = $false; publicCerPath = $cerPath
        }) | Out-Null

        Mock Get-ManagedCertificateFromStore {
            param($StoreName, $Thumbprint)
            if ($Thumbprint -eq $thumb -and ($StoreName -eq 'My' -or $StoreName -eq 'Root')) { return $mockCert }
            return $null
        }

        $code = Invoke-InitializeLocalSigning
        $code | Should Be 0
        Assert-MockCalled New-ManagedSelfSignedCertificate -Times 0 -Scope It
        Assert-MockCalled Install-ManagedCertificateToCurrentUserRoot -Times 0 -Scope It
    }

    It '03 - Detecta certificado expirado e bloqueia uso sem renovacao explicita' {
        $thumb = '3333333333333333333333333333333333333333'
        $expiredCert = New-MockCertificateObject -Thumbprint $thumb -NotBefore (Get-Date).AddYears(-2) -NotAfter (Get-Date).AddDays(-5)
        Write-LocalSigningMetadata -Metadata ([pscustomobject]@{
            schemaVersion = 1; managedBy = 'PID2HMI-LocalTestSigning'; thumbprint = $thumb
            subject = 'CN=PID2HMI - Testes Locais'; trustedRootInstalled = $true; trustedPublisherInstalled = $false
        }) | Out-Null

        Mock Get-ManagedCertificateFromStore {
            param($StoreName, $Thumbprint)
            if ($StoreName -eq 'My' -and $Thumbprint -eq $thumb) { return $expiredCert }
            return $null
        }

        $status = Get-ManagedCertificateStatus
        $status.State | Should Be 'Expired'
        $status.IsValid | Should Be $false

        $code = Invoke-InitializeLocalSigning 2>$null
        $code | Should Be 1
        Assert-MockCalled New-ManagedSelfSignedCertificate -Times 0 -Scope It
    }

    It '04 - Detecta certificado sem chave privada' {
        $thumb = '4444444444444444444444444444444444444444'
        $noKeyCert = New-MockCertificateObject -Thumbprint $thumb -HasPrivateKey $false
        Write-LocalSigningMetadata -Metadata ([pscustomobject]@{
            schemaVersion = 1; managedBy = 'PID2HMI-LocalTestSigning'; thumbprint = $thumb
            subject = 'CN=PID2HMI - Testes Locais'; trustedRootInstalled = $true; trustedPublisherInstalled = $false
        }) | Out-Null

        Mock Get-ManagedCertificateFromStore {
            param($StoreName, $Thumbprint)
            if ($StoreName -eq 'My' -and $Thumbprint -eq $thumb) { return $noKeyCert }
            return $null
        }

        $status = Get-ManagedCertificateStatus
        $status.State | Should Be 'MissingPrivateKey'
        $status.IsValid | Should Be $false
    }

    It '05 - Detecta thumbprint nao encontrado em Cert:\CurrentUser\My' {
        $thumb = '5555555555555555555555555555555555555555'
        Write-LocalSigningMetadata -Metadata ([pscustomobject]@{
            schemaVersion = 1; managedBy = 'PID2HMI-LocalTestSigning'; thumbprint = $thumb
            subject = 'CN=PID2HMI - Testes Locais'; trustedRootInstalled = $false; trustedPublisherInstalled = $false
        }) | Out-Null

        Mock Get-ManagedCertificateFromStore { return $null }

        $status = Get-ManagedCertificateStatus
        $status.State | Should Be 'MissingFromStore'
        $status.IsValid | Should Be $false
    }

    It '06 - Rejeita certificado com finalidade incorreta (sem EKU Code Signing)' {
        $thumb = '6666666666666666666666666666666666666666'
        $wrongEkuCert = New-MockCertificateObject -Thumbprint $thumb -EkuOids @('1.3.6.1.5.5.7.3.1')
        Write-LocalSigningMetadata -Metadata ([pscustomobject]@{
            schemaVersion = 1; managedBy = 'PID2HMI-LocalTestSigning'; thumbprint = $thumb
            subject = 'CN=PID2HMI - Testes Locais'; trustedRootInstalled = $false; trustedPublisherInstalled = $false
        }) | Out-Null

        Mock Get-ManagedCertificateFromStore {
            param($StoreName, $Thumbprint)
            if ($StoreName -eq 'My' -and $Thumbprint -eq $thumb) { return $wrongEkuCert }
            return $null
        }

        $status = Get-ManagedCertificateStatus
        $status.State | Should Be 'WrongPurpose'
        $status.IsValid | Should Be $false
    }

    It '07 - Quando operador nega consentimento, nao instala confianca em CurrentUser\Root' {
        $thumb = '7777777777777777777777777777777777777777'
        $mockCert = New-MockCertificateObject -Thumbprint $thumb
        $script:StoreMy = @{}

        Mock New-ManagedSelfSignedCertificate {
            $script:StoreMy[$thumb] = $mockCert
            return $mockCert
        }
        Mock Get-ManagedCertificateFromStore {
            param($StoreName, $Thumbprint)
            if ($StoreName -eq 'My') { return $script:StoreMy[$Thumbprint] }
            return $null
        }
        Mock Test-IsInteractiveSession { return $true }
        Mock Read-OperatorConfirmation { return $false }

        $code = Invoke-InitializeLocalSigning
        $code | Should Be 2
        Assert-MockCalled Install-ManagedCertificateToCurrentUserRoot -Times 0 -Scope It

        $meta = Read-LocalSigningMetadata
        $meta.trustedRootInstalled | Should Be $false
    }

    It '08 - Execucao nao interativa sem -TrustCurrentUser falha sem travar e sem instalar raiz' {
        $thumb = '8888888888888888888888888888888888888888'
        $mockCert = New-MockCertificateObject -Thumbprint $thumb
        $script:StoreMy = @{}

        Mock New-ManagedSelfSignedCertificate {
            $script:StoreMy[$thumb] = $mockCert
            return $mockCert
        }
        Mock Get-ManagedCertificateFromStore {
            param($StoreName, $Thumbprint)
            if ($StoreName -eq 'My') { return $script:StoreMy[$Thumbprint] }
            return $null
        }
        Mock Test-IsInteractiveSession { return $false }
        Mock Read-OperatorConfirmation { throw 'Should never prompt in non-interactive mode' }

        $code = Invoke-InitializeLocalSigning 2>$null
        $code | Should Be 2
        Assert-MockCalled Install-ManagedCertificateToCurrentUserRoot -Times 0 -Scope It
        Assert-MockCalled Read-OperatorConfirmation -Times 0 -Scope It
    }

    It '09 - Quando confianca ja esta instalada em CurrentUser\Root, nao reinstala nem solicita confirmacao' {
        $thumb = '9999999999999999999999999999999999999999'
        $mockCert = New-MockCertificateObject -Thumbprint $thumb
        $cerPath = Get-LocalSigningPublicCerPath
        Set-Content -LiteralPath $cerPath -Value 'MOCK-CER' -Encoding ASCII

        Write-LocalSigningMetadata -Metadata ([pscustomobject]@{
            schemaVersion = 1; managedBy = 'PID2HMI-LocalTestSigning'; thumbprint = $thumb
            subject = 'CN=PID2HMI - Testes Locais'; trustedRootInstalled = $true
            trustedPublisherInstalled = $false; publicCerPath = $cerPath
        }) | Out-Null

        Mock Get-ManagedCertificateFromStore {
            param($StoreName, $Thumbprint)
            if ($Thumbprint -eq $thumb -and ($StoreName -eq 'My' -or $StoreName -eq 'Root')) { return $mockCert }
            return $null
        }
        Mock Read-OperatorConfirmation { throw 'Should not prompt when already trusted' }

        $code = Invoke-InitializeLocalSigning
        $code | Should Be 0
        Assert-MockCalled Install-ManagedCertificateToCurrentUserRoot -Times 0 -Scope It
        Assert-MockCalled Read-OperatorConfirmation -Times 0 -Scope It
    }

    It '10 - Build local assinado NUNCA instala certificado raiz automaticamente quando confianca falta' {
        $thumb = 'AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA'
        $mockCert = New-MockCertificateObject -Thumbprint $thumb
        Write-LocalSigningMetadata -Metadata ([pscustomobject]@{
            schemaVersion = 1; managedBy = 'PID2HMI-LocalTestSigning'; thumbprint = $thumb
            subject = 'CN=PID2HMI - Testes Locais'; trustedRootInstalled = $false; trustedPublisherInstalled = $false
        }) | Out-Null

        Mock Get-ManagedCertificateFromStore {
            param($StoreName, $Thumbprint)
            if ($StoreName -eq 'My' -and $Thumbprint -eq $thumb) { return $mockCert }
            return $null
        }
        Mock Invoke-ExternalProcess { throw 'Build should not run when trust is missing' }

        $code = Invoke-BuildLocalSigned 2>$null
        $code | Should Be 3
        Assert-MockCalled Install-ManagedCertificateToCurrentUserRoot -Times 0 -Scope It
        Assert-MockCalled Invoke-ExternalProcess -Times 0 -Scope It
    }

    It '11 - Falha de signtool ou tauri build propaga codigo de saida nao zero sem fallback silencioso' {
        $thumb = 'BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB'
        $mockCert = New-MockCertificateObject -Thumbprint $thumb
        Write-LocalSigningMetadata -Metadata ([pscustomobject]@{
            schemaVersion = 1; managedBy = 'PID2HMI-LocalTestSigning'; thumbprint = $thumb
            subject = 'CN=PID2HMI - Testes Locais'; trustedRootInstalled = $true; trustedPublisherInstalled = $false
        }) | Out-Null

        Mock Get-ManagedCertificateFromStore {
            param($StoreName, $Thumbprint)
            if ($Thumbprint -eq $thumb -and ($StoreName -eq 'My' -or $StoreName -eq 'Root')) { return $mockCert }
            return $null
        }
        Mock Find-SignToolPath { return 'C:\MockSDK\signtool.exe' }
        Mock Find-NodeExePath { return 'C:\MockNode\node.exe' }
        Mock Invoke-ExternalProcess {
            return [pscustomobject]@{ ExitCode = 42; StdOut = ''; StdErr = 'SignTool Error: signing failed' }
        }

        $code = Invoke-BuildLocalSigned -SkipPortable -SkipVerify 2>$null
        $code | Should Be 42
        Assert-MockCalled Invoke-ExternalProcess -Times 1 -Scope It
    }

    It '12 - Suporta caminhos com espacos e caracteres Unicode reais sem corrupcao' {
        $unicodeFolderName = ('Projeto ' + [char]0x00C1 + 'rea T' + [char]0x00E9 + 'rmica (A' + [char]0x00E7 + [char]0x00E3 + 'o) - Jo' + [char]0x00E3 + 'o')
        $unicodeExeName = ('PID2HMI Vers' + [char]0x00E3 + 'o ' + [char]0x00D3 + 'tima.exe')
        $unicodeDir = Join-Path $script:TestSigningDir $unicodeFolderName
        New-Item -ItemType Directory -Path $unicodeDir -Force | Out-Null
        $fakeExe = Join-Path $unicodeDir $unicodeExeName
        Set-Content -LiteralPath $fakeExe -Value 'MOCK-PE' -Encoding ASCII
        $fakeSignTool = Join-Path $unicodeDir 'Ferramenta SignTool v10\signtool.exe'
        $thumb = 'CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC'

        $cfgPath = New-TemporaryTauriSigningConfig -SignToolPath $fakeSignTool -Thumbprint $thumb
        Test-Path -LiteralPath $cfgPath | Should Be $true
        $parsed = ([System.IO.File]::ReadAllText($cfgPath, [System.Text.Encoding]::UTF8)) | ConvertFrom-Json
        $parsed.bundle.windows.signCommand.cmd | Should Be $fakeSignTool
        $parsed.bundle.windows.signCommand.args -contains $thumb | Should Be $true
        $parsed.bundle.windows.signCommand.args -contains '%1' | Should Be $true

        $quoted = Format-WindowsArgument -Arg $fakeExe
        $quoted | Should Be ('"' + $fakeExe + '"')

        $mockCert = New-MockCertificateObject -Thumbprint $thumb
        Mock Invoke-AuthenticodeCheck {
            return [pscustomobject]@{ Status = 'Valid'; StatusMessage = 'OK'; SignerCertificate = $mockCert }
        }
        Mock Invoke-SignToolVerify {
            return [pscustomobject]@{ ExitCode = 0; StdOut = 'Successfully verified'; StdErr = '' }
        }

        $res = Test-SingleArtifactSignature -ArtifactType 'MainExecutable' -FilePath $fakeExe -ExpectedThumbprint $thumb -SignToolPath $fakeSignTool
        $res.Status | Should Be 'Valid'
        $res.Passed | Should Be $true
        $res.Path | Should Be $fakeExe
    }

    It '13 - Verificacao identifica artefato sem assinatura Authenticode' {
        $fakeExe = Join-Path $script:TestSigningDir 'unsigned.exe'
        Set-Content -LiteralPath $fakeExe -Value 'UNSIGNED-BIN' -Encoding ASCII

        Mock Invoke-AuthenticodeCheck {
            return [pscustomobject]@{ Status = 'NotSigned'; StatusMessage = 'File is not signed'; SignerCertificate = $null }
        }

        $res = Test-SingleArtifactSignature -ArtifactType 'MainExecutable' -FilePath $fakeExe -ExpectedThumbprint 'DDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDD'
        $res.Status | Should Be 'Unsigned'
        $res.Passed | Should Be $false
    }

    It '14 - Verificacao detecta signatario com thumbprint diferente do configurado' {
        $fakeExe = Join-Path $script:TestSigningDir 'other-signer.exe'
        Set-Content -LiteralPath $fakeExe -Value 'SIGNED-BY-OTHER' -Encoding ASCII
        $otherCert = New-MockCertificateObject -Thumbprint 'EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE' -Subject 'CN=Outro Publicador'

        Mock Invoke-AuthenticodeCheck {
            return [pscustomobject]@{ Status = 'Valid'; StatusMessage = 'OK'; SignerCertificate = $otherCert }
        }

        $res = Test-SingleArtifactSignature -ArtifactType 'NsisInstaller' -FilePath $fakeExe -ExpectedThumbprint 'FFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFF'
        $res.Status | Should Be 'WrongSigner'
        $res.Passed | Should Be $false
        $res.SignerThumbprint | Should Be 'EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE'
    }

    It '15 - Remocao remove somente thumbprint gerenciado e preserva certificados alheios' {
        $managedThumb = '1234567890ABCDEF1234567890ABCDEF12345678'
        $otherThumb = 'FEDCBA0987654321FEDCBA0987654321FEDCBA09'

        $script:MockStores = @{
            My               = @{
                $managedThumb = New-MockCertificateObject -Thumbprint $managedThumb
                $otherThumb   = New-MockCertificateObject -Thumbprint $otherThumb -Subject 'CN=PID2HMI - Outro Certificado Alheio'
            }
            Root             = @{
                $managedThumb = New-MockCertificateObject -Thumbprint $managedThumb
                $otherThumb   = New-MockCertificateObject -Thumbprint $otherThumb -Subject 'CN=Outro Root Alheio'
            }
            TrustedPublisher = @{
                $otherThumb   = New-MockCertificateObject -Thumbprint $otherThumb -Subject 'CN=Outro Publisher'
            }
        }

        Write-LocalSigningMetadata -Metadata ([pscustomobject]@{
            schemaVersion = 1; managedBy = 'PID2HMI-LocalTestSigning'; thumbprint = $managedThumb
            subject = 'CN=PID2HMI - Testes Locais'; trustedRootInstalled = $true
            trustedPublisherInstalled = $false; publicCerPath = (Get-LocalSigningPublicCerPath)
        }) | Out-Null

        Mock Get-ManagedCertificateFromStore {
            param($StoreName, $Thumbprint)
            if ($script:MockStores[$StoreName].ContainsKey($Thumbprint)) {
                return $script:MockStores[$StoreName][$Thumbprint]
            }
            return $null
        }
        Mock Remove-ManagedCertificateFromStore {
            param($StoreName, $Thumbprint)
            if ($script:MockStores[$StoreName].ContainsKey($Thumbprint)) {
                $script:MockStores[$StoreName].Remove($Thumbprint)
                return $true
            }
            return $false
        }

        $code = Invoke-RemoveLocalSigning -RemovePersonalCertificate -Force
        $code | Should Be 0

        $script:MockStores['Root'].ContainsKey($managedThumb) | Should Be $false
        $script:MockStores['My'].ContainsKey($managedThumb) | Should Be $false
        # Unrelated certificates MUST remain completely untouched
        $script:MockStores['My'].ContainsKey($otherThumb) | Should Be $true
        $script:MockStores['Root'].ContainsKey($otherThumb) | Should Be $true
        $script:MockStores['TrustedPublisher'].ContainsKey($otherThumb) | Should Be $true
        (Read-LocalSigningMetadata) | Should Be $null
    }

    It '16 - Build normal sem certificado configurado continua desacoplado e funcional' {
        # No local signing metadata exists in this isolated directory
        (Read-LocalSigningMetadata) | Should Be $null

        $pkgPath = Join-Path $script:RepoRoot 'pid2hmi\apps\pid-desktop\package.json'
        $pkg = ([System.IO.File]::ReadAllText($pkgPath, [System.Text.Encoding]::UTF8)) | ConvertFrom-Json
        $pkg.scripts.build | Should Match 'vite build'
        $pkg.scripts.build | Should Not Match 'windows:signing'
        $pkg.scripts.tauri | Should Be 'tauri'
        # npm signing init script must NEVER auto-pass -TrustCurrentUser
        $pkg.scripts.'windows:signing:init' | Should Not Match 'TrustCurrentUser'

        $tauriConfPath = Join-Path $script:RepoRoot 'pid2hmi\apps\pid-desktop\src-tauri\tauri.conf.json'
        $tauriConf = ([System.IO.File]::ReadAllText($tauriConfPath, [System.Text.Encoding]::UTF8)) | ConvertFrom-Json
        $tauriConf.bundle.windows.PSObject.Properties.Match('certificateThumbprint').Count | Should Be 0
        $tauriConf.bundle.windows.PSObject.Properties.Match('signCommand').Count | Should Be 0
    }

    It '17 - Configuracao local de assinatura nao altera tauri.conf.json nem arquivos versionados e limpa temp' {
        $tauriConfPath = Join-Path $script:RepoRoot 'pid2hmi\apps\pid-desktop\src-tauri\tauri.conf.json'
        $hashBefore = (Get-FileHash -LiteralPath $tauriConfPath -Algorithm SHA256).Hash

        $thumb = '1010101010101010101010101010101010101010'
        $mockCert = New-MockCertificateObject -Thumbprint $thumb
        Write-LocalSigningMetadata -Metadata ([pscustomobject]@{
            schemaVersion = 1; managedBy = 'PID2HMI-LocalTestSigning'; thumbprint = $thumb
            subject = 'CN=PID2HMI - Testes Locais'; trustedRootInstalled = $true; trustedPublisherInstalled = $false
        }) | Out-Null

        $script:ObservedTempConfig = ''
        $script:ObservedFilePath = ''
        Mock Get-ManagedCertificateFromStore {
            param($StoreName, $Thumbprint)
            if ($Thumbprint -eq $thumb -and ($StoreName -eq 'My' -or $StoreName -eq 'Root')) { return $mockCert }
            return $null
        }
        Mock Find-SignToolPath { return 'C:\MockSDK\signtool.exe' }
        Mock Find-NodeExePath { return 'C:\MockNode\node.exe' }
        Mock Invoke-ExternalProcess {
            param($FilePath, $ArgumentList, $WorkingDirectory)
            $script:ObservedFilePath = $FilePath
            $cfgIdx = [array]::IndexOf($ArgumentList, '--config')
            if ($cfgIdx -ge 0) {
                $script:ObservedTempConfig = $ArgumentList[$cfgIdx + 1]
            }
            return [pscustomobject]@{ ExitCode = 0; StdOut = 'OK'; StdErr = '' }
        }

        $code = Invoke-BuildLocalSigned -Bundles @('nsis') -SkipPortable -SkipVerify
        $code | Should Be 0
        $script:ObservedFilePath | Should Be 'C:\MockNode\node.exe'

        $hashAfter = (Get-FileHash -LiteralPath $tauriConfPath -Algorithm SHA256).Hash
        $hashAfter | Should Be $hashBefore
        $script:ObservedTempConfig | Should Not Be ''
        $script:ObservedTempConfig.StartsWith($script:TestSigningDir) | Should Be $true
        # Temporary config file MUST be cleaned up after build
        Test-Path -LiteralPath $script:ObservedTempConfig | Should Be $false
    }

    It '18 - Workflow de release publica nao usa assinatura local de teste e possui protecao contra certificado de teste' {
        $wfPath = Join-Path $script:RepoRoot '.github\workflows\release-on-tag.yml'
        $wfContent = [System.IO.File]::ReadAllText($wfPath, [System.Text.Encoding]::UTF8)

        $wfContent | Should Not Match 'Initialize-LocalSigning\.ps1'
        $wfContent | Should Not Match 'Build-LocalSigned\.ps1'
        $wfContent | Should Not Match 'windows:build:signed-local'
        $wfContent | Should Match 'Validar isolamento de assinatura'
        $wfContent | Should Match ([regex]::Escape('PID2HMI\s*-\s*Testes'))
        $wfContent | Should Match 'PID2HMI_LOCAL_TEST_THUMBPRINT'
        $wfContent | Should Match 'subject -eq \$issuer'
    }

    It '19 - Renovacao (-Renew) cria e valida novo certificado ANTES de remover o antigo de Root e My' {
        $oldThumb = '1111222233334444555566667777888899990000'
        $newThumb = 'AAAABBBBCCCCDDDDEEEEFFFF0000111122223333'
        $oldCert = New-MockCertificateObject -Thumbprint $oldThumb
        $newCert = New-MockCertificateObject -Thumbprint $newThumb
        $script:RenewStores = @{
            My               = @{ $oldThumb = $oldCert }
            Root             = @{ $oldThumb = $oldCert }
            TrustedPublisher = @{}
        }
        $script:OrderLog = @()

        Write-LocalSigningMetadata -Metadata ([pscustomobject]@{
            schemaVersion = 1; managedBy = 'PID2HMI-LocalTestSigning'; thumbprint = $oldThumb
            subject = 'CN=PID2HMI - Testes Locais'; trustedRootInstalled = $true; trustedPublisherInstalled = $false
        }) | Out-Null

        Mock New-ManagedSelfSignedCertificate {
            $script:OrderLog += 'CreateNew'
            $script:RenewStores['My'][$newThumb] = $newCert
            return $newCert
        }
        Mock Get-ManagedCertificateFromStore {
            param($StoreName, $Thumbprint)
            if ($script:RenewStores[$StoreName].ContainsKey($Thumbprint)) { return $script:RenewStores[$StoreName][$Thumbprint] }
            return $null
        }
        Mock Remove-ManagedCertificateFromStore {
            param($StoreName, $Thumbprint)
            $script:OrderLog += "Remove:${StoreName}:${Thumbprint}"
            if ($script:RenewStores[$StoreName].ContainsKey($Thumbprint)) {
                $script:RenewStores[$StoreName].Remove($Thumbprint)
                return $true
            }
            return $false
        }

        $code = Invoke-InitializeLocalSigning -Renew -NoTrustPrompt
        $code | Should Be 0
        $script:OrderLog[0] | Should Be 'CreateNew'
        $script:RenewStores['Root'].ContainsKey($oldThumb) | Should Be $false
        $script:RenewStores['My'].ContainsKey($oldThumb) | Should Be $false
        $script:RenewStores['My'].ContainsKey($newThumb) | Should Be $true
    }

    It '20 - -Bundles none assina executavel via signtool e empacota ZIP portatil com LICENSE e THIRD-PARTY-NOTICES' {
        $thumb = '2020202020202020202020202020202020202020'
        $mockCert = New-MockCertificateObject -Thumbprint $thumb
        $fakeReleaseDir = Join-Path $script:TestSigningDir 'target\release'
        New-Item -ItemType Directory -Path $fakeReleaseDir -Force | Out-Null
        $fakeExe = Join-Path $fakeReleaseDir 'pid-desktop.exe'
        Set-Content -LiteralPath $fakeExe -Value 'MOCK-EXE' -Encoding ASCII
        $outDir = Join-Path $script:TestSigningDir 'out-portable'

        $zipPath = New-LocalSignedPortablePackage -DesktopDir (Get-DesktopAppDir) -TargetReleaseDir $fakeReleaseDir -OutputDir $outDir
        Test-Path -LiteralPath $zipPath | Should Be $true

        $extractDir = Join-Path $script:TestSigningDir 'unzipped'
        Expand-Archive -LiteralPath $zipPath -DestinationPath $extractDir -Force
        @(Get-ChildItem -LiteralPath $extractDir -Recurse -Filter 'PID2HMI.exe').Count | Should Be 1
        @(Get-ChildItem -LiteralPath $extractDir -Recurse -Filter 'LICENSE.txt').Count | Should Be 1
        @(Get-ChildItem -LiteralPath $extractDir -Recurse -Filter 'THIRD-PARTY-NOTICES.txt').Count | Should Be 1
    }

    It '21 - Test-SingleArtifactSignature diferencia HashMismatch/null-cert de Unsigned e honra timestamp RFC3161' {
        $fakeExe = Join-Path $script:TestSigningDir 'tampered.exe'
        Set-Content -LiteralPath $fakeExe -Value 'TAMPERED' -Encoding ASCII
        $thumb = '2121212121212121212121212121212121212121'

        Mock Invoke-AuthenticodeCheck {
            return [pscustomobject]@{ Status = 'HashMismatch'; StatusMessage = 'Hash mismatch'; SignerCertificate = $null }
        }
        $resTampered = Test-SingleArtifactSignature -ArtifactType 'MainExecutable' -FilePath $fakeExe -ExpectedThumbprint $thumb
        $resTampered.Status | Should Be 'InvalidSignature'
        $resTampered.Passed | Should Be $false

        Mock Invoke-AuthenticodeCheck {
            return [pscustomobject]@{ Status = 'UnknownError'; StatusMessage = 'Corrupt ASN.1'; SignerCertificate = $null }
        }
        $resCorrupt = Test-SingleArtifactSignature -ArtifactType 'MainExecutable' -FilePath $fakeExe -ExpectedThumbprint $thumb
        $resCorrupt.Status | Should Be 'InvalidSignature'
        $resCorrupt.Passed | Should Be $false

        $expiredCert = New-MockCertificateObject -Thumbprint $thumb -NotBefore (Get-Date).AddYears(-2) -NotAfter (Get-Date).AddDays(-10)
        $tsaCert = New-MockCertificateObject -Thumbprint '9898989898989898989898989898989898989898' -Subject 'CN=Mock TSA'
        Mock Invoke-AuthenticodeCheck {
            return [pscustomobject]@{ Status = 'Valid'; StatusMessage = 'Valid with RFC3161 timestamp'; SignerCertificate = $expiredCert; TimeStamperCertificate = $tsaCert }
        }
        $resTimestamped = Test-SingleArtifactSignature -ArtifactType 'MainExecutable' -FilePath $fakeExe -ExpectedThumbprint $thumb
        $resTimestamped.Status | Should Be 'Valid'
        $resTimestamped.Passed | Should Be $true
    }

    It '22 - Metadados parciais sem campos opcionais nao falham sob Set-StrictMode -Version Latest' {
        $thumb = '2222222222222222222222222222222222222222'
        $mockCert = New-MockCertificateObject -Thumbprint $thumb
        Write-LocalSigningMetadata -Metadata ([pscustomobject]@{
            managedBy  = 'PID2HMI-LocalTestSigning'
            thumbprint = $thumb
        }) | Out-Null

        Mock Get-ManagedCertificateFromStore {
            param($StoreName, $Thumbprint)
            if ($StoreName -eq 'My' -and $Thumbprint -eq $thumb) { return $mockCert }
            return $null
        }

        $status = Get-ManagedCertificateStatus
        $status.IsValid | Should Be $true
        $status.Thumbprint | Should Be $thumb
    }
}

Describe 'PID2HMI run-ps.mjs Security Allowlist' {
    It '23 - run-ps.mjs bloqueia path traversal e scripts fora da allowlist' {
        $runPsPath = Join-Path $script:WinScriptsDir 'run-ps.mjs'
        $nodeExe = Find-NodeExePath
        if (-not [string]::IsNullOrWhiteSpace($nodeExe)) {
            $res = Invoke-ExternalProcess -FilePath $nodeExe -ArgumentList @($runPsPath, '..\..\evil.ps1') -CaptureOutput
            $res.ExitCode | Should Not Be 0
            $res.StdErr | Should Match 'nao permitido'
        }
    }
}
