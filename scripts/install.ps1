<#
.SYNOPSIS
    Install Warren on Windows.

.DESCRIPTION
    Two modes (mirror of install.sh):

      * source   -- run from a cloned repo: build the `warren` CLI with
                   cargo, then install.
      * release  -- run via `iex (irm ...)`: download the latest GitHub
                   release zip for the host, verify its checksum, install.

    Auto-detects the mode (source when run from a checkout with cargo on
    PATH, release otherwise). Override with -Mode or $env:WARREN_INSTALL_MODE.
    Build a source checkout from a branch with -Branch or $env:WARREN_BRANCH.
    Pin a version with -Version or $env:WARREN_VERSION = 'v1.2.3'.

    Restrict the operation to a subset of components with -Components or
    $env:WARREN_COMPONENTS (comma-separated: cli,mcp,ui -- default: all;
    cli=warren, mcp=warren-mcp, ui=warren-ui).

    Warren ships three binaries -- warren.exe (CLI), warren-mcp.exe (agent
    MCP bridge), and warren-ui.exe (GPUI desktop app) -- which this installer
    drops into %LOCALAPPDATA%\Programs\Warren. No tray, autostart shortcuts, or
    Start Menu entries. Source mode requires the MSVC toolchain that rustup
    pulls in (Visual Studio Build Tools); if `cargo build` fails for a
    missing linker, install them from
    https://visualstudio.microsoft.com/downloads/ and retry.

.NOTES
    Keep in sync with install.sh.
    ASCII-only source: avoids PowerShell 5.1 UTF-8-without-BOM parse errors.
#>

param(
    [string]$Mode,

    [string]$Branch,

    [string]$Version,

    [string]$Components
)

$ErrorActionPreference = 'Stop'

# Map each component to its binary; drives build, install, and process stop.
$ComponentExe = [ordered]@{ cli = 'warren.exe'; mcp = 'warren-mcp.exe'; ui = 'warren-ui.exe' }

# Normalize a comma/space-separated component list to a deduped, validated array
# (preserving cli/mcp/ui order). Throws on unknown tokens.
function Resolve-Components {
    param([string]$Raw)
    $valid  = @($ComponentExe.Keys)
    $tokens = $Raw -split '[,\s]+' | Where-Object { $_ }
    foreach ($t in $tokens) {
        if ($t -notin $valid) { throw "unknown component '$t' (valid: cli, mcp, ui)" }
    }
    return @($valid | Where-Object { $tokens -contains $_ })
}

