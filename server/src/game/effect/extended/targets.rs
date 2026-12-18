use crate::game::card::ObjectId;

use super::super::combo::ComboEffect;
use super::super::control::ControlEffect;
use super::super::ponza::PonzaEffect;
use super::super::ramp::RampEffect;
use super::super::supplemental::SupplementalSlot;
use super::super::targets::for_each_target as for_each_effect_target;
use super::super::toolbox::ToolboxEffect;
use super::super::{
    target_requirements, visit_player_spec, visit_target_spec, Effect, Filter, PlayerSpec,
    TargetKind, TargetSpec, TokenSource,
};
use super::relation::for_each_controller;
use super::{
    ExtendedEffect, ExtendedFilter, ExtendedTargetKind, ObjectRef, PlayerRef, TargetController,
};

/// CR 601.2b, 601.2c: the kinds that are legal for each target of a spell
/// cast with an optional additional cost (`kicked`) or without one. The
/// costs are announced before the targets, so the spell has the targets of
/// the branch of each `IfKicked` that applies. Dewdrop Cure cast without
/// its gift has two targets, and three with it (CR 702.174m).
pub fn target_requirements_as_cast(effect: &Effect, kicked: bool) -> Vec<Vec<TargetKind>> {
    target_requirements(&with_kick_decided(effect, kicked))
}

/// CR 702.33d: `effect` with each `IfKicked` replaced by the branch that
/// applies. It reads the effects that hold the `IfKicked` of a spell: a
/// sequence and "up to N targets".
fn with_kick_decided(effect: &Effect, kicked: bool) -> Effect {
    match effect {
        Effect::Sequence(effects) => Effect::Sequence(
            effects
                .iter()
                .map(|child| with_kick_decided(child, kicked))
                .collect(),
        ),
        Effect::Extended(extended) => match extended.as_ref() {
            ExtendedEffect::IfKicked { then, otherwise } => {
                let branch = if kicked {
                    Some(then)
                } else {
                    otherwise.as_ref()
                };
                branch.map_or_else(
                    || Effect::Sequence(vec![]),
                    |branch| with_kick_decided(branch, kicked),
                )
            }
            ExtendedEffect::Ramp(RampEffect::UpToTargets { fewest, effect }) => {
                RampEffect::UpToTargets {
                    fewest: *fewest,
                    effect: Box::new(with_kick_decided(effect, kicked)),
                }
                .into()
            }
            _ => effect.clone(),
        },
        _ => effect.clone(),
    }
}

