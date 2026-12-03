param(
    [ValidateRange(1,65535)][int]$AppPort = 8790,
    [switch]$Native,
    [switch]$TestModels,
    [switch]$NoConnect,
    [switch]$Restart
)
$ErrorActionPreference = 'Stop'
$projectRoot = Split-Path -Parent $PSScriptRoot
$bridgeRoot = Join-Path $projectRoot '.tools/codex-bridge'
$binary = Join-Path $projectRoot 'target/debug/researchops.exe'
if (-not (Test-Path -LiteralPath $binary)) { throw 'Run ./scripts/dev.ps1 build first.' }
$codex = (Get-Command codex.exe -ErrorAction Stop).Source
New-Item -ItemType Directory -Force -Path $bridgeRoot | Out-Null
# This directory contains a local bridge secret, never Codex OAuth credentials.
$identity = [Security.Principal.WindowsIdentity]::GetCurrent().Name
& icacls $bridgeRoot /inheritance:r /grant:r "${identity}:(OI)(CI)F" | Out-Null
if ($LASTEXITCODE -ne 0) { throw 'Could not restrict bridge directory permissions.' }
$tokenFile = Join-Path $bridgeRoot 'token'
if (-not (Test-Path -LiteralPath $tokenFile)) {
    $random = [byte[]]::new(32)
    [Security.Cryptography.RandomNumberGenerator]::Fill($random)
    [IO.File]::WriteAllText($tokenFile, [Convert]::ToHexString($random))
}
$token = (Get-Content -LiteralPath $tokenFile -Raw).Trim()
$headers = @{ Authorization = "Bearer $token" }
$pidFile = Join-Path $bridgeRoot 'pid'
$bridgeBinary = Join-Path $bridgeRoot 'researchops-bridge.exe'
$workspace = Join-Path $bridgeRoot 'empty-workspace'
$process = $null
if (Test-Path -LiteralPath $pidFile) {
    $previous = Get-Process -Id ([int](Get-Content -LiteralPath $pidFile)) -ErrorAction SilentlyContinue
    if ($previous -and $previous.Path -eq $bridgeBinary) {
        if ($Restart) {
            # The bridge refuses shutdown while busy, then closes admission atomically.
            $null = Invoke-RestMethod 'http://127.0.0.1:8791/shutdown' -Method Post -Headers $headers -TimeoutSec 5
            if (-not $previous.WaitForExit(10000)) { throw 'Bridge is still stopping; it was not forcibly killed.' }
        } else { $process = $previous }
    }
}
if (-not $process) {
Copy-Item -LiteralPath $binary -Destination $bridgeBinary -Force
$arguments = @('codex-bridge', '--executable', ('"' + $codex + '"'), '--token-file', ('"' + $tokenFile + '"'), '--workspace', ('"' + $workspace + '"'))
$process = Start-Process -FilePath $bridgeBinary -ArgumentList $arguments -WindowStyle Hidden -PassThru `
    -RedirectStandardOutput (Join-Path $bridgeRoot 'stdout.log') -RedirectStandardError (Join-Path $bridgeRoot 'stderr.log')
[IO.File]::WriteAllText($pidFile, [string]$process.Id)
}
$status = $null
for ($attempt = 0; $attempt -lt 20; $attempt++) {
    try { $status = Invoke-RestMethod 'http://127.0.0.1:8791/status' -Headers $headers -TimeoutSec 20; break }
    catch {
        if ($_.Exception.Response) { throw 'Codex account check failed: verify ChatGPT login, allowance, additional credits and model access. No paid API fallback occurred.' }
        if ($process.HasExited) { throw 'Codex bridge exited. Check its local stderr.log.' }
        Start-Sleep -Milliseconds 250
    }
}
if (-not $status) { throw 'Codex bridge could not verify ChatGPT login and included allowance.' }
if (-not ($status.models -contains 'gpt-6-luna')) { throw 'Default Codex model is unavailable. Select an account-eligible model explicitly.' }
Write-Output 'Codex ChatGPT account and included allowance verified. OAuth stays on the host.'
if (-not $NoConnect) {
    $base = "http://127.0.0.1:$AppPort"
    $config = Invoke-RestMethod "$base/api/job-research/connections"
    $bridgeHost = if ($Native) { '127.0.0.1' } else { 'host.docker.internal' }
    $body = @{ provider='codex';base_url="http://${bridgeHost}:8791/v1";researcher_model='gpt-6-luna';verifier_model='gpt-6-luna';api_key=$token } | ConvertTo-Json -Compress
    $appHeaders = @{ 'X-ResearchOps-CSRF'=$config.csrf }
    $null = Invoke-RestMethod "$base/api/connection" -Method Post -ContentType 'application/json' -Headers $appHeaders -Body $body
    Write-Output 'ResearchOps Codex connection selected. Brave search remains separate.'
    if ($TestModels) {
        $tested = Invoke-RestMethod "$base/api/connection/test" -Method Post -ContentType 'application/json' -Headers $appHeaders -Body '{}' -TimeoutSec 65
        if (-not $tested.tested) { throw 'Model verification did not complete.' }
        Write-Output 'Researcher and Verifier synthetic JSON calls both passed.'
    }
}
