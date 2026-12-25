#!/usr/bin/env bash
# List the commits one branch has that another lacks.
#
#   bash scripts/ci/branch-drift.sh <ahead-ref> <base-ref>
#
# Changes reach `main` through `dev`, so `dev` should always contain everything
# on `main`. This prints each commit on <ahead-ref> that <base-ref> does not
# have and fails when there is one. Merge commits are skipped: merging `dev`
# into `main` leaves a merge commit on `main` that carries no change of its own.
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

if [ -z "$missing" ]; then
  echo "${BASE_REF} has every change that is on ${AHEAD_REF}."
  exit 0
fi

count="$(printf '%s\n' "$missing" | wc -l | tr -d ' ')"
echo "${AHEAD_REF} has ${count} commit(s) that ${BASE_REF} lacks:"
printf '%s\n' "$missing"
echo "Merge ${AHEAD_REF} into ${BASE_REF} to bring them back together."
exit 1
