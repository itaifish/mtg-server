//! Decision points over a synthetic view: one builder per decision kind,
//! each listing candidates the way an environment would, in an arbitrary
//! order that `canonicalize` must fix.

use mtg_bots_contract::ids::CardId;
use mtg_bots_contract::view::{
    Candidate, CandidateValues, DecisionPoint, ObjectView, Place, PublicView, Ref,
};
use mtg_bots_contract::vocab::{CandKind, Color, DecisionKind, RelativeSeat, Vocabulary, Zone};
use rand::seq::SliceRandom;
use rand::{Rng, RngCore};

use crate::synthetic::cards::{CardBook, CardKind};

/// The ranges the point builders draw from.
struct PointLimits {
    priority_share: f64,
    mana_source_share: f64,
    max_modes: u32,
    max_number: u32,
    max_division: u32,
    max_prefix_sources: usize,
    flashback_share: f64,
    life_prefix_share: f64,
    life_paid: u32,
}

const POINT_LIMITS: PointLimits = PointLimits {
    priority_share: 0.35,
    mana_source_share: 0.15,
    max_modes: 4,
    max_number: 20,
    max_division: 10,
    max_prefix_sources: 8,
    flashback_share: 0.3,
    life_prefix_share: 0.2,
    life_paid: 7,
};

/// The sub-points of casting a spell, which follow a `cast_spell` pick and
/// so carry a prefix.
const CAST_KINDS: [DecisionKind; 8] = [
    DecisionKind::CastWay,
    DecisionKind::Mode,
    DecisionKind::OptionalCost,
    DecisionKind::Number,
    DecisionKind::Target,
    DecisionKind::Division,
    DecisionKind::CostObject,
    DecisionKind::ManaSource,
];

const WAYS: [CandKind; 8] = [
    CandKind::WayNormal,
    CandKind::WayFlashback,
    CandKind::WayEvoke,
    CandKind::WayEscape,
    CandKind::WayDash,
    CandKind::WayWarp,
    CandKind::WayAlternativeCost,
    CandKind::WayOther,
];

type Builder = fn(&Context, &mut dyn RngCore) -> Vec<Candidate>;

const BUILDERS: [(DecisionKind, Builder); 21] = [
    (DecisionKind::PriorityAction, priority_action),
    (DecisionKind::CastWay, cast_way),
    (DecisionKind::Mode, modes),
    (DecisionKind::OptionalCost, optional_cost),
    (DecisionKind::Number, numbers),
    (DecisionKind::Target, targets),
    (DecisionKind::Division, division),
    (DecisionKind::CostObject, cost_objects),
    (DecisionKind::ManaSource, mana_sources),
    (DecisionKind::Attacker, attackers),
    (DecisionKind::AttackTarget, attack_targets),
    (DecisionKind::Blocker, blockers),
    (DecisionKind::YesNo, yes_no),
    (DecisionKind::ChooseObjects, choose_objects),
    (DecisionKind::ChooseNumber, numbers),
    (DecisionKind::ChooseMode, modes),
    (DecisionKind::OrderObjects, order_objects),
    (DecisionKind::Mulligan, mulligan),
    (DecisionKind::ChooseColor, colors),
    (DecisionKind::ChooseCardName, card_names),
    (DecisionKind::ChooseCreatureType, creature_types),
];

/// A decision kind, mostly priority actions and mana sources as in a real
/// game, and every other kind evenly.
pub fn sample_kind(rng: &mut impl Rng) -> DecisionKind {
    let draw = rng.gen::<f64>();
    if draw < POINT_LIMITS.priority_share {
        return DecisionKind::PriorityAction;
    }
    if draw < POINT_LIMITS.priority_share + POINT_LIMITS.mana_source_share {
        return DecisionKind::ManaSource;
    }
    *DecisionKind::ALL.choose(rng).expect("non-empty")
}

struct Context<'a> {
    view: &'a PublicView,
    book: &'a CardBook,
    /// The view's objects in a public order, so a builder's random picks do
    /// not depend on the order the environment listed them in.
    objects: Vec<&'a ObjectView>,
}

