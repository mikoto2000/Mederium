//! Private local storage for the experiment worker.
use mederium_domain::Error;
use std::{
    ffi::{c_void, OsStr, OsString},
    fs::{self, File, OpenOptions},
    io,
    mem::{size_of, MaybeUninit},
    os::windows::{
        ffi::{OsStrExt, OsStringExt},
        fs::{MetadataExt, OpenOptionsExt},
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::{Component, Path, PathBuf, Prefix},
    ptr::null_mut,
    slice,
};
use uuid::Uuid;
use windows_sys::Win32::{
    Foundation::{LocalFree, ERROR_ALREADY_EXISTS},
    Security::{
        Authorization::{
            ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
            GetSecurityInfo, SE_FILE_OBJECT,
        },
        EqualSid, GetSecurityDescriptorControl, GetSecurityDescriptorDacl,
        GetSecurityDescriptorOwner, GetTokenInformation, TokenUser, ACL, DACL_SECURITY_INFORMATION,
        OWNER_SECURITY_INFORMATION, SECURITY_ATTRIBUTES, SE_DACL_PROTECTED, TOKEN_QUERY,
        TOKEN_USER,
    },
    Storage::FileSystem::{
        CreateDirectoryW, GetDriveTypeW, GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION,
        FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
        FILE_LIST_DIRECTORY, FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ,
        FILE_SHARE_WRITE, READ_CONTROL,
    },
    System::{
        Com::CoTaskMemFree,
        Threading::{GetCurrentProcess, OpenProcessToken},
        WindowsProgramming::DRIVE_FIXED,
    },
    UI::Shell::{FOLDERID_LocalAppData, FOLDERID_RoamingAppData, SHGetKnownFolderPath},
};

pub(super) const ROOT: &str = "dev.mederium.experiment";

pub(super) struct Trial {
    pub(super) experiment_id: Uuid,
    path: PathBuf,
    pub(super) scope: Option<super::storage_root::Scope>,
    pub(super) frozen: Option<super::storage_root::FrozenFake>,
    pub(super) binding: Option<super::storage_binding::TrialBinding>,
    _owner: File,
    _directories: Vec<File>,
}

impl Trial {
    #[cfg(test)]
    pub(super) fn create(experiment: Uuid, trial: Uuid) -> Result<Self, Error> {
        Self::claim(experiment, trial, false)
    }

    pub(super) fn claim(experiment: Uuid, trial: Uuid, reopen: bool) -> Result<Self, Error> {
        Self::claim_in(experiment, trial, reopen, "experiments", None)
    }

    pub(super) fn claim_research(
        experiment: Uuid,
        trial: Uuid,
        reopen: bool,
    ) -> Result<Self, Error> {
        Self::claim_in(experiment, trial, reopen, "research-experiments", None)
    }

    pub(super) fn claim_scoped(
        experiment: Uuid,
        trial: Uuid,
        reopen: bool,
        scope: &super::storage_root::Scope,
    ) -> Result<Self, Error> {
        Self::claim_in(experiment, trial, reopen, "experiments", Some(scope))
    }

    fn claim_in(
        experiment: Uuid,
        trial: Uuid,
        reopen: bool,
        namespace: &str,
        scope: Option<&super::storage_root::Scope>,
    ) -> Result<Self, Error> {
        let (path, directories) = Self::pin_trial(experiment, trial, reopen, namespace, scope)?;
        // create_new guards initialization; reopen accepts only the trial's
        // existing plain lock file and must reacquire the OS lock.
        let owner = OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(!reopen)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
            .open(path.join("owner.lock"))
            .map_err(|_| Error::Storage)?;
        verify_file(&owner)?;
        owner.try_lock().map_err(|_| Error::Conflict)?;
        Ok(Self {
            experiment_id: experiment,
            path,
            scope: scope.cloned(),
            frozen: None,
            binding: None,
            _owner: owner,
            _directories: directories,
        })
    }

    fn pin_trial(
        experiment: Uuid,
        trial: Uuid,
        reopen: bool,
        namespace: &str,
        scope: Option<&super::storage_root::Scope>,
    ) -> Result<(PathBuf, Vec<File>), Error> {
        let base = match scope {
            Some(scope) => scope.path.clone(),
            None => local_app_data()?,
        };
        let mut directories = pin_fixed_path(&base)?;
        let mut path = base;
        let security = PrivateSecurity::current_user()?;
        if scope.is_none() {
            path.push(ROOT);
            directories.push(if reopen {
                security.existing_directory(&path)?
            } else {
                security.directory(&path, false)?
            });
        }
        let experiment_name = experiment.to_string();
        for name in [namespace, &experiment_name, "trials"] {
            path.push(name);
            directories.push(if reopen || (scope.is_some() && name == namespace) {
                security.existing_directory(&path)?
            } else {
                security.directory(&path, false)?
            });
        }
        path.push(trial.to_string());
        directories.push(if reopen {
            security.existing_directory(&path)?
        } else {
            security.directory(&path, true)?
        });
        Ok((path, directories))
    }

    pub(super) fn binding_path(&self) -> PathBuf {
        self.path.join("storage-plan.json")
    }

    pub(super) async fn existing_admission(
        experiment: Uuid,
        trial: Uuid,
        scope: Option<&super::storage_root::BoundPlan>,
    ) -> Result<(PathBuf, Vec<File>), Error> {
        let (trial_path, mut pins) = Self::pin_trial(
            experiment,
            trial,
            true,
            "experiments",
            scope.map(|plan| &plan.scope),
        )?;
        if let Some(plan) = scope {
            plan.verify_launch()?;
            plan.verify_trial(&trial_path.join("storage-plan.json"))?;
            let database = trial_path.join("generation-2");
            pins.push(artifact_directory(&database, false)?);
            pins.push(plan.verify_database(&database.join("mederium.db")).await?);
        }
        let (path, pin) = Self::admission_at(&trial_path, false, scope.is_some())?;
        pins.push(pin);
        Ok((path, pins))
    }

    pub(super) fn prepare_database(&mut self) -> Result<&Path, Error> {
        let security = PrivateSecurity::current_user()?;
        self._directories
            .push(security.directory(&self.path.join("generation-2"), true)?);
        Ok(&self.path)
    }

    pub(super) fn artifact_root(&self, kind: &str, create: bool) -> Result<(PathBuf, File), Error> {
        let path = self.path.join(kind);
        let security = PrivateSecurity::current_user()?;
        let handle = if create {
            security.directory(&path, false)?
        } else {
            security.existing_directory(&path)?
        };
        Ok((path, handle))
    }

    pub(super) fn admission_path(&self) -> Result<(PathBuf, File), Error> {
        Self::admission_at(&self.path, true, self.scope.is_some())
    }

    fn admission_at(
        trial_path: &Path,
        create: bool,
        scoped: bool,
    ) -> Result<(PathBuf, File), Error> {
        #[cfg(test)]
        if crate::experiment::ir06::active() {
            crate::experiment::ir06::hit("admission-path");
            return Err(Error::GateClosed);
        }
        let root = trial_path
            .ancestors()
            .nth(4)
            .ok_or(Error::InvariantViolation)?;
        let directory = root.join("admission");
        let security = PrivateSecurity::current_user()?;
        let pin = if create && !scoped {
            security.directory(&directory, false)?
        } else {
            security.existing_directory(&directory)?
        };
        let path = directory.join("budget-v1.sqlite");
        if scoped {
            verify_scoped_admission(&directory)?;
        } else {
            verify_optional_file(&path)?;
        }
        Ok((path, pin))
    }

    pub(super) fn has_database_directory(&self) -> Result<bool, Error> {
        match fs::symlink_metadata(self.path.join("generation-2")) {
            Ok(_) => Ok(true),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(_) => Err(Error::Storage),
        }
    }

    pub(super) fn existing_database(&mut self) -> Result<&Path, Error> {
        let database = self.path.join("generation-2");
        let security = PrivateSecurity::current_user()?;
        self._directories
            .push(security.existing_directory(&database)?);
        if self.scope.is_some() {
            self._directories
                .push(pin_database(&database.join("mederium.db"))?);
        }
        for (name, required) in [
            ("mederium.db", true),
            ("mederium.lock", true),
            ("mederium.db-wal", false),
            ("mederium.db-shm", false),
            ("mederium.db-journal", false),
        ] {
            let result = OpenOptions::new()
                .access_mode(FILE_READ_ATTRIBUTES)
                .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
                .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
                .open(database.join(name));
            match result {
                Ok(file) => verify_file(&file)?,
                Err(error) if !required && error.kind() == io::ErrorKind::NotFound => {}
                Err(_) => return Err(Error::GateClosed),
            }
        }
        Ok(&self.path)
    }
}

pub(super) fn pin_fixed_path(base: &Path) -> Result<Vec<File>, Error> {
    let mut parts = base.components();
    let prefix = match parts.next() {
        Some(Component::Prefix(prefix))
            if matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)) =>
        {
            prefix
        }
        _ => return Err(Error::GateClosed),
    };
    if parts.next() != Some(Component::RootDir) {
        return Err(Error::GateClosed);
    }
    let mut path = PathBuf::from(prefix.as_os_str());
    path.push(Path::new(r"\"));
    // SAFETY: the UTF-16 path is NUL terminated and live for the call.
    if unsafe { GetDriveTypeW(wide(path.as_os_str()).as_ptr()) } != DRIVE_FIXED {
        return Err(Error::GateClosed);
    }
    let mut directories = vec![open_directory(&path, false)?];
    for part in parts {
        let Component::Normal(name) = part else {
            return Err(Error::GateClosed);
        };
        path.push(name);
        directories.push(open_directory(&path, false)?);
    }
    Ok(directories)
}

pub(super) fn artifact_directory(path: &Path, create: bool) -> Result<File, Error> {
    let security = PrivateSecurity::current_user()?;
    if create {
        security.directory(path, true)
    } else {
        security.existing_directory(path)
    }
}

pub(super) fn open_artifact(path: &Path) -> Result<File, Error> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .share_mode(FILE_SHARE_READ)
        .open(path)
        .map_err(|_| Error::GateClosed)?;
    verify_file(&file)?;
    Ok(file)
}

