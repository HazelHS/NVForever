//! Android's optional system counters and its per-process readings (#5128).

use std::io;

use super::{cpu_percent, cpu_ticks};

fn machine_percent(last: &mut Option<(u64, u64)>, stat: io::Result<&str>) -> Option<f32> {
    let now = stat.ok().and_then(cpu_ticks);
    let before = std::mem::replace(last, now);
    cpu_percent(before?, now?)
}

fn working_set_mb(status: &str) -> Option<u64> {
    let kb = |key| {
        let line = status.lines().find_map(|line| line.strip_prefix(key))?;
        let mut fields = line.split_whitespace();
        let value = fields.next()?.parse::<u64>().ok()?;
        (fields.next()? == "kB").then_some(value)
    };
    // Linux procfs counts shared memory in VmRSS. Include it in the fallback where exported.
    let rss = kb("VmRSS:").or_else(|| {
        kb("RssAnon:")?
            .checked_add(kb("RssFile:")?)?
            .checked_add(kb("RssShmem:").unwrap_or(0))
    })?;
    Some(rss / 1024)
}

/// KGSL publishes busy and total from the last completed driver interval.
fn adreno_percent(text: &str) -> Option<f32> {
    let mut fields = text.split_whitespace();
    let busy = fields.next()?.parse::<u64>().ok()?;
    let total = fields.next()?.parse::<u64>().ok()?;
    (fields.next().is_none() && total > 0).then(|| (100.0 * busy as f32 / total as f32).min(100.0))
}

/// Vendor GPU load nodes can publish a ready-made percent, optionally with a percent sign.
fn mali_percent(text: &str) -> Option<f32> {
    let text = text.trim();
    let value = text.strip_suffix('%').unwrap_or(text).trim().parse::<f32>().ok()?;
    value.is_finite().then(|| value.clamp(0.0, 100.0))
}

#[cfg(target_os = "android")]
mod platform {
    use std::fs;
    use std::time::{Duration, Instant};

    use super::super::{step, Baselines, Shared, Source};
    use super::{adreno_percent, machine_percent, mali_percent, working_set_mb};

    pub(super) fn run(shared: &Shared) {
        const PERIOD: Duration = Duration::from_secs(1);
        let mut src = Counters { cpu: None, start: Instant::now() };
        let mut baselines = Baselines::default();
        loop {
            let collected = step(shared, &mut baselines, &mut src);
            std::thread::sleep(if collected { PERIOD } else { PERIOD / 4 });
        }
    }

    struct Counters {
        cpu: Option<(u64, u64)>,
        start: Instant,
    }

    impl Source for Counters {
        fn machine_cpu(&mut self) -> Option<f32> {
            let stat = fs::read_to_string("/proc/stat");
            machine_percent(&mut self.cpu, stat.as_deref().map_err(|e| e.kind().into()))
        }

        fn gpu(&mut self) -> Option<f32> {
            let adreno = fs::read_to_string("/sys/class/kgsl/kgsl-3d0/gpubusy").ok().and_then(|s| adreno_percent(&s));
            adreno.or_else(devfreq_gpu)
        }

        fn forget(&mut self, cpu: bool, _gpu: bool) {
            if cpu {
                self.cpu = None;
            }
        }

        fn process_cpu_secs(&mut self) -> Option<f64> {
            crate::profile::process_cpu_secs()
        }

        fn working_set_mb(&mut self) -> Option<u64> {
            working_set_mb(&fs::read_to_string("/proc/self/status").ok()?)
        }

        fn now(&mut self) -> f64 {
            self.start.elapsed().as_secs_f64()
        }
    }

    fn devfreq_gpu() -> Option<f32> {
        fs::read_dir("/sys/class/devfreq")
            .ok()?
            .filter_map(Result::ok)
            .filter(|entry| {
                // Other devfreq devices include memory controllers and interconnects.
                let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
                name.split(['.', '-', '_']).any(|part| matches!(part, "gpu" | "mali"))
            })
            .flat_map(|entry| {
                let dir = entry.path();
                [dir.join("load"), dir.join("utilization"), dir.join("device/utilization")]
            })
            .filter_map(|path| mali_percent(&fs::read_to_string(path).ok()?))
            .reduce(f32::max)
    }
}

#[cfg(target_os = "android")]
pub(super) fn run(shared: &super::Shared) {
    platform::run(shared);
}

