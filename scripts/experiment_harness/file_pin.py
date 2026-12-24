"""Windows file pins for managed evaluation and read-only evidence."""

import ctypes
import os
import sqlite3
import stat
from contextlib import ExitStack, closing, contextmanager
from pathlib import Path


@contextmanager
def _windows_path(path, *, directory=False, share_write=False):
    """Pin a path from the drive down without following reparse points."""
    from ctypes import wintypes

    kernel = ctypes.WinDLL("kernel32", use_last_error=True)
    drive_type = kernel.GetDriveTypeW
    drive_type.argtypes = (wintypes.LPCWSTR,)
    drive_type.restype = wintypes.UINT
    if drive_type(path.anchor) != 3:  # DRIVE_FIXED
        raise OSError("Expected a local drive")
    create = kernel.CreateFileW
    create.argtypes = (wintypes.LPCWSTR, wintypes.DWORD, wintypes.DWORD, wintypes.LPVOID,
                       wintypes.DWORD, wintypes.DWORD, wintypes.HANDLE)
    create.restype = wintypes.HANDLE
    close = kernel.CloseHandle
    close.argtypes = (wintypes.HANDLE,)
    close.restype = wintypes.BOOL

    def open_handle(name, access, share, flags):
        handle = create(str(name), access, share, None, 3, flags | 0x00200000, None)
        if handle == ctypes.c_void_p(-1).value:
            raise ctypes.WinError(ctypes.get_last_error())
        return handle

    def open_directory(parent):
        handle = open_handle(parent, 0x80, 3, 0x02000000)
        stack.callback(close, handle)
        info = parent.lstat()
        if not stat.S_ISDIR(info.st_mode) or info.st_file_attributes & 0x400:
            raise OSError("Expected a plain directory")
        return handle

    with ExitStack() as stack:
        for parent in reversed(path.parents):
            open_directory(parent)
        if directory:
            yield open_directory(path)
        else:
            yield open_handle(path, 0x80000000, 3 if share_write else 1, 0)


@contextmanager
def pin_directory(path):
    if os.name != "nt":
        raise OSError("Expected Windows")
    with _windows_path(path, directory=True) as handle:
        yield handle


def directory_identity(handle):
    from ctypes import wintypes

    # BY_HANDLE_FILE_INFORMATION, with FILETIME represented as two DWORDs.
    info = (wintypes.DWORD * 13)()
    get_info = ctypes.WinDLL("kernel32", use_last_error=True).GetFileInformationByHandle
    get_info.argtypes = (wintypes.HANDLE, ctypes.POINTER(type(info)))
    get_info.restype = wintypes.BOOL
    if not get_info(handle, ctypes.byref(info)):
        raise ctypes.WinError(ctypes.get_last_error())
    return f"{info[7]:08x}:{info[11]:08x}{info[12]:08x}"


@contextmanager
def pin_file(path, *, share_write=False):
    """Open a plain local file and pin its Windows path against replacement."""
    path = Path(path)
    if not path.is_absolute() or ".." in path.parts:
        raise OSError("Expected an absolute path")
    if os.name != "nt":
        with path.open("rb") as stream:
            yield stream
        return

    import msvcrt
    from ctypes import wintypes

    with _windows_path(path, share_write=share_write) as handle:
        try:
            fd = msvcrt.open_osfhandle(handle, os.O_RDONLY | os.O_BINARY)
        except OSError:
            close = ctypes.WinDLL("kernel32").CloseHandle
            close.argtypes = (wintypes.HANDLE,)
            close(handle)
            raise
        with os.fdopen(fd, "rb", buffering=0) as stream:
            info = os.fstat(stream.fileno())
            if not stat.S_ISREG(info.st_mode) or info.st_file_attributes & 0x400:
                raise OSError("Expected a plain file")
            yield stream


def require_settled(path):
    """Refuse SQLite files that have sidecars requiring a lock or recovery."""
    from .core import HarnessError

    for sibling in sqlite_sidecars(path):
        if os.path.lexists(sibling):
            raise HarnessError("SourceJournalUnsettled")


def sqlite_sidecars(path):
    return tuple(Path(str(path) + suffix) for suffix in ("-wal", "-shm", "-journal"))


def readonly_database(path):
    """Read the main file only, with no recovery or WAL index writes."""
    require_settled(path)
    return closing(sqlite3.connect(path.as_uri() + "?mode=ro&immutable=1", uri=True))


@contextmanager
def sqlite_rollback_guard(stream):
    """Keep the Win32 SQLite pager out of EXCLUSIVE during reader admission."""
    from .core import HarnessError

    if os.name != "nt":
        raise HarnessError("UnsupportedPlatform")

    import msvcrt
    from ctypes import wintypes

    class Overlapped(ctypes.Structure):
        _fields_ = (("internal", ctypes.c_size_t), ("internal_high", ctypes.c_size_t),
                    ("offset", wintypes.DWORD), ("offset_high", wintypes.DWORD),
                    ("event", wintypes.HANDLE))

    kernel = ctypes.WinDLL("kernel32", use_last_error=True)
    lock = kernel.LockFileEx
    lock.argtypes = (wintypes.HANDLE, wintypes.DWORD, wintypes.DWORD, wintypes.DWORD,
                     wintypes.DWORD, ctypes.POINTER(Overlapped))
    lock.restype = wintypes.BOOL
    unlock = kernel.UnlockFileEx
    unlock.argtypes = (wintypes.HANDLE, wintypes.DWORD, wintypes.DWORD,
                       wintypes.DWORD, ctypes.POINTER(Overlapped))
    unlock.restype = wintypes.BOOL
    file_handle = msvcrt.get_osfhandle(stream.fileno())
    # SHARED_FIRST in SQLite's Win32 VFS (os_win.c). A shared lock
    # on it allows SQLite readers and RESERVED writers, but overlaps
    # the exclusive byte range required to enter WAL from rollback mode.
    region = Overlapped(offset=0x40000002)
    if not lock(file_handle, 1, 0, 1, 0, ctypes.byref(region)):  # FAIL_IMMEDIATELY
        error = ctypes.get_last_error()
        if error == 33:  # ERROR_LOCK_VIOLATION
            raise HarnessError("SourceJournalUnsettled")
        raise ctypes.WinError(error)
    try:
        yield
    finally:
        if not unlock(file_handle, 0, 1, 0, ctypes.byref(region)):
            raise ctypes.WinError(ctypes.get_last_error())
