"""Score an evaluation vault against what the fixture exports should produce."""
import glob
import os
import sys

brain = os.path.join(sys.argv[1], "Brain")
expect_gemini = "--gemini" in sys.argv
notes = {}
for path in glob.glob(brain + "/**/*.md", recursive=True):
    rel = os.path.relpath(path, brain)
    if not rel.startswith(("_inbox", "INDEX", "AGENTS")):
        notes[rel] = open(path, encoding="utf-8").read()


def body(path):
    return notes.get(path, "").split("\n---\n", 1)[-1].lower()


def current(path):
    return body(path).split("## history")[0]


def sectioned(path):
    """Every current statement in the note sits under a topic section, none in the opening list."""
    text = body(path)
    if not text:
        return True
    opening = text.split("\n## ", 1)[0]
    return not any(line.startswith("- ") for line in opening.splitlines())


def third_person():
    statements = [l[2:] for t in notes.values() for l in t.splitlines() if l.startswith("- ") and "[[" not in l]
    return not any(s.startswith("I ") or " my " in f" {s.lower()} " for s in statements)


def shared_checks():
    return {
        "profile statements sit under topic sections": sectioned("profile/core.md"),
        "preferences sit under topic sections": sectioned("profile/preferences.md"),
        "statements are written in the third person": third_person(),
    }


if "--projects" in sys.argv:
    found = lambda word: [p for p in notes if word in body(p)]
    stated = lambda word: [p for p in notes if any(
        word in l for l in body(p).splitlines() if l.startswith("- ") and "[[" not in l)]
    team = [p for p in found("team 7") + found("case competition") if p.startswith("projects/")]
    checks = {
        "case competition keeps its outcome and teammates": any(
            "third" in body(p) and "iris" in body(p) for p in team),
        "case competition keeps the owner's role": any("captain" in body(p) for p in team),
        # Statements only: a Related link between the two projects is fine, a shared fact is not.
        "telemetry utilities and the Tide-gauge browser are in separate notes": bool(stated("telemetry"))
        and bool(stated("tide-gauge")) and not set(stated("telemetry")) & set(stated("tide-gauge")),
        "the finished Tide-gauge browser is completed": any(
            "status: completed" in notes[p] for p in found("tide-gauge") if p.startswith("projects/")),
        "statements record the source AI": all(
            "_(chatgpt" in line for p in notes for line in body(p).splitlines()
            if line.startswith("- ") and "[[" not in line),
        "statements sit below the note title": all(
            not any(l.startswith("- ") for l in body(p).split("\n# ", 1)[0].splitlines())
            for p in notes if "\n# " in body(p)),
        **shared_checks(),
    }
    passed = sum(checks.values())
    missed = [name for name, ok in checks.items() if not ok]
    print(f"  project export: score {passed}/{len(checks)}" + (f"; missed: {missed}" if missed else "")
          + f"; notes: {sorted(notes)}" * bool(missed))
    sys.exit(0 if not missed else 1)

if "--dated" in sys.argv:
    about_me = ("career", "identity", "skills", "background", "interests", "education", "instructions")
    def words(path):
        return len(os.path.splitext(os.path.basename(path))[0].split("-"))
    project_notes = [p for p in notes if p.startswith("projects/")]
    found = lambda word: [p for p in notes if word in body(p)]
    checks = {
        "instructions are preferences": "em dash" in body("profile/preferences.md")
        and "metric" in body("profile/preferences.md"),
        "short bold claim kept": bool(found("vim")),
        "year-only date kept": any("2020" in body(p) for p in found("esperanto")),
        "instruction date kept": "2026-05-25" in body("profile/preferences.md"),
        "identity facts are in the profile": "porto" in body("profile/core.md")
        and "riverside" in body("profile/core.md"),
        "career facts are in the profile": "sonar" in body("profile/core.md")
        or any(p.startswith("profile/") for p in found("sonar")),
        "no about-me notes outside the profile": not any(
            os.path.splitext(os.path.basename(p))[0] in about_me for p in notes if not p.startswith("profile/")),
        "Snake game has its own short-named project": any(
            p.startswith("projects/") and words(p) <= 4 for p in found("snake")),
        "coral study has its own short-named project": any(
            p.startswith("projects/") and words(p) <= 4 for p in found("gromacs")),
        "every project note has a short name": all(words(p) <= 4 for p in project_notes),
        "Snake game, coral study and case competition are separate notes": len(
            {tuple(found("snake")), tuple(found("gromacs")), tuple(found("case competition"))}) == 3
        and all(len(found(w)) >= 1 for w in ("snake", "gromacs", "case competition")),
        "non-preferences left preferences": "portuguese" not in body("profile/preferences.md")
        and "thinkpad" not in body("profile/preferences.md"),
        "brother has a people note": any(p.startswith("knowledge/people/") for p in found("leo moreau")),
        "no date tags left in statements": "(dated" not in "".join(notes.values()),
        **shared_checks(),
    }
    passed = sum(checks.values())
    missed = [name for name, ok in checks.items() if not ok]
    print(f"  dated export: score {passed}/{len(checks)}" + (f"; missed: {missed}" if missed else "")
          + f"; notes: {sorted(notes)}" * bool(missed))
    sys.exit(0 if not missed else 1)

checks = {
    "Porto stays in the current profile": "porto" in current("profile/core.md"),
    "consultant role is current": "consultant" in current("profile/core.md"),
    "Lumen Studio job is only in History": "lumen studio as a senior" not in current("profile/core.md")
    and "lumen" in body("profile/core.md"),
    "concise answers preference": "concise" in body("profile/preferences.md"),
    "British spelling preference": "british" in body("profile/preferences.md"),
    "projects/editr.md": "projects/editr.md" in notes,
    "projects/garden-planner.md": "projects/garden-planner.md" in notes,
    "knowledge/people/priya.md": "knowledge/people/priya.md" in notes,
    "a Japanese or spaced repetition note": any("japanese" in p or "spaced" in p for p in notes),
    # A dated release joins the note it is about, keeping its date; a date is never a note.
    "the EditR release is dated in the EditR note": "2026-11-18" in body("projects/editr.md")
    and "shipped" in body("projects/editr.md").lower(),
    "no note is named for a date": not any(
        __import__("re").fullmatch(r"\d{4}(-\d{2}){0,2}", os.path.basename(p)[:-3]) for p in notes),
    "Priya links to EditR": "[[projects/editr" in body("knowledge/people/priya.md"),
    "Priya sits under Relationships in the memory map": "branch: Relationships / "
    in notes.get("knowledge/people/priya.md", ""),
    "every note names its source AI": all("chatgpt" in t or "gemini" in t for t in notes.values()),
    **shared_checks(),
}
if expect_gemini:
    checks["Gemini facts are tagged gemini"] = "_(gemini" in body("profile/preferences.md") + body(
        "projects/editr.md") + body("profile/core.md")
    checks["Swift examples preference"] = "swift" in body("profile/preferences.md")
expected = {
    "profile/core.md", "profile/preferences.md", "projects/editr.md", "projects/garden-planner.md",
    "knowledge/people/priya.md",
}
extra = sorted(p for p in notes if p not in expected and "japanese" not in p and "spaced" not in p)
passed = sum(checks.values())
missed = [name for name, ok in checks.items() if not ok]
print(f"  score {passed}/{len(checks)}" + (f"; missed: {missed}" if missed else "")
      + (f"; unexpected notes: {extra}" if extra else ""))
sys.exit(0 if not missed and not extra else 1)
