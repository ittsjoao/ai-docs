mod crop;
mod flags;
mod group;
#[cfg(test)]
mod test_util;

use crate::domain::{BuildConfig, Candidate, CropSpec, Event};

pub(crate) use group::{add_flag, Draft};

#[derive(Debug, Clone, PartialEq)]
pub struct BuildOutput {
    pub candidates: Vec<Candidate>,
    pub crops: Vec<CropSpec>,
}

pub fn build(events: &[Event], cfg: &BuildConfig) -> BuildOutput {
    let mut drafts = group::group(events, cfg);
    flags::apply_flags(&mut drafts, cfg);
    let crops = crop::crop_specs(&mut drafts, cfg);
    BuildOutput {
        candidates: drafts.into_iter().map(|d| d.cand).collect(),
        crops,
    }
}
