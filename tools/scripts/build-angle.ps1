# Builds ANGLE (libEGL/libGLESv2 on Direct3D 11), the GL implementation WebGL uses on Windows and
# Xbox, into -Out in the layout download-angle.sh unpacks (bin\, lib\, include\, commit.txt,
# key.txt), so .angle-prebuilt\angle-<arch> can take it as is.
#
#   build-angle.ps1 [-Arch x64|arm64] [-Out <dir>] [-Work C:\angle]
#
# The build key (key.txt, the release download-angle.sh fetches) is a hash of this file: any edit
# here is a new build. CI publishes each key once from master (.github/workflows/angle.yml).
#
# Needs git, Python 3, Visual Studio (Build Tools) with the C++ x64 (and, for arm64, ARM64) tools,
# and the Windows SDK this ANGLE revision pins (with its debugging tools). depot_tools is cloned
# into -Work if it isn't on PATH.

param(
  [ValidateSet('x64', 'arm64')]
  [string]$Arch = 'x64',
  [string]$Out = '',
  [string]$Work = 'C:\angle'
)

$ErrorActionPreference = 'Stop'

$Commit = '2bb28bbcef760ede0c084f4cf3341f495887f1f5'

$GnArgs = @(
  "target_cpu=`"$Arch`"",
  'is_debug=false',
  'is_component_build=false',
  # ThinLTO and the release optimisations, without PGO (no profiles come with this checkout).
  'is_official_build=true',
  'chrome_pgo_phase=0',
  # Standalone builds lock a mutex in every GL call, for contexts that share objects across
  # threads. Canvas contexts share nothing, and the lock cost about a third of a cheap call.
  'angle_enable_share_context_lock=false',
  'angle_build_all=false',
  'angle_has_frame_capture=false',
  'angle_enable_gl=false',
  'angle_enable_vulkan=false',
  'angle_enable_wgpu=false',
  'angle_enable_d3d9=false',
  'angle_enable_null=false',
  'angle_enable_swiftshader=false',
  'use_siso=false',
  'symbol_level=1'
)

# CR stripped, so a Windows checkout hashes the same as any other.
$text = [IO.File]::ReadAllText($PSCommandPath).Replace("`r", '')
$hash = [Security.Cryptography.SHA256]::Create().ComputeHash([Text.Encoding]::UTF8.GetBytes($text))
$Key = (-join ($hash | ForEach-Object { $_.ToString('x2') })).Substring(0, 16)
$Work = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Work)
if (-not $Out) { $Out = "$Work\angle-$Arch" }
$Out = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Out)

# Native tools report progress on stderr, which Windows PowerShell turns into errors under
# 'Stop': only the exit code decides.
function Run([string]$exe) {
  $ErrorActionPreference = 'Continue'
  & $exe @args 2>&1 | ForEach-Object { "$_" }
  if ($LASTEXITCODE -ne 0) { throw "$exe $args failed ($LASTEXITCODE)" }
}

New-Item -ItemType Directory -Force $Work | Out-Null
Set-Location $Work

# Local Visual Studio instead of Google's internal toolchain package. vs_toolchain.py only looks
# under %ProgramFiles%, which misses Build Tools (installed under Program Files (x86)).
$env:DEPOT_TOOLS_WIN_TOOLCHAIN = '0'
$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
$vs = & $vswhere -products * -latest -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -format json | ConvertFrom-Json
if (-not $vs) { throw 'Visual Studio with the C++ x64 tools not found' }
$year = @{ '18' = '2026'; '17' = '2022'; '16' = '2019' }[$vs.installationVersion.Split('.')[0]]
if (-not $year) { throw "unsupported Visual Studio $($vs.installationVersion)" }
Set-Item "env:vs${year}_install" $vs.installationPath
if (-not (Get-Command gclient -ErrorAction SilentlyContinue)) {
  if (-not (Test-Path depot_tools)) {
    Run git clone --depth=1 --no-tags --single-branch https://chromium.googlesource.com/chromium/tools/depot_tools.git
  }
  $env:PATH = "$Work\depot_tools;$env:PATH"
}