impl<'a> Context<'a> {
    fn new(view: &'a PublicView, book: &'a CardBook) -> Self {
        let mut objects: Vec<&ObjectView> = view.objects.iter().collect();
        objects.sort_by_key(|object| object.handle);
        Self {
            view,
            book,
            objects,
        }
    }

    fn mine(&self, object: &ObjectView) -> bool {
        RelativeSeat::of(object.controller, self.view.seat) == RelativeSeat::Myself
    }

    fn select(&self, keep: impl Fn(&ObjectView) -> bool) -> Vec<&'a ObjectView> {
        self.objects
            .iter()
            .copied()
            .filter(|object| keep(object))
            .collect()
    }

    fn hand(&self) -> Vec<&'a ObjectView> {
        self.select(|object| object.place.zone() == Zone::Hand)
    }

    fn kind(&self, object: &ObjectView) -> CardKind {
        self.book.traits(object.card).kind
    }

    fn my_permanents(&self) -> Vec<&'a ObjectView> {
        self.select(|object| object.place.zone() == Zone::Battlefield && self.mine(object))
    }

    fn untapped_lands(&self) -> Vec<&'a ObjectView> {
        self.select(|object| {
            self.mine(object)
                && object.is_land
                && matches!(object.place, Place::Battlefield { tapped: false, .. })
        })
    }

    fn creatures(&self, mine: bool) -> Vec<&'a ObjectView> {
        self.select(|object| {
            self.mine(object) == mine
                && matches!(
                    object.place,
                    Place::Battlefield {
                        creature: Some(_),
                        ..
                    }
                )
        })
    }
}

fn candidate(kind: CandKind, refs: [Option<Ref>; 2], values: CandidateValues) -> Candidate {
    Candidate {
        kind,
        card: None,
        refs,
        values,
    }
}

fn simple(kind: CandKind) -> Candidate {
    candidate(kind, [None, None], CandidateValues::default())
}

fn on(kind: CandKind, object: &ObjectView) -> Candidate {
    candidate(
        kind,
        [Some(Ref::Object(object.handle)), None],
        CandidateValues::default(),
    )
}

fn numbered(kind: CandKind, index: u32) -> Candidate {
    candidate(
        kind,
        [None, None],
        CandidateValues {
            index,
            ..CandidateValues::default()
        },
    )
}

fn priority_action(context: &Context, rng: &mut dyn RngCore) -> Vec<Candidate> {
    let mut candidates = vec![simple(CandKind::PassPriority)];
    let land_drop_left = context
        .view
        .player(context.view.seat)
        .lands_played_this_turn
        == 0;
    for card in context.hand() {
        if card.is_land {
            if land_drop_left {
                candidates.push(on(CandKind::PlayLand, card));
            }
            continue;
        }
        let mut cast = on(CandKind::CastSpell, card);
        cast.values.mana_value = context.book.traits(card.card).mana_value;
        candidates.push(cast);
    }
    let graveyard = context.select(|object| {
        object.place.zone() == Zone::Graveyard
            && context.mine(object)
            && context.kind(object) == CardKind::Spell
    });
    for card in graveyard {
        if rng.gen_bool(POINT_LIMITS.flashback_share) {
            candidates.push(on(CandKind::CastSpell, card));
        }
    }
    for permanent in context.my_permanents() {
        for ability in 0..context.book.traits(permanent.card).abilities {
            let mut activate = on(CandKind::ActivateAbility, permanent);
            activate.values.ability = Some(ability);
            candidates.push(activate);
        }
    }
    candidates
}

fn cast_way(_: &Context, rng: &mut dyn RngCore) -> Vec<Candidate> {
    let count = rng.gen_range(2..=WAYS.len());
    let mut ways = WAYS.to_vec();
    ways.shuffle(rng);
    ways.into_iter().take(count).map(simple).collect()
}

fn modes(_: &Context, rng: &mut dyn RngCore) -> Vec<Candidate> {
    let count = rng.gen_range(2..=POINT_LIMITS.max_modes);
    (0..count)
        .map(|mode| numbered(CandKind::Mode, mode))
        .collect()
}

