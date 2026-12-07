//! Exclusão de uma gravação: só a pasta local; nada é apagado na wiki.
use super::CommandResult;
use crate::ports::SessionStore;

pub fn delete_session<S: SessionStore>(store: &S, id: &str) -> CommandResult<()> {
    Ok(store.delete(id)?)
}
