$ErrorActionPreference = 'Stop'
function Confirm-InstallerIdentity($signature, $info, [string[]]$pins, [string]$version) {
    if ($signature.Status -ne 'Valid' -or !$signature.TimeStamperCertificate) {
        throw "The Windows installer signature or timestamp is invalid ($($signature.Status))."
    }
    $sha = [Security.Cryptography.SHA256]::Create()
    try { $pin = [BitConverter]::ToString($sha.ComputeHash($signature.SignerCertificate.RawData)).Replace('-', '') }
    finally { $sha.Dispose() }
    if ($pins -notcontains $pin) { throw 'The installer publisher is not authorized by this rproj build.' }
    if (([string]$info.ProductName).TrimEnd(' ') -cne 'rproj' -or
        ([string]$info.ProductVersion).TrimEnd(' ') -cne $version) {
        throw 'The signed installer product or version does not match the release.'
    }
}
function Confirm-Installer {
    if (!$env:RPROJ_SETUP_PINS) {
        if ($env:RPROJ_SETUP_SHA256 -cnotmatch '\A[a-f0-9]{64}\z' -or
            (Get-FileHash -LiteralPath $env:RPROJ_SETUP -Algorithm SHA256).Hash -ne $env:RPROJ_SETUP_SHA256) {
            throw 'The installer does not match the signed rproj update manifest.'
        }
        $info = [Diagnostics.FileVersionInfo]::GetVersionInfo($env:RPROJ_SETUP)
        if (([string]$info.ProductName).TrimEnd(' ') -cne 'rproj' -or
            ([string]$info.ProductVersion).TrimEnd(' ') -cne $env:RPROJ_SETUP_VERSION) {
            throw 'Installer product or version does not match the signed release.'
        }
        return
    }
    $signature = Get-AuthenticodeSignature -LiteralPath $env:RPROJ_SETUP
    $info = [Diagnostics.FileVersionInfo]::GetVersionInfo($env:RPROJ_SETUP)
    Confirm-InstallerIdentity $signature $info $env:RPROJ_SETUP_PINS.Split(',') $env:RPROJ_SETUP_VERSION
}
if ($env:RPROJ_SETUP_PARENT) {
    try {
        $parent = Get-Process -Id ([int]$env:RPROJ_SETUP_PARENT) -ErrorAction SilentlyContinue
        if ($parent -and !$parent.WaitForExit(120000)) { throw 'The previous desktop window did not exit.' }
        $cli = Join-Path $env:RPROJ_SETUP_ROOT 'bin\rproj.exe'
        $watch = & $cli '--rproj-workbench' 'status'
        if ($LASTEXITCODE -ne 0 -or (($watch | ConvertFrom-Json).state -ne 'Stopped')) {
            throw 'Watch must be stopped before rproj can update.'
        }
        # Deny replacement or writes from the final verification through execution.
        $held = [IO.File]::Open($env:RPROJ_SETUP, 'Open', 'Read', 'Read')
        try {
            Confirm-Installer
            $installer = Start-Process -FilePath $env:RPROJ_SETUP -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/SP-' -Wait -PassThru -WindowStyle Hidden
        } finally { $held.Dispose() }
        if ($installer.ExitCode -ne 0) { throw "Update failed (installer exit $($installer.ExitCode)). See install-error.txt in the managed rproj folder if present." }
        $active = [IO.File]::ReadAllText((Join-Path $env:RPROJ_SETUP_ROOT 'active-bundle'))
        if ($active -cnotmatch '^[a-f0-9]{32}$') { throw 'The installer did not publish a valid active bundle.' }
        $manifest = Join-Path $env:RPROJ_SETUP_ROOT "versions\$active\build.json"
        if ((Get-Content -LiteralPath $manifest -Raw | ConvertFrom-Json).version -cne $env:RPROJ_SETUP_VERSION) {
            throw 'The installer did not activate the requested version.'
        }
        $result = "Updated rproj to $env:RPROJ_SETUP_VERSION."
    } catch { $result = $_.Exception.Message }
    [IO.File]::WriteAllText((Join-Path $env:RPROJ_SETUP_ROOT 'update-result.txt'), $result)
    Remove-Item -LiteralPath $env:RPROJ_SETUP -Force -ErrorAction SilentlyContinue
    Start-Process -FilePath (Join-Path $env:RPROJ_SETUP_ROOT 'bin\rproj-desktop.exe') -WindowStyle Hidden
} else {
    try { Confirm-Installer } catch { [Console]::Error.WriteLine($_.Exception.Message); exit 1 }
}
