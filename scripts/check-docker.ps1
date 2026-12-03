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
function Compose([string[]]$Arguments) { Run-Docker (@('compose', '--project-directory', $root, '-p', $project, '-f', $config, '--profile', 'local') + $Arguments) }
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
    $settings = (Run-Docker @('compose','-p',$project,'-f',(Join-Path $root 'compose.yaml'),'--profile','local','config','--format','json')) | ConvertFrom-Json
    foreach ($service in @('app','key-init','local-secrets-init')) {
        $settings.services.$service.PSObject.Properties.Remove('build')
        $settings.services.$service | Add-Member -NotePropertyName image -NotePropertyValue 'researchops-app:latest' -Force
    }
    # Supabase transport fixture stays inside this UUID-isolated network.
    $fixtures=Join-Path $root 'tests/fixtures/settings'
    $settings.services.app.volumes += [pscustomobject]@{type='bind';source=$fixtures;target='/fixtures';read_only=$true}
    $settings.services.'local-db'.volumes += [pscustomobject]@{type='bind';source=$fixtures;target='/fixtures';read_only=$true}
    $settings.services.'local-db' | Add-Member -NotePropertyName entrypoint -NotePropertyValue @('/bin/sh','-c','cp /fixtures/server.crt /tmp/server.crt; cp /fixtures/server.key /tmp/server.key; chmod 600 /tmp/server.key; chown postgres:postgres /tmp/server.crt /tmp/server.key; exec docker-entrypoint.sh postgres -c ssl=on -c ssl_cert_file=/tmp/server.crt -c ssl_key_file=/tmp/server.key') -Force
    $settings.services.'local-db' | Add-Member -NotePropertyName networks -NotePropertyValue @{default=@{aliases=@('db.xxxxxxxxxxxxxxxxxxxx.supabase.co')}} -Force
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
    Assert (-not ($info.Mounts | Where-Object { $_.Type -eq 'bind' -and ($_.Destination -ne '/fixtures' -or $_.RW) })) 'Unexpected host bind mount'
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
    # This explicitly initializes an isolated local archive; it never touches Supabase.
    $local = Expect-Json (Request '/api/settings/storage/local/initialize' 'POST' @{backend='local';workspace_id=[guid]::NewGuid().ToString();url='';schema='research_archive';root_certificate=$null;profile=$testProfile} $headers)
    Assert ($local.saved -and $local.identity.backend -eq 'local') 'Local settings were not persisted'
    $null = Expect-Json (Request '/api/job-research/connections/mail' 'PUT' @{client_id='fixture-client';client_secret=$canary} $headers)
    $null = Expect-Json (Request '/api/connection' 'POST' @{base_url='https://example.org/v1';researcher_model='fixture';verifier_model='fixture';api_key=$canary} $headers)
    $keyBefore = Run-Docker @('exec',$container,'sha256sum','/var/lib/researchops-key/master.key')
    $keyMount = $info.Mounts | Where-Object Destination -eq '/var/lib/researchops-key'
    Assert ($keyMount -and -not $keyMount.RW) 'App key volume is not read-only'
    $dbContainer = Compose @('ps','-q','local-db')
    $dump = Run-Docker @('exec',$dbContainer,'psql','-U','postgres','-d','researchops','-Atc','SELECT envelope::text FROM researchops_settings.workspaces')
    Assert (-not ($dump -join '').Contains($canary)) 'Settings DB leaked a plaintext credential'
    # Exercise the real Supabase adapter with TLS hostname verification and observed pins.
    $cloudProfile=Get-Content (Join-Path $root 'docs/integrations/job-profile.example.json') -Raw | ConvertFrom-Json
    $cloudProfile.project_ref='x'*20; $cloudProfile.schema='cloud_archive'
    $contract='Isolated transport fixture: project xxxxxxxxxxxxxxxxxxxx; schema cloud_archive; no production completion.'
    $template=Get-Content (Join-Path $root 'db/local/report-v1.json') -Raw
    $cloudProfile.contract.md5=[Convert]::ToHexString([Security.Cryptography.MD5]::HashData([Text.Encoding]::UTF8.GetBytes($contract))).ToLowerInvariant()
    $cloudProfile.template.md5=[Convert]::ToHexString([Security.Cryptography.MD5]::HashData([Text.Encoding]::UTF8.GetBytes($template))).ToLowerInvariant()
    $contract64=[Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($contract))
    $template64=[Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($template))
    $archiveSql=(Get-Content (Join-Path $root 'db/local/archive-v1.sql') -Raw).Replace('__SCHEMA__','cloud_archive')
    $fixtureSql="GRANT CREATE ON DATABASE postgres TO researchops; SET ROLE researchops; $archiveSql INSERT INTO cloud_archive.execution_contracts(version,body) VALUES('v2.0',convert_from(decode('$contract64','base64'),'UTF8')),('report-template-v2',convert_from(decode('$template64','base64'),'UTF8'));"
    $fixtureSql | & $Docker exec -i $dbContainer psql -v ON_ERROR_STOP=1 -U postgres -d postgres | Out-Null
    Assert ($LASTEXITCODE -eq 0) 'TLS fixture archive initialization failed'
    $cloudUrl=((Run-Docker @('exec',$container,'cat','/var/lib/researchops-db-app/url')) -join '').Replace('@local-db/researchops','@db.xxxxxxxxxxxxxxxxxxxx.supabase.co/postgres')
    $cloudBody=@{profile=$cloudProfile;database=@{backend='supabase';url=$cloudUrl;schema='cloud_archive';root_certificate='/fixtures/ca.crt'};initialize_settings=$true}
    $invalidBody=@{profile=$cloudProfile;database=@{backend='supabase';url=$cloudUrl;schema='cloud_archive';root_certificate='/fixtures/missing-ca.crt'};initialize_settings=$true}
    $null=Expect-Json (Request '/api/settings/storage/connect' 'POST' $invalidBody $headers) 400
    Assert ((Expect-Json (Request '/api/settings/storage')).identity.workspace_id -eq $local.identity.workspace_id) 'Failed TLS connection replaced the active workspace'
    $cloudResponse=Request '/api/settings/storage/connect' 'POST' $cloudBody $headers
    if($cloudResponse.StatusCode -ne 200) {
        Compose @('logs','--tail','15','app','local-db') | Out-Host
    }
    $cloud=Expect-Json $cloudResponse
    Assert ($cloud.identity.backend -eq 'supabase') 'Supabase TLS adapter did not save the workspace'
    $null=Expect-Json (Request '/api/job-research/connections/mail' 'PUT' @{client_id='fixture-client';client_secret=$canary} $headers)
    $allLogs=Compose @('logs','--no-color','app','key-init','local-secrets-init','local-db')
    Assert (-not ($allLogs -join '').Contains($canary)) 'Container logs leaked a plaintext credential'
    & $Docker exec $container sh -c 'grep -R -a -F -q "$1" /var/lib/researchops; status=$?; test "$status" -eq 1' sh $canary
    Assert ($LASTEXITCODE -eq 0) 'Application data leaked a plaintext credential or could not be checked'
    # A failed durable save must not replace the previously active model connection.
    Compose @('stop','local-db') | Out-Host
    $null=Expect-Json (Request '/api/connection' 'POST' @{base_url='https://example.net/v1';researcher_model='replacement';verifier_model='replacement';api_key='rejected-fixture-key'} $headers) 400
    Assert ((Expect-Json (Request '/api/connection')).base_url -eq 'https://example.org/v1') 'Failed settings save replaced the active model'
    Compose @('up','-d','--wait','--wait-timeout','90','local-db') | Out-Host
    Compose @('down') | Out-Host
    Compose @('up','-d','--wait','--wait-timeout','90') | Out-Host
    $script:base = App-Base
    Assert ((Request "/api/runs/$($run.id)/report").Content -eq $report) 'Report changed or disappeared after recreation'
    Assert ((Expect-Json (Request "/api/job-research/runs/$($job.id)")).id -eq $job.id) 'Job history disappeared after recreation'
    $restored = Expect-Json (Request '/api/job-research/connections')
    Assert ($restored.search.configured -and $restored.profile -and $restored.mail.configured -and $restored.model.configured) 'Encrypted connections failed to restore'
    Assert (-not $restored.database.tested -and -not $restored.model.tested -and -not $restored.mail.tested) 'Restored settings were incorrectly marked tested'
    $storage = Expect-Json (Request '/api/settings/storage')
    Assert ($storage.restored -and $storage.identity.backend -eq 'supabase') 'Restored workspace identity changed'
    $keyAfter = Run-Docker @('exec',(Container-Info).Id,'sha256sum','/var/lib/researchops-key/master.key')
    Assert (($keyBefore -join '') -eq ($keyAfter -join '')) 'Master key changed after recreation'
    Assert ($restored.csrf -ne $cfg.csrf) 'Session CSRF token was reused after recreation'
    $headers=@{'X-ResearchOps-CSRF'=$restored.csrf}
    $null=Expect-Json (Request '/api/settings/storage/select' 'POST' $local.identity $headers)
    Assert ((Expect-Json (Request '/api/settings/storage')).identity.workspace_id -eq $local.identity.workspace_id) 'Saved local workspace could not be reselected'
    $null=Expect-Json (Request '/api/settings/storage/select' 'POST' $cloud.identity $headers)
    $null=Expect-Json (Request '/api/settings/storage/forget' 'POST' @{} $headers)
    Assert ((Request "/api/runs/$($run.id)/report").Content -eq $report) 'Forgetting settings deleted a report'
    Assert (-not (Expect-Json (Request '/api/job-research/connections')).search.configured) 'Forgotten credentials remain active'
    Write-Host 'PASS: Docker security/canaries, local non-superuser PostgreSQL, encrypted DB rows, stable separate read-only key, settings restoration without false verification, report preservation and explicit forget.'
} finally {
    if ($started -and $project -match '^researchops-check-[a-f0-9]{32}$') { Compose @('down','--volumes','--remove-orphans') | Out-Host }
    foreach ($path in $canaryPaths) { if (Test-Path -LiteralPath $path) { Remove-Item -LiteralPath $path -Force } }
    $resolvedWork = [IO.Path]::GetFullPath($work)
    $tempRoot = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd([IO.Path]::DirectorySeparatorChar) + [IO.Path]::DirectorySeparatorChar
    if ($resolvedWork.StartsWith($tempRoot, [StringComparison]::OrdinalIgnoreCase) -and (Split-Path $resolvedWork -Leaf) -eq $project -and (Test-Path -LiteralPath $resolvedWork)) { Remove-Item -LiteralPath $resolvedWork -Recurse -Force }
    Pop-Location
}
