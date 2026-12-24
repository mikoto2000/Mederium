//! Windows storage for the fixed garden test.
use std::{
    ffi::{OsStr, OsString},
    fs::{self, File, OpenOptions},
    io::{self, Write},
    os::windows::{
        ffi::{OsStrExt, OsStringExt},
        fs::{MetadataExt, OpenOptionsExt},
        io::AsRawHandle,
    },
    path::{Component, Path, PathBuf, Prefix},
    ptr::null_mut,
};
use windows_sys::{
    core::GUID,
    Win32::{
        Foundation::{GENERIC_WRITE, HANDLE},
        Storage::FileSystem::{
            FileRenameInfo, GetDriveTypeW, SetFileInformationByHandle, DELETE,
            FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
            FILE_READ_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE,
        },
        System::Com::CoTaskMemFree,
        UI::Shell::{
            FOLDERID_LocalAppData, FOLDERID_RoamingAppData, SHGetKnownFolderPath,
            KF_FLAG_DONT_VERIFY,
        },
    },
};

const PROTECTED: [&str; 5] = [
    "dev.mederium.experiment",
    "dev.mederium.desktop",
    "dev.mederium.development",
    "dev.mederium.simulation",
    "dev.mederium.memory-inspector",
];

fn denied() -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        "unsafe garden output directory",
    )
}

fn wide(text: &OsStr) -> Vec<u16> {
    text.encode_wide().chain([0]).collect()
}

fn known(folder: &GUID) -> io::Result<PathBuf> {
    let mut raw = null_mut();
    // Copy the NUL-terminated shell allocation before freeing it.
    unsafe {
        let status = SHGetKnownFolderPath(folder, KF_FLAG_DONT_VERIFY as u32, null_mut(), &mut raw);
        let result = if status >= 0 && !raw.is_null() {
            let length = (0..).find(|n| *raw.add(*n) == 0).unwrap();
            Ok(PathBuf::from(OsString::from_wide(
                std::slice::from_raw_parts(raw, length),
            )))
        } else {
            Err(denied())
        };
        CoTaskMemFree(raw.cast());
        result
    }
}

