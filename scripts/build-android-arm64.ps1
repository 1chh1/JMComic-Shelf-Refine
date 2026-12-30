# Run from Windows PowerShell or pwsh with JDK 17, Android SDK and NDK.
# Use a matching Tauri CLI without changing the pinned desktop CLI.
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')
if (!$env:REFINE_CLI -or !(Test-Path -LiteralPath $env:REFINE_CLI)) {
  throw 'Set REFINE_CLI to the absolute path of @tauri-apps/cli 2.5.0 tauri.js.'
}
foreach ($name in 'JAVA_HOME','ANDROID_HOME','NDK_HOME','CARGO_HOME','RUSTUP_HOME') {
  if (![Environment]::GetEnvironmentVariable($name)) { throw "Missing $name" }
}
$env:Path = "$env:JAVA_HOME/bin;$env:CARGO_HOME/bin;$env:Path"
$env:CARGO_TARGET_DIR = "$PWD/src-tauri/target/android8"
$env:CARGO_ENCODED_RUSTFLAGS = @(
  "--remap-path-prefix=$env:USERPROFILE=/build/home"
  "--remap-path-prefix=$env:CARGO_HOME=/build/cargo"
  "--remap-path-prefix=$env:RUSTUP_HOME=/build/rustup"
  "--remap-path-prefix=$($PWD.Path)=/build/refine"
) -join [char]31
pnpm.cmd exec vue-tsc --noEmit
if ($LASTEXITCODE) { throw 'Type check failed' }
node "$env:REFINE_CLI" android build --apk --target aarch64 --ci
if ($LASTEXITCODE) { throw 'Android build failed' }
Write-Output 'Unsigned APK in src-tauri/gen/android/app/build/outputs/apk/universal/release. Sign with your own key before installation.'
