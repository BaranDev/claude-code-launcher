$ErrorActionPreference = "Stop"

function Get-ReleaseSettings {
    $base = $env:CLAUDE_LAUNCHER_BASE_URL
    if (-not $base) { $base = "https://github.com/BaranDev/claude-code-launcher/releases/latest/download" }
    $subkey = $env:CLAUDE_LAUNCHER_PATH_SUBKEY
    if (-not $subkey) { $subkey = "Environment" }
    return @{
        Target = "x86_64-pc-windows-msvc"
        BaseUrl = $base.TrimEnd("/")
        PathSubkey = $subkey
        InstallDir = Join-Path $env:LOCALAPPDATA "Programs\claude-launcher"
    }
}

function Test-DownloadedBinary($work, $target) {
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

function Get-VerifiedDownload($settings, $work) {
    $previous = $ProgressPreference
    $ProgressPreference = "SilentlyContinue"
    try {
        Invoke-WebRequest -Uri "$($settings.BaseUrl)/claude-launcher-$($settings.Target).exe" -OutFile (Join-Path $work "claude-launcher.exe") -UseBasicParsing
        Invoke-WebRequest -Uri "$($settings.BaseUrl)/SHA256SUMS" -OutFile (Join-Path $work "SHA256SUMS") -UseBasicParsing
    } catch {
        throw "install failed: download failed ($($_.Exception.Message))"
    } finally {
        $ProgressPreference = $previous
    }
    $problem = Test-DownloadedBinary $work $settings.Target
    if ($problem) { throw "install failed: $problem" }
}

function Test-AsideName($base, $candidate) {
    return $candidate -cmatch ("^" + [regex]::Escape($base) + "(\.[0-9a-f]{8})?\.old$")
}

function Remove-AsideFiles($target) {
    $folder = Split-Path -Parent $target
    $base = Split-Path -Leaf $target
    $files = Get-ChildItem -LiteralPath $folder -File -Force -ErrorAction SilentlyContinue
    foreach ($file in $files) {
        if (Test-AsideName $base $file.Name) { Remove-Item -LiteralPath $file.FullName -Force -ErrorAction SilentlyContinue }
    }
}

function Get-AsideName($target) {
    $old = "$target.old"
    Remove-Item -LiteralPath $old -Force -ErrorAction SilentlyContinue
    if (-not (Test-Path -LiteralPath $old)) { return $old }
    do {
        $unique = "$target." + [guid]::NewGuid().ToString("N").Substring(0, 8) + ".old"
    } while (Test-Path -LiteralPath $unique)
    return $unique
}

function Set-InstalledFile($source, $target) {
    $aside = $null
    $hadTarget = Test-Path -LiteralPath $target
    try {
        if ($hadTarget) {
            $aside = Get-AsideName $target
            Move-Item -LiteralPath $target -Destination $aside -Force
        }
        Copy-Item -LiteralPath $source -Destination $target -Force
    } catch {
        if ($aside -and -not (Test-Path -LiteralPath $target)) {
            Move-Item -LiteralPath $aside -Destination $target -Force -ErrorAction SilentlyContinue
        }
        throw "install failed: could not replace $target ($($_.Exception.Message))"
    }
}

function Copy-IntoInstallDir($settings, $work) {
    New-Item -ItemType Directory -Force -Path $settings.InstallDir | Out-Null
    $downloaded = Join-Path $work "claude-launcher.exe"
    foreach ($name in "claude-launcher.exe", "ccl.exe") {
        Set-InstalledFile $downloaded (Join-Path $settings.InstallDir $name)
    }
    foreach ($name in "claude-launcher.exe", "ccl.exe") {
        Remove-AsideFiles (Join-Path $settings.InstallDir $name)
    }
}

function Test-PathHasEntry($pathValue, $entry) {
    $wanted = $entry.TrimEnd("\")
    foreach ($part in ($pathValue -split ";")) {
        if ($part.TrimEnd("\") -ieq $wanted) { return $true }
    }
    return $false
}

function Send-EnvironmentChange {
    Add-Type -Namespace ClaudeLauncher -Name Native -MemberDefinition @'
[DllImport("user32.dll", CharSet = CharSet.Auto, SetLastError = true)]
public static extern IntPtr SendMessageTimeout(IntPtr hWnd, uint Msg, UIntPtr wParam, string lParam, uint fuFlags, uint uTimeout, out UIntPtr lpdwResult);
'@
    $result = [UIntPtr]::Zero
    [void][ClaudeLauncher.Native]::SendMessageTimeout([IntPtr]0xffff, 0x1A, [UIntPtr]::Zero, "Environment", 2, 5000, [ref]$result)
}

function Add-ToUserPath($settings) {
    $key = Get-Item -LiteralPath "HKCU:\$($settings.PathSubkey)"
    $current = [string]$key.GetValue("Path", "", "DoNotExpandEnvironmentNames")
    if (-not (Test-PathHasEntry $current $settings.InstallDir)) {
        $kind = "ExpandString"
        if ($key.GetValueNames() -contains "Path") { $kind = $key.GetValueKind("Path").ToString() }
        $joined = $settings.InstallDir
        if ($current) { $joined = $current.TrimEnd(";") + ";" + $settings.InstallDir }
        Set-ItemProperty -LiteralPath "HKCU:\$($settings.PathSubkey)" -Name "Path" -Value $joined -Type $kind
        if ($settings.PathSubkey -eq "Environment") { Send-EnvironmentChange }
    }
    if (-not (Test-PathHasEntry $env:Path $settings.InstallDir)) { $env:Path = $env:Path.TrimEnd(";") + ";" + $settings.InstallDir }
}

function Install-Launcher {
    $settings = Get-ReleaseSettings
    $work = Join-Path $env:TEMP ("claude-launcher." + [guid]::NewGuid().ToString("N"))
    New-Item -ItemType Directory -Force -Path $work | Out-Null
    try {
        Get-VerifiedDownload $settings $work
        Copy-IntoInstallDir $settings $work
    } finally {
        Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue
    }
    Add-ToUserPath $settings
    if (-not (Get-Command claude -ErrorAction SilentlyContinue)) { Write-Warning "claude not found on PATH" }
    Write-Host "Installed. Run: ccl"
}

Install-Launcher