#[cfg(test)]
mod tests {
    use super::super::{step, Baselines, Shared, Source, Usage};
    use super::*;

    #[test]
    fn rss_uses_vm_rss_then_resident_components() {
        let components = "RssAnon: 1536 kB\nRssFile: 512 kB\n";
        assert_eq!(working_set_mb(&format!("VmRSS: 8192 kB\n{components}")), Some(8));
        assert_eq!(working_set_mb(components), Some(2));
        assert_eq!(working_set_mb(&format!("{components}RssShmem: 1024 kB\n")), Some(3));
        assert_eq!(working_set_mb("VmSize: 8192 kB\nVmRSS: 1024 bytes\nRssAnon: 1024 kB"), None);
        assert_eq!(working_set_mb("VmRSS: 0 kB"), Some(0));
    }

    #[test]
    fn proc_stat_needs_two_reads_and_starts_over_after_access_is_denied() {
        let mut last = None;
        assert_eq!(machine_percent(&mut last, Ok("cpu 10 0 0 90 0 0 0 0 20 0")), None);
        assert_eq!(machine_percent(&mut last, Ok("cpu 70 0 0 130 0 0 0 0 20 0")), Some(60.0));
        assert_eq!(machine_percent(&mut last, Err(io::ErrorKind::PermissionDenied.into())), None);
        assert_eq!(machine_percent(&mut last, Ok("cpu 80 0 0 140 0 0 0 0")), None);
        assert_eq!(machine_percent(&mut last, Ok("cpu 80 0 0 140 0 0 0 0")), None);
        assert_eq!(machine_percent(&mut last, Ok("cpu 10 0 0 10 0 0 0 0")), None);
        assert_eq!(machine_percent(&mut last, Ok("cpu 80 0 0 20 0 0 0 0")), Some(87.5));
    }

    #[test]
    fn adreno_intervals_are_read_independently_and_bounded() {
        assert_eq!(adreno_percent("15 20\n"), Some(75.0));
        assert_eq!(adreno_percent("3 10\n"), Some(30.0));
        assert_eq!(adreno_percent("3 10\n"), Some(30.0));
        assert_eq!(adreno_percent("10 4"), Some(100.0));
        assert_eq!(adreno_percent("0 20"), Some(0.0));
        assert_eq!(adreno_percent("0 0"), None);
        assert_eq!(adreno_percent("-1 20"), None);
        assert_eq!(adreno_percent("1 2 3"), None);
    }

    #[test]
    fn mali_reads_finite_percentages() {
        assert_eq!(mali_percent("66.5 %\n"), Some(66.5));
        assert_eq!(mali_percent("40"), Some(40.0));
        assert_eq!(mali_percent("110"), Some(100.0));
        assert_eq!(mali_percent("NaN"), None);
        assert_eq!(mali_percent("30 MHz"), None);
    }

    #[test]
    fn denied_system_cpu_leaves_process_cores_and_rss_available() {
        struct Mock {
            now: f64,
        }

        impl Source for Mock {
            fn machine_cpu(&mut self) -> Option<f32> {
                machine_percent(&mut None, Err(io::ErrorKind::PermissionDenied.into()))
            }
            fn gpu(&mut self) -> Option<f32> {
                adreno_percent("3 10")
            }
            fn forget(&mut self, _cpu: bool, _gpu: bool) {}
            fn process_cpu_secs(&mut self) -> Option<f64> {
                Some(self.now * 1.5)
            }
            fn working_set_mb(&mut self) -> Option<u64> {
                working_set_mb("VmRSS: 2048 kB")
            }
            fn now(&mut self) -> f64 {
                self.now += 1.0;
                self.now
            }
        }

        let shared = Shared::new();
        shared.set_want(true, true, true, true);
        shared.show();
        let mut baseline = Baselines::default();
        let mut src = Mock { now: 0.0 };
        let first = Usage { cpu: None, gpu: Some(30.0), gpu_game: false, cores: None, ram_mb: Some(2) };
        assert!(step(&shared, &mut baseline, &mut src));
        assert_eq!(shared.read(), first);
        assert!(step(&shared, &mut baseline, &mut src));
        assert_eq!(shared.read(), Usage { cores: Some(1.5), ..first });
        shared.hide();
        shared.show();
        assert!(step(&shared, &mut baseline, &mut src));
        assert_eq!(shared.read(), first);
    }
}
