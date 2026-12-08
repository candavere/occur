# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
# C ABI smoke test under MSVC (ADR-0041, ADR-0051). Equivalent to
# scripts/c_smoke.sh: builds the static library, compiles and runs smoke.c,
# and checks that occur.h compiles cleanly as C (including OCCUR_STRING_ERR).
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path -Parent $PSScriptRoot)
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }

cargo build --release -p occur-ffi
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

# A Rust staticlib needs the Windows system libraries its standard library
# uses; ask rustc for them (`--print native-static-libs`) instead of guessing.
# rustc prints the list on stderr, which PowerShell must not treat as an error.
$ErrorActionPreference = 'Continue'
$printed = & cargo rustc --release -p occur-ffi --lib -- --print native-static-libs 2>&1 | ForEach-Object { "$_" }
$ErrorActionPreference = 'Stop'
$line = $printed | Where-Object { $_ -match 'native-static-libs:' } | Select-Object -Last 1
if ($line) {
  $native = (($line -split 'native-static-libs:')[1]).Trim() -split '\s+'
} else {
  $native = @('kernel32.lib', 'advapi32.lib', 'ntdll.lib', 'userenv.lib', 'ws2_32.lib', 'bcrypt.lib', 'dbghelp.lib', '/defaultlib:msvcrt')
}
$libs = @($native | Where-Object { $_ -notlike '/*' })
$linkFlags = @($native | Where-Object { $_ -like '/*' })
Write-Output "native libraries: $($native -join ' ')"

# /MD matches the dynamic C runtime the Rust MSVC target links against.
& cl /nologo /MD /W4 /WX /I crates\occur-ffi\include `
  crates\occur-ffi\tests\c\smoke.c "$target\release\occur_ffi.lib" @libs `
  /Fe:"$target\occur_c_smoke.exe" /link @linkFlags
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

& "$target\occur_c_smoke.exe"
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

# size_t, ptrdiff_t and OCCUR_STRING_ERR must compile under MSVC as C.
$headerCheck = @'
#include "occur.h"
int main(void) { return OCCUR_STRING_ERR((size_t)OCCUR_ERR_NULL) == OCCUR_ERR_NULL ? 0 : 1; }
'@
$tmpC = Join-Path $env:TEMP 'occur-header-check.c'
[System.IO.File]::WriteAllText($tmpC, $headerCheck, [System.Text.UTF8Encoding]::new($false))
& cl /nologo /W4 /WX /I crates\occur-ffi\include /c $tmpC /Fo:"$target\occur-header-check.obj"
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Output 'C smoke test passed (MSVC)'

# Also verify staged installation + CMake consumer (shared DLL and static lib) when cmake is present.
if (Get-Command cmake -ErrorAction SilentlyContinue) {
  $prefix = [System.IO.Path]::GetFullPath((Join-Path $target 'c-install-prefix'))
  $cmakeBuild = [System.IO.Path]::GetFullPath((Join-Path $target 'cmake-consumer'))
  if (Test-Path $prefix) { Remove-Item -Recurse -Force $prefix }
  if (Test-Path $cmakeBuild) { Remove-Item -Recurse -Force $cmakeBuild }
  & (Join-Path $PSScriptRoot 'c_install.ps1') $prefix
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
  & cmake -S crates/occur-ffi/tests/cmake -B $cmakeBuild "-DCMAKE_PREFIX_PATH=$prefix" -G Ninja -DCMAKE_C_COMPILER=cl
  if ($LASTEXITCODE -ne 0) {
    Remove-Item -Recurse -Force $cmakeBuild -ErrorAction SilentlyContinue
    & cmake -S crates/occur-ffi/tests/cmake -B $cmakeBuild "-DCMAKE_PREFIX_PATH=$prefix"
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
  }
  & cmake --build $cmakeBuild --config Release
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
  $oldPath = $env:PATH
  $env:PATH = "$(Join-Path $prefix 'bin');$oldPath"
  try {
    foreach ($exe in @('consumer_shared.exe', 'consumer_static.exe')) {
      $p = Get-ChildItem -Path $cmakeBuild -Filter $exe -Recurse | Select-Object -First 1 -ExpandProperty FullName
      if (-not $p) { throw "missing $exe under $cmakeBuild" }
      & $p
      if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    }
  } finally {
    $env:PATH = $oldPath
  }
  Write-Output 'C install + CMake consumer test passed (MSVC)'
}
