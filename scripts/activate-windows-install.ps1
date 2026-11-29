#Requires -Version 5.1
param(
    [Parameter(Mandatory)][string]$Root,
    [Parameter(Mandatory)][string]$Bundle,
    [Parameter(Mandatory)][string]$Launchers,
    [Parameter(Mandatory)][string]$Version,
    [switch]$RegisterUserPath
)
$ErrorActionPreference = 'Stop'
New-Item -ItemType Directory -Path $Root -Force | Out-Null
$lock = $null
$activation = $null
$destination = $null
$published = $false
$watchLocks = @()
try {
    $lock = [IO.File]::Open((Join-Path $Root 'install.lock'), 'OpenOrCreate', 'ReadWrite', 'None')
    $marker = Join-Path $Root 'active-bundle'
    $id = [Guid]::NewGuid().ToString('N')
    $versions = Join-Path $Root 'versions'
    $destination = Join-Path $versions $id
    $bin = Join-Path $Root 'bin'
    if (Test-Path -LiteralPath $marker) {
        $active = [IO.File]::ReadAllText($marker)
        if ($active -cnotmatch '^[a-f0-9]{32}$') { throw 'The active rproj bundle identifier is invalid.' }
        $existing = Join-Path (Join-Path $versions $active) 'build.json'
        $installedVersion = (Get-Content -LiteralPath $existing -Raw | ConvertFrom-Json).version
        if ([version]$installedVersion -ge [version]$Version) { throw 'This installer must be newer than the active rproj version.' }
    }
    New-Item -ItemType Directory -Path $versions, $bin -Force | Out-Null
    Copy-Item -LiteralPath $Bundle -Destination $destination -Recurse
    $desktop = Join-Path $destination 'rproj-desktop.exe'
    $info = New-Object Diagnostics.ProcessStartInfo
    $info.FileName = $desktop
    $info.Arguments = '--self-check'
    $info.UseShellExecute = $false
    $info.RedirectStandardOutput = $true
    $info.CreateNoWindow = $true
    $check = [Diagnostics.Process]::Start($info)
    try {
        $output = $check.StandardOutput.ReadToEndAsync()
        if (!$check.WaitForExit(30000)) { $check.Kill(); throw 'The bundled desktop self-check timed out.' }
        if ($check.ExitCode -ne 0) { throw 'The bundled desktop self-check failed.' }
        $status = $output.GetAwaiter().GetResult() | ConvertFrom-Json
        if ($status.desktop_version -cne $Version -or $status.matching_cli -ne $true) {
            throw 'The bundled desktop and CLI versions did not match.'
        }
    } finally { $check.Dispose() }
    foreach ($name in @('rproj.exe', 'rproj-desktop.exe')) {
        $launcher = Join-Path $bin $name
        if (!(Test-Path -LiteralPath $launcher -PathType Leaf)) {
            $pendingLauncher = "$launcher.$id"
            try {
                Copy-Item -LiteralPath (Join-Path $Launchers $name) -Destination $pendingLauncher
                [IO.File]::Move($pendingLauncher, $launcher)
            } finally {
                if ([IO.File]::Exists($pendingLauncher)) { [IO.File]::Delete($pendingLauncher) }
            }
        }
    }
    $activation = Join-Path $Root "activate-$id"
    [IO.File]::WriteAllText($activation, $id, [Text.Encoding]::ASCII)
    # Match the CLI's Watch start and supervisor locks through pointer publication.
    $watchDirectory = Join-Path $Root 'data/watch'
    New-Item -ItemType Directory -Path $watchDirectory -Force | Out-Null
    foreach ($name in @('start.lock', 'owner.lock')) {
        $watchLock = [IO.File]::Open((Join-Path $watchDirectory $name), 'OpenOrCreate', 'ReadWrite', 'ReadWrite')
        $watchLocks += $watchLock
        try { $watchLock.Lock(0, [long]::MaxValue) }
        catch { throw 'Watch or another rproj command is active. Wait for it to stop before updating.' }
    }
    $environment = $null
    $pathChanged = $false
    try {
        if ($RegisterUserPath) {
            $environment = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey('Environment')
            $savedPath = $environment.GetValue('Path', $null, [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
            if ($null -ne $savedPath) { $savedKind = $environment.GetValueKind('Path') }
            $entries = @(([string]$savedPath).Split(';') | Where-Object {
                $_ -and [Environment]::ExpandEnvironmentVariables($_.Trim().Trim('"')).TrimEnd('\') -ine $bin
            })
            $environment.SetValue('Path', ((@($bin) + $entries) -join ';'), [Microsoft.Win32.RegistryValueKind]::ExpandString)
            $pathChanged = $true
        }
        if ([IO.File]::Exists($marker)) { [IO.File]::Replace($activation, $marker, (Join-Path $Root 'previous-bundle')) }
        else { [IO.File]::Move($activation, $marker) }
        $published = $true
    } catch {
        if ($pathChanged) {
            if ($null -eq $savedPath) { $environment.DeleteValue('Path') }
            else { $environment.SetValue('Path', $savedPath, $savedKind) }
        }
        throw
    } finally { if ($environment) { $environment.Dispose() } }
    try {
        if (!$RegisterUserPath) { return }
        $machinePath = [Environment]::GetEnvironmentVariable('Path', 'Machine')
        $winner = $machinePath.Split(';') | ForEach-Object {
            $entry = [Environment]::ExpandEnvironmentVariables($_.Trim().Trim('"'))
            if ($entry -and [IO.Path]::IsPathRooted($entry)) {
                $candidate = Join-Path $entry 'rproj.exe'
                if ([IO.File]::Exists($candidate)) { $candidate }
            }
        } | Select-Object -First 1
        $warning = Join-Path $Root 'path-warning.txt'
        if ($winner -and $winner -ine (Join-Path $bin 'rproj.exe')) {
            [IO.File]::WriteAllText($warning, "System PATH resolves rproj to $winner. Use $(Join-Path $bin 'rproj.exe') for the managed CLI.")
        } elseif ([IO.File]::Exists($warning)) { [IO.File]::Delete($warning) }
    } catch { Write-Warning $_ }
} catch {
    if ($lock) { [IO.File]::WriteAllText((Join-Path $Root 'install-error.txt'), $_.Exception.Message) }
    Write-Error -ErrorAction Continue $_
    exit 1
} finally {
    if ($activation -and [IO.File]::Exists($activation)) { [IO.File]::Delete($activation) }
    if (!$published -and $destination -and (Test-Path -LiteralPath $destination -PathType Container)) {
        try {
            $resolved = (Resolve-Path -LiteralPath $destination).ProviderPath
            $parent = (Resolve-Path -LiteralPath $versions).ProviderPath
            if ((Split-Path -Parent $resolved) -ieq $parent -and (Split-Path -Leaf $resolved) -ceq $id) {
                Remove-Item -LiteralPath $resolved -Recurse -Force
            }
        } catch { Write-Warning $_ }
    }
    foreach ($watchLock in $watchLocks) { $watchLock.Dispose() }
    if ($lock) { $lock.Dispose() }
}
