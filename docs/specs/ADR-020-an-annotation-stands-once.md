# ADR-020: An annotation stands once on a declaration

**Status:** Accepted
**Date:** 2027-01-02
**Deciders:** DomainForge maintainers

## Proposed distinction

No new concept. An entity, a resource or a flow may carry an annotation of one name only once. A second one is a parse error.

## Current representational limitation

The parser kept annotations in a map, so the last of two won and the first was lost without a word. A step that said
`@performed_by "A"` and then `@performed_by "B"` was read as B's alone. Everything that decides from the model, such as
whether somebody would settle their own work, was then sure of something the file does not say.

## Existing mechanisms considered and why they fail

- **A gap in the institution projection**: the projection sees the graph, and there the first annotation is already gone.
- **A lint or a validation rule**: the same, both run on what the parser returns.
- **Keeping both as a list**: every consumer would have to decide what two contradicting values mean.

Cell-environment declarations and instance fields already refuse a repeat. This makes the rule the same everywhere.

## Cross-target semantics

Every projection reads annotations, so all of them are affected alike.

## Normative mappings

None change.

## Grammar / AST impact

Only `domainforge-core/src/parser/ast.rs` (`once`). `sea.pest`, the AST, its schema, the formatters and the bindings do not
change, because a map of annotations never held two of one name.

## Compatibility impact

Breaking for a file that repeats an annotation on one declaration. It was accepted and is now refused. No other file changes
its meaning. None of the `.sea` files in DomainForge, SEA-Forge, Horizon and Cognate-Workbench has such a repeat (2027-01-02).

## Migration path

Delete the annotation that is not meant. To keep the former reading, delete all but the last. `ConceptChange` does not apply:
no concept changes. `docs/reference/grammar-spec.md` states the rule.

## Fixtures

The test builds its models in the test file.

## Tests

`domainforge-core/tests/institution_assignment_tests.rs`, `an_annotation_that_is_written_twice_is_refused`.

## Failure modes

`Grammar error: Duplicate annotation '@<name>' on the same declaration`. Names are compared without regard to capitals.
Policies are not affected: their `@tags` add up, and nothing is lost.

## Disconfirmation criterion

An annotation that has to be given several times on one declaration, and cannot be a list.