/// CR 115.1: the targets of an extended effect. A delayed or reflexive
/// trigger chooses its targets when it goes on the stack, so the effect it
/// holds names none here.
pub(in crate::game::effect) fn for_each_target(
    effect: &ExtendedEffect,
    visit: &mut impl FnMut(usize, &[TargetKind]),
) {
    match effect {
        ExtendedEffect::Continuous { target, .. }
        | ExtendedEffect::Sacrifice { target }
        | ExtendedEffect::Regenerate { target }
        | ExtendedEffect::Attach { target }
        | ExtendedEffect::MayCastFromGraveyard { target }
        | ExtendedEffect::ExileIfManaValueAtMost { target, .. } => visit_target_spec(target, visit),
        ExtendedEffect::LookAtTopOfLibrary { player } => visit_player_spec(player, visit),
        ExtendedEffect::CounterUnlessPays { entry, .. } => {
            if let ObjectRef::Spec(spec) = entry {
                visit_target_spec(spec, visit);
            }
        }
        ExtendedEffect::DamagePlayers { player, .. }
        | ExtendedEffect::ExileGraveyard { player }
        | ExtendedEffect::PlayerCantCastSpells { player }
        | ExtendedEffect::Scry { player, .. }
        | ExtendedEffect::ChooseFromHand { player, .. } => visit_player_spec(player, visit),
        ExtendedEffect::ExileTopOfLibrary { player, .. } => {
            if let PlayerRef::Spec(spec) = player {
                visit_player_spec(spec, visit);
            }
        }
        ExtendedEffect::CounterSpell { spell } => {
            if let ObjectRef::Spec(spec) = spell {
                visit_target_spec(spec, visit);
            }
        }
        ExtendedEffect::CounterSpellExiling { spell } => {
            if let ObjectRef::Spec(spec) = spell {
                visit_target_spec(spec, visit);
            }
        }
        ExtendedEffect::ExileGraveyardCard { target, .. }
        | ExtendedEffect::DrownInTheLoch { target }
        | ExtendedEffect::PutSpellOnLibrary { target }
        | ExtendedEffect::ModifyPowerToughnessByX { target, .. } => {
            visit_target_spec(target, visit);
        }
        ExtendedEffect::PutObjectOnLibrary { .. }
        | ExtendedEffect::ContinuousUntilNextTurn { .. } => {}
        ExtendedEffect::NoMaximumHandSize { player } => visit_player_spec(player, visit),
        ExtendedEffect::DeclareTarget { index, kinds } => visit(*index, kinds),
        ExtendedEffect::May { effect, .. } => for_each_effect_target(effect, visit),
        ExtendedEffect::ExileAndReturnTransformed { target } => visit_target_spec(target, visit),
        ExtendedEffect::AnimateArtifact { target } => visit_target_spec(target, visit),
        ExtendedEffect::ExileNamedCards { player } => visit_player_spec(player, visit),
        ExtendedEffect::PayAnyAmountOfEnergy { then } => for_each_effect_target(then, visit),
        ExtendedEffect::ChooseModes { modes, .. } => {
            for mode in modes {
                for_each_effect_target(&mode.effect, visit);
            }
        }
        ExtendedEffect::IfKicked { then, otherwise } => {
            for_each_effect_target(then, visit);
            if let Some(child) = otherwise {
                for_each_effect_target(child, visit);
            }
        }
        ExtendedEffect::DelayedTrigger { .. }
        | ExtendedEffect::MayPay { .. }
        | ExtendedEffect::PayAndTrigger { .. }
        | ExtendedEffect::CreaturesCantAttack
        | ExtendedEffect::ReturnSourceToHand { .. }
        | ExtendedEffect::Mobilize { .. }
        | ExtendedEffect::CreateTokenCopies { .. }
        | ExtendedEffect::Reflexive { .. }
        | ExtendedEffect::ExileCardsFromGraveyards { .. }
        | ExtendedEffect::DestroyEach { .. }
        | ExtendedEffect::EachOpponentChoosesAndSacrificesRest
        | ExtendedEffect::DiscardThenDraw { .. }
        | ExtendedEffect::OnObjects { .. }
        | ExtendedEffect::WishForArtifact
        | ExtendedEffect::SearchLibraryForFreeCast { .. }
        | ExtendedEffect::DestroyNonlandWithManaValueOfSourceCounters { .. }
        | ExtendedEffect::DestroyOneBasicLandOfEachType
        | ExtendedEffect::DevourerUpkeep
        | ExtendedEffect::CopySpell { .. }
        | ExtendedEffect::PayOrCounter { .. } => {}
        ExtendedEffect::Supplemental(effect) => effect.for_each_target(visit),
        ExtendedEffect::Control(effect) => match effect {
            ControlEffect::ForTargetController {
                target,
                first,
                then,
                ..
            } => {
                visit_target_spec(target, visit);
                for_each_effect_target(first, visit);
                for_each_effect_target(then, visit);
            }
            ControlEffect::ShuffleHandAndGraveyardIntoLibrary { player } => {
                visit_player_spec(player, visit);
            }
            ControlEffect::AsPlayer { .. }
            | ControlEffect::LookAtTopMayTake { .. }
            | ControlEffect::BottomInRandomOrder { .. }
            | ControlEffect::EndTheTurnIfYours
            | ControlEffect::MayCastSorceriesAsFlash
            | ControlEffect::CastCopyOfImprinted
            | ControlEffect::CastImprintedCopy { .. }
            | ControlEffect::SetController { .. } => {}
        },
        ExtendedEffect::Combo(ComboEffect::DividedDamageAmong { targets, .. }) => {
            for target in targets {
                visit_target_spec(target, visit);
            }
        }
        ExtendedEffect::Tempo(_) | ExtendedEffect::Combo(_) | ExtendedEffect::Entry(_) => {}
        ExtendedEffect::Ramp(RampEffect::PlayerExilesGraveyardCard { player }) => {
            visit_player_spec(player, visit);
        }
        ExtendedEffect::LivingEnd(effect) => {
            let (player, nested) = effect.target_parts();
            if let Some(player) = player {
                visit_player_spec(player, visit);
            }
            if let Some(effect) = nested {
                for_each_effect_target(effect, visit);
            }
        }
        ExtendedEffect::Ramp(effect) => {
            let (targets, nested) = effect.target_parts();
            for target in targets {
                visit_target_spec(target, visit);
            }
            for effect in nested {
                for_each_effect_target(effect, visit);
            }
        }
        ExtendedEffect::Blink(effect) => {
            if let Some(target) = effect.clone().target_slot() {
                visit_target_spec(target, visit);
            }
        }
        ExtendedEffect::Reanimator(effect) => {
            if let Some(target) = effect.target_slot() {
                visit_target_spec(target, visit);
            }
        }
        ExtendedEffect::Domain(effect) => visit_target_spec(effect.target_slot(), visit),
        ExtendedEffect::Toolbox(effect) => {
            for target in effect.target_slots() {
                visit_target_spec(target, visit);
            }
            if let Some(player) = effect.player_slot() {
                visit_player_spec(player, visit);
            }
        }
        ExtendedEffect::Esper(effect) => {
            if let Some(target) = effect.target_slot() {
                visit_target_spec(target, visit);
            }
        }
        ExtendedEffect::Ponza(effect) => {
            if let Some(target) = effect.target_slot() {
                visit_target_spec(target, visit);
            }
        }
        ExtendedEffect::Allosaurus(effect) => {
            for target in effect.target_slots() {
                visit_target_spec(target, visit);
            }
        }
        ExtendedEffect::Belcher(effect) => {
            for target in effect.target_slots() {
                visit_target_spec(target, visit);
            }
        }
        ExtendedEffect::Eldrazi(effect) => {
            for target in effect.target_slots() {
                visit_target_spec(target, visit);
            }
        }
        ExtendedEffect::Valakut(effect) => {
            for target in effect.target_slots() {
                visit_target_spec(target, visit);
            }
        }
        ExtendedEffect::Burn(effect) => {
            for target in effect.target_slots() {
                visit_target_spec(target, visit);
            }
        }
    }
}

