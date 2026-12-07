//! Configuração inicial (spec 2026-12-04 §5): a lógica pura dos cinco passos; os comandos
//! que conferem e instalam ficam nos adapters (`real.rs`).
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PassoId {
    Claude,
    Skill,
    Wiki,
    Python,
    Libreoffice,
}

/// Um passo só depende dos anteriores: a ordem é a da tela.
pub const ORDEM: [PassoId; 5] = [
    PassoId::Claude,
    PassoId::Skill,
    PassoId::Wiki,
    PassoId::Python,
    PassoId::Libreoffice,
];

/// O botão que a pessoa clica no passo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AcaoPasso {
    Instalar,
    Conectar,
    Entrar,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "estado", rename_all = "snake_case")]
pub enum EstadoPasso {
    Ok {
        detalhe: String,
    },
    Falta {
        detalhe: String,
        acao: AcaoPasso,
    },
    /// Um passo anterior ainda falta.
    Bloqueado,
    Erro {
        mensagem: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Passo {
    pub id: PassoId,
    #[serde(flatten)]
    pub estado: EstadoPasso,
}

/// Confere na `ORDEM`; depois do primeiro que não está `Ok`, os seguintes saem `Bloqueado`
/// sem conferir.
pub fn conferir_todos(mut conferir: impl FnMut(PassoId) -> EstadoPasso) -> Vec<Passo> {
    let mut bloqueado = false;
    ORDEM
        .iter()
        .map(|&id| {
            let estado = if bloqueado {
                EstadoPasso::Bloqueado
            } else {
                conferir(id)
            };
            bloqueado |= !matches!(estado, EstadoPasso::Ok { .. });
            Passo { id, estado }
        })
        .collect()
}

pub fn tudo_ok(p: &[Passo]) -> bool {
    p.iter().all(|p| matches!(p.estado, EstadoPasso::Ok { .. }))
}

/// A wiki não respondeu (sem rede, sem VPN ou a conferência passou do tempo).
pub fn wiki_sem_rede() -> EstadoPasso {
    EstadoPasso::Erro {
        mensagem:
            "Não consegui falar com a wiki. Confira se você está na rede da Auster ou na VPN."
                .into(),
    }
}

/// Lê a saída de `claude mcp get Wiki_Auster`.
pub fn ler_mcp_get(stdout: &str, code: i32) -> EstadoPasso {
    let falta = |detalhe: &str, acao| EstadoPasso::Falta {
        detalhe: detalhe.into(),
        acao,
    };
    if code != 0 || stdout.contains("No MCP server") {
        return falta("Ainda não conectada", AcaoPasso::Conectar);
    }
    let baixa = stdout.to_lowercase();
    // o glifo antes de "Connected" muda com a versão e o console (✔, ✓, √): vale a palavra
    let conectada = baixa.lines().any(|l| {
        l.contains("connected")
            && !["not connected", "disconnected", "failed"]
                .iter()
                .any(|n| l.contains(n))
    });
    if conectada {
        EstadoPasso::Ok {
            detalhe: "Conectada".into(),
        }
    } else if baixa.contains("needs authentication") || baixa.contains("needs auth") {
        falta("Falta entrar na sua conta da wiki", AcaoPasso::Entrar)
    } else {
        wiki_sem_rede()
    }
}

/// Saída de `python -c "import sys;print(f'{maior}.{menor}|{sys.executable}')"`. Aceita 3.10 ou
/// mais novo; o atalho da Microsoft Store (`WindowsApps`) não é um Python de verdade.
pub fn python_valido(saida: &str) -> Option<PathBuf> {
    let (versao, caminho) = saida.trim().split_once('|')?;
    let (maior, menor) = versao.split_once('.')?;
    let versao = (
        maior.trim().parse::<u32>().ok()?,
        menor.trim().parse::<u32>().ok()?,
    );
    let caminho = caminho.trim();
    if versao < (3, 10) || caminho.is_empty() || caminho.contains("WindowsApps") {
        return None;
    }
    Some(PathBuf::from(caminho))
}

/// Saída de um terminal como texto: cores e "apagar" somem, mover o cursor vira quebra de linha
/// ou espaço, e o endereço de um hyperlink (OSC 8) entra no texto entre espaços.
fn texto_do_terminal(saida: &str) -> String {
    let mut out = String::with_capacity(saida.len());
    let mut it = saida.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '\x1b' => match it.next() {
                // CSI: parâmetros até o byte final
                Some('[') => match it.by_ref().find(|d| ('\x40'..='\x7e').contains(d)) {
                    Some('H' | 'f' | 'A' | 'B' | 'E' | 'F' | 'd') => out.push('\n'),
                    Some('C' | 'G') => out.push(' '),
                    _ => {}
                },
                // OSC: até BEL ou ESC \
                Some(']') => {
                    let mut corpo = String::new();
                    while let Some(d) = it.next() {
                        if d == '\x07' {
                            break;
                        }
                        if d == '\x1b' {
                            it.next_if_eq(&'\\');
                            break;
                        }
                        corpo.push(d);
                    }
                    let uri = corpo.strip_prefix("8;").and_then(|r| r.split_once(';'));
                    if let Some((_, uri)) = uri.filter(|(_, u)| !u.is_empty()) {
                        out.push(' ');
                        out.push_str(uri);
                        out.push(' ');
                    }
                }
                // troca de conjunto de caracteres: ESC ( B
                Some('(' | ')' | '*' | '+') => {
                    it.next();
                }
                _ => {}
            },
            '\r' => {
                it.next_if_eq(&'\n');
                out.push('\n');
            }
            '\t' => out.push(' '),
            c if c.is_control() && c != '\n' => {}
            c => out.push(c),
        }
    }
    out
}

