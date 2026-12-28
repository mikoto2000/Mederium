//! The evaluation namespace contains only newly allocated, fixed-format files.
use super::definition_limits::PlanDocument;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    fs::{self, File, OpenOptions},
    io::{self, BufReader, Read, Write},
    os::windows::{
        ffi::OsStrExt,
        fs::{MetadataExt, OpenOptionsExt},
        io::AsRawHandle,
    },
    path::{Component, Path, PathBuf, Prefix},
    ptr::null_mut,
    sync::Arc,
};
use windows_sys::Win32::{
    Foundation::{GENERIC_WRITE, HANDLE},
    Storage::FileSystem::{
        FileDispositionInfo, FileRenameInfo, GetDriveTypeW, GetFileInformationByHandle,
        SetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION, DELETE,
        FILE_ATTRIBUTE_REPARSE_POINT, FILE_DISPOSITION_INFO, FILE_FLAG_BACKUP_SEMANTICS,
        FILE_FLAG_DELETE_ON_CLOSE, FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES,
        FILE_SHARE_READ, FILE_SHARE_WRITE,
    },
};

pub(super) struct TrialStorage {
    pub(super) directory: PathBuf,
    _directory: File,
    _root: Arc<RootStorage>,
}

pub(super) struct RootStorage {
    root: PathBuf,
    _directories: Vec<File>,
    _owner: File,
}

const OPEN_COMPARISON: &str = "comparison-open.json";
const DATABASE_BYTES: u64 = 1024 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub(super) struct DatabaseIdentity {
    database: (u32, u32, u32),
    journal: (u32, u32, u32),
}

pub(super) fn evaluation_id(id: &str) -> bool {
    uuid::Uuid::parse_str(id).is_ok_and(|value| !value.is_nil() && value.to_string() == id)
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

pub(super) fn pin_directory(path: &Path) -> io::Result<File> {
    open_directory(path, FILE_SHARE_READ | FILE_SHARE_WRITE)
}

fn open_directory(path: &Path, share: u32) -> io::Result<File> {
    open_directory_with_access(path, FILE_READ_ATTRIBUTES, share)
}

#[cfg(feature = "local-evaluation-cli")]
pub(super) fn pin_input_directory(path: &Path) -> io::Result<File> {
    open_directory_with_access(
        path,
        FILE_READ_ATTRIBUTES | windows_sys::Win32::Storage::FileSystem::FILE_LIST_DIRECTORY,
        FILE_SHARE_READ,
    )
}

#[cfg(feature = "local-evaluation-cli")]
pub(super) fn pin_input_root(path: &Path) -> io::Result<Vec<File>> {
    pin_path_with(path, pin_input_directory)
}

fn open_directory_with_access(path: &Path, access: u32, share: u32) -> io::Result<File> {
    let file = OpenOptions::new()
        .access_mode(access)
        .share_mode(share)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS)
        .open(path)?;
    let metadata = file.metadata()?;
    if !metadata.is_dir() || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(denied());
    }
    Ok(file)
}

pub(super) fn pin_existing_path(path: &Path) -> io::Result<Vec<File>> {
    pin_path_with(path, pin_directory)
}

fn pin_path_with(path: &Path, pin: fn(&Path) -> io::Result<File>) -> io::Result<Vec<File>> {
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
    ancestors.into_iter().rev().map(pin).collect()
}

pub(super) fn reject_managed_root(path: &Path) -> io::Result<()> {
    // This is the existing managed storage-root record. Its presence is enough
    // to refuse the path, even if the record is malformed or is itself a link.
    match fs::symlink_metadata(path.join(".mederium-evaluation-root.json")) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
        Ok(_) => Err(denied()),
    }
}

impl RootStorage {
    pub(super) fn lock(root: &Path) -> io::Result<Arc<Self>> {
        Self::lock_directory(root, true)
    }

    pub(super) fn lock_existing(root: &Path) -> io::Result<Arc<Self>> {
        Self::lock_directory(root, false)
    }

