# N4 film format

N4 owns the [composition index](spec/project-format.md) and project-local font bindings. The [NCF specification](../../ncf/spec/README.md) defines the scenes placed by that index. This crate reads and validates those sources and provides byte-preserving edits.

Run `cargo test --locked -p n4-format` from `n4/`. The format suite requires no graphics or audio device. Engine tests exercise sampling and rendered results.
