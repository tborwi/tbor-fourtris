#!/usr/bin/env bash
# PRIVATE family build for one house: Windows zip + Linux tarball WITH the private photo faces and a hub.txt
# (Fourtris Hub url + a new key for that house), so its scores pool with ours and Google sign-in works.
#   scripts/family-build.sh "Grandma's House"   -> dist/family/<slug>/fourtris-<slug>-{windows.zip,linux.tar.gz}
# Never upload these anywhere public: they hold family photos and the house key. Send them directly (ntfy, Drive).
# Run on the hub machine. Revoke a house: delete its line in the hub keys.tsv (no restart needed).
set -euo pipefail
house=${1:?usage: family-build.sh "<house name>"}
cd "$(dirname "$0")/.."
[ -f private/faces.rs ] || { echo "private/faces.rs missing: this would be the public build" >&2; exit 1; }
keys=${HUB_KEYS:-$HOME/fourtris-hub/data/keys.tsv}
url=${HUB_URL:-$(cat "$HOME/fourtris-hub/url.txt")}
key=$(awk -F'\t' -v h="$house" '$2==h{print $1}' "$keys")
if [ -z "$key" ]; then
  key=$(python3 -c 'import secrets;print(secrets.token_urlsafe(18))')
  printf '%s\t%s\n' "$key" "$house" >> "$keys"
fi
slug=$(echo "$house" | tr 'A-Z' 'a-z' | tr -c 'a-z0-9\n' '-' | sed 's/--*/-/g; s/^-//; s/-$//')
bash scripts/build-windows.sh --no-test >/dev/null
bash scripts/build-linux.sh >/dev/null
out=dist/family/$slug; rm -rf "$out"; mkdir -p "$out"
hub=$(printf 'url=%s\nkey=%s\n' "$url" "$key")
cp -r dist/fourtris-windows "$out/fourtris"; printf '%s\n' "$hub" > "$out/fourtris/hub.txt"
(cd "$out" && zip -qr "fourtris-$slug-windows.zip" fourtris && rm -rf fourtris)
cp -r dist/fourtris-linux "$out/fourtris"; printf '%s\n' "$hub" > "$out/fourtris/hub.txt"
(cd "$out" && tar czf "fourtris-$slug-linux.tar.gz" fourtris && rm -rf fourtris)
chmod 600 "$out"/*
ls -l "$out"
