#!/usr/bin/env bash
# Crea (o reutiliza) las claves de actualización, las apunta en nsh.json y sube a GitHub los
# secretos de la CI. Requiere nsh, jq y gh. Repítelo antes de un año: el certificado caduca.
set -euo pipefail
cd "$(dirname "$0")/.."
repo=Altro31/iga-clima-espacial

# Con otra raíz, las apps ya instaladas no aceptarían ningún paquete más.
if jq -e .updater nsh.json >/dev/null && [ ! -f keys/root.secret ]; then
  echo "nsh.json ya tiene claves: copia aquí tu carpeta keys/ (con root.secret) antes de seguir." >&2
  exit 1
fi
mkdir -p keys
for key in root release update; do
  if [ ! -f "keys/$key.secret" ]; then nsh keygen "keys/$key"; fi
done
nsh certify --root keys/root.secret --key keys/release.pub --apps cu.iga.meteo-importer -o keys/release.cert

jq --arg repo "$repo" --arg pub "$(cat keys/update.pub)" --arg root "$(cat keys/root.pub)" \
  '.updater = {github: $repo, publicKey: $pub, packages: {roots: [$root]}}' nsh.json > nsh.json.tmp
mv nsh.json.tmp nsh.json

gh secret set NSH_RELEASE_KEY -R "$repo" < keys/release.secret
gh secret set NSH_RELEASE_CERT -R "$repo" < keys/release.cert
gh secret set NSH_UPDATE_KEY -R "$repo" < keys/update.secret

echo "Listo. Haz commit de nsh.json. Guarda keys/root.secret fuera de este equipo y no lo compartas."
