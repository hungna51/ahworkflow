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
