# Keeping an authoring API in step with a format

When a format gains a property, which source changes, which code is
regenerated and which checks can prove the change worked? Four systems
give different answers for different parts of the job.

## Vega-Altair — a grammar and a Python author

```text
Vega-Lite JSON Schema → schema wrappers ─┐
                  handwritten Chart API ─┴→ dictionary → schema validation
```

[Altair 5.5's generated core](https://github.com/vega/altair/blob/v5.5.0/altair/vegalite/v5/schema/core.py)
loads the packaged Vega-Lite schema. Wrapper classes refer to definitions
within it. A field definition can have an explicit signature even when
the shared implementation stores keyword arguments. The
[generator](https://github.com/vega/altair/blob/main/tools/generate_schema_wrapper.py)
also handles names that cannot be used verbatim in Python and emits
methods for repeated operations such as choosing a mark.

[Chart](https://github.com/vega/altair/blob/v5.5.0/altair/vegalite/v5/api.py#L3581-L3658)
combines the generated top-level unit specification with encoding, mark
and top-level behavior. The constructor can accept a data frame. The
author can therefore start at a chart and still reach an explicit
field definition. Adding a schema field and deciding how to interpret
a data frame are separate maintenance tasks.

[SchemaBase](https://github.com/vega/altair/blob/v5.5.0/altair/utils/schemapi.py#L924-L1080)
distinguishes an omitted keyword from an explicit value. The serializer
can discard `Undefined` while retaining a deliberate null. Validation
of a completed dictionary can catch errors that individual constructors
cannot see. Its [error handling](https://github.com/vega/altair/blob/v5.5.0/altair/utils/schemapi.py#L124-L166)
groups failures and reduces competing explanations before presentation.
Diagnostic quality takes work beyond enumerating allowed fields.

## OpenUSD — a schema and its generated accessors

```text
schema.usda → usdGenSchema → registry data + C++ classes + Python wrapping
                          ↘ registry data only for a codeless schema
```

[Schema generation](https://openusd.org/release/api/_usd__page__generating_schemas.html)
uses a USD layer that can inherit other definitions. A typed prim schema
associates properties with a prim type. An API schema can describe a
group of properties that applies across types. Registry data still has
value to a reader even when code generation is disabled. Generic calls
then take the place of dedicated accessors.

The [sphere declaration in OpenUSD 25.05](https://github.com/PixarAnimationStudios/OpenUSD/blob/v25.05/pxr/usd/usdGeom/schema.usda#L643-L666)
gives the radius a fallback of 1. The declaration also tells the author
to update the extent when authoring a radius. A default belongs in
a table. The dependency between authored values still needs an
operation or a check. The generator supports a delimited region
for preserving handwritten class code across regenerations. This
requires preserving those files as inputs when regenerating.

## MLIR — declarative operations and ordered verification

```text
TableGen operation → generated operation class and Python OpView
                   → structural checks → declared constraints → custom verifier
                                                            → region checks
```

The [Python dialect generator](https://mlir.llvm.org/docs/Bindings/Python/#integration-with-ods)
can derive named accessors and a default builder for an operation.
An `OpView` exposes a typed view of one underlying operation. Generic
IR traversal and specialized access can refer to that same operation.

[Verification order](https://mlir.llvm.org/docs/DefiningDialects/Operations/#verification-ordering)
lets each verifier assume the prerequisites already checked. A verifier
that depends on the contents of a nested region can wait for the region
to be checked. The [LLVM 20.1 constant definition](https://github.com/llvm/llvm-project/blob/llvmorg-20.1.0/mlir/include/mlir/Dialect/Arith/IR/ArithOps.td#L153-L194)
opts into additional verification. Its
[custom verifier](https://github.com/llvm/llvm-project/blob/llvmorg-20.1.0/mlir/lib/Dialect/Arith/IR/ArithOps.cpp#L191-L214)
checks agreement between the value type and the result type and
requires signless integer results. Generating an accessor and
checking a relationship are independently testable.

## Buf — compatibility depends on the observer

[Buf's comparison](https://buf.build/docs/breaking/) takes a previous
Protobuf schema and a candidate. Its [rule categories](https://buf.build/docs/breaking/rules/)
distinguish generated source at file or package scope, JSON interchange
and binary interchange. A rename that preserves the field number can
leave binary messages usable while breaking callers that name a member.
Changing only a file boundary can matter in a language that imports
generated files. The release promise determines which difference matters.

## Comparison

| Change | Mechanism that can reveal it | Remaining question |
| --- | --- | --- |
| New legal field | Regenerate the Altair wrapper or USD accessor | Can a caller reach it through the usual workflow? |
| Omitted value acquires meaning | Altair's omission sentinel or USD fallback | Does a higher-level constructor still force the old value? |
| Individually legal fields disagree | MLIR custom verification after local checks | Does the diagnostic identify the offending relationship? |
| Source break with compatible output | Buf comparison at the selected source scope | Do existing programs still do the same work? |

Each system has an independent observer. The serialized value, the
runtime registry, the verifier and the previous consumer ask different
questions. Agreement with a generator alone establishes only that its
outputs are current.
