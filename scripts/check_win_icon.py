#!/usr/bin/env python3
"""Verify that a Windows PE executable embeds RT_GROUP_ICON and RT_ICON resources.

Usage:
    python scripts/check_win_icon.py target/release/openqb.exe
"""

from __future__ import annotations

import argparse
import ctypes
from ctypes import wintypes
import sys
from pathlib import Path

RT_ICON = 3
RT_GROUP_ICON = 14
LOAD_LIBRARY_AS_DATAFILE = 0x00000002
LOAD_LIBRARY_AS_IMAGE_RESOURCE = 0x00000020


def verify_win_pe_icon(exe_path: Path) -> tuple[int, int, int]:
    if not exe_path.is_file():
        raise FileNotFoundError(f"Executable not found: {exe_path}")
    if sys.platform != "win32":
        raise RuntimeError("Windows icon resource verification requires Windows (win32)")

    kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
    shell32 = ctypes.WinDLL("shell32", use_last_error=True)

    enum_proc = ctypes.WINFUNCTYPE(
        wintypes.BOOL,
        wintypes.HMODULE,
        wintypes.LPCVOID,
        wintypes.LPCVOID,
        wintypes.LPARAM,
    )

    kernel32.LoadLibraryExW.argtypes = [wintypes.LPCWSTR, wintypes.HANDLE, wintypes.DWORD]
    kernel32.LoadLibraryExW.restype = wintypes.HMODULE
    kernel32.FreeLibrary.argtypes = [wintypes.HMODULE]
    kernel32.FreeLibrary.restype = wintypes.BOOL
    kernel32.EnumResourceNamesW.argtypes = [
        wintypes.HMODULE,
        wintypes.LPCVOID,
        enum_proc,
        wintypes.LPARAM,
    ]
    kernel32.EnumResourceNamesW.restype = wintypes.BOOL
    shell32.ExtractIconExW.argtypes = [
        wintypes.LPCWSTR,
        ctypes.c_int,
        ctypes.POINTER(wintypes.HICON),
        ctypes.POINTER(wintypes.HICON),
        wintypes.UINT,
    ]
    shell32.ExtractIconExW.restype = wintypes.UINT

    handle = kernel32.LoadLibraryExW(
        str(exe_path.resolve()),
        None,
        LOAD_LIBRARY_AS_DATAFILE | LOAD_LIBRARY_AS_IMAGE_RESOURCE,
    )
    if not handle:
        err = ctypes.get_last_error()
        raise OSError(err, f"LoadLibraryExW failed for {exe_path}")

    group_count = 0
    icon_count = 0

    try:
        @enum_proc
        def on_group(_hmod, _rtype, _rname, _lparam):
            nonlocal group_count
            group_count += 1
            return True

        @enum_proc
        def on_icon(_hmod, _rtype, _rname, _lparam):
            nonlocal icon_count
            icon_count += 1
            return True

        kernel32.EnumResourceNamesW(handle, ctypes.c_void_p(RT_GROUP_ICON), on_group, 0)
        kernel32.EnumResourceNamesW(handle, ctypes.c_void_p(RT_ICON), on_icon, 0)
    finally:
        kernel32.FreeLibrary(handle)

    shell_count = shell32.ExtractIconExW(str(exe_path.resolve()), -1, None, None, 0)
    if group_count < 1 or icon_count < 1 or shell_count < 1:
        raise RuntimeError(
            f"{exe_path} missing embedded icon resources: "
            f"RT_GROUP_ICON={group_count}, RT_ICON={icon_count}, ExtractIconExW={shell_count}"
        )
    return group_count, icon_count, int(shell_count)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Verify embedded Windows icon resources in PE executable.")
    parser.add_argument("exe", type=Path, help="Path to openqb.exe")
    args = parser.parse_args(argv)
    groups, icons, shell_count = verify_win_pe_icon(args.exe)
    print(
        f"Verified Windows icon resources in {args.exe}: "
        f"RT_GROUP_ICON={groups}, RT_ICON={icons}, ExtractIconExW={shell_count}"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
