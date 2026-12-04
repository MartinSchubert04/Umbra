# Variables para compilar whisper.cpp (whisper-rs-sys genera sus bindings con bindgen, que
# necesita libclang y los headers de MSVC). Uso: `. .\scripts\env.ps1` antes de cargo / npm.
#
# - Con LLVM oficial instalado (winget install LLVM.LLVM) alcanza con LIBCLANG_PATH: ese
#   clang encuentra solo los headers de Visual Studio. Es lo que usa CI.
# - Si no, usa el clang de msys2 apuntado a MSVC con los headers a mano.
$llvm = "C:\Program Files\LLVM\bin"
if (Test-Path "$llvm\libclang.dll") {
    $env:LIBCLANG_PATH = $llvm
    return
}
$msys = "C:\msys64\mingw64\bin"
if (-not (Test-Path "$msys\libclang.dll")) {
    Write-Warning "No libclang: winget install LLVM.LLVM"
    return
}
$env:LIBCLANG_PATH = $msys
# Adelante de todo: el mingw de Git trae DLLs con el mismo nombre que no sirven.
$env:PATH = "$msys;$env:PATH"
$vs = & "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe" -latest -property installationPath
$msvc = Get-ChildItem "$vs\VC\Tools\MSVC" | Sort-Object Name | Select-Object -Last 1
$kit = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\Include" | Sort-Object Name | Select-Object -Last 1
$inc = @("$($msvc.FullName)\include", "$($kit.FullName)\ucrt", "$($kit.FullName)\shared", "$($kit.FullName)\um") |
    ForEach-Object { "`"-isystem$($_.Replace([char]92, [char]47))`"" }
$env:BINDGEN_EXTRA_CLANG_ARGS = "--target=x86_64-pc-windows-msvc -fms-compatibility -fms-extensions " + ($inc -join " ")
