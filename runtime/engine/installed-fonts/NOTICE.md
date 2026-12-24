# Third-party notices

## Skia

This crate has to give the answers that Skia gives. The steps towards them, the
scales for weights and the head of a font file that is put together from its
tables are modified and translated to Rust from these files of
[Skia `m158.4`](https://github.com/rust-skia/skia/tree/m158.4), as the
`skia-bindings` crate 0.158.0 packages it:

| Here | Files of Skia |
| --- | --- |
| [`src/core_text.rs`](src/core_text.rs), [`calls.rs`](src/core_text/calls.rs) and [`sfnt.rs`](src/core_text/sfnt.rs) | [`src/ports/SkFontMgr_mac_ct.cpp`](https://github.com/rust-skia/skia/blob/m158.4/src/ports/SkFontMgr_mac_ct.cpp), [`src/ports/SkTypeface_mac_ct.cpp`](https://github.com/rust-skia/skia/blob/m158.4/src/ports/SkTypeface_mac_ct.cpp), [`src/utils/mac/SkCTFont.cpp`](https://github.com/rust-skia/skia/blob/m158.4/src/utils/mac/SkCTFont.cpp) |
| [`src/fontconfig.rs`](src/fontconfig.rs) and [`calls.rs`](src/fontconfig/calls.rs) | [`src/ports/SkFontMgr_fontconfig.cpp`](https://github.com/rust-skia/skia/blob/m158.4/src/ports/SkFontMgr_fontconfig.cpp) |
| [`src/direct_write.rs`](src/direct_write.rs) and [`text.rs`](src/direct_write/text.rs) | [`src/ports/SkFontMgr_win_dw.cpp`](https://github.com/rust-skia/skia/blob/m158.4/src/ports/SkFontMgr_win_dw.cpp), [`src/ports/SkTypeface_win_dw.cpp`](https://github.com/rust-skia/skia/blob/m158.4/src/ports/SkTypeface_win_dw.cpp), [`src/utils/win/SkDWrite.cpp`](https://github.com/rust-skia/skia/blob/m158.4/src/utils/win/SkDWrite.cpp) |

The upstream license is
[`LICENSE`](https://github.com/rust-skia/skia/blob/m158.4/LICENSE):

```text
Copyright (c) 2011 Google Inc. All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are
met:

  * Redistributions of source code must retain the above copyright
    notice, this list of conditions and the following disclaimer.

  * Redistributions in binary form must reproduce the above copyright
    notice, this list of conditions and the following disclaimer in
    the documentation and/or other materials provided with the
    distribution.

  * Neither the name of the copyright holder nor the names of its
    contributors may be used to endorse or promote products derived
    from this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
"AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

The files also carry these notices:

- Copyright 2006 The Android Open Source Project
- Copyright 2014 Google Inc.
- Copyright 2020 Google LLC
