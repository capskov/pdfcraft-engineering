<#
.SYNOPSIS
  Package PDFCraft Engineering for Windows x64, without an installer or updater.
.DESCRIPTION
  From a Visual Studio developer PowerShell with the MSVC x64 tools and Windows SDK
  available, run this script with Rust 1.95 or the supported repository toolchain.
  Uses the pinned manifest and prepares OCR resources through the upstream checksum verifier.
  No keys, signing services, file associations, profiles, or sample PDFs are used.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory)] [ValidatePattern('^[0-9]+\.[0-9]+\.[0-9]+(?:-[0-9A-Za-z.-]+)?$')] [string] $Version,
    [string] $OutputDirectory,
    [switch] $SkipBuild,
    [string] $BuildDirectory,
    [switch] $SharedCrt
)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../..')).Path
$target = 'x86_64-pc-windows-msvc'
if ($BuildDirectory -and -not $SkipBuild) { throw '-BuildDirectory requires -SkipBuild.' }
if ($SkipBuild -and -not $BuildDirectory) { throw '-SkipBuild requires -BuildDirectory.' }
$versionBase = $Version.Split('-')[0]
$folder = "PDFCraft-Engineering-$Version-windows-x64"
if (-not $OutputDirectory) { $OutputDirectory = Join-Path $root 'dist/engineering' }
$out = (New-Item -ItemType Directory -Force -Path $OutputDirectory).FullName
$zip = Join-Path $out "$folder.zip"
$sum = "$zip.sha256"
if ((Test-Path -LiteralPath $zip) -or (Test-Path -LiteralPath $sum)) { throw "Output already exists for $Version. Use an empty output directory." }

function Invoke-Cargo([string[]] $CargoArgs) {
    & cargo @CargoArgs
    if ($LASTEXITCODE -ne 0) { throw "Cargo failed with exit code $LASTEXITCODE." }
}

function Assert-Pe([string] $Path, [int] $Subsystem) {
    $bytes = [IO.File]::ReadAllBytes($Path)
    if ($bytes.Length -lt 64 -or [BitConverter]::ToUInt16($bytes, 0) -ne 0x5A4D) { throw "Invalid executable: $Path" }
    $pe = [BitConverter]::ToInt32($bytes, 0x3C)
    if ($pe -lt 64 -or $pe -gt $bytes.Length - 94 -or
        [BitConverter]::ToUInt32($bytes, $pe) -ne 0x4550 -or
        [BitConverter]::ToUInt16($bytes, $pe + 4) -ne 0x8664 -or
        [BitConverter]::ToUInt16($bytes, $pe + 0x5C) -ne $Subsystem) {
        throw "Not the expected Windows x64 executable: $Path"
    }
    $metadata = [Diagnostics.FileVersionInfo]::GetVersionInfo($Path)
    if ($metadata.ProductName -ne 'PDFCraft Engineering') { throw "Not an Engineering build: $Path" }
}

