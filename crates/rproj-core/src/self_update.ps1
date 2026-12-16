$ErrorActionPreference = 'Stop'

function Confirm-RprojRegistration($root, $version) {
    $tracking = [IO.File]::ReadAllText((Join-Path $root '.crates2.json')) | ConvertFrom-Json
    $key = "rproj $version (registry+https://github.com/rust-lang/crates.io-index)"
    $bins = $tracking.installs.$key.bins
    if ($bins -cnotcontains 'rproj.exe' -or $bins -cnotcontains 'rproj-desktop.exe') {
        throw 'Cargo registration changed. Check the installation before retrying.'
    }
}

function Read-RprojProgress($state, [string]$chunk, [bool]$finished) {
    $lines = [regex]::Split(($state.pending + $chunk), '[\r\n]+')
    $state.pending = ''
    $end = $lines.Length
    if (!$finished) {
        $end--
        $state.pending = $lines[$end].Substring(0, [Math]::Min(4096, $lines[$end].Length))
    }
    for ($i = 0; $i -lt $end; $i++) {
        $line = $lines[$i].Trim()
        if ($line -cmatch '^(Compiling|Downloading|Downloaded|Updating|Installing|Replacing|Installed|Finished|Blocking|Locking|Checking)\s+(.+)$') {
            $state.stage = $line.Substring(0, [Math]::Min(100, $line.Length))
        }
        if (!$state.reason -and $line -match '^error(\[.+?\])?:') {
            $state.reason = $line.Substring(0, [Math]::Min(512, $line.Length))
        }
    }
}

function Get-RprojBuildFailure($state, $tail) {
    $details = "$($state.reason) $tail"
    if ($details -match 'failed to download|failed to get successful HTTP|could not resolve|network failure|timeout was reached') {
        return 'Cargo could not download the update. Check your connection and retry.'
    }
    if ($details -match 'linker .+ not found|linking with|LNK[0-9]+') {
        return 'Linking failed. Check MSVC and the Windows SDK, then retry.'
    }
    if ($details -match 'rustc .+ not supported|requires rustc') {
        return 'The update needs a newer Rust compiler. Check the required version in the log.'
    }
    if ($details -match 'access is denied|permission denied|os error 32') {
        return 'Close other rproj processes and check write access to the Cargo installation.'
    }
    return 'Cargo could not build or install the update. Check the diagnostic log and retry.'
}

