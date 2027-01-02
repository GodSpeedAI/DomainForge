# Institution Projection

## Overview
Projects a SEA `Graph` into what is needed to realize and observe an organization: `institution.json` (units, roles, steps, separations and what is unsettled) and `event-map.json` (which event means which step). A step is a `flow` with `@interaction` metadata; there is no new syntax.

## Interface
- `[mod.rs:emit]` — writes both files into an `ArtifactSink`; returns their relative paths.
- `[mod.rs:project_institution_in_memory]` — graph in, `BTreeMap<path, content>` out, no filesystem.

## Invariants

- `[assignment.rs:assess]` decides from the model alone whether work can be given out: a settlement is kept apart from every `work` step, a review from what it reviews, a `separates:A|B` pair from each other. This is the rule Workbench judges a finished case by; change both or neither. The answer is `holds`, `broken` or `open`, and what cannot be decided is always `open`. `broken` says that the people named cannot fill this role and those it is tied to. Both firm answers need clear entries: while anything else blocks the model, every answer is `open`, so no list of gaps that matter here has to be kept. `broken` rests only on separations that are certain; `holds` also has to survive those that may apply (`maybe`). One actor that cannot be read for certain leaves everything that depends on people `open`: never pass such an entry over. `no_firm_answer_changes_when_the_unclear_is_filled_in` fills in every unclear spot in every way, also a role that nobody is named for; add to it every new field that is read. `broken` is also a blocking gap: `SETTLES_OWN_WORK`, `NOT_ENOUGH_DIFFERENT_PEOPLE`, `NO_PERSON_FOR_ROLE`. `tests/institution_assignment_tests.rs` compares it with trying every way.
- `[mod.rs]` — nobody is bound to a role here. Who holds a role is decided where the organization is realized. Workbench binds one holder to each role for every case of a revision, not one for each case, so `[assignment.rs:assess]` asks for one choice that serves all cases, also those that exclude each other.
- `[mod.rs]` — what the model does not say becomes a `gap` with `blocks`. It is never filled in.
- `[mod.rs]` — both files carry the same `world_ref`, so a receiver can refuse a map made for another version.
- `[mod.rs]` — every `semantic_ref` can be recomputed from the namespace and the name.
- Output is byte-identical from run to run.

## What a condition means
A step's `when` is `fact op value`, with `=`, `!=`, `<`, `<=`, `>` or `>=`. The fact is a letter followed by letters, digits or `_`. The value is one word, or a text in one pair of quotes: `grade = "very high"`. The text itself holds no quotation mark, apostrophe or comparison sign, so every component splits it the same way: write `owner = OBrien`, not `owner = "O'Brien"`. A step cannot ask two things, so `risk = low and urgent` is refused. Every component that decides whether a step applies follows these rules:

- A fact that is missing or blank makes the answer unknown. Unknown is never "does not apply": a person decides, so no check is skipped for want of a record.
- A number stays a number, however it is written out. Two numbers written in decimal are compared as numbers, so `5` equals `5.0`. Yes/no facts are the words `true` and `false`.
- Other text is equal without regard to capitals, outer spaces or one pair of quotes around the value. `High` meets `risk = high`: a capital letter must not skip an approval.
- `<`, `<=`, `>` and `>=` between anything but two numbers are unknown.

`fixtures/institution/conformance` holds one organization and, in `readings.json`, what must be read out of it. DomainForge, SEA-Forge, Horizon and Workbench each test their own code against the same bytes. `scripts/institution_conformance.py` copies the fixture and checks the copies. The `.sea` text stays here; the others hold what is generated from it.

## Verification
- Run: `cargo test -p domainforge-core --features cli --test institution_projection_tests --test institution_conformance_tests`
