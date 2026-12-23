#!/bin/bash
# Talks to `corvus mcp` as an agent does, with notes in a temporary folder.
# Usage: tests/session.sh path/to/corvus
set -e
P=${1:?usage: tests/session.sh path/to/corvus}
D=$(mktemp -d "${TMPDIR:-/tmp}/corvus-session.XXXXXX")
trap 'rm -rf "$D"' EXIT
# HOME too, so that nothing can fall back to the real ~/.corvus
HOME="$D" CORVUS_HOME="$D/corvus" python3 -I - "$P" "$D/corvus" <<'PY'
import json, os, signal, subprocess, sys

program, home = sys.argv[1:]
signal.alarm(30)  # a server that never answers must not hang the test
server = subprocess.Popen([program, "mcp", "test"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
failed, count = False, 0

def ask(method, params):
    global count
    count += 1
    try:
        server.stdin.write(json.dumps({"jsonrpc": "2.0", "id": count, "method": method, "params": params}) + "\n")
        server.stdin.flush()
        reply = json.loads(server.stdout.readline())
        return reply["result"] if reply["id"] == count else {}
    except (OSError, ValueError, KeyError):
        return {}

def tool(name, args):
    result = ask("tools/call", {"name": name, "arguments": args})
    return result["content"][0]["text"] if result.get("isError") is False else ""

def check(name, ok):
    global failed
    failed |= not ok
    print("ok  " if ok else "FAIL", name, flush=True)

check("initialize", ask("initialize", {"protocolVersion": "2025-06-18"}).get("serverInfo", {}).get("name") == "corvus")
names = {t["name"] for t in ask("tools/list", {}).get("tools", [])}
check("tools/list", names == {"memory_search", "memory_read", "memory_save", "memory_delete"})
saved = tool("memory_save", {"title": "Session test", "text": "the raven keeps a stone"})
check("save a note", saved == "Saved as session-test" and os.path.isfile(os.path.join(home, "notes", "session-test.md")))
check("search finds it", "session-test | Session test |" in tool("memory_search", {"query": "raven"}))
check("read it back", tool("memory_read", {"id": "session-test"}).endswith("\n\nthe raven keeps a stone"))

server.kill()
sys.exit(failed)
PY
