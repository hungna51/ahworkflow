#!/usr/bin/env bash
# Regression: a malformed `gh` call the caller wrote (gh refuses it locally, before any network) must fail
# that one call with exit 64 and the valid form, and must NOT write github-halt.json. It once halted the
# whole run when a lane agent paired `--slurp` with `--jq` while reading PR review comments.
# A call that fails for any other reason (here: an unreachable host) must still halt.
# Uses the real `gh` and the real helper; no network is needed for either case.
set -euo pipefail
HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
PY=${PYTHON:-python3}
T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
export SB_GITHUB_HALT_FILE="$T/halt.json" SB_GITHUB_RETRY_DELAY=0

run() { "$PY" "$HERE/super-board-github-read.py" --kind "$1" -- api repos/o/r/pulls/7/comments --paginate "${@:2}" 2>"$T/err" && echo 0 || echo $?; }

for kind in json comments; do
  rc=$(run "$kind" --slurp --jq '.[]')
  [ "$rc" = 64 ] || { echo "FAIL: $kind usage error exited $rc, want 64"; cat "$T/err"; exit 1; }
  [ ! -e "$T/halt.json" ] || { echo "FAIL: $kind usage error wrote the halt file"; exit 1; }
  grep -q 'Valid form' "$T/err" || { echo "FAIL: $kind usage error did not quote the valid form"; cat "$T/err"; exit 1; }
done

rc=$(GH_HOST=outage.invalid GH_ENTERPRISE_TOKEN=x run json --slurp)
[ "$rc" = 79 ] && [ -e "$T/halt.json" ] || { echo "FAIL: an unreachable host must still halt (rc=$rc)"; cat "$T/err"; exit 1; }
echo "ok: usage errors fail one call, other failures still halt"

# Regression: gh output is UTF-8; decoding it with the machine code page (cp932 on a Japanese Windows) crashed the
# wave planner on a PR body with Vietnamese text. The helper must decode gh's output and write its own as UTF-8.
SB_GITHUB_HALT_FILE="$T/utf8-halt.json" "$PY" - "$HERE" <<'PYEOF'
import importlib.util, json, subprocess, sys
spec = importlib.util.spec_from_file_location('ghr', sys.argv[1] + '/super-board-github-read.py')
m = importlib.util.module_from_spec(spec); spec.loader.exec_module(m)
seen = {}
def fake(cmd, **kw):
    seen.update(kw)
    return subprocess.CompletedProcess(cmd, 0, stdout=json.dumps({'title': 'Tiếng Việt ✨'}, ensure_ascii=False), stderr='')
m.subprocess.run = fake
m.read(['issue', 'view', '1', '--json', 'title'], 'json')
assert seen.get('encoding') == 'utf-8', f"gh output must be decoded as UTF-8, got {seen.get('encoding')!r}"
m.utf8_streams()
assert sys.stdout.encoding.lower().replace('-', '') == 'utf8', f'stdout encoding is {sys.stdout.encoding}'
print('ok: gh output is decoded and written as UTF-8')
PYEOF

# Regression: a read of a path that does not exist on a ref (gh: HTTP 404 on a `contents/` endpoint) is the caller's
# wrong guess, not an outage: it fails that call only. A 404 on issue, PR or graphql reads still halts.
SB_GITHUB_HALT_FILE="$T/contents-halt.json" "$PY" - "$HERE" <<'PYEOF'
import importlib.util, os, subprocess, sys
spec = importlib.util.spec_from_file_location('ghr', sys.argv[1] + '/super-board-github-read.py')
m = importlib.util.module_from_spec(spec); spec.loader.exec_module(m)
m.subprocess.run = lambda cmd, **kw: subprocess.CompletedProcess(cmd, 1, stdout='', stderr='gh: Not Found (HTTP 404)')
os.environ['SB_GITHUB_RETRY_DELAY'] = '0'
try:
    m.read(['api', 'repos/o/r/contents/crates/x/src/ai?ref=main', '--jq', '.'], 'json')
    raise SystemExit('FAIL: a 404 on contents/ should have raised')
except ValueError as e:
    assert 'Valid form' in str(e) and 'contents' in str(e), f'no hint in: {e}'
