use std::io;

/// Pins the current thread to a single CPU core.
///
/// This is a setup-time operation (not hot path). On unsupported platforms it
/// returns `Unsupported`.
pub fn pin_current_thread_to_cpu(cpu: usize) -> io::Result<()> {
    #[cfg(target_os = "linux")]
    {
        linux::pin_current_thread_to_cpu(cpu)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = cpu;
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "CPU pinning is only implemented for Linux",
        ))
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use std::io;
    use std::mem;

    // Minimal FFI to avoid external dependencies.
    // CPU_SET_T is 1024 bits (128 bytes) on glibc/x86_64 Linux.
    #[repr(C)]
    struct CpuSet {
        bits: [u64; 16],
    }

    impl CpuSet {
        fn zeroed() -> Self {
            Self { bits: [0; 16] }
        }

        fn set(&mut self, cpu: usize) {
            let word = cpu / 64;
            let bit = cpu % 64;
            if word < self.bits.len() {
                self.bits[word] |= 1u64 << bit;
            }
        }
    }

    unsafe extern "C" {
        fn sched_setaffinity(pid: i32, cpusetsize: usize, mask: *const CpuSet) -> i32;
    }

    pub fn pin_current_thread_to_cpu(cpu: usize) -> io::Result<()> {
        let max_cpu = 16 * 64 - 1;
        if cpu > max_cpu {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "CPU id out of range for CpuSet",
            ));
        }
        let mut set = CpuSet::zeroed();
        set.set(cpu);
        // pid 0 means current thread.
        let rc = unsafe { sched_setaffinity(0, mem::size_of::<CpuSet>(), &set as *const CpuSet) };
        if rc == 0 {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pin_current_thread_does_not_panic() {
        // Best-effort: on CI/containers this may fail with permission/invalid CPU.
        // We only assert it returns Ok or a well-formed error.
        let res = pin_current_thread_to_cpu(0);
        match res {
            Ok(()) => {}
            Err(e) => {
                assert!(!e.to_string().is_empty());
            }
        }
    }
}
