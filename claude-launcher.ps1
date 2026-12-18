[Console]::OutputEncoding = [Text.Encoding]::UTF8
$bundled = Join-Path $PSScriptRoot "bin\claude-launcher.exe"
$launcher = if (Test-Path -LiteralPath $bundled) { $bundled } else { "claude-launcher.exe" }
$pick = & $launcher
if (-not $pick) { return }
$kind, $dir, $id = "$pick" -split "`t"
Set-Location -LiteralPath $dir
if ($kind -eq "resume") { claude --resume $id } else { claude }
