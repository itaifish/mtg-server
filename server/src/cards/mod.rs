mod basics;
mod boros_energy;
mod builders;
mod creatures;
mod deck_affinity;
mod deck_allosaurus;
mod deck_amulet;
mod deck_belcher;
mod deck_blink;
mod deck_boros;
mod deck_burn;
mod deck_control;
mod deck_dimir;
mod deck_domain;
mod deck_eldrazi;
mod deck_esper;
mod deck_grixis;
mod deck_living_end;
mod deck_ponza;
mod deck_prowess;
mod deck_rakdos;
mod deck_reanimator;
mod deck_storm;
mod deck_toolbox;
mod deck_tron;
mod deck_valakut;
pub(crate) mod lands;
mod lifegain;
mod registry;
mod spells;
mod starter;
pub(crate) mod tokens;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_ability_descriptions;
#[cfg(test)]
mod tests_affinity_artifacts;
#[cfg(test)]
mod tests_affinity_creatures;
#[cfg(test)]
mod tests_affinity_equipment;
#[cfg(test)]
mod tests_affinity_lands;
#[cfg(test)]
mod tests_affinity_oracle;
#[cfg(test)]
mod tests_affinity_salvage_titan;
#[cfg(test)]
mod tests_affinity_spells;
#[cfg(test)]
mod tests_affinity_support;
#[cfg(test)]
mod tests_allosaurus_creatures;
#[cfg(test)]
mod tests_allosaurus_face_down_view;
#[cfg(test)]
mod tests_allosaurus_oracle;
#[cfg(test)]
mod tests_allosaurus_sideboard;
#[cfg(test)]
mod tests_allosaurus_spells;
#[cfg(test)]
mod tests_allosaurus_support;
#[cfg(test)]
mod tests_allosaurus_veil;
#[cfg(test)]
mod tests_amulet_creatures;
#[cfg(test)]
mod tests_amulet_lands;
#[cfg(test)]
mod tests_amulet_oracle;
#[cfg(test)]
mod tests_amulet_permanents;
#[cfg(test)]
mod tests_amulet_spells;
#[cfg(test)]
mod tests_audit_flute;
#[cfg(test)]
mod tests_audit_interactions;
#[cfg(test)]
mod tests_audit_interactions_lock_pieces;
#[cfg(test)]
mod tests_audit_interactions_support;
#[cfg(test)]
mod tests_audit_interactions_zones;
#[cfg(test)]
mod tests_audit_kirk;
#[cfg(test)]
mod tests_audit_split_card;
#[cfg(test)]
mod tests_audit_sundering_titan;
#[cfg(test)]
mod tests_aura_legality;
#[cfg(test)]
mod tests_belcher_artifacts;
#[cfg(test)]
mod tests_belcher_creatures;
#[cfg(test)]
mod tests_belcher_gaps;
#[cfg(test)]
mod tests_belcher_oracle;
#[cfg(test)]
mod tests_belcher_spells;
#[cfg(test)]
mod tests_belcher_support;
#[cfg(test)]
mod tests_belcher_tameshi_last_known;
#[cfg(test)]
mod tests_bestow_listed;
#[cfg(test)]
mod tests_blink_creatures;
#[cfg(test)]
mod tests_blink_flicker;
#[cfg(test)]
mod tests_blink_oracle;
#[cfg(test)]
mod tests_blink_support;
#[cfg(test)]
mod tests_boros_vs_tron_game;
#[cfg(test)]
mod tests_builders;
#[cfg(test)]
mod tests_burn_creatures;
#[cfg(test)]
mod tests_burn_oracle;
#[cfg(test)]
mod tests_burn_palm_identity;
#[cfg(test)]
mod tests_burn_palm_order;
#[cfg(test)]
mod tests_burn_palm_sources;
#[cfg(test)]
mod tests_burn_permanents;
#[cfg(test)]
mod tests_burn_resolution_relation;
#[cfg(test)]
mod tests_burn_sideboard;
#[cfg(test)]
mod tests_burn_spectacle;
#[cfg(test)]
mod tests_burn_spectacle_stored;
#[cfg(test)]
mod tests_burn_spells;
#[cfg(test)]
mod tests_burn_support;
#[cfg(test)]
mod tests_burn_target_relation;
#[cfg(test)]
mod tests_burn_three_players;
#[cfg(test)]
mod tests_card_json;
#[cfg(test)]
mod tests_cascade_mana_value;
#[cfg(test)]
mod tests_completeness;
#[cfg(test)]
mod tests_control_interactions;
#[cfg(test)]
mod tests_control_lands;
#[cfg(test)]
mod tests_control_oracle;
#[cfg(test)]
mod tests_control_permanents;
#[cfg(test)]
mod tests_control_planeswalkers;
#[cfg(test)]
mod tests_control_spells;
#[cfg(test)]
mod tests_control_support;
#[cfg(test)]
mod tests_creatures;
#[cfg(test)]
mod tests_creatures_eldrazi;
#[cfg(test)]
mod tests_deck_boros;
#[cfg(test)]
mod tests_deck_boros_spells;
#[cfg(test)]
mod tests_deck_tron;
#[cfg(test)]
mod tests_deck_tron_game;
#[cfg(test)]
mod tests_deck_tron_hate;
#[cfg(test)]
mod tests_deck_tron_rules;
#[cfg(test)]
mod tests_decklist_affinity;
#[cfg(test)]
mod tests_decklist_allosaurus;
#[cfg(test)]
mod tests_decklist_amulet;
#[cfg(test)]
mod tests_decklist_belcher;
#[cfg(test)]
mod tests_decklist_blink;
#[cfg(test)]
mod tests_decklist_burn;
#[cfg(test)]
mod tests_decklist_control;
#[cfg(test)]
mod tests_decklist_dimir;
#[cfg(test)]
mod tests_decklist_domain;
#[cfg(test)]
mod tests_decklist_eldrazi;
#[cfg(test)]
mod tests_decklist_esper;
#[cfg(test)]
mod tests_decklist_goryos;
#[cfg(test)]
mod tests_decklist_grixis;
#[cfg(test)]
mod tests_decklist_living_end;
#[cfg(test)]
mod tests_decklist_ponza;
#[cfg(test)]
mod tests_decklist_prowess;
#[cfg(test)]
mod tests_decklist_rakdos;
#[cfg(test)]
mod tests_decklist_reanimator;
#[cfg(test)]
mod tests_decklist_storm;
#[cfg(test)]
mod tests_decklist_toolbox;
#[cfg(test)]
mod tests_decklist_valakut;
#[cfg(test)]
pub(crate) mod tests_decklists;
#[cfg(test)]
mod tests_dimir_creatures;
#[cfg(test)]
mod tests_dimir_lands;
#[cfg(test)]
mod tests_dimir_oracle;
#[cfg(test)]
mod tests_dimir_spells;
#[cfg(test)]
mod tests_domain_binding;
#[cfg(test)]
mod tests_domain_creatures;
#[cfg(test)]
mod tests_domain_guildpact;
#[cfg(test)]
mod tests_domain_lands;
#[cfg(test)]
mod tests_domain_oracle;
#[cfg(test)]
mod tests_domain_spells;
#[cfg(test)]
mod tests_domain_value;
#[cfg(test)]
mod tests_eldrazi_creatures;
#[cfg(test)]
mod tests_eldrazi_lands;
#[cfg(test)]
mod tests_eldrazi_oracle;
#[cfg(test)]
mod tests_eldrazi_spells;
#[cfg(test)]
mod tests_eldrazi_support;
#[cfg(test)]
mod tests_esper_bestow_target;
#[cfg(test)]
mod tests_esper_counters;
#[cfg(test)]
mod tests_esper_ketramose;
#[cfg(test)]
mod tests_esper_lands;
#[cfg(test)]
mod tests_esper_oracle;
#[cfg(test)]
mod tests_esper_support;
#[cfg(test)]
mod tests_flute_as_enters;
#[cfg(test)]
mod tests_food_token;
#[cfg(test)]
mod tests_force_of_vigor_targets;
#[cfg(test)]
mod tests_goryos_combo;
#[cfg(test)]
mod tests_goryos_creatures;
#[cfg(test)]
mod tests_goryos_lands;
#[cfg(test)]
mod tests_goryos_oracle;
#[cfg(test)]
mod tests_goryos_spells;
#[cfg(test)]
mod tests_goryos_support;
#[cfg(test)]
mod tests_greedy_player;
#[cfg(test)]
mod tests_grixis_creatures;
#[cfg(test)]
mod tests_grixis_entry_choice;
#[cfg(test)]
mod tests_grixis_lands;
#[cfg(test)]
mod tests_grixis_oracle;
#[cfg(test)]
mod tests_grixis_same_name_choice;
#[cfg(test)]
mod tests_grixis_spells;
#[cfg(test)]
mod tests_grixis_support;
#[cfg(test)]
mod tests_karn_wish_exile;
#[cfg(test)]
mod tests_land_mana;
#[cfg(test)]
mod tests_listed_targets;
#[cfg(test)]
mod tests_living_end_cascade;
#[cfg(test)]
mod tests_living_end_creatures;
#[cfg(test)]
mod tests_living_end_evoke;
#[cfg(test)]
mod tests_living_end_lands;
#[cfg(test)]
mod tests_living_end_oracle;
#[cfg(test)]
mod tests_living_end_simultaneous;
#[cfg(test)]
mod tests_living_end_support;
#[cfg(test)]
mod tests_living_end_suspend;
#[cfg(test)]
mod tests_may_prompts;
#[cfg(test)]
mod tests_modal_land_in_hand;
#[cfg(test)]
mod tests_ninjutsu_from_hand;
#[cfg(test)]
mod tests_ninjutsu_replacement;
#[cfg(test)]
mod tests_ponza_emperion;
#[cfg(test)]
mod tests_ponza_lands;
#[cfg(test)]
mod tests_ponza_oracle;
#[cfg(test)]
mod tests_ponza_q;
#[cfg(test)]
mod tests_ponza_sideboard;
#[cfg(test)]
mod tests_ponza_spells;
#[cfg(test)]
mod tests_ponza_support;
#[cfg(test)]
mod tests_prompt_wording;
#[cfg(test)]
mod tests_prowess_creatures;
#[cfg(test)]
mod tests_prowess_cutter;
#[cfg(test)]
mod tests_prowess_oracle;
#[cfg(test)]
mod tests_prowess_spells;
#[cfg(test)]
mod tests_rakdos_cycling;
#[cfg(test)]
mod tests_rakdos_delirium;
#[cfg(test)]
mod tests_rakdos_hate;
#[cfg(test)]
mod tests_rakdos_kaito;
#[cfg(test)]
mod tests_rakdos_lands;
#[cfg(test)]
mod tests_rakdos_liliana;
#[cfg(test)]
mod tests_rakdos_ob_nixilis;
#[cfg(test)]
mod tests_rakdos_oracle;
#[cfg(test)]
mod tests_rakdos_phoenix;
#[cfg(test)]
mod tests_rakdos_spells;
#[cfg(test)]
mod tests_rakdos_support;
#[cfg(test)]
mod tests_reanimator_card_stats;
#[cfg(test)]
mod tests_reanimator_creatures;
#[cfg(test)]
mod tests_reanimator_goryos_timing;
#[cfg(test)]
mod tests_reanimator_lands;
#[cfg(test)]
mod tests_reanimator_oracle;
#[cfg(test)]
mod tests_reanimator_spells;
#[cfg(test)]
mod tests_reanimator_spider_copy;
#[cfg(test)]
mod tests_reanimator_theorist;
#[cfg(test)]
mod tests_sacrifice_events;
#[cfg(test)]
mod tests_sacrifice_self_abilities;
#[cfg(test)]
mod tests_solitude_trigger_order;
#[cfg(test)]
mod tests_spells;
#[cfg(test)]
mod tests_spells_eldrazi;
#[cfg(test)]
mod tests_spells_hate;
#[cfg(test)]
mod tests_split_card_halves;
#[cfg(test)]
mod tests_storm;
#[cfg(test)]
mod tests_storm_complete;
#[cfg(test)]
mod tests_storm_engine;
#[cfg(test)]
mod tests_storm_oracle;
#[cfg(test)]
mod tests_storm_review10;
#[cfg(test)]
mod tests_sundering_titan_choices;
#[cfg(test)]
mod tests_support;
#[cfg(test)]
mod tests_tokens_enter_together;
#[cfg(test)]
mod tests_toolbox_chord;
#[cfg(test)]
mod tests_toolbox_creatures;
#[cfg(test)]
mod tests_toolbox_dewdrop_targets;
#[cfg(test)]
mod tests_toolbox_grist;
#[cfg(test)]
mod tests_toolbox_halfling;
#[cfg(test)]
mod tests_toolbox_lands;
#[cfg(test)]
mod tests_toolbox_oracle;
#[cfg(test)]
mod tests_toolbox_ring;
#[cfg(test)]
mod tests_toolbox_ritual;
#[cfg(test)]
mod tests_toolbox_ritual_put;
#[cfg(test)]
mod tests_toolbox_ritual_stored_step;
#[cfg(test)]
mod tests_toolbox_sideboard;
#[cfg(test)]
mod tests_toolbox_support;
#[cfg(test)]
mod tests_toolbox_yawgmoth;
#[cfg(test)]
mod tests_valakut_creatures;
#[cfg(test)]
mod tests_valakut_lands;
#[cfg(test)]
mod tests_valakut_oracle;
#[cfg(test)]
mod tests_valakut_other_mountains;
#[cfg(test)]
mod tests_valakut_retrace;
#[cfg(test)]
mod tests_valakut_retrace_printed_cost;
#[cfg(test)]
mod tests_valakut_retrace_way_prompt;
#[cfg(test)]
mod tests_valakut_sideboard;
#[cfg(test)]
mod tests_valakut_spells;
#[cfg(test)]
mod tests_valakut_support;
#[cfg(test)]
mod tests_wistfulness_order;

