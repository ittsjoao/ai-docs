use super::error::finish;
use super::CommandResult;
use crate::domain::BuildConfig;
use crate::pipeline::build::build;
use crate::pipeline::registro::render_registro;
use crate::ports::{Imaging, SessionStore};

/// Monta candidatos, gera crops e grava o registro da gravação. Idempotente.
pub fn process_session<S: SessionStore, I: Imaging>(
    store: &S,
    imaging: &I,
    id: &str,
    cfg: &BuildConfig,
) -> CommandResult<usize> {
    let result = (|| -> CommandResult<usize> {
        let events = store.events(id)?;
        let out = build(&events, cfg);
        imaging.render_crops(&store.dir(id), &out.crops)?;
        store.save_candidates(id, &out.candidates)?;
        let registro = render_registro(&store.meta(id)?, &out.candidates);
        store.save_registro(id, &registro)?;
        Ok(out.candidates.len())
    })();
    finish(store, id, result)
}
