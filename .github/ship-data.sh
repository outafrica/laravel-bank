#!/usr/bin/env bash
# Puts a data release in the package: unpacked in data/bank for PHP, and as the archive and its
# signature in go/bankdata and rust/bankdata, which Go and Rust embed. Takes the folder holding
# the release's bank-data.tar.gz, manifest.json and manifest.json.sig, already verified.
set -euo pipefail
cd "$(dirname "$0")/.."
from=$1
fail() { echo "::error::$1"; exit 1; }

# The signature vouches for the files; this keeps tar from writing anywhere else.
tar -tzf "$from/bank-data.tar.gz" | grep -Ev '^(\./)?[A-Za-z0-9_-][A-Za-z0-9._/-]*$|^\./$' | grep -q . &&
  fail "bank-data.tar.gz holds an unsafe name"
tar -tzf "$from/bank-data.tar.gz" | grep -Eq '(^|/)\.\.(/|$)' && fail "bank-data.tar.gz holds a name with .."

rm -rf data/bank.new
mkdir data/bank.new
tar -xzf "$from/bank-data.tar.gz" -C data/bank.new --no-same-owner --no-same-permissions
cmp "$from/manifest.json" data/bank.new/manifest.json || fail "The archive's manifest isn't the release's"
cp "$from/manifest.json.sig" data/bank.new/
cp data/bank/README.md data/bank.new/
rm -rf data/bank
mv data/bank.new data/bank
for folder in go/bankdata rust/bankdata; do
  cp "$from/bank-data.tar.gz" "$from/manifest.json.sig" "$folder/"
done
echo "Shipped the data of $(jq -r .date data/bank/manifest.json)"