# PowerShell 5.1 defaults to TLS 1.0/1.1 on Windows 10 / Server 2016, which
# GitHub refuses. Force TLS 1.2 so HTTPS calls below don't fail with an
# opaque connection-closed error.
try {
    [Net.ServicePointManager]::SecurityProtocol =
        [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
} catch {}

# ---- Constants ---------------------------------------------------------------

$ReleaseApiUrl  = 'https://api.github.com/repos/Rfluid/warren/releases/latest'
$ReleaseBaseUrl = 'https://github.com/Rfluid/warren/releases'
$InstallDir     = Join-Path $env:LOCALAPPDATA 'Programs\Warren'

# ---- Mode + root detection ---------------------------------------------------
#
# When invoked as `iex (irm ...)`, $MyInvocation.MyCommand.Path is empty --
# we treat that as the release-download path. When invoked from a checkout,
# the script lives at <root>/scripts/install.ps1 and we can build from source.

$ScriptPath = $MyInvocation.MyCommand.Path
if ($ScriptPath) {
    $ScriptDir = Split-Path -Parent $ScriptPath
    $RepoRoot  = Split-Path -Parent $ScriptDir
} else {
    $ScriptDir = $null
    $RepoRoot  = $null
}

if (-not $Mode) { $Mode = $env:WARREN_INSTALL_MODE }
if (-not $Branch) { $Branch = $env:WARREN_BRANCH }
if (-not $Version) { $Version = $env:WARREN_VERSION }
if (-not $Components) { $Components = $env:WARREN_COMPONENTS }

if ($Components) {
    $Selected = Resolve-Components $Components
    if (-not $Selected) { throw "-Components selected no components" }
} else {
    $Selected = @($ComponentExe.Keys)
}
if ($Mode -and $Mode -notin @('source', 'release')) {
    throw "-Mode must be 'source' or 'release'"
}
if (-not $Mode) {
    if ($Branch -and $Version) {
        throw "-Branch is for source installs and -Version is for release installs; pass -Mode to disambiguate"
    } elseif ($Branch) {
        $Mode = 'source'
    } elseif ($Version) {
        $Mode = 'release'
    }
}
if ($Mode -eq 'release' -and $Branch) {
    throw "-Branch is only supported with -Mode source"
}
if ($Mode -eq 'source' -and $Version) {
    throw "-Version is only supported with -Mode release"
}
if (-not $Mode) {
    if ($RepoRoot -and (Test-Path (Join-Path $RepoRoot 'Cargo.toml')) -and (Get-Command cargo -ErrorAction SilentlyContinue)) {
        $Mode = 'source'
    } else {
        $Mode = 'release'
    }
}

# ---- Helpers (release mode) --------------------------------------------------

function Get-HostAssetName {
    param([string]$Version)
    $arch = $env:PROCESSOR_ARCHITECTURE
    switch ($arch) {
        'AMD64' { return "warren-$Version-x86_64-pc-windows-msvc" }
        'ARM64' { return "warren-$Version-aarch64-pc-windows-msvc" }
        default { throw "no published release artifact for PROCESSOR_ARCHITECTURE=$arch" }
    }
}

function Resolve-LatestVersion {
    # Query the GitHub releases API for the latest tag. The API path is
    # identical across PS 5.1 and 7+ (parsing the 302 Location header is
    # unreliable on 5.1 with -ErrorAction Stop).
    $headers = @{
        'User-Agent' = 'warren-installer'   # required by api.github.com
        'Accept'     = 'application/vnd.github+json'
    }
    try {
        $resp = Invoke-RestMethod -Uri $ReleaseApiUrl -Headers $headers `
            -UseBasicParsing -ErrorAction Stop
    } catch {
        throw "could not query $ReleaseApiUrl ($($_.Exception.Message))"
    }
    if (-not $resp.tag_name) {
        throw "GitHub API at $ReleaseApiUrl returned no tag_name"
    }
    return $resp.tag_name
}

function Test-Sha256 {
    param([string]$Asset, [string]$Dir)
    $shaFile  = Join-Path $Dir "$Asset.sha256"
    $zipPath  = Join-Path $Dir "$Asset.zip"
    $expected = (Get-Content $shaFile -Raw).Trim().Split()[0].ToLower()
    $actual   = (Get-FileHash -Algorithm SHA256 $zipPath).Hash.ToLower()
    if ($expected -ne $actual) {
        throw "SHA256 mismatch for $Asset.zip (expected $expected, got $actual)"
    }
}

function Set-SourceBranch {
    if (-not $Branch) { return }
    if (-not $RepoRoot -or -not (Test-Path (Join-Path $RepoRoot '.git'))) {
        throw "-Branch requires source mode from a git checkout"
    }
    if (-not (Get-Command git -ErrorAction SilentlyContinue)) {
        throw "git not found; required by -Branch"
    }

    Write-Host "> Switching source checkout to $Branch..."
    Push-Location $RepoRoot
    try {
        & git fetch --prune origin $Branch 2>$null
        $localExists = (& git rev-parse --verify --quiet $Branch) -ne $null
        if ($localExists) {
            & git switch $Branch
        } else {
            $remoteExists = (& git rev-parse --verify --quiet "origin/$Branch") -ne $null
            if ($remoteExists) {
                & git switch --track "origin/$Branch"
            } else {
                throw "branch '$Branch' was not found locally or on origin"
            }
        }
        if ($LASTEXITCODE -ne 0) { throw "git switch failed" }

        & git rev-parse --abbrev-ref --symbolic-full-name '@{upstream}' *> $null
        if ($LASTEXITCODE -eq 0) {
            & git pull --ff-only
            if ($LASTEXITCODE -ne 0) { throw "git pull --ff-only failed" }
        }
    } finally {
        Pop-Location
    }
}

# ---- Stage binary ------------------------------------------------------------

if ($Mode -eq 'source') {
    if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
        Write-Error "cargo not found. Install Rust from https://rustup.rs"
        exit 1
    }

    Set-SourceBranch

    $buildPkgs = @()
    if ($Selected -contains 'cli') { $buildPkgs += @('-p', 'warren-cli') }
    if ($Selected -contains 'mcp') { $buildPkgs += @('-p', 'warren-mcp') }
    if ($Selected -contains 'ui')  { $buildPkgs += @('-p', 'warren-ui') }

    Write-Host "> Building warren (release): $($Selected -join ', ')..."
    Push-Location $RepoRoot
    try {
        cargo build --release @buildPkgs
        if ($LASTEXITCODE -ne 0) {
            throw "cargo build failed. If the linker is missing, install Visual Studio Build Tools from https://visualstudio.microsoft.com/downloads/ and retry."
        }
    } finally {
        Pop-Location
    }
    $StageDir = Join-Path $RepoRoot 'target\release'
}
else {
    if (-not $Version) {
        Write-Host "> Resolving latest release..."
        $Version = Resolve-LatestVersion
        if (-not $Version) {
            Write-Error "failed to determine the latest GitHub release version"
            exit 1
        }
    }

    $Asset = Get-HostAssetName -Version $Version
    Write-Host "> Installing $Version ($Asset)"

    $DlDir = Join-Path ([IO.Path]::GetTempPath()) ("warren-install-" + [Guid]::NewGuid())
    New-Item -ItemType Directory -Force -Path $DlDir | Out-Null
    try {
        Invoke-WebRequest -Uri "$ReleaseBaseUrl/download/$Version/$Asset.zip" `
            -OutFile (Join-Path $DlDir "$Asset.zip")
        Invoke-WebRequest -Uri "$ReleaseBaseUrl/download/$Version/$Asset.sha256" `
            -OutFile (Join-Path $DlDir "$Asset.sha256")
        Test-Sha256 -Asset $Asset -Dir $DlDir

        Expand-Archive -Path (Join-Path $DlDir "$Asset.zip") -DestinationPath $DlDir -Force
        # Windows zips currently flatten contents (no parent dir); fall back
        # to a nested layout if a future CI change starts wrapping them.
        $StageDir = if (Test-Path (Join-Path $DlDir 'warren.exe')) {
            $DlDir
        } else {
            Join-Path $DlDir $Asset
        }
    } catch {
        Remove-Item -Recurse -Force $DlDir -ErrorAction SilentlyContinue
        throw
    }
    # Defer cleanup until after install.
    $CleanupDir = $DlDir
}

# ---- Install binaries --------------------------------------------------------

# Stop any running instance of the selected binaries so we can overwrite them.
foreach ($comp in $Selected) {
    $proc = [IO.Path]::GetFileNameWithoutExtension($ComponentExe[$comp])
    Get-Process $proc -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
}

New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null

# cli=warren.exe is the core binary (error if selected but missing). mcp/ui are
# bundled by current source builds and release archives, but guarded so a
# selection that an older archive predates is skipped rather than fatal.
foreach ($comp in $Selected) {
    $bin = $ComponentExe[$comp]
    $src = Join-Path $StageDir $bin
    if (Test-Path $src) {
        Copy-Item -Force $src (Join-Path $InstallDir $bin)
        Write-Host "> Installed $bin to $InstallDir"
    } elseif ($comp -eq 'cli') {
        throw "$bin not found in $StageDir"
    } else {
        Write-Host "note: $bin not found in $StageDir -- skipping"
    }
}

# ---- Cleanup -----------------------------------------------------------------

if ($Mode -eq 'release' -and $CleanupDir) {
    Remove-Item -Recurse -Force $CleanupDir -ErrorAction SilentlyContinue
}

# ---- PATH hint ---------------------------------------------------------------

$userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
if (-not ($userPath -split ';' | Where-Object { $_ -eq $InstallDir })) {
    Write-Host ""
    Write-Host "note: $InstallDir is not on your user PATH. Add it with:"
    Write-Host "    [Environment]::SetEnvironmentVariable('Path', `"`$([Environment]::GetEnvironmentVariable('Path', 'User'));$InstallDir`", 'User')"
    Write-Host "Restart your terminal afterwards."
}

Write-Host ""
Write-Host "Warren installed."

# ---- Next-step hints ---------------------------------------------------------
Write-Host ""
Write-Host "Next steps:"
Write-Host "  > Verify: warren --version"
Write-Host "  > Register a workspace: warren workspace add <id> <path>"
Write-Host "  > Drive the scheduler: warren tick <workspace> (wire it to Task Scheduler for unattended runs)."
Write-Host "  > Launch the desktop app: warren-ui (GPUI). The agent MCP bridge is warren-mcp."
Write-Host "  > If Windows SmartScreen blocked the unsigned binary on first run, click 'More info' -> 'Run anyway'."
