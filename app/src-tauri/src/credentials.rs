//! PUNTO DE INTEGRACIÓN OPACO. Se asume que el despliegue provee las
//! credenciales; aquí solo hay una implementación mínima de referencia que lee
//! `IGA_DATABASE_URL`. Sustituir por el mecanismo real. Nunca se envía al
//! frontend ni se escribe en logs.
use iga_core::ConnectionProvider;

pub struct Credentials;

impl ConnectionProvider for Credentials {
    fn connection_string(&self) -> Result<String, String> {
        std::env::var("IGA_DATABASE_URL").map_err(|_| "no configuradas".to_string())
    }
}
