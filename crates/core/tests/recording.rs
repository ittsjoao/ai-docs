mod common;

use common::*;
use screenmanual_core::commands::*;
use screenmanual_core::domain::*;
use screenmanual_core::ports::SessionStore;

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

#[test]
fn start_creates_session_and_starts_recorder_in_its_dir() {
    let store = FakeStore::default();
    let rec = FakeRecorder::default();
    let (id, _h) = start_recording(
        &store,
        &rec,
        &nova(" Emitir NFS-e "),
        "2026-09-29T14:30:02-03:00",
        &CaptureConfig::default(),
    )
    .unwrap();
    assert_eq!(id, "2026-09-29_1430_emitir-nfs-e");
    assert_eq!(store.get(&id).meta.unwrap().title, "Emitir NFS-e");
    assert_eq!(
        rec.started.lock().unwrap()[0],
        std::path::PathBuf::from(&id)
    );
}

#[test]
fn pop_escolhido_na_lista_vai_para_a_sessao() {
    let store = FakeStore::default();
    let pedido = NovaGravacao {
        tipo: PopTipo::Editar,
        alvo: Some("FIS-25 · DASN-Mei".into()),
        alvo_id: Some("doc-25".into()),
        ..nova("DASN")
    };
    let (id, _h) = start_recording(
        &store,
        &FakeRecorder::default(),
        &pedido,
        "2026-09-29T14:30:02-03:00",
        &CaptureConfig::default(),
    )
    .unwrap();
    let meta = store.get(&id).meta.unwrap();
    assert_eq!(meta.alvo.as_deref(), Some("FIS-25 · DASN-Mei"));
    assert_eq!(meta.alvo_id.as_deref(), Some("doc-25"));
}

#[test]
fn same_minute_and_title_gets_suffix() {
    let store = FakeStore::default();
    let rec = FakeRecorder::default();
    let cfg = CaptureConfig::default();
    start_recording(
        &store,
        &rec,
        &nova("Emitir NFS-e"),
        "2026-09-29T14:30:02-03:00",
        &cfg,
    )
    .unwrap();
    let (id, _h) = start_recording(
        &store,
        &rec,
        &nova("Emitir NFS-e"),
        "2026-09-29T14:30:40-03:00",
        &cfg,
    )
    .unwrap();
    assert_eq!(id, "2026-09-29_1430_emitir-nfs-e-2");
}

#[test]
fn stop_saves_duration() {
    let store = FakeStore::default();
    let rec = FakeRecorder::default();
    let (id, h) = start_recording(
        &store,
        &rec,
        &nova("X"),
        "2026-09-29T14:30:02-03:00",
        &CaptureConfig::default(),
    )
    .unwrap();
    let stopped = h.stopped.clone();
    stop_recording(&store, &id, h).unwrap();
    let meta = store.get(&id).meta.unwrap();
    assert_eq!(meta.duration_ms, Some(60_000));
    assert!(*stopped.lock().unwrap());
}

#[test]
fn pedido_invalido_e_recusado_antes_de_criar() {
    let store = FakeStore::default();
    let rec = FakeRecorder::default();
    let mut n = nova("Atualizar NFS-e");
    n.tipo = PopTipo::Editar;
    n.escopo = Escopo::Parte;
    n.alvo = Some("doc-1".into());
    let r = start_recording(
        &store,
        &rec,
        &n,
        "2026-09-29T14:30:02-03:00",
        &CaptureConfig::default(),
    );
    assert!(r.is_err());
    assert!(store.list_ids().unwrap().is_empty());
    assert!(rec.started.lock().unwrap().is_empty());
}

#[test]
fn start_grava_o_pedido_na_sessao() {
    let store = FakeStore::default();
    let rec = FakeRecorder::default();
    let mut n = nova("Atualizar NFS-e");
    n.tipo = PopTipo::Editar;
    n.escopo = Escopo::Parte;
    n.alvo = Some("doc-1".into());
    n.o_que_mudou = Some("O botão mudou".into());
    let (id, _h) = start_recording(
        &store,
        &rec,
        &n,
        "2026-09-29T14:30:02-03:00",
        &CaptureConfig::default(),
    )
    .unwrap();
    let m = store.get(&id).meta.unwrap();
    assert_eq!(m.tipo, PopTipo::Editar);
    assert_eq!(m.alvo.as_deref(), Some("doc-1"));
    assert_eq!(m.escopo, Some(Escopo::Parte));
    assert_eq!(m.o_que_mudou.as_deref(), Some("O botão mudou"));
}
