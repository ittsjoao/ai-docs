mod fakes;

use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use fakes::*;
use screenmanual_app::*;
use screenmanual_core::commands::CommandError;
use screenmanual_core::domain::{
    Atalho, Atalhos, EdicaoPrint, Escopo, NovaGravacao, NovoMaterial, Origem, PopAcao, PopFase,
    PopResult, PopTipo, Respostas, SessionStatus, SkillStatus, TipoMaterial,
};
use screenmanual_core::ports::{AgentOutcome, SessionStore};
use screenmanual_settings::AppConfig;

const QUANDO: &str = "2026-10-05T14:30:00-03:00";

fn temp(nome: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("smapp-{nome}-{nanos}"));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// App sobre fakes; os eventos caem no `Receiver`.
fn app(nome: &str) -> (Arc<App<FakeDeps>>, Receiver<Evento>) {
    app_em(&temp(nome))
}

/// App sobre fakes em `root` (`config.json` e `sessions/` ficam nela); o teste pode preparar a
/// pasta antes.
fn app_em(root: &std::path::Path) -> (Arc<App<FakeDeps>>, Receiver<Evento>) {
    let config_file = root.join("config.json");
    AppConfig::default().save(&config_file).unwrap();
    let (tx, rx) = channel();
    let tx = Mutex::new(tx);
    let app = App::new(
        FakeDeps::new(&root.join("sessions")),
        config_file,
        Box::new(move |e| {
            let _ = tx.lock().unwrap().send(e);
        }),
    );
    (Arc::new(app), rx)
}

fn eventos(rx: &Receiver<Evento>) -> Vec<Evento> {
    rx.try_iter().collect()
}

fn status(app: &App<FakeDeps>, id: &str) -> SessionStatus {
    app.detalhe(id).unwrap().resumo.status
}

fn nova(titulo: &str) -> NovaGravacao {
    NovaGravacao {
        titulo: titulo.into(),
        tipo: PopTipo::Criar,
        alvo: None,
        alvo_id: None,
        escopo: Escopo::Inteiro,
        o_que_mudou: None,
    }
}

/// Grava e para: a sessão sai processada e com o rascunho do POP.
fn rascunho(app: &App<FakeDeps>, titulo: &str) -> String {
    app.gravar(&nova(titulo), QUANDO).unwrap();
    app.parar().unwrap()
}

fn pop(fase: PopFase) -> PopResult {
    PopResult {
        fase,
        doc_id: Some("doc".into()),
        url: Some("http://w/d".into()),
        codigo: Some("FIS-33".into()),
        titulo: None,
        departamento: None,
        pdf: None,
        mensagem: None,
    }
}

#[test]
fn grava_pausa_marca_e_para_ate_o_rascunho() {
    let (app, rx) = app("grava");
    let id = app.gravar(&nova("Emitir NFS-e"), QUANDO).unwrap();
    assert_eq!(id, "2026-10-05_1430_emitir-nfs-e");
    assert_eq!(status(&app, &id), SessionStatus::Recording);
    assert_eq!(app.registro(&id).unwrap(), vec![]);
    assert_eq!(app.pausar().unwrap(), EstadoGravacao::Pausado);
    assert_eq!(app.marcar().unwrap_err().kind, "estado_invalido");
    assert_eq!(app.pausar().unwrap(), EstadoGravacao::Gravando);
    app.marcar().unwrap();
    assert_eq!(app.parar().unwrap(), id);
    assert_eq!(status(&app, &id), SessionStatus::Draft);
    assert_eq!(
        *app.deps().recorder.chamadas.lock().unwrap(),
        ["pause", "resume", "marker"]
    );
    let ev = eventos(&rx);
    let pos = |f: &dyn Fn(&Evento) -> bool| ev.iter().position(f).unwrap_or(usize::MAX);
    let parado = pos(&|e| {
        matches!(
            e,
            Evento::Gravacao {
                estado: EstadoGravacao::Parado,
                ..
            }
        )
    });
    let montando =
        pos(&|e| matches!(e, Evento::Progresso { texto, .. } if texto == "montando os passos"));
    let lendo = pos(&|e| matches!(e, Evento::Progresso { texto, .. } if texto == "lendo"));
    let fim = pos(&|e| {
        matches!(
            e,
            Evento::Fim {
                acao: Acao::Gerar,
                pop: Some(_),
                erro: None,
                ..
            }
        )
    });
    assert!(
        parado < montando && montando < lendo && lendo < fim && fim < usize::MAX,
        "{ev:?}"
    );
    assert_eq!(
        ev.iter()
            .filter(|e| matches!(e, Evento::Fim { .. }))
            .count(),
        1,
        "processar e gerar notificam uma vez só: {ev:?}"
    );
}

#[test]
fn parar_processa_e_gera_em_seguida() {
    let (app, _rx) = app("parar-gera");
    let id = rascunho(&app, "Emitir NFS-e");
    assert!(app.deps().store.dir(&id).join("candidates.json").is_file());
    assert_eq!(app.deps().acoes(), vec![PopAcao::Criar]);
    let d = app.detalhe(&id).unwrap();
    assert_eq!(d.resumo.status, SessionStatus::Draft);
    assert_eq!(d.candidatos, Some(0));
    assert_eq!(d.pop.unwrap().fase, PopFase::Rascunho);
    assert_eq!(d.resumo.codigo.as_deref(), Some("FIS-33"));
    assert!(app.texto_pop(&id).unwrap().unwrap().contains("DESCRIÇÃO"));
    assert!(!app.ocupado());
    assert_eq!(app.inicio().unwrap().gerando, None);
}

#[test]
fn parar_em_editar_gera_com_editar() {
    let (app, _rx) = app("parar-editar");
    let pedido = NovaGravacao {
        tipo: PopTipo::Editar,
        alvo: Some("FIS-33".into()),
        escopo: Escopo::Parte,
        o_que_mudou: Some("o botão mudou de lugar".into()),
        ..nova("Emitir NFS-e")
    };
    app.gravar(&pedido, QUANDO).unwrap();
    let id = app.parar().unwrap();
    assert_eq!(app.deps().acoes(), vec![PopAcao::Editar]);
    let d = app.detalhe(&id).unwrap();
    assert_eq!(d.resumo.status, SessionStatus::EditReady);
    assert_eq!(d.resumo.tipo, PopTipo::Editar);
    assert_eq!(
        (d.alvo.as_deref(), d.escopo, d.o_que_mudou.as_deref()),
        (
            Some("FIS-33"),
            Some(Escopo::Parte),
            Some("o botão mudou de lugar")
        )
    );
}

#[test]
fn gravar_pedido_incompleto_e_recusado_antes_de_gravar() {
    let (app, _rx) = app("gravar-incompleto");
    let pedido = NovaGravacao {
        tipo: PopTipo::Editar,
        alvo: Some("FIS-33".into()),
        escopo: Escopo::Parte,
        o_que_mudou: None,
        ..nova("Emitir NFS-e")
    };
    assert_eq!(
        app.gravar(&pedido, QUANDO).unwrap_err().kind,
        "estado_invalido"
    );
    assert_eq!(
        app.gravar(&nova("  "), QUANDO).unwrap_err().kind,
        "estado_invalido"
    );
    assert!(app.sessoes().unwrap().is_empty());
    assert!(!app.ocupado());
}

#[test]
fn uma_gravacao_por_vez() {
    let (app, _rx) = app("ocupado");
    app.gravar(&nova("A"), QUANDO).unwrap();
    assert!(app.ocupado());
    assert_eq!(app.gravar(&nova("B"), QUANDO).unwrap_err().kind, "ocupado");
    app.parar().unwrap();
    assert!(!app.ocupado());
    assert_eq!(app.parar().unwrap_err().kind, "estado_invalido");
}

#[test]
fn skill_personalizada_aparece_no_inicio_e_volta_ao_padrao() {
    let (app, _rx) = app("skill");
    app.editar_skill().unwrap();
    let s = app.inicio().unwrap().skill;
    assert!(s.personalizada);
    assert_eq!(*app.deps().skill_aberta.lock().unwrap(), 1);
    app.restaurar_skill().unwrap();
    assert_eq!(app.inicio().unwrap().skill, SkillStatus::default());
}

#[test]
fn inicio_mostra_claude_ausente() {
    let (app, _rx) = app("inicio");
    *app.deps().claude.lock().unwrap() = Err("Claude Code não encontrado".into());
    app.configuracao();
    let i = app.inicio().unwrap();
    assert_eq!(i.claude_versao, None);
    assert_eq!(i.claude_erro.as_deref(), Some("Claude Code não encontrado"));
    assert_eq!(i.configurado, Some(false));
    assert_eq!(i.gravacao, EstadoGravacao::Parado);
    assert_eq!(i.skill, SkillStatus::default());
}

#[test]
fn inicio_nao_espera_a_conferencia() {
    let (app, _rx) = app("inicio-rapido");
    let i = app.inicio().unwrap();
    assert_eq!(i.configurado, None, "ainda não conferiu");
    assert_eq!(
        *app.deps().conferidos.lock().unwrap(),
        0,
        "o início não confere nada"
    );
    app.configuracao();
    assert_eq!(app.inicio().unwrap().configurado, Some(true));
    assert_eq!(*app.deps().conferidos.lock().unwrap(), 5);
}

#[test]
fn erros_viram_kinds_que_a_ui_entende() {
    let login = || anyhow::Error::from(screenmanual_agent::LoginRequired);
    assert_eq!(ApiError::from(CommandError::Unknown(login())).kind, "login");
    assert_eq!(ApiError::from(login().context("camada")).kind, "login");
    assert_eq!(
        ApiError::from(CommandError::InvalidState("x")).kind,
        "estado_invalido"
    );
    let e = ApiError::from(anyhow::anyhow!("raiz").context("camada"));
    assert_eq!((e.kind, e.mensagem.as_str()), ("outro", "camada: raiz"));
    let e = ApiError::from(CommandError::Unknown(
        screenmanual_core::ports::Cancelada.into(),
    ));
    assert_eq!(
        (e.kind, e.mensagem.as_str()),
        ("cancelada", "Geração cancelada.")
    );
    let json = serde_json::to_value(ApiError::new("ocupado", "x")).unwrap();
    assert_eq!(
        json,
        serde_json::json!({"kind": "ocupado", "mensagem": "x"})
    );
}

