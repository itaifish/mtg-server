use std::collections::BTreeMap;

use super::extended;
use super::{Effect, PlayerSpec, TargetKind, TargetSpec, TokenSource};

const PLAYER_TARGET: [TargetKind; 1] = [TargetKind::Player];

/// CR 115.1: the kinds that are legal for each target of `effect`, by target
/// index. Empty if the effect has no targets. An index that no node names
/// has no legal kind.
pub fn target_requirements(effect: &Effect) -> Vec<Vec<TargetKind>> {
    let mut by_index: BTreeMap<usize, Vec<TargetKind>> = BTreeMap::new();
    for_each_target(effect, &mut |index, kinds| {
        by_index.entry(index).or_insert_with(|| kinds.to_vec());
    });
    let count = by_index.keys().next_back().map_or(0, |last| last + 1);
    (0..count)
        .map(|index| by_index.remove(&index).unwrap_or_default())
        .collect()
}

/// Calls `visit` with the index and the legal kinds of each target that a
/// node of `effect` names. Two nodes can name the same index.
pub(super) fn for_each_target(effect: &Effect, visit: &mut impl FnMut(usize, &[TargetKind])) {
    match effect {
        Effect::DealDamage { target, .. }
        | Effect::Destroy { target }
        | Effect::Exile { target }
        | Effect::Bounce { target }
        | Effect::Tap { target }
        | Effect::Untap { target }
        | Effect::Counter { target }
        | Effect::AddCounters { target, .. }
        | Effect::RemoveCounters { target, .. }
        | Effect::ModifyPowerToughness { target, .. } => visit_target_spec(target, visit),
        Effect::GainLife { player, .. }
        | Effect::LoseLife { player, .. }
        | Effect::DrawCards { player, .. }
        | Effect::Discard { player, .. }
        | Effect::Mill { player, .. }
        | Effect::AddMana { player, .. }
        | Effect::GainEnergy { player, .. }
        | Effect::Scry { player, .. }
        | Effect::Surveil { player, .. }
        | Effect::CreateTokenAttacking { player, .. }
        | Effect::Amass { player, .. } => visit_player_spec(player, visit),
        Effect::CreateToken { token, player, .. } => {
            if let TokenSource::CopyOf(target) = token {
                visit_target_spec(target, visit);
            }
            visit_player_spec(player, visit);
        }
        Effect::Sequence(effects)
        | Effect::Choose {
            options: effects, ..
        } => {
            for child in effects {
                for_each_target(child, visit);
            }
        }
        Effect::ForEach { effect, .. } => for_each_target(effect, visit),
        Effect::Conditional {
            then_effect,
            else_effect,
            ..
        } => {
            for_each_target(then_effect, visit);
            if let Some(child) = else_effect {
                for_each_target(child, visit);
            }
        }
        Effect::SearchLibrary { .. }
        | Effect::SearchStep(_)
        | Effect::LookStep(_)
        | Effect::ActivateStep(_)
        | Effect::ActivateChosen { .. }
        | Effect::SearchPlace { .. }
        | Effect::FinishLook(_)
        | Effect::SetTapped { .. }
        | Effect::SetAttacking { .. }
        | Effect::AddAttacker { .. }
        | Effect::Imprint { .. }
        | Effect::ImprintChoose { .. }
        | Effect::ImprintChosen { .. }
        | Effect::ReturnImprinted
        | Effect::AmassChosen { .. }
        | Effect::Described { .. }
        | Effect::Custom { .. } => {}
        Effect::Extended(effect) => extended::for_each_target(effect, visit),
    }
}

pub(crate) fn visit_target_spec(spec: &TargetSpec, visit: &mut impl FnMut(usize, &[TargetKind])) {
    match spec {
        TargetSpec::Chosen { index, valid_kinds } => visit(*index, valid_kinds),
        TargetSpec::Each(_) | TargetSpec::Source => {}
    }
}

pub(crate) fn visit_player_spec(spec: &PlayerSpec, visit: &mut impl FnMut(usize, &[TargetKind])) {
    match spec {
        PlayerSpec::TargetPlayer(index) => visit(*index, &PLAYER_TARGET),
        PlayerSpec::Controller | PlayerSpec::Opponent | PlayerSpec::Each => {}
    }
}
