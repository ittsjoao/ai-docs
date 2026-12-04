use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use screenmanual_agent::{
    check_claude, install_skill_dir, AmbienteFaltando, ClaudeAgent, LoginRequired, MCP_CONFIG,
    SKILL_FILES, SKILL_MD,
};
use screenmanual_core::domain::{PopAcao, PopFase, PopResult};
use screenmanual_core::ports::{AgentOutcome, PopAgent};

const FAKE: &str = env!("CARGO_BIN_EXE_fake_claude");
const STALE: &str = r#"{"fase":"rascunho","url":"velho"}"#;

fn session(name: &str, mode: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("smagent-{name}-{nanos}"));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("fake-mode.txt"), mode).unwrap();
    dir
}

fn agent() -> ClaudeAgent {
    ClaudeAgent::new(
        PathBuf::from(FAKE),
        PathBuf::from(r"C:\pasta-do-app"),
        PathBuf::from(r"C:\python\python.exe"),
        PathBuf::from(r"C:\skills\criar-pop"),
        "sonnet",
    )
}

fn pronto(o: anyhow::Result<AgentOutcome>) -> PopResult {
    let AgentOutcome::Pronto(r) = o.unwrap() else {
        panic!("esperava Pronto")
    };
    r
}

fn run(
    agent: &ClaudeAgent,
    dir: &Path,
    acao: PopAcao,
) -> (anyhow::Result<AgentOutcome>, Vec<String>) {
    let mut seen = vec![];
    let result = agent.run(dir, acao, &mut |p| seen.push(p.to_string()));
    (result, seen)
}