#[test]
fn erro_de_ambiente_chega_como_kind_ambiente() {
    let (app, _rx) = app("ambiente");
    *app.deps().plano.lock().unwrap() = Plano::Ambiente;
    let id = rascunho(&app, "Manual");
    assert_eq!(status(&app, &id), SessionStatus::Error);
    let e = app.gerar(&id).unwrap_err();
    assert_eq!(
        (e.kind, e.mensagem.as_str()),
        ("ambiente", "A wiki da Auster não respondeu.")
    );
    // a fase `erro-ambiente` do result.json vira `CommandError::Ambiente` no core
    let e = ApiError::from(CommandError::Ambiente("Instale o Python.".into()));
    assert_eq!(
        (e.kind, e.mensagem.as_str()),
        ("ambiente", "Instale o Python.")
    );
    let cadeia = anyhow::Error::from(screenmanual_agent::AmbienteFaltando("VPN".into()))
        .context("ao gerar o POP");
    assert_eq!(
        ApiError::from(CommandError::Unknown(cadeia)).kind,
        "ambiente"
    );
}

/// O Fim de cada ação longa leva o tipo do erro: a UI decide "Fazer login" ou a configuração.
fn kind_do_fim(ev: &[Evento], id: &str) -> Option<&'static str> {
    ev.iter()
        .rev()
        .find_map(|e| match e {
            Evento::Fim { id: i, kind, .. } if i == id => Some(*kind),
            _ => None,
        })
        .flatten()
}

#[test]
fn ambiente_faltando_reabre_a_configuracao() {
    let (app, rx) = app("ambiente-config");
    app.configuracao();
    assert_eq!(app.inicio().unwrap().configurado, Some(true));
    // a geração que o Parar dispara sozinho (o parar volta Ok)
    *app.deps().plano.lock().unwrap() = Plano::Ambiente;
    let id = rascunho(&app, "Manual");
    assert_eq!(kind_do_fim(&eventos(&rx), &id), Some("ambiente"));
    assert_eq!(
        app.inicio().unwrap().configurado,
        None,
        "a configuração é conferida de novo"
    );
    // gravar confere de novo: a wiki caiu, então fica recusado
    app.deps().passos.lock().unwrap().insert(
        PassoId::Wiki,
        EstadoPasso::Erro {
            mensagem: "sem VPN".into(),
        },
    );
    assert_eq!(
        app.gravar(&nova("Outro"), QUANDO).unwrap_err().kind,
        "configuracao"
    );
    // também pela ação disparada pela UI
    app.deps().passos.lock().unwrap().clear();
    app.configuracao();
    assert_eq!(app.gerar(&id).unwrap_err().kind, "ambiente");
    assert_eq!(app.inicio().unwrap().configurado, None);
}

#[test]
fn login_no_parar_chega_no_fim() {
    let (app, rx) = app("login-parar");
    *app.deps().plano.lock().unwrap() = Plano::Login;
    let id = rascunho(&app, "Manual");
    assert_eq!(kind_do_fim(&eventos(&rx), &id), Some("login"));
    assert!(
        app.inicio().unwrap().configurado.is_some(),
        "login não é ambiente"
    );
}

