use crate::model::now;
use serde::Serialize;
use std::{
    collections::{HashMap, HashSet},
    mem::{size_of, zeroed},
    time::Instant,
};
use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Environment8;
use windows::{
    Win32::{
        Foundation::{CloseHandle, FILETIME, HANDLE},
        System::{JobObjects::*, ProcessStatus::*, Threading::*},
    },
    core::{BOOL, Interface},
};
use wry::{WebView, WebViewExtWindows};

struct OwnedHandle(HANDLE);
impl Drop for OwnedHandle {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}
#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sample {
    pub at: u64,
    pub working_set_mi_b: f64,
    pub private_mi_b: f64,
    pub cpu_percent: f64,
    pub engine_cpu_percent: f64,
    pub process_count: usize,
    pub expected_process_count: usize,
    pub logical_cores: usize,
    pub complete: bool,
}
#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CpuStatus {
    pub active: bool,
    pub percent: u32,
    pub managed_processes: usize,
    pub error: Option<String>,
}
#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RamStatus {
    pub active: bool,
    pub limit_mi_b: u32,
    pub committed_mi_b: f64,
    pub peak_mi_b: f64,
    pub error: Option<String>,
}
pub struct Monitor {
    pub sample: Sample,
    pub cpu: CpuStatus,
    pub ram: RamStatus,
    job: Option<OwnedHandle>,
    previous: HashMap<u32, u64>,
    last: Instant,
    pub engine_pids: Vec<u32>,
    logical_cores: usize,
}
fn ticks(time: FILETIME) -> u64 {
    ((time.dwHighDateTime as u64) << 32) | time.dwLowDateTime as u64
}
impl Monitor {
    pub fn new() -> Self {
        let mut monitor = Self {
            sample: Sample::default(),
            cpu: CpuStatus::default(),
            ram: RamStatus::default(),
            job: None,
            previous: HashMap::new(),
            last: Instant::now(),
            engine_pids: Vec::new(),
            logical_cores: unsafe { GetActiveProcessorCount(0xffff) }.max(1) as usize,
        };
        // Grupa powstaje przed pierwszym procesem WebView2. Dzieci dziedziczą ją,
        // zanim WebView2 utworzy własne, zagnieżdżone grupy piaskownicy.
        let result = (|| -> windows::core::Result<OwnedHandle> {
            unsafe {
                let test_name = std::env::var("ORBIT_TEST_JOB_NAME")
                    .ok()
                    .filter(|s| {
                        std::env::var_os("ORBIT_TEST_DATA").is_some()
                            && s.starts_with("OrbitQa-")
                            && s.len() < 80
                    })
                    .map(windows::core::HSTRING::from);
                let job = OwnedHandle(if let Some(name) = &test_name {
                    CreateJobObjectW(None, name)?
                } else {
                    CreateJobObjectW(None, None)?
                });
                let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
                limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_BREAKAWAY_OK;
                SetInformationJobObject(
                    job.0,
                    JobObjectExtendedLimitInformation,
                    (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                    std::mem::size_of_val(&limits) as u32,
                )?;
                AssignProcessToJobObject(job.0, GetCurrentProcess())?;
                Ok(job)
            }
        })();
        match result {
            Ok(job) => monitor.job = Some(job),
            Err(error) => {
                monitor.cpu.error = Some(format!("Nie można przygotować grupy procesów: {error}"))
            }
        }
        monitor
    }
    pub fn refresh(&mut self, chrome: &WebView) {
        let ids = (|| -> windows::core::Result<Vec<u32>> {
            unsafe {
                let env = chrome.environment().cast::<ICoreWebView2Environment8>()?;
                let list = env.GetProcessInfos()?;
                let mut count = 0;
                list.Count(&mut count)?;
                let mut ids = Vec::new();
                for i in 0..count {
                    let mut id = 0;
                    list.GetValueAtIndex(i)?.ProcessId(&mut id)?;
                    if id > 0 {
                        ids.push(id as u32);
                    }
                }
                Ok(ids)
            }
        })();
        let mut complete = ids.is_ok();
        self.engine_pids = ids.unwrap_or_default();
        // The outer job also includes Chromium's nested sandbox jobs. This
        // remains reliable when GetProcessInfos has not populated its snapshot.
        if let Some(job) = &self.job {
            #[repr(C)]
            struct ProcessList {
                assigned: u32,
                count: u32,
                ids: [usize; 1024],
            }
            let mut list: Box<ProcessList> = Box::new(unsafe { zeroed() });
            if unsafe {
                QueryInformationJobObject(
                    Some(job.0),
                    JobObjectBasicProcessIdList,
                    (&mut *list as *mut ProcessList).cast(),
                    size_of::<ProcessList>() as u32,
                    None,
                )
            }
            .is_ok()
            {
                self.engine_pids.extend(
                    list.ids
                        .iter()
                        .take((list.count as usize).min(1024))
                        .map(|id| *id as u32)
                        .filter(|id| *id != std::process::id()),
                );
                complete = list.assigned == list.count;
            }
        }
        self.engine_pids.sort_unstable();
        self.engine_pids.dedup();
        let mut all = self.engine_pids.clone();
        all.push(std::process::id());
        let mut seen = HashSet::new();
        all.retain(|id| seen.insert(*id));
        let mut sample = Sample {
            at: now(),
            logical_cores: self.logical_cores,
            complete,
            expected_process_count: all.len(),
            ..Default::default()
        };
        let mut previous = HashMap::new();
        let mut delta = 0u64;
        let mut engine_delta = 0u64;
        for id in all {
            unsafe {
                let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id)
                    .or_else(|_| {
                        OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, false, id)
                    })
                    .map(OwnedHandle)
                else {
                    sample.complete = false;
                    continue;
                };
                let mut memory: PROCESS_MEMORY_COUNTERS_EX = zeroed();
                memory.cb = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
                if GetProcessMemoryInfo(
                    handle.0,
                    (&mut memory as *mut PROCESS_MEMORY_COUNTERS_EX).cast(),
                    memory.cb,
                )
                .is_ok()
                {
                    sample.working_set_mi_b += memory.WorkingSetSize as f64 / 1048576.0;
                    sample.private_mi_b += memory.PrivateUsage as f64 / 1048576.0;
                    sample.process_count += 1;
                } else {
                    sample.complete = false;
                }
                let (mut creation, mut exit, mut kernel, mut user) = (
                    FILETIME::default(),
                    FILETIME::default(),
                    FILETIME::default(),
                    FILETIME::default(),
                );
                if GetProcessTimes(handle.0, &mut creation, &mut exit, &mut kernel, &mut user)
                    .is_ok()
                {
                    let value = ticks(kernel) + ticks(user);
                    if let Some(old) = self.previous.get(&id) {
                        let spent = value.saturating_sub(*old);
                        delta += spent;
                        if id != std::process::id() {
                            engine_delta += spent;
                        }
                    }
                    previous.insert(id, value);
                }
            }
        }
        let elapsed = self.last.elapsed().as_secs_f64().max(0.01);
        sample.cpu_percent = (delta as f64 / 10_000_000.0 / elapsed / sample.logical_cores as f64
            * 100.0)
            .clamp(0.0, 100.0);
        sample.engine_cpu_percent =
            (engine_delta as f64 / 10_000_000.0 / elapsed / sample.logical_cores as f64 * 100.0)
                .clamp(0.0, 100.0);
        self.previous = previous;
        self.last = Instant::now();
        self.sample = sample;
        if let Some(job) = &self.job {
            unsafe {
                let mut usage = JOBOBJECT_LIMIT_VIOLATION_INFORMATION::default();
                if QueryInformationJobObject(
                    Some(job.0),
                    JobObjectLimitViolationInformation,
                    (&mut usage as *mut JOBOBJECT_LIMIT_VIOLATION_INFORMATION).cast(),
                    size_of::<JOBOBJECT_LIMIT_VIOLATION_INFORMATION>() as u32,
                    None,
                )
                .is_ok()
                {
                    self.ram.committed_mi_b = usage.JobMemory as f64 / 1048576.0;
                }
                if let Ok(config) = self.ram_configuration() {
                    self.ram.peak_mi_b = config.PeakJobMemoryUsed as f64 / 1048576.0;
                }
            }
        }
    }
    fn ram_configuration(&self) -> windows::core::Result<JOBOBJECT_EXTENDED_LIMIT_INFORMATION> {
        let mut config = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        if let Some(job) = &self.job {
            unsafe {
                QueryInformationJobObject(
                    Some(job.0),
                    JobObjectExtendedLimitInformation,
                    (&mut config as *mut JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                    size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                    None,
                )?;
            }
        }
        Ok(config)
    }
    pub fn apply_ram(&mut self, enabled: bool, limit: u32) {
        let limit = limit.clamp(512, 16384);
        let result = (|| -> Result<(), String> {
            let Some(job) = &self.job else {
                return if enabled {
                    Err("Windows nie udostępnił grupy procesów. Limit nieaktywny.".into())
                } else {
                    Ok(())
                };
            };
            let mut config = self.ram_configuration().map_err(|e| e.to_string())?;
            let already =
                config.BasicLimitInformation.LimitFlags.0 & JOB_OBJECT_LIMIT_JOB_MEMORY.0 != 0;
            if already == enabled && (!enabled || config.JobMemoryLimit == limit as usize * 1048576)
            {
                return Ok(());
            }
            if enabled {
                if self.ram.committed_mi_b + 32.0 > limit as f64 {
                    return Err(format!(
                        "Obecny przydział to {:.0} MiB. Zwolnij karty lub wybierz co najmniej {:.0} MiB.",
                        self.ram.committed_mi_b,
                        ((self.ram.committed_mi_b + 32.0) / 128.0).ceil() * 128.0
                    ));
                }
                if self.engine_pids.is_empty() {
                    return Err("Poczekaj na uruchomienie silnika.".into());
                }
                for &id in &self.engine_pids {
                    unsafe {
                        let handle = OwnedHandle(
                            OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id)
                                .map_err(|e| e.to_string())?,
                        );
                        let mut member = BOOL::default();
                        IsProcessInJob(handle.0, Some(job.0), &mut member)
                            .map_err(|e| e.to_string())?;
                        if !member.as_bool() {
                            return Err("Silnik działa poza grupą limitera. Zamknij inne okna Orbit i uruchom ponownie.".into());
                        }
                    }
                }
                config.BasicLimitInformation.LimitFlags.0 |= JOB_OBJECT_LIMIT_JOB_MEMORY.0;
                config.JobMemoryLimit = limit as usize * 1048576;
            } else {
                config.BasicLimitInformation.LimitFlags.0 &= !JOB_OBJECT_LIMIT_JOB_MEMORY.0;
                config.JobMemoryLimit = 0;
            }
            unsafe {
                SetInformationJobObject(
                    job.0,
                    JobObjectExtendedLimitInformation,
                    (&config as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                    size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                )
                .map_err(|e| e.to_string())?;
            }
            let actual = self.ram_configuration().map_err(|e| e.to_string())?;
            if (actual.BasicLimitInformation.LimitFlags.0 & JOB_OBJECT_LIMIT_JOB_MEMORY.0 != 0)
                != enabled
                || (enabled && actual.JobMemoryLimit != limit as usize * 1048576)
            {
                return Err("Windows nie potwierdził limitu pamięci.".into());
            }
            Ok(())
        })();
        if let Ok(actual) = self.ram_configuration() {
            self.ram.active =
                actual.BasicLimitInformation.LimitFlags.0 & JOB_OBJECT_LIMIT_JOB_MEMORY.0 != 0;
            self.ram.limit_mi_b = (actual.JobMemoryLimit / 1048576) as u32;
        }
        self.ram.error = result.err();
    }
    fn configuration(&self) -> windows::core::Result<JOBOBJECT_CPU_RATE_CONTROL_INFORMATION> {
        let mut actual = JOBOBJECT_CPU_RATE_CONTROL_INFORMATION::default();
        if let Some(job) = &self.job {
            unsafe {
                QueryInformationJobObject(
                    Some(job.0),
                    JobObjectCpuRateControlInformation,
                    (&mut actual as *mut JOBOBJECT_CPU_RATE_CONTROL_INFORMATION).cast(),
                    size_of::<JOBOBJECT_CPU_RATE_CONTROL_INFORMATION>() as u32,
                    None,
                )?;
            }
        }
        Ok(actual)
    }
    fn set_rate(&self, enabled: bool, percent: u32) -> windows::core::Result<()> {
        let Some(job) = &self.job else {
            return Ok(());
        };
        // Windows odrzuca wyłączenie limitu, którego jeszcze nigdy nie włączono.
        // Odczyt potwierdza, że taka grupa już pracuje bez ograniczenia.
        if !enabled
            && self.configuration()?.ControlFlags.0 & JOB_OBJECT_CPU_RATE_CONTROL_ENABLE.0 == 0
        {
            return Ok(());
        }
        let config = JOBOBJECT_CPU_RATE_CONTROL_INFORMATION {
            ControlFlags: if enabled {
                JOB_OBJECT_CPU_RATE_CONTROL_ENABLE | JOB_OBJECT_CPU_RATE_CONTROL_HARD_CAP
            } else {
                JOB_OBJECT_CPU_RATE_CONTROL::default()
            },
            Anonymous: JOBOBJECT_CPU_RATE_CONTROL_INFORMATION_0 {
                CpuRate: percent.clamp(1, 100) * 100,
            },
        };
        unsafe {
            SetInformationJobObject(
                job.0,
                JobObjectCpuRateControlInformation,
                (&config as *const JOBOBJECT_CPU_RATE_CONTROL_INFORMATION).cast(),
                size_of::<JOBOBJECT_CPU_RATE_CONTROL_INFORMATION>() as u32,
            )?;
        }
        let actual = self.configuration()?;
        let active = actual.ControlFlags.0 & JOB_OBJECT_CPU_RATE_CONTROL_ENABLE.0 != 0;
        if active != enabled {
            return Err(windows::core::Error::from_hresult(windows::core::HRESULT(
                0x80004005u32 as i32,
            )));
        }
        Ok(())
    }
    pub fn apply_cpu(&mut self, enabled: bool, percent: u32) {
        let result = (|| -> windows::core::Result<usize> {
            if !enabled {
                self.set_rate(false, percent)?;
                return Ok(0);
            }
            if self.job.is_none() {
                self.job = Some(OwnedHandle(unsafe { CreateJobObjectW(None, None)? }));
            }
            let job = self.job.as_ref().unwrap().0;
            unsafe {
                let mut host = BOOL::default();
                IsProcessInJob(GetCurrentProcess(), Some(job), &mut host)?;
                if !host.as_bool() {
                    AssignProcessToJobObject(job, GetCurrentProcess())?;
                }
            }
            let mut count = 0;
            if self.engine_pids.is_empty() {
                return Err(windows::core::Error::from_hresult(windows::core::HRESULT(
                    0x80004005u32 as i32,
                )));
            }
            for &id in &self.engine_pids {
                unsafe {
                    let process = OwnedHandle(OpenProcess(
                        PROCESS_SET_QUOTA | PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION,
                        false,
                        id,
                    )?);
                    let mut already = BOOL::default();
                    IsProcessInJob(process.0, Some(job), &mut already)?;
                    if !already.as_bool() {
                        AssignProcessToJobObject(job, process.0)?;
                    }
                    count += 1;
                }
            }
            self.set_rate(true, percent)?;
            unsafe {
                let mut actual = JOBOBJECT_CPU_RATE_CONTROL_INFORMATION::default();
                QueryInformationJobObject(
                    Some(job),
                    JobObjectCpuRateControlInformation,
                    (&mut actual as *mut JOBOBJECT_CPU_RATE_CONTROL_INFORMATION).cast(),
                    size_of::<JOBOBJECT_CPU_RATE_CONTROL_INFORMATION>() as u32,
                    None,
                )?;
                let expected =
                    JOB_OBJECT_CPU_RATE_CONTROL_ENABLE | JOB_OBJECT_CPU_RATE_CONTROL_HARD_CAP;
                if actual.Anonymous.CpuRate != percent.clamp(1, 100) * 100
                    || actual.ControlFlags.0 & expected.0 != expected.0
                {
                    return Err(windows::core::Error::from_hresult(windows::core::HRESULT(
                        0x80004005u32 as i32,
                    )));
                }
            }
            Ok(count)
        })();
        match result {
            Ok(count) => {
                self.cpu = CpuStatus {
                    active: enabled,
                    percent,
                    managed_processes: count,
                    error: None,
                }
            }
            Err(error) => {
                let _ = self.set_rate(false, percent);
                let actual = self.configuration().unwrap_or_default();
                let active = actual.ControlFlags.0 & JOB_OBJECT_CPU_RATE_CONTROL_ENABLE.0 != 0;
                self.cpu = CpuStatus {
                    active,
                    percent: if active {
                        (unsafe { actual.Anonymous.CpuRate }) / 100
                    } else {
                        percent
                    },
                    managed_processes: if active { self.engine_pids.len() } else { 0 },
                    error: Some(format!("Nie udało się zmienić limitu Windows: {error}")),
                };
            }
        }
    }
}
impl Drop for Monitor {
    fn drop(&mut self) {
        self.apply_ram(false, 1024);
        let _ = self.set_rate(false, 100);
    }
}
