//! Dúvidas da IA antes de escrever o manual (spec 2026-10-08 §4).
use std::collections::HashSet;
use std::path::{Component, Path};

use serde::{Deserialize, Serialize};

/// `tipo` da pergunta que pede o print de cada passo do POP.
pub const TIPO_PRINTS: &str = "prints";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pergunta {
    pub id: String,
    pub pergunta: String,
    /// Ausente nas perguntas de prints, que trazem as opções em `passos`.
    #[serde(default)]
    pub opcoes: Vec<String>,
    #[serde(default)]
    pub multipla: bool,
    /// `None`: pergunta de opções; `Some("prints")`: um print por passo, em `passos`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tipo: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub passos: Vec<PassoPrint>,
}

/// Passo da DESCRIÇÃO com os prints da gravação que podem ilustrá-lo.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PassoPrint {
    pub n: u32,
    pub texto: String,
    /// Caminhos relativos à pasta da sessão, em `crops/` ou `shots/`.
    pub opcoes: Vec<String>,
}

/// Print ou recorte da sessão: `crops/...` ou `shots/...`, só com `/` e sem sair da pasta
/// (sem `..`, `\`, `:` nem caminho absoluto). Vale para a pergunta de prints e para o comando
/// `print` do app.
pub fn caminho_de_print_valido(rel: &str) -> bool {
    if rel.contains('\\') || rel.contains(':') {
        return false;
    }
    let mut comps = Path::new(rel).components();
    let pasta_ok =
        matches!(comps.next(), Some(Component::Normal(p)) if p == "crops" || p == "shots");
    let resto: Vec<_> = comps.collect();
    pasta_ok && !resto.is_empty() && resto.iter().all(|c| matches!(c, Component::Normal(_)))
}

impl Pergunta {
    pub fn de_prints(&self) -> bool {
        self.tipo.as_deref() == Some(TIPO_PRINTS)
    }

    fn validar(&self) -> Result<(), String> {
        match self.tipo.as_deref() {
            None => {
                if !(2..=4).contains(&self.opcoes.len()) {
                    return Err(format!("{}: de 2 a 4 opções", self.id));
                }
            }
            Some(TIPO_PRINTS) => {
                if !(1..=40).contains(&self.passos.len()) {
                    return Err(format!("{}: de 1 a 40 passos", self.id));
                }
                let mut ns = HashSet::new();
                for passo in &self.passos {
                    if !ns.insert(passo.n) {
                        return Err(format!("{}: passo {} repetido", self.id, passo.n));
                    }
                    if !(1..=4).contains(&passo.opcoes.len()) {
                        return Err(format!("{}: passo {} com 1 a 4 prints", self.id, passo.n));
                    }
                    if let Some(o) = passo.opcoes.iter().find(|o| !caminho_de_print_valido(o)) {
                        return Err(format!(
                            "{}: print fora de crops/ ou shots/: {o:?}",
                            self.id
                        ));
                    }
                }
            }
            Some(t) => return Err(format!("{}: tipo desconhecido {t:?}", self.id)),
        }
        Ok(())
    }
}

/// `perguntas.json`: escrito pela skill; `session_id`, `modo` e `rodada` são acrescentados pelo
/// agente.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Perguntas {
    pub perguntas: Vec<Pergunta>,
    #[serde(default)]
    pub session_id: Option<String>,
    #[serde(default)]
    pub modo: Option<String>,
    /// Quantas rodadas de perguntas esta execução já fez (1 na primeira); o agente limita.
    #[serde(default)]
    pub rodada: u32,
}

