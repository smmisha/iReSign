[CmdletBinding()]
param(
    [string]$Version = '',
    [string]$PackageName = 'socialmediamisha.iReSign',
    [string]$Publisher = 'CN=D800CEBB-A019-4986-94AF-D4063AC04D7A',
    [string]$PublisherDisplayName = 'socialmediamisha',
    [string]$ExePath = '',
    [string]$OutputMsix = '',
    [string]$CertThumbprint = '',
    [switch]$Rebuild,
    [switch]$RegenerateAssets,
    [switch]$SelfSign
)

$ErrorActionPreference = 'Stop'
$repoRoot = Split-Path -Parent $PSScriptRoot
$appRoot = Join-Path $repoRoot 'app'
$tauriRoot = Join-Path $appRoot 'src-tauri'
$msixTemplateDir = Join-Path $appRoot 'msix'
$assetsDir = Join-Path $msixTemplateDir 'Assets'
$manifestTemplatePath = Join-Path $msixTemplateDir 'AppxManifest.template.xml'

function Find-WindowsSdkTool {
    param([Parameter(Mandatory)][string]$ToolName)

    $kitsBinRoot = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\bin'
    if (!(Test-Path -LiteralPath $kitsBinRoot)) {
        throw "Windows 10/11 SDK not found at '$kitsBinRoot'. Install Windows 10/11 SDK before building MSIX."
    }

    $candidates = Get-ChildItem -LiteralPath $kitsBinRoot -Directory -ErrorAction SilentlyContinue |
        Where-Object { $_.Name -match '^\d+\.\d+\.\d+\.\d+$' } |
        Sort-Object { [version]$_.Name } -Descending

    foreach ($dir in $candidates) {
        $toolPath = Join-Path $dir.FullName "x64\$ToolName"
        if (Test-Path -LiteralPath $toolPath) {
            return $toolPath
        }
    }

    throw "Windows SDK tool '$ToolName' (x64) was not found under '$kitsBinRoot'."
}

function Resolve-MsixVersion {
    param([string]$RequestedVersion)

    if ([string]::IsNullOrWhiteSpace($RequestedVersion)) {
        $tauriConf = Get-Content -LiteralPath (Join-Path $tauriRoot 'tauri.conf.json') -Raw | ConvertFrom-Json
        $raw = [string]$tauriConf.version
    } else {
        $raw = $RequestedVersion.Trim()
    }

    if ($raw -match '^\d+\.\d+\.\d+$') {
        return "$raw.0"
    }
    if ($raw -match '^\d+\.\d+\.\d+\.\d+$') {
        return $raw
    }
    throw "Invalid MSIX version '$raw'. Expected Major.Minor.Build or Major.Minor.Build.Revision."
}

function Escape-XmlAttribute {
    param([Parameter(Mandatory)][string]$Value)
    return [System.Security.SecurityElement]::Escape($Value)
}

function Resolve-ReleaseExecutable {
    param(
        [string]$ExplicitExePath,
        [switch]$ForceRebuild
    )

    if (![string]::IsNullOrWhiteSpace($ExplicitExePath)) {
        if ($ExplicitExePath -match '[\\/]target[\\/]debug[\\/]') {
            throw "Refusing to package a debug binary ('$ExplicitExePath'). Build and pass a Release binary."
        }
        $resolved = (Resolve-Path -LiteralPath $ExplicitExePath).Path
        if (!(Test-Path -LiteralPath $resolved)) {
            throw "Release binary not found at '$ExplicitExePath'."
        }
        return $resolved
    }

    $candidates = @()
    if (![string]::IsNullOrWhiteSpace($env:CARGO_TARGET_DIR)) {
        $candidates += (Join-Path $env:CARGO_TARGET_DIR 'release\iresign.exe')
    }
    $candidates += (Join-Path $tauriRoot 'target\release\iresign.exe')

    if ($ForceRebuild -or -not ($candidates | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1)) {
        $buildScript = Join-Path $PSScriptRoot 'build.ps1'
        Write-Host 'Building Release iReSign binary...'
        & $buildScript
        if ($LASTEXITCODE) {
            throw 'Release build failed.'
        }
    }

    foreach ($candidate in $candidates) {
        if (Test-Path -LiteralPath $candidate) {
            return (Resolve-Path -LiteralPath $candidate).Path
        }
    }

    throw 'Release executable iresign.exe could not be located after build.'
}

$msixVersion = Resolve-MsixVersion -RequestedVersion $Version

if ($RegenerateAssets -or !(Test-Path -LiteralPath (Join-Path $assetsDir 'Square150x150Logo.png'))) {
    & (Join-Path $PSScriptRoot 'generate-msix-assets.ps1') -OutputDir $assetsDir
}

if (!(Test-Path -LiteralPath $manifestTemplatePath)) {
    throw "Missing MSIX manifest template: '$manifestTemplatePath'."
}

$releaseExe = Resolve-ReleaseExecutable -ExplicitExePath $ExePath -ForceRebuild:$Rebuild
$makeAppx = Find-WindowsSdkTool -ToolName 'makeappx.exe'
$makePri = Find-WindowsSdkTool -ToolName 'makepri.exe'

if ([string]::IsNullOrWhiteSpace($OutputMsix)) {
    $OutputMsix = Join-Path $repoRoot "dist-msix\iReSign_${msixVersion}_x64.msix"
}
$outputDir = Split-Path -Parent $OutputMsix
New-Item -ItemType Directory -Force -Path $outputDir | Out-Null