    fn lock_directory(root: &Path, create: bool) -> io::Result<Arc<Self>> {
        let parent = root.parent().ok_or_else(denied)?;
        let mut directories = pin_existing_path(parent)?;
        for ancestor in parent.ancestors() {
            reject_managed_root(ancestor)?;
        }
        let root_pin = match pin_directory(root) {
            Ok(pin) => pin,
            Err(error) if create && error.kind() == io::ErrorKind::NotFound => {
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
        Ok(Arc::new(Self {
            root: root.to_owned(),
            _directories: directories,
            _owner: owner,
        }))
    }

    pub(super) fn trial(self: &Arc<Self>, trial_id: &str) -> io::Result<TrialStorage> {
        let directory = self.root.join(trial_id);
        fs::create_dir(&directory)?;
        Ok(TrialStorage {
            _directory: pin_directory(&directory)?,
            directory,
            _root: Arc::clone(self),
        })
    }

    pub(super) fn existing_trial(self: &Arc<Self>, id: &str) -> io::Result<TrialStorage> {
        if !evaluation_id(id) {
            return Err(denied());
        }
        let directory = self.root.join(id);
        Ok(TrialStorage {
            _directory: pin_directory(&directory)?,
            directory,
            _root: Arc::clone(self),
        })
    }

    pub(super) fn with_existing_root<T>(
        root: &Path,
        read: impl FnOnce(&Path) -> io::Result<T>,
    ) -> io::Result<T> {
        let _pinned = pin_existing_path(root)?;
        for ancestor in root.ancestors() {
            reject_managed_root(ancestor)?;
        }
        read(root)
    }

    pub(super) fn with_existing_trial<T>(
        root: &Path,
        id: &str,
        read: impl FnOnce(&Path) -> io::Result<T>,
    ) -> io::Result<T> {
        let (directory, _pins) = Self::pin_trial(root, id)?;
        read(&directory)
    }

    pub(super) fn pin_trial(root: &Path, id: &str) -> io::Result<(PathBuf, Vec<File>)> {
        if !evaluation_id(id) {
            return Err(denied());
        }
        let directory = root.join(id);
        let pins = pin_existing_path(&directory)?;
        for ancestor in root.ancestors() {
            reject_managed_root(ancestor)?;
        }
        Ok((directory, pins))
    }

    pub(super) fn check_comparison(&self) -> io::Result<()> {
        for file in [OPEN_COMPARISON, "comparison-open.pending"] {
            match fs::symlink_metadata(self.root.join(file)) {
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error),
                Ok(_) => {
                    return Err(io::Error::new(
                        io::ErrorKind::AlreadyExists,
                        "unresolved comparison",
                    ))
                }
            }
        }
        Ok(())
    }

    pub(super) fn resume_comparison(&self, expected: &Value) -> io::Result<OpenComparison> {
        match fs::symlink_metadata(self.root.join("comparison-open.pending")) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
            Ok(_) => return Err(denied()),
        }
        let mut file = match OpenOptions::new()
            .access_mode(windows_sys::Win32::Foundation::GENERIC_READ | DELETE)
            .share_mode(0)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
            .open(self.root.join(OPEN_COMPARISON))
        {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return self.mark_comparison(expected)
            }
            Err(error) => return Err(error),
        };
        check_file(&file, 4096)?;
        let stamp: Value = serde_json::from_reader(&mut file)?;
        if stamp != *expected {
            return Err(denied());
        }
        Ok(OpenComparison(file))
    }

    pub(super) fn mark_comparison(&self, stamp: &Value) -> io::Result<OpenComparison> {
        let mut pending = PendingFile::new(&self.root, "comparison-open", "json")?;
        serde_json::to_writer(&mut pending.file, stamp)?;
        let (file, _) = pending.publish_pinned()?;
        Ok(OpenComparison(file))
    }

    pub(super) fn read_comparison_started(root: &Path, id: &str) -> io::Result<Value> {
        let directory = root.join(id);
        let _pinned = pin_existing_path(&directory)?;
        TrialStorage::read_plan_document(&directory, "comparison-started", PlanDocument::Comparison)
    }

    pub(super) fn prior_comparison(root: &Path) -> io::Result<Option<Value>> {
        let pinned = match pin_existing_path(root) {
            Ok(pinned) => pinned,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        reject_managed_root(root)?;
        let stamp = match fs::symlink_metadata(root.join(OPEN_COMPARISON)) {
            Ok(_) => Some(TrialStorage::read_document(root, OPEN_COMPARISON, 4096)?),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                match fs::symlink_metadata(root.join("comparison-open.pending")) {
                    Err(error) if error.kind() == io::ErrorKind::NotFound => None,
                    Err(error) => return Err(error),
                    Ok(_) => return Err(denied()),
                }
            }
            Err(error) => return Err(error),
        };
        drop(pinned);
        Ok(stamp)
    }
}

pub(super) struct OpenComparison(File);

