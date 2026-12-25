#!/usr/bin/env bash
# List the commits one branch has that another lacks.
#
#   bash scripts/ci/branch-drift.sh <ahead-ref> <base-ref>
#
# Changes reach `main` through `dev`, so `dev` should always contain everything
# on `main`. This prints each commit on <ahead-ref> that <base-ref> does not
# have and fails when there is one. A merge commit is skipped only when it
# carries no change of its own: merging `dev` into `main` leaves such a commit
# on `main`. A merge whose content differs from what merging its two parents
# gives, because a conflict was resolved or a file was edited in it, is listed.
#
# Exit codes:
#   0  <base-ref> has every change that is on <ahead-ref>
#   1  at least one commit is missing; each is printed as "<sha> <subject>"
#   2  wrong usage, or a ref that does not resolve
set -uo pipefail

if [ "$#" -ne 2 ]; then
  echo "usage: $0 <ahead-ref> <base-ref>" >&2
  exit 2
fi
AHEAD_REF="$1"
BASE_REF="$2"

for ref in "$AHEAD_REF" "$BASE_REF"; do
  if ! git rev-parse --verify --quiet "${ref}^{commit}" >/dev/null; then
    echo "unknown ref: ${ref}" >&2
    exit 2
  fi
done

if ! missing="$(git log --no-merges --format='%h %s' "${BASE_REF}..${AHEAD_REF}")"; then
  echo "could not compare ${AHEAD_REF} with ${BASE_REF}" >&2
  exit 2
fi

if ! merges="$(git rev-list --merges "${BASE_REF}..${AHEAD_REF}")"; then
  echo "could not compare ${AHEAD_REF} with ${BASE_REF}" >&2
  exit 2
fi
for merge in $merges; do
  # More than two parents, a conflict, or a different result all count as a change.
  if [ "$(git rev-list --parents -n 1 "$merge" | wc -w | tr -d ' ')" -eq 3 ] &&
    clean="$(git merge-tree --write-tree "${merge}^1" "${merge}^2" 2>/dev/null)" &&
    [ "$clean" = "$(git rev-parse "${merge}^{tree}")" ]; then
    continue
  fi
  missing="${missing:+${missing}
}$(git log -1 --format='%h %s' "$merge")"
done

if [ -z "$missing" ]; then
  echo "${BASE_REF} has every change that is on ${AHEAD_REF}."
  exit 0
fi

count="$(printf '%s\n' "$missing" | wc -l | tr -d ' ')"
echo "${AHEAD_REF} has ${count} commit(s) that ${BASE_REF} lacks:"
printf '%s\n' "$missing"
echo "Merge ${AHEAD_REF} into ${BASE_REF} to bring them back together."
exit 1