fn verify_file(file: &File) -> Result<(), Error> {
    let metadata = file.metadata().map_err(|_| Error::Storage)?;
    if !metadata.is_file() || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(Error::GateClosed);
    }
    if file_information(file)?.nNumberOfLinks != 1 {
        return Err(Error::GateClosed);
    }
    Ok(())
}

pub(super) fn file_information(file: &File) -> Result<BY_HANDLE_FILE_INFORMATION, Error> {
    let mut info = MaybeUninit::<BY_HANDLE_FILE_INFORMATION>::uninit();
    // SAFETY: Windows receives a valid file handle and output buffer.
    unsafe {
        if GetFileInformationByHandle(file.as_raw_handle(), info.as_mut_ptr()) == 0 {
            return Err(Error::Storage);
        }
        Ok(info.assume_init())
    }
}

pub(super) fn verify_scoped_admission(directory: &Path) -> Result<(), Error> {
    for name in ["budget-v1.sqlite", "budget-v1.initialized"] {
        let file = OpenOptions::new()
            .access_mode(FILE_READ_ATTRIBUTES)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
            .open(directory.join(name))
            .map_err(|_| Error::GateClosed)?;
        verify_file(&file)?;
    }
    for name in [
        "budget-v1.sqlite-wal",
        "budget-v1.sqlite-shm",
        "budget-v1.sqlite-journal",
    ] {
        verify_optional_file(&directory.join(name))?;
    }
    Ok(())
}