fn optional_cost(_: &Context, _: &mut dyn RngCore) -> Vec<Candidate> {
    vec![
        simple(CandKind::PayOptionalCost),
        simple(CandKind::SkipOptionalCost),
    ]
}

fn numbers(_: &Context, rng: &mut dyn RngCore) -> Vec<Candidate> {
    let most = rng.gen_range(1..=POINT_LIMITS.max_number);
    (0..=most)
        .map(|number| numbered(CandKind::Number, number))
        .collect()
}

fn targets(context: &Context, _: &mut dyn RngCore) -> Vec<Candidate> {
    let objects = context.select(|object| {
        matches!(
            object.place.zone(),
            Zone::Battlefield | Zone::Graveyard | Zone::Stack
        )
    });
    let players = [context.view.seat, context.view.seat.opponent()].map(|seat| {
        candidate(
            CandKind::TargetPlayer,
            [Some(Ref::Player(seat)), None],
            CandidateValues::default(),
        )
    });
    objects
        .into_iter()
        .map(|object| on(CandKind::TargetObject, object))
        .chain(players)
        .collect()
}

fn division(_: &Context, rng: &mut dyn RngCore) -> Vec<Candidate> {
    let total = rng.gen_range(2..=POINT_LIMITS.max_division);
    (1..=total)
        .map(|amount| numbered(CandKind::DivisionAmount, amount))
        .collect()
}

fn cost_objects(context: &Context, _: &mut dyn RngCore) -> Vec<Candidate> {
    let objects = context.select(|object| {
        context.mine(object) && matches!(object.place.zone(), Zone::Hand | Zone::Graveyard)
    });
    objects
        .into_iter()
        .map(|object| on(CandKind::CostObject, object))
        .chain([simple(CandKind::Done)])
        .collect()
}

fn mana_sources(context: &Context, _: &mut dyn RngCore) -> Vec<Candidate> {
    context
        .untapped_lands()
        .into_iter()
        .map(|land| on(CandKind::ManaSource, land))
        .chain([simple(CandKind::Done)])
        .collect()
}

fn attackers(context: &Context, _: &mut dyn RngCore) -> Vec<Candidate> {
    context
        .creatures(true)
        .into_iter()
        .map(|creature| on(CandKind::Attack, creature))
        .chain([simple(CandKind::Done)])
        .collect()
}

fn attack_targets(context: &Context, _: &mut dyn RngCore) -> Vec<Candidate> {
    let walkers = context.select(|object| {
        !context.mine(object)
            && object.place.zone() == Zone::Battlefield
            && matches!(context.kind(object), CardKind::Planeswalker { .. })
    });
    let player = candidate(
        CandKind::AttackTargetPlayer,
        [Some(Ref::Player(context.view.seat.opponent())), None],
        CandidateValues::default(),
    );
    walkers
        .into_iter()
        .map(|walker| on(CandKind::AttackTargetObject, walker))
        .chain([player])
        .collect()
}

fn blockers(context: &Context, _: &mut dyn RngCore) -> Vec<Candidate> {
    let attacking: Vec<&ObjectView> = context
        .creatures(false)
        .into_iter()
        .filter(|object| {
            matches!(
                object.place,
                Place::Battlefield {
                    combat: Some(_),
                    ..
                }
            )
        })
        .collect();
    let mut candidates = vec![simple(CandKind::NoBlock)];
    for blocker in context.creatures(true) {
        for attacker in &attacking {
            candidates.push(candidate(
                CandKind::Block,
                [
                    Some(Ref::Object(blocker.handle)),
                    Some(Ref::Object(attacker.handle)),
                ],
                CandidateValues::default(),
            ));
        }
    }
    candidates
}

fn yes_no(_: &Context, _: &mut dyn RngCore) -> Vec<Candidate> {
    vec![simple(CandKind::Yes), simple(CandKind::No)]
}

