#!/bin/bash
# Fails if anything in crates/core/saved, apart from its README, was edited, renamed or removed
# since a commit, instead of only added. Usage: check-saved-formats.sh BASE [HEAD]
#
# Each commit is checked by itself too. An added sample that a later commit of the same pull
# request changes may have been used with real data in between.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

base=$1
head=${2:-HEAD}
files=(-- crates/core/saved ':!crates/core/saved/README.md')
# Everything but additions. Without looking for renames, one is a removal and an addition.
options=(--no-renames --diff-filter=a --name-status)

changed=$(
  git log --no-merges --format='%nIn %h %s:' "${options[@]}" "$base..$head" "${files[@]}"
  git diff "${options[@]}" "$base...$head" "${files[@]}"
)
if [ -n "$changed" ]; then
  echo "Saved formats can only be added to, because people have files in the old ones."
  echo "See crates/core/saved/README.md."
  echo "$changed"
  exit 1
fi
