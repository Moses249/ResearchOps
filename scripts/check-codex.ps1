# Real, synthetic model checks consume a small amount of the signed-in Codex allowance.
param(
    [string]$Base = 'http://127.0.0.1:8898',
    [ValidateSet('127.0.0.1', 'host.docker.internal')][string]$BridgeHost = '127.0.0.1',
    [switch]$TestModels
)
$ErrorActionPreference = 'Stop'
$address = [Uri]$Base
if ($address.Scheme -ne 'http' -or $address.Host -notin @('localhost','127.0.0.1') -or $address.AbsolutePath -ne '/' -or $address.UserInfo -or $address.Query -or $address.Fragment) { throw 'Use a local dashboard HTTP origin.' }
$root = Split-Path -Parent $PSScriptRoot
$token = (Get-Content (Join-Path $root '.tools/codex-bridge/token') -Raw).Trim()
$state = Invoke-RestMethod "$Base/api/job-research/connections"
$headers = @{ 'X-ResearchOps-CSRF'=$state.csrf }
$body = @{provider='codex';base_url="http://${BridgeHost}:8791/v1";researcher_model='gpt-6-luna';verifier_model='gpt-6-luna';api_key=$token}|ConvertTo-Json -Compress
function Assert-Rejected([string]$Path, [hashtable]$RequestHeaders, [string]$Body) {
    $response = Invoke-WebRequest "$Base$Path" -Method Post -ContentType 'application/json' -Headers $RequestHeaders -Body $Body -SkipHttpErrorCheck
    if ([int]$response.StatusCode -lt 400) { throw "Unsafe request accepted: $Path" }
}
Assert-Rejected '/api/connection' @{} $body
$badOrigin = @{ 'X-ResearchOps-CSRF'=$state.csrf;Origin='https://attacker.invalid' }
Assert-Rejected '/api/connection' $badOrigin $body
Assert-Rejected '/api/connection' $headers ($body.Replace("http://${BridgeHost}:8791/v1", 'https://attacker.invalid/v1'))
$connected = Invoke-RestMethod "$Base/api/connection" -Method Post -ContentType 'application/json' -Headers $headers -Body $body
if ($connected.provider -ne 'codex' -or $connected.tested) { throw 'Connection selection must remain untested.' }
if (($connected|ConvertTo-Json -Compress).Contains($token)) { throw 'Bridge secret appeared in the connection response.' }
Assert-Rejected '/api/connection/test' @{} '{}'
Assert-Rejected '/api/connection/test' $badOrigin '{}'
$test = @{model='gpt-6-luna';messages=@(@{role='system';content='Return {"ok":true}'},@{role='user';content='{}'})}|ConvertTo-Json -Depth 5 -Compress
$response = Invoke-WebRequest 'http://127.0.0.1:8791/v1/chat/completions' -Method Post -ContentType 'application/json' -Body $test -SkipHttpErrorCheck
if ([int]$response.StatusCode -ne 401) { throw 'Anonymous bridge request was not rejected.' }
$response = Invoke-WebRequest 'http://127.0.0.1:8791/status' -Headers @{Authorization="Bearer $token";Origin='http://127.0.0.1:8790'} -SkipHttpErrorCheck
if ([int]$response.StatusCode -ne 401) { throw 'Browser-origin bridge request was not rejected.' }
Write-Output 'PASS: selection untested, secret redacted, CSRF/Origin/remote-host/anonymous negatives.'
if ($TestModels) {
    $tested = Invoke-RestMethod "$Base/api/connection/test" -Method Post -ContentType 'application/json' -Headers $headers -Body '{}' -TimeoutSec 65
    if (-not $tested.tested) { throw 'Both-role connection test failed.' }
    $reread = Invoke-RestMethod "$Base/api/connection"
    if (-not $reread.tested -or $reread.provider -ne 'codex') { throw 'Verified connection was not read back.' }
    Write-Output 'PASS: actual Researcher and Verifier synthetic JSON calls, tested state readback.'
}
