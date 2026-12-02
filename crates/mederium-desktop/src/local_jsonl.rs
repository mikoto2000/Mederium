//! Shared bounded local rotation mechanics. Only closed native record types
//! can enter; profiling and DEV diagnostics keep separate types and files.
use serde::Serialize;
use std::{
    io::{self, Write},
    path::PathBuf,
};
pub(crate) mod sealed {
    pub trait Sealed {}
}
pub(crate) trait Record: sealed::Sealed + Serialize {}
#[derive(Clone, Copy)]
pub(crate) enum LogKind {
    Profile,
    #[cfg(feature = "diagnostic-dev")]
    Diagnostic,
}
impl LogKind {
    fn prefix(self) -> &'static str {
        match self {
            Self::Profile => "profile",
            #[cfg(feature = "diagnostic-dev")]
            Self::Diagnostic => "diagnostic",
        }
    }
}
pub(crate) struct Ring {
    pub(crate) root: PathBuf,
    pub(crate) file: std::fs::File,
    pub(crate) bytes: u64,
    pub(crate) slot: usize,
    pub(crate) limit: u64,
    pub(crate) files: usize,
    pub(crate) kind: LogKind,
    pub(crate) record_limit: usize,
}
impl Ring {
    pub(crate) fn write<R: Record>(&mut self, row: &R) -> io::Result<()> {
        let mut line = serde_json::to_vec(row)?;
        line.push(b'\n');
        if line.len() > self.record_limit {
            return Err(io::Error::other("LocalLogRecordLimit"));
        }
        if self.bytes + line.len() as u64 > self.limit {
            if line.len() as u64 > self.limit {
                return Err(io::Error::other("LocalLogRecordLimit"));
            }
            self.slot = (self.slot + 1) % self.files;
            self.file = std::fs::File::create(self.root.join(format!(
                "{}-{}.jsonl",
                self.kind.prefix(),
                self.slot
            )))?;
            self.bytes = 0;
        }
        self.file.write_all(&line)?;
        self.bytes += line.len() as u64;
        self.file.flush()
    }
}
