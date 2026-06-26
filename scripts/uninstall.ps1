<#
.SYNOPSIS
    Uninstall Warren on Windows.

.DESCRIPTION
    Mirror of the `just uninstall` teardown extracted as a standalone
    script so the README can run it via
    `iex (irm https://raw.githubusercontent.com/Rfluid/warren/main/scripts/uninstall.ps1)`
    without requiring a cloned checkout or `just`.

    Stops the selected Warren binaries and removes them from the install
    directory at %LOCALAPPDATA%\Programs\Warren (removing the directory too
    once it is empty). Workspace data and WARREN_HOME (%LOCALAPPDATA%\warren
    by default) are preserved.

    Restrict the operation to a subset of components with -Components or
    $env:WARREN_COMPONENTS (comma-separated: cli,mcp,ui -- default: all;
    cli=warren, mcp=warren-mcp, ui=warren-ui). The install-only -Mode/-Branch/
    -Version params are accepted and ignored so `just update-windows` can
    forward a single arg set to uninstall + install.

.NOTES
    Keep in sync with uninstall.sh.
    ASCII-only source: avoids PowerShell 5.1 UTF-8-without-BOM parse errors.
#>

param(
    [string]$Components,

    # Accepted and ignored (forwarded by `just update-windows`).
    [string]$Mode,
    [string]$Branch,
    [string]$Version
)

$ErrorActionPreference = 'Stop'

try {
    [Net.ServicePointManager]::SecurityProtocol =
        [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
} catch {}

$InstallDir = Join-Path $env:LOCALAPPDATA 'Programs\Warren'

# Map each component to its binary; drives process stop + removal.
$ComponentExe = [ordered]@{ cli = 'warren.exe'; mcp = 'warren-mcp.exe'; ui = 'warren-ui.exe' }

function Resolve-Components {
    param([string]$Raw)
    $valid  = @($ComponentExe.Keys)
    $tokens = $Raw -split '[,\s]+' | Where-Object { $_ }
    foreach ($t in $tokens) {
        if ($t -notin $valid) { throw "unknown component '$t' (valid: cli, mcp, ui)" }
    }
    return @($valid | Where-Object { $tokens -contains $_ })
}

if (-not $Components) { $Components = $env:WARREN_COMPONENTS }
if ($Components) {
    $Selected = Resolve-Components $Components
    if (-not $Selected) { throw "-Components selected no components" }
} else {
    $Selected = @($ComponentExe.Keys)
}

# Stop running instances of the selected binaries so they aren't locked.
foreach ($comp in $Selected) {
    $proc = [IO.Path]::GetFileNameWithoutExtension($ComponentExe[$comp])
    Get-Process $proc -ErrorAction SilentlyContinue |
        Stop-Process -Force -ErrorAction SilentlyContinue
}

foreach ($comp in $Selected) {
    $path = Join-Path $InstallDir $ComponentExe[$comp]
    if (Test-Path $path) {
        Remove-Item -Force $path
    }
}

# Drop the install directory once nothing is left in it.
if ((Test-Path $InstallDir) -and -not (Get-ChildItem -Force $InstallDir)) {
    Remove-Item -Recurse -Force $InstallDir
}

Write-Host "Removed warren binaries ($($Selected -join ', ')); workspace data + WARREN_HOME preserved"