assert not os.path.exists(m.halt_path()), 'a contents/ 404 wrote the halt file'
try:
    m.read(['issue', 'view', '1', '--json', 'number'], 'json')
    raise SystemExit('FAIL: a 404 on an issue read should still halt')
except m.ReadHalted:
    pass
assert os.path.exists(m.halt_path()), 'a 404 on an issue read must write the halt file'
print('ok: a missing contents/ path fails one call, other 404s still halt')
PYEOF

# Regression: any REST `gh api` read answering HTTP 404 (a lane guessing an endpoint, e.g. `repos/o/r/search/code`
# instead of `search/code`) is the caller's wrong guess: it fails that call only. A 404 on `issue view`, `pr view`
# or GraphQL means the repo itself is unreachable and still halts.
SB_GITHUB_HALT_FILE="$T/rest-halt.json" "$PY" - "$HERE" <<'PYEOF'
import importlib.util, os, subprocess, sys
spec = importlib.util.spec_from_file_location('ghr', sys.argv[1] + '/super-board-github-read.py')
m = importlib.util.module_from_spec(spec); spec.loader.exec_module(m)
m.subprocess.run = lambda cmd, **kw: subprocess.CompletedProcess(cmd, 1, stdout='', stderr='gh: Not Found (HTTP 404)')
os.environ['SB_GITHUB_RETRY_DELAY'] = '0'
try:
    m.read(['api', 'repos/o/r/search/code?q=redact+repo:o/r'], 'json')
    raise SystemExit('FAIL: a 404 on a REST api read should have raised')
except ValueError as e:
    assert 'Valid form' in str(e), f'no hint in: {e}'
assert not os.path.exists(m.halt_path()), 'a REST 404 wrote the halt file'
for args in (['issue', 'view', '1', '--json', 'number'], ['api', 'graphql', '-f', 'query=query { viewer { login } }']):
    if os.path.exists(m.halt_path()): os.remove(m.halt_path())
    try:
        m.read(args, 'json')
        raise SystemExit(f'FAIL: a 404 on {args[:2]} should still halt')
    except m.ReadHalted:
        pass
    assert os.path.exists(m.halt_path()), f'a 404 on {args[:2]} must write the halt file'
print('ok: a REST api 404 fails one call; issue view and graphql 404s still halt')
PYEOF

# Regression: `gh project item-list` with no project number or --owner answers "owner is required when not running
# interactively" (and `accepts N arg(s)` style messages for other missing arguments). That is the caller's malformed
# read, not an outage: it fails that call only.
SB_GITHUB_HALT_FILE="$T/usage-halt.json" "$PY" - "$HERE" <<'PYEOF'
import importlib.util, os, subprocess, sys
spec = importlib.util.spec_from_file_location('ghr', sys.argv[1] + '/super-board-github-read.py')
m = importlib.util.module_from_spec(spec); spec.loader.exec_module(m)
os.environ['SB_GITHUB_RETRY_DELAY'] = '0'
for text in ('owner is required when not running interactively', 'accepts 1 arg(s), received 0',
             'requires at least 1 arg(s), only received 0', 'project number is required when not running interactively'):
    m.subprocess.run = lambda cmd, t=text, **kw: subprocess.CompletedProcess(cmd, 1, stdout='', stderr=t)
    try:
        m.read(['project', 'item-list'], 'json')
        raise SystemExit(f'FAIL: {text!r} should have raised')
    except ValueError as e:
        assert 'Valid form' in str(e), f'no hint in: {e}'
    assert not os.path.exists(m.halt_path()), f'{text!r} wrote the halt file'
print('ok: gh usage errors about missing arguments fail one call')
PYEOF

