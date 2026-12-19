param([string]$Name, [switch]$FromSource)
$ErrorActionPreference = "Stop"
$root = $PSScriptRoot
$target = "x86_64-pc-windows-msvc"
$baseUrl = "https://github.com/BaranDev/claude-code-launcher/releases/latest/download"
$binDir = Join-Path $root "bin"
$binary = Join-Path $binDir "claude-launcher.exe"

function Test-DownloadedBinary($work) {
    $file = Join-Path $work "claude-launcher.exe"
    $sums = Get-Content -LiteralPath (Join-Path $work "SHA256SUMS")
    $line = $sums | Where-Object { ($_ -split "\s+\*?")[1] -eq "claude-launcher-$target.exe" } | Select-Object -First 1
    if (-not $line) { return "no checksum listed for this platform" }
    $expected = ($line -split "\s+")[0]
    if ((Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash -ne $expected) { return "checksum mismatch" }
    $version = & $file --version 2>$null
    if (-not ("$version" -like "claude-launcher *")) { return "the downloaded file does not run" }
    return $null
}

function Install-FromRelease {
    $work = Join-Path $binDir (".download." + [guid]::NewGuid().ToString("N"))
    New-Item -ItemType Directory -Force -Path $work | Out-Null
    $previous = $ProgressPreference
    $ProgressPreference = "SilentlyContinue"
    try {
        Invoke-WebRequest -Uri "$baseUrl/claude-launcher-$target.exe" -OutFile (Join-Path $work "claude-launcher.exe") -UseBasicParsing
        Invoke-WebRequest -Uri "$baseUrl/SHA256SUMS" -OutFile (Join-Path $work "SHA256SUMS") -UseBasicParsing
        $problem = Test-DownloadedBinary $work
        if ($problem) { Write-Warning "$problem, building from source"; return $false }
        Move-Item -LiteralPath (Join-Path $work "claude-launcher.exe") -Destination $binary -Force
        return $true
    } catch {
        Write-Warning "download failed ($($_.Exception.Message)), building from source"
        return $false
    } finally {
        $ProgressPreference = $previous
        Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue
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
    $staged = "$binary.new"
    Copy-Item -LiteralPath (Join-Path $root "target\release\claude-launcher.exe") -Destination $staged -Force
    Move-Item -LiteralPath $staged -Destination $binary -Force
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
