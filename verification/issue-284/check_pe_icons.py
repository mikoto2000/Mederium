"""Compare Windows PE icon group 32512 with the original ICO without running the EXE."""

import argparse
import ctypes
import hashlib
from pathlib import Path
import struct

ICON_HEADER = struct.Struct("<HHH")
ICO_ENTRY = struct.Struct("<BBBBHHII")
GROUP_ENTRY = struct.Struct("<BBBBHHIH")
RT_ICON = 3
RT_GROUP_ICON = 14
APPLICATION_ICON = 32512
LOAD_LIBRARY_AS_DATAFILE = 0x02
LOAD_LIBRARY_AS_IMAGE_RESOURCE = 0x20


def bind(dll, name, argtypes, restype):
    function = getattr(dll, name)
    function.argtypes = argtypes
    function.restype = restype
    return function


def required(value):
    if not value:
        raise ctypes.WinError(ctypes.get_last_error())
    return value


def read_pe_icons(executable):
    dll = ctypes.WinDLL("kernel32", use_last_error=True)
    ptr, uint = ctypes.c_void_p, ctypes.c_uint
    load_library = bind(dll, "LoadLibraryExW", [ctypes.c_wchar_p, ptr, uint], ptr)
    free_library = bind(dll, "FreeLibrary", [ptr], ctypes.c_int)
    find_resource = bind(dll, "FindResourceW", [ptr, ptr, ptr], ptr)
    sizeof_resource = bind(dll, "SizeofResource", [ptr, ptr], uint)
    load_resource = bind(dll, "LoadResource", [ptr, ptr], ptr)
    lock_resource = bind(dll, "LockResource", [ptr], ptr)

    module = required(load_library(str(executable.resolve(strict=True)), None,
                                   LOAD_LIBRARY_AS_DATAFILE | LOAD_LIBRARY_AS_IMAGE_RESOURCE))

    def resource(kind, ordinal):
        location = required(find_resource(module, ordinal, kind))
        length = required(sizeof_resource(module, location))
        loaded = required(load_resource(module, location))
        return ctypes.string_at(required(lock_resource(loaded)), length)

    try:
        group = resource(RT_GROUP_ICON, APPLICATION_ICON)
        icons = []
        for fields in read_directory(group, GROUP_ENTRY):
            *directory, ordinal = fields
            icons.append((directory, resource(RT_ICON, ordinal)))
        return icons
    finally:
        required(free_library(module))


def read_directory(data, entry):
    reserved, kind, count = ICON_HEADER.unpack_from(data)
    if reserved != 0 or kind != 1 or count == 0:
        raise ValueError("Invalid icon directory")
    return [entry.unpack_from(data, ICON_HEADER.size + index * entry.size) for index in range(count)]


def read_ico(path):
    data = path.read_bytes()
    icons = []
    for fields in read_directory(data, ICO_ENTRY):
        *directory, length, offset = fields
        payload = data[offset:offset + length]
        if len(payload) != length:
            raise ValueError("Truncated ICO image")
        # The Windows resource compiler writes one color plane for PNG entries
        # that use zero in the ICO directory. Require the other fields and the
        # complete PNG payload to match.
        if directory[4] == 0 and payload.startswith(b"\x89PNG\r\n\x1a\n"):
            directory[4] = 1
        icons.append(([*directory, length], payload))
    return icons


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("ico", type=Path)
    parser.add_argument("executables", type=Path, nargs="+")
    args = parser.parse_args()
    original = read_ico(args.ico)
    for executable in args.executables:
        with executable.open("rb") as stream:
            digest = hashlib.file_digest(stream, "sha256").hexdigest()
        print(f"{executable} | SHA-256 {digest}")
        embedded = read_pe_icons(executable)
        if embedded != original:
            parser.exit(1, f"PE group {APPLICATION_ICON} does not match {args.ico}\n")
        for directory, payload in embedded:
            width, height = (value or 256 for value in directory[:2])
            digest = hashlib.sha256(payload).hexdigest()
            print(f"  {width:3} x {height:3} | {len(payload):6} bytes | {digest}")
        print(f"  PE group {APPLICATION_ICON}: {len(embedded)} images match the ICO byte-for-byte")


if __name__ == "__main__":
    main()