#[test]
fn tres_rodadas_de_perguntas_ate_o_rascunho() {
    let (app, rx) = app("tres-rodadas");
    *app.deps().plano.lock().unwrap() = Plano::Rodadas(2);
    let id = rascunho(&app, "Manual");
    assert_eq!(status(&app, &id), SessionStatus::Awaiting);
    assert_eq!(app.perguntas(&id).unwrap().unwrap().perguntas[0].id, "q1");
    eventos(&rx);

    let r = app.responder(&id, &erp()).unwrap();
    let AgentOutcome::Perguntas(p) = r else {
        panic!("esperava a 2ª rodada")
    };
    assert_eq!(p.perguntas[0].id, "q2");
    assert_eq!(status(&app, &id), SessionStatus::Awaiting);
    let ev = eventos(&rx);
    assert!(
        ev.iter().any(|e| matches!(e, Evento::Perguntas { .. })),
        "{ev:?}"
    );
    assert!(
        !ev.iter().any(|e| matches!(e, Evento::Fim { .. })),
        "{ev:?}"
    );
    assert_eq!(app.inicio().unwrap().gerando, None, "a trava foi solta");

    let q2: Respostas =
        serde_json::from_str(r#"{"respostas":[{"id":"q2","escolhas":["a"]}]}"#).unwrap();
    assert!(matches!(
        app.responder(&id, &q2).unwrap(),
        AgentOutcome::Pronto(_)
    ));
    assert_eq!(status(&app, &id), SessionStatus::Draft);
    let conversa =
        std::fs::read_to_string(app.deps().store.dir(&id).join("conversa.jsonl")).unwrap();
    assert_eq!(
        conversa.lines().count(),
        2,
        "uma linha por rodada respondida"
    );
}

#[test]
fn processar_sessao_gravando_e_ocupado() {
    let (app, _rx) = app("proc-gravando");
    let id = app.gravar(&nova("A"), QUANDO).unwrap();
    assert_eq!(app.processar(&id).unwrap_err().kind, "ocupado");
    assert_eq!(app.parar().unwrap(), id);
    assert_eq!(app.processar(&id).unwrap(), 0);
}

#[test]
fn uma_geracao_por_vez_e_cancelar() {
    let (app, rx) = app("cancelar");
    let a = rascunho(&app, "Primeira");
    let b = rascunho(&app, "Segunda");
    eventos(&rx);
    *app.deps().plano.lock().unwrap() = Plano::EsperaCancelar;
    let (app2, a2) = (app.clone(), a.clone());
    let t = std::thread::spawn(move || app2.refazer(&a2));
    loop {
        if let Evento::Progresso { texto, .. } = rx
            .recv_timeout(Duration::from_secs(5))
            .expect("o agente não começou")
        {
            if texto == "lendo" {
                break;
            }
        }
    }
    assert_eq!(status(&app, &a), SessionStatus::Generating);
    assert_eq!(app.inicio().unwrap().gerando.as_deref(), Some(a.as_str()));
    assert!(app.ocupado());
    let e = app.gerar(&b).unwrap_err();
    assert_eq!(e.kind, "ocupado");
    assert!(e.mensagem.contains("Primeira"), "{}", e.mensagem);
    assert_eq!(app.ajustar(&b, "x").unwrap_err().kind, "ocupado");
    assert_eq!(app.publicar(&b).unwrap_err().kind, "ocupado");
    assert_eq!(app.processar(&a).unwrap_err().kind, "ocupado");
    assert_eq!(app.excluir(&a).unwrap_err().kind, "ocupado");

    eventos(&rx);
    app.cancelar();
    let e = t.join().unwrap().unwrap_err();
    assert_eq!(
        (e.kind, e.mensagem.as_str()),
        ("cancelada", "Geração cancelada.")
    );
    assert_eq!(
        status(&app, &a),
        SessionStatus::Ready,
        "cancelar não é erro: o refazer já tinha limpado o POP"
    );
    assert_eq!(kind_do_fim(&eventos(&rx), &a), Some("cancelada"));
    assert_eq!(app.inicio().unwrap().gerando, None);
    assert!(!app.ocupado());
}

#[test]
fn cancelar_a_resposta_volta_a_esperar_respostas() {
    let (app, _rx) = app("cancelar-resposta");
    let id = com_perguntas(&app);
    *app.deps().plano.lock().unwrap() = Plano::EsperaCancelar;
    let (a, i) = (app.clone(), id.clone());
    let t = std::thread::spawn(move || a.responder(&i, &erp()));
    while app.inicio().unwrap().gerando.is_none() {
        std::thread::sleep(Duration::from_millis(5));
    }
    app.cancelar();
    assert_eq!(t.join().unwrap().unwrap_err().kind, "cancelada");
    assert_eq!(status(&app, &id), SessionStatus::Awaiting);
}

#[test]
fn parar_com_a_ia_ocupada_deixa_a_sessao_pronta() {
    let (app, rx) = app("parar-ia-ocupada");
    let a = rascunho(&app, "Primeira");
    *app.deps().plano.lock().unwrap() = Plano::EsperaCancelar;
    let (app2, a2) = (app.clone(), a.clone());
    let t = std::thread::spawn(move || app2.gerar(&a2));
    let mut achou = false;
    for _ in 0..500 {
        if app.inicio().unwrap().gerando.is_some() {
            achou = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(achou, "a geração não começou");
    eventos(&rx);
    app.gravar(&nova("Segunda"), QUANDO).unwrap();
    let b = app.parar().unwrap();
    assert_eq!(status(&app, &b), SessionStatus::Ready);
    assert!(eventos(&rx).iter().any(|e| matches!(
        e,
        Evento::Fim { id, acao: Acao::Gerar, erro: Some(m), .. } if *id == b && m.contains("Primeira")
    )));
    app.cancelar();
    assert!(t.join().unwrap().is_err());
    assert!(!app.ocupado());
}

#[test]
fn login_vira_kind_login() {
    let (app, _rx) = app("login");
    let id = rascunho(&app, "Manual");
    *app.deps().plano.lock().unwrap() = Plano::Login;
    assert_eq!(app.gerar(&id).unwrap_err().kind, "login");
}

#[test]
fn publicar_duas_vezes_recusa_a_segunda() {
    let (app, _rx) = app("publicar-duplo");
    let id = rascunho(&app, "Manual");
    *app.deps().plano.lock().unwrap() = Plano::Segura;
    let (app2, id2) = (app.clone(), id.clone());
    let t = std::thread::spawn(move || app2.publicar(&id2));
    let mut achou = false;
    for _ in 0..500 {
        if app.deps().acoes().len() == 2 {
            achou = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(achou, "a publicação não começou");
    assert_eq!(app.publicar(&id).unwrap_err().kind, "ocupado");
    app.deps().portao.store(true, Ordering::SeqCst);
    let AgentOutcome::Pronto(r) = t.join().unwrap().unwrap() else {
        panic!("esperava Pronto")
    };
    assert_eq!(r.fase, PopFase::Publicado);
    assert_eq!(
        app.deps().acoes(),
        vec![PopAcao::Criar, PopAcao::Publicar],
        "a skill publicou uma vez"
    );
    assert_eq!(status(&app, &id), SessionStatus::Published);
}

#[test]
fn publicar_fora_de_rascunho_e_recusado() {
    let (app, _rx) = app("publicar-fora");
    // a geração falhou: não há POP
    *app.deps().plano.lock().unwrap() = Plano::Login;
    let sem_pop = rascunho(&app, "Sem POP");
    *app.deps().plano.lock().unwrap() = Plano::Ok;
    assert_eq!(app.publicar(&sem_pop).unwrap_err().kind, "estado_invalido");
    // já publicado
    let id = rascunho(&app, "Manual");
    app.publicar(&id).unwrap();
    assert_eq!(app.publicar(&id).unwrap_err().kind, "estado_invalido");
    assert_eq!(app.refazer(&id).unwrap_err().kind, "estado_invalido");
    assert_eq!(
        app.deps()
            .acoes()
            .iter()
            .filter(|a| **a == PopAcao::Publicar)
            .count(),
        1
    );
    assert_eq!(status(&app, &id), SessionStatus::Published);
    assert!(!app.ocupado());
}

#[test]
fn edicao_pronta_e_aplicada() {
    let (app, _rx) = app("aplicar");
    app.gravar(
        &NovaGravacao {
            tipo: PopTipo::Editar,
            alvo: Some("FIS-33".into()),
            ..nova("Manual")
        },
        QUANDO,
    )
    .unwrap();
    let id = app.parar().unwrap();
    let AgentOutcome::Pronto(r) = app.publicar(&id).unwrap() else {
        panic!("esperava Pronto")
    };
    assert_eq!(r.fase, PopFase::Aplicado);
    assert_eq!(app.deps().acoes().last(), Some(&PopAcao::Aplicar));
}

#[test]
fn ajustar_roda_a_skill_e_notifica() {
    let (app, rx) = app("ajustar");
    let id = rascunho(&app, "Manual");
    eventos(&rx);
    assert_eq!(app.ajustar(&id, "  ").unwrap_err().kind, "estado_invalido");
    assert!(eventos(&rx).is_empty(), "texto vazio não reserva a sessão");
    app.ajustar(&id, "junte os passos 3 e 4").unwrap();
    assert_eq!(app.deps().acoes().last(), Some(&PopAcao::Ajustar));
    let ajustes = std::fs::read_to_string(app.deps().store.dir(&id).join("ajustes.jsonl")).unwrap();
    assert!(ajustes.contains("junte os passos 3 e 4"));
    assert!(eventos(&rx).iter().any(|e| matches!(
        e,
        Evento::Fim {
            acao: Acao::Ajustar,
            pop: Some(_),
            erro: None,
            ..
        }
    )));
}

#[test]
fn refazer_gera_de_novo_do_zero() {
    let (app, _rx) = app("refazer");
    let id = rascunho(&app, "Manual");
    app.ajustar(&id, "x").unwrap();
    app.refazer(&id).unwrap();
    assert!(!app.deps().store.dir(&id).join("ajustes.jsonl").exists());
    assert_eq!(app.deps().acoes().last(), Some(&PopAcao::Criar));
    assert_eq!(status(&app, &id), SessionStatus::Draft);
}

#[test]
fn encerrar_para_a_gravacao_sem_processar() {
    let (app, _rx) = app("encerrar");
    let id = app.gravar(&nova("Manual"), QUANDO).unwrap();
    app.encerrar().unwrap();
    assert!(!app.ocupado());
    assert_eq!(status(&app, &id), SessionStatus::Stopped);
    assert!(app.deps().acoes().is_empty());
    app.encerrar().unwrap(); // sem gravação: nada a fazer
}

#[test]
fn notificacao_de_cada_fase() {
    let t = |fase| texto_notificacao(Acao::Gerar, "NFS-e", Some(&pop(fase)), None);
    assert_eq!(
        t(PopFase::Rascunho),
        ("POP pronto para revisar: NFS-e".into(), "http://w/d".into())
    );
    assert_eq!(
        t(PopFase::EdicaoPronta),
        (
            "Alterações prontas para revisar: NFS-e".into(),
            "http://w/d".into()
        )
    );
    assert_eq!(
        t(PopFase::Publicado),
        ("POP publicado: NFS-e".into(), "http://w/d".into())
    );
    assert_eq!(
        t(PopFase::Aplicado),
        ("Alterações aplicadas: NFS-e".into(), "http://w/d".into())
    );
    assert_eq!(
        texto_notificacao(Acao::Ajustar, "NFS-e", None, Some("A wiki não respondeu.")),
        ("Falhou: NFS-e".into(), "A wiki não respondeu.".into())
    );
    assert_eq!(
        texto_perguntas("NFS-e"),
        (
            "A IA tem perguntas: NFS-e".into(),
            "Abra o Pops para responder.".into()
        )
    );
    assert_eq!(
        texto_notificacao(Acao::Processar, "NFS-e", None, None),
        (
            "Gravação processada: NFS-e".into(),
            "Pronta para gerar o POP.".into()
        )
    );
}

#[test]
fn ocupado_vale_durante_o_processamento() {
    let root = temp("ocupado-proc");
    let config_file = root.join("config.json");
    let (tx, rx) = channel();
    let (go_tx, go_rx) = channel::<()>();
    let (tx, go_rx) = (Mutex::new(tx), Mutex::new(go_rx));
    let app = Arc::new(App::new(
        FakeDeps::new(&root.join("sessions")),
        config_file,
        Box::new(move |e| {
            let bloquear =
                matches!(&e, Evento::Progresso { texto, .. } if texto.starts_with("montando"));
            let _ = tx.lock().unwrap().send(e);
            if bloquear {
                let _ = go_rx.lock().unwrap().recv_timeout(Duration::from_secs(5));
            }
        }),
    ));
    app.gravar(&nova("Ocupada"), QUANDO).unwrap();
    let app2 = app.clone();
    let t = std::thread::spawn(move || app2.parar());
    loop {
        if let Evento::Progresso { .. } = rx
            .recv_timeout(Duration::from_secs(5))
            .expect("o processamento não começou")
        {
            break;
        }
    }
    assert!(app.ocupado(), "processando conta como ocupado");
    go_tx.send(()).unwrap();
    t.join().unwrap().unwrap();
    assert!(!app.ocupado());
}

#[test]
fn parar_sem_gravacao_nao_emite_nada() {
    // Sem gravação não há id para o Fim; o erro só volta ao chamador.
    let (app, rx) = app("parar-sem-gravacao");
    assert_eq!(app.parar().unwrap_err().kind, "estado_invalido");
    assert!(eventos(&rx).is_empty());
}

#[test]
fn id_invalido_e_recusado() {
    let (app, _rx) = app("id-invalido");
    let fora = format!("..{}x", char::from(92u8));
    let e = app.gerar(&fora).unwrap_err();
    assert_eq!(
        (e.kind, e.mensagem.as_str()),
        ("estado_invalido", "sessão inválida")
    );
    assert_eq!(app.detalhe("C:").unwrap_err().kind, "estado_invalido");
    assert_eq!(app.detalhe("a/b").unwrap_err().kind, "estado_invalido");
    assert_eq!(app.detalhe("").unwrap_err().kind, "estado_invalido");
    for r in [
        app.processar("..").map(|_| ()),
        app.ajustar("..", "x").map(|_| ()),
        app.publicar("..").map(|_| ()),
        app.refazer("..").map(|_| ()),
        app.excluir(".."),
        app.texto_pop("..").map(|_| ()),
        app.registro("..").map(|_| ()),
        app.print("..", "crops/c001.png").map(|_| ()),
    ] {
        assert_eq!(r.unwrap_err().kind, "estado_invalido");
    }
}

#[test]
fn print_recusa_caminho_fora_das_pastas() {
    let (app, _rx) = app("print");
    let id = rascunho(&app, "Manual");
    let dir = app.deps().store.dir(&id);
    for pasta in ["crops", "shots"] {
        std::fs::create_dir_all(dir.join(pasta)).unwrap();
        std::fs::write(dir.join(pasta).join("c001.png"), pasta).unwrap();
        assert_eq!(
            app.print(&id, &format!("{pasta}/c001.png")).unwrap(),
            pasta.as_bytes()
        );
    }
    // a mesma regra da pergunta de prints: `.` no meio não sai da pasta
    assert_eq!(app.print(&id, "crops/./c001.png").unwrap(), b"crops");
    for rel in [
        "../session.json",
        "pop.md",
        "session.json",
        "crops",
        "crops/../session.json",
        "crops/../../outra/session.json",
        "/crops/c001.png",
        r"C:\crops\c001.png",
        r"crops\..\pop.md",
        r"crops\c001.png",
        "crops/c001.png:stream",
        "",
    ] {
        assert_eq!(
            app.print(&id, rel).unwrap_err().kind,
            "estado_invalido",
            "{rel}"
        );
    }
}

#[test]
fn editar_print_recusa_caminho_fora_da_sessao() {
    let (app, _rx) = app("editar-print");
    let id = rascunho(&app, "Manual");
    let dir = app.deps().store.dir(&id);
    std::fs::create_dir_all(dir.join("shots")).unwrap();
    image::RgbaImage::new(10, 10)
        .save(dir.join("shots/001.png"))
        .unwrap();
    let corte = EdicaoPrint::Recortar {
        x: 0,
        y: 0,
        w: 5,
        h: 5,
    };
    for rel in [
        "../session.json",
        "session.json",
        "crops/../session.json",
        "/shots/001.png",
        r"shots.png",
        "",
    ] {
        assert_eq!(
            app.editar_print(&id, rel, &corte).unwrap_err().kind,
            "estado_invalido",
            "{rel}"
        );
    }
    assert_eq!(
        app.editar_print("..", "shots/001.png", &corte)
            .unwrap_err()
            .kind,
        "estado_invalido"
    );
    let fora = EdicaoPrint::Recortar {
        x: 50,
        y: 0,
        w: 5,
        h: 5,
    };
    let e = app.editar_print(&id, "shots/001.png", &fora).unwrap_err();
    assert_eq!(e.mensagem, "A área marcada está fora do print.");
    assert_eq!(
        app.editar_print(&id, "shots/001.png", &corte).unwrap(),
        "crops/u001.png"
    );
    assert_eq!(
        app.prints(&id).unwrap(),
        ["crops/u001.png", "shots/001.png"]
    );
}

#[test]
fn editar_print_sem_origem_legivel_vira_frase_simples() {
    let (app, _rx) = app("editar-print-ilegivel");
    let id = rascunho(&app, "Manual");
    let dir = app.deps().store.dir(&id);
    std::fs::create_dir_all(dir.join("shots")).unwrap();
    std::fs::write(dir.join("shots/002.png"), b"nao e png").unwrap();
    let corte = EdicaoPrint::Recortar {
        x: 0,
        y: 0,
        w: 5,
        h: 5,
    };
    // print apagado da pasta ou arquivo estragado: sem caminho nem erro técnico na tela
    for rel in ["shots/001.png", "shots/002.png"] {
        let e = app.editar_print(&id, rel, &corte).unwrap_err();
        assert_eq!(e.mensagem, "Não consegui abrir esse print.", "{rel}");
    }
}

fn erp() -> Respostas {
    serde_json::from_str(r#"{"respostas":[{"id":"q1","escolhas":["ERP"]}]}"#).unwrap()
}

/// Grava e para com a IA perguntando: a sessão fica esperando respostas.
fn com_perguntas(app: &App<FakeDeps>) -> String {
    *app.deps().plano.lock().unwrap() = Plano::Perguntas;
    rascunho(app, "Manual")
}

#[test]
fn ia_pergunta_solta_a_trava_e_continua_com_as_respostas() {
    let (app, rx) = app("perguntas");
    let id = com_perguntas(&app);
    assert_eq!(status(&app, &id), SessionStatus::Awaiting);
    assert_eq!(
        app.inicio().unwrap().gerando,
        None,
        "a trava de geração foi solta"
    );
    let ev = eventos(&rx);
    assert!(
        ev.iter().any(|e| matches!(e, Evento::Perguntas { .. })),
        "{ev:?}"
    );
    assert!(
        !ev.iter().any(|e| matches!(e, Evento::Fim { .. })),
        "perguntas não são fim: {ev:?}"
    );
    assert_eq!(app.perguntas(&id).unwrap().unwrap().perguntas[0].id, "q1");

    assert_eq!(
        app.responder(&id, &Respostas::default()).unwrap_err().kind,
        "outro"
    );
    let r = app.responder(&id, &erp()).unwrap();
    assert!(matches!(r, AgentOutcome::Pronto(_)));
    assert_eq!(status(&app, &id), SessionStatus::Draft);
    assert!(eventos(&rx).iter().any(|e| matches!(
        e,
        Evento::Fim {
            acao: Acao::Responder,
            pop: Some(_),
            ..
        }
    )));
}

#[test]
fn perguntas_sobrevivem_a_reinicio_do_app() {
    let (app, _rx) = app("perguntas-reinicio");
    let id = com_perguntas(&app);
    let root = app
        .deps()
        .store
        .dir(&id)
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    drop(app);
    let novo = App::new(
        FakeDeps::new(&root.join("sessions")),
        root.join("config.json"),
        Box::new(|_| {}),
    );
    assert_eq!(
        novo.detalhe(&id).unwrap().resumo.status,
        SessionStatus::Awaiting
    );
    assert!(matches!(novo.pular(&id).unwrap(), AgentOutcome::Pronto(_)));
}

#[test]
fn responder_duas_vezes_ao_mesmo_tempo_da_ocupado() {
    let (app, _rx) = app("perguntas-duplo");
    let id = com_perguntas(&app);
    *app.deps().plano.lock().unwrap() = Plano::EsperaCancelar;
    let (a, i) = (app.clone(), id.clone());
    let t = std::thread::spawn(move || a.responder(&i, &erp()));
    let mut achou = false;
    for _ in 0..200 {
        if app.inicio().unwrap().gerando.is_some() {
            achou = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(achou, "a geração não começou");
    assert_eq!(app.responder(&id, &erp()).unwrap_err().kind, "ocupado");
    app.cancelar();
    assert!(t.join().unwrap().is_err());
}

#[test]
fn cancelar_perguntas_volta_a_pronta() {
    let (app, _rx) = app("perguntas-cancelar");
    let id = com_perguntas(&app);
    app.cancelar_perguntas(&id).unwrap();
    assert_eq!(status(&app, &id), SessionStatus::Ready);
    assert_eq!(
        app.cancelar_perguntas(&id).unwrap_err().kind,
        "estado_invalido"
    );
}

#[test]
fn excluir_apaga_so_a_pasta() {
    let (app, rx) = app("excluir");
    let id = rascunho(&app, "Manual");
    let acoes = app.deps().acoes();
    eventos(&rx);
    app.excluir(&id).unwrap();
    assert!(app.sessoes().unwrap().iter().all(|s| s.id != id));
    assert!(!app.deps().store.dir(&id).exists());
    assert_eq!(app.deps().acoes(), acoes, "a skill não rodou: nada na wiki");
    assert!(
        app.detalhe(&id).is_err(),
        "a UI recebe erro e limpa a seleção"
    );
    assert!(eventos(&rx)
        .iter()
        .any(|e| matches!(e, Evento::Sessao { .. })));
    assert!(!app.ocupado());
}

#[test]
fn excluir_durante_gravacao_e_ocupado() {
    let (app, _rx) = app("excluir-ocupado");
    let id = app.gravar(&nova("A"), QUANDO).unwrap();
    assert_eq!(app.excluir(&id).unwrap_err().kind, "ocupado");
    assert!(app.deps().store.dir(&id).exists());
    app.parar().unwrap();
}

#[test]
fn gravar_antes_da_configuracao_e_recusado() {
    let (app, _rx) = app("gravar-sem-config");
    app.deps().passos.lock().unwrap().insert(
        PassoId::Wiki,
        EstadoPasso::Falta {
            detalhe: "x".into(),
            acao: AcaoPasso::Conectar,
        },
    );
    let e = app.gravar(&nova("Manual"), QUANDO).unwrap_err();
    assert_eq!(e.kind, "configuracao");
    assert_eq!(
        e.mensagem,
        "Termine a configuração inicial antes de gravar."
    );
    assert_eq!(app.inicio().unwrap().configurado, Some(false));
    assert!(!app.ocupado());
}

#[test]
fn executar_passo_reconfere() {
    let (app, _rx) = app("executar-passo");
    {
        let mut p = app.deps().passos.lock().unwrap();
        p.insert(
            PassoId::Wiki,
            EstadoPasso::Falta {
                detalhe: "x".into(),
                acao: AcaoPasso::Conectar,
            },
        );
        p.insert(
            PassoId::Python,
            EstadoPasso::Falta {
                detalhe: "y".into(),
                acao: AcaoPasso::Instalar,
            },
        );
    }
    let passos = app.configuracao();
    assert_eq!(passos[4].estado, EstadoPasso::Bloqueado);
    assert_eq!(
        app.executar_passo(PassoId::Python).unwrap_err().kind,
        "configuracao",
        "passo bloqueado não executa"
    );
    let passos = app.executar_passo(PassoId::Wiki).unwrap();
    assert_eq!(*app.deps().instalados.lock().unwrap(), [PassoId::Wiki]);
    assert!(matches!(passos[3].estado, EstadoPasso::Falta { .. }));
    assert_eq!(app.inicio().unwrap().configurado, Some(false));
    let passos = app.executar_passo(PassoId::Python).unwrap();
    assert!(passos
        .iter()
        .all(|p| matches!(p.estado, EstadoPasso::Ok { .. })));
    assert_eq!(app.inicio().unwrap().configurado, Some(true));
    app.gravar(&nova("Manual"), QUANDO).unwrap();
}

#[test]
fn entrar_reconfere_o_passo() {
    let (app, _rx) = app("executar-login");
    app.deps().passos.lock().unwrap().insert(
        PassoId::Claude,
        EstadoPasso::Falta {
            detalhe: "x".into(),
            acao: AcaoPasso::Entrar,
        },
    );
    let passos = app.executar_passo(PassoId::Claude).unwrap();
    assert_eq!(*app.deps().logins.lock().unwrap(), [PassoId::Claude]);
    assert!(app.deps().instalados.lock().unwrap().is_empty());
    assert!(passos
        .iter()
        .all(|p| matches!(p.estado, EstadoPasso::Ok { .. })));
}

#[test]
fn entrar_recebe_o_passo_clicado() {
    let (app, _rx) = app("entrar-wiki");
    // um passo em falta bloqueia os seguintes: cada login numa vez
    for p in [PassoId::Claude, PassoId::Wiki] {
        app.deps().passos.lock().unwrap().insert(
            p,
            EstadoPasso::Falta {
                detalhe: "x".into(),
                acao: AcaoPasso::Entrar,
            },
        );
        app.executar_passo(p).unwrap();
    }
    assert_eq!(
        *app.deps().logins.lock().unwrap(),
        [PassoId::Claude, PassoId::Wiki]
    );
}

/// Segundo clique com o login aberto: espera o primeiro terminar, sem abrir outro login nem
/// reconferir antes (a reconferência no meio dizia "Não deu para concluir").
#[test]
fn segundo_entrar_espera_o_primeiro() {
    let (app, rx) = app("entrar-duas-vezes");
    let url = "https://wiki.auster.local/oauth/authorize?x=1";
    app.deps().passos.lock().unwrap().insert(
        PassoId::Wiki,
        EstadoPasso::Falta {
            detalhe: "x".into(),
            acao: AcaoPasso::Entrar,
        },
    );
    *app.deps().login_url.lock().unwrap() = Some(url.into());
    let clicar = || {
        let app = app.clone();
        std::thread::spawn(move || app.executar_passo(PassoId::Wiki))
    };
    let primeiro = clicar();
    while app.deps().logins.lock().unwrap().is_empty() {
        std::thread::sleep(Duration::from_millis(5));
    }
    let segundo = clicar();
    std::thread::sleep(Duration::from_millis(200));
    assert!(
        !segundo.is_finished(),
        "o segundo voltou com o login aberto"
    );
    assert!(!primeiro.is_finished());
    assert!(eventos(&rx).contains(&Evento::LoginUrl {
        passo: PassoId::Wiki,
        url: url.into(),
    }));

    app.deps().login_portao.store(true, Ordering::SeqCst);
    for t in [primeiro, segundo] {
        let passos = t.join().unwrap().unwrap();
        assert!(passos
            .iter()
            .all(|p| matches!(p.estado, EstadoPasso::Ok { .. })));
    }
    assert_eq!(*app.deps().logins.lock().unwrap(), [PassoId::Wiki]);
}

#[test]
fn fazer_login_avisa_o_endereco() {
    let (app, rx) = app("fazer-login");
    let url = "https://claude.ai/oauth/authorize?x=1";
    *app.deps().login_url.lock().unwrap() = Some(url.into());
    app.deps().login_portao.store(true, Ordering::SeqCst);
    app.entrar(PassoId::Claude).unwrap();
    assert_eq!(*app.deps().logins.lock().unwrap(), [PassoId::Claude]);
    assert_eq!(
        eventos(&rx),
        [Evento::LoginUrl {
            passo: PassoId::Claude,
            url: url.into(),
        }]
    );
}

/// O código que o login do Claude mostra no navegador chega ao login aberto, sem os espaços.
#[test]
fn codigo_colado_chega_ao_login() {
    let (app, rx) = app("colar-codigo");
    *app.deps().login_url.lock().unwrap() =
        Some("https://claude.ai/oauth/authorize?code=true".into());
    let login = {
        let app = app.clone();
        std::thread::spawn(move || app.entrar(PassoId::Claude))
    };
    while !eventos(&rx)
        .iter()
        .any(|e| matches!(e, Evento::LoginUrl { .. }))
    {
        std::thread::sleep(Duration::from_millis(5));
    }
    app.colar_codigo("  abc123#def456\n").unwrap();
    while app.deps().codigos.lock().unwrap().is_empty() {
        std::thread::sleep(Duration::from_millis(5));
    }
    app.deps().login_portao.store(true, Ordering::SeqCst);
    login.join().unwrap().unwrap();
    assert_eq!(*app.deps().codigos.lock().unwrap(), ["abc123#def456"]);
    // o login terminou: um código atrasado não vai para lugar nenhum
    assert_eq!(app.colar_codigo("abc").unwrap_err().kind, "estado_invalido");
}

#[test]
fn codigo_vazio_ou_com_controle_e_recusado() {
    let (app, _rx) = app("codigo-invalido");
    for codigo in ["", "   ", "abc\rclaude", "a\x1b[0m"] {
        assert_eq!(
            app.colar_codigo(codigo).unwrap_err().kind,
            "estado_invalido",
            "{codigo:?}"
        );
    }
}

#[test]
fn salvar_config_com_atalho_invalido_e_recusado() {
    let (app, _rx) = app("atalho-invalido");
    let mut cfg = app.config().unwrap();
    cfg.captura.atalhos.marcar = cfg.captura.atalhos.pausar;
    let e = app.salvar_config(&cfg).unwrap_err();
    assert_eq!(e.kind, "outro");
    assert_eq!(e.mensagem, "Os dois atalhos precisam ser diferentes.");
    // nada foi gravado
    assert_eq!(app.config().unwrap(), AppConfig::default());

    cfg.captura.atalhos.marcar = Atalho::parse("Ctrl+Alt+K").unwrap();
    app.salvar_config(&cfg).unwrap();
    assert_eq!(
        app.config().unwrap().captura.atalhos.marcar.to_string(),
        "Ctrl+Alt+K"
    );
}

#[test]
fn config_da_ui_recusa_atalho_ruim_em_vez_de_trocar() {
    let json = |p: &str| {
        serde_json::to_value(AppConfig::default()).map(|mut v| {
            v["captura"]["atalhos"]["pausar"] = p.into();
            v
        })
    };
    let e = config_da_ui(json("Ctrl+K").unwrap()).unwrap_err();
    assert_eq!(e.mensagem, "Use Ctrl+Alt e uma letra ou número.");
    let e = config_da_ui(json("Ctrl+Alt+Q").unwrap()).unwrap_err();
    assert!(e.mensagem.starts_with("Esse atalho já digita um caractere"));
    let ok = config_da_ui(json("Ctrl+Alt+K").unwrap()).unwrap();
    assert_eq!(ok.captura.atalhos.pausar.to_string(), "Ctrl+Alt+K");
}

#[test]
fn salvar_atalhos_durante_a_gravacao_e_recusado() {
    let (app, _rx) = app("atalho-gravando");
    app.gravar(&nova("Emitir NFS-e"), QUANDO).unwrap();
    let mut cfg = app.config().unwrap();
    cfg.captura.atalhos.marcar = Atalho::parse("Ctrl+Alt+K").unwrap();
    let e = app.salvar_config(&cfg).unwrap_err();
    assert_eq!(e.kind, "ocupado");
    assert_eq!(e.mensagem, "Pare a gravação antes de trocar os atalhos.");
    assert_eq!(app.config().unwrap(), AppConfig::default());

    // o resto da config segue salvável, com os atalhos como estavam
    cfg.captura.atalhos = AppConfig::default().captura.atalhos;
    cfg.modelo_claude = "opus".into();
    app.salvar_config(&cfg).unwrap();
    assert_eq!(app.config().unwrap().modelo_claude, "opus");

    app.parar().unwrap();
    cfg.captura.atalhos.marcar = Atalho::parse("Ctrl+Alt+K").unwrap();
    app.salvar_config(&cfg).unwrap();
}

fn esperar(ate: impl Fn() -> bool) {
    for _ in 0..400 {
        if ate() {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("não aconteceu a tempo");
}

#[test]
fn lista_de_pops_usa_o_cache_e_atualiza_quando_pedido() {
    let (app, _rx) = app("pops-cache");
    // sem cache: busca na wiki mesmo sem forçar e grava o cache
    let l = app.pops_wiki(false).unwrap();
    assert_eq!(l.pops, vec![pop_wiki("FIS-25", "DASN-Mei")]);
    assert!(l.atualizado_em.as_deref().is_some_and(|t| t.ends_with('Z')));
    assert_eq!(*app.deps().buscas.lock().unwrap(), 1);

    // com cache: devolve na hora, sem buscar
    *app.deps().pops.lock().unwrap() = Ok(vec![pop_wiki("FIS-03", "ISS")]);
    assert_eq!(app.pops_wiki(false).unwrap(), l);
    assert_eq!(*app.deps().buscas.lock().unwrap(), 1);

    // forçar busca de novo e troca o cache
    let nova_lista = app.pops_wiki(true).unwrap();
    assert_eq!(nova_lista.pops, vec![pop_wiki("FIS-03", "ISS")]);
    assert_eq!(app.pops_wiki(false).unwrap(), nova_lista);
    assert_eq!(*app.deps().buscas.lock().unwrap(), 2);
}

#[test]
fn lista_de_pops_que_falha_mantem_o_cache_e_avisa_em_frase_simples() {
    let (app, _rx) = app("pops-falha");
    *app.deps().pops.lock().unwrap() = Err("claude saiu com 1: timeout no MCP".into());
    let e = app.pops_wiki(false).unwrap_err();
    assert_eq!(
        (e.kind, e.mensagem.as_str()),
        ("outro", "Não consegui buscar os POPs da wiki agora.")
    );

    *app.deps().pops.lock().unwrap() = Ok(vec![pop_wiki("FIS-25", "DASN-Mei")]);
    let boa = app.pops_wiki(true).unwrap();
    *app.deps().pops.lock().unwrap() = Err("wiki fora".into());
    assert!(app.pops_wiki(true).is_err());
    assert_eq!(app.pops_wiki(false).unwrap(), boa, "o cache bom continua");
}

#[test]
fn lista_de_pops_uma_busca_por_vez() {
    let (app, _rx) = app("pops-vez");
    app.deps().segurar_busca.store(true, Ordering::SeqCst);
    let a = {
        let app = app.clone();
        std::thread::spawn(move || app.pops_wiki(true))
    };
    esperar(|| *app.deps().buscas.lock().unwrap() == 1);
    // sem cache: a segunda chamada espera a busca em andamento (ou, se chegar depois dela,
    // já encontra o cache); nos dois casos não roda outra busca
    let b = {
        let app = app.clone();
        std::thread::spawn(move || app.pops_wiki(false))
    };
    app.deps().pops_portao.store(true, Ordering::SeqCst);
    let (a, b) = (a.join().unwrap().unwrap(), b.join().unwrap().unwrap());
    assert_eq!(a, b, "quem esperou fica com o resultado da busca");
    assert_eq!(*app.deps().buscas.lock().unwrap(), 1);
}

#[test]
fn encerrar_cancela_a_busca_da_lista() {
    let (app, _rx) = app("pops-encerrar");
    app.deps().segurar_busca.store(true, Ordering::SeqCst);
    let t = {
        let app = app.clone();
        std::thread::spawn(move || app.pops_wiki(true))
    };
    esperar(|| *app.deps().buscas.lock().unwrap() == 1);
    app.encerrar().unwrap();
    assert_eq!(t.join().unwrap().unwrap_err().kind, "cancelada");
}

#[test]
fn notificacao_de_inicio_lembra_os_atalhos() {
    assert_eq!(
        texto_gravacao_iniciada(&Atalhos::default()),
        (
            "Gravação iniciada".into(),
            "Ctrl+Alt+P pausa ou retoma · Ctrl+Alt+M marca um passo".into()
        )
    );
}

// ---- material enviado no lugar de uma gravação ----

const SEM_PRINTS: &str = "Não deu para tirar os prints deste arquivo.";
/// Começo de todo .docx (é um zip).
const DOCX: &[u8] = b"PK\x03\x04";

/// Pasta dos envios: ao lado do `config.json`.
fn pasta_envios(app: &App<FakeDeps>) -> PathBuf {
    let sessions = app.deps().store.dir("x");
    sessions.parent().unwrap().parent().unwrap().join("envios")
}

fn envios_restantes(app: &App<FakeDeps>) -> usize {
    std::fs::read_dir(pasta_envios(app)).map_or(0, |d| d.count())
}

fn envio_valido(e: &str) -> bool {
    (1..=32).contains(&e.len())
        && e.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
}

fn criar_material(texto: Option<&str>) -> NovoMaterial {
    NovoMaterial {
        titulo: "Emitir NFS-e".into(),
        tipo: PopTipo::Criar,
        alvo: None,
        alvo_id: None,
        texto: texto.map(Into::into),
    }
}

/// PDF de `paginas` páginas; a primeira leva uma imagem RGB 200×150 sem compressão.
fn pdf_de_teste(paginas: usize) -> Vec<u8> {
    use lopdf::{dictionary, Document, Object, Stream};
    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let pixels: Vec<u8> = (0..200u32 * 150)
        .flat_map(|i| [(i % 251) as u8, (i / 200) as u8, 90])
        .collect();
    let imagem = doc.add_object(Stream::new(
        dictionary! {
            "Type" => "XObject", "Subtype" => "Image", "Width" => 200, "Height" => 150,
            "ColorSpace" => "DeviceRGB", "BitsPerComponent" => 8,
        },
        pixels,
    ));
    let mut kids = Vec::new();
    for i in 0..paginas {
        let content = doc.add_object(Stream::new(
            dictionary! {},
            b"q 200 0 0 150 0 0 cm /Im0 Do Q".to_vec(),
        ));
        let recursos = if i == 0 {
            dictionary! { "XObject" => dictionary! { "Im0" => imagem } }
        } else {
            dictionary! {}
        };
        let page = doc.add_object(dictionary! {
            "Type" => "Page", "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
            "Contents" => content, "Resources" => recursos,
        });
        kids.push(page.into());
    }
    let count = kids.len() as i64;
    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! { "Type" => "Pages", "Kids" => kids, "Count" => count }),
    );
    let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
    doc.trailer.set("Root", catalog);
    let mut bytes = Vec::new();
    doc.save_to(&mut bytes).unwrap();
    bytes
}

#[test]
fn material_enviar_recusa_formato_tamanho_e_pdf_ilegivel() {
    let (app, _rx) = app("material-enviar-recusa");
    let recusa = |nome: &str, bytes: &[u8]| {
        let e = app.material_enviar(nome, bytes).unwrap_err();
        assert_eq!(e.kind, "estado_invalido", "{nome}");
        e.mensagem
    };
    assert_eq!(
        recusa("x.xlsx", b"planilha"),
        "Envie PDF, Word (.docx) ou texto (.txt, .md)."
    );
    assert_eq!(
        recusa("velho.doc", b"word"),
        "Este Word é do formato antigo. Salve como .docx ou PDF e envie de novo."
    );
    let grande = vec![b'a'; 50 * 1024 * 1024 + 1];
    assert_eq!(
        recusa("grande.txt", &grande),
        "Este arquivo passa de 50 MB."
    );
    assert_eq!(
        recusa("ruim.pdf", b"nao e pdf"),
        "Não consegui abrir este PDF. Salve sem senha e tente de novo."
    );
    for ruim in [&b"PK"[..], b"", b"texto qualquer"] {
        assert_eq!(
            recusa("ruim.DOCX", ruim),
            "Não consegui abrir este Word. Salve de novo como .docx ou PDF e envie outra vez."
        );
    }
    assert_eq!(envios_restantes(&app), 0, "nada recusado fica guardado");
}

#[test]
fn material_enviar_guarda_com_nome_seguro() {
    let (app, _rx) = app("material-enviar");
    let a = app.material_enviar("..\\..\\notas.txt", b"x").unwrap();
    let b = app.material_enviar("CON.md", b"y").unwrap();
    assert!(envio_valido(&a) && envio_valido(&b), "{a} {b}");
    assert_ne!(a, b);
    let pasta = pasta_envios(&app);
    assert_eq!(
        std::fs::read(pasta.join(&a).join("notas.txt")).unwrap(),
        b"x"
    );
    assert_eq!(std::fs::read(pasta.join(&b).join("_CON.md")).unwrap(), b"y");
    assert_eq!(envios_restantes(&app), 2);
}

#[test]
fn material_criar_com_pdf_txt_e_procedimento() {
    let (app, rx) = app("material-criar");
    let pdf = app
        .material_enviar("Manual NFS-e.pdf", &pdf_de_teste(1))
        .unwrap();
    let txt = app.material_enviar("notas.txt", b"anotacoes").unwrap();
    let id = app
        .material_criar(
            &criar_material(Some("  1. Abra o portal.\n")),
            QUANDO,
            &[pdf, txt],
        )
        .unwrap();
    let store = &app.deps().store;
    let dir = store.dir(&id);
    assert_eq!(store.meta(&id).unwrap().origem, Origem::Material);
    let m = store.material(&id).unwrap().unwrap();
    assert_eq!(m.texto.as_deref(), Some("1. Abra o portal."));
    assert_eq!(m.arquivos.len(), 2);
    let a = &m.arquivos[0];
    assert_eq!(
        (a.nome.as_str(), a.tipo, a.paginas, a.falha.as_deref()),
        ("Manual NFS-e.pdf", TipoMaterial::Pdf, Some(1), None)
    );
    assert_eq!(a.prints, ["crops/m001.png"]);
    assert!(a.partes.is_empty());
    assert!(dir.join("crops/m001.png").is_file());
    assert!(dir.join("material/enviado/Manual NFS-e.pdf").is_file());
    let b = &m.arquivos[1];
    assert_eq!(
        (
            b.nome.as_str(),
            b.tipo,
            b.bytes,
            b.paginas,
            b.falha.as_deref()
        ),
        ("notas.txt", TipoMaterial::Texto, 9, None, None)
    );
    assert!(b.prints.is_empty());
    assert_eq!(
        std::fs::read_to_string(dir.join("material/enviado/notas.txt")).unwrap(),
        "anotacoes"
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("material/enviado/texto.md")).unwrap(),
        "1. Abra o portal."
    );
    assert_eq!(envios_restantes(&app), 0);
    let d = app.detalhe(&id).unwrap();
    assert_eq!(d.resumo.status, SessionStatus::Ready);
    assert_eq!(d.resumo.origem, Origem::Material);
    assert_eq!(d.material, Some(m));
    let json = serde_json::to_value(&d).unwrap();
    assert_eq!(json["origem"], "material", "uma chave só, vinda do resumo");
    let na_lista = app.sessoes().unwrap();
    assert_eq!(na_lista[0].origem, Origem::Material);
    assert!(eventos(&rx).contains(&Evento::Sessao { id: id.clone() }));
    assert!(!app.ocupado());
    assert!(app.deps().acoes().is_empty(), "a IA só roda no gerar");
}

#[test]
fn material_editar_sem_arquivos_guarda_o_que_mudou() {
    let (app, _rx) = app("material-editar");
    let nova = NovoMaterial {
        tipo: PopTipo::Editar,
        alvo: Some("FIS-33 · Emitir NFS-e".into()),
        alvo_id: Some("doc-FIS-33".into()),
        texto: Some("o prazo passou para 10 dias".into()),
        ..criar_material(None)
    };
    let id = app.material_criar(&nova, QUANDO, &[]).unwrap();
    let dir = app.deps().store.dir(&id);
    let meta: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.join("session.json")).unwrap()).unwrap();
    assert_eq!(meta["o_que_mudou"], "o prazo passou para 10 dias");
    assert_eq!(meta["escopo"], serde_json::Value::Null);
    assert_eq!(meta["tipo"], "editar");
    assert!(!dir.join("material/enviado/texto.md").exists());
    let m = app.deps().store.material(&id).unwrap().unwrap();
    assert!(m.arquivos.is_empty());
    assert_eq!(m.texto, None);
    assert_eq!(status(&app, &id), SessionStatus::Ready);
}

#[test]
fn material_nome_repetido_ganha_numero() {
    let (app, _rx) = app("material-repetido");
    let a = app.material_enviar("a.pdf", &pdf_de_teste(1)).unwrap();
    let b = app.material_enviar("A.pdf", &pdf_de_teste(1)).unwrap();
    let t = app
        .material_enviar("texto.md", b"arquivo da pessoa")
        .unwrap();
    let id = app
        .material_criar(&criar_material(Some("digitado")), QUANDO, &[a, b, t])
        .unwrap();
    let dir = app.deps().store.dir(&id).join("material/enviado");
    let m = app.deps().store.material(&id).unwrap().unwrap();
    let nomes: Vec<&str> = m.arquivos.iter().map(|a| a.nome.as_str()).collect();
    assert_eq!(nomes, ["a.pdf", "A (2).pdf", "texto (2).md"]);
    for n in nomes {
        assert!(dir.join(n).is_file(), "{n}");
    }
    assert_eq!(
        std::fs::read_to_string(dir.join("texto.md")).unwrap(),
        "digitado"
    );
    // a mesma imagem em dois arquivos vira dois prints
    assert_eq!(m.arquivos[0].prints, ["crops/m001.png"]);
    assert_eq!(m.arquivos[1].prints, ["crops/m002.png"]);
}

#[test]
fn material_word_vira_texto_e_prints() {
    let (app, _rx) = app("material-word");
    let t = app.material_enviar("notas.txt", b"x").unwrap();
    let e = app.material_enviar("Passo a passo.docx", DOCX).unwrap();
    let id = app
        .material_criar(&criar_material(None), QUANDO, &[t, e])
        .unwrap();
    let dir = app.deps().store.dir(&id);
    let a = &app.deps().store.material(&id).unwrap().unwrap().arquivos[1];
    assert_eq!(a.tipo, TipoMaterial::Docx);
    assert_eq!(a.falha, None);
    // a pasta leva a posição do arquivo no material (o Word é o segundo)
    assert_eq!(a.texto.as_deref(), Some("material/docx-2/texto.txt"));
    assert_eq!(
        std::fs::read_to_string(dir.join("material/docx-2/texto.txt")).unwrap(),
        TEXTO_DOCX
    );
    assert_eq!(a.prints, ["crops/m001.png"]);
    assert!(dir.join("crops/m001.png").is_file());
}

#[test]
fn material_word_que_falha_nao_impede_a_sessao() {
    for plano in [Docx::Falha, Docx::Panico] {
        let (app, _rx) = app("material-word-falha");
        *app.deps().docx.lock().unwrap() = plano;
        let w = app.material_enviar("Passo a passo.docx", DOCX).unwrap();
        let t = app.material_enviar("notas.txt", b"x").unwrap();
        let id = app
            .material_criar(&criar_material(None), QUANDO, &[w, t])
            .unwrap();
        let m = app.deps().store.material(&id).unwrap().unwrap();
        let a = &m.arquivos[0];
        assert_eq!(
            a.falha.as_deref(),
            Some("Não deu para ler o texto e os prints deste Word."),
            "{plano:?}"
        );
        assert_eq!(a.texto, None);
        assert!(a.prints.is_empty());
        assert_eq!(m.arquivos[1].falha, None, "o outro arquivo segue");
        assert_eq!(status(&app, &id), SessionStatus::Ready);
        assert!(!app.ocupado());
        // o app segue usável depois do pânico
        assert!(app.sessoes().unwrap().iter().any(|s| s.id == id));
    }
}

#[test]
fn material_word_so_com_emf_fica_com_o_texto_e_avisa_dos_prints() {
    let (app, _rx) = app("material-word-emf");
    *app.deps().docx.lock().unwrap() = Docx::SoEmf;
    let w = app.material_enviar("Passo a passo.docx", DOCX).unwrap();
    let id = app
        .material_criar(&criar_material(None), QUANDO, &[w])
        .unwrap();
    let a = &app.deps().store.material(&id).unwrap().unwrap().arquivos[0];
    assert_eq!(a.texto.as_deref(), Some("material/docx-1/texto.txt"));
    assert!(a.prints.is_empty());
    assert_eq!(a.falha.as_deref(), Some(SEM_PRINTS));
}

#[test]
fn material_word_para_em_60_prints() {
    let (app, _rx) = app("material-word-60");
    *app.deps().docx.lock().unwrap() = Docx::Muitas;
    let w = app.material_enviar("Passo a passo.docx", DOCX).unwrap();
    let id = app
        .material_criar(&criar_material(None), QUANDO, &[w])
        .unwrap();
    let a = &app.deps().store.material(&id).unwrap().unwrap().arquivos[0];
    assert_eq!(a.prints.len(), 60);
    assert_eq!(a.falha, None, "o limite não é falha");
    let crops = app.deps().store.dir(&id).join("crops");
    assert_eq!(std::fs::read_dir(crops).unwrap().count(), 60);
}

#[test]
fn material_nome_longo_repetido_continua_abrindo() {
    let (app, _rx) = app("material-nome-longo");
    let nome = format!("{}.txt", "a".repeat(130));
    let a = app.material_enviar(&nome, b"1").unwrap();
    let b = app.material_enviar(&nome, b"2").unwrap();
    let id = app
        .material_criar(&criar_material(None), QUANDO, &[a, b])
        .unwrap();
    let m = app.deps().store.material(&id).unwrap().unwrap();
    let nomes: Vec<&str> = m.arquivos.iter().map(|a| a.nome.as_str()).collect();
    assert_eq!(
        nomes,
        [
            format!("{}.txt", "a".repeat(100)),
            format!("{} (2).txt", "a".repeat(96))
        ]
    );
    for (n, conteudo) in nomes.iter().zip(["1", "2"]) {
        let caminho = app.arquivo_material(&id, n).unwrap();
        assert_eq!(std::fs::read_to_string(caminho).unwrap(), conteudo);
    }
}

/// PDF de 2 páginas com `bytes` de dados soltos (sem compressão) para pesar.
fn pdf_pesado(bytes: usize) -> Vec<u8> {
    let mut doc = lopdf::Document::load_mem(&pdf_de_teste(2)).unwrap();
    let mut x: u32 = 1;
    let ruido: Vec<u8> = (0..bytes)
        .map(|_| {
            x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (x >> 24) as u8
        })
        .collect();
    doc.add_object(lopdf::Stream::new(lopdf::dictionary! {}, ruido));
    let mut out = Vec::new();
    doc.save_to(&mut out).unwrap();
    out
}

#[test]
fn material_pdf_acima_de_12_mb_sai_em_partes() {
    let (app, _rx) = app("material-12mb");
    let leve = app
        .material_enviar("leve.pdf", &pdf_pesado(11 * 1024 * 1024))
        .unwrap();
    let pesado = app
        .material_enviar("pesado.pdf", &pdf_pesado(13 * 1024 * 1024))
        .unwrap();
    let id = app
        .material_criar(&criar_material(None), QUANDO, &[leve, pesado])
        .unwrap();
    let m = app.deps().store.material(&id).unwrap().unwrap();
    assert!(m.arquivos[0].partes.is_empty());
    assert_eq!(m.arquivos[1].partes.len(), 2, "uma página por parte");
}

fn paginas_do_pdf(caminho: &std::path::Path) -> usize {
    lopdf::Document::load(caminho).unwrap().get_pages().len()
}

#[test]
fn material_pdf_grande_sai_em_partes() {
    let (app, _rx) = app("material-partes");
    let t = app.material_enviar("notas.txt", b"x").unwrap();
    let e = app
        .material_enviar("grande.pdf", &pdf_de_teste(91))
        .unwrap();
    let id = app
        .material_criar(&criar_material(None), QUANDO, &[t, e])
        .unwrap();
    let a = &app.deps().store.material(&id).unwrap().unwrap().arquivos[1];
    assert_eq!(a.paginas, Some(91));
    // a pasta leva a posição do arquivo no material (o PDF é o segundo)
    assert_eq!(
        a.partes,
        [
            "material/partes-2/grande-parte-1.pdf",
            "material/partes-2/grande-parte-2.pdf"
        ]
    );
    let dir = app.deps().store.dir(&id);
    let parte = dir
        .join("material")
        .join("partes-2")
        .join("grande-parte-2.pdf");
    assert_eq!(paginas_do_pdf(&parte), 1);
    // a UI só abre o que a pessoa enviou; as partes são da IA
    for nome in [
        "material/partes-2/grande-parte-2.pdf",
        "grande-parte-2.pdf",
        "partes-2/grande-parte-2.pdf",
        "material/partes-2/../session.json",
        "material/partes-2/grande-parte-3.pdf",
        "material/enviado/grande.pdf",
    ] {
        assert_eq!(
            app.arquivo_material(&id, nome).unwrap_err().kind,
            "estado_invalido",
            "{nome}"
        );
    }
}

#[test]
fn material_partes_nao_sobrescrevem_arquivo_enviado() {
    let (app, _rx) = app("material-partes-colisao");
    let grande = app.material_enviar("a.pdf", &pdf_de_teste(91)).unwrap();
    let bytes_soltos = pdf_de_teste(1);
    let solto = app.material_enviar("a-parte-1.pdf", &bytes_soltos).unwrap();
    let id = app
        .material_criar(&criar_material(None), QUANDO, &[grande, solto])
        .unwrap();
    let dir = app.deps().store.dir(&id);
    let m = app.deps().store.material(&id).unwrap().unwrap();
    assert_eq!(
        m.arquivos[0].partes,
        [
            "material/partes-1/a-parte-1.pdf",
            "material/partes-1/a-parte-2.pdf"
        ]
    );
    assert_eq!(m.arquivos[1].nome, "a-parte-1.pdf");
    assert!(m.arquivos[1].partes.is_empty());
    let enviado = app.arquivo_material(&id, "a-parte-1.pdf").unwrap();
    assert_eq!(
        enviado,
        dir.join("material").join("enviado").join("a-parte-1.pdf")
    );
    assert_eq!(std::fs::read(&enviado).unwrap(), bytes_soltos);
    let parte = dir.join("material").join("partes-1").join("a-parte-1.pdf");
    assert_eq!(paginas_do_pdf(&parte), 90);
    assert_eq!(
        app.arquivo_material(&id, "material/partes-1/a-parte-1.pdf")
            .unwrap_err()
            .kind,
        "estado_invalido"
    );
}

#[test]
fn material_criar_confere_os_envios_antes_de_criar() {
    let (app, _rx) = app("material-envios-ruins");
    let ok = app.material_enviar("a.txt", b"x").unwrap();
    let recusa = |envios: &[String]| {
        app.material_criar(&criar_material(None), QUANDO, envios)
            .unwrap_err()
            .kind
    };
    assert_eq!(recusa(&["../x".into()]), "estado_invalido");
    assert_eq!(recusa(&["A1".into()]), "estado_invalido");
    assert_eq!(recusa(&["a".repeat(33)]), "estado_invalido");
    assert_eq!(recusa(&["naoexiste".into()]), "estado_invalido");
    assert_eq!(recusa(&[ok.clone(), ok.clone()]), "estado_invalido");
    // uma pasta de envio com mais de um arquivo não veio do material_enviar
    let outro = app.material_enviar("b.txt", b"y").unwrap();
    std::fs::write(pasta_envios(&app).join(&outro).join("extra.txt"), "z").unwrap();
    assert_eq!(recusa(&[ok.clone(), outro]), "estado_invalido");
    let mut sem_titulo = criar_material(None);
    sem_titulo.titulo = " ".into();
    let e = app
        .material_criar(&sem_titulo, QUANDO, std::slice::from_ref(&ok))
        .unwrap_err();
    assert_eq!(e.mensagem, "Escreva o que você vai documentar.");
    assert!(app.sessoes().unwrap().is_empty(), "nenhuma sessão criada");
    assert!(pasta_envios(&app).join(&ok).join("a.txt").is_file());
}

#[test]
fn material_descartar_valida_e_apaga() {
    let (app, _rx) = app("material-descartar");
    let vizinha = pasta_envios(&app).parent().unwrap().join("x");
    std::fs::create_dir_all(&vizinha).unwrap();
    assert_eq!(
        app.material_descartar(&["../x".into()]).unwrap_err().kind,
        "estado_invalido"
    );
    assert!(vizinha.is_dir(), "nada fora de envios/ é apagado");
    let e = app.material_enviar("a.txt", b"x").unwrap();
    let f = app.material_enviar("b.txt", b"y").unwrap();
    app.material_descartar(&[e.clone(), "naoexiste".into()])
        .unwrap();
    assert!(!pasta_envios(&app).join(&e).exists());
    assert!(pasta_envios(&app).join(&f).is_dir());
}

#[test]
fn material_arquivo_so_abre_o_que_esta_no_material() {
    let (app, _rx) = app("material-arquivo");
    let e = app.material_enviar("a.pdf", &pdf_de_teste(1)).unwrap();
    let id = app
        .material_criar(&criar_material(Some("texto")), QUANDO, &[e])
        .unwrap();
    let enviado = app.deps().store.dir(&id).join("material").join("enviado");
    let p = app.arquivo_material(&id, "a.pdf").unwrap();
    assert_eq!(p, enviado.join("a.pdf"));
    assert!(p.is_file());
    for nome in ["../session.json", "texto.md", "..", "", "material.json"] {
        assert_eq!(
            app.arquivo_material(&id, nome).unwrap_err().kind,
            "estado_invalido",
            "{nome}"
        );
    }
    assert!(app.arquivo_material("../x", "a.pdf").is_err());
    let gravada = rascunho(&app, "Gravada");
    assert_eq!(
        app.arquivo_material(&gravada, "a.pdf").unwrap_err().kind,
        "estado_invalido"
    );
}

#[test]
fn material_app_new_apaga_envios_antigos() {
    let root = temp("material-envios-antigos");
    std::fs::create_dir_all(root.join("envios/antigo")).unwrap();
    std::fs::write(root.join("envios/antigo/a.txt"), "x").unwrap();
    let (_app, _rx) = app_em(&root);
    assert!(!root.join("envios/antigo").exists());
}

#[test]
fn material_refazer_mantem_material_e_prints() {
    let (app, _rx) = app("material-refazer");
    let e = app.material_enviar("a.pdf", &pdf_de_teste(1)).unwrap();
    let id = app
        .material_criar(&criar_material(None), QUANDO, &[e])
        .unwrap();
    app.gerar(&id).unwrap();
    assert_eq!(status(&app, &id), SessionStatus::Draft);
    app.refazer(&id).unwrap();
    let dir = app.deps().store.dir(&id);
    assert!(dir.join("material.json").is_file());
    assert!(dir.join("crops/m001.png").is_file());
    assert!(dir.join("material/enviado/a.pdf").is_file());
    assert_eq!(status(&app, &id), SessionStatus::Draft);
}

/// O id que a próxima sessão de `criar_material` recebe: cria uma e exclui (a pasta sai).
fn proximo_id_de_material(app: &App<FakeDeps>) -> String {
    let id = app
        .material_criar(&criar_material(Some("x")), QUANDO, &[])
        .unwrap();
    app.excluir(&id).unwrap();
    id
}

#[test]
fn material_criar_que_falha_devolve_os_envios() {
    let (app, _rx) = app("material-falha-devolve");
    let pdf = app.material_enviar("Manual.pdf", &pdf_de_teste(1)).unwrap();
    let txt = app.material_enviar("notas.txt", b"anotacoes").unwrap();
    // uma pasta no lugar do material.json: a gravação dele falha depois dos dois arquivos movidos
    let id = proximo_id_de_material(&app);
    let sessao = app.deps().store.dir(&id);
    std::fs::create_dir_all(sessao.join("material.json")).unwrap();
    let envios = [pdf.clone(), txt.clone()];
    let e = app
        .material_criar(&criar_material(None), QUANDO, &envios)
        .unwrap_err();
    assert_eq!(
        e.mensagem,
        "Não consegui preparar o material. Tente de novo."
    );
    assert!(!sessao.exists(), "a sessão incompleta sai");
    assert!(app.sessoes().unwrap().is_empty());
    assert!(!app.ocupado());
    let envios_dir = pasta_envios(&app);
    assert!(envios_dir.join(&pdf).join("Manual.pdf").is_file());
    assert_eq!(
        std::fs::read(envios_dir.join(&txt).join("notas.txt")).unwrap(),
        b"anotacoes"
    );
    // o "Tente de novo" da UI manda os mesmos envios
    assert_eq!(
        app.material_criar(&criar_material(None), QUANDO, &envios)
            .unwrap(),
        id
    );
    let m = app.deps().store.material(&id).unwrap().unwrap();
    let nomes: Vec<&str> = m.arquivos.iter().map(|a| a.nome.as_str()).collect();
    assert_eq!(nomes, ["Manual.pdf", "notas.txt"]);
    assert_eq!(m.arquivos[0].prints, ["crops/m001.png"]);
    assert_eq!(envios_restantes(&app), 0);
}

/// `pdf_de_teste(1)` cifrado só com senha de dono (abre sem pedir senha).
fn pdf_so_com_senha_de_dono() -> Vec<u8> {
    use lopdf::{EncryptionState, EncryptionVersion, Object, Permissions};
    let mut doc = lopdf::Document::load_mem(&pdf_de_teste(1)).unwrap();
    let id = Object::string_literal(vec![7u8; 16]);
    doc.trailer.set("ID", vec![id.clone(), id]);
    let estado = EncryptionState::try_from(EncryptionVersion::V2 {
        document: &doc,
        owner_password: "dono",
        user_password: "",
        key_length: 128,
        permissions: Permissions::PRINTABLE,
    })
    .unwrap();
    doc.encrypt(&estado).unwrap();
    let mut out = Vec::new();
    doc.save_to(&mut out).unwrap();
    out
}

#[test]
fn material_pdf_que_nao_regrava_segue_com_prints() {
    let (app, _rx) = app("material-regravar-falha");
    let e = app
        .material_enviar("banco.pdf", &pdf_so_com_senha_de_dono())
        .unwrap();
    // uma pasta no lugar do .tmp da regravação: regravar o PDF falha
    let id = proximo_id_de_material(&app);
    let enviado = app.deps().store.dir(&id).join("material/enviado");
    std::fs::create_dir_all(enviado.join("banco.tmp")).unwrap();
    assert_eq!(
        app.material_criar(&criar_material(None), QUANDO, &[e])
            .unwrap(),
        id
    );
    let a = &app.deps().store.material(&id).unwrap().unwrap().arquivos[0];
    assert_eq!(
        a.falha.as_deref(),
        Some("Não deu para preparar este PDF para a IA.")
    );
    assert_eq!(a.paginas, Some(1));
    assert_eq!(a.prints, ["crops/m001.png"], "os prints saem mesmo assim");
    assert_eq!(status(&app, &id), SessionStatus::Ready);
}

#[test]
fn material_pdf_com_senha_de_dono_e_regravado_sem_protecao() {
    let (app, _rx) = app("material-regravar");
    let e = app
        .material_enviar("banco.pdf", &pdf_so_com_senha_de_dono())
        .unwrap();
    let id = app
        .material_criar(&criar_material(None), QUANDO, &[e])
        .unwrap();
    let a = &app.deps().store.material(&id).unwrap().unwrap().arquivos[0];
    assert_eq!((a.paginas, a.falha.as_deref()), (Some(1), None));
    let banco = app.deps().store.dir(&id).join("material/enviado/banco.pdf");
    assert!(!std::fs::read(banco)
        .unwrap()
        .windows(8)
        .any(|w| w == b"/Encrypt"));
}

#[cfg(windows)]
#[test]
fn material_enviado_leva_a_marca_da_internet() {
    const MARCA: &str = "[ZoneTransfer]\r\nZoneId=3\r\n";
    let zona = |p: &std::path::Path| {
        std::fs::read_to_string(format!("{}:Zone.Identifier", p.display())).ok()
    };
    let (app, _rx) = app("material-marca");
    let t = app.material_enviar("notas.txt", b"x").unwrap();
    let b = app
        .material_enviar("banco.pdf", &pdf_so_com_senha_de_dono())
        .unwrap();
    let envio = pasta_envios(&app).join(&t).join("notas.txt");
    assert_eq!(zona(&envio).as_deref(), Some(MARCA));
    let id = app
        .material_criar(&criar_material(None), QUANDO, &[t, b])
        .unwrap();
    let enviado = app.deps().store.dir(&id).join("material/enviado");
    assert_eq!(
        zona(&enviado.join("notas.txt")).as_deref(),
        Some(MARCA),
        "mover para a sessão mantém a marca"
    );
    let banco = enviado.join("banco.pdf");
    assert!(!std::fs::read(&banco)
        .unwrap()
        .windows(8)
        .any(|w| w == b"/Encrypt"));
    assert_eq!(
        zona(&banco).as_deref(),
        Some(MARCA),
        "o PDF regravado ganha a marca de novo"
    );
}

#[test]
fn material_criar_antes_da_configuracao_e_recusado() {
    let (app, _rx) = app("material-sem-config");
    let e = app.material_enviar("notas.txt", b"x").unwrap();
    app.deps().passos.lock().unwrap().insert(
        PassoId::Wiki,
        EstadoPasso::Falta {
            detalhe: "x".into(),
            acao: AcaoPasso::Conectar,
        },
    );
    let err = app
        .material_criar(&criar_material(None), QUANDO, std::slice::from_ref(&e))
        .unwrap_err();
    assert_eq!(err.kind, "configuracao");
    assert_eq!(
        err.mensagem,
        "Termine a configuração inicial antes de gravar."
    );
    assert!(app.sessoes().unwrap().is_empty());
    assert!(pasta_envios(&app).join(&e).join("notas.txt").is_file());
}

#[test]
fn precisa_processar_so_a_gravacao_sem_passos() {
    let (app, _rx) = app("precisa-processar");
    let id = app.gravar(&nova("Manual"), QUANDO).unwrap();
    app.encerrar().unwrap();
    assert!(app.detalhe(&id).unwrap().precisa_processar);
    app.processar(&id).unwrap();
    assert!(!app.detalhe(&id).unwrap().precisa_processar);
    let m = app
        .material_criar(&criar_material(Some("passos")), QUANDO, &[])
        .unwrap();
    let d = app.detalhe(&m).unwrap();
    assert_eq!(d.candidatos, None);
    assert!(
        !d.precisa_processar,
        "material não tem gravação para processar"
    );
    assert_eq!(
        serde_json::to_value(&d).unwrap()["precisa_processar"],
        false
    );
}

#[test]
fn processar_sessao_de_material_e_recusado() {
    let (app, rx) = app("processar-material");
    let id = app
        .material_criar(&criar_material(Some("passos")), QUANDO, &[])
        .unwrap();
    let _ = eventos(&rx);
    let e = app.processar(&id).unwrap_err();
    assert_eq!(
        (e.kind, e.mensagem.as_str()),
        (
            "estado_invalido",
            "Esta sessão não tem gravação para processar."
        )
    );
    assert!(eventos(&rx).is_empty(), "a sessão nem chega a ser ocupada");
    assert!(!app.deps().store.dir(&id).join("candidates.json").exists());
    assert_eq!(status(&app, &id), SessionStatus::Ready);
}