/// One place in an effect that names a target by index.
pub enum TargetSlot<'a> {
    Object {
        index: &'a mut usize,
        kinds: &'a mut Vec<TargetKind>,
    },
    Player {
        index: &'a mut usize,
    },
}

/// CR 700.2: moves every target index of `effect` up by `offset`, so the
/// modes of one spell can share one list of targets.
pub fn shift_target_indices(effect: &mut Effect, offset: usize) {
    for_each_target_slot(effect, &mut |slot| match slot {
        TargetSlot::Object { index, kinds } => {
            *index += offset;
            for_each_controller_in(kinds, &mut |player| {
                if let TargetController::OfTarget(related) = player {
                    *related += offset;
                }
            });
        }
        TargetSlot::Player { index } => *index += offset,
    });
}

fn for_each_controller_in(kinds: &mut [TargetKind], visit: &mut impl FnMut(&mut TargetController)) {
    for kind in kinds {
        for_each_controller(kind, visit);
    }
}

/// CR 107.3: writes the value of X into the target restrictions that read
/// it, so a target is checked against the X that was paid.
pub fn bind_x(effect: &mut Effect, x: u32) {
    for_each_target_slot(effect, &mut |slot| {
        if let TargetSlot::Object { kinds, .. } = slot {
            bind_x_in_kinds(kinds, x);
        }
    });
}

/// CR 107.3: `bind_x` for the kinds of one target.
pub fn bind_x_in_kinds(kinds: &mut [TargetKind], x: u32) {
    for kind in kinds {
        bind_x_in_kind(kind, x);
    }
}

