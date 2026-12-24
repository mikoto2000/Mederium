//! The evaluation namespace contains only newly allocated, fixed-format files.
use serde_json::Value;
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write},
    os::windows::{
        ffi::OsStrExt,
        fs::{MetadataExt, OpenOptionsExt},
        io::AsRawHandle,
    },
    path::{Component, Path, PathBuf, Prefix},
    ptr::null_mut,
};
use windows_sys::Win32::{
    Foundation::{GENERIC_WRITE, HANDLE},
    Storage::FileSystem::{
        FileRenameInfo, GetDriveTypeW, SetFileInformationByHandle, DELETE,
        FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_DELETE_ON_CLOSE,
        FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE,
    },
};

pub(super) struct TrialStorage {
    pub(super) directory: PathBuf,
    _directories: Vec<File>,
    _owner: File,
}

pub(super) struct TrialDatabase {
    path: PathBuf,
    _directory: File,
    _database: File,
    _journal: File,
}

fn denied() -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        "unsafe evaluation directory",
    )
}

fn pin_directory(path: &Path) -> io::Result<File> {
    open_directory(path, FILE_SHARE_READ | FILE_SHARE_WRITE)
}

fn open_directory(path: &Path, share: u32) -> io::Result<File> {
    let file = OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES)
        .share_mode(share)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS)
        .open(path)?;
    let metadata = file.metadata()?;
    if !metadata.is_dir() || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(denied());
    }
    Ok(file)
}

fn pin_existing_path(path: &Path) -> io::Result<Vec<File>> {
    let mut components = path.components();
    let Some(Component::Prefix(prefix)) = components.next() else {
        return Err(denied());
    };
    let Prefix::Disk(disk) = prefix.kind() else {
        return Err(denied());
    };
    if components.next() != Some(Component::RootDir)
        || !components.all(|component| matches!(component, Component::Normal(_)))
    {
        return Err(denied());
    }
    let drive = [u16::from(disk), b':' as u16, b'\\' as u16, 0];
    // GetDriveTypeW reads a terminated drive root; 3 denotes a fixed drive.
    if unsafe { GetDriveTypeW(drive.as_ptr()) } != 3 {
        return Err(denied());
    }
    let ancestors: Vec<_> = path.ancestors().filter(|part| part.is_absolute()).collect();
    ancestors.into_iter().rev().map(pin_directory).collect()
}

fn reject_managed_root(path: &Path) -> io::Result<()> {
    // This is the existing managed storage-root record. Its presence is enough
    // to refuse the path, even if the record is malformed or is itself a link.
    match fs::symlink_metadata(path.join(".mederium-evaluation-root.json")) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
        Ok(_) => Err(denied()),
    }
}

impl TrialStorage {
    pub(super) fn new(root: &Path, trial_id: &str) -> io::Result<Self> {
        let parent = root.parent().ok_or_else(denied)?;
        let mut directories = pin_existing_path(parent)?;
        for ancestor in parent.ancestors() {
            reject_managed_root(ancestor)?;
        }
        let root_pin = match pin_directory(root) {
            Ok(pin) => pin,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                match fs::create_dir(root) {
                    Ok(()) => {}
                    Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                    Err(error) => return Err(error),
                }
                pin_directory(root)?
            }
            Err(error) => return Err(error),
        };
        reject_managed_root(root)?;
        directories.push(root_pin);

