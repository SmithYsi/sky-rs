# Fase 8: artefacto de release con checksums. Sin firmar (requiere certificado
# del usuario). Uso: powershell -File scripts\release.ps1

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

cargo test --quiet
if ($LASTEXITCODE -ne 0) { throw "tests fallaron" }
cargo build --release --quiet
if ($LASTEXITCODE -ne 0) { throw "build release fallo" }

$bin = Join-Path $root 'target\release\skydive-clone.exe'
if (-not (Test-Path $bin)) { throw "falta el binario release" }

$out = Join-Path $root 'dist'
New-Item -ItemType Directory -Force -Path $out | Out-Null
Copy-Item $bin (Join-Path $out 'skydive-clone.exe') -Force
Copy-Item (Join-Path $root 'sky-rs.manifest') (Join-Path $out 'sky-rs.manifest') -Force
Copy-Item (Join-Path $root 'README.md') (Join-Path $out 'README.md') -Force

$sums = Get-ChildItem $out -File | Where-Object { $_.Name -ne 'SHA256SUMS' } |
    ForEach-Object { "{0}  {1}" -f (Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant(), $_.Name }
$sums | Set-Content (Join-Path $out 'SHA256SUMS') -Encoding utf8

Write-Host "Release listo en $out"
Get-Content (Join-Path $out 'SHA256SUMS')
