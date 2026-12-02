# Measures the idle memory of the whole app (our process + every WebView2 process it owns).
# Usage: powershell -File scripts/measure-idle.ps1 -Exe target\release\gp-discord.exe
param([Parameter(Mandatory = $true)][string]$Exe, [int]$Seconds = 25)

$ErrorActionPreference = 'Stop'
$dataDir = Join-Path $env:APPDATA 'com.gp.discord-switcher'
New-Item -ItemType Directory -Force -Path $dataDir | Out-Null
$env:DISCORD_IPC_PATH = '\\.\pipe\gp-measure-nonexistent'   # never touch a real Discord

function Get-Tree($rootPid) {
  $all = Get-CimInstance Win32_Process
  $ids = @($rootPid); $queue = @($rootPid)
  while ($queue.Count) {
    $cur = $queue[0]; $queue = $queue[1..($queue.Count)]
    foreach ($c in ($all | Where-Object { $_.ParentProcessId -eq $cur })) { $ids += $c.ProcessId; $queue += $c.ProcessId }
  }
  $ids
}

foreach ($overlay in @($false, $true)) {
  @{ overlay = @{ enabled = $overlay } } | ConvertTo-Json | Set-Content (Join-Path $dataDir 'settings.json')
  $p = Start-Process -FilePath $Exe -ArgumentList '--hidden' -PassThru
  Start-Sleep -Seconds $Seconds
  $procs = Get-Tree $p.Id | ForEach-Object { Get-Process -Id $_ -ErrorAction SilentlyContinue }
  $ws = ($procs | Measure-Object WorkingSet64 -Sum).Sum / 1MB
  $priv = ($procs | Measure-Object PrivateMemorySize64 -Sum).Sum / 1MB
  "overlay=$overlay  processes=$($procs.Count)  workingSet=$([math]::Round($ws))MB  private=$([math]::Round($priv))MB"
  Stop-Process -Id $p.Id -Force
  Get-Tree $p.Id | Out-Null
  Start-Sleep -Seconds 3
}
