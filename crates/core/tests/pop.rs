mod common;

use common::*;
use screenmanual_core::commands::*;
use screenmanual_core::domain::*;
use screenmanual_core::ports::*;

fn sessao(tipo: PopTipo, fase: Option<PopFase>) -> FakeStore {
    let mut m = meta("s1", "Emitir NFS-e", "2026-09-29T14:30:02-03:00");
    m.tipo = tipo;
    let pop = fase.map(|f| match resultado(f, None) {
        AgentOutcome::Pronto(r) => r,
        _ => unreachable!(),
    });
    FakeStore::with(
        "s1",
        Sess {
            meta: Some(m),
            candidates: Some(vec![cand("c001", None)]),
            pop,
            ..Default::default()
        },
    )
}

fn acoes(a: &FakeAgent) -> Vec<PopAcao> {
    a.acoes.lock().unwrap().clone()
}

#[test]
fn gerar_usa_criar_ou_editar_pelo_tipo() {
    for (tipo, esperada) in [
        (PopTipo::Criar, PopAcao::Criar),
        (PopTipo::Editar, PopAcao::Editar),
    ] {
        let store = sessao(tipo, None);
        let agent = FakeAgent::ok();
        let mut seen = vec![];
        gerar_pop(&store, &agent, "s1", &mut |m: &str| {
            seen.push(m.to_string())
        })
        .unwrap();
        assert_eq!(acoes(&agent), vec![esperada]);
        assert_eq!(seen, vec!["trabalhando"]);
        assert_eq!(store.get("s1").error, None);
    }
}

#[test]
fn gerar_sem_candidatos_e_estado_invalido() {
    let store = FakeStore::with("s1", Sess::default());
    let err = gerar_pop(&store, &FakeAgent::ok(), "s1", &mut |_| {}).unwrap_err();
    assert!(matches!(err, CommandError::InvalidState(_)));
}

#[test]
fn gerar_recusa_pop_ja_publicado() {
    for fase in [PopFase::Publicado, PopFase::Aplicado] {
        let store = sessao(PopTipo::Criar, Some(fase));
        let agent = FakeAgent::ok();
        let err = gerar_pop(&store, &agent, "s1", &mut |_| {}).unwrap_err();
        assert!(matches!(err, CommandError::InvalidState(_)), "{fase:?}");
        assert!(acoes(&agent).is_empty(), "a skill não roda");
    }
}

#[test]
fn cancelar_nao_grava_erro_e_mantem_o_estado() {
    let store = sessao(PopTipo::Criar, Some(PopFase::Rascunho));
    let err = ajustar_pop(&store, &FakeAgent::cancelado(), "s1", "x", &mut |_| {}).unwrap_err();
    assert_eq!(err.to_string(), "Geração cancelada.");
    assert_eq!(store.get("s1").error, None);
    let status = derive_status(&store.facts("s1").unwrap(), None);
    assert_eq!(status, SessionStatus::Draft);
    // um erro anterior continua lá: o cancelar não apaga nem troca
    store.edit_sess("s1", |s| s.error = Some("antes".into()));
    gerar_pop(&store, &FakeAgent::cancelado(), "s1", &mut |_| {}).unwrap_err();
    assert_eq!(store.get("s1").error.as_deref(), Some("antes"));
}

#[test]
fn ajustar_grava_o_pedido_e_roda_ajustar() {
    let store = sessao(PopTipo::Criar, Some(PopFase::Rascunho));
    let agent = FakeAgent::ok();
    ajustar_pop(
        &store,
        &agent,
        "s1",
        "  junte os passos 3 e 4 ",
        &mut |_| {},
    )
    .unwrap();
    assert_eq!(store.get("s1").ajustes, vec!["junte os passos 3 e 4"]);
    assert_eq!(acoes(&agent), vec![PopAcao::Ajustar]);
    // também vale para uma edição pronta
    let store = sessao(PopTipo::Editar, Some(PopFase::EdicaoPronta));
    ajustar_pop(&store, &agent, "s1", "x", &mut |_| {}).unwrap();
}

#[test]
fn ajustar_com_texto_vazio_e_recusado() {
    let store = sessao(PopTipo::Criar, Some(PopFase::Rascunho));
    let agent = FakeAgent::ok();
    let err = ajustar_pop(&store, &agent, "s1", "  ", &mut |_| {}).unwrap_err();
    assert!(matches!(err, CommandError::InvalidState(_)));
    assert!(store.get("s1").ajustes.is_empty());
    assert!(acoes(&agent).is_empty());
    // sem rascunho também é recusado
    let store = sessao(PopTipo::Criar, None);
    assert!(matches!(
        ajustar_pop(&store, &agent, "s1", "x", &mut |_| {}),
        Err(CommandError::InvalidState(_))
    ));
}

