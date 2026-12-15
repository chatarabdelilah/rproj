#Requires -Version 7.2
using namespace System.Security.Cryptography

function Get-RprojUpdatePublicKey([ECDsa]$Key) {
    $parameters = $Key.ExportParameters($false)
    if ($parameters.Curve.Oid.Value -ne '1.2.840.10045.3.1.7') { throw 'Expected a P-256 update key.' }
    [Convert]::ToHexString([byte[]](@(4) + $parameters.Q.X + $parameters.Q.Y)).ToLowerInvariant()
}

function New-RprojUpdateManifest([ECDsa]$Key, [string]$Name, [string]$Digest) {
    if ($Name -cnotmatch '\Arproj-\d+\.\d+\.\d+-windows-x86_64-community-setup\.exe\z' -or
        $Digest -cnotmatch '\A[a-f0-9]{64}\z') { throw 'Invalid community installer name or digest.' }
    $message = [Text.Encoding]::UTF8.GetBytes("rproj-community-alpha-v1`n$Name`n$Digest`n")
    $format = [DSASignatureFormat]::IeeeP1363FixedFieldConcatenation
    $signature = $Key.SignData($message, [HashAlgorithmName]::SHA256, $format)
    if (!$Key.VerifyData($message, $signature, [HashAlgorithmName]::SHA256, $format)) {
        throw 'Update manifest signing failed.'
    }
    [ordered]@{ sha256 = $Digest; signature = [Convert]::ToHexString($signature).ToLowerInvariant() } | ConvertTo-Json -Compress
}
