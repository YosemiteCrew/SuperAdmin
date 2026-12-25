#!/usr/bin/env bash
# Print the tag for the next release of the checked-out commit.
#
#   bash scripts/ci/release-tag.sh
#
# Releases are named by date: v2026.12.25, then v2026.12.25.2 for a second
# release on the same day. The date is today in UTC, or RELEASE_DATE
# (YYYY.MM.DD) when set.
#
# Exit codes:
#   0  the tag is printed
#   1  the commit already has a release tag; it is named on stderr
#   2  RELEASE_DATE is not a date in the form YYYY.MM.DD
set -uo pipefail

date_part="${RELEASE_DATE:-$(date -u +%Y.%m.%d)}"
if ! [[ "$date_part" =~ ^[0-9]{4}\.[0-9]{2}\.[0-9]{2}$ ]]; then
  echo "RELEASE_DATE must look like 2026.12.25" >&2
  exit 2
fi

existing="$(git tag --points-at HEAD --list 'v[0-9]*' | head -n 1)"
if [ -n "$existing" ]; then
  echo "this commit is already released as ${existing}" >&2
  exit 1
fi

tag="v${date_part}"
n=1
while git rev-parse --verify --quiet "refs/tags/${tag}" >/dev/null; do
  n=$((n + 1))
  tag="v${date_part}.${n}"
done
echo "$tag"
