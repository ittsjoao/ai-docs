//! `#[tauri::command]` finos: cada um chama o `App` numa thread de bloqueio (spec 2026-10-05 §3).
use screenmanual_app::{
    validar_id, ApiError, App, Deps, Detalhe, EstadoGravacao, Inicio, ListaPops, Passo, PassoId,
};
use screenmanual_core::domain::{
    Candidate, EdicaoPrint, NovaGravacao, NovoMaterial, Perguntas, Respostas,
};
use screenmanual_core::ports::{AgentOutcome, SessionStore};
use screenmanual_core::queries::SessionSummary;
use screenmanual_settings::AppConfig;
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

use crate::atualizacao;
use crate::real::RealDeps;
use crate::AppState;

type St<'a> = State<'a, AppState>;

async fn bloq<T, F>(st: &AppState, f: F) -> Result<T, ApiError>
where
    T: Send + 'static,
    F: FnOnce(&App<RealDeps>) -> Result<T, ApiError> + Send + 'static,
{
    let st = st.clone();
    tauri::async_runtime::spawn_blocking(move || f(&st))
        .await
        .map_err(|e| ApiError::new("outro", e.to_string()))?
}

fn falha(e: impl std::fmt::Display) -> ApiError {
    ApiError::new("outro", e.to_string())
}

#[tauri::command]
pub async fn inicio(st: St<'_>) -> Result<Inicio, ApiError> {
    bloq(&st, |a| a.inicio()).await
}

#[tauri::command]
pub async fn sessoes(st: St<'_>) -> Result<Vec<SessionSummary>, ApiError> {
    bloq(&st, |a| a.sessoes()).await
}

#[tauri::command]
pub async fn detalhe(st: St<'_>, id: String) -> Result<Detalhe, ApiError> {
    bloq(&st, move |a| a.detalhe(&id)).await
}

#[tauri::command]
pub async fn registro(st: St<'_>, id: String) -> Result<Vec<Candidate>, ApiError> {
    bloq(&st, move |a| a.registro(&id)).await
}

#[tauri::command]
pub async fn texto_pop(st: St<'_>, id: String) -> Result<Option<String>, ApiError> {
    bloq(&st, move |a| a.texto_pop(&id)).await
}

/// Bytes crus: chegam à UI como ArrayBuffer (sem base64).
#[tauri::command]
pub async fn print(st: St<'_>, id: String, rel: String) -> Result<tauri::ipc::Response, ApiError> {
    bloq(&st, move |a| a.print(&id, &rel))
        .await
        .map(tauri::ipc::Response::new)
}

#[tauri::command]
pub async fn editar_print(
    st: St<'_>,
    id: String,
    origem: String,
    edicao: EdicaoPrint,
) -> Result<String, ApiError> {
    bloq(&st, move |a| a.editar_print(&id, &origem, &edicao)).await
}

#[tauri::command]
pub async fn prints(st: St<'_>, id: String) -> Result<Vec<String>, ApiError> {
    bloq(&st, move |a| a.prints(&id)).await
}

#[tauri::command]
pub async fn config(st: St<'_>) -> Result<AppConfig, ApiError> {
    bloq(&st, |a| a.config()).await
}

#[tauri::command]
pub async fn salvar_config(st: St<'_>, cfg: serde_json::Value) -> Result<(), ApiError> {
    let cfg = screenmanual_app::config_da_ui(cfg)?;
    let atalhos = cfg.captura.atalhos;
    bloq(&st, move |a| a.salvar_config(&cfg)).await?;
    crate::trocar_atalhos(atalhos);
    Ok(())
}

#[tauri::command]
pub async fn editar_skill(st: St<'_>) -> Result<(), ApiError> {
    bloq(&st, |a| a.editar_skill()).await
}

#[tauri::command]
pub async fn restaurar_skill(st: St<'_>) -> Result<(), ApiError> {
    bloq(&st, |a| a.restaurar_skill()).await
}

#[tauri::command]
pub async fn gravar(st: St<'_>, nova: NovaGravacao, quando: String) -> Result<String, ApiError> {
    bloq(&st, move |a| a.gravar(&nova, &quando)).await
}

