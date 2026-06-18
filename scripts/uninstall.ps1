<#
.SYNOPSIS
    Uninstall Warren on Windows.

.DESCRIPTION
    Mirror of the `just uninstall` teardown extracted as a standalone
    script so the README can run it via
    `iex (irm https://raw.githubusercontent.com/Rfluid/warren/main/scripts/uninstall.ps1)`
    without requiring a cloned checkout or `just`.

    Stops warren.exe, then removes the install directory at
    %LOCALAPPDATA%\Programs\Warren. Workspace data and WARREN_HOME
    (%LOCALAPPDATA%\warren by default) are preserved.

.NOTES
    Keep in sync with uninstall.sh.
    ASCII-only source: avoids PowerShell 5.1 UTF-8-without-BOM parse errors.
#>

$ErrorActionPreference = 'Stop'

try {
    [Net.ServicePointManager]::SecurityProtocol =
        [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
} catch {}

$InstallDir = Join-Path $env:LOCALAPPDATA 'Programs\Warren'

# Stop any running instance so the binaries aren't locked when we delete them.
foreach ($proc in @('warren', 'warren-mcp', 'warren-ui')) {
    Get-Process $proc -ErrorAction SilentlyContinue |
        Stop-Process -Force -ErrorAction SilentlyContinue
}

if (Test-Path $InstallDir) {
    Remove-Item -Recurse -Force $InstallDir
}

Write-Host 'Removed warren binaries (workspace data + WARREN_HOME preserved)'
