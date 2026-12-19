# Run from a Windows x64 checkout with Rust MSVC and Inno Setup 6.
[CmdletBinding()]
param([string]$Compiler = "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe")

$ErrorActionPreference = 'Stop'
Push-Location (Join-Path $PSScriptRoot '..')
try {
    if (!(Test-Path -LiteralPath $Compiler -PathType Leaf)) { throw "Missing Inno Setup compiler: $Compiler" }
    $metadata = cargo metadata --format-version 1 --no-deps --locked | ConvertFrom-Json
    if ($LASTEXITCODE) { throw 'cargo metadata failed' }
    $version = ($metadata.packages | Where-Object name -eq 'audiobridge').version
    if ($version -notmatch '^\d+\.\d+\.\d+(-[a-z0-9.-]+)?$') { throw 'Invalid version' }
    if ((rustc -vV) -notcontains 'host: x86_64-pc-windows-msvc') { throw 'Use x86_64-pc-windows-msvc' }
    $messages = cargo build --release --locked --message-format=json-render-diagnostics
    if ($LASTEXITCODE) { throw 'Release build failed' }
    $build = $messages | ForEach-Object { $_ | ConvertFrom-Json } | Where-Object {
        $_.reason -eq 'build-script-executed' -and $_.package_id -eq $metadata.packages[0].id
    }
    $icon = Join-Path $build.out_dir 'AudioBridge.ico'
    $out = New-Item -ItemType Directory -Force -Path 'dist/release'
    $base = "AudioBridge-$version-win-x64"
    $stage = New-Item -ItemType Directory -Force -Path "target/package-$version"
    Copy-Item 'target/release/audiobridge.exe' "$stage/AudioBridge.exe" -Force
    Copy-Item 'docs/START.txt' $stage -Force
    Compress-Archive -LiteralPath "$stage/AudioBridge.exe","$stage/START.txt" -DestinationPath "$out/$base-portable.zip" -Force
    & $Compiler /Q "/DAppVersion=$version" "/DAppIcon=$icon" "/F$base-setup" 'packaging/AudioBridge.iss'
    if ($LASTEXITCODE) { throw 'Installer build failed' }
    $hashes = foreach ($name in "$base-setup.exe","$base-portable.zip") {
        $hash = (Get-FileHash -LiteralPath "$out/$name" -Algorithm SHA256).Hash.ToLowerInvariant()
        "$hash  $name"
    }
    $hashes | Set-Content -LiteralPath "$out/SHA256SUMS.txt" -Encoding ASCII
    $hashes
} finally {
    Pop-Location
}