if (-not (Test-Path angle\.git)) {
  Run git init angle
  Run git -C angle remote add origin https://chromium.googlesource.com/angle/angle
}
# Written once the checkout at $Commit is fully synced and patched; a failed sync reruns.
$synced = "angle\.synced-$Commit"
if (-not (Test-Path $synced)) {
  Run git -C angle fetch --no-recurse-submodules origin $Commit
  Run git -C angle reset --hard FETCH_HEAD
  Push-Location angle
  Run python scripts\bootstrap.py
  # Test and other-backend dependencies the D3D11 libraries don't build from.
  $deps = Get-Content DEPS -Raw
  foreach ($dep in 'third_party/catapult', 'third_party/dawn', 'third_party/llvm/src', 'third_party/SwiftShader', 'third_party/VK-GL-CTS/src') {
    $deps = [regex]::Replace($deps, "(?m)^  '$([regex]::Escape($dep))': \{(?:.*\r?\n){4}", '')
  }
  Set-Content DEPS $deps -NoNewline
  Run gclient sync -f -D -R
  # Static CRT: the DLLs then need nothing beyond the OS (Xbox included).
  $cfg = 'build\config\win\BUILD.gn'
  (Get-Content $cfg -Raw).Replace('/MD', '/MT') | Set-Content $cfg -NoNewline
  Pop-Location
  Get-ChildItem angle -Filter '.synced-*' -Force | Remove-Item -Force
  New-Item -ItemType File $synced | Out-Null
}

$build = "out/$Arch"
Push-Location angle
# The checkout compiles against one Windows SDK (SDK_VERSION in build\vs_toolchain.py).
$sdkVersion = [regex]::Match((Get-Content build\vs_toolchain.py -Raw), "SDK_VERSION = '([0-9.]+)'").Groups[1].Value
if (-not (Test-Path "${env:ProgramFiles(x86)}\Windows Kits\10\Include\$sdkVersion\um\windows.h")) {
  throw "Windows SDK $sdkVersion is required (winget install Microsoft.WindowsSDK.$($sdkVersion -replace '\.0$', ''))"
}
# Official builds read PATCH from chrome/VERSION for the build timestamp; this checkout has none.
if (-not (Test-Path chrome\VERSION)) {
  New-Item -ItemType Directory -Force chrome | Out-Null
  Set-Content chrome\VERSION "MAJOR=0`nMINOR=0`nBUILD=0`nPATCH=0" -Encoding Ascii
}
# args.gn rather than --args: Windows PowerShell drops the inner quotes of native arguments.
New-Item -ItemType Directory -Force $build | Out-Null
Set-Content "$build/args.gn" ($GnArgs -join "`n") -Encoding Ascii
Run gn gen $build
Run autoninja -C $build libEGL libGLESv2
Pop-Location

Remove-Item -Recurse -Force $Out -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force "$Out\bin", "$Out\lib", "$Out\include" | Out-Null
foreach ($lib in 'libEGL', 'libGLESv2') {
  Copy-Item "angle\$build\$lib.dll", "angle\$build\$lib.dll.pdb" "$Out\bin\"
  Copy-Item "angle\$build\$lib.dll.lib" "$Out\lib\"
}
foreach ($dir in 'KHR', 'EGL', 'GLES', 'GLES2', 'GLES3') {
  Copy-Item -Recurse "angle\include\$dir" "$Out\include\$dir"
}
Get-ChildItem "$Out\include" -Recurse -Include *.clang-format, *.md | Remove-Item
Set-Content "$Out\args.gn" ($GnArgs -join "`n") -Encoding Ascii
Set-Content "$Out\commit.txt" $Commit -Encoding Ascii
Set-Content "$Out\key.txt" $Key -Encoding Ascii
Write-Output "built $Out ($Commit, key $Key)"
