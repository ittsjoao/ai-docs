mod common;

use common::*;
use screenmanual_core::commands::*;
use screenmanual_core::ports::*;

#[test]
fn apaga_so_a_pasta_da_sessao() {
    let store = FakeStore::with(
        "s1",
        Sess {
            candidates: Some(vec![]),
            ..Default::default()
        },
    );
    delete_session(&store, "s1").unwrap();
    assert!(store.list_ids().unwrap().is_empty());
}
