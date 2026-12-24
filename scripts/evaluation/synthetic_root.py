"""Read-only Windows storage checks for the synthetic preview."""
import ctypes
import stat
import uuid
from contextlib import ExitStack, contextmanager
from pathlib import Path

from scripts.experiment_harness.core import HarnessError
from scripts.experiment_harness.file_pin import directory_identity, pin_directory
from scripts.experiment_harness.storage_root import ROOT_RECORD, root_argument

# Match the application namespaces guarded by Native storage_root.rs.
PROTECTED_APPS = ("dev.mederium.experiment", "dev.mederium.desktop", "dev.mederium.development",
                  "dev.mederium.simulation", "dev.mederium.memory-inspector")
APP_DATA_FOLDERS = ("f1b32785-6fba-4fcf-9d55-7b8e7f157091",  # LocalAppData
                    "3eb685db-65f9-4cf6-a03a-e3ef65729f3d")  # RoamingAppData


def _app_data_paths():
    from ctypes import wintypes

    guid = ctypes.c_uint32 * 4
    known_folder = ctypes.WinDLL("shell32").SHGetKnownFolderPath
    known_folder.argtypes = (ctypes.POINTER(guid), wintypes.DWORD,
                             wintypes.HANDLE, ctypes.POINTER(ctypes.c_void_p))
    known_folder.restype = ctypes.c_long
    release = ctypes.WinDLL("ole32").CoTaskMemFree
    release.argtypes = (ctypes.c_void_p,)
    release.restype = None
    for folder_id in APP_DATA_FOLDERS:
        folder = guid.from_buffer_copy(uuid.UUID(folder_id).bytes_le)
        pointer = ctypes.c_void_p()
        try:
            # KF_FLAG_DONT_VERIFY resolves the configured path without checking a remote target.
            if known_folder(ctypes.byref(folder), 0x4000, None, ctypes.byref(pointer)) < 0 or not pointer:
                raise HarnessError("StorageProtectionUnavailable")
            yield Path(ctypes.wstring_at(pointer))
        finally:
            release(pointer)


def _check_protected(path):
    try:
        for base in _app_data_paths():
            if base.drive[1:] != ":" or not base.is_absolute() or ".." in base.parts:
                raise HarnessError("StorageProtectionUnavailable")
            # Pin first and fail closed for redirected folders. Never resolve a reparse target.
            with pin_directory(base):
                canonical = base.resolve(strict=True)
                for name in PROTECTED_APPS:
                    protected = canonical / name
                    if path.is_relative_to(protected) or protected.is_relative_to(path):
                        raise HarnessError("StorageRootProtected")
                    try:
                        attributes = protected.lstat().st_file_attributes
                    except FileNotFoundError:
                        continue
                    if attributes & stat.FILE_ATTRIBUTE_REPARSE_POINT:
                        raise HarnessError("StorageProtectionUnavailable")
    except OSError:
        raise HarnessError("StorageProtectionUnavailable") from None


@contextmanager
def checked_root(raw, *, empty):
    try:
        path = root_argument(raw)
    except ValueError:
        raise HarnessError("StorageRootInvalid") from None
    if str(path) != raw.replace("/", "\\") or ".." in path.parts:
        raise HarnessError("StorageRootInvalid")
    _check_protected(path)
    with ExitStack() as pins:
        try:
            handle = pins.enter_context(pin_directory(path))
            if str(path) != str(path.resolve(strict=True)):
                raise HarnessError("StorageRootInvalid")
            for parent in path.parents:
                try:
                    (parent / ROOT_RECORD).lstat()
                except FileNotFoundError:
                    continue
                raise HarnessError("StorageRootNested")
            if empty and next(path.iterdir(), None) is not None:
                raise HarnessError("StorageRootNotEmpty")
            identity = directory_identity(handle)
        except (OSError, ValueError):
            raise HarnessError("StorageRootUnavailable") from None
        yield path, identity


def inspect_empty_root(raw):
    with checked_root(raw, empty=True) as result:
        return result