#[test]
fn gerar_runs_claude_in_the_session_and_reads_result_json() {
    let dir = session("ok", "ok");
    std::fs::write(dir.join("result.json"), STALE).unwrap();
    // herdado do ambiente do app: não pode chegar ao Claude
    std::env::set_var("OUTLINE_URL", "https://wiki.x");
    std::env::set_var("OUTLINE_API_TOKEN", "segredo");
    let (result, seen) = run(&agent(), &dir, PopAcao::Criar);
    let result = pronto(result);
    assert_eq!(result.url.as_deref(), Some("https://wiki.x/doc/a"));
    assert_eq!(result.fase, PopFase::Rascunho);
    assert_eq!(
        seen,
        [
            "lendo as imagens da gravação",
            "montando o documento do POP"
        ],
        "repetições seguidas viram uma"
    );

    let fake: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join("fake-args.json")).unwrap())
            .unwrap();
    let args: Vec<&str> = fake["args"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a.as_str().unwrap())
        .collect();
    assert_eq!(&args[..2], ["-p", "/criar-pop app criar"]);
    assert!(args.contains(&"Edit(./result.json)") && args.contains(&"sonnet"));
    assert!(fake["outline_url"].is_null() && fake["token"].is_null());
    assert_eq!(fake["pops_python"], r"C:\python\python.exe");
    assert_eq!(fake["pops_skill_dir"], r"C:\skills\criar-pop");
    assert_eq!(fake["pythonioencoding"], "utf-8");
    assert!(
        fake["path"]
            .as_str()
            .unwrap()
            .starts_with(r"C:\pasta-do-app;"),
        "{}",
        fake["path"]
    );

    let cwd = fake["cwd"].as_str().unwrap();
    assert!(!cwd.starts_with(r"\\?\"), "{cwd}");
    let long = std::fs::canonicalize(&dir).unwrap();
    let long = long.to_string_lossy();
    let long = long.strip_prefix(r"\\?\").unwrap_or(&long);
    if !long.contains('~') {
        assert!(!cwd.contains('~'), "{cwd}");
    }
    assert_eq!(cwd, long);

    let logs: Vec<_> = std::fs::read_dir(dir.join("logs"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.file_name().unwrap() != "mcp.json")
        .collect();
    assert_eq!(logs.len(), 1);
    assert!(std::fs::read_to_string(&logs[0])
        .unwrap()
        .contains(r#""type":"result""#));
}

#[test]
fn missing_result_json_is_an_error_and_the_stale_one_is_gone() {
    let dir = session("noresult", "noresult");
    std::fs::write(dir.join("result.json"), STALE).unwrap();
    let err = run(&agent(), &dir, PopAcao::Ajustar)
        .0
        .unwrap_err()
        .to_string();
    assert!(
        err.contains("sem gravar result.json") && err.contains("OUTLINE_API_TOKEN inválido"),
        "{err}"
    );
    assert!(
        !dir.join("result.json").exists(),
        "o result.json antigo não pode passar por resultado novo"
    );
}

#[test]
fn login_errors_are_typed_for_the_ui() {
    let err = run(&agent(), &session("login", "login"), PopAcao::Criar)
        .0
        .unwrap_err();
    assert!(err.downcast_ref::<LoginRequired>().is_some(), "{err}");
}

#[test]
fn timeout_kills_claude() {
    let mut a = agent();
    a.timeout = Duration::from_secs(2);
    let started = Instant::now();
    let err = run(&a, &session("timeout", "sleep"), PopAcao::Criar)
        .0
        .unwrap_err()
        .to_string();
    assert!(err.contains("tempo limite"), "{err}");
    assert!(started.elapsed() < Duration::from_secs(20));
}

#[test]
fn cancel_set_before_run_cancels_without_starting_claude() {
    let a = agent();
    a.cancel.store(true, Ordering::Relaxed);
    let dir = session("precancel", "sleep");
    std::fs::write(dir.join("result.json"), STALE).unwrap();
    let started = Instant::now();
    let err = run(&a, &dir, PopAcao::Criar).0.unwrap_err().to_string();
    assert!(err.contains("cancelada"), "{err}");
    assert!(started.elapsed() < Duration::from_secs(2));
    assert!(
        !dir.join("logs").exists(),
        "claude não deve ter sido iniciado"
    );
    assert!(dir.join("result.json").exists(), "nada foi apagado");
}

#[test]
fn cancel_kills_claude() {
    let a = agent();
    let cancel = a.cancel.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(1));
        cancel.store(true, Ordering::Relaxed);
    });
    let started = Instant::now();
    let err = run(&a, &session("cancel", "sleep"), PopAcao::Criar)
        .0
        .unwrap_err()
        .to_string();
    assert!(err.contains("cancelada"), "{err}");
    assert!(started.elapsed() < Duration::from_secs(20));
}

#[test]
fn orphan_holding_stdout_does_not_hang_a_finished_run() {
    let started = Instant::now();
    let result = pronto(run(&agent(), &session("orphan", "orphan"), PopAcao::Criar).0);
    assert_eq!(result.url.as_deref(), Some("https://wiki.x/doc/a"));
    assert!(started.elapsed() < Duration::from_secs(10));
}

#[test]
fn success_text_mentioning_login_is_not_a_login_error() {
    let dir = session("okmentionslogin", "okmentionslogin");
    let result = pronto(run(&agent(), &dir, PopAcao::Criar).0);
    assert_eq!(result.fase, PopFase::Rascunho);
}

#[test]
fn check_claude_reports_the_version_or_a_missing_install() {
    assert_eq!(
        check_claude(Path::new(FAKE)).unwrap(),
        "9.9.9 (Claude Code)"
    );
    let err = check_claude(Path::new(r"C:\nao-existe\claude.exe"))
        .unwrap_err()
        .to_string();
    assert!(err.contains("não instalado"), "{err}");
}

fn args_vistos(dir: &Path) -> Vec<String> {
    let fake: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join("fake-args.json")).unwrap())
            .unwrap();
    fake["args"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a.as_str().unwrap().to_string())
        .collect()
}

#[test]
fn perguntas_param_a_geracao_e_guardam_sessao_e_modo() {
    let dir = session("perg", "perguntas");
    let (r, _) = run(&agent(), &dir, PopAcao::Criar);
    let AgentOutcome::Perguntas(p) = r.unwrap() else {
        panic!("esperava perguntas")
    };
    assert_eq!(p.perguntas[0].id, "q1");
    let salvo: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join("perguntas.json")).unwrap())
            .unwrap();
    assert_eq!(
        (salvo["session_id"].as_str(), salvo["modo"].as_str()),
        (Some("sess-1"), Some("criar"))
    );
    assert!(args_vistos(&dir).contains(&"Edit(./perguntas.json)".to_string()));
}

