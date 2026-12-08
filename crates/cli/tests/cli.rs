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
    assert!(
        out.contains("tamanho <arquivo> | tarjar <print> <x,y,w,h>"),
        "{out}"
    );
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
    assert_eq!(
        run(&args(&["baixar", "https://x/y", "C:\\x.html"]), &e).0,
        2
    );
    assert_eq!(
        run(&args(&["baixar", "https://x/y", "..\\x.html"]), &e).0,
        2
    );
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

/// Pasta de sessão com `shots/001.png` branco de 40x20.
fn sessao_com_print(nome: &str) -> CliEnv {
    let cwd = skill_tmp(nome);
    std::fs::create_dir_all(cwd.join("shots")).unwrap();
    image::RgbaImage::from_pixel(40, 20, image::Rgba([255, 255, 255, 255]))
        .save(cwd.join("shots").join("001.png"))
        .unwrap();
    CliEnv {
        python: None,
        skill_dir: None,
        cwd,
    }
}

fn pixel(e: &CliEnv, rel: &str, x: u32, y: u32) -> [u8; 4] {
    image::open(e.cwd.join(rel))
        .unwrap()
        .to_rgba8()
        .get_pixel(x, y)
        .0
}

#[test]
fn tarjar_grava_copia_e_preserva_original() {
    let e = sessao_com_print("tarjar");
    let (code, out) = run(
        &args(&["tarjar", "shots/001.png", "2,3,5,4", "30,10,4,4"]),
        &e,
    );
    // o caminho na primeira linha; o tamanho do print na segunda
    assert_eq!((code, out.as_str()), (0, "crops/u001.png\ntamanho: 40x20"));
    let preto = [0, 0, 0, 255];
    let branco = [255, 255, 255, 255];
    assert_eq!(pixel(&e, "crops/u001.png", 2, 3), preto);
    assert_eq!(pixel(&e, "crops/u001.png", 6, 6), preto);
    assert_eq!(pixel(&e, "crops/u001.png", 7, 6), branco);
    assert_eq!(pixel(&e, "crops/u001.png", 33, 13), preto);
    assert_eq!(pixel(&e, "shots/001.png", 2, 3), branco, "original intacto");
    // a cópia tarjada também serve de origem; o número é o próximo livre
    let (code, out) = run(&args(&["tarjar", "crops/u001.png", "0,0,2,2"]), &e);
    assert_eq!(code, 0);
    assert_eq!(out.lines().next(), Some("crops/u002.png"));
}

/// Área em fração da largura e da altura (o agente pode ver o print reduzido), arredondada para fora.
#[test]
fn tarjar_aceita_area_em_fracao_da_imagem() {
    let e = sessao_com_print("tarjar-fracao");
    let preto = [0, 0, 0, 255];
    let branco = [255, 255, 255, 255];
    // 40x20: x 0.25..0.5 → 10..20, y 0.5..0.75 → 10..15
    let (code, out) = run(
        &args(&["tarjar", "shots/001.png", "0.25,0.5,0.25,0.25"]),
        &e,
    );
    assert_eq!((code, out.as_str()), (0, "crops/u001.png\ntamanho: 40x20"));
    assert_eq!(pixel(&e, "crops/u001.png", 10, 10), preto);
    assert_eq!(pixel(&e, "crops/u001.png", 19, 14), preto);
    assert_eq!(pixel(&e, "crops/u001.png", 9, 10), branco);
    assert_eq!(pixel(&e, "crops/u001.png", 20, 14), branco);
    assert_eq!(pixel(&e, "crops/u001.png", 19, 15), branco);
    // 12,5..17,5 px vira 12..18; misturada com uma área em pixels
    let (code, _) = run(
        &args(&["tarjar", "shots/001.png", "0.3125,0.0,0.125,1.0", "0,0,2,2"]),
        &e,
    );
    assert_eq!(code, 0);
    assert_eq!(pixel(&e, "crops/u002.png", 12, 0), preto);
    assert_eq!(pixel(&e, "crops/u002.png", 17, 19), preto);
    assert_eq!(pixel(&e, "crops/u002.png", 11, 5), branco);
    assert_eq!(pixel(&e, "crops/u002.png", 18, 5), branco);
    assert_eq!(pixel(&e, "crops/u002.png", 0, 0), preto);
    // passa da borda: fica presa à imagem, como em pixels
    let (code, _) = run(&args(&["tarjar", "shots/001.png", "0.75,0.0,0.5,0.5"]), &e);
    assert_eq!(code, 0);
    assert_eq!(pixel(&e, "crops/u003.png", 39, 9), preto);
    assert_eq!(pixel(&e, "crops/u003.png", 29, 9), branco);
    assert_eq!(pixel(&e, "crops/u003.png", 39, 10), branco);
    // começa na borda: fora do print
    assert_eq!(
        run(&args(&["tarjar", "shots/001.png", "1.0,0.0,0.5,0.5"]), &e).0,
        1
    );
}