fn verify_optional_file(path: &Path) -> Result<(), Error> {
    match OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
        .open(path)
    {
        Ok(file) => verify_file(&file),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err(Error::GateClosed),
    }
}

pub(super) fn pin_database(path: &Path) -> Result<File, Error> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .open(path)
        .map_err(|_| Error::GateClosed)?;
    verify_file(&file)?;
    Ok(file)
}

fn wide(value: &OsStr) -> Vec<u16> {
    value.encode_wide().chain([0]).collect()
}

pub(super) fn local_app_data() -> Result<PathBuf, Error> {
    known_folder(&FOLDERID_LocalAppData)
}

pub(super) fn roaming_app_data() -> Result<PathBuf, Error> {
    known_folder(&FOLDERID_RoamingAppData)
}

fn known_folder(folder: &windows_sys::core::GUID) -> Result<PathBuf, Error> {
    // SAFETY: the shell allocates a NUL-terminated path on success. Copy it
    // before releasing that allocation with the matching COM allocator.
    unsafe {
        let mut path = null_mut();
        let result = SHGetKnownFolderPath(folder, 0, null_mut(), &mut path);
        let copy = (result >= 0 && !path.is_null()).then(|| copy_wide(path));
        CoTaskMemFree(path.cast());
        copy.map(PathBuf::from).ok_or(Error::GateClosed)
    }
}

