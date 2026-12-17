# Copyright (C) 2026 Micah Robertson
# SPDX-License-Identifier: AGPL-3.0-only

<#
.SYNOPSIS
Build a release binary to publish, then confirm it carries no local paths.

.DESCRIPTION
Runs `cargo build --release --locked` with the Cargo home and this checkout
remapped to fixed names. The /Brepro setting in .cargo/config.toml still
applies on Windows, so a different checkout or Cargo home with the same Rust
and MSVC toolchains builds the same bytes.

The script fails if the executable still contains the Cargo home, this
checkout, the target directory or the user profile path. Pass -CheckOnly with
an executable to audit an existing binary without building. Before building
it stops if THIRD-PARTY-NOTICES.txt is missing or out of date.

After the hash it prints the rustc release and, on Windows, the cl.exe file
version and Windows SDK build. Two machines build the same bytes only when all
three match, because the bundled SQLite is C compiled against the SDK.
It then prints the exact build receipt and embedded release notes.
#>
param([string]$CheckOnly)
$ErrorActionPreference = 'Stop'
$windows = [Environment]::OSVersion.Platform -eq 'Win32NT'
$repo = [IO.Path]::GetFullPath((Split-Path -Parent $PSScriptRoot))
$profileDir = [Environment]::GetFolderPath('UserProfile')
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $profileDir '.cargo' }
$cargoHome = [IO.Path]::GetFullPath($cargoHome)

function Assert-NoLocalPaths([string]$exe, [string[]]$paths) {
    $bytes = [IO.File]::ReadAllBytes($exe)
    $text = [Text.Encoding]::GetEncoding(28591).GetString($bytes) + [Text.Encoding]::Unicode.GetString($bytes)
    foreach ($path in $paths) {
        foreach ($form in @($path, $path.Replace('\', '/'))) {
            if ($text.IndexOf($form, [StringComparison]::OrdinalIgnoreCase) -ge 0) {
                [Console]::Error.WriteLine("$exe still contains the local path $form")
                exit 1
            }
        }
    }
}

# The compiler and SDK that Cargo's MSVC detection selects: the developer
# prompt's toolset if one is active, else the newest Visual Studio with the C++
# tools and its default toolset, and the newest SDK with kernel32.lib.
function Get-Toolchain([string]$triple) {
    $parts = @((rustc -V))
    if (-not $windows) { return $parts }
    $cpu = $triple.Split('-')[0]
    $arch = @{ 'x86_64' = 'Hostx64\x64'; 'aarch64' = 'Hostarm64\arm64'; 'i686' = 'Hostx64\x86' }[$cpu]
    $lib = @{ 'x86_64' = 'x64'; 'aarch64' = 'arm64'; 'i686' = 'x86' }[$cpu]
    $tools = $env:VCToolsInstallDir
    if (-not $tools) {
        $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
        if (Test-Path $vswhere) {
            $component = if ($cpu -eq 'aarch64') { 'Microsoft.VisualStudio.Component.VC.Tools.ARM64' } else { 'Microsoft.VisualStudio.Component.VC.Tools.x86.x64' }
            $vs = & $vswhere -latest -products * -requires $component -property installationPath
            $default = Join-Path "$vs" 'VC\Auxiliary\Build\Microsoft.VCToolsVersion.default.txt'
            if ($vs -and (Test-Path $default)) {
                $tools = Join-Path $vs "VC\Tools\MSVC\$((Get-Content $default -TotalCount 1).Trim())"
            }
        }
    }
    $cl = if ($tools -and $arch) { Join-Path $tools "bin\$arch\cl.exe" }
    $parts += if ($cl -and (Test-Path $cl)) { "cl.exe $((Get-Item $cl).VersionInfo.FileVersion)" } else { 'cl.exe not found' }
    $kits = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\Lib'
    $sdk = Get-ChildItem $kits -Directory -ErrorAction SilentlyContinue |
        Where-Object { $_.Name -as [version] -and (Test-Path (Join-Path $_.FullName "um\$lib\kernel32.lib")) } |
        Sort-Object { [version]$_.Name } | Select-Object -Last 1
    if ($sdk) {
        # The folder names only the release. The installed build is in its uninstall entry.
        $base = ([version]$sdk.Name).ToString(3)
        $build = Get-ItemProperty 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\*', 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\*' -ErrorAction SilentlyContinue |
            ForEach-Object { if ("$($_.DisplayName)" -match "^Windows Software Development Kit - Windows ($([regex]::Escape($base))\.\d+)$") { $matches[1] } } |
            Select-Object -First 1
        $parts += "Windows SDK $(if ($build) { $build } else { $sdk.Name })"
    } else {
        $parts += 'Windows SDK not found'
    }
    $parts
}

Push-Location $repo
try {
    $target = [IO.Path]::GetFullPath((cargo metadata --format-version 1 --no-deps | ConvertFrom-Json).target_directory)
} finally {
    Pop-Location
}
if ($CheckOnly) {
    Assert-NoLocalPaths ([IO.Path]::GetFullPath($CheckOnly)) @($cargoHome, $repo, $target, $profileDir)
    "No local paths in $CheckOnly"
    return
}
if ("$cargoHome$repo$target".Contains("'")) { throw 'Paths with a single quote are not supported' }
& (Join-Path $PSScriptRoot 'notices.ps1') -Check
if ($LASTEXITCODE -ne 0) { throw 'Update THIRD-PARTY-NOTICES.txt before building a release' }
$triple = (rustc -vV | Select-String '^host: (.+)$').Matches[0].Groups[1].Value
# Cargo joins this host entry with the /Brepro entry. Clear ambient RUSTFLAGS so it cannot override it.
$flags = "'--remap-path-prefix=$cargoHome=/cargo','--remap-path-prefix=$repo=/veebzy','--remap-path-prefix=$target=/target'"
$savedRustflags = $env:RUSTFLAGS
$savedEncodedRustflags = $env:CARGO_ENCODED_RUSTFLAGS
Push-Location $repo
try {
    Remove-Item Env:RUSTFLAGS -ErrorAction SilentlyContinue
    Remove-Item Env:CARGO_ENCODED_RUSTFLAGS -ErrorAction SilentlyContinue
    cargo build --release --locked --config "target.$triple.rustflags=[$flags]"
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed with exit $LASTEXITCODE" }
} finally {
    if ($null -ne $savedRustflags) { $env:RUSTFLAGS = $savedRustflags }
    if ($null -ne $savedEncodedRustflags) { $env:CARGO_ENCODED_RUSTFLAGS = $savedEncodedRustflags }
    Pop-Location
}
$exe = Join-Path $target ('release/veebzy' + $(if ($windows) { '.exe' } else { '' }))
Assert-NoLocalPaths $exe @($cargoHome, $repo, $target, $profileDir)
$hash = (Get-FileHash $exe -Algorithm SHA256).Hash
$notes = & $exe release
if ($LASTEXITCODE -ne 0 -or -not $notes) { throw 'Could not read release notes' }
if (-not ($notes -match "`"sha256`": `"$hash`"")) { throw 'Embedded build identity does not match release binary' }
"$exe | SHA-256 $hash | no local paths | $((Get-Toolchain $triple) -join ' | ')"
$notes
