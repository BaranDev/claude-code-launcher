# Windows entry point. Runs the picker, then starts claude in the chosen folder
# from this shell so the folder change sticks after claude exits.
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$pick = python -I (Join-Path $PSScriptRoot "claude_launcher.py")
if (-not $pick) { return }
$kind, $dir, $id = "$pick" -split "`t"
Set-Location -LiteralPath $dir
if ($kind -eq "resume") { claude --resume $id } else { claude }
