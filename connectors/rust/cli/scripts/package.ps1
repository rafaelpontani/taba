<#
.SYNOPSIS
  Builds the Windows installer (.msi) of taba-cli from its .exe. Needs the .NET SDK.

.DESCRIPTION
  package.ps1 -Version 0.3.35 -Arch x64 -Binary taba-cli.exe -Out packages
  package.ps1 -Check -Version 0.3.35 -Out packages     installs, runs and removes the x64 one on this machine

  build-connector-rust.yml builds them and release.yml puts them on the Release (doc/en-US/27-ci-cd.md).
#>
param(
    [Parameter(Mandatory)][string]$Version,
    [ValidateSet('x64', 'arm64')][string]$Arch = 'x64',
    [string]$Binary,
    [Parameter(Mandatory)][string]$Out,
    [switch]$Check
)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$wixVersion = '5.0.2'
$wixSha256 = 'f30ef0c74e2a986126539c5780be93ac24e8136eaf723b1937b26272703ae173'

function Invoke-Msi([string[]]$arguments) {
    $process = Start-Process msiexec -ArgumentList ($arguments + '/qn', '/norestart') -Wait -PassThru
    if ($process.ExitCode -ne 0) { throw "msiexec $arguments ended with $($process.ExitCode)" }
}

function Get-UserPath {
    $key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment')
    try { return [string]$key.GetValue('Path', '', 'DoNotExpandEnvironmentNames') } finally { $key.Close() }
}

New-Item -ItemType Directory -Force -Path $Out | Out-Null
$msi = Join-Path (Resolve-Path $Out).Path "taba-cli-$Version-$Arch.msi"

if ($Check) {
    $folder = Join-Path $env:LOCALAPPDATA 'Programs\Taba'
    if (Test-Path $folder) { throw "$folder already exists: the check would replace and remove it" }
    $before = Get-UserPath
    Invoke-Msi '/i', "`"$msi`""
    try {
        & "$folder\taba-cli.exe" --version
        if ($LASTEXITCODE -ne 0) { throw 'the installed program does not run' }
        if ((Get-UserPath) -notlike "*$folder*") { throw 'the folder is not in the PATH of the user' }
    } finally {
        Invoke-Msi '/x', "`"$msi`""
    }
    if (Test-Path $folder) { throw "$folder is still there after the removal" }
    if ((Get-UserPath).TrimEnd(';') -ne $before.TrimEnd(';')) { throw 'the PATH is not what it was after the removal' }
    Write-Host "checked: $msi"
    return
}

if (-not $Binary) { throw 'give the program with -Binary' }
# An MSI version has only numbers: a candidate has the one of its final.
$number = $Version -replace '-rc\.\d+$', ''
$wxs = Join-Path $PSScriptRoot '..\packaging\taba-cli.wxs'
$work = Join-Path ([IO.Path]::GetTempPath()) ('taba-msi-' + [Guid]::NewGuid())
New-Item -ItemType Directory -Path "$work\source" | Out-Null
try {
    $package = "$work\source\wix.$wixVersion.nupkg"
    Invoke-WebRequest -UseBasicParsing "https://api.nuget.org/v3-flatcontainer/wix/$wixVersion/wix.$wixVersion.nupkg" -OutFile $package
    if ((Get-FileHash $package -Algorithm SHA256).Hash -ne $wixSha256) { throw 'the SHA256 of WiX does not match' }
    # Only the folder with the checked file is a source.
    Set-Content "$work\nuget.config" '<configuration><packageSources><clear /><add key="checked" value="source" /></packageSources></configuration>'
    dotnet tool install wix --version $wixVersion --tool-path "$work\tool" --configfile "$work\nuget.config" | Out-Null
    if ($LASTEXITCODE -ne 0) { throw 'could not install WiX' }
    & "$work\tool\wix.exe" build $wxs -arch $Arch -d "Version=$number" -d "Binary=$((Resolve-Path $Binary).Path)" -pdbtype none -o $msi
    if ($LASTEXITCODE -ne 0) { throw 'wix build failed' }
} finally {
    Remove-Item -Recurse -Force $work
}
Write-Host $msi
