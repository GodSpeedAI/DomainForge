# ADR-021: Assignment feasibility is a capability of its own

**Status:** Accepted
**Date:** 2027-01-02
**Deciders:** DomainForge maintainers

## Context

Whether work can be given out so that nobody checks or settles their own follows from the roles, the steps, the separations
and who holds which role. The rule was first written inside the institution projection, so it could only be asked about a
model. A running organization needs it about the holders of today and about a case that is half done. A consumer therefore
kept its own copy of the rule, and language models were asked to work out the rest.

## Decision

1. The engine is the module `feasibility`. It knows steps, pairs kept apart and doers. It knows neither projections nor files.
2. There is one question and one answer. The institution projection, the verification contract and the command
   `domainforge feasibility` all ask the same engine.
3. A runtime asks with `institution.json`, the present holders and the state of a case. It gets a verdict, who may do each
   check, the fewest roles that stand in each other's way, and one staffing that works.
4. A step that was done becomes a role only its doer can hold. The engine needs no notion of a case for that.
5. Every step only adds to what is asked. So where it is not known whether a step still happens, the question is decided with it
   and without it: `holds` needs the first, `broken` the second, and everything else is `open`.
6. What cannot be decided is `open`. What cannot be read is an error.

## Alternatives considered

- **Each consumer keeps a copy of the rule**: copies drift, and a fault has to be found in each.
- **Ask the model to plan around the separations**: a prompt makes the right answer likelier, and this decides it.
- **Only publish the Rust library**: the consumers are written in other languages. A JSON command serves all of them.

## Consequences

- A consumer needs no copy of the rule. Cognate-Workbench still has one and replaces it when it adopts this release.
- Two people who share a name are taken for one. This can keep somebody apart once too often, never once too little.
- No grammar, AST or projection output changes, except that a gap names the fewest roles instead of every role tied to them.

## Tests

`domainforge-core/tests/feasibility_tests.rs` compares 24 000 organizations and half-done cases, with conditions, unnamed roles and
every kind of step, with trying every way, and the
answer for a model with the answer for its projected document.

## Disconfirmation criterion

A consumer that has to decide the same rule itself because this question cannot express its case.
