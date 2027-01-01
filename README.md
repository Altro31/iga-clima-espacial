# IGA Meteo Importer

App en [Native Shell](https://nsh.dev) (NSH 0.12) que lleva los datos de la estación meteorológica a Postgres (`stations_metrics`). Sustituye a `Bash/meteo_daily_data_processing_15.sh` (ver [`docs/AUDITORIA_SCRIPT.md`](docs/AUDITORIA_SCRIPT.md)).

- **Entrada:** `AAAA-MM-DD.txt` de la estación o cualquier `.csv` (si no se puede usar, se explica por qué). Admite varios archivos y una carpeta vigilada.
- **Cola local (SQLite):** acumula los datos si no hay conexión y los envía al volver, de forma automática o con el botón «Enviar pendientes».
- **Resolución:** un registro por hora (por defecto; la estación mide cada 5 s) u original.
- **Subida:** una transacción por día, sin duplicados (solo filas nuevas).
- **Ayuda:** icono «?» en cada sección y guía «¿Cómo funciona?».
- **Interfaz:** TSX de NSH con las vistas nativas de cada sistema (sin webview), colores en `theme.json`.

## Arquitectura
Cada capa solo usa las de debajo:

| Dónde | Qué va |
|---|---|
| `App.tsx` | Monta la ventana y coloca las secciones. Nada más. |
| `src/components/` | Una sección o pieza de la app por archivo. Reciben datos y funciones por `props`. |
| `src/components/ui/` | Controles genéricos (botón, tarjeta, campo, selector…), sin estado de la app. |
| `src/state/` | Lógica reutilizable sin vistas: `createQueue`, `createSettings`… `createImporter` las reúne una sola vez. |
| `src/lib/` | Funciones puras. |
| `src/api.ts` | Único módulo que importa `iga-native`. |
| `ext/iga-native/` | Puente: solo expone la API a la interfaz (y lo propio del sistema: carpeta vigilada, compartir). `src/credentials.rs` es el punto opaco de credenciales (referencia: variable `IGA_DATABASE_URL`). |
| `core/` | Las reglas: parser, CSV, agregación, cola, ajustes, vista previa y subida. Rust sin interfaz. |

Para algo nuevo: la regla en `core/`, su llamada en `ext` y `src/api.ts`, su estado en `src/state/` y su vista en `src/components/`. Antes de escribir un control, mira `nsh/base` y `src/components/ui/`. Los textos de ayuda están en `src/help.ts`.

## Desarrollo
Requiere [`nsh` 0.12](https://nsh.dev/docs/installation), Rust y las herramientas de cada plataforma (en Linux, `libgtk-4-dev clang`).

```bash
nsh run                                # la app en este equipo, con recarga en caliente
nsh check                              # tipos (Rust y TSX)
IGA_DATABASE_URL=postgresql://… nsh test              # interfaz (App.test.tsx y tests/) y ext/iga-native
cargo test -p iga-core                                 # parser, CSV, agregación y cola
scripts/test-ota.sh                                    # scripts de actualización (requiere jq)
IGA_SAMPLES_DIR=/ruta/a/txt cargo test -p iga-core --test real_data -- --nocapture   # archivos reales
IGA_TEST_DATABASE_URL=postgresql://… cargo test -p iga-core -- --include-ignored --test-threads=1   # todo, con BD
```
La base de pruebas se borra y se vuelve a crear (`csv_file`, `metrics`); el usuario necesita permiso para crear roles y bases. **Nunca uses la real.** Los flujos de la interfaz que envían necesitan esas tablas: ejecuta antes las pruebas con BD.

`core/tests/fallos_conocidos.rs` recoge los fallos encontrados y aún sin arreglar (pasan mientras el fallo exista).

## Plataformas
| Plataforma | Requisito | Notas |
|---|---|---|
| Windows | 10 1809 o posterior | `.zip` e instalador |
| macOS | 14 o posterior | universal, sin firma de distribución |
| Linux | Ubuntu 24.04 o posterior (GTK 4.14) | `.tar.gz` |
| Android | 8 o posterior | APK |
| iOS | 15 o posterior | sin firmar: para instalar en un equipo hacen falta certificado y perfil |

No hay versión web: el navegador no puede conectarse a Postgres. En Android e iOS no hay carpeta vigilada, los archivos se eligen con el selector, el CSV se comparte y, como no hay variables de entorno, solo envían a la base de datos los paquetes compilados con `IGA_DATABASE_URL`.

## Base de datos
La app usa la variable de entorno `IGA_DATABASE_URL`; si no está, la URL que se incluyó al compilar. Para los releases, crea el secreto de Actions `IGA_DATABASE_URL` en el repositorio. La URL (contraseña incluida) queda dentro de los paquetes publicados y cualquiera que los descargue puede extraerla.

## Releases
Un tag `vX.Y.Z` o una ejecución manual de **Release** compila y publica todo. Secretos opcionales para firmar Android: `ANDROID_KEYSTORE_BASE64`, `ANDROID_KEY_ALIAS`, `ANDROID_KEYSTORE_PASSWORD`.

## Actualizaciones
La app se actualiza sola desde el último release de GitHub con lo que trae NSH (`nsh/updater`):

- **OTA** (solo la interfaz TSX, las cinco plataformas): se descarga sola y pide reiniciar.
- **App completa** (Rust o `nsh` nuevos; Linux, Windows, macOS y Android): el aviso de `nsh`, en inglés.
- **Descargas reducidas:** cada release lleva parches desde el anterior; quien no pueda usarlos baja el archivo entero.

### Activarlas (una vez)
```bash
scripts/ota-setup.sh   # necesita nsh, jq y gh; crea keys/, las apunta en nsh.json y sube los secretos
git commit -am "chore: enable app updates"
```
Mientras `nsh.json` no tenga `updater`, los releases salen como hasta ahora.

- `keys/root.secret` no va al repo: guárdalo fuera del equipo. Quien lo tenga puede hacer que las apps instaladas ejecuten su código.
- El certificado caduca a los 365 días: vuelve a ejecutar el script (con tu carpeta `keys/`) antes.
- Android solo actualiza la app completa con tu keystore (secretos de arriba). iOS solo recibe OTA.
- Las apps instaladas antes de activarlas no se actualizan solas: instálalas a mano una vez.

### Publicar
Sube un tag `vX.Y.Z` mayor que el anterior. Una ejecución manual o un tag con sufijo (`v1.0.0-beta`) sale como prerelease y las apps no lo ven.

Si cambias lo que `ext/iga-native` expone a la interfaz, sube la `version` de su `Cargo.toml` (y `nsh.lock`): así las apps antiguas no reciben por OTA una interfaz que no pueden ejecutar. Los cambios en `core/` solo llegan con la app completa.
