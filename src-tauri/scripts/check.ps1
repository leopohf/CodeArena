# Checks the tools CodeArena needs: a JDK 17+ (javac and java) and
# Node.js 22.18+ (23.x from 23.6), which runs TypeScript without compiling.
# Usage: check.ps1 [-Tool java|node|all]   Exit: 0 ready, 1 something missing.
# Messages go through Write-Host: anything written to the pipeline inside a
# function would become part of its return value.
param([ValidateSet('java', 'node', 'all')][string]$Tool = 'all')

# The app keeps the PATH it started with; installers update the registry.
# The session's own entries stay first, the registry's are added after.
$env:Path = $env:Path + ';' + [Environment]::GetEnvironmentVariable('Path', 'Machine') + ';' + [Environment]::GetEnvironmentVariable('Path', 'User')

function Test-Java {
    $javac = Get-Command javac -ErrorAction SilentlyContinue
    $java = Get-Command java -ErrorAction SilentlyContinue
    if (-not $javac -or -not $java) {
        Write-Host '✗ Java: no se encontró un JDK (se necesita Java 17 o superior).'
        return $false
    }
    $out = (& $javac.Source -version 2>&1 | Out-String)
    if ($out -notmatch 'javac (\d+)(?:\.(\d+))?') {
        Write-Host '✗ Java: no se encontró un JDK (se necesita Java 17 o superior).'
        return $false
    }
    $major = [int]$Matches[1]
    if ($major -eq 1 -and $Matches[2]) { $major = [int]$Matches[2] }
    if ($major -lt 17) {
        Write-Host "✗ Java ${major}: se necesita 17 o superior ($($javac.Source))."
        return $false
    }
    Write-Host "✓ Java $major ($($javac.Source))"
    return $true
}

function Test-Node {
    $node = Get-Command node -ErrorAction SilentlyContinue
    if (-not $node) {
        Write-Host '✗ Node.js: no se encontró (se necesita 22.18 o superior).'
        return $false
    }
    $version = ((& $node.Source --version 2>$null) | Out-String).Trim().TrimStart('v')
    $ok = $false
    if ($version -match '^(\d+)\.(\d+)') {
        $major = [int]$Matches[1]; $minor = [int]$Matches[2]
        $ok = ($major -gt 23) -or ($major -eq 23 -and $minor -ge 6) -or ($major -eq 22 -and $minor -ge 18)
    }
    if (-not $ok) {
        Write-Host "✗ Node.js ${version}: se necesita 22.18 o superior ($($node.Source))."
        return $false
    }
    Write-Host "✓ Node.js $version ($($node.Source))"
    return $true
}

$ready = $true
if ($Tool -in 'java', 'all') { if (-not (Test-Java)) { $ready = $false } }
if ($Tool -in 'node', 'all') { if (-not (Test-Node)) { $ready = $false } }
if ($ready) { exit 0 } else { exit 1 }
