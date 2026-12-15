use serde::Serialize;

use super::{PopFase, PopResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionStatus {
    Recording,
    Interrupted,
    Stopped,
    Processing,
    Ready,
    Generating,
    Awaiting,
    Draft,
    EditReady,
    Published,
    Error,
}

/// Operação em andamento; vive na memória do app, não em arquivo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Activity {
    Recording,
    Processing,
    Generating,
}

/// O que os arquivos da pasta da sessão dizem sobre ela.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SessionFacts {
    pub ended: bool,
    pub has_candidates: bool,
    /// Conteúdo de pop.json.
    pub pop: Option<PopResult>,
    pub error: Option<String>,
    /// perguntas.json presente e respostas.json ausente.
    pub perguntas_pendentes: bool,
    /// Sessão de material enviado: não há gravação, mas há o que gerar.
    pub material: bool,
}

pub fn derive_status(f: &SessionFacts, activity: Option<Activity>) -> SessionStatus {
    match activity {
        Some(Activity::Recording) => return SessionStatus::Recording,
        Some(Activity::Processing) => return SessionStatus::Processing,
        Some(Activity::Generating) => return SessionStatus::Generating,
        None => {}
    }
    if f.error.is_some() {
        return SessionStatus::Error;
    }
    if f.perguntas_pendentes {
        return SessionStatus::Awaiting;
    }
    if let Some(p) = &f.pop {
        match p.fase {
            PopFase::Rascunho => return SessionStatus::Draft,
            PopFase::EdicaoPronta => return SessionStatus::EditReady,
            PopFase::Publicado | PopFase::Aplicado => return SessionStatus::Published,
            // pop.json só guarda resultado bem-sucedido; fase de erro não muda o estado
            PopFase::ErroAmbiente | PopFase::Erro => {}
        }
    }
    if f.has_candidates || f.material {
        SessionStatus::Ready
    } else if f.ended {
        SessionStatus::Stopped
    } else {
        SessionStatus::Interrupted
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pop(fase: PopFase) -> Option<PopResult> {
        Some(PopResult {
            fase,
            doc_id: Some("doc".into()),
            url: None,
            codigo: None,
            titulo: None,
            departamento: None,
            pdf: None,
            mensagem: None,
        })
    }

    #[test]
    fn derives_status_from_facts() {
        let f = SessionFacts::default();
        assert_eq!(derive_status(&f, None), SessionStatus::Interrupted);
        assert_eq!(
            derive_status(&f, Some(Activity::Recording)),
            SessionStatus::Recording
        );
        let f = SessionFacts {
            ended: true,
            ..Default::default()
        };
        assert_eq!(derive_status(&f, None), SessionStatus::Stopped);
        let f = SessionFacts {
            ended: true,
            has_candidates: true,
            ..Default::default()
        };
        assert_eq!(derive_status(&f, None), SessionStatus::Ready);
        assert_eq!(
            derive_status(&f, Some(Activity::Generating)),
            SessionStatus::Generating
        );
        let f = SessionFacts {
            material: true,
            ..Default::default()
        };
        assert_eq!(derive_status(&f, None), SessionStatus::Ready);
        let f = SessionFacts {
            has_candidates: true,
            error: Some("x".into()),
            ..Default::default()
        };
        assert_eq!(derive_status(&f, None), SessionStatus::Error);
    }

    #[test]
    fn status_segue_a_fase_do_pop() {
        let com = |fase| SessionFacts {
            has_candidates: true,
            pop: pop(fase),
            ..Default::default()
        };
        assert_eq!(
            derive_status(&com(PopFase::Rascunho), None),
            SessionStatus::Draft
        );
        assert_eq!(
            derive_status(&com(PopFase::Publicado), None),
            SessionStatus::Published
        );
        assert_eq!(
            derive_status(&com(PopFase::Aplicado), None),
            SessionStatus::Published
        );
        assert_eq!(
            derive_status(&com(PopFase::EdicaoPronta), None),
            SessionStatus::EditReady
        );
        // perguntas pendentes vencem a fase
        let f = SessionFacts {
            perguntas_pendentes: true,
            ..com(PopFase::Rascunho)
        };
        assert_eq!(derive_status(&f, None), SessionStatus::Awaiting);
        assert_eq!(
            derive_status(&f, Some(Activity::Generating)),
            SessionStatus::Generating
        );
        // erro vence tudo (menos a atividade em curso)
        let f = SessionFacts {
            error: Some("x".into()),
            ..f
        };
        assert_eq!(derive_status(&f, None), SessionStatus::Error);
    }
}
