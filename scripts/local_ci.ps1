[CmdletBinding()]
param(
    [string]$TargetDirectory,
    [string]$ReportDirectory
)

# Local equivalent of Product Foundation + Documentation, with Clippy added.
# Only named local fixtures use --ignored; no manual sleep or real provider request.
$ErrorActionPreference = 'Stop'
$repositoryRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
if (-not $TargetDirectory) { $TargetDirectory = Join-Path $repositoryRoot '.workflow-state/product-target' }
if (-not $ReportDirectory) { $ReportDirectory = Join-Path $repositoryRoot '.workflow-state/local-ci' }
$TargetDirectory = [IO.Path]::GetFullPath($TargetDirectory)
$ReportDirectory = [IO.Path]::GetFullPath($ReportDirectory)
$previousTarget = $env:CARGO_TARGET_DIR
$previousIncremental = $env:CARGO_INCREMENTAL
$previousCampaign = $env:MEDERIUM_C5_ARTIFACT_DIR
$results = [Collections.Generic.List[object]]::new()

function Invoke-CiStep {
    param([string]$Name, [string]$Command, [Parameter(ValueFromRemainingArguments = $true)][string[]]$Arguments)
    $logPath = Join-Path $ReportDirectory "$Name.log"
    Write-Host "RUN $Name"
    $started = [DateTimeOffset]::UtcNow
    & $Command @Arguments *> $logPath
    $code = $LASTEXITCODE
    $results.Add([pscustomobject]@{
        name = $Name; exitCode = $code
        seconds = ([DateTimeOffset]::UtcNow - $started).TotalSeconds
        log = $logPath
    })
    [pscustomobject]@{ head = $headSha; passed = $false; steps = $results.ToArray() } |
        ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $ReportDirectory 'summary.json') -Encoding utf8
    if ($code -ne 0) { throw "$Name failed (exit $code). Log: $logPath" }
    Write-Host "PASS $Name"
}

