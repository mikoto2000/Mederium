"""Windows file pins for managed evaluation and read-only evidence."""

import ctypes
import os
import sqlite3
import stat
from contextlib import ExitStack, closing, contextmanager
from pathlib import Path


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

    with ExitStack() as stack:
        # Open ancestors from the drive down, sharing everything except delete.
        for parent in reversed(path.parents):
            stack.callback(close, open_handle(parent, 0x80, 3, 0x02000000))
            info = parent.lstat()
            if not stat.S_ISDIR(info.st_mode) or info.st_file_attributes & 0x400:
                raise OSError("Expected a plain directory")
        handle = open_handle(path, 0x80000000, 3 if share_write else 1, 0)
        try:
            fd = msvcrt.open_osfhandle(handle, os.O_RDONLY | os.O_BINARY)
        except OSError:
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
