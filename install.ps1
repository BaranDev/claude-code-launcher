# Installs the launcher binary into bin\ (release download, or a local cargo build) and adds a "Claude"
# profile and color scheme to Windows Terminal that opens it.
# Usage: .\install.ps1 [-Name "YourName"] [-FromSource]
param([string]$Name, [switch]$FromSource)
$ErrorActionPreference = "Stop"
$root = $PSScriptRoot
$target = "x86_64-pc-windows-msvc"
$releaseUrl = "https://github.com/BaranDev/claude-code-launcher/releases/latest/download/claude-launcher-$target.exe"
$binDir = Join-Path $root "bin"
$binary = Join-Path $binDir "claude-launcher.exe"

function Install-FromRelease {
    try {
        Invoke-WebRequest -Uri $releaseUrl -OutFile $binary -UseBasicParsing
        return $true
    } catch {
        Write-Warning "Could not download $releaseUrl ($($_.Exception.Message))"
        Remove-Item -LiteralPath $binary -Force -ErrorAction SilentlyContinue
        return $false
    }
}

function Install-FromSource {
    if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
        throw "cargo was not found. Install Rust from https://rustup.rs and run this script again, or download a release binary into $binDir."
    }
    Push-Location $root
    try {
        cargo build --release
        if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
    } finally {
        Pop-Location
    }
    Copy-Item -LiteralPath (Join-Path $root "target\release\claude-launcher.exe") -Destination $binary -Force
}

New-Item -ItemType Directory -Force -Path $binDir | Out-Null
if ($FromSource -or -not (Install-FromRelease)) { Install-FromSource }
if (-not (Get-Command claude -ErrorAction SilentlyContinue)) { Write-Warning "claude not found on PATH" }
if ($Name) { [Environment]::SetEnvironmentVariable("CLAUDE_LAUNCHER_NAME", $Name, "User") }

$shell = Get-Command pwsh -ErrorAction SilentlyContinue
if (-not $shell) { $shell = Get-Command powershell }
$fragment = @{
    profiles = @(@{
        guid = "{5b2f6c1e-8a4d-4f3b-9c7e-2d1a0e6f4b83}"
        name = "Claude"
        commandline = "`"$($shell.Source)`" -NoLogo -NoExit -ExecutionPolicy Bypass -File `"$root\claude-launcher.ps1`""
        icon = "$root\assets\icon.png"
        tabColor = "#FF2A6D"
        tabTitle = "CLAUDE"
        colorScheme = "Claude"
        font = @{ face = "Cascadia Code"; size = 11 }
        cursorShape = "filledBox"
        padding = "10"
        opacity = 90
        useAcrylic = $true
        backgroundImage = "$root\assets\bg.png"
        backgroundImageOpacity = 0.18
        backgroundImageStretchMode = "uniformToFill"
        backgroundImageAlignment = "bottom"
    })
    schemes = @(@{
        name = "Claude"
        background = "#1A1528"; foreground = "#E8E3F5"; cursorColor = "#FF2A6D"; selectionBackground = "#495495"
        black = "#262335"; red = "#FE4450"; green = "#72F1B8"; yellow = "#FEDE5D"
        blue = "#2EE2FA"; purple = "#B967FF"; cyan = "#36F9F6"; white = "#E8E3F5"
        brightBlack = "#848BBD"; brightRed = "#FF2A6D"; brightGreen = "#A6FFD6"; brightYellow = "#FFF59D"
        brightBlue = "#8D98FC"; brightPurple = "#D06FF3"; brightCyan = "#9EFFFD"; brightWhite = "#FFFFFF"
    })
}
$dir = Join-Path $env:LOCALAPPDATA "Microsoft\Windows Terminal\Fragments\claude-code-launcher"
New-Item -ItemType Directory -Force -Path $dir | Out-Null
[IO.File]::WriteAllText((Join-Path $dir "claude-code-launcher.json"), ($fragment | ConvertTo-Json -Depth 5))
Write-Host "Done. Restart Windows Terminal and open the Claude profile from the tab dropdown."
