use crate::engine::actions::etb::put_on_battlefield;
use crate::game::ability::Abilities;
use crate::game::card::{CardInstance, CardType};
use crate::game::effect::extended::{ExtendedEffect, ObjectAction, ObjectEpoch};
use crate::game::effect::TokenDefinition;
use crate::game::event::TriggerEvent;
use crate::game::mana::Color;
use crate::game::phases_and_steps::{EndingStep, Phase};
use crate::game::state::{AttackerInfo, GameState, ResolutionContext};

const MOBILIZE_SACRIFICE: &str =
    "Mobilize: sacrifice the Warrior tokens at the beginning of the next end step.";
const WARRIOR: &str = "Warrior";
const WARRIOR_POWER: i32 = 1;
const WARRIOR_TOUGHNESS: i32 = 1;

/// CR 702.181a: creates the Warrior tokens tapped and attacking, and
/// sacrifices them at the beginning of the next end step.
/// CR 508.4: a creature put onto the battlefield attacking was not
/// declared as an attacker, so "whenever a creature attacks" does not
/// trigger for it. It attacks what the source of the ability attacks.
/// CR 603.6a: the tokens enter at the same time.
pub(super) fn mobilize(state: &mut GameState, context: &ResolutionContext, count: u32) {
    let target = state.combat.as_ref().and_then(|combat| {
        combat
            .attackers
            .iter()
            .find(|info| info.object_id == context.source_id)
            .map(|info| info.target.clone())
    });

    let tokens: Vec<ObjectEpoch> = state.enter_together(|state| {
        let mut tokens = vec![];
        for _ in 0..count {
            let token_id = state.new_object_id();
            let token = CardInstance::new(token_id, context.controller.clone(), warrior().into());
            state.objects.insert(token_id, token);
            put_on_battlefield(state, token_id, true);
            if let (Some(combat), Some(target)) = (state.combat.as_mut(), &target) {
                combat.attackers.push(AttackerInfo {
                    object_id: token_id,
                    target: target.clone(),
                });
            }
            tokens.extend(state.object_epoch(token_id));
        }
        tokens
    });

    state.continuous_effects.add_delayed_trigger(
        context.source_id,
        context.controller.clone(),
        TriggerEvent::PhaseStarted {
            phase: Phase::Ending(EndingStep::End),
        },
        vec![],
        ExtendedEffect::OnObjects {
            objects: tokens,
            action: ObjectAction::Sacrifice,
        }
        .into(),
        MOBILIZE_SACRIFICE,
    );
}

fn warrior() -> TokenDefinition {
    TokenDefinition {
        name: WARRIOR.into(),
        card_types: vec![CardType::Creature],
        subtypes: vec![WARRIOR.into()],
        colors: vec![Color::Red],
        power: Some(WARRIOR_POWER),
        toughness: Some(WARRIOR_TOUGHNESS),
        keywords: Default::default(),
        abilities: Abilities::default(),
    }
}
