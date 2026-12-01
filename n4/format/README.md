# N4 film format

A saved film is a composition index, the indexes and visual details it places, and their referenced assets. The normative contracts are the [composition index](spec/project-format.md) and [visual XML](spec/sequence-xml.md). The Rust reader and source-preserving writers live in `src/`.

Run `cargo test --locked -p n4-format` from the repository root. These checks exercise the index syntax, visual XML, authored values, and their writeback without initializing a graphics or audio device. The engine tests also check how the authored values resolve in a complete film and reach its pictures and sound.

The converters in `migrations/` handle earlier layouts and spellings. Follow the relevant specification for the command and which files it writes.
