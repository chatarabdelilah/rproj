#Requires -Version 7.2
param([string]$Toolchain = '1.99.0', [string]$Compiler)
$ErrorActionPreference = 'Stop'
$fixture = Join-Path ([IO.Path]::GetTempPath()) ('rproj-install-fixture-' + [Guid]::NewGuid().ToString('N'))
$launchers = Join-Path $fixture 'launchers'
$previousLocal = $env:LOCALAPPDATA
$env:LOCALAPPDATA = $fixture
try {
    New-Item -ItemType Directory -Path $fixture, $launchers | Out-Null
    $root = Join-Path $fixture 'rproj'
    $source = Join-Path $fixture 'mock.rs'
    @'
fn main() {
    let path = std::env::current_exe().unwrap().with_file_name("version.txt");
    let version = std::fs::read_to_string(&path).unwrap();
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args == ["--self-check"] {
        println!(r#"{{"desktop_version":"{version}","matching_cli":true}}"#);
    } else if args == ["hold"] {
        std::fs::write(path.with_file_name("started"), "").unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
        while !path.with_file_name("release").exists() && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        assert!(path.with_file_name("release").exists());
    } else {
        println!("{version}:{}", args.join("|"));
        std::process::exit(23);
    }
}
'@ | Set-Content -LiteralPath $source -Encoding utf8
    $mock = Join-Path $fixture 'mock.exe'
    & rustc "+$Toolchain" $source -o $mock
    if ($LASTEXITCODE -ne 0) { throw 'Fixture compilation failed.' }
    foreach ($name in @('rproj.exe', 'rproj-desktop.exe')) {
        $flags = if ($name -eq 'rproj-desktop.exe') { @('--cfg', 'desktop_launcher') } else { @() }
        & rustc "+$Toolchain" --edition=2024 @flags (Join-Path $PSScriptRoot 'windows-launcher.rs') -o (Join-Path $launchers $name)
        if ($LASTEXITCODE -ne 0) { throw 'Launcher compilation failed.' }
    }
    function New-Bundle([string]$Version) {
        $bundle = Join-Path $fixture $Version
        New-Item -ItemType Directory -Path $bundle | Out-Null
        foreach ($name in @('rproj.exe', 'rproj-desktop.exe')) { Copy-Item -LiteralPath $mock -Destination (Join-Path $bundle $name) }
        [IO.File]::WriteAllText((Join-Path $bundle 'version.txt'), $Version)
        [IO.File]::WriteAllText((Join-Path $bundle 'build.json'), (@{version=$Version} | ConvertTo-Json))
        $bundle
    }
    function Invoke-Activation([string]$Bundle, [string]$Version, [bool]$Success) {
        $powershell = Join-Path $env:SystemRoot 'System32/WindowsPowerShell/v1.0/powershell.exe'
        $messages = & $powershell -NoProfile -NonInteractive -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot 'activate-windows-install.ps1') -Root $root -Bundle $Bundle -Launchers $launchers -Version $Version 2>&1
        if (($LASTEXITCODE -eq 0) -ne $Success) { throw "Unexpected activation result for $Version (expected success $Success). $messages" }
    }
    $a = New-Bundle '0.25.0'
    $b = New-Bundle '0.26.0'
    if ($Compiler) {
        $installerOutput = Join-Path $fixture 'installer'
        & $Compiler '/DVersion=0.26.0' "/DBundleDir=$b" "/DLauncherDir=$launchers" "/DOutputDir=$installerOutput" (Join-Path $PSScriptRoot 'windows-installer.iss')
        if ($LASTEXITCODE -ne 0) { throw 'Inno Setup fixture compilation failed.' }
        $installer = Join-Path $installerOutput 'rproj-0.26.0-windows-x86_64-setup.exe'
        $identity = [Diagnostics.FileVersionInfo]::GetVersionInfo($installer)
        if ($identity.ProductName.TrimEnd(' ') -cne 'rproj' -or $identity.ProductVersion.TrimEnd(' ') -cne '0.26.0') {
            throw "Inno Setup emitted unexpected product '$($identity.ProductName)' and version '$($identity.ProductVersion)'."
        }
    }
    Invoke-Activation $a '0.25.0' $true
    $cli = Join-Path $root 'bin/rproj.exe'
    $desktop = Join-Path $root 'bin/rproj-desktop.exe'
    $active = Join-Path $root 'active-bundle'
    $before = [IO.File]::ReadAllText($active)
    $output = & $cli 'two words' '保存'
    if ($LASTEXITCODE -ne 23 -or $output -cne '0.25.0:two words|保存') { throw 'CLI forwarding failed.' }
    Invoke-Activation $b '0.27.0' $false
    if ([IO.File]::ReadAllText($active) -cne $before) { throw 'Failed self-check replaced the active bundle.' }
    if (@(Get-ChildItem -LiteralPath (Join-Path $root 'versions') -Directory).Count -ne 1) { throw 'Failed activation left an unused staged bundle.' }
    $lock = [IO.File]::Open((Join-Path $root 'install.lock'), 'Open', 'ReadWrite', 'None')
    try { Invoke-Activation $b '0.26.0' $false } finally { $lock.Dispose() }
    foreach ($name in @('start.lock', 'owner.lock')) {
        $watchLock = [IO.File]::Open((Join-Path $root "data/watch/$name"), 'Open', 'ReadWrite', 'ReadWrite')
        try {
            $watchLock.Lock(0, [long]::MaxValue)
            Invoke-Activation $b '0.26.0' $false
            if ([IO.File]::ReadAllText($active) -cne $before) { throw 'Activation bypassed the Watch lock.' }
        } finally { $watchLock.Dispose() }
    }
    $oldBundle = Join-Path $root "versions/$before"
    $running = Start-Process -FilePath $cli -ArgumentList 'hold' -WindowStyle Hidden -PassThru
    try {
        $deadline = [DateTime]::UtcNow.AddSeconds(5)
        while (!(Test-Path -LiteralPath (Join-Path $oldBundle 'started')) -and [DateTime]::UtcNow -lt $deadline) { Start-Sleep -Milliseconds 25 }
        if (!(Test-Path -LiteralPath (Join-Path $oldBundle 'started'))) { throw 'A did not start its CLI worker.' }
        Invoke-Activation $b '0.26.0' $true
        if ($running.HasExited) { throw 'Activation interrupted the existing CLI process.' }
    } finally {
        [IO.File]::WriteAllText((Join-Path $oldBundle 'release'), '')
        if (!$running.WaitForExit(16000)) { throw 'The fixture CLI did not exit.' }
        $running.Dispose()
    }
    Invoke-Activation $a '0.25.0' $false
    $output = & $cli 'test'
    if ($LASTEXITCODE -ne 23 -or $output -cne '0.26.0:test') { throw 'CLI did not activate B.' }
    $check = & $desktop --self-check | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0 -or $check.desktop_version -cne '0.26.0') { throw 'Desktop did not activate B.' }
    if (!(Test-Path -LiteralPath (Join-Path $root "versions/$before/rproj.exe"))) { throw 'A was not retained.' }
    $verification = Join-Path $PSScriptRoot '../crates/rproj-core/src/managed_install/upgrade.ps1'
    $tree = [System.Management.Automation.Language.Parser]::ParseFile($verification, [ref]$null, [ref]$null)
    $identityCheck = $tree.Find({param($node) $node -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -eq 'Confirm-InstallerIdentity'}, $true)
    . ([scriptblock]::Create($identityCheck.Extent.Text))
    $bytes = [byte[]](1,2,3,4)
    $signature = @{Status='Valid'; TimeStamperCertificate=$true; SignerCertificate=@{RawData=$bytes}}
    $metadata = @{ProductName='rproj  '; ProductVersion='0.26.0  '}
    $sha = [Security.Cryptography.SHA256]::Create()
    try { $pin = [BitConverter]::ToString($sha.ComputeHash($bytes)).Replace('-', '') }
    finally { $sha.Dispose() }
    Confirm-InstallerIdentity $signature $metadata $pin '0.26.0'
    foreach ($test in @(
        @{Pins='wrong'; Version='0.26.0'; Error='publisher'},
        @{Pins=$pin; Version='0.27.0'; Error='version'}
    )) {
        $failure = $null
        try { Confirm-InstallerIdentity $signature $metadata $test.Pins $test.Version }
        catch { $failure = $_.Exception.Message }
        if ($failure -notmatch $test.Error) { throw "Signature test did not reject the wrong $($test.Error)." }
    }
    . (Join-Path $PSScriptRoot 'windows-update-manifest.ps1')
    $signer = [Security.Cryptography.ECDsaCng]::new(256)
    try {
        $public = Get-RprojUpdatePublicKey $signer
        if ($public -cnotmatch '^04[a-f0-9]{128}$') { throw 'Unexpected public key encoding.' }
        $name = 'rproj-0.27.0-windows-x86_64-community-setup.exe'
        $setup = Join-Path $fixture $name
        $fixtureSource = Join-Path $fixture 'community.cs'
        @'
[assembly: System.Reflection.AssemblyProduct("rproj")]
[assembly: System.Reflection.AssemblyInformationalVersion("0.27.0")]
public class CommunityInstallerFixture {}
'@ | Set-Content -LiteralPath $fixtureSource
        & "$env:SystemRoot/Microsoft.NET/Framework64/v4.0.30319/csc.exe" /nologo /target:library "/out:$setup" $fixtureSource
        if ($LASTEXITCODE -ne 0) { throw 'Could not compile installer metadata fixture.' }
        $hash = (Get-FileHash -LiteralPath $setup -Algorithm SHA256).Hash.ToLowerInvariant()
        $manifest = New-RprojUpdateManifest $signer $name $hash | ConvertFrom-Json
        $message = [Text.Encoding]::UTF8.GetBytes("rproj-community-alpha-v1`n$name`n$hash`n")
        if ($manifest.sha256 -cne $hash -or !$signer.VerifyData($message, [Convert]::FromHexString($manifest.signature), [Security.Cryptography.HashAlgorithmName]::SHA256)) {
            throw 'Manifest did not sign the expected release and hash.'
        }
    } finally { $signer.Dispose() }
    function Test-CommunityInstaller([string]$Version, [bool]$Expected) {
        $info = [Diagnostics.ProcessStartInfo]::new("$env:SystemRoot/System32/WindowsPowerShell/v1.0/powershell.exe")
        $info.UseShellExecute = $false
        $info.RedirectStandardError = $true
        foreach ($arg in @('-NoProfile','-NonInteractive','-Command',(Get-Content -LiteralPath $verification -Raw))) { $info.ArgumentList.Add($arg) }
        $info.Environment.Remove('PSModulePath') | Out-Null
        $info.Environment.Remove('RPROJ_SETUP_PARENT') | Out-Null
        $info.Environment.Remove('RPROJ_SETUP_PINS') | Out-Null
        $info.Environment['RPROJ_SETUP'] = $setup
        $info.Environment['RPROJ_SETUP_VERSION'] = $Version
        $info.Environment['RPROJ_SETUP_SHA256'] = $manifest.sha256
        $process = [Diagnostics.Process]::Start($info)
        try {
            $failure = $process.StandardError.ReadToEnd()
            $process.WaitForExit()
            if (($process.ExitCode -eq 0) -ne $Expected) { throw "Unexpected community verification result. $failure" }
        } finally { $process.Dispose() }
    }
    Test-CommunityInstaller '0.27.0' $true
    Test-CommunityInstaller '0.28.0' $false
    [IO.File]::AppendAllText($setup, 'tampered')
    Test-CommunityInstaller '0.27.0' $false
    Write-Host 'Managed activation, rollback, retry and installer verification passed.'
} finally {
    $env:LOCALAPPDATA = $previousLocal
    if (Test-Path -LiteralPath $fixture) {
        $path = (Resolve-Path -LiteralPath $fixture).ProviderPath
        $temporary = [IO.Path]::GetFullPath([IO.Path]::GetTempPath())
        if (!$path.StartsWith($temporary, [StringComparison]::OrdinalIgnoreCase) -or
            [IO.Path]::GetFileName($path) -notmatch '^rproj-install-fixture-[0-9a-f]{32}$') {
            throw 'Unexpected Windows install fixture path.'
        }
        Remove-Item -LiteralPath $path -Recurse -Force
    }
}