        // The OS removes this newly created sentinel when the last handle
        // closes, including process interruption. Never open a previous file.
        let owner = OpenOptions::new()
            .write(true)
            .create_new(true)
            .access_mode(GENERIC_WRITE | DELETE)
            .share_mode(0)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_DELETE_ON_CLOSE)
            .open(root.join("active.lock"))
            .map_err(|error| match (error.kind(), error.raw_os_error()) {
                (io::ErrorKind::AlreadyExists, _) | (_, Some(5 | 32)) => {
                    io::Error::new(io::ErrorKind::WouldBlock, error)
                }
                _ => error,
            })?;
        let directory = root.join(trial_id);
        fs::create_dir(&directory)?;
        directories.push(pin_directory(&directory)?);
        Ok(Self {
            directory,
            _directories: directories,
            _owner: owner,
        })
    }

    pub(super) async fn open_database(
        &self,
    ) -> Result<(crate::generation2::Generation2Store, TrialDatabase), mederium_domain::Error> {
        let database = self
            .allocate_database()
            .map_err(|_| mederium_domain::Error::Storage)?;
        let store = crate::generation2::Generation2Store::open_fresh_trial(&database.path).await?;
        Ok((store, database))
    }

    fn allocate_database(&self) -> io::Result<TrialDatabase> {
        let directory = self.directory.join("generation-2");
        fs::create_dir(&directory)?;
        TrialDatabase::pin_fresh(&directory)
    }

    pub(super) fn publish(&self, stem: &str, value: &Value) -> io::Result<PathBuf> {
        let final_path = self.directory.join(format!("{stem}.json"));
        let mut pending = OpenOptions::new()
            .write(true)
            .create_new(true)
            .access_mode(GENERIC_WRITE | DELETE)
            .share_mode(0)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
            .open(self.directory.join(format!("{stem}.pending")))?;
        serde_json::to_writer(&mut pending, value)?;
        pending.write_all(b"\n")?;
        pending.sync_all()?;

        // FILE_RENAME_INFO changes the name of the same exclusively held file.
        // ReplaceIfExists is false. A failed publication leaves its stage.
        #[repr(C)]
        struct Rename {
            flags: u32,
            root: HANDLE,
            length: u32,
            name: [u16; 512],
        }
        let mut rename = Rename {
            flags: 0,
            root: null_mut(),
            length: 0,
            name: [0; 512],
        };
        let destination: Vec<_> = final_path.as_os_str().encode_wide().collect();
        rename
            .name
            .get_mut(..destination.len())
            .ok_or_else(denied)?
            .copy_from_slice(&destination);
        rename.length = (destination.len() * 2) as u32;

        // The handle and correctly aligned UTF-16 rename request stay alive for the call.
        if unsafe {
            SetFileInformationByHandle(
                pending.as_raw_handle(),
                FileRenameInfo,
                (&raw const rename).cast(),
                std::mem::size_of::<Rename>() as u32,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(final_path)
    }
}

impl TrialDatabase {
    fn pin_fresh(directory: &Path) -> io::Result<Self> {
        let directory_handle = open_directory(directory, FILE_SHARE_READ)?;
        let path = directory.join("mederium.db");
        let database = Self::create_pinned_file(&path)?;
        let journal = Self::create_pinned_file(&directory.join("mederium.db-journal"))?;
        Ok(Self {
            path,
            _directory: directory_handle,
            _database: database,
            _journal: journal,
        })
    }

    fn create_pinned_file(path: &Path) -> io::Result<File> {
        // SQLite can read/write the file, while its pathname cannot be replaced.
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
            .open(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selected_database_refuses_junction_and_keeps_fresh_paths_pinned() {
        let scratch = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let root = scratch.join("root");
        let outside = scratch.join("outside");
        fs::create_dir_all(&outside).unwrap();
        let sentinel = outside.join("sentinel");
        fs::write(&sentinel, b"foreign data").unwrap();
        let trial = TrialStorage::new(&root, &uuid::Uuid::new_v4().to_string()).unwrap();
        let directory = trial.directory.join("generation-2");
        let output = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command",
                "$ErrorActionPreference = 'Stop'; New-Item -ItemType Junction -Path $env:MEDERIUM_SELECTED_JUNCTION -Target $env:MEDERIUM_SELECTED_JUNCTION_TARGET | Out-Null"])
            .env("MEDERIUM_SELECTED_JUNCTION", &directory)
            .env("MEDERIUM_SELECTED_JUNCTION_TARGET", &outside)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(TrialDatabase::pin_fresh(&directory).is_err());
        assert!(trial.allocate_database().is_err());
        assert!(!outside.join("mederium.db").exists());
        assert!(!outside.join("mederium.db-journal").exists());
        assert_eq!(fs::read(&sentinel).unwrap(), b"foreign data");
        fs::remove_dir(&directory).unwrap();

        let database = trial.allocate_database().unwrap();
        let moved = trial.directory.join("moved");
        assert!(fs::rename(&directory, &moved).is_err());
        assert!(fs::rename(&database.path, &moved).is_err());
        assert!(fs::rename(directory.join("mederium.db-journal"), &moved).is_err());
        assert!(trial.allocate_database().is_err());
        drop(database);
        fs::rename(&directory, &moved).unwrap();
        drop(trial);
        fs::remove_dir_all(scratch).unwrap();
    }
}
