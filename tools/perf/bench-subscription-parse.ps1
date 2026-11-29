<#
.SYNOPSIS
Runs the subscription parse benchmark for the Rust crate and the shared Kotlin parser.

.DESCRIPTION
Both implementations parse the same 50-node fixture (`tools/perf/fixtures/subscription-50.links`),
base64-encoded the way subscription panels deliver it. Results are printed as JSON lines so a
baseline can be recorded and compared later without re-interpreting free-form output.

.PARAMETER Iterations
Iterations reported by the Rust benchmark. The Kotlin benchmark uses its own compiled constant.

.PARAMETER SkipKotlin
Only run the Rust benchmark (useful when the Gradle daemon is busy).

.EXAMPLE
pwsh -File tools/perf/bench-subscription-parse.ps1
#>
param(
    [int]$Iterations = 100,
    [switch]$SkipKotlin
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
Push-Location $root
try {
    Write-Host "== Rust (nimbo-subscription) ==" -ForegroundColor Cyan
    $rustArgs = @("run", "--release", "--quiet", "-p", "nimbo-subscription", "--example", "bench_parse")
    if ($Iterations -ne 100) {
        Write-Warning "Rust bench uses a compiled iteration count (100); -Iterations only affects reporting."
    }
    $rustOutput = & cargo @rustArgs 2>&1
    if ($LASTEXITCODE -ne 0) {
        $rustOutput | ForEach-Object { Write-Host $_ }
        throw "Rust subscription benchmark failed (exit $LASTEXITCODE)"
    }
    $rustOutput | ForEach-Object { Write-Host $_ }

    $sharedJson = Join-Path $root "shared/build/perf/subscription-parse.json"
    if (-not $SkipKotlin) {
        Write-Host "`n== Shared Kotlin (JVM) ==" -ForegroundColor Cyan
        if (Test-Path $sharedJson) { Remove-Item $sharedJson -Force }
        & .\gradlew.bat :shared:desktopTest --tests "com.danila.nimbo.shared.subscription.SubscriptionParseBenchmarkTest" -q
        if ($LASTEXITCODE -ne 0) { throw "Kotlin subscription benchmark failed (exit $LASTEXITCODE)" }
        if (-not (Test-Path $sharedJson)) { throw "Kotlin benchmark did not write $sharedJson" }
        Get-Content $sharedJson | ForEach-Object { Write-Host $_ }
    }

    Write-Host "`n== Summary ==" -ForegroundColor Cyan
    if (Test-Path $sharedJson) {
        Get-Content $sharedJson | ForEach-Object { Write-Host $_ }
    }
}
finally {
    Pop-Location
}
