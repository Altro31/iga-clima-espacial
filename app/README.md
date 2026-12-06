# IGA Meteo Importer

App de escritorio (Tauri 2 + React/TS) que lleva los datos de la estación meteorológica a Postgres (`stations_metrics`). Sustituye a `Bash/meteo_daily_data_processing_15.sh` (ver [`docs/AUDITORIA_SCRIPT.md`](docs/AUDITORIA_SCRIPT.md)).

- **Entrada:** `AAAA-MM-DD.txt` de la estación o cualquier `.csv` (si no se puede usar, se explica por qué). Admite varios archivos y una carpeta vigilada.
- **Cola local (SQLite):** acumula los datos si no hay conexión y los envía al volver, de forma automática o con el botón «Enviar pendientes».
- **Resolución:** un registro por hora (por defecto; la estación mide cada 5 s) u original.
- **Subida:** una transacción por día, sin duplicados (solo filas nuevas).
- **Ayuda:** icono «?» en cada sección y guía «¿Cómo funciona?».
- **Interfaz:** React 19 con shadcn/ui, Tailwind CSS 4 y comportamientos accesibles de ui-sdk.

## Estructura
- `core/` – parser, CSV, agregación, cola, subida (Rust, probado sin interfaz).
- `src-tauri/` – shell Tauri. `credentials.rs` es el punto opaco de credenciales (referencia: variable `IGA_DATABASE_URL`).
- `src/` – interfaz (`help.ts` contiene todos los textos de ayuda).

```bash
pnpm install && pnpm run tauri dev     # requiere Rust y las dependencias de Tauri del SO
pnpm test                              # pruebas de interfaz y acceso por agente
cargo test -p iga-core                # parser, CSV, agregación y cola
IGA_SAMPLES_DIR=/ruta/a/txt cargo test -p iga-core --test real_data -- --nocapture   # archivos reales
IGA_TEST_DATABASE_URL=postgresql://… cargo test -p iga-core -- --ignored --test-threads=1   # BD (recrea csv_file/metrics)
```
