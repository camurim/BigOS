param(
    [ValidateSet("debug", "release")]
    [string]$Profile = "release"
)

$ErrorActionPreference = "Stop"
$RootDir = Resolve-Path (Join-Path $PSScriptRoot "..")
$IconPath = Join-Path $RootDir "assets\bigos_icon.ico"
$BinPath = Join-Path $RootDir "target\$Profile\bigos.exe"

if (-not (Test-Path $BinPath)) {
    Write-Host "[bigos] Binario nao encontrado em $BinPath. Compilando..."
    & (Join-Path $PSScriptRoot "build-bigos.ps1") -Profile $Profile
}

$WshShell = New-Object -ComObject WScript.Shell
$DesktopDir = [Environment]::GetFolderPath("Desktop")
$StartMenuDir = Join-Path ([Environment]::GetFolderPath("StartMenu")) "Programs"

foreach ($TargetDir in @($DesktopDir, $StartMenuDir)) {
    $ShortcutPath = Join-Path $TargetDir "BigOS.lnk"
    $Shortcut = $WshShell.CreateShortcut($ShortcutPath)
    $Shortcut.TargetPath = $BinPath
    $Shortcut.WorkingDirectory = $RootDir
    $Shortcut.IconLocation = $IconPath
    $Shortcut.Description = "BigOS - Retro Workstation Environment"
    $Shortcut.Save()
    Write-Host "[bigos] Atalho criado em: $ShortcutPath"
}
