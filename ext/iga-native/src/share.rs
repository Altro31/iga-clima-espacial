//! Móvil: no hay «guardar como», así que el CSV se entrega a la hoja de compartir.
use crate::state::State;

#[cfg(any(target_os = "android", target_os = "ios"))]
pub async fn share(st: &State, file_name: String) -> Result<u32, String> {
    use iga_core::{output::write_csv, settings::Settings};
    let dir = nsh_core::data_dir().ok_or("no hay carpeta de datos en este dispositivo")?.join("exports");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let dest = dir.join(file_name.replace(".txt", ".csv"));
    let rows = write_csv(&st.queue, &file_name, Settings::load(&st.queue).resolution, &dest)?;
    nsh_extra::share::show(nsh_extra::share::ShareRequest::new().file(dest))
        .await
        .map_err(|e| e.to_string())?;
    Ok(rows)
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub async fn share(_: &State, _: String) -> Result<u32, String> {
    Err("En el escritorio el CSV se guarda con «Guardar CSV».".into())
}
