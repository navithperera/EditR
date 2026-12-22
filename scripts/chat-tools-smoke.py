"""Check the actual per-turn tool lists and refusals without opening an app port."""
import json
import os
import subprocess
import sys
import tempfile
import uuid


def check(binary, root, mode, expected, port):
    env = dict(os.environ, EDITR_SUPPORT_DIR=root, EDITR_HOOKS_HOME=root,
               EDITR_USR_PORT=port, EDITR_USR_MODE=mode)
    init = dict(protocolVersion="2025-11-25", capabilities={},
                clientInfo=dict(name="Chat isolation test", version="1"))
    messages = [
        dict(id=1, method="initialize", params=init),
        dict(method="notifications/initialized", params={}),
        dict(id=2, method="tools/list", params={}),
    ]
    # Unknown tools must be rejected even when called directly by name.
    for name in {"chat_lookup", "chat_edit"} - expected:
        args = ({"name": "meeting:roles"} if name == "chat_lookup" else
                {"path": os.path.join(root, "sample.txt"), "text": "fixture"})
        messages.append(dict(id=len(messages), method="tools/call",
                             params=dict(name=name, arguments=args)))
    lines = "".join(json.dumps(dict(jsonrpc="2.0", **m)) + "\n" for m in messages)
    run = subprocess.run([binary, "computer"], env=env, input=lines, text=True,
                         stdout=subprocess.PIPE, check=True, timeout=15)
    replies = {r["id"]: r for r in map(json.loads, run.stdout.splitlines()) if "id" in r}
    names = {t["name"] for t in replies[2]["result"]["tools"]}
    if expected:
        assert names == expected, (mode, names)
    else:
        assert not names.intersection({"chat_lookup", "chat_edit"})
    for request in messages[3:]:
        reply = replies[request["id"]]
        assert "error" in reply or reply["result"].get("isError"), reply


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as directory:
        for mode, allowed in [("chat_reference", {"chat_lookup"}), ("chat_files", {"chat_edit"}),
                              ("chat_both", {"chat_lookup", "chat_edit"})]:
            check(sys.argv[1], directory, mode, allowed, str(uuid.uuid4()))
            check(sys.argv[1], directory, mode, set(), "invalid")
    print("Chat tool isolation passed")