fn bind_x_in_kind(kind: &mut TargetKind, x: u32) {
    if let TargetKind::Extended(ExtendedTargetKind::ControlledBy { kind, .. }) = kind {
        return bind_x_in_kind(kind, x);
    }
    let TargetKind::Extended(ExtendedTargetKind::Restricted { kind, filters, .. }) = kind else {
        return;
    };
    bind_x_in_kind(kind, x);
    for filter in filters {
        if *filter == Filter::Extended(ExtendedFilter::ManaValueAtMostX) {
            *filter = Filter::ManaValueLessOrEqual(x);
        }
    }
}

/// CR 603.2: gives the effect of a triggered ability the object and the
/// player of the event that triggered it. A target "that player controls"
/// is then checked against that player as the ability goes on the stack
/// (CR 603.3d).
pub fn bind_event_subjects(effect: &mut Effect, object: Option<ObjectId>, player: Option<&str>) {
    bind_event_refs(effect, object, player);
    let Some(player_id) = player else {
        return;
    };
    for_each_target_slot(effect, &mut |slot| {
        if let TargetSlot::Object { kinds, .. } = slot {
            for_each_controller_in(kinds, &mut |controller| {
                if *controller == TargetController::EventPlayer {
                    *controller = TargetController::Bound(player_id.to_string());
                }
            });
        }
    });
}

fn bind_event_refs(effect: &mut Effect, object: Option<ObjectId>, player: Option<&str>) {
    match effect {
        Effect::Sequence(children) => {
            for child in children {
                bind_event_refs(child, object, player);
            }
        }
        Effect::Conditional {
            then_effect,
            else_effect,
            ..
        } => {
            bind_event_refs(then_effect, object, player);
            if let Some(child) = else_effect {
                bind_event_refs(child, object, player);
            }
        }
        Effect::Extended(extended) => match extended.as_mut() {
            ExtendedEffect::CounterSpell { spell: reference }
            | ExtendedEffect::Toolbox(ToolboxEffect::SacrificeAtEndOfCombat {
                creature: reference,
            })
            | ExtendedEffect::Ramp(RampEffect::UntapObject { object: reference })
            | ExtendedEffect::CounterUnlessPays {
                entry: reference, ..
            }
            | ExtendedEffect::Ponza(PonzaEffect::CounterUnlessPaysLife {
                entry: reference, ..
            }) => {
                if let (ObjectRef::EventObject, Some(object_id)) = (&*reference, object) {
                    *reference = ObjectRef::Bound(object_id);
                }
            }
            ExtendedEffect::ExileTopOfLibrary {
                player: subject, ..
            } => {
                if let (PlayerRef::EventPlayer, Some(player_id)) = (&*subject, player) {
                    *subject = PlayerRef::Bound(player_id.to_string());
                }
            }
            _ => {}
        },
        _ => {}
    }
}

