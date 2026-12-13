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
