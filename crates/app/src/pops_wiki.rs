//! Cache da lista dos POPs da wiki (`<dados>/pops-wiki.json`): o diálogo de atualizar abre com
//! ela na hora; "Atualizar lista" busca de novo.
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use screenmanual_core::domain::PopWiki;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ListaPops {
    pub pops: Vec<PopWiki>,
    /// Hora da busca em UTC (RFC 3339, ex.: `2026-12-07T13:05:00Z`); a UI mostra no fuso local.
    #[serde(default)]
    pub atualizado_em: Option<String>,
}

/// Cache ausente ou ilegível conta como sem cache: a próxima busca regrava.
pub(crate) fn ler_cache(arquivo: &Path) -> Option<ListaPops> {
    serde_json::from_slice(&std::fs::read(arquivo).ok()?).ok()
}

pub(crate) fn gravar_cache(arquivo: &Path, lista: &ListaPops) -> anyhow::Result<()> {
    std::fs::write(arquivo, serde_json::to_vec_pretty(lista)?)?;
    Ok(())
}

/// Agora em UTC, RFC 3339 com segundos.
pub(crate) fn agora_utc() -> String {
    let s = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    utc(s)
}

/// Segundos desde 1970 → `AAAA-MM-DDTHH:MM:SSZ` (algoritmo `civil_from_days` de H. Hinnant).
fn utc(segundos: u64) -> String {
    let (dias, resto) = ((segundos / 86_400) as i64, segundos % 86_400);
    let z = dias + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let dia = doy - (153 * mp + 2) / 5 + 1;
    let mes = if mp < 10 { mp + 3 } else { mp - 9 };
    let ano = yoe + era * 400 + i64::from(mes <= 2);
    format!(
        "{ano:04}-{mes:02}-{dia:02}T{:02}:{:02}:{:02}Z",
        resto / 3600,
        resto / 60 % 60,
        resto % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utc_em_rfc_3339() {
        assert_eq!(utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(utc(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(utc(1_796_648_705), "2026-12-07T13:05:05Z");
    }

    #[test]
    fn cache_ilegivel_conta_como_ausente() {
        let dir = std::env::temp_dir().join(format!("smpops-{}", agora_utc().replace(':', "")));
        std::fs::create_dir_all(&dir).unwrap();
        let arquivo = dir.join("pops-wiki.json");
        assert_eq!(ler_cache(&arquivo), None);
        std::fs::write(&arquivo, "{não é json").unwrap();
        assert_eq!(ler_cache(&arquivo), None);
        let lista = ListaPops {
            pops: vec![],
            atualizado_em: Some("2026-12-07T13:05:05Z".into()),
        };
        gravar_cache(&arquivo, &lista).unwrap();
        assert_eq!(ler_cache(&arquivo), Some(lista));
    }
}
