# Nothing film format

This crate reads, validates, and edits Nothing project sources while preserving their text. The [.timeline specification](../../timeline/spec/README.md) defines the composition index. The [NCF specification](../../ncf/spec/README.md) defines the scenes placed by that index. The [Nothing project guide](spec/project-format.md) covers project-local metadata and font bindings.

Run `cargo test --locked -p nothing-format` from `runtime/`. The format suite requires no graphics or audio device. Engine tests exercise sampling and rendered results.