impl OpenComparison {
    pub(super) fn clear(self) -> io::Result<()> {
        let disposition = FILE_DISPOSITION_INFO { DeleteFile: true };
        // Mark the same exclusive file handle for removal after the result is checked.
        if unsafe {
            SetFileInformationByHandle(
                self.0.as_raw_handle(),
                FileDispositionInfo,
                (&raw const disposition).cast(),
                std::mem::size_of::<FILE_DISPOSITION_INFO>() as u32,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
}

impl TrialStorage {
    pub(super) fn new(root: &Path, trial_id: &str) -> io::Result<Self> {
        RootStorage::lock(root)?.trial(trial_id)
    }

    pub(super) async fn open_database(
        &self,
    ) -> Result<(crate::generation2::Generation2Store, TrialDatabase), mederium_domain::Error> {
        let database = self
            .allocate_database()
            .map_err(|_| mederium_domain::Error::Storage)?;
        let store = database.open().await?;
        Ok((store, database))
    }

    pub(super) fn allocate_database(&self) -> io::Result<TrialDatabase> {
        let directory = self.directory.join("generation-2");
        fs::create_dir(&directory)?;
        TrialDatabase::pin_fresh(&directory)
    }

    pub(super) fn publish(&self, stem: &str, value: &Value) -> io::Result<PathBuf> {
        publish_file(&self.directory, stem, "json", |file| {
            serde_json::to_writer(&mut *file, value)?;
            file.write_all(b"\n")
        })
    }

    pub(super) fn publish_recovered(&self, stem: &str, value: &Value) -> io::Result<PathBuf> {
        let mut stage = PendingFile::recover(&self.directory, stem, "json")?;
        serde_json::to_writer(&mut stage.file, value)?;
        stage.file.write_all(b"\n")?;
        stage.publish()
    }

    pub(super) fn stage_events(&self, stem: &str, recovery: bool) -> io::Result<PendingFile> {
        if recovery {
            PendingFile::recover(&self.directory, stem, "jsonl")
        } else {
            PendingFile::new(&self.directory, stem, "jsonl")
        }
    }

    pub(super) fn read_document(directory: &Path, name: &str, limit: u64) -> io::Result<Value> {
        Self::read_published(&directory.join(name), limit, |file| {
            serde_json::from_reader::<_, UniqueDocument>(BufReader::new(file))
                .map(|document| document.0)
                .map_err(io::Error::from)
        })
    }

    pub(super) fn read_plan_document(
        directory: &Path,
        stem: &str,
        kind: PlanDocument,
    ) -> io::Result<Value> {
        Self::read_published(
            &directory.join(format!("{stem}.json")),
            kind.limit(),
            |file| {
                let mut contents = Vec::with_capacity(file.metadata()?.len() as usize);
                file.take(kind.limit() + 1).read_to_end(&mut contents)?;
                let bytes = contents.len() as u64;
                if bytes > kind.limit() {
                    return Err(denied());
                }
                let document = serde_json::from_slice::<UniqueDocument>(&contents)?.0;
                if kind.applies(&document) {
                    kind.check(&document).map_err(|_| denied())?;
                } else if bytes > kind.legacy_limit() {
                    return Err(denied());
                }
                Ok(document)
            },
        )
    }

    pub(super) fn read_published<T>(
        path: &Path,
        limit: u64,
        read: impl FnOnce(&mut File) -> io::Result<T>,
    ) -> io::Result<T> {
        let mut file = OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
            .open(path)?;
        check_file(&file, limit)?;
        read(&mut file)
    }
}

// Match the independent reader: a repeated key makes the document ambiguous.
struct UniqueDocument(Value);

impl<'de> Deserialize<'de> for UniqueDocument {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        use serde::de::{Error, MapAccess, SeqAccess, Visitor};
        struct DocumentVisitor;

        impl<'de> Visitor<'de> for DocumentVisitor {
            type Value = UniqueDocument;

            fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str("a JSON value with unique object keys")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut source: A) -> Result<Self::Value, A::Error> {
                let mut values = serde_json::Map::new();
                while let Some((name, UniqueDocument(value))) =
                    source.next_entry::<String, UniqueDocument>()?
                {
                    if values.insert(name, value).is_some() {
                        return Err(A::Error::custom("duplicate object key"));
                    }
                }
                Ok(UniqueDocument(Value::Object(values)))
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut source: A) -> Result<Self::Value, A::Error> {
                let mut values = Vec::new();
                while let Some(UniqueDocument(value)) = source.next_element()? {
                    values.push(value);
                }
                Ok(UniqueDocument(Value::Array(values)))
            }

            fn visit_bool<E: Error>(self, value: bool) -> Result<Self::Value, E> {
                Ok(UniqueDocument(Value::from(value)))
            }

            fn visit_u64<E: Error>(self, value: u64) -> Result<Self::Value, E> {
                Ok(UniqueDocument(Value::from(value)))
            }

            fn visit_i64<E: Error>(self, value: i64) -> Result<Self::Value, E> {
                Ok(UniqueDocument(Value::from(value)))
            }

            fn visit_f64<E: Error>(self, value: f64) -> Result<Self::Value, E> {
                serde_json::Number::from_f64(value)
                    .map(Value::Number)
                    .map(UniqueDocument)
                    .ok_or_else(|| E::custom("non-finite JSON number"))
            }

            fn visit_str<E: Error>(self, value: &str) -> Result<Self::Value, E> {
                Ok(UniqueDocument(Value::from(value)))
            }

            fn visit_unit<E: Error>(self) -> Result<Self::Value, E> {
                Ok(UniqueDocument(Value::Null))
            }
        }

        deserializer.deserialize_any(DocumentVisitor)
    }
}

fn check_file(file: &File, limit: u64) -> io::Result<()> {
    file_identity(file, limit).map(|_| ())
}

pub(super) fn file_identity(file: &File, limit: u64) -> io::Result<(u32, u32, u32)> {
    let metadata = file.metadata()?;
    let info = handle_information(file)?;
    if !metadata.is_file()
        || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
        || metadata.len() > limit
        || info.nNumberOfLinks != 1
    {
        return Err(denied());
    }
    Ok(identity(&info))
}

fn handle_information(file: &File) -> io::Result<BY_HANDLE_FILE_INFORMATION> {
    let mut info = std::mem::MaybeUninit::<BY_HANDLE_FILE_INFORMATION>::uninit();
    // The API writes a handle identity record only on success.
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), info.as_mut_ptr()) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(unsafe { info.assume_init() })
}

