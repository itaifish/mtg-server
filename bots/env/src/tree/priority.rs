//! The priority sub-point: pass, play a land, start a cast or start an
//! activation. Mana abilities are not listed here: a player activates them
//! while paying a cost, as the `mana_source` sub-points of that cost.

use mtg_bots_contract::vocab::{CandKind, DecisionKind};
use mtg_engine::action::GameAction;
use mtg_engine::engine::legal_actions::LegalAction;

use super::parts::ability_part;
use super::{candidate, ActivateBuild, Build, CastBuild, Child, Ctx, Expansion};
use crate::fault::EnvFault;

const KIND: DecisionKind = DecisionKind::PriorityAction;

pub(super) fn expand(ctx: &Ctx) -> Result<Expansion, EnvFault> {
    let mut children = vec![];
    for action in &ctx.legal {
        match action {
            LegalAction::PassPriority => children.push(Child::complete(
                candidate(CandKind::PassPriority, [None, None]),
                vec![GameAction::PassPriority],
            )),
            LegalAction::PlayLand { object_id } => children.push(Child::complete(
                candidate(
                    CandKind::PlayLand,
                    [Some(ctx.object(*object_id, KIND)?), None],
                ),
                vec![GameAction::PlayLand {
                    object_id: *object_id,
                }],
            )),
            LegalAction::CastSpell {
                object_id,
                target_requirements,
                fewest_targets,
                ..
            } => {
                let mut cast = candidate(
                    CandKind::CastSpell,
                    [Some(ctx.object(*object_id, KIND)?), None],
                );
                cast.values.mana_value = ctx.state.mana_value(*object_id);
                children.push(Child::build(
                    cast,
                    Build::Cast(CastBuild::start(
                        *object_id,
                        target_requirements,
                        *fewest_targets,
                    )),
                ));
            }
            LegalAction::ActivateAbility {
                object_id,
                ability_index,
                target_requirements,
                fewest_targets,
                costs,
                ..
            } => {
                let mut activate = candidate(
                    CandKind::ActivateAbility,
                    [Some(ctx.object(*object_id, KIND)?), None],
                );
                activate.values.ability = Some(u16::try_from(*ability_index).unwrap_or(u16::MAX));
                activate.values.part = ability_part(ctx, *object_id, *ability_index);
                let build = ActivateBuild::start(
                    ctx,
                    *object_id,
                    *ability_index,
                    (target_requirements, *fewest_targets),
                    costs,
                )?;
                children.push(Child::build(activate, Build::Activate(build)));
            }
            _ => {}
        }
    }
    Ok(Expansion {
        kind: KIND,
        children,
    })
}
