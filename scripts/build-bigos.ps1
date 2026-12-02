param(
    [ValidateSet("debug", "release")]
    [string]$Profile = "debug"
)

$ErrorActionPreference = "Stop"
$RootDir = Resolve-Path (Join-Path $PSScriptRoot "..")

Push-Location $RootDir
try {
    if ($Profile -eq "release") {
        Write-Host "[bigos] Compilando em modo release..."
        cargo build --release
        Write-Host "[bigos] Binario gerado em: target\release\bigos.exe"
    } else {
        Write-Host "[bigos] Compilando em modo debug..."
        cargo build
        Write-Host "[bigos] Binario gerado em: target\debug\bigos.exe"
    }
} finally {
    Pop-Location
}
