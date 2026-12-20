#!/usr/bin/env bash
# Uploads what `neonconnect-release publish` wrote to a Cloudflare R2 bucket, in the order that keeps apps safe:
# new files first, then the old list is kept as <channel>.prev.json (for gradual rollouts), then the new list.
#   tools/upload-r2.sh <out dir> <bucket> <app> <channel>
# Needs CLOUDFLARE_API_TOKEN (R2 edit) and CLOUDFLARE_ACCOUNT_ID, and npx (wrangler).
set -euo pipefail
out="$1" bucket="$2" app="$3" channel="$4"
put() { npx --yes wrangler@4 r2 object put "$bucket/neonconnect/$1" --file "$2" --remote >/dev/null; echo "uploaded neonconnect/$1"; }

if [ -d "$out/blobs" ]; then
  for f in "$out"/blobs/*; do put "$app/blobs/$(basename "$f")" "$f"; done
fi
[ -f "$out/keys.json" ] && put "keys.json" "$out/keys.json"
tmp="$(mktemp)"
if npx --yes wrangler@4 r2 object get "$bucket/neonconnect/$app/$channel.json" --file "$tmp" --remote >/dev/null 2>&1; then
  if ! cmp -s "$tmp" "$out/$channel.json"; then put "$app/$channel.prev.json" "$tmp"; fi
fi
rm -f "$tmp"
put "$app/$channel.json" "$out/$channel.json"