fn identity(info: &BY_HANDLE_FILE_INFORMATION) -> (u32, u32, u32) {
    (
        info.dwVolumeSerialNumber,
        info.nFileIndexHigh,
        info.nFileIndexLow,
    )
}

#[cfg(feature = "local-evaluation-cli")]
pub(super) fn directory_identity(file: &File) -> io::Result<(u32, u32, u32)> {
    if !file.metadata()?.is_dir() {
        return Err(denied());
    }
    Ok(identity(&handle_information(file)?))
}

const MAX_RECOVERY_STAGES: u32 = 64;

pub(super) fn is_publication_stage(suffix: &str) -> bool {
    if matches!(suffix, "pending" | "recovery.pending") {
        return true;
    }
    suffix
        .strip_prefix("recovery-")
        .and_then(|value| value.strip_suffix(".pending"))
        .is_some_and(|number| {
            number.len() == 4
                && number.bytes().all(|byte| byte.is_ascii_digit())
                && number
                    .parse::<u32>()
                    .is_ok_and(|number| (2..=MAX_RECOVERY_STAGES).contains(&number))
        })
}

fn publish_file(
    directory: &Path,
    stem: &str,
    extension: &str,
    write: impl FnOnce(&mut File) -> io::Result<()>,
) -> io::Result<PathBuf> {
    let mut pending = PendingFile::new(directory, stem, extension)?;
    write(&mut pending.file)?;
    pending.publish()
}

pub(super) struct PendingFile {
    pub(super) file: File,
    final_path: PathBuf,
}

impl PendingFile {
    fn new(directory: &Path, stem: &str, extension: &str) -> io::Result<Self> {
        Self::with_stage(directory, stem, extension, &format!("{stem}.pending"))
    }

    fn recover(directory: &Path, stem: &str, extension: &str) -> io::Result<Self> {
        let initial = Self::new(directory, stem, extension);
        if !matches!(&initial, Err(error) if error.kind() == io::ErrorKind::AlreadyExists) {
            return initial;
        }
        for attempt in 1..=MAX_RECOVERY_STAGES {
            let stage = if attempt == 1 {
                format!("{stem}.recovery.pending")
            } else {
                format!("{stem}.recovery-{attempt:04}.pending")
            };
            match Self::with_stage(directory, stem, extension, &stage) {
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                result => return result,
            }
        }
        Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "publication recovery stages exhausted",
        ))
    }

    fn with_stage(directory: &Path, stem: &str, extension: &str, stage: &str) -> io::Result<Self> {
        let final_path = directory.join(format!("{stem}.{extension}"));
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .access_mode(GENERIC_WRITE | DELETE)
            .share_mode(0)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
            .open(directory.join(stage))?;
        Ok(Self { file, final_path })
    }

    pub(super) fn publish(self) -> io::Result<PathBuf> {
        self.publish_pinned().map(|(_, path)| path)
    }

    fn publish_pinned(self) -> io::Result<(File, PathBuf)> {
        let Self { file, final_path } = self;
        file.sync_all()?;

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
                file.as_raw_handle(),
                FileRenameInfo,
                (&raw const rename).cast(),
                std::mem::size_of::<Rename>() as u32,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok((file, final_path))
    }
}

