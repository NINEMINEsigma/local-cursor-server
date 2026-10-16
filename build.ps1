param(
    [ValidateSet('Desktop', 'Server', 'Frontend', 'Check')]
    [string]$Target = 'Desktop',
    [switch]$Debug,
    [switch]$NoBundle
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

# Refresh user-level toolchain settings when invoked from an existing terminal.
foreach ($name in @('CARGO_HOME', 'RUSTUP_HOME', 'CARGO_TARGET_DIR')) {
    if (-not [Environment]::GetEnvironmentVariable($name, 'Process')) {
        $value = [Environment]::GetEnvironmentVariable($name, 'User')
        if ($value) { [Environment]::SetEnvironmentVariable($name, $value, 'Process') }
    }
}
if ($env:CARGO_HOME) {
    $env:Path = "$env:CARGO_HOME\bin;$env:Path"
    if (-not $env:CARGO_TARGET_DIR) {
        $env:CARGO_TARGET_DIR = Join-Path $env:CARGO_HOME 'target/local-cursor-server'
    }
}

function Invoke-Checked {
    param([string]$Program, [string[]]$Arguments)
    & $Program @Arguments
    if ($LASTEXITCODE -ne 0) { throw "$Program failed with exit code $LASTEXITCODE" }
}

Push-Location $PSScriptRoot
try {
    if ($Target -ne 'Server' -and -not (Get-Command npm.cmd -ErrorAction SilentlyContinue)) {
        throw 'Node.js and npm are required. Install a supported Node.js LTS version first.'
    }
    if ($Target -ne 'Frontend' -and -not (Get-Command cargo -ErrorAction SilentlyContinue)) {
        throw 'Rust is required. Install Rust stable MSVC and the Visual Studio C++ build tools first.'
    }
    if ($Target -ne 'Server') {
        Invoke-Checked 'npm.cmd' @('--prefix', 'apps/desktop', 'ci')
    }
    switch ($Target) {
        'Frontend' {
            Invoke-Checked 'npm.cmd' @('--prefix', 'apps/desktop', 'run', 'check')
        }
        'Server' {
            $buildArgs = @('build', '--locked', '--package', 'cursor-server', '--bin', 'cursor-server')
            if (-not $Debug) { $buildArgs += '--release' }
            Invoke-Checked 'cargo' $buildArgs
        }
        'Check' {
            Invoke-Checked 'node' @('--test', 'scripts/fork-policy.test.mjs')
            Invoke-Checked 'npm.cmd' @('--prefix', 'apps/desktop', 'audit', '--audit-level=high')
            Invoke-Checked 'npm.cmd' @('--prefix', 'apps/desktop', 'run', 'check')
            Invoke-Checked 'cargo' @('fmt', '--all', '--', '--check')
            Invoke-Checked 'cargo' @('clippy', '--locked', '--workspace', '--all-targets', '--', '-D', 'warnings')
            Invoke-Checked 'cargo' @('test', '--locked', '--workspace', '--all-targets')
        }
        'Desktop' {
            Invoke-Checked 'npm.cmd' @('--prefix', 'apps/desktop', 'run', 'typecheck')
            Invoke-Checked 'npm.cmd' @('--prefix', 'apps/desktop', 'run', 'typecheck:node')
            $buildArgs = @('--prefix', 'apps/desktop', 'run', 'tauri:build', '--')
            if ($Debug) { $buildArgs += '--debug' }
            if ($NoBundle) { $buildArgs += '--no-bundle' }
            else { $buildArgs += @('--bundles', 'nsis') }
            Invoke-Checked 'npm.cmd' $buildArgs
        }
    }
}
finally {
    Pop-Location
}
