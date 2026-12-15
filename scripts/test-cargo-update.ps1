#Requires -Version 5.1
$ErrorActionPreference = 'Stop'
$file = Join-Path $PSScriptRoot '../crates/rproj-core/src/self_update.ps1'
$errors = $null
$tree = [System.Management.Automation.Language.Parser]::ParseFile($file, [ref]$null, [ref]$errors)
if ($errors) { throw $errors[0] }
$function = $tree.Find({param($node) $node -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -eq 'Invoke-RprojCargoUpdate'}, $true)
. ([scriptblock]::Create($function.Extent.Text))
$temp = [IO.Path]::GetFullPath([IO.Path]::GetTempPath())
$name = 'rproj cargo test ' + [Guid]::NewGuid().ToString('N')
$root = Join-Path $temp $name
$watch = Join-Path $root 'watch'
$bin = Join-Path $root 'bin'
$cargo = (Get-Command cargo.exe -ErrorAction Stop).Source
$oldHome = $env:CARGO_HOME
$oldOffline = $env:CARGO_NET_OFFLINE
$tracking = Join-Path $root '.crates2.json'
function Assert-Refusal([string]$Expected) {
    $failure = $null
    try { Invoke-RprojCargoUpdate $root $cargo '0.27.0' '0.28.0' $watch {} }
    catch { $failure = $_.Exception.Message }
    if (!$failure -or $failure -notlike "*$Expected*") { throw "Expected $Expected, got $failure" }
}
try {
    New-Item -ItemType Directory -Path $bin -Force | Out-Null
    $env:CARGO_HOME = $root
    $env:CARGO_NET_OFFLINE = 'true'
    $vendor = Join-Path $root 'vendor'
    $config = @"
[source.crates-io]
replace-with = "fixture"
[source.fixture]
directory = $($vendor | ConvertTo-Json -Compress)
"@
    [IO.File]::WriteAllText((Join-Path $root 'config.toml'), $config)
    function Add-FixtureVersion([string]$version) {
        $package = Join-Path $vendor "rproj-$version"
        New-Item -ItemType Directory -Path (Join-Path $package 'src/bin') -Force | Out-Null
        $manifest = @"
[package]
name = "rproj"
version = "$version"
edition = "2021"
"@
        [IO.File]::WriteAllText((Join-Path $package 'Cargo.toml'), $manifest)
        [IO.File]::WriteAllText((Join-Path $package 'src/main.rs'), 'fn main(){println!("{}",env!("CARGO_PKG_VERSION"));}')
        $desktop = @'
fn main() {
    assert_eq!(std::env::args().nth(1).unwrap(), "--self-check");
    println!(r#"{{"desktop_version":"{}","matching_cli":true}}"#,env!("CARGO_PKG_VERSION"));
}
'@
        [IO.File]::WriteAllText((Join-Path $package 'src/bin/rproj-desktop.rs'), $desktop)
        [IO.File]::WriteAllText((Join-Path $package '.cargo-checksum.json'), '{"files":{},"package":null}')
        & $cargo generate-lockfile --offline --manifest-path (Join-Path $package 'Cargo.toml')
        if ($LASTEXITCODE) { throw 'Fixture lockfile failed' }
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
    Assert-Refusal 'Cargo update failed'
    if ((& (Join-Path $bin 'rproj.exe')) -ne '0.27.0') { throw 'Failed update lost A' }
    Add-FixtureVersion '0.28.0'
    Invoke-RprojCargoUpdate $root $cargo '0.27.0' '0.28.0' $watch {}
    if ((& (Join-Path $bin 'rproj.exe')) -ne '0.28.0') { throw 'Retry did not install B' }
    Write-Host 'Cargo update registration, lock, failure, retry and worker checks passed.'
} finally {
    $env:CARGO_HOME = $oldHome
    $env:CARGO_NET_OFFLINE = $oldOffline
    if (Test-Path -LiteralPath $root) {
        $resolved = (Resolve-Path -LiteralPath $root).ProviderPath
        if ($resolved -ne [IO.Path]::Combine($temp, $name)) { throw 'Unexpected fixture path' }
        Remove-Item -LiteralPath $resolved -Recurse -Force
    }
}
