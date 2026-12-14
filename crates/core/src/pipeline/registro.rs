use crate::domain::*;

/// Texto da gravação, uma linha por candidato, para a IA ler no lugar dos eventos brutos.
pub fn render_registro(meta: &SessionMeta, candidates: &[Candidate]) -> String {
    let duracao = match meta.duration_ms {
        Some(ms) => format!("duração {}", mmss(ms)),
        None => "duração desconhecida".to_string(),
    };
    let mut out = format!(
        "# Registro da gravação: {}\n\nGravado em {} · {}\n\n",
        citar(&meta.title),
        meta.started_at,
        duracao
    );
    for c in candidates {
        out.push_str(&linha(c));
        out.push('\n');
    }
    out
}

/// Texto livre entre aspas, com escape JSON (`\"`, `\n`): quebra de linha ou aspas não podem
/// partir a linha do candidato. Cortado em 500 caracteres, porque o valor de um editor de
/// várias linhas pode trazer o documento inteiro.
fn citar(texto: &str) -> String {
    const LIMITE: usize = 500;
    let mut t: String = texto.chars().take(LIMITE).collect();
    if texto.chars().nth(LIMITE).is_some() {
        t.push('…');
    }
    serde_json::to_string(&t).unwrap_or_default()
}

fn mmss(ms: u64) -> String {
    let s = ms / 1000;
    format!("{:02}:{:02}", s / 60, s % 60)
}

fn alvo(c: &Candidate) -> Option<String> {
    c.el.as_ref()
        .filter(|e| !e.name.is_empty())
        .map(|e| format!("**{}** ({})", e.name, e.role))
}

fn acao(c: &Candidate) -> String {
    match c.kind {
        CandidateKind::Click => match alvo(c) {
            Some(a) => format!("clique em {a}"),
            None => "clique sem nome (veja o recorte)".to_string(),
        },
        CandidateKind::DoubleClick => match alvo(c) {
            Some(a) => format!("clique duplo em {a}"),
            None => "clique duplo sem nome (veja o recorte)".to_string(),
        },
        CandidateKind::Drag => match c.el.as_ref().filter(|e| !e.name.is_empty()) {
            Some(e) => format!("arrastou a partir de **{}**", e.name),
            None => "arrastou (veja o recorte)".to_string(),
        },
        CandidateKind::Key => format!("tecla {}", c.keys.join(", ")),
        CandidateKind::Switch => "troca de janela".to_string(),
        CandidateKind::Fill => {
            let texto = c.input.as_ref().map_or("", |i| i.text.as_str());
            let mut s = format!("digitou {}", citar(texto));
            if let Some(a) = alvo(c) {
                s.push_str(&format!(" em {a}"));
            }
            if !c.keys.is_empty() {
                s.push_str(&format!(" e teclou {}", c.keys.join(", ")));
            }
            s
        }
    }
}

fn marca(f: Flag) -> &'static str {
    match f {
        Flag::Important => "importante",
        Flag::NoChange => "sem mudança na tela",
        Flag::PossibleError => "possível erro",
        Flag::Noise => "ruído",
        Flag::AfterAutoPause => "depois de pausa automática",
    }
}

