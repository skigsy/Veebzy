# Copyright (C) 2026 Micah Robertson
# SPDX-License-Identifier: AGPL-3.0-only

<#
.SYNOPSIS
Write THIRD-PARTY-NOTICES.txt from Cargo.lock, or check that it is current.

.DESCRIPTION
Lists every package compiled into the Veebzy executable on Windows, Linux and
macOS, the license Veebzy uses each one under, and the license texts with
their copyright notices, read from Cargo's copies of the package sources. A
package offered under a choice that includes MIT is used under MIT. A license
expression the script does not know stops it, so a new dependency gets a
license review before it ships.

Pass -Check to fail when the file is missing or out of date instead of
writing it. scripts/release.ps1 runs that check before it builds.
#>
param([switch]$Check)
$ErrorActionPreference = 'Stop'
$repo = Split-Path $PSScriptRoot -Parent
$file = Join-Path $repo 'THIRD-PARTY-NOTICES.txt'
$targets = 'x86_64-pc-windows-msvc', 'aarch64-pc-windows-msvc', 'x86_64-unknown-linux-gnu',
    'aarch64-unknown-linux-gnu', 'x86_64-apple-darwin', 'aarch64-apple-darwin'

# The license Veebzy uses for each known expression, and the files that carry it.
$choices = @(
    @{ Expr = '^(MIT|MIT OR Apache-2\.0|Apache-2\.0 OR MIT|MIT/Apache-2\.0|Unlicense OR MIT)$'; Use = @('MIT') }
    @{ Expr = '^\(MIT OR Apache-2\.0\) AND Unicode-3\.0$'; Use = @('MIT', 'Unicode-3.0') }
    @{ Expr = '^Zlib$'; Use = @('Zlib') }
)
$filePatterns = @{
    'MIT' = '^licen[cs]e[-_.]?mit(\.\w+)?$'
    'Unicode-3.0' = '^licen[cs]e[-_.]?unicode(\.\w+)?$'
    'Zlib' = '^licen[cs]e[-_.]?zlib(\.\w+)?$'
}

function Format-Wrapped([string]$text) {
    $lines = @()
    $line = ''
    foreach ($word in $text -split ' ') {
        if ($line -and ($line.Length + 1 + $word.Length) -gt 78) { $lines += $line; $line = $word }
        elseif ($line) { $line += " $word" }
        else { $line = $word }
    }
    ($lines + $line) -join "`n"
}

function Read-Text([string]$path) {
    ([IO.File]::ReadAllText($path) -replace "`r`n", "`n").TrimEnd() + "`n"
}

Push-Location $repo
try {
    $shipped = @{}
    $dirs = @{}
    foreach ($t in $targets) {
        $lines = cargo tree --locked -e normal --target $t --prefix none --format '{p}'
        if ($LASTEXITCODE -ne 0) { throw "cargo tree failed for $t" }
        foreach ($line in $lines) {
            if ($line -match '^(\S+) v(\S+)' -and $matches[1] -ne 'veebzy') { $shipped["$($matches[1]) $($matches[2])"] = $true }
        }
        $meta = cargo metadata --format-version 1 --locked --filter-platform $t | ConvertFrom-Json
        if ($LASTEXITCODE -ne 0) { throw "cargo metadata failed for $t" }
        foreach ($p in $meta.packages) { $dirs["$($p.name) $($p.version)"] = $p }
    }
} finally {
    Pop-Location
}

$rows = @()
$texts = [ordered]@{}
# Ordinal order, so every machine and culture writes the same file.
$keys = [string[]]@($shipped.Keys)
[Array]::Sort($keys, [StringComparer]::Ordinal)
foreach ($key in $keys) {
    $p = $dirs[$key]
    if (-not $p) { throw "No metadata for $key" }
    $choice = $choices | Where-Object { $p.license -match $_.Expr } | Select-Object -First 1
    if (-not $choice) { throw "Review the license of $key before shipping it: '$($p.license)'" }
    $dir = Split-Path $p.manifest_path -Parent
    $names = @(Get-ChildItem $dir -File | ForEach-Object { $_.Name })
    $found = @()
    foreach ($use in $choice.Use) {
        $match = @($names | Where-Object { $_ -match $filePatterns[$use] })
        if (-not $match -and $choice.Use.Count -eq 1) {
            # A package under one license often names its text plain LICENSE.
            $match = @($names | Where-Object { $_ -match '^(licen[cs]e|copying)(\.\w+)?$' })
        }
        if ($match.Count -ne 1) { throw "Expected one $use license file in $key, found: $($names -join ', ')" }
        $found += $match[0]
    }
    $found += @($names | Where-Object { $_ -match '^notice(\.\w+)?$' })
    foreach ($name in $found) {
        $text = Read-Text (Join-Path $dir $name)
        if (-not $texts.Contains($text)) { $texts[$text] = @() }
        $texts[$text] += $key
    }
    $note = if ($p.name -eq 'libsqlite3-sys') { ' It bundles SQLite, which is in the public domain.' } else { '' }
    $rows += "$key ($($p.license)), used under $($choice.Use -join ' and ').$note"
}

$out = @"
Third-party notices for Veebzy

The Veebzy executable includes the Rust packages listed below and the Rust
standard library. Each is used under the license shown. The license texts
follow, each with the copyright notices it carries and the packages it covers.

scripts/notices.ps1 writes this file from Cargo.lock. Change the script, not
this file.

Packages

$($rows -join "`n")

The Rust standard library (Apache-2.0 OR MIT), used under MIT. Copyright The
Rust Project Developers. Its complete notices, including the packages it is
built from, ship with the Rust toolchain that builds Veebzy as
share/doc/rust/COPYRIGHT-library.html.

"@
$i = 0
foreach ($text in $texts.Keys) {
    $i++
    $out += "`n" + ('-' * 78) + "`n$(Format-Wrapped "License text $i, for $($texts[$text] -join ', '):")`n`n$text"
}
$out = $out -replace "`r`n", "`n"

if ($Check) {
    $current = if (Test-Path $file) { [IO.File]::ReadAllText($file) } else { $null }
    if ($current -cne $out) {
        [Console]::Error.WriteLine("THIRD-PARTY-NOTICES.txt is missing or out of date. Run scripts/notices.ps1 and review the change.")
        exit 1
    }
    "THIRD-PARTY-NOTICES.txt is current ($($rows.Count) packages)"
} else {
    [IO.File]::WriteAllText($file, $out, (New-Object Text.UTF8Encoding $false))
    "Wrote THIRD-PARTY-NOTICES.txt ($($rows.Count) packages, $($texts.Count) license texts)"
}
