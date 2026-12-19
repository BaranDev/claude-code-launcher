[Console]::OutputEncoding = [Text.Encoding]::UTF8
$bundled = Join-Path $PSScriptRoot "bin\claude-launcher.exe"
$launcher = if (Test-Path -LiteralPath $bundled) { $bundled } else { "claude-launcher.exe" }
$pick = & $launcher
if (-not $pick) { return }
$kind, $dir, $id = "$pick" -split "`t"
Set-Location -LiteralPath $dir
$claudeArgs = @()
if ($kind -eq "resume") { $claudeArgs = @("--resume", $id) }
$tabHooks = Join-Path $HOME ".claude\launcher\tab-hooks.json"
if (-not (Test-Path -LiteralPath $tabHooks)) { claude @claudeArgs; return }
$previousTitleSetting = $env:CLAUDE_CODE_DISABLE_TERMINAL_TITLE
$env:CLAUDE_CODE_DISABLE_TERMINAL_TITLE = "1"
try { claude --settings $tabHooks @claudeArgs }
finally {
  $env:CLAUDE_CODE_DISABLE_TERMINAL_TITLE = $previousTitleSetting
  $esc = [char]27
  $bel = [char]7
  [Console]::Out.Write("$esc]9;4;0;0$bel$esc]2;$bel")
}