#[test]
fn publicar_escolhe_publicar_ou_aplicar() {
    let agent = FakeAgent::ok();
    let draft = sessao(PopTipo::Criar, Some(PopFase::Rascunho));
    publicar_pop(&draft, &agent, "s1", &mut |_| {}).unwrap();
    let edit = sessao(PopTipo::Editar, Some(PopFase::EdicaoPronta));
    publicar_pop(&edit, &agent, "s1", &mut |_| {}).unwrap();
    assert_eq!(acoes(&agent), vec![PopAcao::Publicar, PopAcao::Aplicar]);
    for fase in [Some(PopFase::Publicado), None] {
        let s = sessao(PopTipo::Criar, fase);
        assert!(matches!(
            publicar_pop(&s, &agent, "s1", &mut |_| {}),
            Err(CommandError::InvalidState(_))
        ));
    }
    assert_eq!(acoes(&agent).len(), 2, "estado inválido não roda o agente");
}

#[test]
fn responder_acumula_conversa_e_continua() {
    let store = sessao(PopTipo::Criar, None);
    store.edit_sess("s1", |s| s.perguntas = Some(perguntas()));
    let agent = FakeAgent::asking();
    let r: Respostas =
        serde_json::from_str(r#"{"respostas":[{"id":"q1","escolhas":["ERP"]}]}"#).unwrap();
    let out = answer_questions(&store, &agent, "s1", &r, &mut |_| {}).unwrap();
    assert!(matches!(out, AgentOutcome::Pronto(_)));
    let s = store.get("s1");
    assert_eq!(s.respostas, Some(r.clone()));
    assert_eq!(s.conversa, vec![(perguntas(), r)]);
}

#[test]
fn responder_incompleto_ou_sem_perguntas_e_recusado() {
    let store = sessao(PopTipo::Criar, None);
    let agent = FakeAgent::asking();
    let vazia = Respostas::default();
    assert!(matches!(
        answer_questions(&store, &agent, "s1", &vazia, &mut |_| {}),
        Err(CommandError::InvalidState(_))
    ));
    store.edit_sess("s1", |s| s.perguntas = Some(perguntas()));
    let err = answer_questions(&store, &agent, "s1", &vazia, &mut |_| {}).unwrap_err();
    assert!(err.to_string().contains("Qual sistema?"), "{err}");
    assert_eq!(store.get("s1").respostas, None);
    assert!(store.get("s1").conversa.is_empty());
}

#[test]
fn cancelar_perguntas_volta_a_pronta() {
    let store = sessao(PopTipo::Criar, None);
    store.edit_sess("s1", |s| s.perguntas = Some(perguntas()));
    assert!(store.facts("s1").unwrap().perguntas_pendentes);
    cancel_questions(&store, "s1").unwrap();
    assert!(!store.facts("s1").unwrap().perguntas_pendentes);
}

#[test]
fn fase_erro_vira_erro_da_sessao() {
    let store = sessao(PopTipo::Criar, None);
    let msg = "Não consegui falar com a wiki";
    let agent = FakeAgent {
        result: Ok(resultado(PopFase::Erro, Some(msg))),
        ..FakeAgent::ok()
    };
    let err = gerar_pop(&store, &agent, "s1", &mut |_| {}).unwrap_err();
    assert!(matches!(err, CommandError::Unknown(_)));
    assert_eq!(store.get("s1").error.as_deref(), Some(msg));
    let status = derive_status(&store.facts("s1").unwrap(), None);
    assert_eq!(status, SessionStatus::Error);
}

#[test]
fn erro_de_ambiente_vira_command_error_ambiente() {
    let store = sessao(PopTipo::Criar, None);
    let agent = FakeAgent {
        result: Ok(resultado(
            PopFase::ErroAmbiente,
            Some("A wiki está fora do ar"),
        )),
        ..FakeAgent::ok()
    };
    let err = gerar_pop(&store, &agent, "s1", &mut |_| {}).unwrap_err();
    assert!(matches!(&err, CommandError::Ambiente(m) if m == "A wiki está fora do ar"));
    assert_eq!(
        store.get("s1").error.as_deref(),
        Some("A wiki está fora do ar")
    );
}

#[test]
fn falha_do_agente_e_registrada_e_sucesso_limpa() {
    let store = sessao(PopTipo::Criar, None);
    assert!(gerar_pop(&store, &FakeAgent::failing("timeout"), "s1", &mut |_| {}).is_err());
    assert_eq!(store.get("s1").error.as_deref(), Some("timeout"));
    gerar_pop(&store, &FakeAgent::ok(), "s1", &mut |_| {}).unwrap();
    assert_eq!(store.get("s1").error, None);
}

#[test]
fn refazer_limpa_a_ia_e_gera_de_novo() {
    let store = sessao(PopTipo::Criar, Some(PopFase::Rascunho));
    store.edit_sess("s1", |s| {
        s.pop_md = Some("antigo".into());
        s.ajustes.push("x".into());
    });
    let agent = FakeAgent::ok();
    refazer_pop(&store, &agent, "s1", &mut |_| {}).unwrap();
    let s = store.get("s1");
    assert!(s.pop.is_none() && s.pop_md.is_none() && s.ajustes.is_empty());
    assert_eq!(acoes(&agent), vec![PopAcao::Criar]);
}

#[test]
fn refazer_sem_candidatos_nao_apaga_nada() {
    let store = sessao(PopTipo::Criar, Some(PopFase::Rascunho));
    store.edit_sess("s1", |s| {
        s.candidates = None;
        s.pop_md = Some("antigo".into());
    });
    let agent = FakeAgent::ok();
    let err = refazer_pop(&store, &agent, "s1", &mut |_| {}).unwrap_err();
    assert!(matches!(err, CommandError::InvalidState(_)));
    let s = store.get("s1");
    assert!(s.pop.is_some() && s.pop_md.as_deref() == Some("antigo"));
    assert!(acoes(&agent).is_empty());
}

#[test]
fn refazer_pop_publicado_e_recusado() {
    for fase in [PopFase::Publicado, PopFase::Aplicado] {
        let store = sessao(PopTipo::Criar, Some(fase));
        store.edit_sess("s1", |s| s.pop_md = Some("publicado".into()));
        let agent = FakeAgent::ok();
        let err = refazer_pop(&store, &agent, "s1", &mut |_| {}).unwrap_err();
        assert!(matches!(err, CommandError::InvalidState(_)), "{fase:?}");
        let s = store.get("s1");
        assert_eq!(s.pop.map(|p| p.fase), Some(fase));
        assert_eq!(s.pop_md.as_deref(), Some("publicado"));
        assert!(acoes(&agent).is_empty());
    }
}

fn erro_com_pagina(doc_id: Option<&str>) -> Vec<u8> {
    serde_json::to_vec(&serde_json::json!({
        "fase": "erro", "doc_id": doc_id, "url": null, "codigo": "TI-07",
        "titulo": "Criar vouchers", "departamento": "TI", "pdf": null,
        "mensagem": "Você escolheu atualizar a página que já existe."
    }))
    .unwrap()
}

#[test]
fn criacao_que_escolheu_pagina_existente_vira_edicao_dela() {
    let store = sessao(PopTipo::Criar, None);
    store.edit_sess("s1", |s| {
        s.files
            .insert("result.json".into(), erro_com_pagina(Some("doc-9")));
        s.files
            .insert("estado.json".into(), b"{\"modo\":\"criar\"}".to_vec());
        s.ajustes.push("antigo".into());
    });
    assert_eq!(
        pagina_para_editar(&store, "s1")
            .unwrap()
            .and_then(|p| p.doc_id),
        Some("doc-9".into())
    );
    let agent = FakeAgent::ok();
    converter_em_edicao(&store, &agent, "s1", &mut |_| {}).unwrap();
    let s = store.get("s1");
    let m = s.meta.unwrap();
    assert_eq!(m.tipo, PopTipo::Editar);
    assert_eq!(m.alvo.as_deref(), Some("TI-07 · Criar vouchers"));
    assert_eq!(m.alvo_id.as_deref(), Some("doc-9"));
    assert_eq!(m.escopo, Some(Escopo::Inteiro));
    assert!(s.ajustes.is_empty() && !s.files.contains_key("estado.json"));
    assert_eq!(acoes(&agent), vec![PopAcao::Editar]);
}

#[test]
fn sem_pagina_escolhida_nao_converte() {
    let store = sessao(PopTipo::Criar, None);
    store.edit_sess("s1", |s| {
        s.files.insert("result.json".into(), erro_com_pagina(None));
    });
    assert_eq!(pagina_para_editar(&store, "s1").unwrap(), None);
    let agent = FakeAgent::ok();
    let err = converter_em_edicao(&store, &agent, "s1", &mut |_| {}).unwrap_err();
    assert!(matches!(err, CommandError::InvalidState(_)));
    assert_eq!(store.get("s1").meta.unwrap().tipo, PopTipo::Criar);
    assert!(acoes(&agent).is_empty());
    // edição não se converte de novo
    let editar = sessao(PopTipo::Editar, None);
    editar.edit_sess("s1", |s| {
        s.files
            .insert("result.json".into(), erro_com_pagina(Some("doc-9")));
    });
    assert_eq!(pagina_para_editar(&editar, "s1").unwrap(), None);
}
