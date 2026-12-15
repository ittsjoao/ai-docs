//! Comandos do POP: gerar, ajustar, publicar e responder às dúvidas da IA.
//! Quem grava `pop.json` é o agente; aqui só se decide a ação e se registra o erro.
use super::error::finish;
use super::{CommandError, CommandResult};
use crate::domain::{Escopo, PopAcao, PopFase, PopResult, PopTipo, Respostas};
use crate::ports::{AgentOutcome, PopAgent, SessionStore};

/// Fase de erro vira `CommandError`; qualquer outro resultado passa.
fn conferir(outcome: AgentOutcome) -> CommandResult<AgentOutcome> {
    if let AgentOutcome::Pronto(r) = &outcome {
        let mensagem = || {
            r.mensagem
                .clone()
                .unwrap_or_else(|| "Não consegui concluir. Tente de novo.".into())
        };
        match r.fase {
            PopFase::ErroAmbiente => return Err(CommandError::Ambiente(mensagem())),
            PopFase::Erro => return Err(CommandError::Unknown(anyhow::anyhow!(mensagem()))),
            _ => {}
        }
    }
    Ok(outcome)
}

fn executar<S: SessionStore, A: PopAgent>(
    store: &S,
    agent: &A,
    id: &str,
    acao: PopAcao,
    progress: &mut dyn FnMut(&str),
) -> CommandResult<AgentOutcome> {
    let result = agent
        .run(&store.dir(id), acao, progress)
        .map_err(CommandError::from)
        .and_then(conferir);
    finish(store, id, result)
}

/// Fase do último resultado bem-sucedido (`pop.json`).
fn fase<S: SessionStore>(store: &S, id: &str) -> CommandResult<Option<PopFase>> {
    Ok(store.facts(id)?.pop.map(|p| p.fase))
}

/// Gerar e refazer pedem a gravação processada e um POP ainda não publicado (gerar de novo
/// reescreveria a página sem o "ok").
fn pode_gerar<S: SessionStore>(store: &S, id: &str) -> CommandResult<()> {
    let facts = store.facts(id)?;
    if !facts.has_candidates && !facts.material {
        return Err(CommandError::InvalidState(
            "processe a gravação antes de gerar o POP",
        ));
    }
    if matches!(
        facts.pop.map(|p| p.fase),
        Some(PopFase::Publicado | PopFase::Aplicado)
    ) {
        return Err(CommandError::InvalidState(
            "o POP já está publicado; para mudar, grave uma atualização",
        ));
    }
    Ok(())
}

pub fn gerar_pop<S: SessionStore, A: PopAgent>(
    store: &S,
    agent: &A,
    id: &str,
    progress: &mut dyn FnMut(&str),
) -> CommandResult<AgentOutcome> {
    pode_gerar(store, id)?;
    let acao = match store.meta(id)?.tipo {
        PopTipo::Criar => PopAcao::Criar,
        PopTipo::Editar => PopAcao::Editar,
    };
    executar(store, agent, id, acao, progress)
}

pub fn ajustar_pop<S: SessionStore, A: PopAgent>(
    store: &S,
    agent: &A,
    id: &str,
    texto: &str,
    progress: &mut dyn FnMut(&str),
) -> CommandResult<AgentOutcome> {
    if !matches!(
        fase(store, id)?,
        Some(PopFase::Rascunho | PopFase::EdicaoPronta)
    ) {
        return Err(CommandError::InvalidState(
            "gere o POP antes de pedir ajuste",
        ));
    }
    let texto = texto.trim();
    if texto.is_empty() {
        return Err(CommandError::InvalidState("descreva o ajuste desejado"));
    }
    store.append_ajuste(id, texto)?;
    executar(store, agent, id, PopAcao::Ajustar, progress)
}