# Regression: `gh pr checks` exits 8 while CI is still running. That is "pending", not a failure: the read succeeds and
# still prints the check list. Exit 1 on `pr checks`, and exit 8 on any other command, still halt.
SB_GITHUB_HALT_FILE="$T/checks-halt.json" "$PY" - "$HERE" <<'PYEOF'
import importlib.util, os, subprocess, sys
spec = importlib.util.spec_from_file_location('ghr', sys.argv[1] + '/super-board-github-read.py')
m = importlib.util.module_from_spec(spec); spec.loader.exec_module(m)
os.environ['SB_GITHUB_RETRY_DELAY'] = '0'
LIST = 'scope\tpass\t5s\tu\ncheck\tpending\t0\tu\nlint\tpass\t9s\tu\n'
m.subprocess.run = lambda cmd, **kw: subprocess.CompletedProcess(cmd, 8, stdout=LIST, stderr='')
out, _ = m.read(['pr', 'checks', '268'], 'json')
assert out == LIST, f'check list lost: {out!r}'
assert not os.path.exists(m.halt_path()), 'exit 8 on pr checks wrote the halt file'
for args, code in ((['pr', 'checks', '268'], 1), (['issue', 'view', '1', '--json', 'number'], 8)):
    m.subprocess.run = lambda cmd, c=code, **kw: subprocess.CompletedProcess(cmd, c, stdout='', stderr='boom')
    if os.path.exists(m.halt_path()): os.remove(m.halt_path())
    try:
        m.read(args, 'json')
        raise SystemExit(f'FAIL: exit {code} on {args[:2]} should still halt')
    except m.ReadHalted:
        pass
    assert os.path.exists(m.halt_path()), f'exit {code} on {args[:2]} must write the halt file'
print('ok: pr checks exit 8 (pending) succeeds; other failures still halt')
PYEOF

# Regression: `gh pr checks` exits 1 with "no [required ]checks reported" on stderr when a PR has no CI checks.
# That means "no CI", not a failure or outage: the read succeeds without halting (returning [] for --json).
# Exit 1 with any other message on `pr checks`, or "no checks reported" on another command, still halts.
SB_GITHUB_HALT_FILE="$T/no-checks-halt.json" "$PY" - "$HERE" <<'PYEOF'
import importlib.util, os, subprocess, sys
spec = importlib.util.spec_from_file_location('ghr', sys.argv[1] + '/super-board-github-read.py')
m = importlib.util.module_from_spec(spec); spec.loader.exec_module(m)
os.environ['SB_GITHUB_RETRY_DELAY'] = '0'
MSG = "no checks reported on the 'chore/issue-485' branch\n"
m.subprocess.run = lambda cmd, **kw: subprocess.CompletedProcess(cmd, 1, stdout='', stderr=MSG)
out, val = m.read(['pr', 'checks', '486'], 'json')
assert out == MSG and val is None, f'unexpected no-checks output: {out!r}, {val!r}'
assert not os.path.exists(m.halt_path()), 'no-checks on pr checks wrote the halt file'
out, val = m.read(['pr', 'checks', '486', '--json', 'name,state'], 'json')
assert out == '[]\n' and val == [], f'unexpected --json no-checks output: {out!r}, {val!r}'
assert not os.path.exists(m.halt_path()), 'no-checks --json on pr checks wrote the halt file'
REQ_MSG = "no required checks reported on the 'chore/issue-485' branch\n"
m.subprocess.run = lambda cmd, **kw: subprocess.CompletedProcess(cmd, 1, stdout='', stderr=REQ_MSG)
out, _ = m.read(['pr', 'checks', '486', '--required'], 'json')
assert out == REQ_MSG, f'unexpected no-required-checks output: {out!r}'
assert not os.path.exists(m.halt_path()), 'no-required-checks on pr checks wrote the halt file'
for args, stderr in ((['pr', 'checks', '486'], 'check failed'), (['issue', 'view', '1', '--json', 'number'], MSG)):
    m.subprocess.run = lambda cmd, err=stderr, **kw: subprocess.CompletedProcess(cmd, 1, stdout='', stderr=err)
    if os.path.exists(m.halt_path()): os.remove(m.halt_path())
    try:
        m.read(args, 'json')
        raise SystemExit(f'FAIL: exit 1 ({stderr!r}) on {args[:2]} should still halt')
    except m.ReadHalted:
        pass
    assert os.path.exists(m.halt_path()), f'exit 1 ({stderr!r}) on {args[:2]} must write the halt file'
print('ok: pr checks with no checks reported succeeds; other failures still halt')
PYEOF
