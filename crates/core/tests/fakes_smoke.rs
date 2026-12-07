mod common;

use common::*;
use screenmanual_core::ports::*;

#[test]
fn fake_store_guarda_ajustes_e_clear_ia_limpa() {
    let store = FakeStore::with("s1", Sess::default());
    store.append_ajuste("s1", "troque o título").unwrap();
    assert_eq!(store.get("s1").ajustes, vec!["troque o título".to_string()]);
    store.edit_sess("s1", |s| s.pop_md = Some("# POP".into()));
    store.clear_ia("s1").unwrap();
    assert_eq!(store.pop_md("s1").unwrap(), None);
    assert!(store.get("s1").ajustes.is_empty());
}