Push-Location $repositoryRoot
try {
    $headSha = & git rev-parse HEAD
    if ($LASTEXITCODE -ne 0) { throw 'Cannot read Git HEAD.' }
    $changes = & git status --porcelain
    if ($LASTEXITCODE -ne 0 -or $changes) { throw 'Commit the intended changes before running local CI.' }
    New-Item -ItemType Directory -Force -Path $ReportDirectory | Out-Null
    [pscustomobject]@{ head = $headSha; passed = $false; steps = @() } |
        ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $ReportDirectory 'summary.json') -Encoding utf8
    $env:CARGO_TARGET_DIR = $TargetDirectory
    $env:CARGO_INCREMENTAL = '0'
    $env:MEDERIUM_C5_ARTIFACT_DIR = Join-Path $ReportDirectory 'diagnostic-campaign'
    Invoke-CiStep 'rust-format' 'cargo' @('+1.99.1','fmt','--all','--','--check')
    Invoke-CiStep 'product-tests' 'cargo' @('+1.99.1','test','--workspace','--locked')
    Invoke-CiStep 'frontend-install' 'npm' @('ci','--ignore-scripts','--registry','https://registry.npmjs.org')
    Invoke-CiStep 'frontend-tests' 'npm' @('test')
    Invoke-CiStep 'frontend-format' 'npm' @('run','format:check')
    Invoke-CiStep 'g2-resource-ui' 'npm' @('run','test:resources-ui')
    Invoke-CiStep 'frontend-build' 'npm' @('run','build')
    Invoke-CiStep 'developer-frontend-build' 'npm' @('run','build:memory-dev')
    Invoke-CiStep 'memory-build-boundaries' 'python' @('scripts/check_memory_builds.py')
    Invoke-CiStep 'g2-offline-recording-fixture' 'cargo' @('+1.99.1','test','-p','mederium-desktop','--bin','mederium-playable-proof','--features','desktop-shell,custom-protocol,playable-proof','--locked')
    Invoke-CiStep 'finite-alpha-plan-contracts' 'cargo' @('+1.99.1','test','-p','mederium-desktop','--bin','mederium-counted-proof','--features','desktop-shell,custom-protocol,secret-boundary-proof','--locked')
    Invoke-CiStep 'counted-proof-build' 'cargo' @('+1.99.1','build','-p','mederium-desktop','--bin','mederium-counted-proof','--features','desktop-shell,custom-protocol,secret-boundary-proof','--locked')
    Invoke-CiStep 'tauri-registry' 'cargo' @('+1.99.1','test','-p','mederium-desktop','--lib','--features','desktop-shell,custom-protocol,tauri/test','--locked')
    Invoke-CiStep 'tauri-production-build' 'cargo' @('+1.99.1','build','-p','mederium-desktop','--features','desktop-shell,custom-protocol','--locked')
    Invoke-CiStep 'memory-inspector-read-only' 'cargo' @('+1.99.1','test','-p','mederium-desktop','--lib','--features','memory-inspector','inspector::tests','--locked')
    Invoke-CiStep 'developer-registry' 'cargo' @('+1.99.1','test','-p','mederium-desktop','--lib','--features','memory-dev,custom-protocol,tauri/test','memory_dev_application::tests','--locked')
    Invoke-CiStep 'developer-debug-credentials' 'cargo' @('+1.99.1','test','-p','mederium-desktop','--lib','--features','memory-dev,custom-protocol,tauri/test','credential_namespace_is_fixed','--locked')
    Invoke-CiStep 'developer-debug-build' 'cargo' @('+1.99.1','build','-p','mederium-desktop','--bin','mederium-memory-dev','--features','memory-dev,custom-protocol','--locked')
    Invoke-CiStep 'developer-release-build' 'cargo' @('+1.99.1','build','--release','-p','mederium-desktop','--bin','mederium-memory-dev','--features','memory-dev,custom-protocol','--locked')
    Invoke-CiStep 'developer-release-registry' 'cargo' @('+1.99.1','test','--release','-p','mederium-desktop','--lib','--features','memory-dev,custom-protocol,tauri/test','memory_dev_application::tests','--locked')
    Invoke-CiStep 'developer-release-credentials' 'cargo' @('+1.99.1','test','--release','-p','mederium-desktop','--lib','--features','memory-dev,custom-protocol,tauri/test','credential_namespace_is_fixed','--locked')
    Invoke-CiStep 'diagnostic-build-contracts' 'python' @('scripts/test_resource_diagnostic_build.py')
    Invoke-CiStep 'diagnostic-analysis' 'python' @('-m','unittest','discover','-s','scripts','-p','test_analyze_diagnostic.py','-v')
    Invoke-CiStep 'diagnostic-debug-tests' 'cargo' @('+1.99.1','test','-p','mederium-desktop','--lib','--features','diagnostic-dev,custom-protocol,tauri/test','--locked')
    Invoke-CiStep 'diagnostic-current-native-campaign' 'python' @('scripts/check_resource_diagnostic_campaign.py',$env:MEDERIUM_C5_ARTIFACT_DIR)
    Invoke-CiStep 'diagnostic-debug-build' 'cargo' @('+1.99.1','build','-p','mederium-desktop','--bin','mederium-diagnostic-dev','--features','diagnostic-dev,custom-protocol','--locked')
    Invoke-CiStep 'diagnostic-debug-binary' 'python' @('scripts/check_resource_diagnostic_binary.py',(Join-Path $TargetDirectory 'debug/mederium-diagnostic-dev.exe'),'--expected','diagnostic')
    Invoke-CiStep 'diagnostic-release-build' 'cargo' @('+1.99.1','build','--release','-p','mederium-desktop','--bin','mederium-diagnostic-dev','--features','diagnostic-dev,custom-protocol','--locked')
    Invoke-CiStep 'diagnostic-release-binary' 'python' @('scripts/check_resource_diagnostic_binary.py',(Join-Path $TargetDirectory 'release/mederium-diagnostic-dev.exe'),'--expected','diagnostic')
    Invoke-CiStep 'diagnostic-release-registry' 'cargo' @('+1.99.1','test','--release','-p','mederium-desktop','--lib','--features','diagnostic-dev,custom-protocol,tauri/test','application::','--locked')
    Invoke-CiStep 'diagnostic-release-credentials' 'cargo' @('+1.99.1','test','--release','-p','mederium-desktop','--lib','--features','diagnostic-dev,custom-protocol,tauri/test','credential_namespace_is_fixed','--locked')
    Invoke-CiStep 'diagnostic-release-profile' 'cargo' @('+1.99.1','test','--release','-p','mederium-desktop','--lib','--features','diagnostic-dev,custom-protocol,tauri/test','profile','--locked')
    Invoke-CiStep 'diagnostic-release-writer' 'cargo' @('+1.99.1','test','--release','-p','mederium-desktop','--lib','--features','diagnostic-dev,custom-protocol,tauri/test','diagnostic','--locked')
    Invoke-CiStep 'diagnostic-release-invariance' 'cargo' @('+1.99.1','test','--release','-p','mederium-desktop','--lib','--features','diagnostic-dev,custom-protocol,tauri/test','current_native_trace_on_off','--locked','--','--nocapture')
    Invoke-CiStep 'diagnostic-local-resource-tls' 'cargo' @('+1.99.1','test','-p','mederium-desktop','--lib','--features','diagnostic-dev,custom-protocol,tauri/test','local_resource_tls','--locked','--','--ignored')
    Invoke-CiStep 'diagnostic-clippy' 'cargo' @('+1.99.1','clippy','-p','mederium-desktop','--all-targets','--features','diagnostic-dev,custom-protocol,secret-boundary-proof,playable-proof,tauri/test','--locked','--','-D','warnings')
    Invoke-CiStep 'normal-after-developer-registry' 'cargo' @('+1.99.1','test','-p','mederium-desktop','--lib','--features','app-shell,custom-protocol,tauri/test','application::tests','--locked')
    Invoke-CiStep 'normal-release-build' 'cargo' @('+1.99.1','build','--release','-p','mederium-desktop','--bin','mederium','--features','app-shell,custom-protocol','--locked')
    Invoke-CiStep 'normal-debug-diagnostic-exclusion' 'python' @('scripts/check_resource_diagnostic_binary.py',(Join-Path $TargetDirectory 'debug/mederium.exe'),'--expected','normal')
    Invoke-CiStep 'normal-release-diagnostic-exclusion' 'python' @('scripts/check_resource_diagnostic_binary.py',(Join-Path $TargetDirectory 'release/mederium.exe'),'--expected','normal')
    Invoke-CiStep 'normal-release-registry' 'cargo' @('+1.99.1','test','--release','-p','mederium-desktop','--lib','--features','app-shell,custom-protocol,tauri/test','application::tests','--locked')
    Invoke-CiStep 'normal-release-credentials' 'cargo' @('+1.99.1','test','--release','-p','mederium-desktop','--lib','--features','app-shell,custom-protocol,tauri/test','credential_namespace_is_fixed','--locked')
    Invoke-CiStep 'normal-debug-profile' 'cargo' @('+1.99.1','test','-p','mederium-desktop','--lib','--features','app-shell,custom-protocol,tauri/test','profile','--locked')
    Invoke-CiStep 'normal-release-profile' 'cargo' @('+1.99.1','test','--release','-p','mederium-desktop','--lib','--features','app-shell,custom-protocol,tauri/test','profile','--locked')
    Invoke-CiStep 'developer-debug-profile' 'cargo' @('+1.99.1','test','-p','mederium-desktop','--lib','--features','memory-dev,custom-protocol,tauri/test','profile','--locked')
    Invoke-CiStep 'developer-release-profile' 'cargo' @('+1.99.1','test','--release','-p','mederium-desktop','--lib','--features','memory-dev,custom-protocol,tauri/test','profile','--locked')
    Invoke-CiStep 'profile-analysis' 'python' @('-m','unittest','discover','-s','scripts','-p','test_profile_analysis.py','-v')
    Invoke-CiStep 'developer-clippy' 'cargo' @('+1.99.1','clippy','-p','mederium-desktop','--bin','mederium-memory-dev','--lib','--features','memory-dev,custom-protocol,tauri/test','--locked','--','-D','warnings')
    Invoke-CiStep 'clippy' 'cargo' @('+1.99.1','clippy','--workspace','--all-targets','--features','mederium-desktop/desktop-shell,mederium-desktop/custom-protocol,mederium-desktop/secret-boundary-proof,mederium-desktop/playable-proof,tauri/test','--locked','--','-D','warnings')
    Invoke-CiStep 'product-boundaries' 'python' @('scripts/check_product.py')
    Invoke-CiStep 'evaluation-synthetic-preview' 'python' @('-B','-m','unittest','-v','scripts.tests.test_experiment_synthetic')
    Invoke-CiStep 'evaluation-local-result' 'python' @('-B','-m','unittest','-v','scripts.tests.test_local_evaluation_result')
    Invoke-CiStep 'tauri-startup-contracts' 'python' @('scripts/test_tauri_startup.py')
    Invoke-CiStep 'local-resource-tls' 'cargo' @('+1.99.1','test','-p','mederium-desktop','--lib','local_resource_tls','--locked','--','--ignored')
    Invoke-CiStep 'local-native-turns' 'cargo' @('+1.99.1','test','-p','mederium-desktop','--lib','windows_native_','--locked','--','--ignored')
    Invoke-CiStep 'documents' 'python' @('scripts/check_docs.py')
    Invoke-CiStep 'resource-retirement-contracts' 'python' @('-m','unittest','discover','-s','scripts','-p','test_resource_retirement.py','-v')
    Invoke-CiStep 'backlog-validator' 'python' @('-m','unittest','discover','-s','scripts','-p','test_backlog_contract.py','-v')
    Invoke-CiStep 'ambient-proposal-contracts' 'python' @('-m','unittest','discover','-s','scripts','-p','test_ambient_design_contract.py','-v')
    Invoke-CiStep 'head-whitespace' 'git' @('show','--format=','--check','HEAD')
    Invoke-CiStep 'supplemental-safety' 'python' @('-m','unittest','discover','-s','verification/phase-0/supplemental','-v')
    Invoke-CiStep 'pure-safety-models' 'python' @('-m','unittest','discover','-s','verification/phase-0/logic','-v')
    Invoke-CiStep 'isolated-ui-install' 'npm' @('ci','--ignore-scripts','--prefix','verification/phase-0/ui-contract','--registry','https://registry.npmjs.org')
    Invoke-CiStep 'isolated-ui-tests' 'npm' @('test','--prefix','verification/phase-0/ui-contract')
    Invoke-CiStep 'isolated-boundaries' 'cargo' @('+1.99.1','test','--manifest-path','verification/phase-0/boundaries/Cargo.toml','--locked')
    Invoke-CiStep 'isolated-native' 'cargo' @('+1.99.1','test','--manifest-path','verification/phase-0/native/Cargo.toml','--locked')
    Invoke-CiStep 'isolated-tauri-build' 'cargo' @('+1.99.1','build','--manifest-path','verification/phase-0/tauri-security/Cargo.toml','--locked')
    $finalSha = & git rev-parse HEAD
    if ($LASTEXITCODE -ne 0 -or $finalSha -ne $headSha) { throw 'HEAD changed during CI.' }
    $changes = & git status --porcelain
    if ($LASTEXITCODE -ne 0 -or $changes) { throw 'Tracked/untracked changes appeared during CI.' }
    [pscustomobject]@{ head = $headSha; passed = $true; steps = $results.ToArray() } |
        ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $ReportDirectory 'summary.json') -Encoding utf8
    Write-Host "PASS local CI: $headSha"
}
finally {
    $env:CARGO_TARGET_DIR = $previousTarget
    $env:CARGO_INCREMENTAL = $previousIncremental
    $env:MEDERIUM_C5_ARTIFACT_DIR = $previousCampaign
    Pop-Location
}
