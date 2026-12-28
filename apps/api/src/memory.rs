//! How much memory the process uses, told to the log: the host's free plan
//! shows none of it, and the bot has to fit in there with the API.

use std::time::Duration;

use crate::middleware;

/// How often it is logged after startup.
const EVERY: Duration = Duration::from_hours(1);

/// Log the resident memory now and then every hour, in the background. Says
/// nothing where `/proc` does not exist. Must be called inside a Tokio runtime.
pub fn log_hourly() {
    tokio::spawn(middleware::logging_panic("memory log", async {
        let mut ticks = tokio::time::interval(EVERY);
        loop {
            // The first tick is immediate.
            ticks.tick().await;
            let status = std::fs::read_to_string("/proc/self/status").ok();
            if let Some(resident_mib) = status.as_deref().and_then(resident_mib) {
                tracing::info!(resident_mib, "memory use");
            }
        }
    }));
}

/// The resident set size in the text of `/proc/self/status`, rounded down.
fn resident_mib(status: &str) -> Option<u64> {
    let line = status.lines().find_map(|l| l.strip_prefix("VmRSS:"))?;
    let kib: u64 = line.trim().strip_suffix("kB")?.trim_end().parse().ok()?;
    Some(kib / 1024)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_resident_size_from_a_process_status() {
        let status = "Name:\tserver\nVmPeak:\t  912340 kB\nVmHWM:\t   61440 kB\n\
                      VmRSS:\t   43008 kB\nThreads:\t9\n";
        assert_eq!(resident_mib(status), Some(42));
    }

    #[test]
    fn a_status_without_a_resident_size_says_nothing() {
        assert_eq!(resident_mib("Name:\tserver\nState:\tZ (zombie)\n"), None);
    }
}
