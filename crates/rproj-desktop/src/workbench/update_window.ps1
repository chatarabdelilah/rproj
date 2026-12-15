$root = $env:RPROJ_UPDATE_ROOT
$desktop = Join-Path $root 'bin/rproj-desktop.exe'
$window = $null
$reopen = $false
try {
    $parent = Get-Process -Id ([int]$env:RPROJ_UPDATE_PARENT) -ErrorAction SilentlyContinue
    if ($parent -and !$parent.WaitForExit(120000)) { throw 'Update cancelled. Close the previous Desktop window before retrying.' }
    $reopen = $true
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
finally {
    if ($reopen) { Start-Process -FilePath $desktop -WindowStyle Normal }
}
