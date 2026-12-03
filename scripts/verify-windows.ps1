# End-to-end verification on Windows: the `make verify` of this platform.
# Run from anywhere:  powershell -ExecutionPolicy Bypass -File scripts\verify-windows.ps1
# The engine only ever sees a temporary support folder, never the owner's vault.
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$cargoBin = Join-Path $env:USERPROFILE '.cargo\bin'
if (Test-Path $cargoBin) { $env:PATH = "$cargoBin;$env:PATH" }

function Invoke-Step([string]$name, [scriptblock]$step) {
    Write-Host "==> $name"
    & $step
    if ($LASTEXITCODE -ne 0) { throw "$name failed (exit code $LASTEXITCODE)" }
}

# Python 3: the launcher on a developer PC, python on CI.
if (Get-Command py -ErrorAction SilentlyContinue) { $python = @('py', '-3') }
elseif (Get-Command python -ErrorAction SilentlyContinue) { $python = @('python') }
else { throw 'Python 3 is required for the SQL and smoke tests.' }
function Invoke-Python { & $python[0] $python[1..($python.Length)] @args }

$work = Join-Path ([IO.Path]::GetTempPath()) ("editr-verify-" + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $work | Out-Null
$env:EDITR_SUPPORT_DIR = Join-Path $work 'support'
$env:EDITR_HOOKS_HOME = Join-Path $work 'home'
try {
    Push-Location (Join-Path $root 'rust')
    try {
        Invoke-Step 'Tests' { cargo test --workspace --locked }
        Invoke-Step 'Format' { cargo fmt --all -- --check }
        Invoke-Step 'Clippy' { cargo clippy --workspace --all-targets --locked -- -D warnings }
        Invoke-Step 'SQL resources' { Invoke-Python crates\editr-core\tests\sql_resources.py }
        Invoke-Step 'Release build' { cargo build --release --locked -p editr-engine }
    }
    finally { Pop-Location }

    # Test a frozen copy of the release binary, as on macOS.
    $tested = Join-Path $work 'editr-engine.exe'
    Copy-Item (Join-Path $root 'rust\target\release\editr-engine.exe') $tested
    Write-Host ("editr-engine.exe: {0:N1} MB" -f ((Get-Item $tested).Length / 1MB))
    Invoke-Step 'MCP smoke test' { Invoke-Python (Join-Path $root 'scripts\mcp-smoke.py') $tested }
    Invoke-Step 'Atlas smoke test' { Invoke-Python (Join-Path $root 'scripts\atlas-smoke.py') $tested }

    Invoke-Step 'Help' { & $tested --help | Out-Null }
    $config = & $tested config get --json | ConvertFrom-Json
    if (-not $config.ok -or $config.data.write_mode -ne 'approval' -or $config.data.enable_menu_bar_utility) {
        throw 'A new support folder should start in approval mode with the tray utility off.'
    }
    # Settings and vaults land only in the temporary support folder.
    if (-not (Test-Path (Join-Path $env:EDITR_SUPPORT_DIR '*'))) {
        throw 'The engine did not use EDITR_SUPPORT_DIR.'
    }
    Write-Host "Verified the engine on Windows ($tested)"
}
finally {
    Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
}
