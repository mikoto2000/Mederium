"""Write and verify the fixed garden test result on a Windows local drive."""
import argparse
import ctypes
import os
from pathlib import Path
import subprocess
import sys

from scripts.evaluation.synthetic_root import checked_root
from scripts.experiment_harness.core import HarnessError, canonical, read_json
from scripts.experiment_harness.file_pin import pin_file


RESULT = "result.json"
PENDING = "result.pending"
MAX_BYTES = 4096
REPOSITORY = Path(__file__).resolve().parents[2]


def _counts(data):
    if not 0 < len(data) <= MAX_BYTES:
        raise HarnessError("GardenResultInvalid")
    try:
        result = read_json(data)
    except (ValueError, RecursionError):
        raise HarnessError("GardenResultInvalid") from None
    if (not isinstance(result, dict)
            or set(result) != {"formatVersion", "fixture", "producer", "turns", "completion"}
            or type(result["formatVersion"]) is not int or result["formatVersion"] != 1
            or not isinstance(result["fixture"], dict)
            or result["fixture"] != {"name": "庭", "version": 1}
            or type(result["fixture"]["version"]) is not int
            or result["producer"] != {"name": "mederium_engine::resource_turn::Turn", "version": "0.1.0"}
            or result["completion"] != {"state": "completed", "reason": "FixedTurnLimitReached"}):
        raise HarnessError("GardenResultInvalid")

    turns = result["turns"]
    expected = (
        ("spoken", "芽が出ました。", "花壇に水をやる"),
        ("silent", None, "花壇のそばで休む"),
    )
    if not isinstance(turns, list) or len(turns) != len(expected):
        raise HarnessError("GardenResultInvalid")
    for number, (turn, expected_values) in enumerate(zip(turns, expected), 1):
        if (not isinstance(turn, dict) or set(turn) != {"number", "outcome", "speech", "activity"}
                or type(turn["number"]) is not int or turn["number"] != number
                or (turn["outcome"], turn["speech"], turn["activity"]) != expected_values):
            raise HarnessError("GardenResultInvalid")
    return {"normal": len(turns),
            "spoken": sum(turn["outcome"] == "spoken" for turn in turns),
            "silent": sum(turn["outcome"] == "silent" for turn in turns)}


def _produce():
    command = ["cargo", "+1.99.1", "test", "--offline", "--locked", "-p", "mederium-engine",
               "--test", "resource_turn", "fixed_synthetic_two_turns_report", "--", "--exact"]
    env = os.environ | {"MEDERIUM_GARDEN_RESULT_PIPE": "1", "RUSTUP_AUTO_INSTALL": "0"}
    # Pass the write end as a standard handle so Cargo can forward it. Cargo's
    # stdout/stderr remain diagnostics and are never interpreted as evidence.
    reader, writer = os.pipe()
    with os.fdopen(reader, "rb") as source:
        with os.fdopen(writer, "wb") as sink:
            try:
                process = subprocess.run(command, cwd=REPOSITORY, stdin=sink, stdout=sys.stderr,
                                         env=env, timeout=120)
            except (OSError, subprocess.TimeoutExpired):
                raise HarnessError("GardenProducerFailed") from None
            if process.returncode != 0:
                raise HarnessError("GardenProducerFailed")
        return source.read(MAX_BYTES + 1)


def _publish(directory, payload):
    from ctypes import wintypes

    kernel = ctypes.WinDLL("kernel32", use_last_error=True)
    create = kernel.CreateFileW
    create.argtypes = (wintypes.LPCWSTR, wintypes.DWORD, wintypes.DWORD, wintypes.LPVOID,
                       wintypes.DWORD, wintypes.DWORD, wintypes.HANDLE)
    create.restype = wintypes.HANDLE
    close = kernel.CloseHandle
    close.argtypes = (wintypes.HANDLE,)
    close.restype = wintypes.BOOL
    write = kernel.WriteFile
    write.argtypes = (wintypes.HANDLE, ctypes.c_char_p, wintypes.DWORD,
                      ctypes.POINTER(wintypes.DWORD), wintypes.LPVOID)
    write.restype = wintypes.BOOL
    flush = kernel.FlushFileBuffers
    flush.argtypes = (wintypes.HANDLE,)
    flush.restype = wintypes.BOOL
    set_info = kernel.SetFileInformationByHandle
    set_info.argtypes = (wintypes.HANDLE, ctypes.c_int, wintypes.LPVOID, wintypes.DWORD)
    set_info.restype = wintypes.BOOL

    target = str(directory / RESULT).encode("utf-16-le")

    class Rename(ctypes.Structure):
        _fields_ = (("flags", wintypes.DWORD), ("root", wintypes.HANDLE),
                    ("length", wintypes.DWORD), ("name", wintypes.WCHAR * (len(target) // 2 + 1)))

    rename = Rename(length=len(target))  # ReplaceIfExists is false.
    ctypes.memmove(ctypes.addressof(rename) + Rename.name.offset, target, len(target))
    # CREATE_NEW and exclusive sharing protect the same file through publish.
    access = 0x40000000 | 0x00010000  # GENERIC_WRITE | DELETE
    flags = 0x00200000 | 0x80  # OPEN_REPARSE_POINT | NORMAL
    handle = create(str(directory / PENDING), access, 0, None, 1, flags, None)
    if handle == ctypes.c_void_p(-1).value:
        raise ctypes.WinError(ctypes.get_last_error())
    try:
        written = wintypes.DWORD()
        if not write(handle, payload, len(payload), ctypes.byref(written), None):
            raise ctypes.WinError(ctypes.get_last_error())
        if written.value != len(payload):
            raise OSError("Incomplete garden result write")
        # FileRenameInfo publishes the held file under its final name.
        if not flush(handle) or not set_info(handle, 3, ctypes.byref(rename), ctypes.sizeof(rename)):
            raise ctypes.WinError(ctypes.get_last_error())
    finally:
        close(handle)


def write_result(raw):
    with checked_root(raw, empty=True) as (directory, _):
        data = _produce()
        _counts(data)
        if next(directory.iterdir(), None) is not None:
            raise HarnessError("StorageRootNotEmpty")
        _publish(directory, data)
    return {"state": "Published", "file": RESULT}


def read_result(raw):
    with checked_root(raw, empty=False) as (directory, _):
        if [path.name for path in directory.iterdir()] != [RESULT]:
            raise HarnessError("GardenResultUnavailable")
        with pin_file(directory / RESULT) as stream:
            if os.fstat(stream.fileno()).st_nlink != 1:
                raise HarnessError("GardenResultInvalid")
            return _counts(stream.read(MAX_BYTES + 1))


def main():
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    parser.add_argument("operation", choices=("write", "read"))
    parser.add_argument("--storage-root", required=True)
    args = parser.parse_args()
    try:
        result = write_result(args.storage_root) if args.operation == "write" else read_result(args.storage_root)
    except (HarnessError, OSError) as error:
        sys.stdout.buffer.write(canonical({"error": getattr(error, "code", "GardenResultIO")}) + b"\n")
        return 3
    sys.stdout.buffer.write(canonical(result) + b"\n")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
