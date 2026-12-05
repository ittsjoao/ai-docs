use std::fmt;

use serde::{Deserialize, Serialize};

/// Atalho global: Ctrl e/ou Alt (pelo menos um) mais uma letra A-Z ou um dígito 0-9.
/// No config.json e na UI vira texto, como `Ctrl+Alt+P`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Atalho {
    pub ctrl: bool,
    pub alt: bool,
    /// Sempre maiúscula (A-Z) ou dígito.
    pub tecla: char,
}

impl Atalho {
    pub fn parse(s: &str) -> Result<Atalho, &'static str> {
        const INVALIDO: &str = "Atalho inválido. Use Ctrl e/ou Alt mais uma letra ou número.";
        let (mut ctrl, mut alt, mut tecla) = (false, false, None);
        for parte in s.split('+').map(str::trim) {
            if tecla.is_some() {
                return Err(INVALIDO);
            }
            match parte.to_ascii_lowercase().as_str() {
                "ctrl" if !ctrl => ctrl = true,
                "alt" if !alt => alt = true,
                p => {
                    let mut cs = p.chars();
                    match (cs.next(), cs.next()) {
                        (Some(c), None) if c.is_ascii_alphanumeric() => {
                            tecla = Some(c.to_ascii_uppercase())
                        }
                        _ => return Err(INVALIDO),
                    }
                }
            }
        }
        match tecla {
            Some(tecla) if ctrl || alt => Ok(Atalho { ctrl, alt, tecla }),
            _ => Err(INVALIDO),
        }
    }

    /// Código de tecla virtual do Windows: letras e dígitos têm o próprio código ASCII.
    pub fn vk(&self) -> u32 {
        self.tecla as u32
    }

    /// A tecla apertada é este atalho? Casa também Ctrl/Alt, para que Ctrl+Alt+P (AltGr no
    /// ABNT2) volte a ser digitação normal quando o atalho configurado for outro.
    pub fn casa(&self, vk: u32, ctrl: bool, alt: bool) -> bool {
        self.vk() == vk && self.ctrl == ctrl && self.alt == alt
    }
}

impl fmt::Display for Atalho {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.ctrl {
            f.write_str("Ctrl+")?;
        }
        if self.alt {
            f.write_str("Alt+")?;
        }
        write!(f, "{}", self.tecla)
    }
}

impl TryFrom<String> for Atalho {
    type Error = &'static str;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        Atalho::parse(&s)
    }
}

impl From<Atalho> for String {
    fn from(a: Atalho) -> String {
        a.to_string()
    }
}

/// Atalhos de gravação: pausar/retomar e marcar um passo importante.
/// Lê de forma branda: config.json escrito à mão com atalho inválido, ou os dois iguais, volta
/// ao padrão em vez de derrubar a config inteira.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "AtalhosTexto")]
pub struct Atalhos {
    pub pausar: Atalho,
    pub marcar: Atalho,
}

#[derive(Deserialize)]
#[serde(default)]
struct AtalhosTexto {
    pausar: String,
    marcar: String,
}

impl Default for AtalhosTexto {
    fn default() -> Self {
        let p = Atalhos::default();
        Self {
            pausar: p.pausar.to_string(),
            marcar: p.marcar.to_string(),
        }
    }
}

impl From<AtalhosTexto> for Atalhos {
    fn from(t: AtalhosTexto) -> Self {
        let padrao = Atalhos::default();
        let a = Atalhos {
            pausar: Atalho::parse(&t.pausar).unwrap_or(padrao.pausar),
            marcar: Atalho::parse(&t.marcar).unwrap_or(padrao.marcar),
        };
        if a.validar().is_ok() {
            a
        } else {
            padrao
        }
    }
}

impl Default for Atalhos {
    fn default() -> Self {
        Self {
            pausar: Atalho {
                ctrl: true,
                alt: true,
                tecla: 'P',
            },
            marcar: Atalho {
                ctrl: true,
                alt: true,
                tecla: 'M',
            },
        }
    }
}

