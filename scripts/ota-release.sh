#!/usr/bin/env bash
# Añade a dist/ el paquete OTA, latest.json firmado y los parches desde previous/ (el release
# anterior). Lo usa la CI: scripts/ota-release.sh <tag> <build>, con GITHUB_REPOSITORY,
# NSH_RELEASE_KEY, NSH_RELEASE_CERT, NSH_UPDATE_KEY y HAS_ANDROID_KEYSTORE.
set -euo pipefail
tag=$1 build=$2 version=${1#v}
if ! jq -e .updater nsh.json >/dev/null; then
  echo 'nsh.json no tiene "updater": release sin actualizaciones (ver README.md)'
  exit 0
fi
jq --arg version "$version" --argjson build "$build" '.version = $version | .build = $build' nsh.json > nsh.json.tmp
mv nsh.json.tmp nsh.json

# Sin tu keystore cada APK lleva una clave de depuración distinta y Android no deja instalarla encima.
if [ "${HAS_ANDROID_KEYSTORE:-}" != true ]; then rm -f dist/IGA-Meteo-Importer-*.apk; fi

keys=$(mktemp -d)
trap 'rm -rf "${keys:?}"' EXIT
printf '%s\n' "$NSH_RELEASE_KEY" > "$keys/release.secret"
printf '%s\n' "$NSH_RELEASE_CERT" > "$keys/release.cert"
printf '%s\n' "$NSH_UPDATE_KEY" > "$keys/update.secret"
printf 'IGA Meteo Importer %s\n' "$version" > "$keys/notes.md"

package="dist/iga-meteo-importer-$build.nshpkg"
nsh publish --key "$keys/release.secret" --cert "$keys/release.cert" -o "$package"

# Descargas reducidas: parches desde el release anterior, si tiene paquetes.
shopt -s nullglob
previous=()
for file in previous/*.nshpkg; do previous+=(--previous-package "$file"); done
for file in previous/IGA-Meteo-Importer-*.{tar.gz,zip}; do previous+=(--previous "$file"); done

nsh update-manifest dist/IGA-Meteo-Importer-* ${previous[@]+"${previous[@]}"} \
  --package "$package" --notes "$keys/notes.md" --key "$keys/update.secret" -o dist \
  --base-url "https://github.com/$GITHUB_REPOSITORY/releases/download/$tag"
