# IGA Meteo Importer

App de escritorio (Tauri 2 + React/TS) que convierte el `AAAA-MM-DD.txt` de la estación en CSV y/o lo sube a Postgres (`stations_metrics`). Porta `Bash/meteo_daily_data_processing_15.sh`.

- `core/` – parser e importación atómica (transacción única: `csv_file` + `COPY metrics`).
- `src-tauri/` – shell Tauri. `credentials.rs` es el punto opaco de credenciales (referencia: `IGA_DATABASE_URL`).
- `src/` – interfaz.

```bash
npm install && npm run tauri dev      # requiere Rust y las dependencias de Tauri del SO
cargo test -p iga-core                # parser
IGA_TEST_DATABASE_URL=postgresql://… cargo test -p iga-core -- --ignored   # integración (recrea csv_file/metrics)
```
