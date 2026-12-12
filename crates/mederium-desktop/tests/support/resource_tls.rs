//! Fixed test helper only, absent from every product build.
use std::os::windows::process::CommandExt;
use std::{
    io::{BufRead, BufReader, Read},
    path::Path,
    process::{Child, ChildStdout, Command, Stdio},
};
pub(crate) struct FixedServer {
    child: Child,
    output: BufReader<ChildStdout>,
    expected: usize,
}
impl FixedServer {
    #[cfg(not(feature = "experiment-dev"))]
    pub(crate) fn bearer(directory: &Path) -> Self {
        Self::start_mode(directory, "stamina-mixed-bearer", 3)
    }
    #[cfg(feature = "experiment-dev")]
    pub(crate) fn experiment_bearer(directory: &Path) -> Self {
        Self::start_mode(directory, "experiment-stamina-bearer", 1)
    }
    #[cfg(not(feature = "experiment-dev"))]
    pub(crate) fn start(directory: &Path) -> Self {
        Self::start_mode(directory, "stamina-mixed", 3)
    }
    pub(crate) fn stamina_product(directory: &Path) -> Self {
        Self::start_mode(directory, "stamina-product", 3)
    }
    pub(crate) fn stamina_retry(directory: &Path) -> Self {
        Self::start_mode(directory, "stamina-retry", 3)
    }
    pub(crate) fn normal(directory: &Path, invalid: bool) -> Self {
        Self::start_mode(
            directory,
            if invalid {
                "normal-invalid"
            } else {
                "normal-turn"
            },
            if invalid { 2 } else { 3 },
        )
    }
    pub(crate) fn normal_oversized(directory: &Path) -> Self {
        Self::start_mode(directory, "normal-oversized", 2)
    }
    pub(crate) fn memory(directory: &Path, unknown: bool) -> Self {
        Self::start_mode(
            directory,
            if unknown {
                "memory-unknown"
            } else {
                "memory-known"
            },
            2,
        )
    }
    #[cfg(not(feature = "experiment-dev"))]
    pub(crate) fn memory_traits_invalid(directory: &Path) -> Self {
        Self::start_mode(directory, "memory-traits-invalid", 1)
    }
    pub(crate) fn probe(directory: &Path, mode: &str) -> Self {
        Self::start_mode(directory, mode, 1)
    }
    pub(crate) fn memory_recovery(directory: &Path, unknown: bool) -> Self {
        Self::start_mode(
            directory,
            if unknown {
                "memory-recovery-unknown"
            } else {
                "memory-recovery"
            },
            1,
        )
    }
    pub(crate) fn memory_recovery_cycle(directory: &Path) -> Self {
        Self::start_mode(directory, "memory-recovery-cycle", 3)
    }
    pub(crate) fn memory_pressure(directory: &Path) -> Self {
        Self::start_mode(directory, "memory-pressure", 40)
    }
    pub(crate) fn memory_cycle(directory: &Path) -> Self {
        Self::start_mode(directory, "memory-cycle", 8)
    }
    fn start_mode(directory: &Path, mode: &str, rounds: usize) -> Self {
        let mut child = Command::new("python")
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/support/counted_tls_server.py"))
            .arg(directory)
            .arg(rounds.to_string())
            .arg(mode)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .creation_flags(0x08000000)
            .spawn()
            .unwrap();
        let mut output = BufReader::new(child.stdout.take().unwrap());
        let mut ready = String::new();
        output.read_line(&mut ready).unwrap();
        assert_eq!(ready.trim(), "READY");
        Self {
            child,
            output,
            expected: match mode {
                "probe-cap"
                | "memory-recovery"
                | "memory-recovery-unknown"
                | "memory-traits-invalid" => 1,
                "memory-recovery-cycle" | "stamina-retry" => 5,
                "normal-oversized" => 2,
                "normal-turn" | "normal-invalid" => rounds + 1,
                "stamina-product" => rounds,
                "memory-cycle" => 12,
                _ => rounds * 2,
            },
        }
    }
    pub(crate) fn finish(&mut self) {
        self.finish_exact(self.expected);
    }
    pub(crate) fn finish_exact(&mut self, expected: usize) {
        let mut rest = String::new();
        self.output.read_to_string(&mut rest).unwrap();
        assert!(self.child.wait().unwrap().success());
        assert_eq!(
            rest.lines().filter(|line| *line == "REQUEST_OK").count(),
            expected
        );
    }
}
impl Drop for FixedServer {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