fn linha(c: &Candidate) -> String {
    let mut s = format!("{} [{}] {} · {}", c.id, mmss(c.t), c.app, c.window);
    if let Some(url) = &c.url {
        s.push_str(&format!(" · {url}"));
    }
    s.push_str(&format!(": {}", acao(c)));
    if !c.flags.is_empty() {
        let marcas: Vec<&str> = c.flags.iter().map(|f| marca(*f)).collect();
        s.push_str(&format!(" [{}]", marcas.join(", ")));
    }
    if let Some(crop) = &c.crop {
        s.push_str(&format!(" · recorte {crop}"));
    }
    if let Some(ctx) = &c.context_shot {
        s.push_str(&format!(" · print de contexto {ctx}"));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn el(name: &str, role: &str) -> Option<Element> {
        Some(Element {
            name: name.into(),
            role: role.into(),
            automation_id: String::new(),
            class_name: String::new(),
            rect: None,
            is_password: false,
            ancestors: vec![],
            quality: Quality::Uia,
        })
    }

    fn cand(id: &str, t: u64, kind: CandidateKind, app: &str, window: &str) -> Candidate {
        Candidate {
            id: id.into(),
            t,
            kind,
            app: app.into(),
            window: window.into(),
            url: None,
            el: None,
            input: None,
            keys: vec![],
            flags: vec![],
            crop: None,
            context_shot: None,
        }
    }

    fn meta() -> SessionMeta {
        SessionMeta {
            schema_version: 1,
            id: "s".into(),
            title: "Apuração do ICMS".into(),
            started_at: "2026-12-04T10:31:00-03:00".into(),
            duration_ms: Some(62_000),
            tipo: PopTipo::default(),
            alvo: None,
            alvo_id: None,
            escopo: None,
            o_que_mudou: None,
            origem: Default::default(),
        }
    }

    fn input(text: &str) -> Option<Input> {
        Some(Input {
            chars: text.chars().count() as u32,
            password: false,
            text: text.into(),
        })
    }

    #[test]
    fn registro_lista_cada_candidato() {
        let dominio = ("dominio.exe", "Domínio Escrita Fiscal");
        let mut c1 = cand("c001", 4000, CandidateKind::Click, dominio.0, dominio.1);
        c1.el = el("Movimentos", "MenuItem");
        c1.crop = Some("crops/c001.png".into());
        let mut c2 = cand("c002", 11_000, CandidateKind::Fill, dominio.0, dominio.1);
        c2.el = el("Período", "Edit");
        c2.input = input("11/2026");
        c2.keys = vec!["Enter".into()];
        c2.crop = Some("crops/c002.png".into());
        let mut c3 = cand("c003", 20_000, CandidateKind::Switch, "chrome.exe", "e-CAC");
        c3.url = Some("https://cav.receita.fazenda.gov.br/ecac".into());
        let mut c4 = cand("c004", 25_000, CandidateKind::Click, "erp.exe", "Notas");
        c4.el = el("", "Pane");
        c4.flags = vec![Flag::PossibleError];
        c4.crop = Some("crops/c004.png".into());

        let esperado = "\
# Registro da gravação: \"Apuração do ICMS\"

Gravado em 2026-12-04T10:31:00-03:00 · duração 01:02

c001 [00:04] dominio.exe · Domínio Escrita Fiscal: clique em **Movimentos** (MenuItem) · recorte crops/c001.png
c002 [00:11] dominio.exe · Domínio Escrita Fiscal: digitou \"11/2026\" em **Período** (Edit) e teclou Enter · recorte crops/c002.png
c003 [00:20] chrome.exe · e-CAC · https://cav.receita.fazenda.gov.br/ecac: troca de janela
c004 [00:25] erp.exe · Notas: clique sem nome (veja o recorte) [possível erro] · recorte crops/c004.png
";
        assert_eq!(render_registro(&meta(), &[c1, c2, c3, c4]), esperado);
    }

    #[test]
    fn duracao_desconhecida_e_demais_acoes() {
        let mut m = meta();
        m.duration_ms = None;
        let mut a = cand("c001", 0, CandidateKind::DoubleClick, "a.exe", "A");
        a.el = el("Item", "ListItem");
        let mut b = cand("c002", 1000, CandidateKind::Drag, "a.exe", "A");
        b.el = el("Barra", "Slider");
        let mut k = cand("c003", 2000, CandidateKind::Key, "a.exe", "A");
        k.keys = vec!["Ctrl+S".into()];
        k.flags = vec![Flag::Important, Flag::NoChange];
        k.context_shot = Some("shots/x.png".into());
        let mut f = cand("c004", 3000, CandidateKind::Fill, "a.exe", "A");
        f.input = input("x");
        let r = render_registro(&m, &[a, b, k, f]);
        assert!(r.contains("duração desconhecida"));
        assert!(r.contains(": clique duplo em **Item** (ListItem)\n"));
        assert!(r.contains(": arrastou a partir de **Barra**\n"));
        assert!(r.contains(
            ": tecla Ctrl+S [importante, sem mudança na tela] · print de contexto shots/x.png\n"
        ));
        assert!(r.contains(": digitou \"x\"\n"));
    }

    #[test]
    fn texto_com_quebra_e_aspas_fica_numa_linha_so() {
        let mut m = meta();
        m.title = "POP \"novo\"\nlinha 2".into();
        let mut f = cand("c001", 0, CandidateKind::Fill, "a.exe", "A");
        f.input = input("Rua \"A\"\nCasa 2\\fundos");
        let mut longo = cand("c002", 1000, CandidateKind::Fill, "a.exe", "A");
        longo.input = input(&"é".repeat(700));
        let r = render_registro(&m, &[f, longo]);
        assert!(
            r.starts_with("# Registro da gravação: \"POP \\\"novo\\\"\\nlinha 2\"\n"),
            "{r}"
        );
        assert!(
            r.contains("\nc001 [00:00] a.exe · A: digitou \"Rua \\\"A\\\"\\nCasa 2\\\\fundos\"\n"),
            "{r}"
        );
        let linha = r.lines().find(|l| l.starts_with("c002")).unwrap();
        assert!(
            linha.ends_with(&format!("digitou \"{}…\"", "é".repeat(500))),
            "{linha}"
        );
        assert_eq!(r.lines().filter(|l| l.starts_with('c')).count(), 2);
    }
}