fn pinned(path: &Path) -> io::Result<Vec<File>> {
    let mut components = path.components();
    let Some(Component::Prefix(prefix)) = components.next() else {
        return Err(denied());
    };
    let Prefix::Disk(drive) = prefix.kind() else {
        return Err(denied());
    };
    if components.next() != Some(Component::RootDir)
        || !components.all(|component| matches!(component, Component::Normal(_)))
    {
        return Err(denied());
    }
    let root = [u16::from(drive), b':' as u16, b'\\' as u16, 0];
    // Reject mapped and non-fixed drives before inspecting any descendants.
    if unsafe { GetDriveTypeW(root.as_ptr()) } != 3 {
        return Err(denied());
    }
    let parents: Vec<_> = path.ancestors().filter(|part| part.is_absolute()).collect();
    let mut pins = Vec::new();
    for part in parents.into_iter().rev() {
        let handle = OpenOptions::new()
            .access_mode(FILE_READ_ATTRIBUTES)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS)
            .open(part)?;
        let metadata = handle.metadata()?;
        if !metadata.is_dir() || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(denied());
        }
        pins.push(handle);
    }
    let canonical = path.canonicalize()?;
    let actual = canonical
        .to_str()
        .and_then(|text| text.strip_prefix(r"\\?\"));
    if actual.is_none() || actual != path.to_str() {
        return Err(denied());
    }
    Ok(pins)
}

fn exclude_protected(temporary: &Path, base: &Path) -> io::Result<()> {
    let selected = PathBuf::from(temporary.to_string_lossy().to_lowercase());
    for app in PROTECTED {
        let protected = base.join(app);
        let folded = PathBuf::from(protected.to_string_lossy().to_lowercase());
        if selected.starts_with(&folded) || folded.starts_with(&selected) {
            return Err(denied());
        }
        match fs::symlink_metadata(protected) {
            Ok(metadata) if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 => {
                return Err(denied());
            }
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
    }
    Ok(())
}

fn temporary_parent() -> io::Result<(PathBuf, Vec<File>)> {
    let local = known(&FOLDERID_LocalAppData)?;
    let roaming = known(&FOLDERID_RoamingAppData)?;
    let temporary = local.join("Temp");
    let mut pins = pinned(&temporary)?;
    pins.extend(pinned(&roaming)?);
    exclude_protected(&temporary, &local)?;
    exclude_protected(&temporary, &roaming)?;
    for ancestor in temporary.ancestors().filter(|part| part.is_absolute()) {
        match fs::symlink_metadata(ancestor.join(".mederium-evaluation-root.json")) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            _ => return Err(denied()),
        }
    }
    Ok((temporary, pins))
}

pub(super) fn save(payload: &[u8]) -> io::Result<()> {
    let (temporary, _parent_pins) = temporary_parent()?;
    // Leave the new folder for independent inspection, including on a failed write.
    let directory = tempfile::Builder::new()
        .prefix("med230-")
        .tempdir_in(temporary)?
        .keep();
    let _result_pins = pinned(&directory)?;
    if directory.as_os_str().encode_wide().count() > 88 || directory.read_dir()?.next().is_some() {
        return Err(denied());
    }
    println!("固定合成結果の保存先={}", directory.display());
    publish(&directory, payload)
}

fn publish(directory: &Path, payload: &[u8]) -> io::Result<()> {
    let mut pending = OpenOptions::new()
        .write(true)
        .create_new(true)
        .access_mode(GENERIC_WRITE | DELETE)
        .share_mode(0)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(directory.join("result.pending"))?;
    pending.write_all(payload)?;
    pending.sync_all()?;

    // FILE_RENAME_INFO with an absolute UTF-16 path and ReplaceIfExists = false.
    #[repr(C)]
    struct Rename {
        flags: u32,
        root: HANDLE,
        length: u32,
        name: [u16; 128],
    }
    let mut rename = Rename {
        flags: 0,
        root: null_mut(),
        length: 0,
        name: [0; 128],
    };
    let name = wide(directory.join("result.json").as_os_str());
    let Some(destination) = rename.name.get_mut(..name.len()) else {
        return Err(denied());
    };
    destination.copy_from_slice(&name);
    rename.length = ((name.len() - 1) * 2) as u32;
    // Rename the same exclusively-held file without replacing a destination.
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
    Ok(())
}

#[test]
fn garden_publication_refuses_existing_output_and_incomplete_stage() {
    let temporary: PathBuf = std::env::temp_dir().components().collect();
    let _temporary_pins = pinned(&temporary).unwrap();
    let scratch = tempfile::tempdir_in(temporary).unwrap();
    let successful = scratch.path().join("successful");
    let failed = scratch.path().join("failed");
    let collision = scratch.path().join("collision");
    for path in [&successful, &failed, &collision] {
        fs::create_dir(path).unwrap();
    }

    let (first, second) = super::garden_fixture();
    let payload = super::garden_result_bytes(&first, &second);
    publish(&successful, &payload).unwrap();
    let successful_result = successful.join("result.json");
    let original = fs::read(&successful_result).unwrap();
    assert_eq!(original, payload);

    let pending = failed.join("result.pending");
    fs::write(&pending, b"untouched pending").unwrap();
    assert_eq!(
        publish(&failed, &payload).unwrap_err().kind(),
        io::ErrorKind::AlreadyExists
    );
    assert_eq!(
        fs::read(failed.join("result.json")).unwrap_err().kind(),
        io::ErrorKind::NotFound
    );
    assert_eq!(fs::read(&pending).unwrap(), b"untouched pending");
    assert_eq!(fs::read(&successful_result).unwrap(), original);
    assert_eq!(successful.read_dir().unwrap().count(), 1);

    let existing = collision.join("result.json");
    fs::write(&existing, b"untouched result").unwrap();
    assert!(publish(&collision, &payload).is_err());
    assert_eq!(fs::read(&existing).unwrap(), b"untouched result");
    assert_eq!(fs::read(collision.join("result.pending")).unwrap(), payload);
}
