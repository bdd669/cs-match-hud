<#
.SYNOPSIS
  Generate the independent CS Match HUD Widget signing certificate.
#>
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$certPassword = if ($env:WIDGET_SIGNING_CERT_PASSWORD) { $env:WIDGET_SIGNING_CERT_PASSWORD } else { 'csmatchhud' }

$root = $PSScriptRoot
$certsDir = Join-Path $root 'certs'
$pfxPath = Join-Path $certsDir 'CSMatchHudWidget.pfx'
$cerPath = Join-Path $certsDir 'CSMatchHudWidget.cer'
$contractPath = Join-Path $root 'signing-contract.json'

foreach ($path in @($pfxPath, $cerPath)) {
    if (Test-Path -LiteralPath $path) {
        throw "Refusing to overwrite existing signing material: $path"
    }
}

New-Item -ItemType Directory -Path $certsDir -Force | Out-Null
$certificate = New-SelfSignedCertificate `
    -Type Custom `
    -Subject 'CN=CSMatchHud' `
    -FriendlyName 'CS Match HUD Widget Code Signing' `
    -CertStoreLocation 'Cert:\CurrentUser\My' `
    -KeyAlgorithm RSA `
    -KeyLength 3072 `
    -HashAlgorithm SHA256 `
    -KeyExportPolicy Exportable `
    -KeyUsage DigitalSignature `
    -NotAfter (Get-Date).AddYears(5) `
    -TextExtension @('2.5.29.37={text}1.3.6.1.5.5.7.3.3')

try {
    $securePassword = ConvertTo-SecureString -String $certPassword -AsPlainText -Force
    Export-PfxCertificate -Cert $certificate -FilePath $pfxPath -Password $securePassword | Out-Null
    Export-Certificate -Cert $certificate -FilePath $cerPath -Type CERT | Out-Null

    $thumbprint = ($certificate.Thumbprint -replace '[^0-9A-Fa-f]', '').ToUpperInvariant()
    $contract = Get-Content -LiteralPath $contractPath -Raw -Encoding UTF8 | ConvertFrom-Json
    $contract.publisher = 'CN=CSMatchHud'
    $contract.certificateThumbprint = $thumbprint
    $contractJson = $contract | ConvertTo-Json -Depth 8
    $utf8NoBom = [System.Text.UTF8Encoding]::new($false)
    [System.IO.File]::WriteAllText($contractPath, $contractJson + [Environment]::NewLine, $utf8NoBom)

    Write-Host "CS Match HUD signing certificate generated: $thumbprint"
    Write-Host "Back up both files outside the repository: $pfxPath and $cerPath"
} finally {
    Remove-Item -LiteralPath "Cert:\CurrentUser\My\$($certificate.Thumbprint)" -Force -ErrorAction SilentlyContinue
}
