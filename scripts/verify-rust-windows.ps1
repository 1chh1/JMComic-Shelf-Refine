# Windows library tests may lack the SxS dependency for TaskDialogIndirect.
# Keep release binaries and Cargo outputs untouched.
$ErrorActionPreference = "Stop"
Push-Location (Join-Path $PSScriptRoot "../src-tauri")
try {
    $messages = cargo test --locked --lib --offline --no-run --message-format=json-render-diagnostics
    if ($LASTEXITCODE) { throw "Cargo test build failed" }
    $artifacts = $messages | ForEach-Object { ConvertFrom-Json -InputObject $_ } |
        Where-Object { $_.reason -eq "compiler-artifact" -and $_.profile.test -and $_.executable }
    $exe = @($artifacts)
    if ($exe.Count -ne 1) { throw "Expected one library test executable" }
    $folder = New-Item -ItemType Directory -Force -Path "target/verify-windows"
    $copy = Join-Path $folder.FullName "library-tests.exe"
    Copy-Item -LiteralPath $exe[0].executable -Destination $copy -Force
    Set-Content -LiteralPath "$copy.manifest" -Encoding ascii -Value @"
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <dependency><dependentAssembly>
    <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*" />
  </dependentAssembly></dependency>
</assembly>
"@
    & $copy --test-threads=1 @args
    if ($LASTEXITCODE) { throw "Rust tests failed" }
} finally {
    Pop-Location
}
