use serde::ser::SerializeStruct;
use serde::Serialize;
use thiserror::Error;

/// Unified, serializable error type returned by backend services and Tauri commands.
#[derive(Debug, Error)]
pub enum AppError {
    #[error("Erro de E/S: {0}")]
    Io(#[from] std::io::Error),

    #[error("Erro ao ler TOML: {0}")]
    TomlDeserialize(#[from] toml::de::Error),

    #[error("Erro ao serializar TOML: {0}")]
    TomlSerialize(#[from] toml::ser::Error),

    #[error("Erro ao processar JSON: {0}")]
    Json(#[from] serde_json::Error),

    #[error("Validação falhou: {0}")]
    Validation(String),

    #[error(
        "Versão de schema não suportada: encontrada v{found} (suportada: v1..=v{supported})"
    )]
    UnsupportedSchema { found: u32, supported: u32 },

    #[error("Formato inválido: {0}")]
    InvalidFormat(String),

    #[error("Recurso não encontrado: {0}")]
    NotFound(String),

    #[error("Tema não encontrado: {0}")]
    ThemeNotFound(String),

    #[error("Erro no provider: {0}")]
    Provider(String),

    #[error("Comando '{command}' falhou (código {code:?}): {stderr}")]
    CommandFailed {
        command: String,
        code: Option<i32>,
        stderr: String,
    },

    #[error("{0}")]
    Other(String),
}

impl AppError {
    /// Machine-readable error category for logging or optional diagnostics.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Io(_) => "io",
            Self::TomlDeserialize(_) => "toml_deserialize",
            Self::TomlSerialize(_) => "toml_serialize",
            Self::Json(_) => "json",
            Self::Validation(_) => "validation",
            Self::UnsupportedSchema { .. } => "unsupported_schema",
            Self::InvalidFormat(_) => "invalid_format",
            Self::NotFound(_) => "not_found",
            Self::ThemeNotFound(_) => "theme_not_found",
            Self::Provider(_) => "provider",
            Self::CommandFailed { .. } => "command_failed",
            Self::Other(_) => "other",
        }
    }
}

impl From<anyhow::Error> for AppError {
    fn from(err: anyhow::Error) -> Self {
        Self::Other(err.to_string())
    }
}

/// Serialize as a structured `{ code, message }` object so Tauri IPC clients can both
/// display a human-readable message and branch on machine-readable error categories.
impl Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        let mut state = serializer.serialize_struct("AppError", 2)?;
        state.serialize_field("code", self.code())?;
        state.serialize_field("message", &self.to_string())?;
        state.end()
    }
}

pub type AppResult<T> = Result<T, AppError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_as_structured_code_and_message() {
        let err = AppError::ThemeNotFound("unknown-theme".to_string());
        let json = serde_json::to_value(&err).unwrap();
        assert_eq!(json["code"], "theme_not_found");
        assert!(json["message"].as_str().unwrap().contains("unknown-theme"));
    }
}
