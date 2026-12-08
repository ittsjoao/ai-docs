//! Atualização automática: confere a última Release do GitHub (`latest.json`, assinado com a chave
//! de `plugins.updater.pubkey`) ao abrir e a cada 6 horas; com versão nova, avisa a UI e o Windows.
//! Instalar fecha o Pops, roda o instalador NSIS em modo passivo e abre a versão nova.
use std::sync::Mutex;
use std::time::Duration;

use screenmanual_app::ApiError;
use tauri::{AppHandle, Emitter};
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_updater::{Update, UpdaterExt};

const INTERVALO: Duration = Duration::from_secs(6 * 60 * 60);

/// Última versão nova encontrada; `instalar` a usa sem conferir de novo.
static PENDENTE: Mutex<Option<Update>> = Mutex::new(None);

pub fn versao_pendente() -> Option<String> {
    PENDENTE.lock().unwrap().as_ref().map(|u| u.version.clone())
}

/// Laço de conferência numa thread própria; falha de rede só espera a próxima rodada.
pub fn vigiar(app: AppHandle) {
    std::thread::spawn(move || loop {
        tauri::async_runtime::block_on(conferir(&app));
        std::thread::sleep(INTERVALO);
    });
}

async fn conferir(app: &AppHandle) {
    let Ok(Some(update)) = async { app.updater()?.check().await }.await else {
        return;
    };
    let versao = update.version.clone();
    let nova = versao_pendente().as_deref() != Some(versao.as_str());
    *PENDENTE.lock().unwrap() = Some(update);
    if !nova {
        return;
    }
    let _ = app
        .notification()
        .builder()
        .title(format!("Pops {versao} disponível"))
        .body("Abra o Pops e clique em Atualizar.")
        .show();
    let _ = app.emit(
        "app",
        serde_json::json!({"evento": "atualizacao", "versao": versao}),
    );
}

/// Baixa e instala a versão pendente. No Windows o plugin encerra o Pops antes do instalador.
pub async fn instalar() -> Result<(), ApiError> {
    let update = PENDENTE
        .lock()
        .unwrap()
        .clone()
        .ok_or_else(|| ApiError::new("estado_invalido", "Não há versão nova para instalar."))?;
    update
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(|e| ApiError::new("outro", format!("Não consegui atualizar: {e}")))
}