/// The caller holds a valid, readable, NUL-terminated Windows string.
unsafe fn copy_wide(value: *const u16) -> OsString {
    let len = (0..).find(|offset| *value.add(*offset) == 0).unwrap();
    OsString::from_wide(slice::from_raw_parts(value, len))
}

fn open_directory(path: &Path, private: bool) -> Result<File, Error> {
    // Pin each path component without permitting delete/rename. Open a
    // reparse point itself so neither symlinks nor junctions get traversed.
    let file = OpenOptions::new()
        .access_mode(FILE_LIST_DIRECTORY | if private { READ_CONTROL } else { 0 })
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS)
        .open(path)
        .map_err(|_| Error::GateClosed)?;
    let metadata = file.metadata().map_err(|_| Error::Storage)?;
    if !metadata.is_dir() || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(Error::GateClosed);
    }
    Ok(file)
}

struct LocalAllocation(*mut c_void);

impl Drop for LocalAllocation {
    fn drop(&mut self) {
        // SAFETY: this allocation was returned by an API using LocalFree.
        unsafe { LocalFree(self.0) };
    }
}

struct PrivateSecurity(LocalAllocation);

impl PrivateSecurity {
    fn current_user() -> Result<Self, Error> {
        // SAFETY: OS calls write only to their supplied output locations.
        // The token buffer is pointer-aligned and kept alive while its SID is
        // converted. Windows returns both subsequent allocations via LocalAlloc.
        unsafe {
            let mut raw_token = null_mut();
            if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut raw_token) == 0 {
                return Err(Error::GateClosed);
            }
            let token = OwnedHandle::from_raw_handle(raw_token);
            let mut required = 0;
            GetTokenInformation(
                token.as_raw_handle(),
                TokenUser,
                null_mut(),
                0,
                &mut required,
            );
            if (required as usize) < size_of::<TOKEN_USER>() || required > 4096 {
                return Err(Error::GateClosed);
            }
            let mut buffer = vec![0usize; (required as usize).div_ceil(size_of::<usize>())];
            if GetTokenInformation(
                token.as_raw_handle(),
                TokenUser,
                buffer.as_mut_ptr().cast(),
                required,
                &mut required,
            ) == 0
            {
                return Err(Error::GateClosed);
            }
            let user = &*buffer.as_ptr().cast::<TOKEN_USER>();
            let mut sid_text = null_mut();
            if ConvertSidToStringSidW(user.User.Sid, &mut sid_text) == 0 {
                return Err(Error::GateClosed);
            }
            let _sid_text = LocalAllocation(sid_text.cast());
            let sid = copy_wide(sid_text);
            let sid = sid.to_str().ok_or(Error::GateClosed)?;
            let sddl = format!("O:{sid}D:P(A;OICI;FA;;;{sid})(A;OICI;FA;;;SY)");
            let mut descriptor = null_mut();
            if ConvertStringSecurityDescriptorToSecurityDescriptorW(
                wide(OsStr::new(&sddl)).as_ptr(),
                1,
                &mut descriptor,
                null_mut(),
            ) == 0
            {
                return Err(Error::GateClosed);
            }
            Ok(Self(LocalAllocation(descriptor)))
        }
    }

    fn directory(&self, path: &Path, fresh: bool) -> Result<File, Error> {
        let attributes = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: self.0 .0,
            bInheritHandle: 0,
        };
        // SAFETY: the security descriptor, attributes and path are live here.
        if unsafe { CreateDirectoryW(wide(path.as_os_str()).as_ptr(), &attributes) } == 0 {
            if io::Error::last_os_error().raw_os_error() != Some(ERROR_ALREADY_EXISTS as i32) {
                return Err(Error::Storage);
            }
            if fresh {
                return Err(Error::Conflict);
            }
        }
        self.existing_directory(path)
    }

    fn existing_directory(&self, path: &Path) -> Result<File, Error> {
        let handle = open_directory(path, true)?;
        self.verify(&handle)?;
        Ok(handle)
    }

    fn verify(&self, directory: &File) -> Result<(), Error> {
        // SAFETY: the handle is live and all pointers provided are valid output
        // locations. The ACL/SID pointers are borrowed from live descriptors.
        unsafe {
            let mut actual = null_mut();
            let mut owner = null_mut();
            let mut dacl = null_mut();
            let status = GetSecurityInfo(
                directory.as_raw_handle(),
                SE_FILE_OBJECT,
                OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
                &mut owner,
                null_mut(),
                &mut dacl,
                null_mut(),
                &mut actual,
            );
            let _actual = LocalAllocation(actual);
            if status != 0 || owner.is_null() || dacl.is_null() {
                return Err(Error::GateClosed);
            }
            let mut expected_owner = null_mut();
            let mut expected_dacl = null_mut();
            let mut present = 0;
            let mut defaulted = 0;
            let mut control = 0;
            let mut version = 0;
            if GetSecurityDescriptorOwner(self.0 .0, &mut expected_owner, &mut defaulted) == 0
                || expected_owner.is_null()
                || EqualSid(owner, expected_owner) == 0
                || GetSecurityDescriptorControl(actual, &mut control, &mut version) == 0
                || control & SE_DACL_PROTECTED == 0
                || GetSecurityDescriptorDacl(
                    self.0 .0,
                    &mut present,
                    &mut expected_dacl,
                    &mut defaulted,
                ) == 0
                || present == 0
                || expected_dacl.is_null()
                || acl_bytes(dacl) != acl_bytes(expected_dacl)
            {
                return Err(Error::GateClosed);
            }
        }
        Ok(())
    }
}