fn choose_objects(context: &Context, _: &mut dyn RngCore) -> Vec<Candidate> {
    let mut candidates: Vec<Candidate> = context
        .hand()
        .into_iter()
        .chain(context.select(|object| object.place.zone() == Zone::Library))
        .map(|object| on(CandKind::ChooseObject, object))
        .collect();
    candidates.push(simple(CandKind::Done));
    candidates
}

fn order_objects(context: &Context, _: &mut dyn RngCore) -> Vec<Candidate> {
    let ordered = context.select(|object| {
        context.mine(object) && matches!(object.place.zone(), Zone::Stack | Zone::Library)
    });
    ordered
        .into_iter()
        .zip(0u32..)
        .map(|(object, position)| {
            let mut next = on(CandKind::OrderNext, object);
            next.values.index = position;
            next
        })
        .chain([simple(CandKind::Done)])
        .collect()
}

fn mulligan(_: &Context, _: &mut dyn RngCore) -> Vec<Candidate> {
    vec![simple(CandKind::Keep), simple(CandKind::Mulligan)]
}

fn colors(_: &Context, _: &mut dyn RngCore) -> Vec<Candidate> {
    Color::ALL
        .iter()
        .map(|color| numbered(CandKind::Color, u32::from(color.code())))
        .collect()
}

fn named(kind: CandKind, card: CardId) -> Candidate {
    Candidate {
        kind,
        card: Some(card),
        refs: [None, None],
        values: CandidateValues::default(),
    }
}

fn card_names(context: &Context, _: &mut dyn RngCore) -> Vec<Candidate> {
    context
        .book
        .printed
        .iter()
        .map(|card| named(CandKind::NameCard, *card))
        .collect()
}

fn creature_types(context: &Context, _: &mut dyn RngCore) -> Vec<Candidate> {
    context
        .book
        .creature_types
        .iter()
        .map(|card| named(CandKind::CreatureType, *card))
        .collect()
}

/// The earlier picks of a spell being cast: the `cast_spell` pick, then
/// some mana sources already chosen.
fn cast_prefix(context: &Context, rng: &mut dyn RngCore) -> Vec<Candidate> {
    let spells: Vec<&ObjectView> = context
        .hand()
        .into_iter()
        .filter(|card| !card.is_land)
        .collect();
    let Some(spell) = spells.choose(rng) else {
        return Vec::new();
    };
    let mut cast = on(CandKind::CastSpell, spell);
    cast.values.mana_value = context.book.traits(spell.card).mana_value;
    let mut lands = context.untapped_lands();
    lands.shuffle(rng);
    let paid = rng.gen_range(0..=POINT_LIMITS.max_prefix_sources.min(lands.len()));
    let mut prefix = vec![cast];
    prefix.extend(
        lands
            .into_iter()
            .take(paid)
            .map(|land| on(CandKind::ManaSource, land)),
    );
    if rng.gen_bool(POINT_LIMITS.life_prefix_share) {
        let mut life = simple(CandKind::PayOptionalCost);
        life.values.life_paid = POINT_LIMITS.life_paid;
        prefix.push(life);
    }
    prefix
}

/// Sets the view's prefix for `kind` and returns the decision point, with
/// candidates in a random order and no two alike.
pub fn decision_point(
    view: &mut PublicView,
    kind: DecisionKind,
    book: &CardBook,
    rng: &mut dyn RngCore,
) -> DecisionPoint {
    let prefix = if CAST_KINDS.contains(&kind) {
        cast_prefix(&Context::new(view, book), rng)
    } else {
        Vec::new()
    };
    view.prefix = prefix;
    let builder = BUILDERS
        .iter()
        .find(|(builder_kind, _)| *builder_kind == kind)
        .map(|(_, builder)| *builder)
        .expect("BUILDERS has every decision kind");
    let context = Context::new(view, book);
    let mut candidates: Vec<Candidate> = Vec::new();
    for candidate in builder(&context, rng) {
        if !candidates.contains(&candidate) {
            candidates.push(candidate);
        }
    }
    candidates.shuffle(rng);
    DecisionPoint { kind, candidates }
}
