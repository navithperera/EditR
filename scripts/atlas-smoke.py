"""Exercise the installed helper in a disposable vault, including graph edit and review."""
from datetime import datetime, timedelta, timezone
import hashlib
import json
import os
from pathlib import Path
import statistics
import subprocess
import sys
import tempfile
import time


def verify(binary, root):
    vault = root / "Atlas"
    env = dict(os.environ, EDITR_SUPPORT_DIR=str(root / "Support"),
               GIT_CONFIG_COUNT="1", GIT_CONFIG_KEY_0="gc.auto", GIT_CONFIG_VALUE_0="0")

    def call(*args, body=None, fails=False):
        result = subprocess.run([binary, *args], env=env, capture_output=True, text=True, input=body)
        reply = json.loads(result.stdout)
        assert reply["ok"] != fails, (args, reply)
        return reply.get("data")

    def approve(proposal):
        call("proposals", "approve", "--id", proposal["proposal_id"])

    def create(path, title, body="", parent=None):
        args = ["atlas", "create", "--path", path, "--title", title, "--content-stdin"]
        if parent:
            args += ["--parent", parent]
        return call(*args, body=body)

    call("vault", "init", "--path", str(vault), "--name", "Atlas test")
    (vault / "ARCHITECTURE.md").write_text("# EditR internals\nuniquearchitectureword")
    build = vault / "build" / "resources" / "profile"
    build.mkdir(parents=True)
    (build / "template.md").write_text("# Feature description\nuniquearchitectureword")
    for path in ["ARCHITECTURE.md", "build/resources/profile/template.md", "_inbox/conflicts.md"]:
        call("notes", "read", "--path", path, fails=True)
    assert call("search", "--query", "uniquearchitectureword") == []
    assert "uniquearchitectureword" not in call("briefing", "export")["markdown"]
    a, b, c = ("knowledge/" + name + ".md" for name in ["alpha", "beta", "gamma"])
    proposal = create(a, "Alpha")
    assert not (vault / a).exists()
    approve(proposal)
    approve(create(b, "Beta", parent=a))
    approve(create(c, "Gamma", "[[alpha#section|visible text]]"))
    call("atlas", "create", "--path", a, "--title", "Replacement", "--content-stdin", body="", fails=True)
    assert [b, a] in call("atlas", "links")
    change = call("atlas", "link", "--path", c, "--old", a, "--new", b)
    assert [c, a] in call("atlas", "links")
    approve(change)
    assert "[[knowledge/beta#section|visible text]]" in (vault / c).read_text()
    approve(call("atlas", "link", "--path", c, "--old", b))
    assert "visible text" in (vault / c).read_text() and "[[" not in (vault / c).read_text()
    approve(call("atlas", "link", "--path", a, "--new", b))
    edges = call("dashboard", "--include-links", "true")["links"]
    assert [a, b] in edges and [b, a] in edges
    call("config", "set", "--key", "write_mode", "--value", "direct")
    approve_path = "projects/alpha.md"
    create(approve_path, "Another Alpha")
    # Rename only unambiguous links. A planned rewrite with invalid YAML changes no files.
    (vault / "journal/links.md").write_text("---\ntitle: '[[knowledge/alpha]]'\n---\n[[alpha]] [[knowledge/alpha|A]] [[knowledge/alpha.md#Part|section]]")
    def rename(old, new, fails=False):
        call("notes", "rename", "--from", old, "--to", new, "--update-wikilinks", fails=fails)
    rename(a, "knowledge/isn't-valid-yaml.md", fails=True)
    rename("knowledge/missing.md", "knowledge/missing-dir/new.md", fails=True)
    assert (vault / a).exists() and not (vault / "knowledge/missing-dir").exists()
    rename(a, "knowledge/renamed.md")
    assert "[[alpha]] [[knowledge/renamed|A]] [[knowledge/renamed#Part|section]]" in (vault / "journal/links.md").read_text()
    rename("knowledge/renamed.md", a)
    (vault / "journal/links.md").unlink()
    # Choose a local day across midnight from UTC so UTC-based cutoffs fail reliably.
    utc = datetime.now(timezone.utc)
    offset = 14 if (utc + timedelta(hours=14)).date() != utc.date() else -12
    local_day = (utc + timedelta(hours=offset)).date()
    env["TZ"] = "Pacific/Kiritimati" if offset == 14 else "Etc/GMT+12"
    if os.name == "nt":
        # Windows programs take the time zone from Settings, not TZ: check against the PC's own day.
        local_day = datetime.now().date()
    edge = "projects/calendar.md"
    call("notes", "create", "--path", edge, "--title", "Calendar")
    assert call("notes", "read", "--path", edge)["frontmatter"]["created"] == local_day.isoformat()
    updated = min(local_day, utc.date()) - timedelta(days=30)
    (vault / edge).write_text(f"---\ntype: project\nupdated: '{updated}'\n---\n# Calendar\n")
    stale = {row["path"] for row in call("audit")["stale_projects"]}
    assert (edge in stale) == (updated < local_day - timedelta(days=30))
    env.pop("TZ")
    (vault / edge).unlink()
    original = (vault / c).read_bytes()
    args = ("upsert", "--path", c, "--source-ai", "user", "--reason", "Edit node", "--content-stdin")
    sha = hashlib.sha256(original).hexdigest()
    call(*args, "--base-sha256", sha, body=original.decode() + "\n[[alpha]] [[knowledge/alpha]]\n")
    call(*args, "--base-sha256", sha, body="Changed concurrently", fails=True)
    edges = call("atlas", "links")
    assert [c, a] in edges and [c, approve_path] not in edges
    section_path = "journal/sections.md"
    upsert = ("upsert", "--path", section_path, "--source-ai", "fixture", "--reason", "sections", "--content-stdin")
    call(*upsert, "--section", "Parent", body="first")
    assert call("notes", "read", "--path", section_path)["frontmatter"]["id"]
    call("notes", "write", "--path", section_path, "--content-stdin",
         body="~~~md\n## Parent\n~~~\n## Parent\nold\n### Child\nkeep\n")
    call(*upsert, "--section", "Parent", body="new\n## literal")
    body = call("notes", "read", "--path", section_path)["body"]
    assert "~~~md\n## Parent\n~~~" in body and "\n\\## literal\n" in body and "### Child\nkeep" in body and "old" not in body
    call(*upsert[:-1], "--target-path", "projects/title.md", "--content-stdin", body="~~~\n# Code sample\n~~~\nIntro\n## First heading\n# Later")
    assert call("notes", "read", "--path", "projects/title.md")["frontmatter"]["title"] == "First heading"
    assert section_path in call("briefing", "export", "--folders", "knowledge, journal", "--max-tokens", "10000")["markdown"]
    before = call("timeline", "list")[0]["commit"]
    (vault / "journal/new.md").write_text("New")
    preview = call("timeline", "preview", "--commit", before)
    assert preview["trash"] == ["journal/new.md"]
    call("notes", "delete", "--path", "journal/new.md", "--base-sha256", "stale", fails=True)
    call("notes", "delete", "--path", "journal/new.md", "--expected-state", "stale", fails=True)
    call("timeline", "revert", "--commit", before, "--path", c, "--base-sha256", "stale", fails=True)
    (vault / "journal/new.md").write_text("Changed since preview")
    call("timeline", "revert", "--commit", before, "--expected-state", preview["expected_state"], fails=True)
    assert (vault / "journal/new.md").read_text() == "Changed since preview"
    for path in [section_path, "journal/new.md"]:
        (vault / path).unlink()
    with (vault / ".editrignore").open("a") as exclusions:
        exclusions.write("\nknowledge/beta.md\n")
    assert all(b not in pair for pair in call("atlas", "links"))
    call("atlas", "link", "--path", a, "--new", b, fails=True)
    call("config", "set", "--key", "write_mode", "--value", "approval")
    deletion = call("delete_memory", "--path", c, "--source-ai", "user", "--reason", "Remove node")
    assert (vault / c).exists()
    assert deletion["action"] == "delete"
    call("proposals", "reject", "--id", deletion["proposal_id"])
    call("proposals", "reject", "--id", deletion["proposal_id"])
    assert (vault / c).exists()
    # Finder Trash approval is exercised in the native UI. Simulate an external removal here.
    (vault / c).unlink()
    assert all(c not in pair for pair in call("atlas", "links"))
    call("config", "set", "--key", "shadow_git_enabled", "--value", "false")
    old_vault = vault
    vault = root / "Relocated"
    (old_vault / "journal").rmdir()
    call("vault", "move-memories", "--dest", str(vault))
    assert all((vault / d).is_dir() for d in ["profile", "projects", "knowledge", "journal", "_inbox/proposals", "_inbox/dumps"])
    assert (old_vault / a).read_bytes() == (vault / a).read_bytes()
    assert not (vault / "build").exists() and not (vault / "ARCHITECTURE.md").exists()
    assert (vault / b).exists() and all(b not in edge for edge in call("atlas", "links"))
    call("notes", "read", "--path", b, fails=True)
    assert call("notes", "read", "--path", a)["raw"] == (vault / a).read_text()
    assert (vault / "INDEX.md").exists()
    for i in range(1000):
        (vault / f"knowledge/sample-{i}.md").write_text(f"# Sample {i}\n\n[[knowledge/sample-{(i+1)%1000}]]\n")
    call("sync")
    assert len(call("search", "--query", "sample", "--limit", "9999")) == 100
    times = []
    for _ in range(5):
        start = time.perf_counter()
        result = call("dashboard", "--include-links", "true")
        times.append(1000 * (time.perf_counter() - start))
        assert len(result["links"]) >= 1000 and len(result["notes"]) >= 1000
    print(f"Atlas passed. Warm dashboard plus graph, 1,000 linked fixture notes: {statistics.median(times):.0f} ms median (5 runs).")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as temporary:
        verify(str(Path(sys.argv[1]).resolve()), Path(temporary))
