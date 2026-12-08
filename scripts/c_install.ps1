# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
# Install the Occur C ABI on Windows MSVC into PREFIX: header, DLL, import
# library, static library, pkg-config file, and CMake config + version files.
# Experimental and unpublished. Usage: ./scripts/c_install.ps1 PREFIX
param(
  [Parameter(Mandatory = $true, Position = 0)]
  [string]$Prefix
)

$ErrorActionPreference = 'Stop'
Set-Location (Split-Path -Parent $PSScriptRoot)
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }

cargo build --release -p occur-ffi
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$cargoToml = Get-Content -Raw crates/occur-ffi/Cargo.toml
if ($cargoToml -match '(?m)^version\s*=\s*"([^"]+)"') {
  $version = $Matches[1]
} else {
  throw 'could not read version from crates/occur-ffi/Cargo.toml'
}

if ($env:OCCUR_NATIVE_LIBS) {
  $nativeList = $env:OCCUR_NATIVE_LIBS -split '\s+' | Where-Object { $_ -ne '' }
} else {
  $ErrorActionPreference = 'Continue'
  $printed = & cargo rustc --release -p occur-ffi --lib -- --print native-static-libs 2>&1 | ForEach-Object { "$_" }
  $ErrorActionPreference = 'Stop'
  $line = $printed | Where-Object { $_ -match 'native-static-libs:' } | Select-Object -Last 1
  if ($line) {
    $nativeList = (($line -split 'native-static-libs:')[1]).Trim() -split '\s+' | Where-Object { $_ -ne '' -and $_ -notlike '/*' }
  } else {
    $nativeList = @('kernel32.lib', 'advapi32.lib', 'ntdll.lib', 'userenv.lib', 'ws2_32.lib', 'bcrypt.lib', 'dbghelp.lib')
  }
}
$nativePc = ($nativeList | ForEach-Object { "-l$($_ -replace '\.lib$', '')" }) -join ' '
$nativeCmake = ($nativeList -join ';')

New-Item -ItemType Directory -Force -Path $Prefix | Out-Null
$resolvedPrefix = ((Resolve-Path $Prefix).Path) -replace '\\', '/'
New-Item -ItemType Directory -Force -Path `
  (Join-Path $resolvedPrefix 'bin'), `
  (Join-Path $resolvedPrefix 'include'), `
  (Join-Path $resolvedPrefix 'lib/pkgconfig'), `
  (Join-Path $resolvedPrefix 'lib/cmake/Occur') | Out-Null

Copy-Item -Force 'crates/occur-ffi/include/occur.h' (Join-Path $resolvedPrefix 'include/occur.h')
foreach ($artifact in @(
  @{ Src = 'occur_ffi.dll'; Dst = 'bin/occur_ffi.dll' },
  @{ Src = 'occur_ffi.dll.lib'; Dst = 'lib/occur_ffi.dll.lib' },
  @{ Src = 'occur_ffi.lib'; Dst = 'lib/occur_ffi.lib' }
)) {
  $srcPath = Join-Path "$target/release" $artifact.Src
  if (Test-Path $srcPath) {
    Copy-Item -Force $srcPath (Join-Path $resolvedPrefix $artifact.Dst)
  } else {
    throw "missing built artifact: $srcPath"
  }
}

function Expand-Template($TemplatePath, $OutPath) {
  $text = [System.IO.File]::ReadAllText((Resolve-Path $TemplatePath).Path, [System.Text.UTF8Encoding]::new($false))
  $text = $text.Replace('@PREFIX@', $resolvedPrefix)
  $text = $text.Replace('@VERSION@', $version)
  $text = $text.Replace('@NATIVE_LIBS@', $nativePc)
  $text = $text.Replace('@NATIVE_LIBS_CMAKE@', $nativeCmake)
  [System.IO.File]::WriteAllText($OutPath, $text, [System.Text.UTF8Encoding]::new($false))
}

Expand-Template 'crates/occur-ffi/occur.pc.in' (Join-Path $resolvedPrefix 'lib/pkgconfig/occur.pc')
Expand-Template 'crates/occur-ffi/cmake/OccurConfig.cmake.in' (Join-Path $resolvedPrefix 'lib/cmake/Occur/OccurConfig.cmake')
Expand-Template 'crates/occur-ffi/cmake/OccurConfigVersion.cmake.in' (Join-Path $resolvedPrefix 'lib/cmake/Occur/OccurConfigVersion.cmake')
Write-Output "c_install: installed occur $version into $resolvedPrefix"
