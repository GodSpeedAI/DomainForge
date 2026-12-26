#!/usr/bin/env python3
"""Keep every component on the same organization fixture.

  institution_conformance.py seal            write SHA256SUMS after a deliberate change here
  institution_conformance.py copy  DIR...    copy the fixture into other checkouts
  institution_conformance.py check DIR...    fail unless each copy is byte for byte this one, without the .sea text

DIR is the folder that holds the copy, for example ../horizon/test/fixtures/institution-conformance.
"""
import hashlib
import sys
from pathlib import Path

HOME = Path(__file__).resolve().parent.parent / "fixtures/institution/conformance"
# Only DomainForge holds the model's text. A second .sea file elsewhere would be a second authority.
SOURCE = "organization.sea"
FILES = ["event-map.json", "institution.json", "organization.sea", "readings.json"]
COPIED = [f for f in FILES if f != SOURCE]


def sums(folder: Path) -> str:
    return "".join(f"{hashlib.sha256((folder / f).read_bytes()).hexdigest()}  {f}\n" for f in FILES)


def problem(folder: Path) -> str | None:
    folder = folder.resolve()
    files = FILES if folder == HOME else COPIED
    missing = [f for f in [*files, "SHA256SUMS"] if not (folder / f).is_file()]
    if folder != HOME and any(folder.glob("*.sea")):
        return "holds a .sea file; the model's source stays with DomainForge, so remove it"
    if missing:
        return f"missing {', '.join(missing)}"
    if (folder / "SHA256SUMS").read_text() != (HOME / "SHA256SUMS").read_text():
        return "SHA256SUMS is of another version of the fixture"
    changed = [f for f in files if (folder / f).read_bytes() != (HOME / f).read_bytes()]
    return f"changed: {', '.join(changed)}" if changed or sums(HOME) != (HOME / "SHA256SUMS").read_text() else None


def main(args: list[str]) -> int:
    verb, folders = (args[0] if args else ""), [Path(a) for a in args[1:]]
    if verb == "seal" and not folders:
        (HOME / "SHA256SUMS").write_text(sums(HOME))
        print("sealed", hashlib.sha256((HOME / "SHA256SUMS").read_bytes()).hexdigest())
        return 0
    if verb not in ("copy", "check") or not folders:
        print(__doc__, file=sys.stderr)
        return 2
    if (here := problem(HOME)) is not None:
        print(f"{HOME}: {here}. Run seal first.", file=sys.stderr)
        return 1
    bad = 0
    for folder in folders:
        if verb == "copy":
            folder.mkdir(parents=True, exist_ok=True)
            for f in [*COPIED, "SHA256SUMS"]:
                (folder / f).write_bytes((HOME / f).read_bytes())
        found = problem(folder)
        bad += found is not None
        print(f"{folder}: {found or 'same'}")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
