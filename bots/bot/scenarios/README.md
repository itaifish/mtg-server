# Scenarios

A scenario game starts a normal game, plays scripted steps, and hands both seats to the usual
policies at a takeover point. `mtg-bot actor --scenario-share <p>` starts a self-play game from
a scenario with probability `p`. The scripted steps write no rows. The rows after the takeover
are written as in any game.

A self-play game against a past checkpoint records only the seat of the latest checkpoint. In a
scenario game the past checkpoint takes the seat that is not the Storm seat, so the rows of the
Storm seat train.

The files here are compiled into `mtg-bot` by the crate's `scenarios` feature, which is on by
default. The game server links the crate without the feature, so a change to a file here does
not change the server's image.

There are two kinds, and a scenario game draws the kind first: 80% recipes and 20% lines
(`RECIPE_SHARE` in `src/scenario/draw.rs`). The recipes are the main teaching tool, because each
game deals a new library and the other seat shows a different opening. A line repeats one deal.

| Kind | Files | The deal | The script |
|---|---|---|---|
| line | one `*.scenario` file each | fixed by a seed | every decision of both seats, up to a win of the Storm seat |
| recipe | `recipes.txt` | the kind of card in each slot is fixed, and the rest is shuffled from the game seed | the opening only |

## How a step picks a candidate

A step names a candidate by its description:

1. The kind, as `bots/contract/schema.json` names it: `play_land`, `cast_spell`, `pass_priority`.
2. What the candidate points at: the card name of an object as the deciding seat sees it, or
   `self` or `opponent` for a player. Two references are joined by `->`.
3. The card a candidate names without pointing at an object, such as a card Wish can fetch.
4. The candidate's number when it is not 0: a mode, a chosen number or an order position. A
   `color` candidate writes the color's name.

The rules:

1. The step's seat must be the seat that decides, and the step's turn must be the game turn.
2. The step matches every legal candidate whose description equals the step's action exactly.
3. A step with no pick must match exactly one candidate.
4. A step that ends in ` #n` takes the `n`th match, in the order the environment lists the
   candidates. `n` must not be more than the number of matches.
5. Anything else is an error. A step never falls back to another candidate.

When a step fails, the error lists the descriptions of the legal candidates.

## Line scenarios

```
# A comment.
play: ruby-storm
draw: ruby-storm
storm: draw
deal: seed 5128170561475907684

t1 play: pass_priority
t2 draw: play_land Bloodstained Mire
t4 draw: cast_spell Pyretic Ritual #2
t4 draw: target_player opponent
```

- `play` and `draw` are the preset decks of the two seats. `storm` is the seat the line is for.
- `deal: seed <n>` deals as `Env::new` does from that seed. A recipe is how a person writes a
  hand.
- Each step is `t<game turn> <seat>: <action>`. Every decision of both seats is a step.
- The takeover point of a game is drawn from the points of the last turn: from the start of
  that turn through the point just before the finisher is cast. The finisher is the last spell
  the Storm seat casts, Grapeshot in every committed line, and the point is before its first
  cast of the turn. No game starts among the targets of the storm copies. Every step before
  the last turn is always played.

`tests/actor/scenario_generate_test.rs` writes the committed files from a search over the deals
in `tests/actor/fixtures/storm_t2_deals.txt`. In the search the other seat plays a land when it
can and passes, so a game that takes over and does not win meets an opponent that has made its
land drops. `tests/actor/scenario_line_test.rs` replays every file and checks that the Storm
seat wins on its second turn.

## Recipes

`recipes.txt` is a list of sections. Adding a recipe or an opening needs no code change.

A recipe scripts the Storm seat:

```
recipe: reducer
deck: ruby-storm
hand land one: Mountain; Sacred Foundry; Blood Crypt
hand ritual: Pyretic Ritual; Desperate Ritual
top finisher: Past in Flames
fill: yes; mana_source *; pass_priority
turn 1: play_land {land one} #1
takeover
turn 2: cast_spell {ritual} #1
takeover
```

- A section holds its `deck` line and its `fill` line once.

