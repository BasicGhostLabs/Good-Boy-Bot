#!/usr/bin/env bash
# Publishes a Good Boy version through NeonConnect (basicghostlabs.com/v1/updates/goodboy/), which is how installed
# copies update from 4.4.0 on. Each argument is one kind of program:
#   <platform>:<folder with its files>:<program name>:<starter file>:<starter name>
# For each one, the files of the version installs have now are fetched first, so most of them download a small patch.
# Needs: NC (the neonconnect-release program), VERSION, NOTES (a file), NEONCONNECT_RELEASE_KEY,
# NEONCONNECT_ROOT_KEYS, CLOUDFLARE_API_TOKEN (R2 edit), CLOUDFLARE_ACCOUNT_ID. NC_BUCKET defaults to bgl-updates.
# Without the release key it only says so: nothing is published.
set -euo pipefail
: "${NC:?}" "${VERSION:?}" "${NOTES:?}"
if [ -z "${NEONCONNECT_RELEASE_KEY:-}" ] || [ -z "${NEONCONNECT_ROOT_KEYS:-}" ]; then
  echo "::warning::NEONCONNECT_RELEASE_KEY or NEONCONNECT_ROOT_KEYS is not set, so this version was not published for automatic updates."
  exit 0
fi
base="https://basicghostlabs.com/v1/updates/goodboy/"
bucket="${NC_BUCKET:-bgl-updates}"
out="$(mktemp -d)"
# what installs have now: the list (so its pulled-back versions are kept) and each program's files, for patches
for spec in "$@"; do
  IFS=: read -r plat _ _ _ _ <<<"$spec"
  "$NC" pull --base "$base" --app goodboy --channel stable --platform "$plat" --to "$out/prev-$plat" --out "$out/site"
done
for spec in "$@"; do
  IFS=: read -r plat dir entry starter starter_name <<<"$spec"
  from=(); [ -d "$out/prev-$plat" ] && from=(--from "$out/prev-$plat")
  "$NC" publish --app goodboy --channel stable --version "$VERSION" --platform "$plat" --dir "$dir" --entry "$entry" \
    --starter "$starter" --starter-name "$starter_name" "${from[@]}" --notes "$NOTES" --out "$out/site"
done
# the check below needs the published keys.json (signed by a root key, which never leaves the owner's drive). It is
# taken from the update server, the same file installed copies read, and not uploaded again.
curl -fsSL --retry 4 "${base}keys.json" -o "$out/site/keys.json"
"$NC" verify --roots "$NEONCONNECT_ROOT_KEYS" --app goodboy --channel stable --out "$out/site"
rm -f "$out/site/keys.json"
bash vendor/neonconnect/tools/upload-r2.sh "$out/site" "$bucket" goodboy stable
echo "Good Boy $VERSION is out for automatic updates ($*)."
