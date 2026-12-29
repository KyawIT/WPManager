//! Development aid: `wpmanager.exe --perf` logs what the app and its WebView2 processes use.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{CloseHandle, FILETIME, HANDLE};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::ProcessStatus::{
    GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
};
use windows::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
};

use crate::error::Result;

const INTERVAL: Duration = Duration::from_secs(5);

struct Handle(HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        if let Err(e) = unsafe { CloseHandle(self.0) } {
            tracing::debug!("CloseHandle: {e}");
        }
    }
}

/// All (process, parent) pairs, in the order Windows lists them.
fn processes() -> Result<Vec<(u32, u32)>> {
    unsafe {
        let snapshot = Handle(CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)?);
        let mut entry =
            PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut all = vec![];
        let mut next = Process32FirstW(snapshot.0, &mut entry);
        while next.is_ok() {
            all.push((entry.th32ProcessID, entry.th32ParentProcessID));
            next = Process32NextW(snapshot.0, &mut entry);
        }
        Ok(all)
    }
}

/// `root` and everything below it.
fn tree(root: u32, all: &[(u32, u32)]) -> Vec<u32> {
    let mut found = vec![root];
    let mut i = 0;
    while i < found.len() {
        let parent = found[i];
        for (pid, _) in all.iter().filter(|(_, p)| *p == parent) {
            if !found.contains(pid) {
                found.push(*pid);
            }
        }
        i += 1;
    }
    found
}

/// CPU time in 100 ns units and private bytes.
fn usage(pid: u32) -> Result<(u64, u64)> {
    unsafe {
        let h = Handle(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid)?);
        let [mut created, mut exited, mut kernel, mut user] = [FILETIME::default(); 4];
        GetProcessTimes(h.0, &mut created, &mut exited, &mut kernel, &mut user)?;
        let ticks = |t: FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
        let mut m = PROCESS_MEMORY_COUNTERS_EX::default();
        let size = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        let counters = (&raw mut m).cast::<PROCESS_MEMORY_COUNTERS>();
        GetProcessMemoryInfo(h.0, counters, size)?;
        Ok((ticks(kernel) + ticks(user), m.PrivateUsage as u64))
    }
}

fn sample() -> Result<HashMap<u32, (u64, u64)>> {
    let pids = tree(std::process::id(), &processes()?);
    // A process may end between listing and opening it.
    Ok(pids.into_iter().filter_map(|p| usage(p).ok().map(|u| (p, u))).collect())
}

pub fn start() {
    std::thread::spawn(|| {
        let mut before: HashMap<u32, (u64, u64)> = HashMap::new();
        let mut at = Instant::now();
        loop {
            match sample() {
                Ok(now) => {
                    let ticks: u64 = now
                        .iter()
                        .filter_map(|(p, (t, _))| before.get(p).map(|(b, _)| t.saturating_sub(*b)))
                        .sum();
                    let bytes: u64 = now.values().map(|(_, m)| m).sum();
                    if !before.is_empty() {
                        // Percent of one logical processor.
                        let cpu = ticks as f64 / 1e5 / at.elapsed().as_secs_f64();
                        tracing::info!(
                            "perf: {} processes, {cpu:.2}% of one core, {} MB private",
                            now.len(), bytes / 1_048_576
                        );
                    }
                    (before, at) = (now, Instant::now());
                }
                Err(e) => tracing::warn!("perf: {e}"),
            }
            std::thread::sleep(INTERVAL);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tree_follows_all_generations_and_ignores_others() {
        let all = [(1, 0), (2, 1), (3, 2), (4, 9), (5, 1)];
        assert_eq!(tree(1, &all), vec![1, 2, 5, 3]);
    }

    #[test]
    fn own_process_can_be_measured() {
        let s = sample().unwrap();
        assert!(s[&std::process::id()].1 > 0);
    }
}