function Invoke-RprojCargoUpdate($root, $cargo, $from, $to, $watch, $progress, $attempt = @{}) {
    $locks = @()
    try {
        if ($to -cnotmatch '\A[0-9]+\.[0-9]+\.[0-9]+\z' -or [version]$to -le [version]$from) {
            throw 'Invalid Cargo update version.'
        }
        [IO.Directory]::CreateDirectory($watch) | Out-Null
        foreach ($name in @('start.lock', 'owner.lock')) {
            $lock = [IO.File]::Open((Join-Path $watch $name), 'OpenOrCreate', 'ReadWrite', 'ReadWrite')
            $locks += $lock
            try { $lock.Lock(0, [long]::MaxValue) }
            catch { throw 'Stop Watch and close other rproj updates before retrying.' }
        }
        Confirm-RprojRegistration $root $from
        $log = Join-Path $root 'rproj-update.log'
        $info = New-Object Diagnostics.ProcessStartInfo
        $info.FileName = $cargo
        $info.WorkingDirectory = $root
        $info.Arguments = "install --color never --locked --registry crates-io --root . --version =$to rproj"
        $info.EnvironmentVariables['RUSTUP_AUTO_INSTALL'] = '0'
        if ($env:RPROJ_UPDATE_TOOLCHAIN) {
            $info.EnvironmentVariables['RUSTUP_TOOLCHAIN'] = $env:RPROJ_UPDATE_TOOLCHAIN
        }
        $info.StandardErrorEncoding = [Text.Encoding]::UTF8
        $info.CreateNoWindow = $true
        $info.UseShellExecute = $false
        $info.RedirectStandardError = $true
        $build = [Diagnostics.Process]::Start($info)
        try {
            $state = @{ stage = 'Preparing Cargo installation'; pending = ''; reason = '' }
            $tail = [Text.StringBuilder]::new()
            $buffer = [char[]]::new(4096)
            do {
                $read = $build.StandardError.ReadAsync($buffer, 0, $buffer.Length)
                while (!$read.Wait(250)) {
                    try { & $progress $state.stage } catch { $progress = {} }
                }
                $count = $read.Result
                [void]$tail.Append($buffer, 0, $count)
                if ($tail.Length -gt 65536) { [void]$tail.Remove(0, $tail.Length - 65536) }
                Read-RprojProgress $state ([string]::new($buffer, 0, $count)) ($count -eq 0)
                try { & $progress $state.stage } catch { $progress = {} }
            } while ($count -gt 0)
            while (!$build.WaitForExit(250)) {
                try { & $progress $state.stage } catch { $progress = {} }
            }
            try {
                [IO.File]::WriteAllText($log, ($state.reason + [Environment]::NewLine + $tail.ToString()))
                $attempt.log = $true
            } catch { $attempt.log = $false }
            if ($build.ExitCode -ne 0) {
                if (!$attempt.log) { throw 'Cargo could not install the update or save its log. Check free space and write access, then retry.' }
                throw (Get-RprojBuildFailure $state $tail.ToString())
            }
        } finally {
            # Keep the Watch locks until Cargo has finished even if reading its log fails.
            if (!$build.HasExited) {
                $build.StandardError.Close()
                $build.WaitForExit()
            }
            $build.Dispose()
        }
        try { & $progress 'Verifying Desktop and CLI' } catch {}
        Confirm-RprojRegistration $root $to
        $attempt.replaced = $true
        Confirm-RprojPair $root $to $progress
    } finally {
        foreach ($lock in $locks) { $lock.Dispose() }
    }
}

function Get-RprojRecovery($root, $from, $to, $attempt, $progress = {}) {
    $version = if ($attempt.replaced) { $to } else { $from }
    try { Confirm-RprojRegistration $root $version }
    catch {
        $quotedRoot = $root.Replace("'", "''")
        return "Cargo ownership could not be verified. Check in PowerShell: cargo install --list --root '$quotedRoot'"
    }
    if (!$attempt.replaced) {
        try { Confirm-RprojPair $root $from $progress; return $null } catch {}
    }
    $quotedRoot = $root.Replace("'", "''")
    return "Repair in PowerShell: cargo install rproj --locked --registry crates-io --version '=$version' --force --root '$quotedRoot'"
}

function Confirm-RprojPair($root, $to, $progress = {}) {
    $info = New-Object Diagnostics.ProcessStartInfo
    $info.FileName = Join-Path $root 'bin/rproj-desktop.exe'
    $info.Arguments = '--self-check'
    $info.WorkingDirectory = $root
    $info.UseShellExecute = $false
    $info.CreateNoWindow = $true
    $info.RedirectStandardOutput = $true
    $check = [Diagnostics.Process]::Start($info)
    try {
        $read = $check.StandardOutput.ReadToEndAsync()
        $timer = [Diagnostics.Stopwatch]::StartNew()
        while (!$check.WaitForExit(150) -or !$read.IsCompleted) {
            if ($timer.ElapsedMilliseconds -ge 30000) {
                if (!$check.HasExited) { $check.Kill() }
                throw 'Desktop self-check timed out.'
            }
            try { & $progress 'Verifying Desktop and CLI' } catch { $progress = {} }
            if ($check.HasExited -and !$read.IsCompleted) { [void]$read.Wait(150) }
        }
        if ($check.ExitCode -ne 0) { throw 'Desktop self-check failed.' }
        $status = $read.GetAwaiter().GetResult() | ConvertFrom-Json
        if ($status.desktop_version -cne $to -or $status.matching_cli -ne $true) {
            throw 'Mismatched rproj pair.'
        }
    } finally { $check.Dispose() }
}
