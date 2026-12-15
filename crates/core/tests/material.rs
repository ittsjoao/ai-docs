mod common;

use common::*;
use screenmanual_core::commands::*;
use screenmanual_core::domain::*;
use screenmanual_core::ports::*;

fn novo(tipo: PopTipo, texto: Option<&str>) -> NovoMaterial {
    NovoMaterial {
        titulo: "  Emitir NFS-e ".into(),
        tipo,
        alvo: Some("doc-1".into()),
        alvo_id: Some("id-1".into()),
        texto: texto.map(Into::into),
    }
}

const QUANDO: &str = "2026-09-29T14:30:02-03:00";

#[test]
fn cria_sessao_de_material_pronta_para_gerar() {
    let store = FakeStore::default();
    let id =
        criar_sessao_material(&store, &novo(PopTipo::Criar, Some("passos")), 0, QUANDO).unwrap();
    assert_eq!(id, "2026-09-29_1430_emitir-nfs-e");
    let m = store.get(&id).meta.unwrap();
    assert_eq!(m.origem, Origem::Material);
    assert_eq!(m.title, "Emitir NFS-e");
    assert_eq!(m.escopo, None);
    assert_eq!(m.duration_ms, None);
    // texto de criação não vira "o que mudou"
    assert_eq!(m.o_que_mudou, None);
    // gerar não exige gravação processada, só o material.json que o app grava depois
    store
        .save_material(
            &id,
            &MaterialInfo {
                arquivos: vec![],
                texto: Some("passos".into()),
            },
        )
        .unwrap();
    let agent = FakeAgent::ok();
    assert!(gerar_pop(&store, &agent, &id, &mut |_: &str| {}).is_ok());
}

#[test]
fn sessao_de_material_sem_material_json_nao_gera() {
    let store = FakeStore::default();
    let id =
        criar_sessao_material(&store, &novo(PopTipo::Criar, Some("passos")), 0, QUANDO).unwrap();
    let agent = FakeAgent::ok();
    let e = gerar_pop(&store, &agent, &id, &mut |_: &str| {}).unwrap_err();
    assert!(matches!(e, CommandError::InvalidState(_)), "{e}");
    assert!(agent.acoes.lock().unwrap().is_empty(), "a IA nem roda");
}

#[test]
fn edicao_guarda_o_texto_e_id_repetido_ganha_sufixo() {
    let store = FakeStore::default();
    let n = novo(PopTipo::Editar, Some("  mudou o botao "));
    let a = criar_sessao_material(&store, &n, 1, QUANDO).unwrap();
    let b = criar_sessao_material(&store, &n, 1, QUANDO).unwrap();
    assert_eq!(b, format!("{a}-2"));
    let m = store.get(&a).meta.unwrap();
    assert_eq!(m.o_que_mudou.as_deref(), Some("mudou o botao"));
    assert_eq!(m.alvo.as_deref(), Some("doc-1"));
    assert_eq!(m.alvo_id.as_deref(), Some("id-1"));
}

#[test]
fn pedido_invalido_nao_cria_sessao() {
    let store = FakeStore::default();
    let e = criar_sessao_material(&store, &novo(PopTipo::Criar, None), 0, QUANDO).unwrap_err();
    assert!(e.to_string().contains("Envie um arquivo"));
    assert!(store.list_ids().unwrap().is_empty());
}
