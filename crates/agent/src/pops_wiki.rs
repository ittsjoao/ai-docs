//! Lista dos POPs da wiki: o Claude só chama as ferramentas de listagem do MCP; a lista sai do
//! que as ferramentas devolveram no `stream-json`, nunca do texto da IA.
use std::collections::{HashMap, HashSet};
use std::path::Path;

use anyhow::{bail, Result};
use screenmanual_core::domain::PopWiki;
use serde_json::Value;

const LISTAR_COLECOES: &str = "mcp__Wiki_Auster__list_collections";
const LISTAR_DOCUMENTOS: &str = "mcp__Wiki_Auster__list_collection_documents";

/// Ferramentas da wiki que escrevem ou apagam: barradas na listagem, que só lê.
const ESCRITA_NA_WIKI: [&str; 11] = [
    "create_document",
    "update_document",
    "delete_document",
    "create_attachment",
    "create_collection",
    "update_collection",
    "delete_collection",
    "move_document",
    "create_comment",
    "update_comment",
    "delete_comment",
];

/// Sem `;`, aspas nem `&`: o prompt passa inteiro como argumento até pelo `claude.cmd`.
const PROMPT: &str = "Chame mcp__Wiki_Auster__list_collections com limit 100. Depois chame mcp__Wiki_Auster__list_collection_documents para cada collection com isPersonal false. Não escreva a lista. Responda só OK.";

/// `claude -p` da listagem: haiku, só o MCP da wiki e só as duas ferramentas de listar.
pub fn args_lista_pops(mcp_config: &Path) -> Vec<String> {
    let mut a: Vec<String> = [
        "-p",
        PROMPT,
        "--output-format",
        "stream-json",
        "--verbose",
        "--max-turns",
        "40",
        "--model",
        "haiku",
        "--strict-mcp-config",
        "--mcp-config",
    ]
    .map(String::from)
    .to_vec();
    a.push(mcp_config.to_string_lossy().into_owned());
    a.extend(
        [
            "--allowedTools",
            LISTAR_COLECOES,
            LISTAR_DOCUMENTOS,
            "--disallowedTools",
            "WebFetch",
            "WebSearch",
        ]
        .map(String::from),
    );
    a.extend(ESCRITA_NA_WIKI.map(|f| format!("mcp__Wiki_Auster__{f}")));
    a
}

/// `CÓD · Nome` (`^[A-Z]{2,4}-\d{1,3}\s*·\s*(.+)$`) → (código, nome); página sem código → `None`.
pub fn codigo_e_nome(titulo: &str) -> Option<(String, String)> {
    let (cod, nome) = titulo.split_once('·')?;
    let cod = cod.trim_end();
    let (letras, num) = cod.split_once('-')?;
    let ok = (2..=4).contains(&letras.len())
        && letras.bytes().all(|b| b.is_ascii_uppercase())
        && (1..=3).contains(&num.len())
        && num.bytes().all(|b| b.is_ascii_digit());
    let nome = nome.trim();
    (ok && !nome.is_empty()).then(|| (cod.to_string(), nome.to_string()))
}

/// Ordem natural do código: `FIS-3` antes de `FIS-25`.
fn chave(p: &PopWiki) -> (String, u32, String, String) {
    let (letras, num) = p.codigo.split_once('-').unwrap_or((&p.codigo, ""));
    (
        letras.to_string(),
        num.parse().unwrap_or(0),
        p.departamento.clone(),
        p.nome.clone(),
    )
}

