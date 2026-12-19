//! The payment macro: when every minimal payment of a cost leaves the
//! player with equivalent resources and side effects, the environment pays
//! it without asking the policy. A payment is minimal when no mana ability
//! of it can be left out. Two payments are equivalent when they activate
//! the same number of abilities of each class (`ManaClass`), such as two
//! Mountains rather than the other two Mountains.

use std::collections::BTreeMap;

use mtg_bots_contract::view::Ref;
use mtg_bots_contract::vocab::CandKind;

use crate::fault::EnvFault;
use crate::tree::{Child, Ctx, ManaClass, ManaOption, Payment};

/// More class counts than this are not tried, and the policy chooses.
const MOST_PAYMENTS: usize = 4_096;

/// The options of each class that adds mana the cost can spend.
fn classes<'a>(ctx: &'a Ctx, payment: &Payment) -> Vec<(ManaClass, Vec<&'a ManaOption>)> {
    let mut classes: BTreeMap<ManaClass, Vec<&ManaOption>> = BTreeMap::new();
    for option in &ctx.mana.options {
        if payment.is_open(option) && payment.adds_usable(option) {
            classes
                .entry(option.class.clone())
                .or_default()
                .push(option);
        }
    }
    classes.into_iter().collect()
}

struct Search<'a, 'b> {
    ctx: &'a Ctx<'b>,
    payment: &'a Payment,
    classes: &'a [(ManaClass, Vec<&'a ManaOption>)],
    tried: usize,
    minimal: Vec<Vec<usize>>,
}

impl Search<'_, '_> {
    fn options(&self, counts: &[usize]) -> Vec<&ManaOption> {
        counts
            .iter()
            .zip(self.classes)
            .flat_map(|(count, (_, options))| options.iter().take(*count).copied())
            .collect()
    }

    fn pays(&mut self, counts: &[usize]) -> Result<Option<bool>, EnvFault> {
        self.tried += 1;
        if self.tried > MOST_PAYMENTS {
            return Ok(None);
        }
        self.payment
            .pays_with(self.ctx, &self.options(counts))
            .map(Some)
    }

    /// Visits every count of the classes from `class` on. A count that
    /// pays is not extended, since more mana is not minimal. Returns
    /// `None` once too many counts were tried.
    fn visit(&mut self, counts: &[usize], class: usize) -> Result<Option<()>, EnvFault> {
        let mut full = counts.to_vec();
        full.resize(self.classes.len(), 0);
        match self.pays(&full)? {
            None => return Ok(None),
            Some(true) => {
                if self.is_minimal(&full)? {
                    self.minimal.push(full);
                }
                return Ok(Some(()));
            }
            Some(false) => {}
        }
        for next in class..self.classes.len() {
            let available = self.classes[next].1.len();
            let mut extended = counts.to_vec();
            extended.resize(next + 1, 0);
            for count in 1..=available {
                extended[next] = count;
                if self.visit(&extended, next + 1)?.is_none() {
                    return Ok(None);
                }
            }
        }
        Ok(Some(()))
    }

    fn is_minimal(&mut self, counts: &[usize]) -> Result<bool, EnvFault> {
        for index in 0..counts.len() {
            if counts[index] == 0 {
                continue;
            }
            let mut fewer = counts.to_vec();
            fewer[index] -= 1;
            if self.payment.pays_with(self.ctx, &self.options(&fewer))? {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

/// The child the macro takes at a mana sub-point, or `None` when the
/// policy chooses. `children` are the listed candidates.
pub(crate) fn choose(
    ctx: &Ctx,
    payment: &Payment,
    children: &[Child],
) -> Result<Option<usize>, EnvFault> {
    if let Some(done) = children
        .iter()
        .position(|child| child.candidate.kind == CandKind::Done)
    {
        return Ok(Some(done));
    }
    let classes = classes(ctx, payment);
    let mut search = Search {
        ctx,
        payment,
        classes: &classes,
        tried: 0,
        minimal: vec![],
    };
    if search.visit(&[], 0)?.is_none() {
        return Ok(None);
    }
    let [only] = search.minimal.as_slice() else {
        return Ok(None);
    };
    let Some(class) = only.iter().position(|count| *count > 0) else {
        return Ok(None);
    };
    let wanted = &classes[class].1;
    Ok(children
        .iter()
        .position(|child| wanted.iter().any(|option| picks(ctx, child, option))))
}

/// Whether the child activates this mana ability.
fn picks(ctx: &Ctx, child: &Child, option: &ManaOption) -> bool {
    let object = ctx.handles.handle(option.object).map(Ref::Object);
    let ability = u16::try_from(option.ability).ok();
    object.is_some()
        && child.candidate.refs[0] == object
        && child.candidate.values.ability == ability
}
