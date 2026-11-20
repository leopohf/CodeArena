# Installs what CodeArena needs and is missing (with winget), then checks again.
# Usage: install.ps1 [-Tool java|node|all]
# Exit: 0 ready, 1 something failed, 2 winget is missing.
# Every command is printed before it runs. $env:CODEARENA_DRY_RUN = '1' only prints.
# Messages go through Write-Host: anything written to the pipeline inside a
# function would become part of its return value.
param([ValidateSet('java', 'node', 'all')][string]$Tool = 'all')

# The app keeps the PATH it started with; installers update the registry.
# The session's own entries stay first, the registry's are added after.
$env:Path = $env:Path + ';' + [Environment]::GetEnvironmentVariable('Path', 'Machine') + ';' + [Environment]::GetEnvironmentVariable('Path', 'User')

$check = Join-Path $PSScriptRoot 'check.ps1'
$dryRun = [bool]$env:CODEARENA_DRY_RUN

function Invoke-Step([string]$Command) {
    Write-Host "+ $Command"
    if ($dryRun) { return }
    Invoke-Expression $Command | Out-Host
    if ($LASTEXITCODE -ne 0) {
        Write-Host ''
        Write-Host 'El comando falló. Revisa el mensaje de arriba.'
        exit 1
    }
}

function Test-Needed([string]$Name, [string]$Label) {
    if ($Tool -ne 'all' -and $Tool -ne $Name) { return $false }
    & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $check -Tool $Name *> $null
    if ($LASTEXITCODE -eq 0) {
        Write-Host "✓ $Label ya está listo."
        return $false
    }
    return $true
}

$needJava = Test-Needed 'java' 'Java'
$needNode = Test-Needed 'node' 'Node.js'

if ($needJava -or $needNode) {
    if (-not (Get-Command winget -ErrorAction SilentlyContinue)) {
        Write-Host 'No se encontró winget (Instalador de aplicaciones de Microsoft Store).'
        Write-Host 'También puedes instalarlos a mano:'
        Write-Host '  Java (JDK 17 o superior): https://adoptium.net'
        Write-Host '  Node.js (22.18 o superior): https://nodejs.org'
        exit 2
    }
    $flags = '--accept-package-agreements --accept-source-agreements'
    if ($needJava) { Invoke-Step "winget install -e --id EclipseAdoptium.Temurin.21.JDK $flags" }
    if ($needNode) { Invoke-Step "winget install -e --id OpenJS.NodeJS.LTS $flags" }
}

Write-Host ''
Write-Host 'Comprobación final:'
if ($dryRun) { exit 0 }
# check.ps1 reads the PATH again, so it sees what was just installed.
& powershell.exe -NoProfile -ExecutionPolicy Bypass -File $check -Tool $Tool
exit $LASTEXITCODE