/// Os valores JSON de um `tool_result`: `content` em texto ou em blocos `{type: text}`, cada
/// texto com um ou mais objetos colados (o MCP devolve um objeto por item). `None` se algum
/// texto não é JSON até o fim (erro em texto do MCP, saída cortada pelo Claude Code): o
/// resultado não conta como lido.
fn valores(content: &Value) -> Option<Vec<Value>> {
    let textos: Vec<&str> = match content {
        Value::String(s) => vec![s],
        Value::Array(blocos) => blocos
            .iter()
            .filter(|b| b["type"] == "text")
            .filter_map(|b| b["text"].as_str())
            .collect(),
        _ => vec![],
    };
    let mut itens = Vec::new();
    for t in textos {
        for v in serde_json::Deserializer::from_str(t).into_iter::<Value>() {
            match v.ok()? {
                Value::Array(a) => itens.extend(a),
                Value::Object(mut o) if o.get("data").is_some_and(Value::is_array) => {
                    if let Some(Value::Array(a)) = o.remove("data") {
                        itens.extend(a);
                    }
                }
                v => itens.push(v),
            }
        }
    }
    Some(itens)
}

struct Colecao {
    nome: String,
    pessoal: bool,
}

/// Junta, linha a linha do `stream-json`, as chamadas de listagem e o que elas devolveram.
#[derive(Default)]
pub struct LeituraPops {
    /// `tool_use_id` → (ferramenta, `collectionId` quando é a de documentos).
    chamadas: HashMap<String, (String, Option<String>)>,
    /// `None` até a lista de collections voltar.
    colecoes: Option<HashMap<String, Colecao>>,
    /// Alguma lista de collections voltou ilegível: pode faltar collection.
    colecoes_ilegiveis: bool,
    /// Documentos de cada collection, na ordem em que voltaram.
    documentos: Vec<(String, Value)>,
    lidas: HashSet<String>,
}

