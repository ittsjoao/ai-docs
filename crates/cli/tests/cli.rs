use pops_cli::{comando_py, run, CliEnv};
use std::path::PathBuf;

fn args(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

/// Pasta temporária única, com `scripts/` dentro, para fazer de pasta da skill.
fn skill_tmp(nome: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("pops-cli-{nome}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("scripts")).unwrap();
    d
}

fn env(python: Option<&str>, skill: Option<PathBuf>) -> CliEnv {
    CliEnv {
        python: python.map(PathBuf::from),
        skill_dir: skill,
        cwd: std::env::temp_dir(),
    }
}

#[test]
fn sem_argumentos_e_uso_incorreto() {
    let (code, out) = run(&[], &env(None, None));
    assert_eq!(code, 2);
    assert!(out.contains("uso: pops-cli py <script> [args] | baixar <url> <arquivo>"));
}

#[test]
fn script_com_nome_invalido_e_recusado() {
    let e = env(Some("python"), Some(skill_tmp("nome")));
    assert_eq!(run(&args(&["py", "../x"]), &e).0, 2);
    assert_eq!(run(&args(&["py", "a.b"]), &e).0, 2);
}

#[test]
fn script_inexistente_e_erro() {
    let e = env(Some("python"), Some(skill_tmp("inexistente")));
    let (code, out) = run(&args(&["py", "nada"]), &e);
    assert_eq!(code, 1);
    assert!(out.contains("erro: script nada não existe"), "{out}");
}

#[test]
fn sem_python_configurado_e_erro() {
    let e = env(None, Some(skill_tmp("sempy")));
    let (code, out) = run(&args(&["py", "nada"]), &e);
    assert_eq!(code, 1);
    assert_eq!(
        out,
        "erro: Python não configurado; refaça a configuração inicial do Pops"
    );
}

#[test]
fn comando_py_monta_caminho_do_script() {
    let skill = skill_tmp("monta");
    std::fs::write(skill.join("scripts").join("pop_md.py"), "").unwrap();
    let e = env(Some("python"), Some(skill.clone()));
    let (py, argv) = comando_py(&e, "pop_md", &args(&["validar", "pop.md"])).unwrap();
    assert_eq!(py, PathBuf::from("python"));
    let script = skill.join("scripts").join("pop_md.py");
    assert_eq!(
        argv,
        vec![script.into_os_string(), "validar".into(), "pop.md".into()]
    );
}

#[test]
fn baixar_recusa_caminho_fora_da_pasta() {
    let e = env(None, None);
    assert_eq!(run(&args(&["baixar", "https://x/y", "C:\\x.html"]), &e).0, 2);
    assert_eq!(run(&args(&["baixar", "https://x/y", "..\\x.html"]), &e).0, 2);
    assert_eq!(run(&args(&["baixar", "https://x/y", "../x.html"]), &e).0, 2);
}

#[test]
fn baixar_recusa_esquema_que_nao_e_https() {
    let e = env(None, None);
    assert_eq!(run(&args(&["baixar", "file:///c:/x", "x.html"]), &e).0, 2);
    assert_eq!(
        run(&args(&["baixar", "http://intranet/x", "x.html"]), &e).0,
        2,
        "só https"
    );
}

#[test]
fn py_recusa_argumento_fora_da_pasta() {
    let skill = skill_tmp("py-fora");
    std::fs::write(skill.join("scripts").join("pop_md.py"), "").unwrap();
    let e = env(Some("python"), Some(skill));
    for arg in [
        r"C:\Users\x\segredo.txt",
        "c:/x",
        r"\\servidor\pasta\x",
        r"\x",
        "/etc/passwd",
        "..",
        r"..\x",
        "../x",
        "material/../../x",
        r"--saida=C:\x.pdf",
        r"--saida=..\x.pdf",
        r"--reservados=C:\x.json",
    ] {
        assert_eq!(
            run(&args(&["py", "pop_md", "validar", arg]), &e).0,
            2,
            "{arg}"
        );
    }
    // relativo, flag, URL e texto com reticências passam
    let ok = |a: &[&str]| comando_py(&e, "pop_md", &args(a)).is_ok();
    assert!(ok(&["normalizar", "pop.md", "--pops-wiki", "pops.json"]));
    assert!(ok(&[r"material\imagens-x", "https://x/y"]));
    assert!(ok(&["--titulo", "Conferir notas... e enviar"]));
    assert!(ok(&["--titulo=Apuração do ICMS", "--saida=pop.pdf"]));
}

/// Roda um script de verdade; sem Python no PATH o teste sai sem falhar.
#[test]
fn py_roda_script_e_devolve_saida_e_codigo() {
    let python = ["python", "py"].into_iter().find(|p| {
        std::process::Command::new(p)
            .arg("--version")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    });
    let Some(python) = python else {
        eprintln!("sem Python no PATH; teste ignorado");
        return;
    };
    let skill = skill_tmp("real");
    std::fs::write(
        skill.join("scripts").join("eco.py"),
        "import sys\nprint('olá', sys.argv[1])\nsys.exit(3)\n",
    )
    .unwrap();
    let e = env(Some(python), Some(skill));
    let (code, out) = run(&args(&["py", "eco", "mundo"]), &e);
    assert_eq!(code, 3);
    assert_eq!(out, "olá mundo");
}

#[test]
fn tamanho_imprime_bytes() {
    let cwd = skill_tmp("tamanho");
    std::fs::create_dir_all(cwd.join("crops")).unwrap();
    std::fs::write(cwd.join("crops").join("c001.png"), [0u8; 1234]).unwrap();
    let e = CliEnv {
        python: None,
        skill_dir: None,
        cwd: cwd.clone(),
    };
    assert_eq!(
        run(&args(&["tamanho", "crops/c001.png"]), &e),
        (0, "1234".to_string())
    );
    let (code, out) = run(&args(&["tamanho", "nada.pdf"]), &e);
    assert_eq!(code, 1);
    assert!(out.starts_with("erro: "), "{out}");
    assert_eq!(run(&args(&["tamanho"]), &e).0, 2);
}

#[test]
fn tamanho_recusa_caminho_fora_da_pasta() {
    let e = env(None, None);
    assert_eq!(run(&args(&["tamanho", "C:\\x.pdf"]), &e).0, 2);
    assert_eq!(run(&args(&["tamanho", "..\\x.pdf"]), &e).0, 2);
    assert_eq!(run(&args(&["tamanho", "../x.pdf"]), &e).0, 2);
}
