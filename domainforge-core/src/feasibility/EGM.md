# Assignment feasibility

## Overview
Decides whether the work of an organization can be given out so that nobody checks or settles what they worked on. The only place for this rule: a model, the verification contract and a running case all ask here.

## Interface
- `[mod.rs:assess]` — `Question` in, `Answer` out: a verdict, each check, faults, one staffing.
- `[question.rs:answer]` — the same in JSON, for a runtime: `institution.json`, the present holders, the state of a case. Described in `docs/reference/feasibility.md`.
- `[question.rs:doers]` — the one reader of who does what.

## Invariants

- `[mod.rs:assess]` decides from the model alone whether work can be given out: a settlement is kept apart from every `work` step, a review from what it reviews, a `separates:A|B` pair from each other. This is the rule Workbench judges a finished case by; Workbench has its own copy until it adopts `domainforge feasibility`; until then change both or neither. The answer is `holds`, `broken` or `open`, and what cannot be decided is always `open`. `broken` says that the people named cannot fill this role and those it is tied to. Both firm answers need clear entries: while anything else blocks the model, every answer is `open`, so no list of gaps that matter here has to be kept. `broken` rests only on separations that are certain; `holds` also has to survive those that may apply (`maybe`). One actor that cannot be read for certain leaves everything that depends on people `open`: never pass such an entry over. `no_firm_answer_changes_when_the_unclear_is_filled_in` fills in every unclear spot in every way, also a role that nobody is named for; add to it every new field that is read. `broken` is also a blocking gap: `SETTLES_OWN_WORK`, `NOT_ENOUGH_DIFFERENT_PEOPLE`, `NO_PERSON_FOR_ROLE`. `tests/institution_assignment_tests.rs` compares it with trying every way.
- `[question.rs]` — a step that was done becomes a role only its doer can hold, so `[mod.rs]` knows nothing of cases.
- `[question.rs]` — names or accounts that meet are one doer. This may keep apart once too often, never once too little.
- `[question.rs]` — an unknown field, role or step is an error and never an answer.

## Verification
- Run: `cargo test -p domainforge-core --features cli --test feasibility_tests --test institution_assignment_tests`
