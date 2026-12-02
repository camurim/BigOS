param(
    [ValidateSet("debug", "release")]
    [string]$Profile = "debug"
)

$ErrorActionPreference = "Stop"

Write-Host "=== BigOS: build-all ($Profile) ==="
& (Join-Path $PSScriptRoot "build-bigos.ps1") -Profile $Profile
Write-Host "=== Build completo concluido com sucesso ==="
