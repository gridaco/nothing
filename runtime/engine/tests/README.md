# Nothing engine test inventory

`engine/Cargo.toml` registers the current integration tests. `just editor-test` runs the editable NCF and composition tests on Metal. This suite covers source preservation, shared definitions, placement editing, markers, the shaders of an open project, relocatable fonts, and project creation.

Whole films, each in a folder of its own, go through the engine, the preview, small pictures and exports in [`src/film_tests`](../src/film_tests.rs). The lower-level native renderer suites live under [`src/native_tests`](../src/native_tests/mod.rs). Both compile with the library's unit tests.

Three proxy studies are opt-in because the checked-in browser capture declares a stream duration shorter than its final presentation timestamp and provides no final sample duration.

`just host-test` exercises the editor kit, CLI-backed timeline, and native sidecar. [Electron checks](../../hosts/electron/README.md#what-to-run-when-changing-the-host) cover window input and project startup.
