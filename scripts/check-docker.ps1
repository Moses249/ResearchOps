#requires -Version 7.2
param([string]$Docker = 'docker', [switch]$SkipBuild)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$project = 'researchops-check-' + [guid]::NewGuid().ToString('N')
$work = Join-Path ([IO.Path]::GetTempPath()) $project
$config = Join-Path $work 'compose.json'
$canary = [guid]::NewGuid().ToString('N')
$canaryPaths = @('private', 'data', '.tools') | ForEach-Object { Join-Path $root "$_/docker-canary-$canary.txt" }
$canaryPaths += Join-Path $root ".env.docker-canary-$canary"
$started = $false
function Run-Docker([string[]]$Arguments) {
    $result = & $Docker @Arguments
    if ($LASTEXITCODE -ne 0) { throw "Docker command failed: $($Arguments[0])" }
    return $result
}
function Assert($Condition, [string]$Message) { if (-not $Condition) { throw $Message } }
function Compose([string[]]$Arguments) { Run-Docker (@('compose', '--project-directory', $root, '-p', $project, '-f', $config) + $Arguments) }
function Container-Info { return (Run-Docker @('inspect', (Compose @('ps','-q','app')))) | ConvertFrom-Json | Select-Object -First 1 }
function App-Base {
    $info = Container-Info
    $binding = $info.NetworkSettings.Ports.'8790/tcp'[0]
    Assert ($binding.HostIp -eq '127.0.0.1') 'App port is not loopback-only'
    return "http://127.0.0.1:$($binding.HostPort)"
}
function Request([string]$Path, [string]$Method = 'GET', $Body = $null, [hashtable]$Headers = @{}) {
    $params = @{ Uri = "$script:base$Path"; Method = $Method; Headers = $Headers; TimeoutSec = 20; SkipHttpErrorCheck = $true }
    if ($null -ne $Body) { $params.ContentType = 'application/json'; $params.Body = $Body | ConvertTo-Json -Depth 25 -Compress }
    return Invoke-WebRequest @params
}
function Expect-Json($Response, [int]$Status = 200) {
    Assert ($Response.StatusCode -eq $Status) "Unexpected HTTP status: $($Response.StatusCode), expected $Status at $($Response.BaseResponse.RequestMessage.RequestUri.AbsolutePath): $($Response.Content)"
    return $Response.Content | ConvertFrom-Json
}
Push-Location $root
try {
    New-Item -ItemType Directory -Path $work -Force | Out-Null
    foreach ($path in $canaryPaths) {
        New-Item -ItemType Directory -Path (Split-Path -Parent $path) -Force | Out-Null
        [IO.File]::WriteAllText($path, $canary)
    }
    $audit = Join-Path $work 'audit'
    Run-Docker @('build', '--target', 'context-audit', '--output', "type=local,dest=$audit", '.') | Out-Host
    foreach ($forbidden in @('private', 'data', '.tools', '.git', '.env')) {
        Assert (-not (Test-Path -LiteralPath (Join-Path $audit "context/$forbidden"))) "Forbidden build context entry: $forbidden"
    }
    foreach ($file in (Get-ChildItem -LiteralPath $audit -Recurse -File)) {
        Assert (-not [IO.File]::ReadAllText($file.FullName).Contains($canary)) 'Secret canary entered build context'
    }
    if (-not $SkipBuild) { Run-Docker @('build','--target','runtime','-t','researchops-app:latest','.') | Out-Host }
    $settings = (Run-Docker @('compose','-p',$project,'-f',(Join-Path $root 'compose.yaml'),'config','--format','json')) | ConvertFrom-Json
    $settings.services.app.PSObject.Properties.Remove('build')
    $settings.services.app | Add-Member -NotePropertyName image -NotePropertyValue 'researchops-app:latest' -Force
    $settings.services.app.ports[0].published = '0'
    $settings | ConvertTo-Json -Depth 30 | Set-Content -LiteralPath $config -Encoding utf8
    $started = $true
    Compose @('up','-d','--wait','--wait-timeout','90') | Out-Host
    $script:base = App-Base
    Assert ((Expect-Json (Request '/health')).status -eq 'ok') 'Health failed'
    Assert ((Request '/').Content.Contains('Follow the evidence.')) 'Home page missing'
    $info = Container-Info
    Assert ($info.Config.User -eq '10001:10001') 'Runtime user changed'
    Assert ($info.HostConfig.ReadonlyRootfs -and -not $info.HostConfig.Privileged) 'Root filesystem or privilege changed'
    Assert ($info.HostConfig.CapDrop -contains 'ALL') 'Capabilities not dropped'
    Assert (($info.HostConfig.SecurityOpt -join ',') -match 'no-new-privileges') 'Privilege escalation not blocked'
    Assert ($info.HostConfig.NetworkMode -ne 'host') 'Host networking enabled'
    Assert (-not ($info.Mounts | Where-Object { $_.Type -eq 'bind' })) 'Unexpected host bind mount'
    $container = $info.Id
    Assert ((Run-Docker @('exec',$container,'id','-u')) -eq '10001') 'Actual runtime is root'
    Run-Docker @('exec',$container,'sh','-c','test ! -e /build && test ! -e /private && test ! -e /var/run/docker.sock') | Out-Host
    $cfg = Expect-Json (Request '/api/job-research/connections')
    $headers = @{ Origin = $base; 'X-ResearchOps-CSRF' = $cfg.csrf }
    Assert ((Request '/api/job-research/runs' 'POST' @{role='kr_daily'}).StatusCode -eq 403) 'Tokenless mutation accepted'
    Assert ((Request '/api/job-research/runs' 'POST' @{role='kr_daily'} @{ Origin='https://attacker.invalid'; 'X-ResearchOps-CSRF'=$cfg.csrf }).StatusCode -eq 403) 'Wrong Origin accepted'
    Assert ((Request '/api/job-research/runs' 'POST' @{role='kr_daily'} @{ Host='attacker.invalid'; 'X-ResearchOps-CSRF'=$cfg.csrf }).StatusCode -eq 403) 'Wrong Host accepted'
    $job = Expect-Json (Request '/api/job-research/runs' 'POST' @{role='kr_daily'} $headers)
    $testProfile = Get-Content (Join-Path $root 'docs/integrations/job-profile.example.json') -Raw | ConvertFrom-Json
    $testProfile.project_ref = 'x' * 20
    $null = Expect-Json (Request '/api/job-research/connections/profile' 'PUT' $testProfile $headers)
    $null = Expect-Json (Request '/api/job-research/connections/mail' 'PUT' @{client_id='fixture-client';client_secret='fixture-secret'} $headers)
    $oauth = Expect-Json (Request '/api/job-research/oauth/google/start' 'POST' @{} $headers)
    $decoded = [uri]::UnescapeDataString($oauth.authorization_url)
    Assert ($decoded.Contains("redirect_uri=$base/api/job-research/oauth/google/callback")) 'OAuth callback port differs from published localhost port'
    $null = Expect-Json (Request '/api/job-research/connections/search' 'PUT' @{key=$canary} $headers)
    Assert (-not (Request '/api/job-research/connections').Content.Contains($canary)) 'Connection response leaked secret'
    $spec = Get-Content (Join-Path $root 'examples/research.json') -Raw | ConvertFrom-Json
    $run = Expect-Json (Request '/api/runs' 'POST' $spec) 201
    $worked = Expect-Json (Request "/api/runs/$($run.id)/work" 'POST' @{})
    Assert ($worked.processed -eq 3) 'Synthetic evidence workflow did not execute'
    $report = (Request "/api/runs/$($run.id)/report").Content
    Assert ($report.Contains('**Gap:**')) 'Expected real evidence gap missing'
    Compose @('down') | Out-Host
    Compose @('up','-d','--wait','--wait-timeout','90') | Out-Host
    $script:base = App-Base
    Assert ((Request "/api/runs/$($run.id)/report").Content -eq $report) 'Report changed or disappeared after recreation'
    Assert ((Expect-Json (Request "/api/job-research/runs/$($job.id)")).id -eq $job.id) 'Job history disappeared after recreation'
    $restored = Expect-Json (Request '/api/job-research/connections')
    Assert (-not $restored.search.configured -and -not $restored.profile -and -not $restored.mail.configured) 'Session credentials unexpectedly persisted'
    Assert ($restored.csrf -ne $cfg.csrf) 'Session CSRF token was reused after recreation'
    Write-Host 'PASS: Docker health, loopback port, nonroot/security, context canaries, CSRF/Origin/Host, callback, actual report persistence and session reset.'
} finally {
    if ($started -and $project -match '^researchops-check-[a-f0-9]{32}$') { Compose @('down','--volumes','--remove-orphans') | Out-Host }
    foreach ($path in $canaryPaths) { if (Test-Path -LiteralPath $path) { Remove-Item -LiteralPath $path -Force } }
    $resolvedWork = [IO.Path]::GetFullPath($work)
    $tempRoot = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd([IO.Path]::DirectorySeparatorChar) + [IO.Path]::DirectorySeparatorChar
    if ($resolvedWork.StartsWith($tempRoot, [StringComparison]::OrdinalIgnoreCase) -and (Split-Path $resolvedWork -Leaf) -eq $project -and (Test-Path -LiteralPath $resolvedWork)) { Remove-Item -LiteralPath $resolvedWork -Recurse -Force }
    Pop-Location
}