impl LeituraPops {
    pub fn linha(&mut self, linha: &str) {
        let Ok(v) = serde_json::from_str::<Value>(linha) else {
            return;
        };
        let conteudo = v["message"]["content"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        match v["type"].as_str() {
            Some("assistant") => {
                for c in conteudo.iter().filter(|c| c["type"] == "tool_use") {
                    if let (Some(id), Some(nome)) = (c["id"].as_str(), c["name"].as_str()) {
                        let colecao = c["input"]["collectionId"].as_str().map(str::to_owned);
                        self.chamadas.insert(id.into(), (nome.into(), colecao));
                    }
                }
            }
            Some("user") => {
                for r in conteudo.iter().filter(|c| c["type"] == "tool_result") {
                    if r["is_error"] == true {
                        continue;
                    }
                    let Some(chamada) = r["tool_use_id"]
                        .as_str()
                        .and_then(|id| self.chamadas.get(id))
                    else {
                        continue;
                    };
                    match chamada {
                        (nome, _) if nome == LISTAR_COLECOES => {
                            let Some(lidas) = valores(&r["content"]) else {
                                self.colecoes_ilegiveis = true;
                                continue;
                            };
                            let mapa = self.colecoes.get_or_insert_with(HashMap::new);
                            for c in lidas {
                                if let (Some(id), Some(nome)) =
                                    (c["id"].as_str(), c["name"].as_str())
                                {
                                    let pessoal = c["isPersonal"] == true;
                                    mapa.insert(
                                        id.into(),
                                        Colecao {
                                            nome: nome.into(),
                                            pessoal,
                                        },
                                    );
                                }
                            }
                        }
                        (nome, Some(colecao)) if nome == LISTAR_DOCUMENTOS => {
                            // ilegível: a collection fica sem ler e a lista falha
                            let Some(docs) = valores(&r["content"]) else {
                                continue;
                            };
                            let colecao = colecao.clone();
                            for d in docs {
                                self.documentos.push((colecao.clone(), d));
                            }
                            self.lidas.insert(colecao);
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }

    /// Os POPs (só títulos com código) das collections não pessoais, ordenados pelo código.
    /// Erro se faltou a lista de collections ou os documentos de alguma delas: lista pela
    /// metade esconderia o POP que a pessoa procura.
    pub fn pops(self) -> Result<Vec<PopWiki>> {
        if self.colecoes_ilegiveis {
            bail!("a lista de collections da wiki voltou ilegível");
        }
        let Some(colecoes) = self.colecoes else {
            bail!("a lista de collections da wiki não voltou");
        };
        let faltando: Vec<&str> = colecoes
            .iter()
            .filter(|(id, c)| !c.pessoal && !self.lidas.contains(*id))
            .map(|(_, c)| c.nome.as_str())
            .collect();
        if !faltando.is_empty() {
            bail!("faltaram os documentos de: {}", faltando.join(", "));
        }
        let mut pops = Vec::new();
        let mut vistos = HashSet::new();
        let mut pilha: Vec<(&str, &Value)> = self
            .documentos
            .iter()
            .map(|(c, d)| (c.as_str(), d))
            .collect();
        while let Some((colecao, d)) = pilha.pop() {
            let Some(c) = colecoes.get(colecao).filter(|c| !c.pessoal) else {
                continue;
            };
            pilha.extend(
                d["children"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|f| (colecao, f)),
            );
            let (Some(id), Some(titulo)) = (d["id"].as_str(), d["title"].as_str()) else {
                continue;
            };
            let Some((codigo, nome)) = codigo_e_nome(titulo) else {
                continue;
            };
            if vistos.insert(id.to_string()) {
                pops.push(PopWiki {
                    id: id.into(),
                    codigo,
                    nome,
                    departamento: c.nome.clone(),
                    url: d["url"].as_str().map(str::to_owned),
                });
            }
        }
        pops.sort_by_cached_key(chave);
        Ok(pops)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AMOSTRA: &str = include_str!("../tests/fixtures/lista-pops.jsonl");

    fn ler(linhas: &str) -> Result<Vec<PopWiki>> {
        let mut l = LeituraPops::default();
        linhas.lines().for_each(|x| l.linha(x));
        l.pops()
    }

    #[test]
    fn titulo_de_pop_tem_codigo_e_nome() {
        let f = |t: &str| codigo_e_nome(t).map(|(c, n)| format!("{c}|{n}"));
        assert_eq!(f("FIS-25 · DASN-Mei").as_deref(), Some("FIS-25|DASN-Mei"));
        assert_eq!(f("TI-01·Sincronizar").as_deref(), Some("TI-01|Sincronizar"));
        assert_eq!(f("PES-11 ·  DCTFWeb ").as_deref(), Some("PES-11|DCTFWeb"));
        for t in [
            "Obrigações Acessórias",
            "fis-25 · minúsculo",
            "FISCO-1 · letras demais",
            "F-1 · letra de menos",
            "FIS-1234 · número grande",
            "FIS-25 - travessão",
            "FIS-25 · ",
            " FIS-25 · espaço antes",
            "FIS25 · sem hífen",
        ] {
            assert_eq!(codigo_e_nome(t), None, "{t}");
        }
    }

    #[test]
    fn lista_sai_das_ferramentas_filtrada_e_ordenada() {
        let pops = ler(AMOSTRA).unwrap();
        let resumo: Vec<String> = pops
            .iter()
            .map(|p| format!("{} {} [{}] {}", p.codigo, p.nome, p.departamento, p.id))
            .collect();
        assert_eq!(
            resumo,
            [
                "FIS-03 ISS [Fiscal] d-fis03",
                "FIS-18 SPED Fiscal (EFD ICMS/IPI) [Fiscal] d-fis18",
                "FIS-25 DASN-Mei [Fiscal] d-fis25",
                "PES-02 Admissão [Pessoal] d-pes02",
                "PES-11 DCTFWeb [Fiscal] d-pes11-f",
                "PES-11 DCTFWeb [Pessoal] d-pes11-p",
                "TI-01 Sincronizar usuários do AD no Authentik [Geral] d-ti01",
            ],
            "página sem código e collection pessoal ficam de fora; netos entram"
        );
        assert_eq!(
            pops[0].url.as_deref(),
            Some("https://wiki.auster.local/doc/d-fis03")
        );
    }

    #[test]
    fn mesmo_documento_duas_vezes_aparece_uma() {
        let dobrada: String = AMOSTRA
            .lines()
            .flat_map(|l| [l, "\n"])
            .chain(AMOSTRA.lines().flat_map(|l| [l, "\n"]))
            .collect();
        assert_eq!(ler(&dobrada).unwrap().len(), 7);
    }

    #[test]
    fn sem_collections_ou_com_collection_sem_documentos_e_erro() {
        let sem_colecoes: String = AMOSTRA
            .lines()
            .filter(|l| !l.contains(r#""tool_use_id":"t1""#))
            .map(|l| format!("{l}\n"))
            .collect();
        assert!(ler(&sem_colecoes).is_err());

        let sem_geral: String = AMOSTRA
            .lines()
            .filter(|l| !l.contains(r#""tool_use_id":"t4""#))
            .map(|l| format!("{l}\n"))
            .collect();
        let e = ler(&sem_geral).unwrap_err().to_string();
        assert!(e.contains("Geral"), "{e}");

        // resultado em texto (erro do MCP, saída cortada): a collection não conta como lida
        let em_texto = AMOSTRA.replace(
            r#"{"tool_use_id":"t4","type":"tool_result","content":"#,
            r#"{"tool_use_id":"t4","type":"tool_result","content":"Error: output too large","ignorado":"#,
        );
        assert!(ler(&em_texto).unwrap_err().to_string().contains("Geral"));
        let cortado = AMOSTRA.replace(
            r#"\"title\":\"Agendamento de Salas\""#,
            r#"\"title\":\"Agendamento de Sa... [output truncated]"#,
        );
        assert_ne!(cortado, AMOSTRA);
        assert!(ler(&cortado).unwrap_err().to_string().contains("Geral"));
        let colecoes_em_texto = AMOSTRA.replace(
            r#"{"tool_use_id":"t1","type":"tool_result","content":"#,
            r#"{"tool_use_id":"t1","type":"tool_result","content":"Error: unauthorized","ignorado":"#,
        );
        assert!(ler(&colecoes_em_texto).is_err());

        // a ferramenta falhou: conta como documentos que não voltaram
        let com_erro = AMOSTRA.replace(
            r#""tool_use_id":"t4","type":"tool_result","#,
            r#""tool_use_id":"t4","type":"tool_result","is_error":true,"#,
        );
        assert!(ler(&com_erro).is_err());
    }

    #[test]
    fn args_so_liberam_as_duas_ferramentas_de_listar() {
        let a = args_lista_pops(Path::new(r"C:\dados\cache\logs\mcp.json"));
        let pos = |x: &str| a.iter().position(|y| y == x).unwrap();
        assert_eq!(a[pos("--model") + 1], "haiku");
        assert_eq!(a[pos("--max-turns") + 1], "40");
        assert_eq!(a[pos("--mcp-config") + 1], r"C:\dados\cache\logs\mcp.json");
        assert!(a.contains(&"--strict-mcp-config".to_string()));
        assert_eq!(
            &a[pos("--allowedTools") + 1..pos("--disallowedTools")],
            [LISTAR_COLECOES, LISTAR_DOCUMENTOS]
        );
        let barradas = &a[pos("--disallowedTools") + 1..];
        assert_eq!(&barradas[..2], ["WebFetch", "WebSearch"]);
        for f in [
            "create_document",
            "update_document",
            "delete_document",
            "move_document",
        ] {
            assert!(barradas.contains(&format!("mcp__Wiki_Auster__{f}")), "{f}");
        }
        assert_eq!(barradas.len(), 2 + ESCRITA_NA_WIKI.len());
        assert!(a[1].contains("list_collections") && a[1].contains("isPersonal false"));
        assert!(!a[1].contains([';', '"', '&', '|', '%']));
    }
}
