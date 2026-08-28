<#
.SYNOPSIS
  Build signed MSIX for distribution (developer machine only).
  Output: gamebar-widget/dist/ (msix + cer + install.ps1 + dependencies)
#>
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$Root = Split-Path -Parent $MyInvocation.MyCommand.Path
$ProjectDir = Join-Path $Root 'CSMatchHudWidget'
$CsprojPath = Join-Path $ProjectDir 'CSMatchHudWidget.csproj'
$CertsDir = Join-Path $Root 'certs'
$DistDir = Join-Path $Root 'dist'
$PfxPath = Join-Path $CertsDir 'CSMatchHudWidget.pfx'
$CerPath = Join-Path $CertsDir 'CSMatchHudWidget.cer'
$SigningContractPath = Join-Path $Root 'signing-contract.json'
$SigningContract = Get-Content -LiteralPath $SigningContractPath -Raw -Encoding UTF8 | ConvertFrom-Json
$CertPassword = if ($env:WIDGET_SIGNING_CERT_PASSWORD) { $env:WIDGET_SIGNING_CERT_PASSWORD } else { 'csmatchhud' }
$CertSubject = [string]$SigningContract.publisher
$CertThumbprint = ([string]$SigningContract.certificateThumbprint -replace '[^0-9A-Fa-f]', '').ToUpperInvariant()
$TimestampUrl = [string]$SigningContract.timestampUrl
$TimestampDigestAlgorithm = [string]$SigningContract.timestampDigestAlgorithm

function Get-TimestampUrls {
    $urls = @()
    $candidates = @($TimestampUrl)
    if ($SigningContract.PSObject.Properties.Name -contains 'timestampUrls') {
        $candidates += @($SigningContract.timestampUrls)
    }
    $candidates += @(
        'http://timestamp.digicert.com',
        'http://timestamp.sectigo.com',
        'http://timestamp.comodoca.com/rfc3161',
        'http://timestamp.globalsign.com/tsa/r6advanced1',
        'http://ts.ssl.com',
        'http://timestamp.acs.microsoft.com'
    )
    foreach ($candidate in $candidates) {
        $url = [string]$candidate
        if ($url -and ($urls -notcontains $url)) {
            $urls += $url
        }
    }
    return @($urls)
}

function Find-SignTool {
    $kitsRoot = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\bin'
    if (Test-Path -LiteralPath $kitsRoot) {
        $found = Get-ChildItem -LiteralPath $kitsRoot -Directory -ErrorAction SilentlyContinue |
            Sort-Object Name -Descending |
            ForEach-Object { Join-Path $_.FullName 'x64\signtool.exe' } |
            Where-Object { Test-Path -LiteralPath $_ } |
            Select-Object -First 1
        if ($found) { return $found }
    }
    $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
    if (Test-Path $vswhere) {
        $found = & $vswhere -latest -find '**\signtool.exe' | Where-Object { $_ -match '\\x64\\signtool\.exe$' } | Select-Object -First 1
        if ($found) { return $found }
    }
    return $null
}

function Find-BuiltPackage {
    $appxSearchRoots = @(
        (Join-Path $ProjectDir 'bin\x64\Release\AppPackages'),
        (Join-Path $ProjectDir 'AppPackages')
    )
    foreach ($searchRoot in $appxSearchRoots) {
        if (-not (Test-Path $searchRoot)) { continue }
        $appx = Get-ChildItem -Path $searchRoot -Include '*.appx', '*.msix' -Recurse -File |
            Where-Object { $_.Name -notmatch '\.(appxsym|appxupload)$' } |
            Sort-Object LastWriteTime -Descending |
            Select-Object -First 1
        if ($appx) { return $appx }
    }
    return $null
}

function Test-PackageTimestamp([string]$PackagePath) {
    $signature = Get-AuthenticodeSignature -LiteralPath $PackagePath
    return [bool]$signature.SignerCertificate -and [bool]$signature.TimeStamperCertificate
}

function Sign-PackageWithTimestamp([string]$PackagePath) {
    $signtool = Find-SignTool
    if (-not $signtool) {
        throw 'SignTool not found. Install the Windows 10/11 SDK (Signing Tools).'
    }
    $urls = Get-TimestampUrls
    foreach ($url in $urls) {
        for ($attempt = 1; $attempt -le 3; $attempt++) {
            Write-Host "==> Sign with timestamp $url (attempt $attempt of 3)"
            & $signtool sign /fd SHA256 /td $TimestampDigestAlgorithm /tr $url /f $PfxPath /p $CertPassword $PackagePath
            if ($LASTEXITCODE -eq 0 -and (Test-PackageTimestamp $PackagePath)) {
                Write-Host "==> Timestamp succeeded: $url"
                return
            }
            Start-Sleep -Seconds (2 * $attempt)
        }
    }
    throw "Failed to timestamp $PackagePath after trying: $($urls -join ', ')"
}