/// O PowerShell 5.1 lê `0.0,0.0,1.0,1.0` sem aspas como lista de números e entrega `0,0,1,1`:
/// área inteira só com 0 e 1 é recusada (seria uma tarja de 1 pixel no lugar da imagem toda).
#[test]
fn tarjar_recusa_area_ambigua_de_zeros_e_uns() {
    let e = sessao_com_print("tarjar-ambigua");
    for a in ["0,0,1,1", "1,0,1,1", "0,0,0,0", "1,1,1,1"] {
        let (code, out) = run(&args(&["tarjar", "shots/001.png", a]), &e);
        assert_eq!(code, 2, "{a}");
        assert!(out.contains(r#""0.0,0.0,1.0,1.0""#), "{a}: {out}");
        assert!(out.contains("entre aspas"), "{out}");
    }
    // a ambígua recusa o comando inteiro, mesmo ao lado de uma área boa
    let junto = args(&["tarjar", "shots/001.png", "2,2,4,4", "0,0,1,1"]);
    assert_eq!(run(&junto, &e).0, 2);
    assert!(!e.cwd.join("crops").exists(), "nada gravado");
    // 0 e 1 junto com outro inteiro continuam pixels
    assert_eq!(run(&args(&["tarjar", "shots/001.png", "0,0,1,2"]), &e).0, 0);
}

#[test]
fn tarjar_area_fora_do_print_e_erro() {
    let e = sessao_com_print("tarjar-fora");
    let (code, out) = run(&args(&["tarjar", "shots/001.png", "50,0,5,5"]), &e);
    assert_eq!(code, 1);
    assert!(out.starts_with("erro: "), "{out}");
    assert!(!e.cwd.join("crops").exists(), "nada gravado");
    let (code, out) = run(&args(&["tarjar", "shots/nada.png", "0,0,5,5"]), &e);
    assert_eq!(code, 1);
    assert!(out.starts_with("erro: "), "{out}");
}

#[test]
fn tarjar_recusa_caminho_e_area_malformados() {
    let e = sessao_com_print("tarjar-uso");
    for a in [
        &["tarjar", "shots/001.png"][..],
        &["tarjar", "../shots/001.png", "0,0,2,2"],
        &["tarjar", "C:/x.png", "0,0,2,2"],
        &["tarjar", r"shots\001.png", "0,0,2,2"],
        &["tarjar", "material/x.png", "0,0,2,2"],
        &["tarjar", "shots/../../x.png", "0,0,2,2"],
        &["tarjar", "shots/001.png", "0,0,1"],
        &["tarjar", "shots/001.png", "0,0,1,1,1"],
        &["tarjar", "shots/001.png", "a,0,1,1"],
        &["tarjar", "shots/001.png", "-1,0,1,1"],
        // fração e pixel na mesma área, fração acima de 1 ou sem ponto decimal em todas
        &["tarjar", "shots/001.png", "0.5,0,0.5,0.5"],
        &["tarjar", "shots/001.png", "1.5,0.0,0.1,0.1"],
        &["tarjar", "shots/001.png", "0.5,0.5,0.5"],
        &["tarjar", "shots/001.png", "-0.5,0.0,0.1,0.1"],
        &["tarjar", "shots/001.png", "NaN,0.0,0.1,0.1"],
    ] {
        assert_eq!(run(&args(a), &e).0, 2, "{a:?}");
    }
    assert!(!e.cwd.join("crops").exists(), "nada gravado");
}
