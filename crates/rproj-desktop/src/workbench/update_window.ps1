$root = $env:RPROJ_UPDATE_ROOT
$desktop = Join-Path $root 'bin/rproj-desktop.exe'
$from = $env:RPROJ_UPDATE_FROM
$to = $env:RPROJ_UPDATE_TO
$attempt = @{ log = $false; replaced = $false }
$notice = @{ message = ''; retry = $false; log = $false }
$window = $null
$repair = $null
$clock = [Diagnostics.Stopwatch]::StartNew()

function Show-RprojStage($activity) {
    $label.Text = "$activity" + [Environment]::NewLine + "Elapsed $($clock.Elapsed.ToString('hh\:mm\:ss'))"
    [Windows.Forms.Application]::DoEvents()
}

function Show-RprojFailure($message, $canStart) {
    $window.ControlBox = $true
    $window.Text = 'rproj update'
    $window.ClientSize = [Drawing.Size]::new(520, 230)
    $window.Controls.Clear()
    $details = [Windows.Forms.TextBox]::new()
    $details.ReadOnly = $true
    $details.Multiline = $true
    $details.ScrollBars = 'Vertical'
    $details.Dock = 'Fill'
    $details.Text = $message
    $buttons = [Windows.Forms.FlowLayoutPanel]::new()
    $buttons.Dock = 'Bottom'
    $buttons.Height = 45
    if ($attempt.log) {
        $open = [Windows.Forms.Button]::new()
        $open.Text = 'Open log'
        $open.Add_Click({
            $path = Join-Path $root 'rproj-update.log'
            try { Start-Process -FilePath (Join-Path $env:SystemRoot 'System32/notepad.exe') -ArgumentList ('"' + $path + '"') }
            catch { $details.AppendText([Environment]::NewLine + "Log: $path") }
        })
        $buttons.Controls.Add($open)
    }
    if ($canStart) {
        $again = [Windows.Forms.Button]::new()
        $again.AutoSize = $true
        $again.Text = 'Reopen Desktop'
        $again.Add_Click({
            $again.Enabled = $false
            $window.ControlBox = $false
            try {
                Confirm-RprojRegistration $root $version
                Confirm-RprojPair $root $version { [Windows.Forms.Application]::DoEvents() }
                Start-Process -FilePath $desktop -WindowStyle Normal
                $window.Close()
            } catch {
                $details.AppendText([Environment]::NewLine + $_.Exception.Message)
                $again.Enabled = $true
                $window.ControlBox = $true
            }
        })
        $buttons.Controls.Add($again)
    }
    $window.Controls.Add($details)
    $window.Controls.Add($buttons)
    $window.Hide()
    [void]$window.ShowDialog()
}

try {
    $parent = Get-Process -Id ([int]$env:RPROJ_UPDATE_PARENT) -ErrorAction SilentlyContinue
    if ($parent -and !$parent.WaitForExit(120000)) { throw 'Update cancelled. Close the previous Desktop window before retrying.' }
    Add-Type -AssemblyName System.Windows.Forms
    $window = [Windows.Forms.Form]::new()
    $window.Text = "Updating rproj to $to"
    $window.StartPosition = 'CenterScreen'
    $window.ControlBox = $false
    $window.ClientSize = [Drawing.Size]::new(470, 120)
    $label = [Windows.Forms.Label]::new()
    $label.Dock = 'Fill'
    $label.UseMnemonic = $false
    $label.TextAlign = 'MiddleCenter'
    $window.Controls.Add($label)
    $window.Show()
    Show-RprojStage 'Checking the Cargo installation'
    try {
        Invoke-RprojCargoUpdate $root $env:RPROJ_UPDATE_CARGO $from $to $env:RPROJ_UPDATE_WATCH {
            param($stage)
            if ($stage -eq 'Verifying Desktop and CLI') { Show-RprojStage $stage }
            else { Show-RprojStage "Last Cargo activity: $stage" }
        } $attempt
        $notice.message = "Updated rproj to $to."
        $version = $to
    } catch {
        $notice.message = $_.Exception.Message
        $repair = Get-RprojRecovery $root $from $to $attempt { param($stage) Show-RprojStage $stage }
        $notice.retry = !$repair
        $notice.log = $attempt.log
        $version = $from
        if (!$attempt.log) { $notice.message += ' No Cargo log is available for this attempt.' }
    }
    if ($repair) {
        Show-RprojFailure ($notice.message + [Environment]::NewLine + $repair) $false
    } else {
        Show-RprojStage 'Reopening Desktop'
        try {
            [IO.File]::WriteAllText((Join-Path $root 'rproj-update-result.json'), ($notice | ConvertTo-Json -Compress))
            Start-Process -FilePath $desktop -WindowStyle Normal
        } catch {
            Show-RprojFailure ($notice.message + [Environment]::NewLine + "Cannot reopen with the update result. $($_.Exception.Message)") $true
        }
    }
} catch {
    $shell = New-Object -ComObject WScript.Shell
    [void]$shell.Popup("Update interrupted. $($_.Exception.Message)", 0, 'rproj update', 16)
} finally {
    if ($window) { $window.Dispose() }
}
