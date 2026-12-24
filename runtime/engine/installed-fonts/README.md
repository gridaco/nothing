# Installed fonts

`nothing-installed-fonts` finds the fonts that are installed on a computer and hands out their data. It asks the system itself, which has its own rules for that: Core Text on a Mac, DirectWrite on Windows and Fontconfig on Linux. [There are three questions](src/lib.rs):

- **A family and a weight.** Which of its fonts comes closest, or none if the family isn't installed.
- **Only a weight.** The system's own choice, and then one font of each family, in the order of the system. Whoever asks takes the first that opens.
- **A character that a family lacks.** Another font that has it, or none.

Finding a font doesn't read it. Two found fonts can be compared, so that nobody reads the same one twice. Reading gives the bytes, the position of the font in them, and where a variable font stands on its axes.

The engine doesn't use this crate yet. It still asks Skia the same questions.

## Boundary

| Owner | Responsibility |
| --- | --- |
| `nothing-installed-fonts` | Ask the system for a font, tell whether two found fonts are the same, and read one. It chooses without reading any, knows no scenes and keeps no answers. |
| [The engine](../src/render/ncf/fonts.rs) | Open fonts, decide when a text needs another one, and keep what was found. Fonts that a project brings along never come through here. |
| [`n2/crates/fonts`](../../../n2/crates/fonts/README.md) | Read what fonts can do that somebody already has, and choose among their styles. It finds no installed fonts. The two crates don't know each other. |

## The answers don't change

A film breaks its lines with the font that answers. Another answer moves words in a film that was finished long ago. So this crate [gives the answers that Skia gives](NOTICE.md), also where they look odd:

- **Weights lie on the system's own scale.** Its steps aren't even. Avenir Next has fonts for 100 and 400, and on a Mac 300 gets the one for 100. [Mac](src/core_text.rs) · [Linux](src/fontconfig.rs)
- **On a Mac the languages of the user count.** Nobody says in which language a character is meant, so Core Text goes by the settings of the system. A Chinese character can come from PingFang, Hiragino Sans or Apple SD Gothic Neo.
- **On a Mac the bytes aren't those of the font's file.** Core Text hands out one table after the other, and [they are put together](src/core_text/sfnt.rs) as Skia does it.
- **On Linux a style of a variable font has its number in the upper half of the position.** That's how Fontconfig says it. The engine can't open such a position and goes on to the next font. [Its axis values](src/fontconfig/variation.rs) are right.
- **On Linux a rule can replace a family.** Arial may be answered with Liberation Sans, if the rules say that one stands for the other. A family that only suggests itself is no answer.
- **The font for missing glyphs is never an answer.** A Mac has one that covers every character with a placeholder.

One answer differs on purpose. For a weight of 1000 [DirectWrite is asked for 999](src/direct_write.rs), because its documentation calls more than that invalid. Skia asks for 1000 all the same.

The answers were compared with those of Skia, font by font and byte by byte: on macOS 26 in a program that loads AppKit, as ours do, and in containers with the fonts and the rules of Ubuntu 24.04, Ubuntu 22.04 and Debian 12. **Nobody has run the Windows part on Windows yet.** It compiles and follows the code of Skia, and its tests pass against an imitation of DirectWrite.

## When a new font shows up

| System | After a font was installed |
| --- | --- |
| Mac | Questions about its family find it at once. The walk through all families knows it in a new `InstalledFonts`. |
| Linux | A new `InstalledFonts` knows it. An old one never does. |
| Windows | A new `InstalledFonts` knows it as soon as Windows has updated its own list. |

## Several threads

They can share one `InstalledFonts` and get the same answers as a single one. On Linux they take turns, because Fontconfig isn't safe with several threads before 2.13.93. Ubuntu 22.04 has 2.13.1. Turns only work among users of this crate: another part of the program that asks Fontconfig itself, as Skia does, doesn't wait for one.

## What it needs

Windows 10, or Linux with Fontconfig 2.13.1 or newer. To build a program or the tests on Linux, install `libfontconfig-dev`.

## Tests

Run them from `runtime/`. They need no graphics device.

```sh
cargo test --locked -p nothing-installed-fonts
```

| Change | Where to verify it |
| --- | --- |
| Any answer | [Questions that every system gets](src/tests.rs). A Mac and Windows are asked for fonts that they come with. Linux gets a folder with [fonts made from our own](src/fontconfig/tests/fonts.rs). Only one test there reads what is installed, and it passes without any font too. |
| Core Text | [Weights, languages and the system's own fonts](src/core_text.rs), and [the file that is made of tables](src/core_text/sfnt.rs) |
| DirectWrite | [Weights, languages and fonts that Windows makes bolder](src/direct_write.rs), and [the text that it asks for](src/direct_write/text.rs) |
| Fontconfig | [Rules that replace a family or make a font bolder, the order of families, positions of variable fonts, files that are gone or under a root, and taking turns](src/fontconfig/tests.rs) |

One computer runs one of the three systems, but it can check the code for all of them:

```sh
rustup target add aarch64-apple-darwin x86_64-unknown-linux-gnu x86_64-pc-windows-msvc
cargo clippy --locked -p nothing-installed-fonts --all-targets --target x86_64-pc-windows-msvc -- -D warnings
```
