//! Configuração do app: caminhos e config.json (spec 2026-12-04 §8).
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use screenmanual_core::domain::{Atalhos, BuildConfig, CaptureConfig};
use serde::{Deserialize, Serialize};

/// Onde o app guarda seus dados. Pastas novas: as sessões do screenManual ficam onde estão.
#[derive(Debug, Clone, PartialEq)]
pub struct Paths {
    /// `%LOCALAPPDATA%\Pops`: config.json, logs\
    pub data: PathBuf,
    /// `%USERPROFILE%\Pops\sessions`
    pub sessions: PathBuf,
}

impl Paths {
    pub fn from_env() -> Result<Self> {
        let local = std::env::var_os("LOCALAPPDATA").context("LOCALAPPDATA não definida")?;
        let home = std::env::var_os("USERPROFILE").context("USERPROFILE não definida")?;
        Ok(Self::new(Path::new(&local), Path::new(&home)))
    }

    /// `local` = `%LOCALAPPDATA%`, `home` = `%USERPROFILE%`.
    pub fn new(local: &Path, home: &Path) -> Self {
        Self {
            data: local.join("Pops"),
            sessions: home.join("Pops").join("sessions"),
        }
    }

    pub fn config_file(&self) -> PathBuf {
        self.data.join("config.json")
    }

    pub fn logs_dir(&self) -> PathBuf {
        self.data.join("logs")
    }

    /// Cópia do `SKILL.md` da /criar-pop personalizado pelo operador (spec 2026-10-14 §3).
    pub fn skill_dir(&self) -> PathBuf {
        self.data.join("criar-pop")
    }
}

/// `config.json`. Campo ausente = padrão, para o arquivo sobreviver a versões novas do app.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    /// `--model` do `claude -p`; vazio = padrão da conta. Validação de 2026-10-04: o sonnet basta.
    pub modelo_claude: String,
    /// Caminho completo do `python.exe` que a skill usa; a configuração inicial descobre.
    pub python: Option<String>,
    pub captura: CaptureConfig,
    pub build: BuildConfig,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            modelo_claude: "sonnet".into(),
            python: None,
            captura: CaptureConfig::default(),
            build: BuildConfig::default(),
        }
    }
}

impl AppConfig {
    /// Arquivo ausente = configuração padrão (1º uso).
    pub fn load(path: &Path) -> Result<Self> {
        match std::fs::read(path) {
            Ok(bytes) => Self::ler(&bytes)
                .with_context(|| format!("config.json inválido em {}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e).with_context(|| format!("falha ao ler {}", path.display())),
        }
    }

    /// Lê o config.json do disco perdoando só os atalhos: par inválido (escrito à mão ou de uma
    /// versão antiga) vira o padrão em vez de derrubar a config inteira.
    fn ler(bytes: &[u8]) -> Result<Self> {
        let mut v: serde_json::Value = serde_json::from_slice(bytes)?;
        if let Some(captura) = v.get_mut("captura").and_then(|c| c.as_object_mut()) {
            if let Some(at) = captura.get("atalhos") {
                let campo = |k: &str| at.get(k).and_then(|x| x.as_str());
                let padrao = Atalhos::default();
                let ok = Atalhos::ou_padrao(
                    campo("pausar").unwrap_or(&padrao.pausar.to_string()),
                    campo("marcar").unwrap_or(&padrao.marcar.to_string()),
                );
                captura.insert("atalhos".into(), serde_json::to_value(ok)?);
            }
        }
        Ok(serde_json::from_value(v)?)
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)
                .with_context(|| format!("falha ao criar {}", dir.display()))?;
        }
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)
            .with_context(|| format!("falha ao gravar {}", tmp.display()))?;
        std::fs::rename(&tmp, path).with_context(|| format!("falha ao gravar {}", path.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("smsettings-{name}-{nanos}"))
    }

    #[test]
    fn config_com_campos_do_outline_ainda_le() {
        let c: AppConfig = serde_json::from_str(
            r#"{"outline_url":"https://w","colecao_padrao":"c","modelo_claude":"opus"}"#,
        )
        .unwrap();
        assert_eq!(c.modelo_claude, "opus");
        assert_eq!(c.python, None);
    }

    #[test]
    fn config_defaults_partial_files_and_roundtrip() {
        let path = temp("cfg").join("config.json");
        let d = AppConfig::load(&path).unwrap();
        assert_eq!(d, AppConfig::default());
        assert_eq!(d.modelo_claude, "sonnet");

        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, r#"{"build":{"lead_ms":1500,"drag_px":12}}"#).unwrap();
        let mut c = AppConfig::load(&path).unwrap();
        assert_eq!(c.build.drag_px, 12);
        assert_eq!(c.modelo_claude, "sonnet");

        c.python = Some(r"C:\Python312\python.exe".into());
        c.save(&path).unwrap();
        assert_eq!(AppConfig::load(&path).unwrap(), c);
        assert!(!path.with_extension("tmp").exists());

        std::fs::write(&path, "{").unwrap();
        assert!(AppConfig::load(&path)
            .unwrap_err()
            .to_string()
            .contains("config.json inválido"));
    }

    #[test]
    fn config_com_atalho_ruim_volta_ao_padrao_so_na_leitura() {
        let path = temp("atalho").join("config.json");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let le = |j: &str| {
            std::fs::write(&path, j).unwrap();
            AppConfig::load(&path).unwrap().captura.atalhos
        };
        let padrao = Atalhos::default();
        assert_eq!(le(r#"{"captura":{"atalhos":{"pausar":"P"}}}"#), padrao);
        assert_eq!(
            le(r#"{"captura":{"atalhos":{"pausar":"Alt+K","marcar":"Alt+K"}}}"#),
            padrao
        );
        let a = le(r#"{"captura":{"atalhos":{"pausar":"Ctrl+Alt+K","marcar":"x"}}}"#);
        assert_eq!(
            (a.pausar.to_string(), a.marcar),
            ("Ctrl+Alt+K".into(), padrao.marcar)
        );
        // o caminho estrito (IPC) recusa o mesmo conteúdo
        assert!(
            serde_json::from_str::<AppConfig>(r#"{"captura":{"atalhos":{"pausar":"P"}}}"#).is_err()
        );
    }

    #[test]
    fn paths_ficam_nas_pastas_do_pops() {
        let p = Paths::new(Path::new(r"C:\L"), Path::new(r"C:\U"));
        assert_eq!(p.sessions, PathBuf::from(r"C:\U\Pops\sessions"));
        assert_eq!(p.config_file(), PathBuf::from(r"C:\L\Pops\config.json"));
        assert_eq!(p.logs_dir(), PathBuf::from(r"C:\L\Pops\logs"));
        assert_eq!(p.skill_dir(), PathBuf::from(r"C:\L\Pops\criar-pop"));
    }
}
