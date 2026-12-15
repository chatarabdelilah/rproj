#Requires -Version 7.2
using namespace System.Security.Cryptography
param([Parameter(Mandatory)][ValidatePattern('^[a-zA-Z0-9_-]+$')][string]$Name)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'windows-update-manifest.ps1')
# CNG defaults to a per-user key and refuses to overwrite an existing name.
$options = [CngKeyCreationParameters]::new()
$options.ExportPolicy = [CngExportPolicies]::None
$options.KeyUsage = [CngKeyUsages]::Signing
$key = [CngKey]::Create([CngAlgorithm]::ECDsaP256, "rproj-update-$Name", $options)
try {
    $signer = [ECDsaCng]::new($key)
    try { Get-RprojUpdatePublicKey $signer } finally { $signer.Dispose() }
} finally { $key.Dispose() }