impl Atalhos {
    pub fn validar(&self) -> Result<(), &'static str> {
        if self.pausar == self.marcar {
            return Err("Os dois atalhos precisam ser diferentes.");
        }
        Ok(())
    }

    /// Algum dos dois é esta combinação? O agregador não registra esses toques no log.
    pub fn casa(&self, vk: u32, ctrl: bool, alt: bool) -> bool {
        self.pausar.casa(vk, ctrl, alt) || self.marcar.casa(vk, ctrl, alt)
    }
}

/// Constantes do build; ficam no config.json para calibrar com sessões reais.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BuildConfig {
    pub double_click_ms: u64,
    pub drag_px: i32,
    pub error_window_ms: u64,
    pub no_change_hamming: u32,
    pub crop_pad: i32,
    pub min_crop: (i32, i32),
    pub fixed_crop: (i32, i32),
    pub max_side: u32,
    pub switch_after_click_ms: u64,
}

impl Default for BuildConfig {
    fn default() -> Self {
        Self {
            double_click_ms: 500,
            drag_px: 10,
            error_window_ms: 5000,
            no_change_hamming: 5,
            crop_pad: 120,
            min_crop: (480, 300),
            fixed_crop: (640, 400),
            max_side: 1280,
            switch_after_click_ms: 1000,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CaptureConfig {
    pub deny_processes: Vec<String>,
    pub deny_title_words: Vec<String>,
    pub atalhos: Atalhos,
}

impl Default for CaptureConfig {
    fn default() -> Self {
        Self {
            deny_processes: [
                "keepass.exe",
                "keepassxc.exe",
                "bitwarden.exe",
                "1password.exe",
            ]
            .map(String::from)
            .to_vec(),
            deny_title_words: ["senha", "password", "internet banking"]
                .map(String::from)
                .to_vec(),
            atalhos: Atalhos::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atalho_parse_e_texto_ida_e_volta() {
        for t in ["Ctrl+Alt+P", "Ctrl+K", "Alt+7"] {
            assert_eq!(Atalho::parse(t).unwrap().to_string(), t);
        }
        let a = Atalho::parse(" alt + ctrl + m ").unwrap();
        assert_eq!(
            a,
            Atalho {
                ctrl: true,
                alt: true,
                tecla: 'M'
            }
        );
        assert_eq!(a.vk(), 0x4D);
        assert_eq!(Atalho::parse("Alt+7").unwrap().vk(), 0x37);
        let json = serde_json::to_string(&Atalhos::default()).unwrap();
        assert_eq!(json, r#"{"pausar":"Ctrl+Alt+P","marcar":"Ctrl+Alt+M"}"#);
        assert_eq!(
            serde_json::from_str::<Atalhos>(&json).unwrap(),
            Atalhos::default()
        );
        // config antiga, sem o campo, volta ao padrão
        let c: CaptureConfig = serde_json::from_str("{}").unwrap();
        assert_eq!(c.atalhos, Atalhos::default());
    }

    #[test]
    fn config_com_atalho_ruim_volta_ao_padrao() {
        let le = |j: &str| serde_json::from_str::<CaptureConfig>(j).unwrap().atalhos;
        let padrao = Atalhos::default();
        assert_eq!(le(r#"{"atalhos":{"pausar":"P"}}"#), padrao);
        assert_eq!(
            le(r#"{"atalhos":{"pausar":"Alt+K","marcar":"Alt+K"}}"#),
            padrao
        );
        // o campo bom é mantido quando só o outro é inválido
        let a = le(r#"{"atalhos":{"pausar":"Alt+K","marcar":"x"}}"#);
        assert_eq!(
            (a.pausar.to_string(), a.marcar),
            ("Alt+K".into(), padrao.marcar)
        );
    }

    #[test]
    fn atalho_sem_ctrl_nem_alt_e_recusado() {
        for t in [
            "P",
            "Shift+P",
            "Ctrl",
            "Ctrl+Alt",
            "Ctrl+Ctrl+P",
            "Ctrl+F5",
            "Ctrl+;",
            "Ctrl+Alt+P+M",
            "",
        ] {
            assert!(Atalho::parse(t).is_err(), "{t}");
        }
    }

    #[test]
    fn atalhos_iguais_sao_recusados() {
        let mut a = Atalhos::default();
        assert_eq!(a.validar(), Ok(()));
        a.marcar = a.pausar;
        assert_eq!(a.validar(), Err("Os dois atalhos precisam ser diferentes."));
    }
}
