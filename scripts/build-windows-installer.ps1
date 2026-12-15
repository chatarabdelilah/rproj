#Requires -Version 7.0
[CmdletBinding(DefaultParameterSetName = 'Signed')]
param(
    [Parameter(Mandatory)][string]$Bundle,
    [Parameter(Mandatory)][ValidatePattern('^\d+\.\d+\.\d+$')][string]$Version,
    [Parameter(Mandatory)][string]$Toolchain,
    [Parameter(Mandatory)][ValidateSet('x86_64-pc-windows-msvc')][string]$Target,
    [Parameter(Mandatory)][string]$OutputDirectory,
    [Parameter(Mandatory, ParameterSetName = 'Signed')][ValidatePattern('^[a-fA-F0-9]{40}$')][string]$SigningCertificateThumbprint,
    [Parameter(Mandatory, ParameterSetName = 'Community')][Security.Cryptography.ECDsa]$CommunitySigner,
    [Parameter(Mandatory, ParameterSetName = 'Draft')][switch]$Draft
)

$ErrorActionPreference = 'Stop'
$Bundle = (Resolve-Path -LiteralPath $Bundle).ProviderPath
$OutputDirectory = (Resolve-Path -LiteralPath $OutputDirectory).ProviderPath
$iscc = Get-Command ISCC.exe -ErrorAction SilentlyContinue
$compiler = if ($iscc) { $iscc.Source } else { Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6/ISCC.exe' }
if (!(Test-Path -LiteralPath $compiler)) { throw 'Inno Setup 6 is required. Put ISCC.exe on PATH or install it in its default location.' }
$authenticode = $PSCmdlet.ParameterSetName -eq 'Signed'
if ($CommunitySigner) {
    . (Join-Path $PSScriptRoot 'windows-update-manifest.ps1')
    if ($env:RPROJ_WINDOWS_PUBLISHER_PINS -or
        ($env:RPROJ_WINDOWS_UPDATE_KEYS -split ',') -cnotcontains (Get-RprojUpdatePublicKey $CommunitySigner)) {
        throw 'Community installer signing requires a matching embedded update key.'
    }
}
if ($authenticode) {
    $signTool = Get-Command signtool.exe -ErrorAction SilentlyContinue
    $signer = if ($signTool) { $signTool.Source } else {
        $kit = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits/10/bin'
        Get-ChildItem -LiteralPath $kit -Directory -ErrorAction SilentlyContinue |
            Sort-Object Name -Descending |
            ForEach-Object { Join-Path $_.FullName 'x64/signtool.exe' } |
            Where-Object { Test-Path -LiteralPath $_ } |
            Select-Object -First 1
    }
    if (!$signer) { throw 'Windows SDK SignTool is required.' }
}
$pinList = @($env:RPROJ_WINDOWS_PUBLISHER_PINS -split ',')
$metadata = Get-Content -LiteralPath (Join-Path $Bundle 'build.json') -Raw | ConvertFrom-Json
if ($metadata.source_dirty -or $metadata.version -cne $Version -or $metadata.target -cne $Target) {
    throw 'The installer requires the clean, matching portable bundle from this build.'
}
if ($CommunitySigner) {
    $head = & git -C $PSScriptRoot rev-parse HEAD
    if ($LASTEXITCODE -ne 0 -or $metadata.source_commit -cne $head -or $metadata.update_keys -cne $env:RPROJ_WINDOWS_UPDATE_KEYS) {
        throw 'Community bundle commit or update keys do not match this build.'
    }
}

function Sign-Executable([string]$Executable) {
    & $signer sign /sha1 $SigningCertificateThumbprint /fd SHA256 /tr 'http://timestamp.digicert.com' /td SHA256 $Executable
    if ($LASTEXITCODE -ne 0) { throw "Signing failed: $Executable" }
    $signature = Get-AuthenticodeSignature -LiteralPath $Executable
    if ($signature.Status -ne 'Valid' -or !$signature.TimeStamperCertificate) { throw "Windows signature verification failed: $Executable" }
    $sha = [Security.Cryptography.SHA256]::Create()
    try { $pin = [BitConverter]::ToString($sha.ComputeHash($signature.SignerCertificate.RawData)).Replace('-', '') }
    finally { $sha.Dispose() }
    if ($pinList -notcontains $pin) { throw 'The signing certificate is absent from the embedded publisher pins.' }
}

$work = Join-Path $OutputDirectory ('installer-' + [Guid]::NewGuid().ToString('N'))
$payload = Join-Path $work 'payload'
$launchers = Join-Path $work 'launchers'
$compiled = Join-Path $work 'output'
New-Item -ItemType Directory -Path $work, $launchers, $compiled | Out-Null
Copy-Item -LiteralPath $Bundle -Destination $payload -Recurse
$iconResource = Join-Path $work 'rproj-icon.res'
& (Join-Path $PSScriptRoot '../crates/rproj-desktop/assets/compile-icon.ps1') $iconResource
foreach ($name in @('rproj.exe', 'rproj-desktop.exe')) {
    $executable = Join-Path $payload $name
    if ($authenticode) { Sign-Executable $executable }
    ($metadata.binaries | Where-Object name -CEQ $name).sha256 = (Get-FileHash -LiteralPath $executable -Algorithm SHA256).Hash.ToLowerInvariant()
    $launcher = Join-Path $launchers $name
    $config = if ($name -eq 'rproj-desktop.exe') { @('--cfg', 'desktop_launcher', '-C', "link-arg=$iconResource") } else { @() }
    & rustc "+$Toolchain" --edition=2024 --target $Target -C 'target-feature=+crt-static' -C opt-level=2 @config (Join-Path $PSScriptRoot 'windows-launcher.rs') -o $launcher
    if ($LASTEXITCODE -ne 0) { throw "Launcher compilation failed: $name" }
    if ($authenticode) { Sign-Executable $launcher }
}
$metadata.distribution_status = if ($Draft) { 'unsigned_windows_installer' } elseif ($CommunitySigner) { 'community_windows_installer' } else { 'signed_windows_installer' }
$metadata | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $payload 'build.json') -Encoding utf8
& $compiler '/Q' "/DVersion=$Version" "/DBundleDir=$payload" "/DLauncherDir=$launchers" "/DOutputDir=$compiled" (Join-Path $PSScriptRoot 'windows-installer.iss')
if ($LASTEXITCODE -ne 0) { throw 'Inno Setup compilation failed.' }
$name = "rproj-$Version-windows-x86_64-setup.exe"
$installer = Join-Path $compiled $name
if ($authenticode) { Sign-Executable $installer }
$versionInfo = [Diagnostics.FileVersionInfo]::GetVersionInfo($installer)
if (([string]$versionInfo.ProductName).TrimEnd(' ') -cne 'rproj' -or
    ([string]$versionInfo.ProductVersion).TrimEnd(' ') -cne $Version) {
    throw 'Installer product or version metadata does not match the release.'
}
if ($Draft) { $name = "rproj-$Version-windows-x86_64-unsigned-candidate.exe" }
if ($CommunitySigner) { $name = "rproj-$Version-windows-x86_64-community-setup.exe" }
$destination = Join-Path $OutputDirectory $name
foreach ($file in @($destination, "$destination.sha256", "$destination.manifest.json")) {
    if (Test-Path -LiteralPath $file) { throw "Installer output already exists: $file" }
}
Move-Item -LiteralPath $installer -Destination $destination
$hash = (Get-FileHash -LiteralPath $destination -Algorithm SHA256).Hash.ToLowerInvariant()
"$hash  $name" | Set-Content -LiteralPath ($destination + '.sha256') -Encoding ascii
if ($CommunitySigner) {
    New-RprojUpdateManifest $CommunitySigner $name $hash |
        Set-Content -LiteralPath "$destination.manifest.json" -Encoding utf8NoBOM
}
Write-Host "Installer: $destination"