/// Lista dos POPs da wiki; sem `forcar` vem do cache, se houver.
#[tauri::command]
pub async fn pops_wiki(st: St<'_>, forcar: bool) -> Result<ListaPops, ApiError> {
    bloq(&st, move |a| a.pops_wiki(forcar)).await
}

#[tauri::command]
pub async fn pausar(st: St<'_>) -> Result<EstadoGravacao, ApiError> {
    bloq(&st, |a| a.pausar()).await
}

#[tauri::command]
pub async fn marcar(st: St<'_>) -> Result<(), ApiError> {
    bloq(&st, |a| a.marcar()).await
}

#[tauri::command]
pub async fn parar(st: St<'_>) -> Result<String, ApiError> {
    bloq(&st, |a| a.parar()).await
}

#[tauri::command]
pub async fn processar(st: St<'_>, id: String) -> Result<usize, ApiError> {
    bloq(&st, move |a| a.processar(&id)).await
}

#[tauri::command]
pub async fn gerar(st: St<'_>, id: String) -> Result<AgentOutcome, ApiError> {
    bloq(&st, move |a| a.gerar(&id)).await
}

#[tauri::command]
pub async fn ajustar(st: St<'_>, id: String, texto: String) -> Result<AgentOutcome, ApiError> {
    bloq(&st, move |a| a.ajustar(&id, &texto)).await
}

#[tauri::command]
pub async fn publicar(st: St<'_>, id: String) -> Result<AgentOutcome, ApiError> {
    bloq(&st, move |a| a.publicar(&id)).await
}

#[tauri::command]
pub async fn converter_em_edicao(st: St<'_>, id: String) -> Result<AgentOutcome, ApiError> {
    bloq(&st, move |a| a.converter_em_edicao(&id)).await
}

#[tauri::command]
pub async fn refazer(st: St<'_>, id: String) -> Result<AgentOutcome, ApiError> {
    bloq(&st, move |a| a.refazer(&id)).await
}

#[tauri::command]
pub fn cancelar(st: St<'_>) {
    st.cancelar();
}

#[tauri::command]
pub fn abrir_link(app: AppHandle, url: String) -> Result<(), ApiError> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err(ApiError::new("estado_invalido", "link inválido"));
    }
    app.opener().open_url(url, None::<&str>).map_err(falha)
}

#[tauri::command]
pub fn abrir_pasta(app: AppHandle, st: St<'_>, id: String) -> Result<(), ApiError> {
    validar_id(&id)?;
    let dir = st.deps().store().dir(&id);
    if !dir.is_dir() {
        return Err(ApiError::new("estado_invalido", "sessão inválida"));
    }
    app.opener()
        .open_path(dir.display().to_string(), None::<&str>)
        .map_err(falha)
}

/// Desfaz o `encodeURIComponent` do nome enviado pela UI (no cabeçalho só cabe ASCII).
fn decodificar_nome(bruto: &str) -> Result<String, ApiError> {
    let invalido = || ApiError::new("estado_invalido", "nome do arquivo inválido");
    let b = bruto.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let par = bruto.get(i + 1..i + 3).ok_or_else(invalido)?;
            out.push(u8::from_str_radix(par, 16).map_err(|_| invalido())?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).map_err(|_| invalido())
}

/// Corpo cru (sem base64): o nome vai no cabeçalho `x-nome`, em `encodeURIComponent`.
#[tauri::command]
pub async fn material_enviar(
    request: tauri::ipc::Request<'_>,
    st: St<'_>,
) -> Result<String, ApiError> {
    let nome = request
        .headers()
        .get("x-nome")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| ApiError::new("estado_invalido", "nome do arquivo ausente"))?;
    let nome = decodificar_nome(nome)?;
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err(ApiError::new("estado_invalido", "arquivo não recebido"));
    };
    // `request` empresta o corpo; uma cópia só, direto para a thread de bloqueio.
    let bytes = bytes.clone();
    bloq(&st, move |a| a.material_enviar(&nome, &bytes)).await
}

#[tauri::command]
pub async fn material_descartar(st: St<'_>, envios: Vec<String>) -> Result<(), ApiError> {
    bloq(&st, move |a| a.material_descartar(&envios)).await
}

