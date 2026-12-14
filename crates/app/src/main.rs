//! Composition root do app (spec §4, adendo 2026-10-05 §3).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod atualizacao;
mod commands;
mod real;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use screenmanual_app::{
    texto_gravacao_iniciada, texto_notificacao, texto_perguntas, App, EstadoGravacao, Evento,
};
use screenmanual_core::domain::{Atalho, Atalhos};
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, WindowEvent};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};
use tauri_plugin_notification::NotificationExt;

/// Atalhos de gravação registrados?
static ATALHOS: AtomicBool = AtomicBool::new(false);

/// Par efetivamente registrado no sistema; é este que se desregistra ao parar.
static REGISTRADOS: Mutex<Option<Atalhos>> = Mutex::new(None);

pub type AppState = Arc<App<real::RealDeps>>;

/// Atalhos da config em uso; o handler global compara com estes.
static ATUAIS: Mutex<Option<Atalhos>> = Mutex::new(None);

fn atuais() -> Atalhos {
    ATUAIS.lock().unwrap().unwrap_or_default()
}

fn atalho(a: &Atalho) -> Shortcut {
    let mut mods = Modifiers::empty();
    if a.ctrl {
        mods |= Modifiers::CONTROL;
    }
    if a.alt {
        mods |= Modifiers::ALT;
    }
    let nome = if a.tecla.is_ascii_digit() {
        format!("Digit{}", a.tecla)
    } else {
        format!("Key{}", a.tecla)
    };
    // `Atalho` só guarda A-Z e 0-9, que sempre têm `Code`
    Shortcut::new(
        Some(mods),
        nome.parse::<Code>().expect("tecla de atalho válida"),
    )
}

fn registrados(a: &Atalhos) -> [Shortcut; 2] {
    [atalho(&a.pausar), atalho(&a.marcar)]
}

/// Depois de salvar a config: passa a valer o novo par; se já estão registrados (gravando),
/// troca no sistema. Chamado pelo comando `salvar_config`.
/// O serviço recusa trocar atalhos durante a gravação, então aqui nada está registrado.
pub fn trocar_atalhos(novos: Atalhos) {
    *ATUAIS.lock().unwrap() = Some(novos);
}

/// Registra os atalhos da gravação; o que outro programa já ocupa vira aviso na UI.
fn registrar_atalhos(app: &AppHandle) {
    let a = atuais();
    *REGISTRADOS.lock().unwrap() = Some(a);
    let atalhos = app.global_shortcut();
    let falhas: Vec<String> = [a.pausar, a.marcar]
        .into_iter()
        .filter(|x| atalhos.register(atalho(x)).is_err())
        .map(|x| format!("Não consegui ativar o atalho {x}; use o botão Pausar."))
        .collect();
    if !falhas.is_empty() {
        let _ = app.emit(
            "app",
            serde_json::json!({"evento": "aviso", "texto": falhas.join(" ")}),
        );
    }
}

fn estado(app: &AppHandle) -> AppState {
    app.state::<AppState>().inner().clone()
}

/// Círculo de 32×32 na cor do estado (spec §5: vermelho gravando, amarelo pausado).
fn icone(e: EstadoGravacao) -> Image<'static> {
    let [r, g, b] = match e {
        EstadoGravacao::Gravando => [220, 38, 38],
        EstadoGravacao::Pausado => [234, 179, 8],
        EstadoGravacao::Parado => [100, 116, 139],
    };
    let mut px = Vec::with_capacity(32 * 32 * 4);
    for y in 0..32 {
        for x in 0..32 {
            let (dx, dy) = (x as f32 - 15.5, y as f32 - 15.5);
            let alfa = if dx * dx + dy * dy <= 14.0 * 14.0 {
                255
            } else {
                0
            };
            px.extend_from_slice(&[r, g, b, alfa]);
        }
    }
    Image::new_owned(px, 32, 32)
}

