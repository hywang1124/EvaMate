# 在已启动的隔离 Release 上测量工作集和整机口径 CPU。仅输出汇总，不访问学习库。
param(
    [ValidateRange(2, 240)] [int]$Samples = 16,
    [ValidateRange(1, 60)] [int]$IntervalSeconds = 2
)
$ErrorActionPreference = 'Stop'
$exe = (Resolve-Path "$PSScriptRoot/../src-tauri/target/release/evamate.exe").Path
$main = @(Get-CimInstance Win32_Process -Filter "Name='evamate.exe'" |
    Where-Object { $_.ExecutablePath -eq $exe -and $_.CommandLine -match '(?:^|\s)"?--preview"?(?:\s|$)' })
if ($main.Count -ne 1) { throw 'Start the local Release build with --preview first.' }

$logical = [Environment]::ProcessorCount
$clock = [Diagnostics.Stopwatch]::StartNew()
$data = foreach ($i in 1..$Samples) {
    $web = Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" -Property ProcessId, ParentProcessId
    $ids = @($main[0].ProcessId)
    do {
        $extra = @($web | Where-Object {
            $ids -contains $_.ParentProcessId -and $ids -notcontains $_.ProcessId
        } | Select-Object -ExpandProperty ProcessId)
        $ids += $extra
    } while ($extra.Count)
    $query = ($ids | ForEach-Object { "IDProcess=$_" }) -join ' OR '
    $counters = @(Get-CimInstance Win32_PerfFormattedData_PerfProc_Process -Filter $query)
    $processes = @(Get-Process -Id $ids)
    if ($counters.Count -ne $ids.Count) { throw 'Incomplete process counters. Retry after startup.' }
    [pscustomobject]@{
        At = $clock.Elapsed.TotalSeconds
        Tree = ($ids | Sort-Object) -join ','
        Main = (Get-Process -Id $main[0].ProcessId).WorkingSet64 / 1MB
        Web = $ids.Count - 1
        CPU = ($processes | Measure-Object CPU -Sum).Sum
        Total = ($processes | Measure-Object WorkingSet64 -Sum).Sum / 1MB
        Private = ($counters | Measure-Object WorkingSetPrivate -Sum).Sum / 1MB
    }
    if ($i -lt $Samples) { Start-Sleep -Seconds $IntervalSeconds }
}
# CPU 来自累计处理器时间差。进程退出或重建会破坏这一口径。
if (@($data | Group-Object Tree).Count -ne 1) { throw 'Process tree changed. Sample one stable phase at a time.' }
$duration = $data[-1].At - $data[0].At
[pscustomobject]@{
    Processor = (Get-CimInstance Win32_Processor | Select-Object -First 1 -ExpandProperty Name)
    LogicalProcessors = $logical
    Samples = $Samples
    Seconds = [math]::Round($duration, 2)
    MainMiB = [math]::Round(($data | Measure-Object Main -Average).Average, 2)
    WebView2Children = $data[0].Web
    TotalMiB = [math]::Round(($data | Measure-Object Total -Average).Average, 2)
    PrivateWorkingSetMiB = [math]::Round(($data | Measure-Object Private -Average).Average, 2)
    CpuPercent = [math]::Round(100 * ($data[-1].CPU - $data[0].CPU) / ($duration * $logical), 4)
}
