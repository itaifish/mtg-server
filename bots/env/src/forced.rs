//! The decisions the policy never sees: a sub-point with one listed
//! candidate, and a payment the payment macro makes.

use crate::fault::EnvFault;
use crate::payment_macro;
use crate::tree::{Build, Ctx, Expansion};

/// Why the environment took a candidate itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Automatic {
    /// The candidate was the only one listed.
    Forced,
    /// The payment macro chose it.
    Macro,
}

/// The candidate the environment takes without the policy, if any.
pub(crate) fn automatic(
    ctx: &Ctx,
    build: &Build,
    expansion: &Expansion,
) -> Result<Option<(usize, Automatic)>, EnvFault> {
    if expansion.children.len() == 1 {
        return Ok(Some((0, Automatic::Forced)));
    }
    let payment = match build {
        Build::Cast(cast) => cast.payment(),
        Build::Activate(activate) => activate.payment(),
        _ => None,
    };
    let Some(payment) = payment else {
        return Ok(None);
    };
    Ok(payment_macro::choose(ctx, payment, &expansion.children)?
        .map(|index| (index, Automatic::Macro)))
}
