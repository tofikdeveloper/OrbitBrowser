param(
    [string]$Compiler = 'C:\Program Files\Inno Setup 7\ISCC.exe',
    [string]$AppExe,
    [string]$CRTRoot,
    [switch]$TestBuild
)
$ErrorActionPreference = 'Stop'
$project = Split-Path -Parent $PSScriptRoot
$workspace = Split-Path -Parent (Split-Path -Parent $project)
if (!$AppExe) { $AppExe = Join-Path $project 'target\release\Orbit.exe' }
$AppExe = (Resolve-Path -LiteralPath $AppExe).Path
if (!(Test-Path -LiteralPath $Compiler)) { throw 'Install Inno Setup 7 or pass -Compiler.' }
$version = (Get-Item -LiteralPath $AppExe).VersionInfo.ProductVersion
if ((Get-Item -LiteralPath $AppExe).VersionInfo.ProductName -ne 'Orbit Browser') { throw 'Build the branded Orbit.exe first.' }
$vendor = Join-Path $PSScriptRoot 'vendor'
New-Item -ItemType Directory -Path $vendor -Force | Out-Null
$runtime = Join-Path $vendor 'MicrosoftEdgeWebview2Setup.exe'
if (!(Test-Path -LiteralPath $runtime)) {
    Invoke-WebRequest -Uri 'https://go.microsoft.com/fwlink/p/?LinkId=2124703' -OutFile $runtime
}
$signature = Get-AuthenticodeSignature -LiteralPath $runtime
if ($signature.Status -ne 'Valid' -or $signature.SignerCertificate.Subject -notmatch '(?:CN|O)=Microsoft Corporation(?:,|$)') {
    throw 'The runtime bootstrapper must have a valid Microsoft signature.'
}
$manifest = [ordered]@{ source='https://go.microsoft.com/fwlink/p/?LinkId=2124703'; sha256=(Get-FileHash -LiteralPath $runtime -Algorithm SHA256).Hash.ToLowerInvariant(); signer=$signature.SignerCertificate.Subject }
$manifest | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $vendor 'runtime.json') -Encoding utf8
if (!$CRTRoot) {
    $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio/Installer/vswhere.exe'
    if (!(Test-Path -LiteralPath $vswhere)) { throw 'Pass -CRTRoot with the x64 Microsoft.VC*.CRT redistributable folder.' }
    $vs = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    $candidates = Get-ChildItem (Join-Path $vs 'VC/Redist/MSVC/*/x64/Microsoft.VC*.CRT/vcruntime140.dll')
    $CRTRoot = ($candidates | Sort-Object FullName -Descending | Select-Object -First 1).DirectoryName
}
if (!$CRTRoot) { throw 'The Visual C++ x64 redistributable files were not found.' }
$crtFolder = Join-Path $vendor 'crt'
New-Item -ItemType Directory -Path $crtFolder -Force | Out-Null
$crtManifest = @()
foreach ($name in @('vcruntime140.dll','vcruntime140_1.dll')) {
    $source = Join-Path $CRTRoot $name
    $signed = Get-AuthenticodeSignature -LiteralPath $source
    if ($signed.Status -ne 'Valid' -or $signed.SignerCertificate.Subject -notmatch '(?:CN|O)=Microsoft Corporation(?:,|$)') { throw "Invalid Microsoft signature on $name" }
    Copy-Item -LiteralPath $source -Destination (Join-Path $crtFolder $name) -Force
    $crtManifest += @{file=$name;sha256=(Get-FileHash -LiteralPath $source -Algorithm SHA256).Hash.ToLowerInvariant();version=(Get-Item -LiteralPath $source).VersionInfo.FileVersion;signer=$signed.SignerCertificate.Subject}
}
$crtManifest | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $vendor 'crt.json') -Encoding utf8
if (!(Test-Path -LiteralPath (Join-Path $PSScriptRoot 'assets\sidebar.png'))) { throw 'Run node installer/build-assets.cjs first.' }
$output = Join-Path $workspace 'outputs'
if ($TestBuild) { $output = Join-Path $project 'work/installer-test-builds' }
New-Item -ItemType Directory -Path $output -Force | Out-Null
$arguments = @('--quiet', "--define=AppExe=$AppExe", "--define=AppVersion=$version", "--output-dir=$output")
if ($TestBuild) {
    $testId = ([guid]::NewGuid().ToString('N')).Substring(0,12)
    $arguments += '--define=OrbitTestBuild=1'
    $arguments += "--define=OrbitTestId=$testId"
}
$arguments += (Join-Path $PSScriptRoot 'Orbit.iss')
& $Compiler @arguments
if ($LASTEXITCODE -ne 0) { throw "Installer compiler failed: $LASTEXITCODE" }
if ($TestBuild) {
    @{appId="OrbitBrowser.InstallerQA.$testId";appName="Orbit Browser QA $testId";version=$version;file=(Join-Path $output 'Orbit-Browser-QA-Setup.exe')} | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $output 'Orbit-Browser-QA-build.json') -Encoding utf8
}
