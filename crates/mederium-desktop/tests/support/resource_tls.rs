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
}
impl FixedServer {
    pub(crate) fn start(directory: &Path) -> Self {
        let mut child = Command::new("python")
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/support/counted_tls_server.py"))
            .arg(directory)
            .arg("2")
            .arg("stamina-mixed")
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
        Self { child, output }
    }
    pub(crate) fn finish(&mut self) {
        let mut rest = String::new();
        self.output.read_to_string(&mut rest).unwrap();
        assert!(self.child.wait().unwrap().success());
        assert_eq!(rest.lines().filter(|line| *line == "REQUEST_OK").count(), 4);
    }
}
impl Drop for FixedServer {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
