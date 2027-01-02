#!/usr/bin/env bash
# Publishes a Good Boy version through NeonConnect (basicghostlabs.com/v1/updates/goodboy/), which is how installed
# copies update from 4.4.0 on. Each argument is one kind of program:
#   <platform>:<folder with its files>:<program name>:<starter file>:<starter name>
# For each one, the files of the version installs have now are fetched first, so most of them download a small patch.
# Needs: NC (the neonconnect-release program), VERSION, NOTES (a file), NEONCONNECT_RELEASE_KEY,
# NEONCONNECT_ROOT_KEYS, CLOUDFLARE_API_TOKEN (R2 edit), CLOUDFLARE_ACCOUNT_ID. NC_BUCKET defaults to bgl-updates.
# Without the release key it only says so: nothing is published.
# NC_STAGE splits it in two, so a release can be checked in full before anything goes out (both need NC_SITE, a folder):
#   NC_STAGE=prepare  signs and checks everything into NC_SITE, and uploads nothing
#   NC_STAGE=upload   uploads what prepare left in NC_SITE (no arguments needed)
# Without NC_STAGE it does both, one after the other.
set -euo pipefail
stage="${NC_STAGE:-all}"
bucket="${NC_BUCKET:-bgl-updates}"
if [ "$stage" = upload ]; then
  : "${NC_SITE:?}" "${VERSION:?}"
  if [ ! -f "$NC_SITE/stable.json" ]; then echo "Nothing was prepared for automatic updates, so nothing is uploaded."; exit 0; fi
  bash vendor/neonconnect/tools/upload-r2.sh "$NC_SITE" "$bucket" goodboy stable
  echo "Good Boy $VERSION is out for automatic updates."
  exit 0
fi
: "${NC:?}" "${VERSION:?}" "${NOTES:?}"
if [ -z "${NEONCONNECT_RELEASE_KEY:-}" ] || [ -z "${NEONCONNECT_ROOT_KEYS:-}" ]; then
  echo "::warning::NEONCONNECT_RELEASE_KEY or NEONCONNECT_ROOT_KEYS is not set, so this version was not published for automatic updates."
  exit 0
fi
base="https://basicghostlabs.com/v1/updates/goodboy/"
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
# The list can also hold programs published by another build of this version (Windows and Linux build separately).
# Their files are already on the server, not here, so the check would miss them: fetch those for the check, and
# leave them out of the upload.
fetched=()
while read -r url; do
  [ -n "$url" ] && [ ! -e "$out/site/$url" ] || continue
  mkdir -p "$(dirname "$out/site/$url")"
  curl -fsSL --retry 4 "${base}${url}" -o "$out/site/$url"
  fetched+=("$out/site/$url")
done < <(python3 -c 'import json,re,sys; e=json.load(open(sys.argv[1])); print("\n".join(sorted(set(re.findall(r"blobs/[A-Za-z0-9._-]+", e["body"])))))' "$out/site/stable.json")
"$NC" verify --roots "$NEONCONNECT_ROOT_KEYS" --app goodboy --channel stable --out "$out/site"
rm -f "$out/site/keys.json" "${fetched[@]}"
if [ "$stage" = prepare ]; then
  : "${NC_SITE:?}"
  mkdir -p "$NC_SITE" && cp -r "$out/site/." "$NC_SITE/"
  echo "Good Boy $VERSION is signed and checked for automatic updates ($*); not uploaded yet."
  exit 0
fi
bash vendor/neonconnect/tools/upload-r2.sh "$out/site" "$bucket" goodboy stable
echo "Good Boy $VERSION is out for automatic updates ($*)."
