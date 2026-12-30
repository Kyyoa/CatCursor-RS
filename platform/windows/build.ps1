$ErrorActionPreference = "Stop"
$winDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$rootDir = Resolve-Path (Join-Path $winDir "..\..")
$cppDir = Join-Path $rootDir "cpp"
$buildDir = Join-Path $rootDir "build_win"
$tmpDir = Join-Path $buildDir "tmp"
New-Item -ItemType Directory -Force -Path $buildDir, $tmpDir | Out-Null

$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
$vsPath = & $vswhere -latest -products * -property installationPath
$vcvars = Join-Path $vsPath "VC\Auxiliary\Build\vcvars64.bat"
if (!(Test-Path $vcvars)) { throw "Could not find vcvars64.bat at $vcvars" }

$verDefine = ""
if ($env:APP_VERSION -and ($env:APP_VERSION -match '^[0-9]+\.[0-9]+\.[0-9]+$')) {
  $verDefine = "/DCATCURSOR_VERSION_STR=\`"$($env:APP_VERSION)\`""
}

$bat = Join-Path $buildDir "compile.bat"
@"
@echo off
set TEMP=$tmpDir
set TMP=$tmpDir
call "$vcvars" >nul
if errorlevel 1 exit /b 1
rc.exe /nologo /I"$winDir" /fo "$buildDir\resource.res" "$winDir\resource.rc"
if errorlevel 1 exit /b 1
cl.exe /nologo /std:c++20 /EHsc /O2 /Oi /Ot /GL /fp:fast /MT /utf-8 /W4 /DUNICODE /D_UNICODE /DNDEBUG $verDefine ^
  /I"$cppDir" /I"$winDir" ^
  /Fo"$buildDir\main.obj" /Fe"$rootDir\CatCursor.exe" ^
  "$winDir\main.cpp" "$buildDir\resource.res" ^
  /link /SUBSYSTEM:WINDOWS /LTCG /OPT:REF /OPT:ICF /MANIFEST:NO
"@ | Set-Content -Path $bat -Encoding ASCII

cmd /c "`"$bat`""
if ($LASTEXITCODE -ne 0) { throw "Build failed with exit code $LASTEXITCODE" }

$exe = Join-Path $rootDir "CatCursor.exe"
$info = Get-Item $exe
Write-Host ("Built Windows binary: {0} ({1:N1} KB)" -f $info.FullName, ($info.Length / 1024.0))
