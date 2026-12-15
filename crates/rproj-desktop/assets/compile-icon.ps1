$ErrorActionPreference = 'Stop'
$output = $args[0]
$tool = Get-Command rc.exe -ErrorAction SilentlyContinue
$compiler = if ($tool) { $tool.Source } else {
    $kit = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits/10/bin'
    Get-ChildItem -LiteralPath $kit -Directory -ErrorAction SilentlyContinue |
        Where-Object Name -Match '^\d+\.\d+\.\d+\.\d+$' |
        Sort-Object { [version]$_.Name } -Descending |
        ForEach-Object { Join-Path $_.FullName 'x64/rc.exe' } |
        Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } |
        Select-Object -First 1
}
if (!$compiler) { throw 'The Windows SDK resource compiler (rc.exe) is required.' }
if ($output -eq '--check-only') { return }
if (!$output -or ![IO.Path]::IsPathRooted($output)) {
    throw 'An absolute output path is required for the Windows icon resource.'
}
Push-Location -LiteralPath $PSScriptRoot
try {
    & $compiler /nologo /fo $output rproj.rc
    if ($LASTEXITCODE -ne 0 -or !(Test-Path -LiteralPath $output -PathType Leaf)) {
        throw 'Could not compile the Windows icon resource.'
    }
} finally {
    Pop-Location
}
