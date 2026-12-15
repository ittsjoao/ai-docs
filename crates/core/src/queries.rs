use serde::Serialize;

use crate::commands::CommandResult;
use crate::domain::{derive_status, Activity, Origem, PopTipo, SessionStatus};
use crate::ports::SessionStore;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SessionSummary {
    pub id: String,
    pub title: String,
    pub started_at: String,
    pub duration_ms: Option<u64>,
    pub status: SessionStatus,
    pub url: Option<String>,
    /// Código do POP na wiki (ex.: FIS-33).
    pub codigo: Option<String>,
    pub tipo: PopTipo,
    pub error: Option<String>,
    /// Página da wiki do POP: a criada pela sessão ou a que a edição altera. Junta na lista as
    /// gravações do mesmo POP.
    pub doc_id: Option<String>,
    /// Nome do POP sem código; numa edição ainda sem resultado, vem da `alvo` ("CÓD · Nome").
    pub nome_pop: Option<String>,
    /// Gravação ou material: muda as frases da sessão na tela.
    pub origem: Origem,
}

/// "TI-03 · Nome" → (Some("TI-03"), "Nome"); sem o separador, só o nome.
fn separar_alvo(alvo: &str) -> (Option<String>, String) {
    match alvo.split_once(" · ") {
        Some((cod, nome)) => (Some(cod.trim().to_string()), nome.trim().to_string()),
        None => (None, alvo.trim().to_string()),
    }
}

pub fn get_session<S: SessionStore>(
    store: &S,
    id: &str,
    activity: Option<Activity>,
) -> CommandResult<SessionSummary> {
    let meta = store.meta(id)?;
    let facts = store.facts(id)?;
    let (cod_alvo, nome_alvo) = match &meta.alvo {
        Some(a) if meta.tipo == PopTipo::Editar => {
            let (c, n) = separar_alvo(a);
            (c, Some(n))
        }
        _ => (None, None),
    };
    let pop = facts.pop.as_ref();
    Ok(SessionSummary {
        doc_id: pop.and_then(|p| p.doc_id.clone()).or(meta.alvo_id),
        nome_pop: pop.and_then(|p| p.titulo.clone()).or(nome_alvo),
        id: meta.id,
        title: meta.title,
        started_at: meta.started_at,
        duration_ms: meta.duration_ms,
        status: derive_status(&facts, activity),
        url: facts.pop.as_ref().and_then(|p| p.url.clone()),
        codigo: facts.pop.and_then(|p| p.codigo).or(cod_alvo),
        tipo: meta.tipo,
        error: facts.error,
        origem: meta.origem,
    })
}

// ponytail: lê cada pasta a cada chamada; cache só se a lista passar de centenas de sessões
pub fn list_sessions<S: SessionStore>(
    store: &S,
    activity: &dyn Fn(&str) -> Option<Activity>,
) -> CommandResult<Vec<SessionSummary>> {
    let ids = store.list_ids()?;
    let mut out = ids
        .iter()
        .map(|id| match get_session(store, id, activity(id)) {
            Ok(summary) => summary,
            Err(e) => SessionSummary {
                id: id.clone(),
                title: id.clone(),
                started_at: String::new(),
                duration_ms: None,
                status: SessionStatus::Error,
                url: None,
                codigo: None,
                tipo: PopTipo::default(),
                error: Some(e.to_string()),
                doc_id: None,
                nome_pop: None,
                origem: Origem::default(),
            },
        })
        .collect::<Vec<_>>();
    out.sort_by(|a, b| b.started_at.cmp(&a.started_at));
    Ok(out)
}
