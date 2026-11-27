param([Parameter(Mandatory=$true)][int]$OrbitRootProcessId,[int]$OrbitSampleCount=6)
$orbitSamples = @()
for($orbitSample=0;$orbitSample -lt $OrbitSampleCount;$orbitSample++) {
    $orbitProcesses=Get-CimInstance Win32_Process | Select-Object ProcessId,ParentProcessId
    $orbitIds=[System.Collections.Generic.HashSet[int]]::new()
    [void]$orbitIds.Add($OrbitRootProcessId)
    do {
        $orbitAdded=$false
        foreach($orbitProcess in $orbitProcesses) {
            if($orbitIds.Contains([int]$orbitProcess.ParentProcessId) -and $orbitIds.Add([int]$orbitProcess.ProcessId)) {$orbitAdded=$true}
        }
    } while($orbitAdded)
    $orbitDetails=@()
    foreach($orbitProcessId in $orbitIds) {
        $orbitProcess=Get-Process -Id $orbitProcessId -ErrorAction SilentlyContinue
        if($orbitProcess) {$orbitDetails += [PSCustomObject]@{Id=$orbitProcess.Id;Name=$orbitProcess.ProcessName;WorkingSet=[double]$orbitProcess.WorkingSet64;PrivateBytes=[double]$orbitProcess.PrivateMemorySize64;CpuSeconds=[double]$orbitProcess.TotalProcessorTime.TotalSeconds}}
    }
    $orbitSamples += [PSCustomObject]@{At=[DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds();Processes=$orbitDetails.Count;WorkingSetBytes=($orbitDetails.WorkingSet|Measure-Object -Sum).Sum;PrivateBytes=($orbitDetails.PrivateBytes|Measure-Object -Sum).Sum;CpuSeconds=($orbitDetails.CpuSeconds|Measure-Object -Sum).Sum;Details=$orbitDetails}
    if($orbitSample -lt ($OrbitSampleCount-1)){Start-Sleep -Milliseconds 1000}
}
ConvertTo-Json -InputObject $orbitSamples -Depth 5 -Compress
