# Adds a "Claude" profile and color scheme to Windows Terminal that opens the launcher.
# Usage: .\install.ps1 [-Name "YourName"]
param([string]$Name)
$ErrorActionPreference = "Stop"
$root = $PSScriptRoot

foreach ($tool in "python", "claude") {
    if (-not (Get-Command $tool -ErrorAction SilentlyContinue)) { Write-Warning "$tool not found on PATH" }
}
if (-not (Get-Command fzf -ErrorAction SilentlyContinue) -and -not (Test-Path "C:\Program Files\fzf\bin\fzf.exe")) {
    winget install --id junegunn.fzf --exact
}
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