- `deck` is the deck the recipe is for. A game plays it in any seat-cell and seat that holds the
  deck.
- Each `hand <slot>` line puts one of its cards into the opening hand. Each `top <slot>` line
  puts one of its cards on top of the library, the first line drawn first. A slot draws among
  its cards that the seat still has, each with the same chance.
- The rest of the seat's deck is shuffled from the game seed. Its top cards fill the hand to
  seven. The cards of the slots come out of the 60-card list, so the deck stays legal.
- `turn <n>: <action>` is a step on the seat's turn `n`. `{slot}` stands for the card the game
  drew for that slot.
- A `takeover` line marks a takeover point after the steps above it. A game draws one of them,
  each with the same chance.

Both committed recipes have two takeover points:

1. After the land of the first turn. The policy then plays the whole second turn, so it chooses
   whether to try the win against what the other seat shows. Half of the recipe games start
   here.
2. After the first ritual and the cost reducer (or Ral) of the second turn. The seat has already
   started, and the policy plays the rest of the turn.

An opening scripts the other seat, with the same lines under the prefix `opponent `:

```
opening: set up
opponent deck: ruby-storm
opponent seat: play
opponent hand their reducer: Ruby Medallion; Ral, Monsoon Mage
opponent fill: yes; mana_source *; pass_priority
opponent turn 2: cast_spell {their reducer} #1
```

- A game draws one of the openings that fit the other seat, each with the same chance. An
  opening with no `opponent deck` line fits every deck. An opening with no `opponent seat` line
  fits a seat on the play and a seat on the draw.
- A seat with no slot is dealt as in any game.
- An opening holds each of its `opponent deck`, `opponent seat` and `opponent fill` lines once.
- Slot names are shared by both seats. A file in which an opening and a recipe use the same
  name does not parse.
- A step of the opening after the recipe's last turn is not played.

Not every decision of a recipe game is a step, because the hands differ from game to game. At
each decision before the takeover:

1. The next step takes the decision when its seat and turn fit and it matches a candidate.
2. Otherwise the deciding seat's `fill` list is read in order, and the first entry that matches
   a candidate takes its first match. An entry matches a description it equals. An entry that
   ends in `*` matches a description that starts with the text before the `*`.
3. A decision that neither takes is an error, and so is a game turn past the next step's turn.

A game that takes over after `k` steps of the recipe stops at the first decision the next step
would take. After the last step it stops at the first decision of the Storm seat with an empty
stack.

A fetch land's search lists its choices by number, not by card name, so a step cannot name the
land to fetch. The land slots therefore hold only lands that need no search.

The committed openings:

| Opening | Fits | What the Storm seat sees at the start of its second turn |
|---|---|---|
| `quiet` | every deck, both seats | the lands the other seat played |
| `set up` | Ruby Storm on the play | two lands and a cost reducer |
| `set up graveyard` | Esper Goryo's on the play | two lands, and Atraxa in the graveyard |

The two openings that show a threat fit only a seat on the play. A seat on the draw has had one
turn when the Storm seat starts its second turn, which is too early to show a threat. It plays
`quiet` with a hand dealt as in any game. The games teach the Storm seat to try a win on its
second turn when the other seat shows a threat, and to wait when it does not.

In `set up graveyard` the other seat casts Faithful Mending on its second turn and discards two
copies of Atraxa. Goryo's Vengeance stays in its hand, and its two lands are tapped during the
Storm seat's second turn. It can return the creature from its third turn on.

`tests/actor/scenario_recipe_test.rs` deals and replays every recipe against every opening that
fits. `tests/actor/scenario_opening_test.rs` checks what each opening shows.

## What the actor records

The shard rows of a scenario game look like any other rows. The game's line in the episode log
has a `scenario` object: `name`, `kind`, `storm_seat`, `opponent_opening` for a recipe,
`takeover` (the steps played), `scripted_actions` (how many of the game's `actions` were
scripted) and `last_turn_spells` (the spells the Storm seat cast on the scenario's last turn).
The actor counts the games in the `LineScenarioGames` and `RecipeScenarioGames` metrics.
