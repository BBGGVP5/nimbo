<#
.SYNOPSIS
Measures desktop cold-start time and idle memory for the Nimbo desktop binary.

.DESCRIPTION
Launches the target executable `-Runs` times, records how long it takes for the main window to
appear, samples working set / private bytes after `-SettleSeconds`, then stops the process it
started. Refuses to run while another Nimbo UI process is alive, because that would measure an
already-warm instance instead of a cold start.

Results are emitted as one JSON object per run plus a summary line, so a baseline can be diffed.

.PARAMETER Exe
Path to Nimbo.exe. Defaults to the installed app, then to the workspace release build.

.PARAMETER Runs
Number of cold starts. Default 3.

.PARAMETER SettleSeconds
Idle time before the memory sample. Default 60.

.EXAMPLE
pwsh -File tools/perf/measure-desktop-startup.ps1 -Runs 3
#>
param(
    [string]$Exe = "",
    [int]$Runs = 3,
    [int]$SettleSeconds = 60,
    [int]$WindowTimeoutSeconds = 30
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)

function Resolve-Exe {
    param([string]$Requested)
    if ($Requested) {
        if (-not (Test-Path $Requested)) { throw "Executable not found: $Requested" }
        return (Resolve-Path $Requested).Path
    }
    $candidates = @(
        (Join-Path $env:LOCALAPPDATA "Programs\Nimbo\Nimbo.exe"),
        "C:\Program Files\Nimbo\Nimbo.exe",
        (Join-Path $root "target\release\nimbo.exe"),
        (Join-Path $root "target\release\Nimbo.exe"),
        (Join-Path $root "apps\ui\src-tauri\target\release\nimbo.exe"),
        (Join-Path $root "apps\ui\src-tauri\target\release\Nimbo.exe")
    )
    foreach ($candidate in $candidates) {
        if (Test-Path $candidate) { return $candidate }
    }
    throw "No Nimbo.exe found. Build the desktop app or pass -Exe."
}

$resolved = Resolve-Exe -Requested $Exe
$running = @(Get-Process -Name "Nimbo" -ErrorAction SilentlyContinue)
if ($running.Count -gt 0) {
    throw "Nimbo is already running (pid $($running.Id -join ', ')). Close it so a cold start can be measured."
}

$helper = @(Get-Process -Name "nimbo-svc" -ErrorAction SilentlyContinue)
Write-Host "exe: $resolved"
Write-Host ("helper service: " + $(if ($helper.Count -gt 0) { "running (pid $($helper[0].Id))" } else { "not running" }))
Write-Host ("os: " + [System.Environment]::OSVersion.VersionString + "; cores: " + [System.Environment]::ProcessorCount)

$results = @()
for ($run = 1; $run -le $Runs; $run++) {
    $started = Get-Date
    $process = Start-Process -FilePath $resolved -PassThru
    $windowMs = $null
    $deadline = $started.AddSeconds($WindowTimeoutSeconds)
    while ((Get-Date) -lt $deadline) {
        Start-Sleep -Milliseconds 100
        $process.Refresh()
        if ($process.HasExited) { break }
        if ($process.MainWindowHandle -ne [IntPtr]::Zero) {
            $windowMs = [math]::Round(((Get-Date) - $started).TotalMilliseconds, 1)
            break
        }
    }

    if ($process.HasExited) {
        throw "Nimbo exited during run $run (exit code $($process.ExitCode))"
    }

    $idleStart = Get-Date
    Start-Sleep -Seconds $SettleSeconds
    $process.Refresh()
    $sample = [pscustomobject]@{
        run          = $run
        exe          = $resolved
        windowMs     = $windowMs
        settleSec    = [math]::Round(((Get-Date) - $idleStart).TotalSeconds, 1)
        workingSetMb = [math]::Round($process.WorkingSet64 / 1MB, 1)
        privateMb    = [math]::Round($process.PrivateMemorySize64 / 1MB, 1)
        cores        = [System.Environment]::ProcessorCount
        timestamp    = (Get-Date).ToString("o")
    }
    $results += $sample
    $sample | ConvertTo-Json -Compress
    Stop-Process -Id $process.Id -Force
    Start-Sleep -Seconds 3
}

$measured = $results | Where-Object { $null -ne $_.windowMs }
$summary = [pscustomobject]@{
    runs          = $Runs
    windowSamples = $measured.Count
    windowP50Ms   = if ($measured.Count -gt 0) { ($measured.windowMs | Sort-Object)[[int](($measured.Count - 1) * 0.5)] } else { $null }
    workingSetMb  = ($results.workingSetMb | Measure-Object -Average).Average
    privateMb     = ($results.privateMb | Measure-Object -Average).Average
}
$summary | ConvertTo-Json -Compress
