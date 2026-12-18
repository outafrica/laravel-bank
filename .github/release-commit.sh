#!/usr/bin/env bash
# Commits the shipped data on top of the commit checked out, and prints the new commit. The
# author, dates and message are fixed, so each job of a release makes the very same commit.
# Needs VERSION, such as 0.1.0, after ship-data.sh has run.
set -euo pipefail
cd "$(dirname "$0")/.."
date=$(jq -r .date data/bank/manifest.json)
name='github-actions[bot]'
email='41898282+github-actions[bot]@users.noreply.github.com'
when=$(git log -1 --format=%cI HEAD)
export GIT_AUTHOR_NAME=$name GIT_COMMITTER_NAME=$name GIT_AUTHOR_EMAIL=$email GIT_COMMITTER_EMAIL=$email
export GIT_AUTHOR_DATE=$when GIT_COMMITTER_DATE=$when
git add -A data/bank go/bankdata rust/bankdata
[ -z "$(git status --porcelain --untracked-files=all | grep -v '^[AM]  \(data/bank\|go/bankdata\|rust/bankdata\)/')" ] ||
  { git status --short; echo "::error::Only the shipped data may change"; exit 1; }
git -c commit.gpgsign=false commit -q -m "Ships the bank data of $date in $VERSION"
git rev-parse HEAD
