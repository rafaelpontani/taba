<#
.SYNOPSIS
  Installs the taba-cli (the Taba command line) on Windows.

.DESCRIPTION
  Downloads the installer (.msi, x64 or ARM64) of the latest final GitHub Release, checks its SHA256 against SHA256SUMS
  and runs it: it installs for the current user, with no administrator, in %LOCALAPPDATA%\Programs\Taba, adds that
  folder to the user PATH and appears in "Installed apps". Afterwards, `taba-cli upgrade` updates it.

  With -Dir (or TABA_CLI_DIR), or if the installer fails, it puts only the program (taba-cli.exe) in that folder
  ($HOME\.taba\bin if none was given) and adds it to the user PATH.

  When the Release has no Windows binary (the versions before it was published), or with -Docker, it uses:
    1. cargo (when it exists and -Docker was not given): `cargo install taba-cli --locked`.
    2. Docker: a `taba-cli.cmd` that runs the image rafaelpontani/taba-cli. Inside the container, 127.0.0.1 is not
       your machine, so the shim points TABA_CLI_URL to http://host.docker.internal:8080 unless you set it.

  powershell -ExecutionPolicy Bypass -c "irm https://raw.githubusercontent.com/rafaelpontani/taba/main/scripts/install-cli.ps1 | iex"

.PARAMETER Version
  Version to install, for example 0.1.1 (default: the latest final one).

.PARAMETER Docker
  Forces the Docker shim.

.PARAMETER Dir
  Installs only the program, in this folder.

.PARAMETER NoPath
  Does not change the user PATH (only with the program alone, or with Docker).
