# Assignment feasibility

`domainforge feasibility` decides whether the work of an organization can be given out so that nobody checks or settles what
they worked on. The answer is computed. No language model is asked, and the same question always gets the same answer.

```bash
domainforge feasibility <MODEL.sea | institution.json> [--asked <ASKED.json | ->] [--world-name <NAME>] [--require]
```

Without `--asked` the people the model names are used. With it the answer is for who holds each role now and for what has
happened in a case already. Ask before work is given out, and again when a role changes hands.

## The rule

- Whoever settles did none of the `work` steps.
- Whoever reviews a step did not do that step.
- Two roles with a `separates:A|B` policy are never held by the same one.
- A step with `@requires_person` is done by a person.

Each role is held by one doer for a whole case, so the answer is for one choice that serves every step.

## What is asked

```json
{
  "holders": {
    "Maker": [{ "participant": "Ann", "account": "u1", "substrate": "person" }],
    "Closer": [{ "participant": "Bo", "substrate": "expert" }]
  },
  "case": {
    "done": [{ "step": "make", "participant": "Ann", "account": "u1" }],
    "skipped": ["inspect"]
  }
}
```

- `holders` takes the place of the actors of the model. `substrate` is `person`, `expert`, `program`, `institution` or
  `unassigned`. An `institution` is another team, and it is not known whether a person will do the work there.
- Two entries that share a name or an `account` are one doer. Names are compared without regard to capitals and outer spaces,
  accounts exactly.
- `done` names who did a step. That stays so, whoever holds the role now.
- `skipped` names steps that will not happen. What reviews such a step is left out as well.
- The facts of a case stay as they are. So a step that was done also rules out every step whose condition contradicts its own, and
  two steps that were done and contradict each other are an error. Two values of one fact are told apart when they are words. For
  numbers, yes or no, `!=` and ranges it is not decided whether the step can still happen: nothing is `broken` because of it, and
  `holds` has to hold with it. `may` then names only those who can in any case.
- For a `separates:A|B` policy everybody who did a step for a role counts besides whoever holds it now.
- More than 500 steps or 300 000 pairs kept apart are left `open`.
- A field or a name that is not known is an error, never an answer. So is an `institution.json` with something in it that the
  projection would block, such as a review of a step that is not there, unless its `gaps` say so. Then the answer is `open`.

## What is answered

`domainforge-feasibility/v1`:

| Field | Meaning |
|---|---|
| `verdict` | Of everything together: `holds`, `broken` or `open` |
| `checks[]` | One for each step that reviews or settles: `step`, `role`, `done`, `apart_from`, `verdict`, `because`, and `may`, those who can do it while every other role can still be filled |
| `faults[]` | What is wrong in the model or cannot be filled: `code`, `element`, `meaning`. `element` names the fewest roles that cannot be filled together |
| `staffing` | One doer for each role that satisfies all of it. Only with `holds`, and not for thousands of roles |
| `world_ref` | The world that was asked about |

- `broken` is certain: with those named there is no way.
- `holds` is certain: `staffing` is a way.
- `open` is everything else, for example when nobody is named for a role that has something to do or when the model has another blocking gap. Treat it as
  "a person decides", never as "yes".

## Exit status

`0` whenever there is an answer, `2` when the question cannot be read, `3` with `--require` when the verdict is not `holds`.

## Where else the same rule speaks

- `project --format institution` adds the blocking gaps `SETTLES_OWN_WORK`, `NOT_ENOUGH_DIFFERENT_PEOPLE` and
  `NO_PERSON_FOR_ROLE`, which are also the codes in `faults`, and `SELF_REVIEW`, which shows here as a broken check.
- `envelope --emit verification-contract` carries the obligation `assignment_feasible` for each step that reviews or settles.

Both use the same engine, `domainforge-core/src/feasibility`.
