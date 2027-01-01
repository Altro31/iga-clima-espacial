# Auditoría de `Bash/meteo_daily_data_processing_15.sh`

Revisión de la lógica heredada, contrastada con archivos reales de la estación
(`2021-10-15.txt`, `2021-10-16.txt`, `2021-10-17.txt`) ejecutando el mismo
`tr | sed | awk` del script. Estado: **Corregido en la app** o **Acción manual**.

## Lo que muestran los datos reales

- La estación registra **una línea cada 5 segundos** (≈17 280 al día, ~2,5 MB), no cada 5 minutos.
  Formato: `2021-10-16,00:00:05,0R0,Dn=021D,Dm=080D,Dx=108D,Sn=0.2M,…,Pa=1.0094B,…`.
  La presión llega **en bar** (`1.0094B`), no en hPa.
- `2021-10-15.txt` (día parcial: empieza a las 14:55) contiene **294 bytes nulos** (`0x00`) en mitad del
  archivo y **2 líneas truncadas** (`2021-10-15,19:57:30,`). Al pasar el archivo por el pipeline del script:
  - salen 2 filas de 3 campos en lugar de 18, y
  - los 294 bytes nulos llegan intactos al CSV (Postgres rechaza `0x00`).

  Resultado: `\copy` falla, el script borra el registro de `csv_file` y manda el día completo a
  `files_rejected`. **Un día con 5 483 filas buenas no se carga por 2 líneas dañadas.**
  La app carga las 5 483 filas buenas, descarta las 2 dañadas y avisa de ambas cosas.
- Para los días limpios (`2021-10-16`), la app produce **exactamente** la misma fila que el script
  (`2021-10-16 00:00:00,meteo_IGA,022,017,347,0.1,0.2,0.2,27.3,76.7,1.0094,0.00,0,0.0,0.0,0,0.0,2021-10-16.txt`).

## Hallazgos

| # | Hallazgo | Riesgo | Estado |
|---|---|---|---|
| 1 | Usuario y contraseña de la BD **en texto plano en el script y en el historial de git**; además viajan en la URI de `psql` y se ven con `ps`. | Alto | App: las credenciales solo pasan por un proveedor opaco, nunca van a la interfaz, a los logs ni a los errores. **Acción manual: rotar la contraseña.** |
| 2 | Procesa el txt del **día en curso** y lo marca como insertado (`-gt` último insertado); el resto del día **nunca se carga**. | Alto | App: lo acumulado se sube sin cerrar el día; al llegar más datos el día vuelve a «pendiente» y solo se suben las filas nuevas. En modo horario, la hora en curso espera a completarse. |
| 3 | Un solo dato dañado **descarta el día entero** (ver arriba). | Alto | App: se descartan solo las filas malas, con aviso y motivo. |
| 4 | `tr -d 'aA-zZ …'`: el rango `A-z` borra también `[ \ ] ^ _ \``, y todo lo no previsto desaparece sin avisar. No se comprueba el nº de campos ni los tipos: una línea alterada puede **desplazar columnas** y cargarse mal sin error. | Alto | App: se lee cada campo por su clave (`Dn=`, `Ta=`…), se valida unidad, número y rango (p. ej. presión entre 0,5 y 1,2 bar, humedad ≤ 100 %) y las filas que no cumplen se descartan con su motivo. |
| 5 | `awk '$2="meteo_IGA"'` sobrescribe la columna 2 sin mirar qué había (en los datos es el código `0R0`). | Medio | App: la estación se añade como valor explícito, no se pisa un dato. |
| 6 | Bytes nulos de archivos corruptos llegan a Postgres. | Alto | App: cada racha de nulos se trata como salto de línea y se avisa. |
| 7 | Criterio «último insertado» = mayor `id` en `csv_file` + comparación numérica de fechas: un día **anterior** al último nunca se inserta (reproceso, huecos, archivos atrasados). | Medio-alto | App: el estado es por día en la cola; no depende del orden. |
| 8 | Parseo frágil del estado de la BD: `tr -cd digits \| sed 's/.$//'` sobre la salida de `psql` (quita el «1» de «(1 row)»); depende del idioma y del formato. | Medio | App: consultas tipadas con el driver. |
| 9 | Inserción en dos pasos (`csv_file` y luego `\copy`); el «rollback» es otro `psql` que puede fallar. | Medio | App: una sola transacción; si algo falla no queda nada. |
| 10 | Errores detectados por «salida vacía» de `psql`; sin `ON_ERROR_STOP` ni códigos de salida; «sigue ejecutando» tras un fallo. | Medio | App: errores tipados y mostrados por archivo. |
| 11 | Variables sin comillas y valores interpolados en SQL (`'$(basename …)'`); `[0-3][0-9]` admite el día 39; el año 2020–2999 es arbitrario; `mv` a `files_rejected` que puede no existir. | Medio-bajo | App: nombre validado como fecha real; SQL parametrizado; sin shell. |
| 12 | `metrics` no tiene unicidad: reprocesar duplica filas. | Medio | App: antes de subir se consulta qué filas existen y solo se insertan las nuevas, bajo un bloqueo para que dos subidas no se pisen. (Recomendado a largo plazo: índice único `(id_station, date_time)`; no se toca el esquema.) |
| 13 | `systemctl is-active postgresql` solo sirve para un Postgres local y no prueba conectividad real. | Bajo | App: comprueba conectando de verdad, cada 30 s. |
| 14 | Conexión sin TLS; `date_time` sin zona horaria. | Medio | **Acción manual**: valorar `sslmode=require` en la cadena de conexión y documentar la zona horaria de la estación. La app aún no negocia TLS. |
| 15 | Cabecera desactualizada (`_9` frente a `_15`) y lógica en dos funciones con variables globales. | Bajo | Sustituido. |

## Supuestos a confirmar
- **Resumen horario de lluvia y granizo:** `Rc/Hc` y `Rd/Hd` se **suman** (se asume que la estación los reinicia en cada mensaje; en los datos, `Rd` vale 0 o 10 s y `Rc` se queda en 0,00 aunque `Ri` > 0). Si la estación los acumula en cambio, habría que tomar el último valor de la hora.
- **Dirección media del viento:** media circular (350° y 10° → 0°). Mínimos y máximos de dirección se toman como mín/máx de cada hora.
- **Resolución horaria vs. histórico:** la tabla `metrics` histórica tiene datos cada 5 s; mezclar horas y datos originales en el mismo día se evita (si una hora ya tiene datos, no se añade su resumen).