pub fn publicar_pop<S: SessionStore, A: PopAgent>(
    store: &S,
    agent: &A,
    id: &str,
    progress: &mut dyn FnMut(&str),
) -> CommandResult<AgentOutcome> {
    let acao = match fase(store, id)? {
        Some(PopFase::Rascunho) => PopAcao::Publicar,
        Some(PopFase::EdicaoPronta) => PopAcao::Aplicar,
        _ => {
            return Err(CommandError::InvalidState(
                "não há POP pronto para publicar",
            ))
        }
    };
    executar(store, agent, id, acao, progress)
}

/// Descarta o que a IA produziu e gera de novo a partir da gravação. Confere tudo antes de
/// apagar; POP já publicado fica como está.
pub fn refazer_pop<S: SessionStore, A: PopAgent>(
    store: &S,
    agent: &A,
    id: &str,
    progress: &mut dyn FnMut(&str),
) -> CommandResult<AgentOutcome> {
    pode_gerar(store, id)?;
    store.clear_ia(id)?;
    gerar_pop(store, agent, id, progress)
}

/// Página da wiki que a pessoa preferiu atualizar no meio de uma criação: a skill termina com
/// `fase: "erro"` e o `doc_id` dela no `result.json`, e a gravação serve para editar essa página.
pub fn pagina_para_editar<S: SessionStore>(
    store: &S,
    id: &str,
) -> CommandResult<Option<PopResult>> {
    if store.meta(id)?.tipo != PopTipo::Criar || store.pop(id)?.is_some() {
        return Ok(None);
    }
    let Ok(bytes) = store.read_file(id, "result.json") else {
        return Ok(None);
    };
    Ok(serde_json::from_slice::<PopResult>(&bytes)
        .ok()
        .filter(|r| r.fase == PopFase::Erro && r.doc_id.is_some()))
}

/// Passa a sessão de criação para edição da página de `pagina_para_editar`, com a gravação
/// inteira, e gera. O `estado.json` da criação sai junto com o resto da IA.
pub fn converter_em_edicao<S: SessionStore, A: PopAgent>(
    store: &S,
    agent: &A,
    id: &str,
    progress: &mut dyn FnMut(&str),
) -> CommandResult<AgentOutcome> {
    let pagina = pagina_para_editar(store, id)?.ok_or(CommandError::InvalidState(
        "não há página da wiki escolhida para atualizar",
    ))?;
    pode_gerar(store, id)?;
    let mut meta = store.meta(id)?;
    let nome = pagina.titulo.clone().unwrap_or_else(|| meta.title.clone());
    meta.tipo = PopTipo::Editar;
    meta.alvo = Some(match &pagina.codigo {
        Some(c) => format!("{c} · {nome}"),
        None => nome,
    });
    meta.alvo_id = pagina.doc_id;
    meta.escopo = Some(Escopo::Inteiro);
    meta.o_que_mudou = None;
    store.clear_ia(id)?;
    store.clear_estado(id)?;
    store.save_meta(&meta)?;
    gerar_pop(store, agent, id, progress)
}

pub fn answer_questions<S: SessionStore, A: PopAgent>(
    store: &S,
    agent: &A,
    id: &str,
    respostas: &Respostas,
    progress: &mut dyn FnMut(&str),
) -> CommandResult<AgentOutcome> {
    let perguntas = store
        .perguntas(id)?
        .ok_or(CommandError::InvalidState("não há perguntas pendentes"))?;
    respostas
        .validar(&perguntas)
        .map_err(|e| CommandError::Unknown(anyhow::anyhow!(e)))?;
    store.save_respostas(id, respostas)?;
    store.append_conversa(id, &perguntas, respostas)?;
    let result = agent
        .continuar(&store.dir(id), progress)
        .map_err(CommandError::from)
        .and_then(conferir);
    finish(store, id, result)
}

pub fn cancel_questions<S: SessionStore>(store: &S, id: &str) -> CommandResult<()> {
    Ok(store.clear_perguntas(id)?)
}
