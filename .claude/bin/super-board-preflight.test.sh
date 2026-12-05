#!/usr/bin/env bash
# Regression: preflight must handle PR/issue payloads far past the OS argv limit
# (Windows: ~32 KB) — it once failed there with "Argument list too long" (exit 126).
# Runs the real preflight against a stub super-board-github-read.py serving big fixtures.
set -euo pipefail
HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
cp "$HERE/super-board-preflight.sh" "$T/"
cat > "$T/super-board-github-read.py" <<'PY'
import json, sys
kind = sys.argv[sys.argv.index('--kind') + 1]
pad = 'x' * 6000
if kind == 'prs-merged':
    out = [{'number': 100 + i, 'title': f'unrelated work {i}', 'url': 'u', 'body': pad + (' Closes #14' if i == 3 else '')} for i in range(100)]
elif kind == 'prs-open':
    out = [{'number': 300 + i, 'title': f'other thing {i}', 'url': 'u', 'body': pad, 'headRefName': f'b{i}', 'files': [{'path': 'a/b.rs'}]} for i in range(100)]
elif kind == 'issues-closed':
    out = [{'number': 500 + i, 'title': f'old issue {i}', 'body': pad, 'stateReason': 'COMPLETED'} for i in range(100)]
else:
    n = int(sys.argv[-5]) if False else int(sys.argv[sys.argv.index('view') + 1])
    out = {'number': n, 'title': f'brand new feature {n}', 'body': '## Acceptance Criteria\n- works\n'}
print(json.dumps(out))
PY
res=$(bash "$T/super-board-preflight.sh" --repo o/r --issues 14,15)
[ "$(jq -r '."14".verdict' <<<"$res")" = hold ] || { echo "FAIL: #14 should be held (done)"; echo "$res"; exit 1; }
[ "$(jq -r '."15".verdict' <<<"$res")" = proceed ] || { echo "FAIL: #15 should proceed"; echo "$res"; exit 1; }
echo "ok: preflight handles ~1.2 MB of GitHub payload"