impl Perguntas {
    pub fn validar(&self) -> Result<(), String> {
        if !(1..=4).contains(&self.perguntas.len()) {
            return Err("de 1 a 4 perguntas".into());
        }
        let mut ids = HashSet::new();
        for p in &self.perguntas {
            if p.id.trim().is_empty() || !ids.insert(p.id.as_str()) {
                return Err(format!("id de pergunta vazio ou repetido: {:?}", p.id));
            }
            p.validar()?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Resposta {
    pub id: String,
    #[serde(default)]
    pub escolhas: Vec<String>,
    #[serde(default)]
    pub outro: Option<String>,
    /// Resposta da pergunta de prints: o print escolhido em cada passo.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prints: Vec<EscolhaPrint>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EscolhaPrint {
    pub n: u32,
    /// `None`: o passo fica sem print.
    pub imagem: Option<String>,
}

/// Cada passo da pergunta respondido uma vez, com um dos prints dele ou nenhum.
fn validar_prints(q: &Pergunta, prints: &[EscolhaPrint]) -> Result<(), String> {
    let mut vistos = HashSet::new();
    for e in prints {
        let Some(passo) = q.passos.iter().find(|p| p.n == e.n) else {
            return Err(format!("{}: o passo {} não existe", q.id, e.n));
        };
        if !vistos.insert(e.n) {
            return Err(format!("{}: passo {} respondido duas vezes", q.id, e.n));
        }
        if let Some(img) = &e.imagem {
            if !passo.opcoes.contains(img) {
                return Err(format!("{}: {img:?} não é print do passo {}", q.id, e.n));
            }
        }
    }
    if vistos.len() != q.passos.len() {
        return Err(format!("responda: {}", q.pergunta));
    }
    Ok(())
}

/// `respostas.json`, escrito pelo app.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Respostas {
    #[serde(default)]
    pub pular: bool,
    #[serde(default)]
    pub respostas: Vec<Resposta>,
}

impl Respostas {
    pub fn validar(&self, p: &Perguntas) -> Result<(), String> {
        if self.pular {
            return Ok(());
        }
        for q in &p.perguntas {
            let mut ok = false;
            for r in self.respostas.iter().filter(|r| r.id == q.id) {
                if q.de_prints() {
                    validar_prints(q, &r.prints)?;
                    ok = true;
                } else if !r.prints.is_empty() {
                    return Err(format!("{}: não é pergunta de prints", q.id));
                } else {
                    ok |= !r.escolhas.is_empty()
                        || r.outro.as_deref().is_some_and(|o| !o.trim().is_empty());
                }
            }
            if !ok {
                return Err(format!("responda: {}", q.pergunta));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(json: &str) -> Perguntas {
        serde_json::from_str(json).unwrap()
    }

    const UMA: &str =
        r#"{"perguntas":[{"id":"q1","pergunta":"Qual sistema?","opcoes":["ERP","CRM"]}]}"#;

    #[test]
    fn perguntas_validas_e_invalidas() {
        assert_eq!(p(UMA).validar(), Ok(()));
        assert!(p(r#"{"perguntas":[]}"#).validar().is_err());
        assert!(
            p(r#"{"perguntas":[{"id":"q1","pergunta":"?","opcoes":["só uma"]}]}"#)
                .validar()
                .is_err()
        );
        assert!(p(r#"{"perguntas":[{"id":"q1","pergunta":"?","opcoes":["a","b"]},{"id":"q1","pergunta":"?","opcoes":["a","b"]}]}"#).validar().is_err(), "id repetido");
        let cinco = format!(
            r#"{{"perguntas":[{}]}}"#,
            (1..=5)
                .map(|i| format!(r#"{{"id":"q{i}","pergunta":"?","opcoes":["a","b"]}}"#))
                .collect::<Vec<_>>()
                .join(",")
        );
        assert!(p(&cinco).validar().is_err());
    }

    #[test]
    fn respostas_cobrem_toda_pergunta_ou_pulam() {
        let ps = p(UMA);
        let r: Respostas =
            serde_json::from_str(r#"{"respostas":[{"id":"q1","escolhas":["ERP"]}]}"#).unwrap();
        assert_eq!(r.validar(&ps), Ok(()));
        let outro: Respostas =
            serde_json::from_str(r#"{"respostas":[{"id":"q1","escolhas":[],"outro":"Protheus"}]}"#)
                .unwrap();
        assert_eq!(outro.validar(&ps), Ok(()));
        let vazia: Respostas =
            serde_json::from_str(r#"{"respostas":[{"id":"q1","escolhas":[],"outro":"  "}]}"#)
                .unwrap();
        assert!(vazia.validar(&ps).is_err());
        let faltando: Respostas = serde_json::from_str(r#"{"respostas":[]}"#).unwrap();
        assert!(faltando.validar(&ps).is_err());
        let pular: Respostas = serde_json::from_str(r#"{"pular":true}"#).unwrap();
        assert_eq!(pular.validar(&ps), Ok(()));
    }

    const PRINTS: &str = r#"{"perguntas":[{"id":"prints","tipo":"prints","pergunta":"Escolha o print de cada passo","opcoes":[],
        "passos":[{"n":3,"texto":"Clicar em **Gravar**","opcoes":["crops/c004.png","shots/00031200.png"]},
                  {"n":5,"texto":"Salvar","opcoes":["crops/c007.png"]}]}]}"#;

    fn prints_com(passos: &str) -> Perguntas {
        p(&format!(
            r#"{{"perguntas":[{{"id":"prints","tipo":"prints","pergunta":"?","opcoes":[],"passos":[{passos}]}}]}}"#
        ))
    }

    #[test]
    fn pergunta_de_prints_sem_opcoes_e_lida() {
        let q = p(
            r#"{"perguntas":[{"id":"prints","tipo":"prints","pergunta":"?","passos":[{"n":1,"texto":"a","opcoes":["crops/a.png"]}]}]}"#,
        );
        assert!(q.perguntas[0].opcoes.is_empty());
        assert_eq!(q.validar(), Ok(()));
    }

    #[test]
    fn pergunta_de_prints_valida_passos() {
        assert_eq!(p(PRINTS).validar(), Ok(()));
        assert!(prints_com("").validar().is_err(), "sem passos");
        assert!(
            prints_com(r#"{"n":1,"texto":"a","opcoes":[]}"#)
                .validar()
                .is_err(),
            "passo sem opção"
        );
        assert!(
            prints_com(r#"{"n":1,"texto":"a","opcoes":["crops/a.png","crops/b.png","crops/c.png","crops/d.png","crops/e.png"]}"#)
                .validar()
                .is_err(),
            "mais de 4 opções"
        );
        assert!(
            prints_com(r#"{"n":1,"texto":"a","opcoes":["crops/../estado.json"]}"#)
                .validar()
                .is_err(),
            "opção com .."
        );
        assert!(
            prints_com(r#"{"n":1,"texto":"a","opcoes":["material/a.png"]}"#)
                .validar()
                .is_err(),
            "fora de crops/shots"
        );
        assert!(
            prints_com(r#"{"n":1,"texto":"a","opcoes":["crops\\a.png"]}"#)
                .validar()
                .is_err(),
            "barra invertida"
        );
        assert!(
            prints_com(r#"{"n":1,"texto":"a","opcoes":["crops/a.png"]},{"n":1,"texto":"b","opcoes":["crops/b.png"]}"#)
                .validar()
                .is_err(),
            "passo repetido"
        );
        let muitos = (1..=41)
            .map(|n| format!(r#"{{"n":{n},"texto":"a","opcoes":["crops/a.png"]}}"#))
            .collect::<Vec<_>>()
            .join(",");
        assert!(prints_com(&muitos).validar().is_err(), "mais de 40 passos");
        assert!(
            p(r#"{"perguntas":[{"id":"q1","tipo":"outro","pergunta":"?","opcoes":["a","b"]}]}"#)
                .validar()
                .is_err(),
            "tipo desconhecido"
        );
        // sem tipo, a regra das opções continua
        assert!(
            p(r#"{"perguntas":[{"id":"q1","pergunta":"?","opcoes":[]}]}"#)
                .validar()
                .is_err()
        );
    }

    #[test]
    fn caminho_de_print_fica_em_crops_ou_shots() {
        for ok in [
            "crops/c004.png",
            "shots/00031200.png",
            "crops/./a.png",
            "crops/sub/a.png",
        ] {
            assert!(caminho_de_print_valido(ok), "{ok}");
        }
        for ruim in [
            "",
            "crops",
            "crops/",
            "pop.md",
            "material/a.png",
            "crops/../estado.json",
            "crops/a/../../pop.md",
            "/crops/a.png",
            "./crops/a.png",
            r"crops\a.png",
            r"C:\crops\a.png",
            "C:/crops/a.png",
            "crops/c:a.png",
        ] {
            assert!(!caminho_de_print_valido(ruim), "{ruim}");
        }
    }

    #[test]
    fn resposta_de_prints_valida_escolhas() {
        let ps = p(PRINTS);
        let r = |json: &str| -> Respostas { serde_json::from_str(json).unwrap() };
        let ok = r(
            r#"{"respostas":[{"id":"prints","prints":[{"n":3,"imagem":"shots/00031200.png"},{"n":5,"imagem":null}]}]}"#,
        );
        assert_eq!(ok.validar(&ps), Ok(()));
        assert!(
            r(r#"{"respostas":[{"id":"prints","prints":[{"n":3,"imagem":"crops/c004.png"}]}]}"#)
                .validar(&ps)
                .is_err(),
            "passo 5 sem resposta"
        );
        assert!(
            r(r#"{"respostas":[{"id":"prints","prints":[{"n":3,"imagem":"crops/c007.png"},{"n":5,"imagem":null}]}]}"#)
                .validar(&ps)
                .is_err(),
            "imagem de outro passo"
        );
        assert!(
            r(r#"{"respostas":[{"id":"prints","prints":[{"n":3,"imagem":null},{"n":5,"imagem":null},{"n":9,"imagem":null}]}]}"#)
                .validar(&ps)
                .is_err(),
            "passo que não existe"
        );
        assert!(
            r(r#"{"respostas":[{"id":"prints","prints":[{"n":3,"imagem":null},{"n":3,"imagem":"crops/c004.png"},{"n":5,"imagem":null}]}]}"#)
                .validar(&ps)
                .is_err(),
            "passo respondido duas vezes"
        );
        // print escolhido não vale para pergunta comum
        let comum = p(UMA);
        assert!(r(
            r#"{"respostas":[{"id":"q1","escolhas":["ERP"],"prints":[{"n":1,"imagem":null}]}]}"#
        )
        .validar(&comum)
        .is_err());
        assert_eq!(r(r#"{"pular":true}"#).validar(&ps), Ok(()));
    }
}
