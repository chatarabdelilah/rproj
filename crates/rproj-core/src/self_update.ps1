$ErrorActionPreference = 'Stop'

function Invoke-RprojCargoUpdate($root, $cargo, $from, $to, $watch, $progress) {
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
        $tracking = [IO.File]::ReadAllText((Join-Path $root '.crates2.json')) | ConvertFrom-Json
        $key = "rproj $from (registry+https://github.com/rust-lang/crates.io-index)"
        $bins = $tracking.installs.$key.bins
        if ($bins -cnotcontains 'rproj.exe' -or $bins -cnotcontains 'rproj-desktop.exe') {
            throw 'Cargo registration changed. Reopen Desktop and check again.'
        }
        $log = Join-Path $root 'rproj-update.log'
        $info = New-Object Diagnostics.ProcessStartInfo
        $info.FileName = $cargo
        $info.WorkingDirectory = $root
        $info.Arguments = "install --locked --registry crates-io --root . --version =$to rproj"
        $info.CreateNoWindow = $true
        $info.UseShellExecute = $false
        $info.RedirectStandardError = $true
        $build = [Diagnostics.Process]::Start($info)
        try {
            # Drain stderr during compilation but retain only the last 64 Ki characters.
            $tail = [Text.StringBuilder]::new()
            $buffer = [char[]]::new(4096)
            do {
                $read = $build.StandardError.ReadAsync($buffer, 0, $buffer.Length)
                while (!$read.Wait(250)) { & $progress }
                $count = $read.Result
                [void]$tail.Append($buffer, 0, $count)
                if ($tail.Length -gt 65536) { [void]$tail.Remove(0, $tail.Length - 65536) }
                & $progress
            } while ($count -gt 0)
            while (!$build.WaitForExit(250)) { & $progress }
            [IO.File]::WriteAllText($log, $tail.ToString())
            if ($build.ExitCode -ne 0) { throw "Cargo update failed (exit $($build.ExitCode)). See $log" }
        } finally { $build.Dispose() }
        $status = & (Join-Path $root 'bin/rproj-desktop.exe') --self-check | ConvertFrom-Json
        if ($LASTEXITCODE -ne 0 -or $status.desktop_version -cne $to -or $status.matching_cli -ne $true) {
            $quotedRoot = $root.Replace("'", "''")
            throw "The updated pair failed its self-check. Repair in PowerShell with cargo install rproj --locked --force --root '$quotedRoot'"
        }
    } finally {
        foreach ($lock in $locks) { $lock.Dispose() }
    }
}