#[test]
fn continuar_usa_resume_e_arquiva_as_perguntas() {
    let dir = session("cont", "perguntas");
    run(&agent(), &dir, PopAcao::Criar).0.unwrap();
    std::fs::write(
        dir.join("respostas.json"),
        r#"{"respostas":[{"id":"q1","escolhas":["ERP"]}]}"#,
    )
    .unwrap();
    let r = agent().continuar(&dir, &mut |_| {}).unwrap();
    assert!(matches!(r, AgentOutcome::Pronto(_)));
    let args = args_vistos(&dir);
    let i = args.iter().position(|a| a == "--resume").unwrap();
    assert_eq!(args[i + 1], "sess-1");
    assert!(
        args[1].contains("respostas.json") && args[1].contains("app criar"),
        "{}",
        args[1]
    );
    assert!(!dir.join("perguntas.json").exists() && !dir.join("respostas.json").exists());
    let logs: Vec<String> = std::fs::read_dir(dir.join("logs"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert!(
        logs.iter().any(|f| f.starts_with("perguntas-"))
            && logs.iter().any(|f| f.starts_with("respostas-")),
        "{logs:?}"
    );
}

#[test]
fn resume_que_falha_roda_do_zero() {
    let dir = session("resume-falha", "resume_falha");
    std::fs::write(dir.join("perguntas.json"), r#"{"perguntas":[{"id":"q1","pergunta":"?","opcoes":["a","b"]}],"session_id":"sess-1","modo":"ajustar"}"#).unwrap();
    std::fs::write(dir.join("respostas.json"), r#"{"pular":true}"#).unwrap();
    let r = agent().continuar(&dir, &mut |_| {}).unwrap();
    assert!(matches!(r, AgentOutcome::Pronto(_)));
    let args = args_vistos(&dir);
    assert_eq!(
        &args[..2],
        ["-p", "/criar-pop app ajustar"],
        "a 2ª rodada é do zero, no mesmo modo"
    );
}

#[test]
fn perguntar_de_novo_depois_das_respostas_e_erro() {
    let dir = session("de-novo", "pergunta_de_novo");
    std::fs::write(dir.join("perguntas.json"), r#"{"perguntas":[{"id":"q1","pergunta":"?","opcoes":["a","b"]}],"session_id":"sess-1","modo":"criar"}"#).unwrap();
    std::fs::write(dir.join("respostas.json"), r#"{"pular":true}"#).unwrap();
    let e = agent().continuar(&dir, &mut |_| {}).unwrap_err();
    assert!(
        e.to_string()
            .contains("novas perguntas depois das respostas"),
        "{e}"
    );
    assert!(
        !dir.join("perguntas.json").exists(),
        "não fica em aguardando para sempre"
    );
}

#[test]
fn gerar_de_novo_descarta_perguntas_velhas() {
    let dir = session("velhas", "ok");
    std::fs::write(dir.join("perguntas.json"), "{}").unwrap();
    std::fs::write(dir.join("respostas.json"), "{}").unwrap();
    assert!(matches!(
        run(&agent(), &dir, PopAcao::Criar).0.unwrap(),
        AgentOutcome::Pronto(_)
    ));
    assert!(!dir.join("perguntas.json").exists() && !dir.join("respostas.json").exists());
}

#[test]
fn continuar_melhoria_retoma_do_ponto_onde_parou() {
    let dir = session("cont-melhoria", "perguntas");
    std::fs::write(dir.join("perguntas.json"), r#"{"perguntas":[{"id":"q1","pergunta":"?","opcoes":["a","b"]}],"session_id":"sess-1","modo":"ajustar"}"#).unwrap();
    std::fs::write(dir.join("respostas.json"), r#"{"pular":true}"#).unwrap();
    assert!(matches!(
        agent().continuar(&dir, &mut |_| {}).unwrap(),
        AgentOutcome::Pronto(_)
    ));
    let args = args_vistos(&dir);
    assert!(args.contains(&"--resume".to_string()));
    assert!(
        args[1].contains("app ajustar") && args[1].contains("conversa.jsonl"),
        "{}",
        args[1]
    );
}

#[test]
fn resume_que_sai_so_com_stderr_roda_do_zero() {
    let dir = session("resume-stderr", "resume_stderr");
    std::fs::write(dir.join("perguntas.json"), r#"{"perguntas":[{"id":"q1","pergunta":"?","opcoes":["a","b"]}],"session_id":"sess-1","modo":"ajustar"}"#).unwrap();
    std::fs::write(dir.join("respostas.json"), r#"{"pular":true}"#).unwrap();
    let r = agent().continuar(&dir, &mut |_| {}).unwrap();
    assert!(matches!(r, AgentOutcome::Pronto(_)));
    let args = args_vistos(&dir);
    assert_eq!(
        &args[..2],
        ["-p", "/criar-pop app ajustar"],
        "a 2ª rodada é do zero, no mesmo modo"
    );
}

#[test]
fn continuar_sem_sessao_roda_do_zero() {
    let dir = session("sem-sessao", "ok");
    std::fs::write(
        dir.join("perguntas.json"),
        r#"{"perguntas":[{"id":"q1","pergunta":"?","opcoes":["a","b"]}],"modo":"criar"}"#,
    )
    .unwrap();
    std::fs::write(dir.join("respostas.json"), r#"{"pular":true}"#).unwrap();
    assert!(matches!(
        agent().continuar(&dir, &mut |_| {}).unwrap(),
        AgentOutcome::Pronto(_)
    ));
    let args = args_vistos(&dir);
    assert!(!args.contains(&"--resume".to_string()));
    assert_eq!(&args[..2], ["-p", "/criar-pop app criar"]);
}

#[test]
fn continuar_que_falha_devolve_as_perguntas_para_tentar_de_novo() {
    let dir = session("sempre-falha", "sempre_falha");
    let perguntas = r#"{"perguntas":[{"id":"q1","pergunta":"?","opcoes":["a","b"]}],"session_id":"sess-1","modo":"criar"}"#;
    std::fs::write(dir.join("perguntas.json"), perguntas).unwrap();
    std::fs::write(dir.join("respostas.json"), r#"{"pular":true}"#).unwrap();
    agent().continuar(&dir, &mut |_| {}).unwrap_err();
    assert_eq!(
        std::fs::read_to_string(dir.join("perguntas.json")).unwrap(),
        perguntas
    );
    assert!(dir.join("respostas.json").exists());
    std::fs::remove_file(dir.join("fake-args.json")).unwrap();
    agent().continuar(&dir, &mut |_| {}).unwrap_err();
    assert!(
        !args_vistos(&dir).is_empty(),
        "o 2º continuar roda o claude"
    );
}

#[test]
fn cancelar_antes_do_continuar_mantem_as_perguntas() {
    let a = agent();
    a.cancel.store(true, Ordering::Relaxed);
    let dir = session("cancel-cont", "ok");
    std::fs::write(
        dir.join("perguntas.json"),
        r#"{"perguntas":[],"modo":"criar"}"#,
    )
    .unwrap();
    let e = a.continuar(&dir, &mut |_| {}).unwrap_err();
    assert!(e.to_string().contains("cancelada"), "{e}");
    assert!(dir.join("perguntas.json").exists());
}

const POP_BOM: &str = r#"{"fase":"rascunho","doc_id":"a","url":"https://wiki.x/doc/a"}"#;

#[test]
fn rascunho_grava_pop_json() {
    let dir = session("pop-json", "ok");
    run(&agent(), &dir, PopAcao::Criar).0.unwrap();
    assert_eq!(
        std::fs::read_to_string(dir.join("pop.json")).unwrap(),
        POP_BOM
    );
}

#[test]
fn erro_de_ambiente_vira_ambiente_faltando() {
    let dir = session("ambiente", "erro_ambiente");
    let err = run(&agent(), &dir, PopAcao::Publicar).0.unwrap_err();
    let falta = err
        .downcast_ref::<AmbienteFaltando>()
        .unwrap_or_else(|| panic!("{err}"));
    assert_eq!(falta.0, "A wiki não respondeu. Confira a VPN.");
    assert!(!dir.join("pop.json").exists());
}

#[test]
fn erro_da_skill_leva_a_mensagem_e_preserva_o_pop_json_anterior() {
    let dir = session("erro-skill", "ok");
    run(&agent(), &dir, PopAcao::Criar).0.unwrap();
    std::fs::write(dir.join("fake-mode.txt"), "erro_skill").unwrap();
    let err = run(&agent(), &dir, PopAcao::Ajustar).0.unwrap_err();
    assert_eq!(err.to_string(), "Não deu para montar o POP.");
    assert_eq!(
        std::fs::read_to_string(dir.join("pop.json")).unwrap(),
        POP_BOM,
        "o pop.json do rascunho sobrevive a uma rodada que terminou em erro"
    );
}

#[test]
fn mcp_json_e_gravado_em_logs() {
    let dir = session("mcp", "ok");
    run(&agent(), &dir, PopAcao::Criar).0.unwrap();
    let mcp = dir.join("logs").join("mcp.json");
    assert_eq!(std::fs::read_to_string(&mcp).unwrap(), MCP_CONFIG);
    let args = args_vistos(&dir);
    let i = args.iter().position(|a| a == "--mcp-config").unwrap();
    assert!(Path::new(&args[i + 1]).is_absolute());
    assert!(Path::new(&args[i + 1]).ends_with("logs/mcp.json"));
    assert_eq!(std::fs::read_to_string(&args[i + 1]).unwrap(), MCP_CONFIG);
    assert!(args.contains(&"--strict-mcp-config".to_string()));
}

#[test]
fn perguntas_guardam_a_acao_para_continuar() {
    let dir = session("acao", "perguntas");
    run(&agent(), &dir, PopAcao::Editar).0.unwrap();
    let salvo: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join("perguntas.json")).unwrap())
            .unwrap();
    assert_eq!(salvo["modo"], "editar");
    // sem sessão: o continuar roda do zero na mesma ação
    let mut p = salvo.clone();
    p.as_object_mut().unwrap().remove("session_id");
    std::fs::write(dir.join("perguntas.json"), p.to_string()).unwrap();
    std::fs::write(dir.join("respostas.json"), r#"{"pular":true}"#).unwrap();
    agent().continuar(&dir, &mut |_| {}).unwrap();
    assert_eq!(&args_vistos(&dir)[..2], ["-p", "/criar-pop app editar"]);
}

#[test]
fn continuar_sem_resume_roda_do_zero_com_conversa() {
    let dir = session("sem-resume", "resume_falha");
    std::fs::write(dir.join("perguntas.json"), r#"{"perguntas":[{"id":"q1","pergunta":"?","opcoes":["a","b"]}],"session_id":"sess-1","modo":"criar"}"#).unwrap();
    std::fs::write(dir.join("respostas.json"), r#"{"pular":true}"#).unwrap();
    let conversa = "{\"papel\":\"ia\"}\n";
    std::fs::write(dir.join("conversa.jsonl"), conversa).unwrap();
    let r = agent().continuar(&dir, &mut |_| {}).unwrap();
    assert!(matches!(r, AgentOutcome::Pronto(_)));
    let args = args_vistos(&dir);
    assert!(
        !args.contains(&"--resume".to_string()),
        "a 2ª execução é do zero"
    );
    assert_eq!(&args[..2], ["-p", "/criar-pop app criar"]);
    assert_eq!(
        std::fs::read_to_string(dir.join("conversa.jsonl")).unwrap(),
        conversa,
        "o histórico fica intacto para a skill reler"
    );
}

fn home_temp(name: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("smhome-{name}-{nanos}"));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn skill_instalada(home: &Path) -> PathBuf {
    home.join(".claude").join("skills").join("criar-pop")
}

#[test]
fn instala_todos_os_arquivos_da_skill() {
    let home = home_temp("instala");
    assert!(install_skill_dir(&home, SKILL_MD).unwrap());
    let dir = skill_instalada(&home);
    assert_eq!(
        std::fs::read_to_string(dir.join("SKILL.md")).unwrap(),
        SKILL_MD
    );
    assert!(dir.join("scripts").join("pop_md.py").is_file());
    assert!(dir.join("modelo").join("modelo_pop.docx").is_file());
}

#[test]
fn segunda_instalacao_nao_grava() {
    let home = home_temp("segunda");
    assert!(install_skill_dir(&home, SKILL_MD).unwrap());
    assert!(!install_skill_dir(&home, SKILL_MD).unwrap());
}

#[test]
fn arquivo_alterado_volta_ao_embutido() {
    let home = home_temp("alterado");
    install_skill_dir(&home, SKILL_MD).unwrap();
    let codigos = skill_instalada(&home).join("scripts").join("codigos.py");
    std::fs::write(&codigos, "print('mexido')").unwrap();
    assert!(install_skill_dir(&home, SKILL_MD).unwrap());
    let embutido = SKILL_FILES
        .iter()
        .find(|(rel, _)| *rel == "scripts/codigos.py")
        .unwrap()
        .1;
    assert_eq!(std::fs::read(&codigos).unwrap(), embutido);
}

#[test]
fn skill_md_personalizado_e_usado() {
    let home = home_temp("personalizado");
    let minha = "---\nname: criar-pop\n---\nX";
    assert!(install_skill_dir(&home, minha).unwrap());
    assert_eq!(
        std::fs::read_to_string(skill_instalada(&home).join("SKILL.md")).unwrap(),
        minha
    );
}

/// Arquivo novo em `skill/criar-pop` sem a linha no `skill_files.rs` não seria instalado.
#[test]
fn skill_files_cobre_a_pasta_do_repo() {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                if p.file_name().unwrap() != "__pycache__" {
                    walk(&p, out);
                }
            } else {
                out.push(p);
            }
        }
    }
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../skill/criar-pop");
    let mut arquivos = Vec::new();
    walk(&raiz, &mut arquivos);
    let mut faltando = Vec::new();
    for p in arquivos {
        let rel = p
            .strip_prefix(&raiz)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        if rel == "SKILL.md" || rel == ".gitignore" {
            continue;
        }
        match SKILL_FILES.iter().find(|(r, _)| *r == rel) {
            Some((_, bytes)) => assert_eq!(std::fs::read(&p).unwrap(), *bytes, "{rel}"),
            None => faltando.push(rel),
        }
    }
    assert!(faltando.is_empty(), "fora do SKILL_FILES: {faltando:?}");
}