#>
param(
    [string]$Version = $env:TABA_CLI_VERSION,
    [switch]$Docker,
    [string]$Dir = $env:TABA_CLI_DIR,
    [switch]$NoPath
)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'   # the progress bar makes the download of Windows PowerShell 5.1 very slow
[Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
$releases = 'https://github.com/rafaelpontani/taba/releases'

$useInstaller = -not $Dir
if (-not $Dir) { $Dir = Join-Path $HOME '.taba\bin' }

function Fail($message) { throw "install-cli: $message" }

function Add-ToPath([string]$folder) {
    if (($env:Path -split ';') -notcontains $folder) { $env:Path = "$env:Path;$folder" }
    if ($NoPath) { return }
    # Read and written without expanding %VARIABLES%, which [Environment]::SetEnvironmentVariable would freeze.
    $key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment', $true)
    try {
        $current = [string]$key.GetValue('Path', '', 'DoNotExpandEnvironmentNames')
        if (($current -split ';') -contains $folder) { return }
        $new = if ($current) { "$($current.TrimEnd(';'));$folder" } else { $folder }
        $key.SetValue('Path', $new, 'ExpandString')
    } finally {
        $key.Close()
    }
    # Setting (and removing) any variable this way tells the open programs that the environment changed.
    [Environment]::SetEnvironmentVariable('TABA_CLI_INSTALL_NOTICE', '1', 'User')
    [Environment]::SetEnvironmentVariable('TABA_CLI_INSTALL_NOTICE', $null, 'User')
    Write-Host "Added $folder to your PATH."
}

function Get-LatestVersion {
    # /releases/latest redirects to the newest final Release (candidates are pre-releases and are skipped).
    $request = [Net.WebRequest]::Create("$releases/latest")
    $request.AllowAutoRedirect = $false
    $request.UserAgent = 'taba-install-cli'
    $response = $request.GetResponse()
    try { $location = $response.Headers['Location'] } finally { $response.Close() }
    if ($location -notmatch '/releases/tag/v(\d+\.\d+\.\d+)$') { Fail 'could not find the latest version' }
    return $Matches[1]
}

# Brings a file of the Release to $tmp and checks its SHA256; $false if the Release does not have it.
function Get-ReleaseFile([string]$release, [string]$file, [string]$tmp) {
    $base = "$releases/download/v$release"
    if (-not (Test-Path "$tmp\SHA256SUMS")) {
        Invoke-WebRequest -UseBasicParsing "$base/SHA256SUMS" -OutFile "$tmp\SHA256SUMS"
    }
    # `<hash>  <file>`, or `<hash> *<file>`.
    $line = Get-Content "$tmp\SHA256SUMS" | Where-Object { $_ -match "^\S+ [ *]$([regex]::Escape($file))$" } | Select-Object -First 1
    if (-not $line) { return $false }
    Write-Host "Downloading $file..."
    Invoke-WebRequest -UseBasicParsing "$base/$file" -OutFile "$tmp\$file"
    $expected = ($line -split ' ')[0]
    $actual = (Get-FileHash "$tmp\$file" -Algorithm SHA256).Hash
    if ($expected -ne $actual) { Fail "SHA256 of $file does not match (expected $expected, got $actual)" }
    return $true
}

# A Docker shim of an earlier install would come first, or confuse.
function Remove-Shim {
    $shim = Join-Path $Dir 'taba-cli.cmd'
    if ((Test-Path $shim) -and (Select-String -Quiet -SimpleMatch 'docker run' $shim)) { Remove-Item $shim }
}

# Installs the .msi or, without it, the program alone. Returns the path of the program, or nothing.
function Install-FromRelease([string]$release) {
    # A 32-bit PowerShell on a 64-bit Windows has the real architecture in PROCESSOR_ARCHITEW6432.
    $machine = if ($env:PROCESSOR_ARCHITEW6432) { $env:PROCESSOR_ARCHITEW6432 } else { $env:PROCESSOR_ARCHITECTURE }
    switch ($machine) {
        'AMD64' { $arch = 'x86_64'; $short = 'x64' }
        'ARM64' { $arch = 'aarch64'; $short = 'arm64' }
        default { return }
    }
    $tmp = Join-Path ([IO.Path]::GetTempPath()) ('taba-cli-' + [Guid]::NewGuid())
    New-Item -ItemType Directory -Path $tmp | Out-Null
    try {
        $msi = "taba-cli-$release-$short.msi"
        if ($useInstaller -and (Get-ReleaseFile $release $msi $tmp)) {
            $run = Start-Process msiexec -ArgumentList '/i', "`"$tmp\$msi`"", '/qn', '/norestart' -Wait -PassThru
            if ($run.ExitCode -in 0, 3010) {
                $folder = Join-Path $env:LOCALAPPDATA 'Programs\Taba'
                if (($env:Path -split ';') -notcontains $folder) { $env:Path = "$env:Path;$folder" }
                Remove-Shim
                return Join-Path $folder 'taba-cli.exe'
            }
            Write-Host "The installer ended with $($run.ExitCode); installing only the program."
        }
        $file = "taba-cli-$release-$arch-pc-windows-msvc.exe"
        if (-not (Get-ReleaseFile $release $file $tmp)) { return }
        New-Item -ItemType Directory -Force -Path $Dir | Out-Null
        Copy-Item "$tmp\$file" (Join-Path $Dir 'taba-cli.exe') -Force
        Remove-Shim
        Add-ToPath $Dir
        return Join-Path $Dir 'taba-cli.exe'
    } finally {
        Remove-Item -Recurse -Force $tmp
    }
}

$release = $Version -replace '^v', ''
if (-not $Docker) {
    if (-not $release) { $release = Get-LatestVersion }
    $exe = Install-FromRelease $release
    if ($exe) {
        Write-Host "Installed: $exe (terminals already open need to be opened again to have it in the PATH)"
        & $exe --version
        return
    }
    Write-Host "The Release $release has no binary for this Windows."
    if (Get-Command cargo -ErrorAction SilentlyContinue) {
        Write-Host "cargo install taba-cli --locked --version $release"
        & cargo install taba-cli --locked --version $release
        if ($LASTEXITCODE -ne 0) { Fail 'cargo install failed (are the MSVC build tools installed?)' }
        return
    }
}

if (-not (Get-Command docker -ErrorAction SilentlyContinue)) {
    Fail 'neither cargo (https://rustup.rs) nor Docker was found'
}
$tag = if ($release) { $release } else { 'latest' }
New-Item -ItemType Directory -Force -Path $Dir | Out-Null
$shim = Join-Path $Dir 'taba-cli.cmd'
$lines = @(
    '@echo off',
    'if "%TABA_CLI_URL%"=="" set "TABA_CLI_URL=http://host.docker.internal:8080"',
    "docker run --rm -i -e TABA_CLI_URL -e TABA_CLI_TOKEN rafaelpontani/taba-cli:$tag %*"
)
Set-Content -Path $shim -Value $lines -Encoding ASCII
Write-Host "Installed: $shim (runs rafaelpontani/taba-cli:$tag in Docker)"
Add-ToPath $Dir
