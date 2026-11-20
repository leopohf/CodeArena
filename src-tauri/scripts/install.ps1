# Installs what CodeArena needs and is missing (with winget), then checks again.
# Usage: install.ps1 [-Tool java|node|all]
# Exit: 0 ready, 1 something failed, 2 winget is missing.
# Every command is printed before it runs. $env:CODEARENA_DRY_RUN = '1' only prints.
param([ValidateSet('java', 'node', 'all')][string]$Tool = 'all')

$check = Join-Path $PSScriptRoot 'check.ps1'
$dryRun = [bool]$env:CODEARENA_DRY_RUN

function Invoke-Step([string]$Command) {
    Write-Output "+ $Command"
    if ($dryRun) { return }
    Invoke-Expression $Command
    if ($LASTEXITCODE -ne 0) {
        Write-Output ''
        Write-Output 'El comando falló. Revisa el mensaje de arriba.'
        exit 1
    }
}

function Test-Needed([string]$Name, [string]$Label) {
    if ($Tool -ne 'all' -and $Tool -ne $Name) { return $false }
    & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $check -Tool $Name *> $null
    if ($LASTEXITCODE -eq 0) {
        Write-Output "✓ $Label ya está listo."
        return $false
    }
    return $true
}

$needJava = Test-Needed 'java' 'Java'
$needNode = Test-Needed 'node' 'Node.js'

if ($needJava -or $needNode) {
    if (-not (Get-Command winget -ErrorAction SilentlyContinue)) {
        Write-Output 'No se encontró winget (Instalador de aplicaciones de Microsoft Store).'
        Write-Output 'También puedes instalarlos a mano:'
        Write-Output '  Java (JDK 17 o superior): https://adoptium.net'
        Write-Output '  Node.js (22.18 o superior): https://nodejs.org'
        exit 2
    }
    $flags = '--accept-package-agreements --accept-source-agreements'
    if ($needJava) { Invoke-Step "winget install -e --id EclipseAdoptium.Temurin.21.JDK $flags" }
    if ($needNode) { Invoke-Step "winget install -e --id OpenJS.NodeJS.LTS $flags" }
}

Write-Output ''
Write-Output 'Comprobación final:'
if ($dryRun) { exit 0 }
# Installers update the registry, not this process: read the PATH again.
$env:Path = [Environment]::GetEnvironmentVariable('Path', 'Machine') + ';' + [Environment]::GetEnvironmentVariable('Path', 'User')
& $check -Tool $Tool
exit $LASTEXITCODE