/// The ACL belongs to a valid, live OS security descriptor.
unsafe fn acl_bytes<'a>(acl: *const ACL) -> &'a [u8] {
    slice::from_raw_parts(acl.cast(), usize::from((*acl).AclSize))
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use std::{fs, process::Command};

    pub(in crate::experiment) fn make_test_junction(junction: &Path, target: &Path) {
        let status = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command",
                "$ErrorActionPreference = 'Stop'; New-Item -ItemType Junction -Path $env:MEDERIUM_TEST_JUNCTION -Target $env:MEDERIUM_TEST_TARGET | Out-Null"])
            .env("MEDERIUM_TEST_JUNCTION", junction)
            .env("MEDERIUM_TEST_TARGET", target)
            .status().unwrap();
        assert!(status.success());
    }

    #[test]
    fn rejects_junctions_and_unprotected_directories_before_use() {
        let experiment = Uuid::new_v4();
        let original = Trial::create(experiment, Uuid::new_v4()).unwrap();
        let trials = original.path.parent().unwrap();
        let target = original.path.join("sentinel");
        fs::create_dir(&target).unwrap();
        let sentinel = target.join("sentinel.txt");
        fs::write(&sentinel, b"unchanged").unwrap();

        let junction_id = Uuid::new_v4();
        let junction = trials.join(junction_id.to_string());
        make_test_junction(&junction, &target);
        assert!(matches!(
            open_directory(&junction, true),
            Err(Error::GateClosed)
        ));
        assert!(matches!(
            Trial::create(experiment, junction_id),
            Err(Error::Conflict)
        ));

        let inherited = original.path.join("inherited");
        fs::create_dir(&inherited).unwrap();
        assert!(matches!(
            PrivateSecurity::current_user()
                .unwrap()
                .directory(&inherited, false),
            Err(Error::GateClosed)
        ));
        assert_eq!(fs::read(&sentinel).unwrap(), b"unchanged");

        // Remove only the exact junction this test just made, then its own sentinels.
        fs::remove_dir(junction).unwrap();
        fs::remove_dir(inherited).unwrap();
        fs::remove_file(sentinel).unwrap();
        fs::remove_dir(target).unwrap();
    }
}