$stageRoot = Join-Path ([System.IO.Path]::GetTempPath()) ("iresign-msix-" + [System.Guid]::NewGuid().ToString('N'))
$stageDir = Join-Path $stageRoot 'package'
$priConfigPath = Join-Path $stageRoot 'priconfig.xml'

try {
    New-Item -ItemType Directory -Force -Path (Join-Path $stageDir 'app') | Out-Null
    New-Item -ItemType Directory -Force -Path (Join-Path $stageDir 'Assets') | Out-Null

    Copy-Item -LiteralPath $releaseExe -Destination (Join-Path $stageDir 'app\iReSign.exe') -Force
    Copy-Item -Path (Join-Path $assetsDir '*.png') -Destination (Join-Path $stageDir 'Assets') -Force

    $manifestContent = Get-Content -LiteralPath $manifestTemplatePath -Raw -Encoding UTF8
    $manifestContent = $manifestContent.Replace('__PACKAGE_NAME__', (Escape-XmlAttribute $PackageName))
    $manifestContent = $manifestContent.Replace('__PUBLISHER__', (Escape-XmlAttribute $Publisher))
    $manifestContent = $manifestContent.Replace('__PUBLISHER_DISPLAY_NAME__', (Escape-XmlAttribute $PublisherDisplayName))
    $manifestContent = $manifestContent.Replace('__VERSION__', (Escape-XmlAttribute $msixVersion))

    $manifestPath = Join-Path $stageDir 'AppxManifest.xml'
    $utf8NoBom = New-Object System.Text.UTF8Encoding($false)
    [System.IO.File]::WriteAllText($manifestPath, $manifestContent, $utf8NoBom)

    # Validate XML parses cleanly before invoking Windows SDK tools
    [void]([xml](Get-Content -LiteralPath $manifestPath -Raw -Encoding UTF8))

    & $makePri createconfig /cf $priConfigPath /dq en-US /pv 10.0.0 /o | Out-Null
    if ($LASTEXITCODE) {
        throw "makepri createconfig failed with exit code $LASTEXITCODE."
    }

    # Remove packaging section so makepri builds a single resources.pri inside the MSIX
    [xml]$priXml = Get-Content -LiteralPath $priConfigPath -Raw -Encoding UTF8
    $packagingNode = $priXml.SelectSingleNode('/resources/packaging')
    if ($null -ne $packagingNode) {
        [void]$packagingNode.ParentNode.RemoveChild($packagingNode)
        $priXml.Save($priConfigPath)
    }

    & $makePri new /pr $stageDir /cf $priConfigPath /mn $manifestPath /of (Join-Path $stageDir 'resources.pri') /o
    if ($LASTEXITCODE) {
        throw "makepri new failed with exit code $LASTEXITCODE."
    }

    if (Test-Path -LiteralPath $OutputMsix) {
        Remove-Item -LiteralPath $OutputMsix -Force
    }

    & $makeAppx pack /o /d $stageDir /p $OutputMsix
    if ($LASTEXITCODE) {
        throw "makeappx pack failed with exit code $LASTEXITCODE."
    }

    $signingStatus = 'unsigned (ready for Partner Center Store certification re-signing)'
    if (![string]::IsNullOrWhiteSpace($CertThumbprint) -or $SelfSign) {
        $signTool = Find-WindowsSdkTool -ToolName 'signtool.exe'
        if ($SelfSign -and [string]::IsNullOrWhiteSpace($CertThumbprint)) {
            $cert = Get-ChildItem Cert:\CurrentUser\My |
                Where-Object { $_.Subject -eq $Publisher -and $_.NotAfter -gt (Get-Date).AddDays(1) } |
                Sort-Object NotAfter -Descending |
                Select-Object -First 1
            if ($null -eq $cert) {
                $cert = New-SelfSignedCertificate `
                    -Type Custom `
                    -Subject $Publisher `
                    -KeyUsage DigitalSignature `
                    -FriendlyName 'iReSign Dev MSIX Test' `
                    -CertStoreLocation 'Cert:\CurrentUser\My' `
                    -TextExtension @('2.5.29.37={text}1.3.6.1.5.5.7.3.3', '2.5.29.19={text}')
            }
            $CertThumbprint = $cert.Thumbprint
        }
        & $signTool sign /fd SHA256 /sha1 $CertThumbprint $OutputMsix
        if ($LASTEXITCODE) {
            throw "signtool sign failed with exit code $LASTEXITCODE."
        }
        $signingStatus = "signed ($CertThumbprint)"
    }

    $hash = (Get-FileHash -LiteralPath $OutputMsix -Algorithm SHA256).Hash
    $sizeMb = [Math]::Round((Get-Item -LiteralPath $OutputMsix).Length / 1MB, 2)
    Write-Host ''
    Write-Host "MSIX built successfully: $OutputMsix ($sizeMb MB)"
    Write-Host "Identity : Name=$PackageName Publisher=$Publisher Version=$msixVersion"
    Write-Host "Binary   : $releaseExe"
    Write-Host "Signing  : $signingStatus"
    Write-Host "SHA256   : $hash"
} finally {
    if (Test-Path -LiteralPath $stageRoot) {
        Remove-Item -LiteralPath $stageRoot -Recurse -Force -ErrorAction SilentlyContinue
    }
}
