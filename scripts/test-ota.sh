#!/usr/bin/env bash
# Prueba ota-setup.sh y ota-release.sh en una copia aparte, con `nsh` y `gh` de mentira:
# no crea claves reales ni sube nada. Requiere jq.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -rf "${work:?}"' EXIT
export LOG="$work/llamadas" PATH="$work/bin:$PATH"

mkdir "$work/bin"
cat > "$work/bin/nsh" <<'FAKE'
#!/usr/bin/env bash
echo "nsh $*" >> "$LOG"
if [ "$1" = certify ]; then echo secreto-cert > "${@: -1}"; fi
if [ "$1" = keygen ]; then echo secreto > "$2.secret"; echo "publica-$(basename "$2")" > "$2.pub"; fi
FAKE
cat > "$work/bin/gh" <<'FAKE'
#!/usr/bin/env bash
echo "gh $* <$(cat)" >> "$LOG"
FAKE
chmod +x "$work/bin/nsh" "$work/bin/gh"

fail() { echo "FALLO: $*" >&2; cat "$LOG" >&2 || true; exit 1; }
called() { grep -q -- "$1" "$LOG" || fail "no se llamó: $1"; }
not_called() { ! grep -q -- "$1" "$LOG" || fail "no debía llamarse: $1"; }

# Una app nueva, sin actualizaciones.
fresh() {
  rm -rf "$work/app"; : > "$LOG"
  mkdir -p "$work/app/scripts" "$work/app/dist"
  cp "$here"/ota-*.sh "$work/app/scripts/"
  echo '{"name":"x","version":"0.1.0","build":1}' > "$work/app/nsh.json"
  cd "$work/app"
}
release() { NSH_RELEASE_KEY=k NSH_RELEASE_CERT=c NSH_UPDATE_KEY=u GITHUB_REPOSITORY=o/r bash scripts/ota-release.sh v1.2.3 7; }

# --- publicar ---
fresh
release | grep -q 'sin actualizaciones' || fail "sin updater debe avisar"
not_called nsh
[ "$(jq -r .version nsh.json)" = 0.1.0 ] || fail "sin updater no se toca nsh.json"

fresh
jq '.updater = {}' nsh.json > n && mv n nsh.json
touch dist/IGA-Meteo-Importer-a.apk dist/IGA-Meteo-Importer-a.tar.gz
release
[ "$(jq -r '"\(.version) \(.build)"' nsh.json)" = "1.2.3 7" ] || fail "versión y build del tag"
[ ! -e dist/IGA-Meteo-Importer-a.apk ] || fail "sin keystore el APK no va"
called 'nsh publish .*-o dist/iga-meteo-importer-7.nshpkg'
called 'nsh update-manifest dist/IGA-Meteo-Importer-a.tar.gz .*--base-url https://github.com/o/r/releases/download/v1.2.3'
not_called '--previous'

fresh
jq '.updater = {}' nsh.json > n && mv n nsh.json
mkdir previous
touch dist/IGA-Meteo-Importer-a.apk previous/x.nshpkg previous/IGA-Meteo-Importer-o.tar.gz previous/IGA-Meteo-Importer-o.zip
HAS_ANDROID_KEYSTORE=true release
[ -e dist/IGA-Meteo-Importer-a.apk ] || fail "con keystore el APK va"
called '--previous-package previous/x.nshpkg'
called '--previous previous/IGA-Meteo-Importer-o.tar.gz'
called '--previous previous/IGA-Meteo-Importer-o.zip'

fresh
jq '.updater = {}' nsh.json > n && mv n nsh.json
if bash scripts/ota-release.sh v1.2.3 7 2>/dev/null; then fail "sin claves debe fallar"; fi
not_called 'nsh publish'

# --- activar ---
fresh
bash scripts/ota-setup.sh > /dev/null
[ "$(grep -c 'nsh keygen' "$LOG")" = 3 ] || fail "tres claves nuevas"
called 'nsh certify .*--apps cu.iga.meteo-importer'
[ "$(jq -r '.updater | "\(.github) \(.publicKey) \(.packages.roots[0])"' nsh.json)" = "Altro31/iga-clima-espacial publica-update publica-root" ] || fail "updater en nsh.json"
[ "$(grep -c 'gh secret set NSH_.*<secreto' "$LOG")" = 3 ] || fail "tres secretos"
not_called 'root.secret <'

: > "$LOG"
bash scripts/ota-setup.sh > /dev/null # repetirlo reutiliza las claves
not_called 'nsh keygen'
called 'nsh certify'

rm -rf keys; : > "$LOG"
if bash scripts/ota-setup.sh 2> err; then fail "con otra raíz las apps instaladas no aceptarían nada"; fi
grep -q root.secret err || fail "debe decir qué falta"
not_called nsh
not_called gh

echo "Scripts de actualización: bien"