pub use registry::{all_card_names, card_by_name, card_by_oracle_id};
pub(crate) use registry::{registry_cards, RetiredName, Retirement, RETIRED};
#[cfg(test)]
mod tests_burn_palm_apnap;
#[cfg(test)]
mod tests_burn_palm_referred;
#[cfg(test)]
mod tests_burn_spectacle_exile;
#[cfg(test)]
mod tests_combat_with_no_attackers;
#[cfg(test)]
mod tests_event_log_actions;
#[cfg(test)]
mod tests_event_log_exile_from_hand;
#[cfg(test)]
mod tests_event_log_playtest;
#[cfg(test)]
mod tests_event_log_playtest8;
#[cfg(test)]
mod tests_land_face_decision_source;
#[cfg(test)]
mod tests_lotus_bloom_suspend_view;
#[cfg(test)]
mod tests_manamorphose_prompts;
#[cfg(test)]
mod tests_offspring_before_payment;
#[cfg(test)]
mod tests_offspring_unpayable;
#[cfg(test)]
mod tests_offspring_with_lotus_bloom;
#[cfg(test)]
mod tests_optional_cost_log;
#[cfg(test)]
mod tests_pact_zero_mana_cost;
#[cfg(test)]
mod tests_player_loss_zones;
#[cfg(test)]
mod tests_printed_mana_costs;
#[cfg(test)]
mod tests_rakdos_thoughtseize_reveal;
#[cfg(test)]
mod tests_rift_bolt_suspend_label;
#[cfg(test)]
mod tests_shoal_exiled_mana_value;
#[cfg(test)]
mod tests_shoal_mana_value_on_stack;
#[cfg(test)]
mod tests_shoal_prelate;
#[cfg(test)]
mod tests_talent_may_question;
#[cfg(test)]
mod tests_zone_change_counters;