#[tauri::command]
pub async fn material_criar(
    st: St<'_>,
    nova: NovoMaterial,
    quando: String,
    envios: Vec<String>,
) -> Result<String, ApiError> {
    bloq(&st, move |a| a.material_criar(&nova, &quando, &envios)).await
}

/// Abre um arquivo do material no programa padrão; o nome é conferido contra o `material.json`.
#[tauri::command]
pub fn abrir_material(
    app: AppHandle,
    st: St<'_>,
    id: String,
    nome: String,
) -> Result<(), ApiError> {
    validar_id(&id)?;
    let caminho = st.arquivo_material(&id, &nome)?;
    app.opener()
        .open_path(caminho.display().to_string(), None::<&str>)
        .map_err(falha)
}

/// Abre o login do Claude no navegador (spec §7.2); bloqueia até a pessoa terminar.
#[tauri::command]
pub async fn fazer_login(st: St<'_>) -> Result<(), ApiError> {
    bloq(&st, |a| a.entrar(PassoId::Claude).map_err(falha)).await
}

/// O código que o login do Claude mostrou no navegador, para o login aberto.
#[tauri::command]
pub fn colar_codigo_login(st: St<'_>, codigo: String) -> Result<(), ApiError> {
    st.colar_codigo(&codigo)
}

#[tauri::command]
pub async fn configuracao(st: St<'_>) -> Result<Vec<Passo>, ApiError> {
    bloq(&st, |a| Ok(a.configuracao())).await
}

#[tauri::command]
pub async fn executar_passo(st: St<'_>, passo: PassoId) -> Result<Vec<Passo>, ApiError> {
    bloq(&st, move |a| a.executar_passo(passo)).await
}

#[tauri::command]
pub async fn sair(app: AppHandle, st: St<'_>) -> Result<(), ApiError> {
    bloq(&st, |a| a.encerrar()).await?;
    app.exit(0);
    Ok(())
}

#[tauri::command]
pub async fn perguntas(st: St<'_>, id: String) -> Result<Option<Perguntas>, ApiError> {
    bloq(&st, move |a| a.perguntas(&id)).await
}

#[tauri::command]
pub async fn responder(
    st: St<'_>,
    id: String,
    respostas: Respostas,
) -> Result<AgentOutcome, ApiError> {
    bloq(&st, move |a| a.responder(&id, &respostas)).await
}

#[tauri::command]
pub async fn pular(st: St<'_>, id: String) -> Result<AgentOutcome, ApiError> {
    bloq(&st, move |a| a.pular(&id)).await
}

#[tauri::command]
pub async fn excluir(st: St<'_>, id: String) -> Result<(), ApiError> {
    bloq(&st, move |a| a.excluir(&id)).await
}

#[tauri::command]
pub async fn cancelar_perguntas(st: St<'_>, id: String) -> Result<(), ApiError> {
    bloq(&st, move |a| a.cancelar_perguntas(&id)).await
}

/// Versão nova já encontrada, se houver; o evento `atualizacao` pode ter saído antes da UI ouvir.
#[tauri::command]
pub fn atualizacao_pendente() -> Option<String> {
    atualizacao::versao_pendente()
}

/// Instala a versão nova; recusa com gravação ou geração em andamento.
#[tauri::command]
pub async fn atualizar(st: St<'_>) -> Result<(), ApiError> {
    if st.ocupado() {
        return Err(ApiError::new(
            "ocupado",
            "Termine a gravação ou espere a IA antes de atualizar.",
        ));
    }
    atualizacao::instalar().await
}

#[cfg(test)]
mod tests {
    use super::decodificar_nome;

    #[test]
    fn decodifica_nome_com_acento_e_espaco() {
        assert_eq!(
            decodificar_nome("Emiss%C3%A3o%20NF.pdf").unwrap(),
            "Emissão NF.pdf"
        );
        assert_eq!(decodificar_nome("a.txt").unwrap(), "a.txt");
    }

    #[test]
    fn recusa_percent_malformado() {
        assert!(decodificar_nome("a%zz.pdf").is_err());
        assert!(decodificar_nome("a%E").is_err());
        assert!(decodificar_nome("a%").is_err());
        assert!(decodificar_nome("%C3.pdf").is_err());
    }
}
