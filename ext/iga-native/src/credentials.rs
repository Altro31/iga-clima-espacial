//! PUNTO DE INTEGRACIÓN OPACO. Lee `IGA_DATABASE_URL`: primero la variable de
//! entorno y, si no está, la que se incluyó al compilar (así Android e iOS
//! también pueden enviar). Quien tenga el binario puede extraerla. Nunca se
//! envía al frontend ni se escribe en logs.
use iga_core::ConnectionProvider;

const BUILT_IN: Option<&str> = option_env!("IGA_DATABASE_URL");

pub struct Credentials;

impl ConnectionProvider for Credentials {
    fn connection_string(&self) -> Result<String, String> {
        pick(std::env::var("IGA_DATABASE_URL").ok(), BUILT_IN)
    }
}

/// Un valor vacío (un secreto sin definir en la CI) cuenta como ausente.
fn pick(runtime: Option<String>, built_in: Option<&str>) -> Result<String, String> {
    runtime
        .filter(|url| !url.is_empty())
        .or_else(|| built_in.filter(|url| !url.is_empty()).map(str::to_owned))
        .ok_or_else(|| "falta IGA_DATABASE_URL".to_string())
}

#[cfg(test)]
mod tests {
    use super::pick;

    #[test]
    fn runtime_wins_and_empty_counts_as_missing() {
        assert_eq!(pick(Some("a".into()), Some("b")), Ok("a".into()));
        assert_eq!(pick(Some(String::new()), Some("b")), Ok("b".into()));
        assert_eq!(pick(None, Some("b")), Ok("b".into()));
        assert!(pick(None, Some("")).is_err());
        assert!(pick(None, None).is_err());
    }
}
