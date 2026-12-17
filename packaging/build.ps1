# Run on Windows with Rust MSVC, the Windows SDK and Inno Setup 6.3 or newer.
[CmdletBinding()]
param([string] $Compiler)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$oldFlags = $env:CARGO_ENCODED_RUSTFLAGS
Push-Location -LiteralPath $root
try {
    if (!$Compiler) {
        $Compiler = @(
            "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
            "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe"
            "$env:ProgramFiles\Inno Setup 6\ISCC.exe"
        ) | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
    }
    if (!$Compiler) { throw 'Install Inno Setup 6 or pass -Compiler with the path to ISCC.exe.' }

    $env:CARGO_ENCODED_RUSTFLAGS = "--remap-path-prefix=$HOME=/home/builder$([char]31)--remap-path-prefix=$root=/src"
    cargo build --locked --release
    if ($LASTEXITCODE) { throw 'Cargo build failed.' }

    $bootstrapper = Join-Path $root 'target\MicrosoftEdgeWebview2Setup.exe'
    if (!(Test-Path -LiteralPath $bootstrapper)) {
        Invoke-WebRequest -Uri 'https://go.microsoft.com/fwlink/p/?LinkId=2124703' -OutFile $bootstrapper -UseBasicParsing
    }
    $sig = Get-AuthenticodeSignature -LiteralPath $bootstrapper
    if ($sig.Status -ne 'Valid' -or $sig.SignerCertificate.Subject -notmatch '^CN=Microsoft Corporation,') {
        throw 'WebView2 bootstrapper signature validation failed.'
    }

    & $Compiler '/Qp' (Join-Path $PSScriptRoot 'YouTube.iss')
    if ($LASTEXITCODE) { throw 'Inno Setup compilation failed.' }

    $setup = 'dist\YouTube-Setup-1.0.0-x64.exe'
    $zip = 'dist\YouTube-Portable-1.0.0-x64.zip'
    New-Item -ItemType Directory -Force -Path 'target\portable' | Out-Null
    Copy-Item -LiteralPath 'target\release\youtube.exe' -Destination 'target\portable\YouTube.exe'
    Compress-Archive -LiteralPath 'target\portable\YouTube.exe','README.md','THIRD-PARTY-NOTICES.txt','assets\YouTube.ico' -DestinationPath $zip -Force
    Get-FileHash -LiteralPath $setup,$zip -Algorithm SHA256 | ForEach-Object {
        $_.Hash.ToLowerInvariant() + '  ' + (Split-Path -Leaf $_.Path)
    } | Set-Content -LiteralPath 'dist\SHA256SUMS.txt' -Encoding ascii
    Get-Content -LiteralPath 'dist\SHA256SUMS.txt'
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS = $oldFlags
    Pop-Location
}