function Find-MsBuild {
    $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
    if (Test-Path $vswhere) {
        $found = & $vswhere -latest -requires Microsoft.Component.MSBuild -find 'MSBuild\**\Bin\MSBuild.exe' |
            Select-Object -First 1
        if ($found) { return $found }
    }
    $candidates = @(
        "$env:ProgramFiles\Microsoft Visual Studio\18\Community\MSBuild\Current\Bin\MSBuild.exe",
        "$env:ProgramFiles\Microsoft Visual Studio\2022\Community\MSBuild\Current\Bin\MSBuild.exe",
        "$env:ProgramFiles\Microsoft Visual Studio\2022\Professional\MSBuild\Current\Bin\MSBuild.exe",
        "${env:ProgramFiles(x86)}\Microsoft Visual Studio\2019\Community\MSBuild\Current\Bin\MSBuild.exe"
    )
    return $candidates | Where-Object { Test-Path $_ } | Select-Object -First 1
}

function Assert-SigningCertificate {
    if ($CertThumbprint -notmatch '^[0-9A-F]{40}$') {
        throw 'signing-contract.json does not contain a valid CS Match HUD certificate thumbprint. Run generate-signing-certificate.ps1 first.'
    }
    foreach ($required in @($PfxPath, $CerPath)) {
        if (-not (Test-Path -LiteralPath $required -PathType Leaf)) {
            throw "Missing CS Match HUD signing material: $required`nGenerate or restore the independently backed-up certificate."
        }
    }

    $securePassword = ConvertTo-SecureString -String $CertPassword -Force -AsPlainText
    $pfx = [System.Security.Cryptography.X509Certificates.X509Certificate2]::new(
        $PfxPath,
        $securePassword,
        [System.Security.Cryptography.X509Certificates.X509KeyStorageFlags]::EphemeralKeySet
    )
    $cer = [System.Security.Cryptography.X509Certificates.X509Certificate2]::new($CerPath)
    foreach ($item in @($pfx, $cer)) {
        $thumbprint = ($item.Thumbprint -replace '[^0-9A-Fa-f]', '').ToUpperInvariant()
        if ($thumbprint -ne $CertThumbprint) {
            throw "Signing certificate thumbprint changed. Expected $CertThumbprint, actual $thumbprint"
        }
        if ($item.Subject -ne $CertSubject) {
            throw "Signing certificate subject changed. Expected '$CertSubject', actual '$($item.Subject)'"
        }
        if ((Get-Date) -lt $item.NotBefore -or (Get-Date) -gt $item.NotAfter) {
            throw "Signing certificate is outside its validity period: $($item.NotBefore) - $($item.NotAfter)"
        }
        $hasCodeSigningEku = @($item.Extensions | Where-Object { $_.Oid.Value -eq '2.5.29.37' } | ForEach-Object {
            $_.EnhancedKeyUsages | Where-Object { $_.Value -eq '1.3.6.1.5.5.7.3.3' }
        }).Count -gt 0
        if (-not $hasCodeSigningEku) { throw 'Signing certificate lacks the Code Signing EKU' }
    }
    if (-not $pfx.HasPrivateKey) { throw 'The fixed PFX does not contain its private key' }
    if (-not $TimestampUrl -or $TimestampDigestAlgorithm -ne 'SHA256') {
        throw 'signing-contract.json must configure an RFC 3161 timestamp URL and SHA256 digest'
    }
    Write-Host "==> Fixed signing certificate verified: $CertThumbprint"
}

$netCoreRefPath = "${env:ProgramFiles(x86)}\Reference Assemblies\Microsoft\Framework\.NETCore\v5.0"
if (-not (Test-Path $netCoreRefPath)) {
    throw @"
Missing UWP reference assemblies: $netCoreRefPath
Install Visual Studio workload: Universal Windows Platform development
"@
}

$msbuild = Find-MsBuild
if (-not $msbuild) {
    throw 'MSBuild not found. Install Visual Studio with UWP workload.'
}

Assert-SigningCertificate

