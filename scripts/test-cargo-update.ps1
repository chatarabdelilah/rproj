#Requires -Version 5.1
param([switch]$Window)
$ErrorActionPreference = 'Stop'
$file = Join-Path $PSScriptRoot '../crates/rproj-core/src/self_update.ps1'
. $file
$windowScript = Join-Path $PSScriptRoot '../crates/rproj-desktop/src/workbench/update_window.ps1'
$embedded = [IO.File]::ReadAllText($file) + [Environment]::NewLine + [IO.File]::ReadAllText($windowScript)
[void][scriptblock]::Create($embedded)
if ($embedded.Length -gt 30000) { throw 'Updater may exceed the Windows command line limit.' }
$stage = @{ pending = ''; reason = '' }
Read-RprojProgress $stage '   Compil' $false
if ($stage.stage) { throw 'Partial progress was published.' }
Read-RprojProgress $stage ("ing example v1.2.3" + [Environment]::NewLine + '   Installing rproj') $false
if ($stage.stage -ne 'Compiling example v1.2.3') { throw 'Missing split package name.' }
Read-RprojProgress $stage '' $true
if ($stage.stage -ne 'Installing rproj') { throw 'Missing final progress.' }
$temp = [IO.Path]::GetFullPath([IO.Path]::GetTempPath())
$name = "rproj cargo's test " + [Guid]::NewGuid().ToString('N')
$root = Join-Path $temp $name
$watch = Join-Path $root 'watch'
$bin = Join-Path $root 'bin'
$cargo = (Get-Command cargo.exe -ErrorAction Stop).Source
$oldHome = $env:CARGO_HOME
$oldOffline = $env:CARGO_NET_OFFLINE
$oldFlags = $env:RUSTFLAGS
$tracking = Join-Path $root '.crates2.json'
function Assert-Refusal([string]$Expected) {
    $failure = $null
    try { Invoke-RprojCargoUpdate $root $cargo '0.27.0' '0.28.0' $watch {} }
    catch { $failure = $_.Exception.Message }
    if (!$failure -or $failure -notlike "*$Expected*") { throw "Expected $Expected, got $failure" }
}
function Assert-WindowHandoff([string]$version, [bool]$retry) {
    $script = Join-Path $root 'window.ps1'
    [IO.File]::WriteAllText($script, $embedded)
    $info = [Diagnostics.ProcessStartInfo]::new()
    $info.FileName = Join-Path $env:SystemRoot 'System32/WindowsPowerShell/v1.0/powershell.exe'
    $info.Arguments = '-NoProfile -NonInteractive -ExecutionPolicy Bypass -File "' + $script + '"'
    $info.WorkingDirectory = $root
    $info.UseShellExecute = $false
    $info.CreateNoWindow = $true
    $info.EnvironmentVariables['RPROJ_UPDATE_ROOT'] = $root
    $info.EnvironmentVariables['RPROJ_UPDATE_FROM'] = '0.27.0'
    $info.EnvironmentVariables['RPROJ_UPDATE_TO'] = '0.28.0'
    $info.EnvironmentVariables['RPROJ_UPDATE_PARENT'] = '2147483647'
    $info.EnvironmentVariables['RPROJ_UPDATE_WATCH'] = $watch
    $info.EnvironmentVariables['RPROJ_UPDATE_CARGO'] = $cargo
    $process = [Diagnostics.Process]::Start($info)
    try {
        if (!$process.WaitForExit(60000)) { $process.Kill(); throw 'Window handoff timed out.' }
        if ($process.ExitCode) { throw 'Window handoff failed.' }
    } finally { $process.Dispose() }
    $result = [IO.File]::ReadAllText((Join-Path $root 'rproj-update-result.json')) | ConvertFrom-Json
    if ($result.retry -ne $retry -or $result.log -ne $retry) { throw "Incorrect recovery notice: $($result.message)" }
    $marker = Join-Path $root "started-$version"
    for ($i = 0; $i -lt 100 -and !(Test-Path -LiteralPath $marker); $i++) { Start-Sleep -Milliseconds 50 }
    if (!(Test-Path -LiteralPath $marker)) { throw "Window did not relaunch $version" }
}
try {
    New-Item -ItemType Directory -Path $bin -Force | Out-Null
    $env:CARGO_HOME = $root
    $env:CARGO_NET_OFFLINE = 'true'
    $registry = Join-Path $root 'fixture'
    $index = Join-Path $registry 'index/rp/ro'
    New-Item -ItemType Directory -Path $index -Force | Out-Null
    $config = @"
[source.crates-io]
replace-with = "fixture"
[source.fixture]
local-registry = $($registry | ConvertTo-Json -Compress)
"@
    [IO.File]::WriteAllText((Join-Path $root 'config.toml'), $config)
    function Add-FixtureVersion([string]$version) {
        $package = Join-Path $root "rproj-$version"
        New-Item -ItemType Directory -Path (Join-Path $package 'src/bin') -Force | Out-Null
        $manifest = @"
[package]
name = "rproj"
version = "$version"
edition = "2021"
"@
        [IO.File]::WriteAllText((Join-Path $package 'Cargo.toml'), $manifest)
        [IO.File]::WriteAllText((Join-Path $package 'src/main.rs'), '#[cfg(fixture_failure)] compile_error!("fixture compiler failure"); fn main(){println!("{}",env!("CARGO_PKG_VERSION"));}')
        $desktop = @'
#![windows_subsystem = "windows"]
fn main() {
    if std::env::args().len() == 1 {
        let exe = std::env::current_exe().unwrap();
        let root = exe.parent().unwrap().parent().unwrap();
        std::fs::write(root.join(concat!("started-",env!("CARGO_PKG_VERSION"))), "ok").unwrap();
        return;
    }
    assert_eq!(std::env::args().nth(1).unwrap(), "--self-check");
    std::thread::sleep(std::time::Duration::from_millis(400));
    println!(r#"{{"desktop_version":"{}","matching_cli":true}}"#,env!("CARGO_PKG_VERSION"));
}
'@
        [IO.File]::WriteAllText((Join-Path $package 'src/bin/rproj-desktop.rs'), $desktop)
        & $cargo generate-lockfile --offline --manifest-path (Join-Path $package 'Cargo.toml')
        if ($LASTEXITCODE) { throw 'Fixture lockfile failed' }
        $archive = Join-Path $registry "rproj-$version.crate"
        tar.exe -czf $archive -C $root "rproj-$version"
        if ($LASTEXITCODE) { throw 'Fixture archive failed' }
        $entry = [ordered]@{
            name = 'rproj'
            vers = $version
            deps = @()
            cksum = (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant()
            features = @{}
            yanked = $false
            links = $null
        } | ConvertTo-Json -Depth 4 -Compress
        [IO.File]::AppendAllText((Join-Path $index 'rproj'), "$entry`n", [Text.UTF8Encoding]::new($false))
    }
    [IO.File]::WriteAllText($tracking, '{"installs":{}}')
    Assert-Refusal 'registration changed'
    Add-FixtureVersion '0.27.0'
    & $cargo install --offline --registry crates-io --locked --root $root --version '=0.27.0' rproj
    if ($LASTEXITCODE) { throw 'Fixture install failed' }
    $held = [IO.File]::Open((Join-Path $watch 'owner.lock'), 'OpenOrCreate', 'ReadWrite', 'ReadWrite')
    try {
        $held.Lock(0, 100)
        Assert-Refusal 'Stop Watch'
    } finally { $held.Dispose() }
    Assert-Refusal 'Cargo could not'
    if ((& (Join-Path $bin 'rproj.exe')) -ne '0.27.0') { throw 'Failed update lost A' }
    Add-FixtureVersion '0.28.0'
    $env:RUSTFLAGS = '--cfg fixture_failure'
    $attempt = @{}
    $stages = [Collections.Generic.List[string]]::new()
    $failed = $false
    try { Invoke-RprojCargoUpdate $root $cargo '0.27.0' '0.28.0' $watch { param($activity) $stages.Add($activity) } $attempt }
    catch { $failed = $_.Exception.Message -like '*Cargo could not build*' }
    if (!$failed -or !$attempt.log -or !($stages -like 'Compiling rproj *')) { throw "Missing failure, log or progress: $stages" }
    $log = Join-Path $root 'rproj-update.log'
    if (![IO.File]::ReadAllText($log).Contains('fixture compiler failure')) { throw 'Missing compiler diagnostic' }
    if (Get-RprojRecovery $root '0.27.0' '0.28.0' $attempt { param($activity) $stages.Add($activity) }) { throw 'Original pair did not survive compiler failure.' }
    if ($stages -notcontains 'Verifying Desktop and CLI') { throw 'Recovery did not report progress during verification.' }
    if ((& (Join-Path $bin 'rproj.exe')) -ne '0.27.0') { throw 'Compiler failure lost A' }
    if ($Window) { Assert-WindowHandoff '0.27.0' $true }
    $env:RUSTFLAGS = $oldFlags
    if ($Window) { Assert-WindowHandoff '0.28.0' $false }
    else { Invoke-RprojCargoUpdate $root $cargo '0.27.0' '0.28.0' $watch { throw 'Simulated progress failure' } }
    if ((& (Join-Path $bin 'rproj.exe')) -ne '0.28.0') { throw 'Retry did not install B' }
    $repair = Get-RprojRecovery $root '0.27.0' '0.28.0' @{ replaced = $true }
    if (!$repair.Contains("--root '$($root.Replace("'", "''"))'") -or !$repair.Contains(" '=0.28.0'")) { throw 'Unsafe repair guidance' }
    if ((Get-RprojRecovery $root '0.27.0' '0.28.0' @{}) -match '--force') { throw 'Ownership change allowed repair' }
    Write-Host 'Cargo update registration, lock, failure, retry and worker checks passed.'
} finally {
    $env:CARGO_HOME = $oldHome
    $env:CARGO_NET_OFFLINE = $oldOffline
    $env:RUSTFLAGS = $oldFlags
    if (Test-Path -LiteralPath $root) {
        $resolved = (Resolve-Path -LiteralPath $root).ProviderPath
        if ($resolved -ne [IO.Path]::Combine($temp, $name)) { throw 'Unexpected fixture path' }
        Remove-Item -LiteralPath $resolved -Recurse -Force
    }
}
