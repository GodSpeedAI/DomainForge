# Institution Projection

## Overview
Projects a SEA `Graph` into what is needed to realize and observe an organization: `institution.json` (units, roles, steps, separations and what is unsettled) and `event-map.json` (which event means which step). A step is a `flow` with `@interaction` metadata; there is no new syntax.

## Interface
- `[mod.rs:emit]` — writes both files into an `ArtifactSink`; returns their relative paths.
- `[mod.rs:project_institution_in_memory]` — graph in, `BTreeMap<path, content>` out, no filesystem.

## Invariants
- `[mod.rs]` — nobody is bound to a role here. Who holds a role is decided where the organization is realized.
- `[mod.rs]` — what the model does not say becomes a `gap` with `blocks`. It is never filled in.
- `[mod.rs]` — both files carry the same `world_ref`, so a receiver can refuse a map made for another version.
- `[mod.rs]` — every `semantic_ref` can be recomputed from the namespace and the name.
- Output is byte-identical from run to run.

## Verification
- Run: `cargo test -p domainforge-core --features cli --test institution_projection_tests`