Write-Host '==> Sync widget version to Package.appxmanifest...'
$RepoRoot = Split-Path -Parent $Root
& node (Join-Path $RepoRoot 'scripts/widget-version.mjs') sync
if ($LASTEXITCODE -ne 0) {
    throw "widget-version sync failed with exit code $LASTEXITCODE"
}

Write-Host '==> Sync widget icons from main app...'
& (Join-Path $Root 'sync-widget-icons.ps1')

Write-Host "==> Build Release appx: $msbuild"
$buildArgs = @(
    $CsprojPath,
    '/restore',
    '/t:Rebuild',
    '/p:Configuration=Release',
    '/p:Platform=x64',
    '/p:AppxPackageSigningEnabled=true',
    "/p:PackageCertificateKeyFile=$PfxPath",
    "/p:PackageCertificatePassword=$CertPassword",
    "/p:AppxPackageSigningTimestampServerUrl=$TimestampUrl",
    "/p:AppxPackageSigningTimestampDigestAlgorithm=$TimestampDigestAlgorithm",
    '/p:AppxBundle=Never',
    '/p:GenerateAppInstallerFile=false',
    '/v:minimal'
)
& $msbuild @buildArgs
$msbuildExit = $LASTEXITCODE
$appx = Find-BuiltPackage

if ($msbuildExit -ne 0) {
    if (-not $appx) {
        throw "MSBuild failed with exit code $msbuildExit"
    }
    Write-Host "==> MSBuild signing/timestamp failed (exit $msbuildExit). Retrying SignTool with fallback timestamp servers..."
    Sign-PackageWithTimestamp $appx.FullName
} elseif (-not $appx) {
    throw 'No .appx or .msix found under AppPackages'
} elseif (-not (Test-PackageTimestamp $appx.FullName)) {
    Write-Host '==> Package is missing an RFC 3161 timestamp. Signing with fallback timestamp servers...'
    Sign-PackageWithTimestamp $appx.FullName
}

Write-Host "==> Package found: $($appx.FullName)"

if (Test-Path -LiteralPath $DistDir) {
    Get-ChildItem -LiteralPath $DistDir -Force | Remove-Item -Recurse -Force
} else {
    New-Item -ItemType Directory -Force -Path $DistDir | Out-Null
}
$distPackageName = "CSMatchHudWidget$($appx.Extension)"
$distAppx = Join-Path $DistDir $distPackageName
$distCer = Join-Path $DistDir 'CSMatchHudWidget.cer'
$distInstall = Join-Path $DistDir 'install.ps1'

Copy-Item -Path $appx.FullName -Destination $distAppx -Force
Copy-Item -Path $CerPath -Destination $distCer -Force

$depSource = Join-Path (Split-Path $appx.FullName -Parent) 'Dependencies\x64'
$depDest = Join-Path $DistDir 'Dependencies\x64'
if (Test-Path $depSource) {
    New-Item -ItemType Directory -Force -Path $depDest | Out-Null
    Get-ChildItem -Path $depSource -Filter '*.appx' | ForEach-Object {
        Copy-Item -Path $_.FullName -Destination (Join-Path $depDest $_.Name) -Force
    }
}

Copy-Item -Path (Join-Path $Root 'install-user.ps1') -Destination $distInstall -Force
$installContent = Get-Content -LiteralPath $distInstall -Raw -Encoding UTF8
if (-not $installContent.Contains('__CSMATCHHUD_CERTIFICATE_THUMBPRINT__')) {
    throw 'install-user.ps1 is missing the certificate thumbprint injection token'
}
$installContent = $installContent.Replace('__CSMATCHHUD_CERTIFICATE_THUMBPRINT__', $CertThumbprint)
$utf8Bom = New-Object System.Text.UTF8Encoding $true
[System.IO.File]::WriteAllText($distInstall, $installContent, $utf8Bom)

Write-Host '==> Verify signatures and generate release-contract.json...'
& (Join-Path $Root 'verify-release.ps1') -PayloadDir $DistDir -GenerateReleaseContract
if ($LASTEXITCODE -ne 0) {
    throw "release verification failed with exit code $LASTEXITCODE"
}

Write-Host '==> Package release zip...'
& (Join-Path $Root 'package-release.ps1')

Write-Host ''
Write-Host 'Release build complete.'
Write-Host "  Dist folder: $DistDir"
Write-Host '  Files:'
Write-Host "    - $distPackageName"
Write-Host '    - CSMatchHudWidget.cer'
Write-Host '    - Dependencies\x64\*.appx'
Write-Host '    - install.ps1'
Write-Host '    - release-contract.json'
Write-Host '    - CSMatchHudGameBarWidget-*.zip'
