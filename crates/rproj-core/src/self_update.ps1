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
        $output = [IO.File]::Open($log, 'Create', 'Write', 'Read')
        $build = $null
        try {
            $build = [Diagnostics.Process]::Start($info)
            $copy = $build.StandardError.BaseStream.CopyToAsync($output)
            while (!$build.WaitForExit(250)) { & $progress }
            $copy.GetAwaiter().GetResult() | Out-Null
            if ($build.ExitCode -ne 0) { throw "Cargo update failed (exit $($build.ExitCode)). See $log" }
        } finally {
            if ($build) { $build.Dispose() }
            $output.Dispose()
        }
        $status = & (Join-Path $root 'bin/rproj-desktop.exe') --self-check | ConvertFrom-Json
        if ($LASTEXITCODE -ne 0 -or $status.desktop_version -cne $to -or $status.matching_cli -ne $true) {
            throw 'The updated pair failed its self-check. Run cargo install rproj --locked --force to repair it.'
        }
    } finally {
        foreach ($lock in $locks) { $lock.Dispose() }
    }
}

$root = $env:RPROJ_UPDATE_ROOT
$desktop = Join-Path $root 'bin/rproj-desktop.exe'
$window = $null
try {
    $parent = Get-Process -Id ([int]$env:RPROJ_UPDATE_PARENT) -ErrorAction SilentlyContinue
    if ($parent -and !$parent.WaitForExit(120000)) { throw 'The previous Desktop window did not exit.' }
    Add-Type -AssemblyName System.Windows.Forms
    $window = New-Object Windows.Forms.Form
    $window.Text = "Updating rproj to $env:RPROJ_UPDATE_TO"
    $window.StartPosition = 'CenterScreen'
    $window.ControlBox = $false
    $window.Width = 430
    $window.Height = 125
    $label = New-Object Windows.Forms.Label
    $label.Text = 'Cargo is compiling rproj. Desktop will reopen when it finishes.'
    $label.Dock = 'Fill'
    $label.TextAlign = 'MiddleCenter'
    $bar = New-Object Windows.Forms.ProgressBar
    $bar.Style = 'Marquee'
    $bar.Dock = 'Bottom'
    $window.Controls.Add($label)
    $window.Controls.Add($bar)
    $window.Show()
    Invoke-RprojCargoUpdate $root $env:RPROJ_UPDATE_CARGO $env:RPROJ_UPDATE_FROM $env:RPROJ_UPDATE_TO $env:RPROJ_UPDATE_WATCH { [Windows.Forms.Application]::DoEvents() }
    $result = "Updated rproj to $env:RPROJ_UPDATE_TO."
} catch {
    $result = $_.Exception.Message
} finally {
    if ($window) { $window.Dispose() }
}
try { [IO.File]::WriteAllText((Join-Path $root 'rproj-update-result.txt'), $result) }
finally { Start-Process -FilePath $desktop -WindowStyle Hidden }
