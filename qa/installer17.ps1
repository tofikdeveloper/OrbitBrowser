param([string]$AppExe)
$ErrorActionPreference = 'Stop'
$project = Split-Path -Parent $PSScriptRoot
$workspace = Split-Path -Parent (Split-Path -Parent $project)
if (!$AppExe) { $AppExe = Join-Path $project 'target/release/Orbit.exe' }
$manifest = Get-Content -LiteralPath (Join-Path $project 'work/installer-test-builds/Orbit-Browser-QA-build.json') -Raw | ConvertFrom-Json
if ($manifest.appId -notmatch '^OrbitBrowser\.InstallerQA\.[a-f0-9]{12}$') {throw 'Expected an isolated QA installer.'}
$qaRoot = Join-Path $project ('work/installer17-' + [guid]::NewGuid().ToString('N'))
$destination = Join-Path $qaRoot 'Orbit instalacja Łódź'
$registry = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\' + $manifest.appId + '_is1'
if (Test-Path -LiteralPath $registry) {throw 'QA registry key already exists; refusing to overwrite it.'}
New-Item -ItemType Directory -Path $qaRoot -Force | Out-Null
$script:passed = [System.Collections.Generic.List[string]]::new()
function Assert-Check([bool]$Condition,[string]$Message) {
    if (!$Condition) {throw $Message}
    $script:passed.Add($Message)
    Write-Output "OK $Message"
}
function Invoke-QAInstaller([string]$Tasks) {
    $log = Join-Path $qaRoot ('install-' + $script:passed.Count + '.log')
    $process = Start-Process -FilePath $manifest.file -ArgumentList @('/VERYSILENT','/SUPPRESSMSGBOXES','/SP-','/NORESTART','/LANG=polish',('/DIR="' + $destination + '"'),('/LOG="' + $log + '"'),('/TASKS="' + $Tasks + '"')) -WindowStyle Hidden -PassThru -Wait
    if ($process.ExitCode -ne 0) {throw "Installation failed with exit code $($process.ExitCode): $log"}
    return $log
}
$desktop = Join-Path ([Environment]::GetFolderPath('Desktop')) ($manifest.appName + '.lnk')
$start = Join-Path ([Environment]::GetFolderPath('Programs')) ($manifest.appName + '.lnk')
Assert-Check (!(Test-Path -LiteralPath $desktop) -and !(Test-Path -LiteralPath $start)) 'QA shortcuts use unique names and do not overwrite existing shortcuts'
$log = Invoke-QAInstaller ''
$installed = Join-Path $destination 'Orbit.exe'
$originalHash = (Get-FileHash -LiteralPath $AppExe -Algorithm SHA256).Hash
Assert-Check ((Test-Path -LiteralPath $installed) -and ((Get-FileHash -LiteralPath $installed -Algorithm SHA256).Hash -eq $originalHash)) 'The installer respects the chosen folder, including spaces and non-ASCII characters, and installs the exact app binary'
$info = (Get-Item -LiteralPath $installed).VersionInfo
Assert-Check ($info.ProductName -eq 'Orbit Browser' -and $info.FileDescription -eq 'Orbit Browser' -and $info.OriginalFilename -eq 'Orbit.exe') 'Application metadata and executable name use Orbit Browser and Orbit.exe'
$dlls = @('vcruntime140.dll','vcruntime140_1.dll')
$crtMatches = $true
foreach($dll in $dlls){
    if (!(Test-Path -LiteralPath (Join-Path $destination $dll)) -or ((Get-FileHash -LiteralPath (Join-Path $destination $dll)).Hash -ne (Get-FileHash -LiteralPath (Join-Path $project ('installer/vendor/crt/'+$dll))).Hash)) {$crtMatches=$false}
}
Assert-Check $crtMatches 'Both required Microsoft C++ runtime libraries are installed beside Orbit without changing shared system files'
$startInfo = [System.Diagnostics.ProcessStartInfo]::new()
$startInfo.FileName = $installed
$startInfo.WorkingDirectory = $qaRoot
$startInfo.UseShellExecute = $false
$startInfo.Environment['ORBIT_TEST_DATA'] = Join-Path $qaRoot 'isolated-browser-profile'
$startInfo.Environment['ORBIT_TEST_SKIP_SETUP'] = '1'
$startInfo.Environment['ORBIT_TEST_MUTED'] = '1'
$probe = [System.Diagnostics.Process]::Start($startInfo)
try {
    $deadline = [DateTime]::UtcNow.AddSeconds(35)
    do {
        Start-Sleep -Milliseconds 100
        $probe.Refresh()
    } while (!$probe.HasExited -and $probe.MainWindowHandle -eq 0 -and [DateTime]::UtcNow -lt $deadline)
    if($probe.HasExited){throw 'The installed browser failed to start.'}
    $modules = @($probe.Modules | Where-Object {$_.ModuleName -in $dlls})
    Assert-Check ($probe.MainWindowHandle -ne 0 -and $modules.Count -eq 2 -and @($modules | Where-Object {(Split-Path -Parent $_.FileName) -ne $destination}).Count -eq 0) 'The installed browser starts with an isolated profile and actually loads its bundled C++ runtimes'
} finally {
    if(!$probe.HasExited){& taskkill.exe /PID $probe.Id /T /F | Out-Null;$probe.WaitForExit()}
}
Assert-Check ((Test-Path -LiteralPath $start) -and !(Test-Path -LiteralPath $desktop)) 'The Start menu shortcut is created and the unchecked desktop option is respected'
$shell = New-Object -ComObject WScript.Shell
$shortcut = $shell.CreateShortcut($start)
Assert-Check ($shortcut.TargetPath -eq $installed) 'The Start menu shortcut points to the selected installation folder'
$entry = Get-ItemProperty -LiteralPath $registry
Assert-Check ($entry.DisplayName -eq $manifest.appName -and $entry.InstallLocation.TrimEnd('\') -eq $destination) 'Windows installed-app registration uses the branded name and correct location'
$text = Get-Content -LiteralPath $log -Raw
$progress = [regex]::Matches($text,'OrbitProgress=\d+/\d+ \((\d+)%\)') | ForEach-Object {[int]$_.Groups[1].Value}
$monotonic = $true
for($i=1;$i -lt $progress.Count;$i++){if($progress[$i] -lt $progress[$i-1]){$monotonic=$false}}
Assert-Check ($progress.Count -gt 2 -and $progress[-1] -eq 100 -and $monotonic) 'Gradient progress receives real monotonic extraction progress and reaches 100 percent'
Assert-Check ($text.Contains('OrbitRuntime=present; no download or runtime installation')) 'The existing shared web runtime is detected without reinstalling or downloading it'
$sentinel = Join-Path $destination 'User data/history.json'
New-Item -ItemType Directory -Path (Split-Path -Parent $sentinel) -Force | Out-Null
Set-Content -LiteralPath $sentinel -Value '{"test":"keep existing user data"}' -Encoding utf8
$log = Invoke-QAInstaller 'desktopicon'
Assert-Check (((Get-FileHash -LiteralPath $installed -Algorithm SHA256).Hash -eq $originalHash) -and (Test-Path -LiteralPath $desktop) -and (Get-Content -LiteralPath $sentinel -Raw).Contains('keep existing user data')) 'Reinstallation keeps existing user files and can add the optional desktop shortcut'
$uninstaller = Join-Path $destination 'unins000.exe'
$uninstallLog = Join-Path $qaRoot 'uninstall.log'
$process = Start-Process -FilePath $uninstaller -ArgumentList @('/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART',('/LOG="' + $uninstallLog + '"')) -WindowStyle Hidden -PassThru -Wait
if ($process.ExitCode -ne 0) {throw "QA uninstallation failed: $($process.ExitCode)"}
Assert-Check (!(Test-Path -LiteralPath $installed) -and !(Test-Path -LiteralPath $registry) -and !(Test-Path -LiteralPath $desktop) -and !(Test-Path -LiteralPath $start) -and (Test-Path -LiteralPath $sentinel)) 'Uninstallation removes only the installed program, its registration and shortcuts while keeping unrelated user files'
@{version=$info.ProductVersion;passed=@($script:passed);isolated=$true;sha256=$originalHash.ToLowerInvariant();qaRoot=$qaRoot} | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $project 'work/installer17-tests.json') -Encoding utf8
