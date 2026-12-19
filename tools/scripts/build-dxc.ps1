# Builds dxcompiler.dll from DirectXShaderCompiler's source, the shader compiler WebGPU's D3D12
# backend needs for shader model 6 (ray queries, shader-f16), into -Out in the layout
# download-dxc.sh unpacks (bin\, LICENSE.TXT, ThirdPartyNotices.txt, commit.txt, key.txt).
# Built from source so it ships under DXC's open-source licenses alone; Microsoft's release
# binaries carry redistribution terms that would pass to every app.
#
#   build-dxc.ps1 [-Arch x64|arm64] [-Out <dir>] [-Work C:\dxc] [-Jobs <n>]
#
# The build key (key.txt, the release download-dxc.sh fetches) is a hash of this file: any edit
# here is a new build. CI publishes each key once from master (.github/workflows/dxc.yml).
#
# Needs git, Python 3, CMake and Visual Studio (Build Tools) with the C++ x64 tools and ATL (and, for
# arm64, the ARM64 tools and ATL) and a Windows 10 SDK.

param(
  [ValidateSet('x64', 'arm64')]
  [string]$Arch = 'x64',
  [string]$Out = '',
  [string]$Work = 'C:\dxc',
  # 0: every core.
  [int]$Jobs = 0
)

$ErrorActionPreference = 'Stop'

# v1.9.2609. wgpu needs v1.8.2502 or later (it signs DXIL without dxil.dll); releases before
# v1.8.2505 don't configure with CMake 4.
$Commit = '01b62ad47db7dee3dd33f90e7339cf9e860b3f93'

$CMakeArgs = @(
  '-DCMAKE_BUILD_TYPE=Release',
  # Static CRT: the DLL then needs nothing beyond the OS.
  '-DLLVM_USE_CRT_RELEASE=MT',
  '-DHLSL_INCLUDE_TESTS=OFF',
  '-DLLVM_INCLUDE_TESTS=OFF',
  '-DCLANG_INCLUDE_TESTS=OFF',
  '-DLLVM_INCLUDE_UTILS=OFF',
  '-DENABLE_SPIRV_CODEGEN=OFF',
  '-DSPIRV_BUILD_TESTS=OFF',
  '-DHLSL_BUILD_DXILCONV=OFF',
  '-DHLSL_OPTIONAL_PROJS_IN_DEFAULT=OFF',
  # The generated sources are checked in; regenerating them fails its clang-format check with any
  # clang-format but the one DXC pins.
  '-DHLSL_DISABLE_SOURCE_GENERATION=ON'
)

# CR stripped, so a Windows checkout hashes the same as any other.
$text = [IO.File]::ReadAllText($PSCommandPath).Replace("`r", '')
$hash = [Security.Cryptography.SHA256]::Create().ComputeHash([Text.Encoding]::UTF8.GetBytes($text))
$Key = (-join ($hash | ForEach-Object { $_.ToString('x2') })).Substring(0, 16)
$Work = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Work)
if (-not $Out) { $Out = "$Work\dxc-$Arch" }
$Out = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Out)

# Native tools report progress on stderr, which Windows PowerShell turns into errors under
# 'Stop': only the exit code decides.
function Run([string]$exe) {
  $ErrorActionPreference = 'Continue'
  & $exe @args 2>&1 | ForEach-Object { "$_" }
  if ($LASTEXITCODE -ne 0) { throw "$exe $args failed ($LASTEXITCODE)" }
}

$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
$components = @('Microsoft.VisualStudio.Component.VC.Tools.x86.x64', 'Microsoft.VisualStudio.Component.VC.ATL')
if ($Arch -eq 'arm64') { $components += 'Microsoft.VisualStudio.Component.VC.Tools.ARM64', 'Microsoft.VisualStudio.Component.VC.ATL.ARM64' }
$vs = & $vswhere -products * -latest -requires $components -format json | ConvertFrom-Json
if (-not $vs) { throw "Visual Studio with $($components -join ', ') not found" }
$generator = @{ '18' = 'Visual Studio 18 2026'; '17' = 'Visual Studio 17 2022'; '16' = 'Visual Studio 16 2019' }[$vs.installationVersion.Split('.')[0]]
if (-not $generator) { throw "unsupported Visual Studio $($vs.installationVersion)" }
if (-not (Get-Command cmake -ErrorAction SilentlyContinue)) {
  $env:PATH = "$($vs.installationPath)\Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin;$env:PATH"
}

New-Item -ItemType Directory -Force $Work | Out-Null
Set-Location $Work

$src = "$Work\src"
if (-not (Test-Path "$src\.git")) {
  Run git init $src
  Run git -C $src remote add origin https://github.com/microsoft/DirectXShaderCompiler.git
}
# Written once the checkout at $Commit has its submodules; a failed sync reruns.
$synced = "$src\.synced-$Commit"
if (-not (Test-Path $synced)) {
  Run git -C $src fetch --depth=1 --no-tags origin $Commit
  Run git -C $src reset --hard FETCH_HEAD
  # SPIR-V and the tests are off, but CMake still reads these trees.
  Run git -C $src submodule update --init --depth=1 --recursive
  Get-ChildItem $src -Filter '.synced-*' -Force | Remove-Item -Force
  New-Item -ItemType File $synced | Out-Null
}

# @(): a lone '--parallel' would come back a string, and splatting a string passes its characters.
$parallel = @(if ($Jobs -gt 0) { '--parallel', "$Jobs" } else { '--parallel' })

function Configure([string]$dir, [string]$platform, [string[]]$extra) {
  New-Item -ItemType Directory -Force $dir | Out-Null
  Run cmake -S $src -B $dir -G $generator -A $platform -T host=x64 -C "$src\cmake\caches\PredefinedParams.cmake" @CMakeArgs @extra
}

if ($Arch -eq 'arm64') {
  # Cross-compiling: the build runs the tablegen tools, so they come from an x64 build first.
  $hostDir = "$Work\out\host"
  Configure $hostDir 'x64' @()
  Run cmake --build $hostDir --config Release --target llvm-tblgen clang-tblgen @parallel
  $tblgen = "$hostDir\Release\bin"
  $build = "$Work\out\arm64"
  Configure $build 'ARM64' @('-DCMAKE_CROSSCOMPILING=True', "-DLLVM_TABLEGEN=$tblgen\llvm-tblgen.exe", "-DCLANG_TABLEGEN=$tblgen\clang-tblgen.exe")
} else {
  $build = "$Work\out\x64"
  Configure $build 'x64' @()
}
Run cmake --build $build --config Release --target dxcompiler @parallel

Remove-Item -Recurse -Force $Out -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force "$Out\bin" | Out-Null
Copy-Item "$build\Release\bin\dxcompiler.dll" "$Out\bin\"
Copy-Item "$src\LICENSE.TXT", "$src\ThirdPartyNotices.txt" "$Out\"
Set-Content "$Out\cmake-args.txt" ($CMakeArgs -join "`n") -Encoding Ascii
Set-Content "$Out\commit.txt" $Commit -Encoding Ascii
Set-Content "$Out\key.txt" $Key -Encoding Ascii
Write-Output "built $Out ($Commit, key $Key)"