impl TrialDatabase {
    pub(super) fn identity(&self) -> io::Result<DatabaseIdentity> {
        Ok(DatabaseIdentity {
            database: file_identity(&self._database, DATABASE_BYTES)?,
            journal: file_identity(&self._journal, DATABASE_BYTES)?,
        })
    }

    pub(super) fn pin_existing(directory: &Path, expected: DatabaseIdentity) -> io::Result<Self> {
        let directory = directory.join("generation-2");
        let directory_handle = open_directory(&directory, FILE_SHARE_READ)?;
        let path = directory.join("mederium.db");
        for sidecar in ["mederium.db-wal", "mederium.db-shm"] {
            match fs::symlink_metadata(directory.join(sidecar)) {
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error),
                Ok(_) => return Err(denied()),
            }
        }
        let pin = |path: &Path| {
            OpenOptions::new()
                .read(true)
                .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
                .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
                .open(path)
        };
        let database = Self {
            _directory: directory_handle,
            _journal: pin(&path.with_file_name("mederium.db-journal"))?,
            _database: pin(&path)?,
            path,
        };
        if database.identity()? != expected {
            return Err(denied());
        }
        Ok(database)
    }

    pub(super) async fn reopen(
        &self,
        expected_store: &str,
        expected_window: &crate::generation2::TrialWindowIdentity,
        read_only: bool,
    ) -> Result<crate::generation2::Generation2Store, mederium_domain::Error> {
        crate::generation2::Generation2Store::open_existing_trial(
            &self.path,
            expected_store,
            expected_window,
            read_only,
        )
        .await
    }

    #[cfg(feature = "local-evaluation-cli")]
    pub(super) async fn open_catalog(
        &self,
    ) -> Result<crate::generation2::Generation2Store, mederium_domain::Error> {
        crate::generation2::Generation2Store::open_local_evaluation_catalog(&self.path).await
    }

    pub(super) async fn open(
        &self,
    ) -> Result<crate::generation2::Generation2Store, mederium_domain::Error> {
        crate::generation2::Generation2Store::open_fresh_trial(&self.path).await
    }

    pub(super) async fn close_checked(
        self,
        store: crate::generation2::Generation2Store,
    ) -> Result<(), mederium_domain::Error> {
        use mederium_domain::Error;
        let pool = &store.resources().pool;
        if pool.options().get_max_connections() != 1 || pool.options().get_min_connections() != 0 {
            return Err(Error::InvariantViolation);
        }
        // The stopped actor and exporter have returned their leases. Explicitly
        // await the only connection's close result before shutting down the pool.
        let closed = match pool.acquire().await {
            Ok(connection) => connection.close().await,
            Err(error) => Err(error),
        };
        pool.close().await;
        drop(store);
        closed.map_err(|_| Error::Storage)?;
        self.confirm_released().map_err(|_| Error::Storage)
    }

    fn confirm_released(self) -> io::Result<()> {
        let Self {
            path,
            _directory,
            _database,
            _journal,
        } = self;
        let expected = [
            file_identity(&_database, u64::MAX)?,
            file_identity(&_journal, u64::MAX)?,
        ];
        drop(_database);
        drop(_journal);

        // Keep the directory pinned and compare the original file identities
        // after opening both paths without sharing. Do not reopen SQLite.
        let verify = |file: &Path, identity| {
            let pin = OpenOptions::new()
                .read(true)
                .share_mode(0)
                .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
                .open(file)?;
            if file_identity(&pin, u64::MAX)? != identity {
                return Err(denied());
            }
            Ok(pin)
        };
        let _database = verify(&path, expected[0])?;
        let _journal = verify(&path.with_file_name("mederium.db-journal"), expected[1])?;
        Ok(())
    }

    pub(super) fn pin_fresh(directory: &Path) -> io::Result<Self> {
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
#[path = "../tests/support/selected_evaluation_storage.rs"]
mod tests;
