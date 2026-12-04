mod common;

use common::*;
use screenmanual_core::commands::*;
use screenmanual_core::domain::*;

fn session() -> FakeStore {
    let s = Sess {
        meta: Some(meta("s1", "Emitir NFS-e", "2026-09-29T14:30:02-03:00")),
        events: vec![
            Event::Window {
                t: 0,
                app: "erp.exe".into(),
                title: "ERP".into(),
                url: None,
            },
            click_ev(3000),
            Event::SessionEnd { t: 9000 },
        ],
        ..Default::default()
    };
    FakeStore::with("s1", s)
}

#[test]
fn builds_candidates_and_crops() {
    let store = session();
    let img = FakeImaging::default();
    let n = process_session(&store, &img, "s1", &BuildConfig::default()).unwrap();
    assert_eq!(n, 2, "switch inicial + clique");
    let saved = store.get("s1");
    assert_eq!(saved.candidates.unwrap().len(), 2);
    assert_eq!(img.specs.lock().unwrap().len(), 2, "crop + contexto");
    assert_eq!(saved.error, None);
}

#[test]
fn processar_grava_registro() {
    let store = session();
    let img = FakeImaging::default();
    process_session(&store, &img, "s1", &BuildConfig::default()).unwrap();
    let registro = store.get("s1").registro.expect("registro.md");
    assert!(registro.starts_with("# Registro da gravação:"));
}

#[test]
fn failure_is_recorded_on_session() {
    let store = session();
    let img = FakeImaging {
        fail: Some("sem espaço em disco".into()),
        ..Default::default()
    };
    let err = process_session(&store, &img, "s1", &BuildConfig::default());
    assert!(err.is_err());
    assert_eq!(
        store.get("s1").error.as_deref(),
        Some("sem espaço em disco")
    );
}
