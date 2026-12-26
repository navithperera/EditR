"""Exercise the actual stdio transport and a temporary vault, including live switching."""
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

def run(binary, directory):
    env = dict(os.environ, EDITR_SUPPORT_DIR=str(directory / "Support"))
    def cli(*args):
        return json.loads(subprocess.check_output([binary, *args, "--json"], env=env))["data"]
    cli("vault", "init", "--path", str(directory / "Brain"), "--name", "Demo")
    with subprocess.Popen([binary, "mcp"], env=env, stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE, text=True) as child:
        def send(method, params, request_id=None, expected_error=None):
            msg = dict(jsonrpc="2.0", method=method, params=params)
            if request_id is not None:
                msg["id"] = request_id
            child.stdin.write(json.dumps(msg) + "\n")
            child.stdin.flush()
            if request_id is None:
                return
            while True:
                reply = json.loads(child.stdout.readline())
                assert reply["jsonrpc"] == "2.0"
                if reply.get("id") == request_id:
                    if expected_error is not None:
                        assert reply["error"]["code"] == expected_error, reply
                        return
                    assert "error" not in reply, reply
                    return reply["result"]
        def tool(name, **args):
            reply = send("tools/call", dict(name=name, arguments=args), 3)
            assert not reply.get("isError"), reply
            return json.loads(reply["content"][0]["text"])
        try:
            send("server/discover", {}, "discovery", expected_error=-32601)
            send("initialize", dict(protocolVersion="2025-11-25", capabilities={},
                 clientInfo=dict(name="EditR verification", version="1")), 1)
            send("notifications/initialized", {})
            names = {t["name"] for t in send("tools/list", {}, 2)["tools"]}
            assert len(names) == 18 and {"wavr_start_chat","wavr_read","wavr_post","wavr_listen","wavr_file","ask_models","ask_ai"} <= names
            blocked = send("tools/call", dict(name="wavr_start_chat", arguments={"room":"invalid","sender":"test","title":"Test","request_id":"bad"}), 61)
            assert blocked["isError"]
            unavailable = send("tools/call", dict(name="wavr_read", arguments={"room": "invalid"}), 6)
            assert unavailable.get("isError")
            question = {"message": "Hello", "sender": "Smoke test", "request_id": "bad"}
            refused = send("tools/call", dict(name="ask_ai", arguments=question), 62)
            assert refused["isError"] and "UUID" in refused["content"][0]["text"]
            overview = tool("get_brain_overview")
            assert {"protocol", "preferences", "memory_map"} <= set(overview)
            assert "AGENTS.md" not in overview and "profile/core.md" not in overview
            assert cli("access", "list")["clients"]["editr verification"] == "normal"
            (directory / "Brain" / "ARCHITECTURE.md").write_text("# Implementation-only fixture")
            denied = send("tools/call", dict(name="read_note", arguments={"path": "ARCHITECTURE.md"}), 4)
            assert denied.get("isError") and "Implementation-only" not in str(denied)
            assert tool("search_memory", query="Implementation") == []
            assert "chats_search" not in names and "search_chats" not in names
            private = dict(title="Hidden chat", posts=[dict(id=1, sender="You", kind="owner",
                date="2026-11-26T03:00:00Z", message="privatechatfixture")])
            subprocess.run([binary, "chats", "save", "--content-stdin", "--json"], check=True,
                           input=json.dumps(private), env=env, text=True, capture_output=True)
            assert cli("chats", "search", "--query", "privatechatfixture")[0]["post"] == 1
            assert tool("search_memory", query="privatechatfixture") == []
            proposal = tool("upsert_memory", target_path="knowledge/prism.md", source_ai="smoke",
                            reason="record optics", content="# Prism\nDispersion")
            assert tool("list_proposals")[0]["proposal_id"] == proposal["proposal_id"]
            invalid = subprocess.run([binary, "proposals", "approve", "--id", proposal["proposal_id"],
                                      "--override-content-stdin"], input="---\ninvalid", text=True, env=env, capture_output=True)
            assert invalid.returncode and cli("proposals", "list")[0]["proposal_id"] == proposal["proposal_id"]
            cli("proposals","approve","--id",proposal["proposal_id"])
            assert tool("search_memory", query="dispersion")[0]["path"] == "knowledge/prism.md"
            assert "Dispersion" in tool("read_note", path="knowledge/prism.md")["raw"]
            result = tool("reconcile_memory_dump", facts=[dict(topic="Lens", claim="A lens focuses light")], source_ai="smoke")
            assert result["new"] == 1
            audit = tool("audit_memory")
            assert audit["proposals"] == 1 and isinstance(audit["findings"], list)
            assert tool("delete_memory", path="knowledge/prism.md", source_ai="smoke", reason="remove")["action"] == "delete"
            cli("vault", "move-memories", "--dest", str(directory / "Moved"))
            assert not (directory / "Moved" / "ARCHITECTURE.md").exists()
            assert "Dispersion" in tool("read_note", path="knowledge/prism.md")["body"]
            cli("vault","init","--path",str(directory / "Second"),"--name","Second")
            assert tool("search_memory",query="dispersion") == []
        finally:
            child.stdin.close()
            child.wait(timeout=10)
        for line in child.stdout:
            json.loads(line)
        assert child.returncode == 0