fn mostrar(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

/// "Sair" da bandeja: com gravação ou geração em andamento, a UI confirma antes.
fn sair(app: &AppHandle) {
    if estado(app).ocupado() {
        mostrar(app);
        let _ = app.emit("app", serde_json::json!({"evento": "confirmar_sair"}));
    } else {
        app.exit(0);
    }
}

/// Repassa o evento à UI. Antes disso, atualiza a bandeja e os atalhos e notifica o fim.
fn ao_evento(app: &AppHandle, ev: Evento) {
    match &ev {
        Evento::Gravacao { estado, .. } => {
            if let Some(tray) = app.tray_by_id("main") {
                let _ = tray.set_icon(Some(icone(*estado)));
            }
            let atalhos = app.global_shortcut();
            // Sem `is_registered`/`unregister_all`: o plugin chama o handler com o lock dos atalhos
            // preso, e `unregister_all` segura esse lock esperando a thread principal.
            if *estado == EstadoGravacao::Parado {
                if ATALHOS.swap(false, Ordering::SeqCst) {
                    if let Some(a) = REGISTRADOS.lock().unwrap().take() {
                        let _ = atalhos.unregister_multiple(registrados(&a));
                    }
                }
                mostrar(app);
            } else if !ATALHOS.swap(true, Ordering::SeqCst) {
                // parado -> gravando: a gravação acabou de começar
                registrar_atalhos(app);
                let (titulo, corpo) = texto_gravacao_iniciada(&atuais());
                let _ = app
                    .notification()
                    .builder()
                    .title(titulo)
                    .body(corpo)
                    .show();
            }
        }
        // a pessoa mesma clicou em Cancelar: não é falha para notificar
        Evento::Fim {
            kind: Some("cancelada"),
            ..
        } => {}
        Evento::Fim {
            titulo,
            acao,
            pop,
            erro,
            ..
        } => {
            let (titulo, corpo) = texto_notificacao(*acao, titulo, pop.as_deref(), erro.as_deref());
            let _ = app
                .notification()
                .builder()
                .title(titulo)
                .body(corpo)
                .show();
        }
        Evento::Perguntas { titulo, .. } => {
            let (titulo, corpo) = texto_perguntas(titulo);
            let _ = app
                .notification()
                .builder()
                .title(titulo)
                .body(corpo)
                .show();
        }
        _ => {}
    }
    let _ = app.emit("app", &ev);
}

fn criar_bandeja(app: &AppHandle) -> tauri::Result<()> {
    let menu = Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, "gravar", "▶ Gravar", true, None::<&str>)?,
            &MenuItem::with_id(app, "pausar", "⏸ Pausar / retomar", true, None::<&str>)?,
            &MenuItem::with_id(app, "parar", "■ Parar", true, None::<&str>)?,
            &MenuItem::with_id(app, "abrir", "Abrir", true, None::<&str>)?,
            &MenuItem::with_id(app, "sair", "Sair", true, None::<&str>)?,
        ],
    )?;
    TrayIconBuilder::with_id("main")
        .icon(icone(EstadoGravacao::Parado))
        .tooltip("Pops")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, ev| match ev.id.as_ref() {
            "gravar" => {
                mostrar(app);
                let _ = app.emit("app", serde_json::json!({"evento": "pedir_titulo"}));
            }
            "pausar" => {
                let st = estado(app);
                std::thread::spawn(move || {
                    let _ = st.pausar();
                });
            }
            "parar" => {
                let st = estado(app);
                std::thread::spawn(move || {
                    let _ = st.parar();
                });
            }
            "abrir" => mostrar(app),
            "sair" => sair(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, ev| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = ev
            {
                mostrar(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

fn main() {
    screenmanual_capture::set_dpi_awareness();
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            mostrar(app)
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, atalho, ev| {
                    if ev.state() != ShortcutState::Pressed {
                        return;
                    }
                    // Em outra thread: o plugin chama este handler com o lock dos atalhos preso.
                    let st = estado(app);
                    let a = atuais();
                    if atalho == &self::atalho(&a.pausar) {
                        std::thread::spawn(move || {
                            let _ = st.pausar();
                        });
                    } else if atalho == &self::atalho(&a.marcar) {
                        std::thread::spawn(move || {
                            let _ = st.marcar();
                        });
                    }
                })
                .build(),
        )
        .setup(|app| {
            let deps = real::RealDeps::new()?;
            let config_file = deps.paths.config_file();
            // config ilegível: segue com o padrão; o erro aparece quando a UI pedir a config
            if let Ok(cfg) = screenmanual_settings::AppConfig::load(&config_file) {
                *ATUAIS.lock().unwrap() = Some(cfg.captura.atalhos);
            }
            let handle = app.handle().clone();
            let state: AppState = Arc::new(App::new(
                deps,
                config_file,
                Box::new(move |ev| ao_evento(&handle, ev)),
            ));
            app.manage(state);
            criar_bandeja(app.handle())?;
            atualizacao::vigiar(app.handle().clone());
            Ok(())
        })
        .on_window_event(|w, ev| {
            if let WindowEvent::CloseRequested { api, .. } = ev {
                api.prevent_close();
                let _ = w.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::inicio,
            commands::atualizacao_pendente,
            commands::atualizar,
            commands::sessoes,
            commands::detalhe,
            commands::registro,
            commands::texto_pop,
            commands::print,
            commands::config,
            commands::salvar_config,
            commands::editar_skill,
            commands::restaurar_skill,
            commands::gravar,
            commands::pops_wiki,
            commands::pausar,
            commands::marcar,
            commands::parar,
            commands::processar,
            commands::gerar,
            commands::ajustar,
            commands::editar_print,
            commands::prints,
            commands::publicar,
            commands::refazer,
            commands::converter_em_edicao,
            commands::cancelar,
            commands::perguntas,
            commands::responder,
            commands::pular,
            commands::cancelar_perguntas,
            commands::excluir,
            commands::abrir_link,
            commands::abrir_pasta,
            commands::material_enviar,
            commands::material_descartar,
            commands::material_criar,
            commands::abrir_material,
            commands::fazer_login,
            commands::colar_codigo_login,
            commands::configuracao,
            commands::executar_passo,
            commands::sair,
        ])
        .run(tauri::generate_context!())
        .expect("falha ao iniciar o Pops");
}
