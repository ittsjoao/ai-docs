use crate::ports::{Cancelada, SessionStore};

#[derive(Debug, thiserror::Error)]
pub enum CommandError {
    #[error("ação inválida no estado atual: {0}")]
    InvalidState(&'static str),
    /// Falha do ambiente (wiki fora do ar, VPN, etc.); a mensagem já é para a pessoa.
    #[error("{0}")]
    Ambiente(String),
    #[error(transparent)]
    Unknown(#[from] anyhow::Error),
}

pub type CommandResult<T> = Result<T, CommandError>;

impl CommandError {
    /// O Cancelar da UI, em qualquer ponto da cadeia de erros.
    pub fn cancelada(&self) -> bool {
        matches!(self, Self::Unknown(e) if e.chain().any(|c| c.is::<Cancelada>()))
    }
}

/// Registra o resultado na sessão: limpa o erro no sucesso, grava a mensagem na falha. Cancelar
/// não mexe no erro: a sessão volta ao estado de antes.
pub(crate) fn finish<S: SessionStore, T>(
    store: &S,
    id: &str,
    result: CommandResult<T>,
) -> CommandResult<T> {
    if result.as_ref().is_err_and(CommandError::cancelada) {
        return result;
    }
    let message = result.as_ref().err().map(|e| match e {
        // `{:#}` mostra a cadeia inteira de contextos do anyhow
        CommandError::Unknown(inner) => format!("{inner:#}"),
        other => other.to_string(),
    });
    let recorded = store.set_error(id, message.as_deref());
    match result {
        Ok(v) => recorded.map(|_| v).map_err(Into::into),
        err => err,
    }
}
