#!/usr/bin/env bash
# Signs a release's list of checksums, so that the game installs only what
# we published (crates/client/src/update.rs checks it).
#
#   RELEASE_SIGNING_KEY="$(cat key.pem)" tools/sign_release.sh v1.2.3 FOLDER
#
# FOLDER has the release's sha256.sum; sha256.sum.sig is written beside it.
# While crates/client/release-key.txt has no key there is nothing to do. With
# one, a missing or a different private key stops the release: the players'
# games would refuse it.
set -euo pipefail

tag=$1
dir=$2
root=$(cd "$(dirname "$0")/.." && pwd)
public=$(sed 's/#.*//' "$root/crates/client/release-key.txt" | tr -d ' \t\r' | grep -m1 . || true)

if [[ -z "$public" ]]; then
  echo "No key in crates/client/release-key.txt: the release goes unsigned."
  exit 0
fi
if [[ -z "${RELEASE_SIGNING_KEY:-}" ]]; then
  echo "::error::The game expects signed releases, but the secret RELEASE_SIGNING_KEY is missing (docs/RELEASING.md, Signing)."
  exit 1
fi

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
umask 077
printf '%s\n' "$RELEASE_SIGNING_KEY" > "$work/key.pem"
openssl pkey -in "$work/key.pem" -pubout -out "$work/public.pem"
own=$(openssl pkey -in "$work/key.pem" -pubout -outform DER | tail -c 32 | od -An -v -tx1 | tr -d ' \n')
if [[ "$own" != "${public,,}" ]]; then
  echo "::error::RELEASE_SIGNING_KEY isn't the private half of the first key in crates/client/release-key.txt."
  exit 1
fi

{ printf 'Snook Legend %s\n' "$tag"; cat "$dir/sha256.sum"; } > "$work/message"
openssl pkeyutl -sign -rawin -inkey "$work/key.pem" -in "$work/message" -out "$work/signature"
openssl pkeyutl -verify -rawin -pubin -inkey "$work/public.pem" -in "$work/message" -sigfile "$work/signature"
od -An -v -tx1 "$work/signature" | tr -d ' \n' > "$work/hex"
umask 022
{ cat "$work/hex"; echo; } > "$dir/sha256.sum.sig"
echo "Signed $tag."
