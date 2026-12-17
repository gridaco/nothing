# N4 runtime selector

This package selects the N4 editor runtime for Apple Silicon macOS, Linux
x64 with glibc, and Windows x64. Install it with the matching N4 editor SDK.
The selector pins each optional native package to the same version.

The Windows runtime requires Direct3D 12 and the Microsoft Visual C++ v14 x64
Redistributable on a supported x64 edition of Windows 10 or 11.

Import `resolveRuntime` from `libnothing`. Pass the returned absolute
`executable` path to the editor SDK's Main binding. The selector throws if the
platform or runtime is unavailable.

The same runtime directory contains the `n4` CLI (`n4.exe` on Windows).

[N4 source and host contract](https://github.com/gridaco/nothing/tree/main/n4)

[Runtime redistribution and corresponding source](https://github.com/gridaco/nothing/blob/main/n4/docs/runtime-redistribution.md)
