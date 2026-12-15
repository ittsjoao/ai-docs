use super::recording::id_livre;
use super::{CommandError, CommandResult};
use crate::domain::{NovoMaterial, Origem, PopTipo, SessionMeta, SCHEMA_VERSION};
use crate::ports::SessionStore;

/// Cria a sessão de um POP feito de material enviado (sem gravação) e devolve o id. Os arquivos
/// são gravados depois, na pasta da sessão.
pub fn criar_sessao_material<S: SessionStore>(
    store: &S,
    nova: &NovoMaterial,
    arquivos: usize,
    started_at: &str,
) -> CommandResult<String> {
    nova.validar(arquivos)
        .map_err(|m| CommandError::Unknown(anyhow::anyhow!(m)))?;
    let id = id_livre(store, started_at, &nova.titulo)?;
    store.create(&SessionMeta {
        schema_version: SCHEMA_VERSION,
        id: id.clone(),
        title: nova.titulo.trim().to_string(),
        started_at: started_at.to_string(),
        duration_ms: None,
        tipo: nova.tipo,
        alvo: nova.alvo.clone(),
        alvo_id: nova.alvo_id.clone(),
        escopo: None,
        o_que_mudou: nova.texto_util(PopTipo::Editar).map(str::to_owned),
        origem: Origem::Material,
    })?;
    Ok(id)
}