# Set build settings in this process only and restore the caller's environment.
$flags = 'CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS'
$buildVars = @($flags, 'PDFCRAFT_REQUIRE_WINRES', 'PDFCRAFT_BUILD_CHANNEL', 'PDFCRAFT_BUILD_SHA', 'PDFCRAFT_BUILD_LABEL')
$prior = @{}
foreach ($key in $buildVars) { $prior[$key] = [Environment]::GetEnvironmentVariable($key, 'Process') }
$work = Join-Path $out ('.stage-' + [Guid]::NewGuid().ToString('N'))
$payload = Join-Path $work $folder
$buildRoot = if ($BuildDirectory) { (Resolve-Path -LiteralPath $BuildDirectory).Path }
Push-Location -LiteralPath $root
try {
    if (-not $SkipBuild) {
        if (-not $SharedCrt) {
            [Environment]::SetEnvironmentVariable($flags, (($prior[$flags] + ' -C target-feature=+crt-static').Trim()), 'Process')
        }
        $env:PDFCRAFT_REQUIRE_WINRES = '1'
        $env:PDFCRAFT_BUILD_CHANNEL = 'stable'
        $env:PDFCRAFT_BUILD_LABEL = if ($Version -match '-') { ($Version -split '-',2)[1] } else { 'engineering' }
        $commit = & git rev-parse --verify HEAD
        if ($LASTEXITCODE -ne 0 -or $commit -notmatch '^[0-9a-f]{40}$') { throw 'Cannot read build commit.' }
        $env:PDFCRAFT_BUILD_SHA = $commit
        Invoke-Cargo @('build', '--release', '--locked', '-p', 'pdfcraft', '-p', 'pdfcraft-cli', '--target', $target)
        $targetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $root 'target' }
        $buildRoot = Join-Path $targetDir "$target/release"
    }
    $gui = Join-Path $buildRoot 'pdfcraft.exe'
    $cli = Join-Path $buildRoot 'pdfcraft-cli.exe'
    Assert-Pe $gui 2
    Assert-Pe $cli 3
    $cliOutput = @(& $cli --version)
    $cliVersion = if ($cliOutput.Count -gt 0) { [string]$cliOutput[0] } else { "" }
    if ($LASTEXITCODE -ne 0 -or $cliVersion -notmatch ('^pdfcraft-cli ' + [Regex]::Escape($versionBase) + '(?: |$)')) {
        throw "CLI failed to run or has a version different from $versionBase."
    }

    New-Item -ItemType Directory -Path $payload -Force | Out-Null
    Copy-Item -LiteralPath $gui -Destination (Join-Path $payload 'PDFCraft-Engineering.exe')
    Copy-Item -LiteralPath $cli -Destination $payload
    Copy-Item -LiteralPath (Join-Path $root 'packaging/windows/portable.txt') -Destination $payload
    Copy-Item -LiteralPath (Join-Path $root 'docs/engineering/WINDOWS-PORTABLE.md') -Destination (Join-Path $payload 'README.md')

    # Copy individual text notices from the checkout, not any arbitrary folder containing user files.
    $notices = @(
        'LICENSE-MIT', 'LICENSE-APACHE', 'NOTICE', 'ATTRIBUTION.md',
        'assets/app-icon/engineering-license.txt', 'assets/app-icon/LICENSE-document.txt',
        'assets/icons/LICENSE-lucide.txt', 'assets/icons/LICENSE-freehand-highlighter.txt',
        'assets/fonts/OFL-Inter.txt', 'assets/fonts/OFL-JetBrainsMono.txt', 'assets/fonts/OFL-DancingScript.txt',
        'vendor/edit-session/LICENSE-MIT', 'vendor/edit-session/LICENSE-APACHE'
    )
    $notices += @(git ls-files -- 'licenses/' 'docs/brand/LICENSE-brand.txt')
    if ($LASTEXITCODE -ne 0) { throw 'Cannot enumerate tracked license files.' }
    foreach ($relative in $notices) {
        $to = Join-Path $payload $relative
        New-Item -ItemType Directory -Force -Path (Split-Path -Parent $to) | Out-Null
        Copy-Item -LiteralPath (Join-Path $root $relative) -Destination $to
    }
    if ($env:CRAFT_FONTS_DIR) {
        . (Join-Path $root 'packaging/windows/font-notices.ps1')
        foreach ($notice in @(Get-CraftFontNotices $env:CRAFT_FONTS_DIR $true)) {
            Copy-Item -LiteralPath $notice.FullName -Destination (Join-Path $payload "OFL-$($notice.Directory.Name).txt")
        }
    } elseif (Test-Path -LiteralPath (Join-Path $root '../craft-fonts') -PathType Container) {
        throw 'CRAFT_FONTS_DIR must point to the craft-fonts used in this build so their licences can be included.'
    }

    $models = Join-Path $payload 'models'
    Invoke-Cargo @('run', '--locked', '-p', 'xtask', '--', 'models', $models)
    if (-not (Test-Path -LiteralPath (Join-Path $models 'ATTRIBUTION.txt')) -or
          -not (Get-ChildItem -LiteralPath $models -Filter '*.LICENCE.txt' -File)) {
        throw 'OCR assets or notices are missing.'
    }

    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $temporaryZip = Join-Path $work "$folder.zip"
    [IO.Compression.ZipFile]::CreateFromDirectory($payload, $temporaryZip, [IO.Compression.CompressionLevel]::Optimal, $true)
    Move-Item -LiteralPath $temporaryZip -Destination $zip
    $hash = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash.ToLowerInvariant()
    Set-Content -LiteralPath $sum -Encoding ascii -Value "$hash  $folder.zip"
    Get-Item -LiteralPath $zip, $sum
}
finally {
    Pop-Location
    foreach ($key in $buildVars) { [Environment]::SetEnvironmentVariable($key, $prior[$key], 'Process') }
    if (Test-Path -LiteralPath $work) {
        $resolved = (Resolve-Path -LiteralPath $work).Path
        if ((Split-Path -Parent $resolved) -eq $out -and (Split-Path -Leaf $resolved) -match '^\.stage-[0-9a-f]{32}$') {
            Remove-Item -LiteralPath $resolved -Recurse -Force
        }
    }
}
