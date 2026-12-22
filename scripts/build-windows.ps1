# Run from a fresh PowerShell process on Windows x64.
$ErrorActionPreference = 'Stop'
Set-Location -LiteralPath (Split-Path -Parent $PSScriptRoot)
if ([Environment]::OSVersion.Platform -ne 'Win32NT' -or $env:PROCESSOR_ARCHITECTURE -ne 'AMD64') {
    throw 'Use a 64-bit PowerShell session on Windows x64.'
}

# Use Cargo's unit separator so that spaces in user and repository paths are safe.
$flags = @("--remap-path-prefix=$env:USERPROFILE=/build/home")
if ($env:CARGO_HOME) { $flags += "--remap-path-prefix=$env:CARGO_HOME=/build/cargo" }
if ($env:RUSTUP_HOME) { $flags += "--remap-path-prefix=$env:RUSTUP_HOME=/build/rustup" }
$flags += "--remap-path-prefix=$($PWD.Path)=/build/refine"
$env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]31
pnpm.cmd tauri build --no-bundle -- --locked
if ($LASTEXITCODE -ne 0) { throw 'Desktop build failed.' }

$exe = Get-Item -LiteralPath 'src-tauri/target/release/jmcomic-shelf.exe'
$bytes = [IO.File]::ReadAllBytes($exe.FullName)
foreach ($encoding in @([Text.Encoding]::UTF8, [Text.Encoding]::Unicode)) {
    $text = $encoding.GetString($bytes)
    foreach ($prefix in @($env:USERPROFILE, $PWD.Path, $env:CARGO_HOME, $env:RUSTUP_HOME)) {
        if (!$prefix) { continue }
        foreach ($form in @($prefix, $prefix.Replace('\', '/'))) {
            if ($text.IndexOf($form, [StringComparison]::OrdinalIgnoreCase) -ge 0) {
                throw 'Local build paths found in executable. Check the build before distributing it.'
            }
        }
    }
}
Get-FileHash -LiteralPath $exe.FullName -Algorithm SHA256
