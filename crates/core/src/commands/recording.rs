use super::{CommandError, CommandResult};
use crate::domain::{session_id, CaptureConfig, NovaGravacao, Origem, SessionMeta, SCHEMA_VERSION};
use crate::ports::{PortResult, Recorder, RecordingHandle, SessionStore};

/// Id da sessão; se já existe um igual (mesmo minuto e título), ganha sufixo `-2`, `-3`...
pub(super) fn id_livre<S: SessionStore>(
    store: &S,
    started_at: &str,
    titulo: &str,
) -> PortResult<String> {
    let base = session_id(started_at, titulo);
    let existing = store.list_ids()?;
    let mut id = base.clone();
    let mut n = 2;
    while existing.contains(&id) {
        id = format!("{base}-{n}");
        n += 1;
    }
    Ok(id)
}

pub fn start_recording<S: SessionStore, R: Recorder>(
    store: &S,
    recorder: &R,
    nova: &NovaGravacao,
    started_at: &str,
    cfg: &CaptureConfig,
) -> CommandResult<(String, R::Handle)> {
    nova.validar()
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
        escopo: Some(nova.escopo),
        o_que_mudou: nova.o_que_mudou.clone(),
        origem: Origem::Gravacao,
    })?;
    let handle = recorder.start(&store.dir(&id), cfg)?;
    Ok((id, handle))
}

pub fn stop_recording<S: SessionStore, H: RecordingHandle>(
    store: &S,
    id: &str,
    handle: H,
) -> CommandResult<()> {
    let info = handle.stop()?;
    let mut meta = store.meta(id)?;
    meta.duration_ms = Some(info.duration_ms);
    store.save_meta(&meta)?;
    Ok(())
}
