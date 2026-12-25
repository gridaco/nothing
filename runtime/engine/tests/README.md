# Nothing engine test inventory

`engine/Cargo.toml` registers the current integration tests. `just editor-test` runs the editable NCF and composition tests on Metal. This suite covers source preservation, shared definitions, placement editing, markers, the shaders of an open project, relocatable fonts, and project creation.

The lower-level native renderer, proxy, export, and session suites live under [`src/native_tests`](../src/native_tests/mod.rs). Their private fixtures compile with the library's unit tests.

Three proxy studies are opt-in because the checked-in browser capture declares a stream duration shorter than its final presentation timestamp and provides no final sample duration.

`just host-test` exercises the editor kit, CLI-backed timeline, and native sidecar. [Electron checks](../../hosts/electron/README.md#what-to-run-when-changing-the-host) cover window input and project startup.