def run_chat(binary, directory):
    """The read-only server for AIs in EditR's own chats."""
    env = dict(os.environ, EDITR_SUPPORT_DIR=str(directory / "Support"))
    def cli(*args):
        return json.loads(subprocess.check_output([binary, *args, "--json"], env=env))["data"]
    cli("vault", "init", "--path", str(directory / "Brain"), "--name", "Demo")
    note = directory / "Brain" / "knowledge" / "optics.md"
    note.parent.mkdir(parents=True, exist_ok=True)
    note.write_text("---\ntype: knowledge\n---\n# Optics\n\n## Facts\n\n- A prism splits light. _(smoke)_\n"
                    "- The prism is in the safe. _(smoke \u00b7 private)_\n")
    cli("sync")
    calls = [("initialize", dict(protocolVersion="2025-11-25", capabilities={}, clientInfo=dict(name="claude-code", version="1"))),
             ("tools/list", {}),
             ("tools/call", dict(name="search_memory", arguments=dict(query="prism"))),
             ("tools/call", dict(name="delete_memory", arguments=dict(path="knowledge/optics.md", source_ai="x", reason="x")))]
    with subprocess.Popen([binary, "mcp", "--chat"], env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as child:
        replies = []
        for number, (method, params) in enumerate(calls):
            child.stdin.write(json.dumps(dict(jsonrpc="2.0", id=number, method=method, params=params)) + "\n")
            if number == 0:
                child.stdin.write(json.dumps(dict(jsonrpc="2.0", method="notifications/initialized", params={})) + "\n")
            child.stdin.flush()
            replies.append(json.loads(child.stdout.readline()))
        child.stdin.close()
        child.wait(timeout=10)
    assert {t["name"] for t in replies[1]["result"]["tools"]} == {"get_brain_overview", "search_memory", "read_note"}
    found = replies[2]["result"]["content"][0]["text"]
    assert "splits light" in found and "safe" not in found, found
    assert "error" in replies[3] or replies[3]["result"].get("isError"), replies[3]
    assert note.exists()
    clients = cli("access", "list")["clients"]
    assert clients["editr chats"] == "normal" and "claude-code" not in clients
with tempfile.TemporaryDirectory() as tmp:
    run(sys.argv[1], Path(tmp))
with tempfile.TemporaryDirectory() as tmp:
    run_chat(sys.argv[1], Path(tmp))
print("MCP stdio passed: initialize, eighteen tools, review, live vault switching, JSON-only stdout")
