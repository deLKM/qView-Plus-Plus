param(
    [string]$Toolchain = '',
    [string]$IsccPath = '',
    [switch]$SkipBuild
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$repoRoot = Split-Path -Parent $PSScriptRoot
$cargoArguments = @()
if ($Toolchain) { $cargoArguments += "+$Toolchain" }
Push-Location (Join-Path $repoRoot 'rust')
try {
    if (-not $SkipBuild) {
        & cargo @cargoArguments build --locked --release -p qview-desktop
        if ($LASTEXITCODE -ne 0) { throw 'Cargo release build failed' }
    }
    $metadata = & cargo @cargoArguments metadata --locked --format-version 1
    if ($LASTEXITCODE -ne 0) { throw 'Cargo metadata failed' }
    $metadataObject = $metadata | ConvertFrom-Json
    $workspace = $metadataObject.packages | Where-Object name -EQ 'qview-desktop'
    $version = $workspace.version
    $binaryPath = Join-Path $metadataObject.target_directory 'release/qview-plus-plus.exe'
    $artifacts = Join-Path $repoRoot 'artifacts'
    New-Item -ItemType Directory -Path $artifacts -Force | Out-Null
    $metadata | & python (Join-Path $repoRoot 'scripts/third-party-notices.py') (Join-Path $artifacts 'THIRD-PARTY-NOTICES.txt')
    if ($LASTEXITCODE -ne 0) { throw 'Dependency notice generation failed' }
    if (-not $IsccPath) {
        $candidates = @(
            (Join-Path $repoRoot 'rust/target/tools/inno/ISCC.exe'),
            "$env:ProgramFiles\Inno Setup 7\ISCC.exe",
            "$env:ProgramFiles\Inno Setup 6\ISCC.exe",
            "${env:ProgramFiles(x86)}\Inno Setup 7\ISCC.exe",
            "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
            "$env:LOCALAPPDATA\Programs\Inno Setup 7\ISCC.exe",
            "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
        )
        $IsccPath = $candidates | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
        if (-not $IsccPath) { $IsccPath = (Get-Command ISCC.exe -ErrorAction SilentlyContinue).Source }
    }
    if (-not $IsccPath) { throw 'Install Inno Setup 6 or 7, or pass -IsccPath.' }
    & $IsccPath "/DAppVersion=$version" "/DAppBinary=$binaryPath" (Join-Path $repoRoot 'packaging/windows/qview-plus-plus.iss')
    if ($LASTEXITCODE -ne 0) { throw 'Installer compilation failed' }
    $portable = Join-Path $artifacts "qView-Plus-Plus-$version-windows-x64-portable.zip"
    Compress-Archive -Path @(
        $binaryPath,
        (Join-Path $repoRoot 'assets/qview.ico'),
        (Join-Path $repoRoot 'LICENSE'),
        (Join-Path $repoRoot 'NOTICE'),
        (Join-Path $repoRoot 'docs/WINDOWS_INSTALL.md'),
        (Join-Path $artifacts 'THIRD-PARTY-NOTICES.txt')
    ) -DestinationPath $portable -Force
    Get-ChildItem -LiteralPath $artifacts -File | Where-Object Extension -In '.exe','.zip' | ForEach-Object {
        $hash = (Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
        "$hash  $($_.Name)"
    } | Set-Content -LiteralPath (Join-Path $artifacts 'SHA256SUMS.txt') -Encoding utf8
    Write-Output "Windows packages: $artifacts"
} finally { Pop-Location }
