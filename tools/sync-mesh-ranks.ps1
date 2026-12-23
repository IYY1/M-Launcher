# Copies MESH Ranks (MeshRanks.exe + its "ranks" pictures folder) into tools\mesh-ranks, so the installer ships it
# in the install folder (mesh-ranks\). It is optional: without a MESH-Ranks-Public folder next to this repo, the
# app builds without it.
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$src = Join-Path (Split-Path -Parent $root) "MESH-Ranks-Public"
$dst = Join-Path $PSScriptRoot "mesh-ranks"
if (Test-Path $dst) { Remove-Item $dst -Recurse -Force }
New-Item -ItemType Directory -Force $dst | Out-Null
if (-not (Test-Path (Join-Path $src "MeshRanks.exe"))) {
    Set-Content (Join-Path $dst "README.txt") "MESH Ranks is not included in this build."
    Write-Host "MESH Ranks not found: building without it"
    exit 0
}
Copy-Item (Join-Path $src "MeshRanks.exe") $dst
Copy-Item (Join-Path $src "ranks") (Join-Path $dst "ranks") -Recurse
Write-Host ("MESH Ranks bundled: {0} files" -f (Get-ChildItem $dst -Recurse -File).Count)