fn for_each_target_slot(effect: &mut Effect, visit: &mut impl FnMut(TargetSlot<'_>)) {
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
        | Effect::ModifyPowerToughness { target, .. } => target_slot(target, visit),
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
        | Effect::Amass { player, .. } => player_slot(player, visit),
        Effect::CreateToken { token, player, .. } => {
            if let TokenSource::CopyOf(target) = token {
                target_slot(target, visit);
            }
            player_slot(player, visit);
        }
        Effect::Sequence(effects)
        | Effect::Choose {
            options: effects, ..
        } => {
            for child in effects {
                for_each_target_slot(child, visit);
            }
        }
        Effect::ForEach { effect, .. } => for_each_target_slot(effect, visit),
        Effect::Conditional {
            then_effect,
            else_effect,
            ..
        } => {
            for_each_target_slot(then_effect, visit);
            if let Some(child) = else_effect {
                for_each_target_slot(child, visit);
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
        Effect::Extended(extended) => extended_target_slots(extended, visit),
    }
}

fn extended_target_slots(effect: &mut ExtendedEffect, visit: &mut impl FnMut(TargetSlot<'_>)) {
    match effect {
        ExtendedEffect::Continuous { target, .. }
        | ExtendedEffect::Sacrifice { target }
        | ExtendedEffect::Regenerate { target }
        | ExtendedEffect::Attach { target }
        | ExtendedEffect::MayCastFromGraveyard { target }
        | ExtendedEffect::ExileIfManaValueAtMost { target, .. } => target_slot(target, visit),
        ExtendedEffect::LookAtTopOfLibrary { player } => player_slot(player, visit),
        ExtendedEffect::CounterUnlessPays { entry, .. } => {
            if let ObjectRef::Spec(spec) = entry {
                target_slot(spec, visit);
            }
        }
        ExtendedEffect::DamagePlayers { player, .. }
        | ExtendedEffect::ExileGraveyard { player }
        | ExtendedEffect::PlayerCantCastSpells { player }
        | ExtendedEffect::Scry { player, .. }
        | ExtendedEffect::ChooseFromHand { player, .. } => player_slot(player, visit),
        ExtendedEffect::ExileTopOfLibrary { player, .. } => {
            if let PlayerRef::Spec(spec) = player {
                player_slot(spec, visit);
            }
        }
        ExtendedEffect::CounterSpell { spell } => {
            if let ObjectRef::Spec(spec) = spell {
                target_slot(spec, visit);
            }
        }
        ExtendedEffect::CounterSpellExiling { spell } => {
            if let ObjectRef::Spec(spec) = spell {
                target_slot(spec, visit);
            }
        }
        ExtendedEffect::ExileGraveyardCard { target, .. }
        | ExtendedEffect::DrownInTheLoch { target }
        | ExtendedEffect::PutSpellOnLibrary { target }
        | ExtendedEffect::ModifyPowerToughnessByX { target, .. } => {
            target_slot(target, visit);
        }
        ExtendedEffect::PutObjectOnLibrary { .. }
        | ExtendedEffect::ContinuousUntilNextTurn { .. } => {}
        ExtendedEffect::NoMaximumHandSize { player } => player_slot(player, visit),
        ExtendedEffect::DeclareTarget { index, kinds } => {
            visit(TargetSlot::Object { index, kinds });
        }
        ExtendedEffect::May { effect, .. } => for_each_target_slot(effect, visit),
        ExtendedEffect::ExileAndReturnTransformed { target } => target_slot(target, visit),
        ExtendedEffect::AnimateArtifact { target } => target_slot(target, visit),
        ExtendedEffect::ExileNamedCards { player } => player_slot(player, visit),
        ExtendedEffect::PayAnyAmountOfEnergy { then } => for_each_target_slot(then, visit),
        ExtendedEffect::ChooseModes { modes, .. } => {
            for mode in modes {
                for_each_target_slot(&mut mode.effect, visit);
            }
        }
        ExtendedEffect::IfKicked { then, otherwise } => {
            for_each_target_slot(then, visit);
            if let Some(child) = otherwise {
                for_each_target_slot(child, visit);
            }
        }
        ExtendedEffect::DelayedTrigger { .. }
        | ExtendedEffect::MayPay { .. }
        | ExtendedEffect::PayAndTrigger { .. }
        | ExtendedEffect::CreaturesCantAttack
        | ExtendedEffect::ReturnSourceToHand { .. }
        | ExtendedEffect::Mobilize { .. }
        | ExtendedEffect::CreateTokenCopies { .. }
        | ExtendedEffect::Reflexive { .. }
        | ExtendedEffect::ExileCardsFromGraveyards { .. }
        | ExtendedEffect::DestroyEach { .. }
        | ExtendedEffect::EachOpponentChoosesAndSacrificesRest
        | ExtendedEffect::DiscardThenDraw { .. }
        | ExtendedEffect::OnObjects { .. }
        | ExtendedEffect::WishForArtifact
        | ExtendedEffect::SearchLibraryForFreeCast { .. }
        | ExtendedEffect::DestroyNonlandWithManaValueOfSourceCounters { .. }
        | ExtendedEffect::DestroyOneBasicLandOfEachType
        | ExtendedEffect::DevourerUpkeep
        | ExtendedEffect::CopySpell { .. }
        | ExtendedEffect::PayOrCounter { .. } => {}
        ExtendedEffect::Supplemental(effect) => match effect.target_slot() {
            Some(SupplementalSlot::Object(target)) => target_slot(target, visit),
            Some(SupplementalSlot::Player(player)) => player_slot(player, visit),
            None => {}
        },
        ExtendedEffect::Control(effect) => match effect {
            ControlEffect::ForTargetController {
                target,
                first,
                then,
                ..
            } => {
                target_slot(target, visit);
                for_each_target_slot(first, visit);
                for_each_target_slot(then, visit);
            }
            ControlEffect::ShuffleHandAndGraveyardIntoLibrary { player } => {
                player_slot(player, visit);
            }
            ControlEffect::AsPlayer { .. }
            | ControlEffect::LookAtTopMayTake { .. }
            | ControlEffect::BottomInRandomOrder { .. }
            | ControlEffect::EndTheTurnIfYours
            | ControlEffect::MayCastSorceriesAsFlash
            | ControlEffect::CastCopyOfImprinted
            | ControlEffect::CastImprintedCopy { .. }
            | ControlEffect::SetController { .. } => {}
        },
        ExtendedEffect::Combo(ComboEffect::DividedDamageAmong { targets, .. }) => {
            for target in targets {
                target_slot(target, visit);
            }
        }
        ExtendedEffect::Tempo(_) | ExtendedEffect::Combo(_) | ExtendedEffect::Entry(_) => {}
        ExtendedEffect::Ramp(RampEffect::PlayerExilesGraveyardCard { player }) => {
            player_slot(player, visit);
        }
        ExtendedEffect::LivingEnd(effect) => {
            let (player, nested) = effect.target_parts_mut();
            if let Some(player) = player {
                player_slot(player, visit);
            }
            if let Some(effect) = nested {
                for_each_target_slot(effect, visit);
            }
        }
        ExtendedEffect::Ramp(effect) => {
            let (targets, nested) = effect.target_parts_mut();
            for target in targets {
                target_slot(target, visit);
            }
            for effect in nested {
                for_each_target_slot(effect, visit);
            }
        }
        ExtendedEffect::Blink(effect) => {
            if let Some(target) = effect.target_slot() {
                target_slot(target, visit);
            }
        }
        ExtendedEffect::Reanimator(effect) => {
            if let Some(target) = effect.target_slot_mut() {
                target_slot(target, visit);
            }
        }
        ExtendedEffect::Domain(effect) => target_slot(effect.target_slot_mut(), visit),
        ExtendedEffect::Toolbox(effect) => {
            for target in effect.target_slots_mut() {
                target_slot(target, visit);
            }
            if let Some(player) = effect.player_slot_mut() {
                player_slot(player, visit);
            }
        }
        ExtendedEffect::Esper(effect) => {
            if let Some(target) = effect.target_slot_mut() {
                target_slot(target, visit);
            }
        }
        ExtendedEffect::Ponza(effect) => {
            if let Some(target) = effect.target_slot_mut() {
                target_slot(target, visit);
            }
        }
        ExtendedEffect::Allosaurus(effect) => {
            for target in effect.target_slots_mut() {
                target_slot(target, visit);
            }
        }
        ExtendedEffect::Belcher(effect) => {
            for target in effect.target_slots_mut() {
                target_slot(target, visit);
            }
        }
        ExtendedEffect::Eldrazi(effect) => {
            for target in effect.target_slots_mut() {
                target_slot(target, visit);
            }
        }
        ExtendedEffect::Valakut(effect) => {
            for target in effect.target_slots_mut() {
                target_slot(target, visit);
            }
        }
        ExtendedEffect::Burn(effect) => {
            for target in effect.target_slots_mut() {
                target_slot(target, visit);
            }
        }
    }
}

fn target_slot(spec: &mut TargetSpec, visit: &mut impl FnMut(TargetSlot<'_>)) {
    if let TargetSpec::Chosen { index, valid_kinds } = spec {
        visit(TargetSlot::Object {
            index,
            kinds: valid_kinds,
        });
    }
}

fn player_slot(spec: &mut PlayerSpec, visit: &mut impl FnMut(TargetSlot<'_>)) {
    if let PlayerSpec::TargetPlayer(index) = spec {
        visit(TargetSlot::Player { index });
    }
}