fn de_url(c: char) -> bool {
    c.is_ascii_alphanumeric() || "-._~:/?#[]@!$&'()*+,;=%".contains(c)
}

/// A URL no começo de `s`. Uma linha que o terminal quebrou continua na seguinte: a seguinte
/// conta como continuação se só tiver caracteres de URL, sem espaço.
fn ler_url(s: &str) -> String {
    let mut linhas = s.split('\n');
    let primeira = linhas.next().unwrap_or_default();
    let fim = primeira.find(|c| !de_url(c)).unwrap_or(primeira.len());
    let mut url = primeira[..fim].to_string();
    if fim == primeira.len() {
        for l in linhas.take_while(|l| !l.is_empty() && l.chars().all(de_url)) {
            url.push_str(l);
        }
    }
    url.trim_end_matches(['.', ',', ';', ':', '!', '?', ')', ']', '\''])
        .to_string()
}

/// Primeira URL da saída do `claude mcp login`/`claude auth login` que começa com `prefixo`,
/// sem as sequências do terminal e com as linhas quebradas juntadas.
pub fn url_de_autorizacao(saida: &str, prefixo: &str) -> Option<String> {
    let texto = texto_do_terminal(saida);
    texto
        .match_indices("https://")
        .map(|(i, _)| ler_url(&texto[i..]))
        .find(|u| u.len() > "https://".len() && u.starts_with(prefixo))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok() -> EstadoPasso {
        EstadoPasso::Ok {
            detalhe: "ok".into(),
        }
    }

    #[test]
    fn passos_depois_da_falta_ficam_bloqueados() {
        let mut conferidos = vec![];
        let p = conferir_todos(|id| {
            conferidos.push(id);
            if id == PassoId::Wiki {
                EstadoPasso::Falta {
                    detalhe: "x".into(),
                    acao: AcaoPasso::Conectar,
                }
            } else {
                ok()
            }
        });
        assert_eq!(conferidos, [PassoId::Claude, PassoId::Skill, PassoId::Wiki]);
        assert_eq!(p[3].estado, EstadoPasso::Bloqueado);
        assert_eq!(p[4].estado, EstadoPasso::Bloqueado);
        assert!(!tudo_ok(&p));
        assert!(tudo_ok(&conferir_todos(|_| ok())));
    }

    #[test]
    fn mcp_conectado_e_ok() {
        let saida = "Wiki_Auster:\n  Status: ✔ Connected\n  Type: http\n";
        assert!(matches!(ler_mcp_get(saida, 0), EstadoPasso::Ok { .. }));
        // o glifo muda com a versão e com a fonte do console
        for status in [
            "✓ Connected",
            "√ Connected",
            "Status: ✔ Connected",
            "connected",
        ] {
            let saida = format!("Wiki_Auster:\n  Status: {status}\n");
            assert!(
                matches!(ler_mcp_get(&saida, 0), EstadoPasso::Ok { .. }),
                "{status}"
            );
        }
    }

    #[test]
    fn mcp_desconectado_nao_conta_como_conectado() {
        for status in ["✗ Failed to connect", "Not connected", "✗ Disconnected"] {
            let saida = format!("Wiki_Auster:\n  Status: {status}\n");
            assert!(
                matches!(ler_mcp_get(&saida, 0), EstadoPasso::Erro { .. }),
                "{status}"
            );
        }
    }

    #[test]
    fn mcp_sem_servidor_pede_conectar() {
        for (saida, code) in [("No MCP server found with name: Wiki_Auster", 1), ("", 1)] {
            assert!(matches!(
                ler_mcp_get(saida, code),
                EstadoPasso::Falta {
                    acao: AcaoPasso::Conectar,
                    ..
                }
            ));
        }
    }

    #[test]
    fn mcp_sem_login_pede_entrar() {
        let saida = "Wiki_Auster:\n  Status: ! Needs authentication\n";
        assert!(matches!(
            ler_mcp_get(saida, 0),
            EstadoPasso::Falta {
                acao: AcaoPasso::Entrar,
                ..
            }
        ));
    }

    #[test]
    fn mcp_sem_rede_e_erro_com_vpn() {
        let saida = "Wiki_Auster:\n  Status: ✗ Failed to connect\n";
        let EstadoPasso::Erro { mensagem } = ler_mcp_get(saida, 0) else {
            panic!("esperava Erro")
        };
        assert!(mensagem.contains("VPN"), "{mensagem}");
    }

    #[test]
    fn python_311_e_valido() {
        let p = python_valido("3.11|C:/Python311/python.exe ");
        assert_eq!(p, Some(PathBuf::from("C:/Python311/python.exe")));
        assert!(python_valido("3.10|C:/p/python.exe").is_some());
    }

    #[test]
    fn python_39_e_recusado() {
        assert_eq!(python_valido("3.9|C:/Python39/python.exe"), None);
        assert_eq!(python_valido("lixo"), None);
    }

    #[test]
    fn atalho_da_loja_e_recusado() {
        let s = "3.12|C:/Users/a/AppData/Local/Microsoft/WindowsApps/python.exe";
        assert_eq!(python_valido(s), None);
    }

    const WIKI: &str = "https://wiki.auster.local/";

    #[test]
    fn url_dentro_de_hyperlink_osc8() {
        let url = "https://wiki.auster.local/oauth/authorize?client_id=a&state=b";
        // o texto visível do hyperlink não é a URL: vale o endereço do OSC 8 (com ST ou BEL)
        for fim in ["\x1b\\", "\x07"] {
            let saida = format!(
                "If the browser didn't open, visit: \x1b]8;;{url}{fim}abrir login\x1b]8;;{fim}\r\n"
            );
            assert_eq!(
                url_de_autorizacao(&saida, WIKI).as_deref(),
                Some(url),
                "{fim:?}"
            );
        }
    }

    #[test]
    fn url_entre_cores_ansi() {
        let saida = "\x1b[?25l\x1b[2mvisit:\x1b[22m \x1b[1;36mhttps://claude.ai/oauth/authorize?code=true&client_id=9d1c\x1b[0m\r\nWaiting for authorization… Or paste the redirect URL here:";
        assert_eq!(
            url_de_autorizacao(saida, "https://").as_deref(),
            Some("https://claude.ai/oauth/authorize?code=true&client_id=9d1c")
        );
    }

    #[test]
    fn url_quebrada_em_linhas_e_juntada() {
        let saida = "If the browser didn't open, visit: https://wiki.auster.local/oauth/autho\r\nrize?client_id=abc&redirect_uri=http%3A%2F%2Flocalhost%3A5\r\n4321%2Fcallback&state=xyz\r\nWaiting for authorization…\r\n";
        assert_eq!(
            url_de_autorizacao(saida, WIKI).as_deref(),
            Some("https://wiki.auster.local/oauth/authorize?client_id=abc&redirect_uri=http%3A%2F%2Flocalhost%3A54321%2Fcallback&state=xyz")
        );
    }

    #[test]
    fn cursor_movido_termina_a_url() {
        // o ConPTY troca espaços por "avança o cursor" e linhas por "posiciona o cursor"
        let saida = "visit:\x1b[1Chttps://claude.ai/oauth/authorize?x=1\x1b[3;1HWaiting\x1b[1Cfor";
        assert_eq!(
            url_de_autorizacao(saida, "https://").as_deref(),
            Some("https://claude.ai/oauth/authorize?x=1")
        );
    }

    #[test]
    fn sem_url_do_prefixo_e_none() {
        assert_eq!(
            url_de_autorizacao("Waiting for authorization…", "https://"),
            None
        );
        assert_eq!(url_de_autorizacao("", WIKI), None);
        assert_eq!(url_de_autorizacao("https:// nada", "https://"), None);
        // a wiki só aceita o próprio endereço
        let outro = "visit: https://claude.ai/oauth/authorize?x=1\r\n";
        assert_eq!(url_de_autorizacao(outro, WIKI), None);
    }

    #[test]
    fn json_do_passo_e_achatado() {
        let p = Passo {
            id: PassoId::Libreoffice,
            estado: EstadoPasso::Falta {
                detalhe: "d".into(),
                acao: AcaoPasso::Instalar,
            },
        };
        let v = serde_json::to_value(&p).unwrap();
        assert_eq!(v["id"], "libreoffice");
        assert_eq!(v["estado"], "falta");
        assert_eq!(v["acao"], "instalar");
    }
}
