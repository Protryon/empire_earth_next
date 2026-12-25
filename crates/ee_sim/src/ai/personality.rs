//! The computer player's personality and its switches (were EECPTrace.cpp's, the AI Thread cluster's round 8; the
//! trace's two flags too since player/tech round 7, when EECPTrace.cpp went):
//! the player's personality (aipersonalities.yaml, or EE_AI_PERSONALITY's, TEST ONLY), the rules' switches with
//! their EE_AI_EXP experiments (TEST ONLY) on or off, the difficulty's cheats narrowed by EE_AI_CHEATS, and the
//! first read of the configured trace flag during computer-player startup.
//!
//! Each lookup uses the simulation data installed for the AI session.
//! Personality names are resolved lazily once the rules have been installed.

#[cfg(not(test))]
use std::ffi::CString;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

use crate::ids::PlayerId;
use ee_data::generated::rules_gen::{AIPersonalityRule, AIPersonalityRules};

use super::switches::{self, AiCheats};

#[derive(Debug, Default)]
pub(super) struct TraceFlags {
    environment: OnceLock<bool>,
    game_log: AtomicBool,
}

impl TraceFlags {
    fn initialize(&self, read: impl FnOnce() -> bool) {
        self.environment.get_or_init(read);
    }

    fn hashes(&self) -> bool {
        self.environment.get().copied().unwrap_or(false)
    }

    fn decisions(&self) -> bool {
        self.hashes() || self.game_log.load(Ordering::Relaxed)
    }
}

/// Read the trace option with the computer player's initial personality
/// settings. Earlier probes during player setup must leave it unset.
#[cfg(not(test))]
pub(crate) fn initialize_trace(session: &super::Session) {
    session.trace.initialize(|| session.inputs().trace);
}

#[cfg(not(test))]
pub(crate) fn trace_on(session: &super::Session) -> bool {
    session.trace.decisions()
}

#[cfg(not(test))]
pub(super) fn trace_hash_on(session: &super::Session) -> bool {
    session.trace.hashes()
}

#[cfg(not(test))]
pub(super) fn set_trace_on(session: &super::Session) {
    session.trace.game_log.store(true, Ordering::Relaxed);
}

/// A personality's position in the rules (-1: none): EE_AI_PERSONALITY's names.
fn find(rules: &AIPersonalityRules, name: &str) -> i32 {
    rules.personalities.iter().position(|p| p.id == name.as_bytes()).map_or(-1, |k| k as i32)
}

/// Bind the session's configured overrides and a consistent rules snapshot for a decision.
pub struct Settings<'a> {
    switches: &'a switches::Switches,
    data: std::sync::Arc<ee_data::tables::SimulationData>,
}

/// Configuration warnings can be reported after a controller edit releases the World.
#[derive(Default)]
pub(crate) struct Warnings(Vec<String>);

impl Warnings {
    pub(crate) fn report(self) {
        #[cfg(not(test))]
        for warning in self.0 {
            super::next_game::debug_out(&CString::new(warning).unwrap_or_default());
        }
    }
}

impl super::Session {
    /// Resolve configured names once after database startup. Emit warnings only after initialization.
    pub(crate) fn switches_for(&self, data: std::sync::Arc<ee_data::tables::SimulationData>) -> Settings<'_> {
        let mut warnings = Warnings::default();
        let settings = self.resolve_switches(data, &mut warnings);
        warnings.report();
        settings
    }

    pub(crate) fn resolve_switches(
        &self,
        data: std::sync::Arc<ee_data::tables::SimulationData>,
        warnings: &mut Warnings,
    ) -> Settings<'_> {
        let switches = self.switches.get_or_init(|| {
            let inputs = self.inputs();
            switches::parse(
                inputs.personalities.as_deref(),
                inputs.demand.as_deref(),
                inputs.cheats.as_deref(),
                inputs.experiments.as_deref(),
                &mut |name| find(&data.rules.ai_personalities, name),
                &mut |line| warnings.0.push(line),
            )
        });
        Settings { switches, data }
    }
}

/// `EEAIPersonalityRules::ForPlayer`: the assignment's personality for a player (number n takes `assign[(n - 1) %
/// size]`; the first for a bad position; "balanced"'s defaults without any).
pub fn for_player(rules: &AIPersonalityRules, id: PlayerId) -> AIPersonalityRule {
    assigned_position(rules, id).map_or_else(balanced, |k| rules.personalities[k].clone())
}

fn balanced() -> AIPersonalityRule {
    AIPersonalityRule { id: b"balanced".to_vec(), ..AIPersonalityRule::default() }
}

fn assigned_position(rules: &AIPersonalityRules, id: PlayerId) -> Option<usize> {
    if rules.personalities.is_empty() {
        return None;
    }
    let Some(&k) = switches::pick(&rules.assign, id) else { return Some(0) };
    let k = k as usize;
    Some(if k < rules.personalities.len() { k } else { 0 })
}

/// `kEECPClaimRange` (the strategy's claim range is the Lua verbs', data/ai/lib/verbs.lua)
pub const CLAIM_RANGE: i32 = 25;

impl switches::Switches {
    /// The position of the player's personality in `rules` (None: the "balanced" defaults of no list).
    fn position(&self, rules: &AIPersonalityRules, id: PlayerId) -> Option<usize> {
        let k = switches::pick(&self.personalities, id).copied().unwrap_or(-1);
        if k >= 0 && (k as usize) < rules.personalities.len() {
            return Some(k as usize);
        }
        assigned_position(rules, id)
    }
}

impl<'a> Settings<'a> {
    pub fn experiment_names(&self, id: PlayerId) -> &'a std::ffi::CStr {
        self.switches.experiment_names(id)
    }

    /// `EECPPersonality`: the player's personality.
    pub fn rule(&self, id: PlayerId) -> AIPersonalityRule {
        let rules = &self.data.rules.ai_personalities;
        match self.switches.position(rules, id) {
            Some(k) => rules.personalities[k].clone(),
            None => balanced(),
        }
    }

    /// `EECPExperiment`
    pub fn experiment(&self, id: PlayerId, name: &str) -> bool {
        switches::experiment(self.switches, id, name)
    }

    /// on when `on` names an experiment, else the rule unless `off` does
    fn rule_on(&self, id: PlayerId, rule: bool, on: &str, off: &str) -> bool {
        if self.experiment(id, on) {
            return true;
        }
        rule && !self.experiment(id, off)
    }

    /// military.militia; TEST ONLY: EE_AI_EXP nomilitia
    pub fn militia_on(&self, id: PlayerId) -> bool {
        self.rule(id).militia && !self.experiment(id, "nomilitia")
    }
    /// economy.coast_fishing; nofish
    pub fn coast_fishing_on(&self, id: PlayerId) -> bool {
        self.rule(id).coast_fishing && !self.experiment(id, "nofish")
    }
    /// military.militia_towers; nomtower
    pub fn militia_towers_on(&self, id: PlayerId) -> bool {
        self.rule(id).militia_towers && !self.experiment(id, "nomtower")
    }
    /// military.prehistoric_army (0: none); prearmy4 (the owner's "maybe 4 clubmen before stone"), noprearmy
    pub fn prehistoric_army(&self, id: PlayerId) -> i32 {
        if self.experiment(id, "prearmy4") {
            return 4;
        }
        if self.experiment(id, "noprearmy") {
            0
        } else {
            self.rule(id).prehistoric_army
        }
    }
    /// economy.forage_patches; foodeco, nofoodeco
    pub fn forage_patches_on(&self, id: PlayerId) -> bool {
        self.rule_on(id, self.rule(id).forage_patches, "foodeco", "nofoodeco")
    }
    /// economy.claim_needed; goldfix, nogoldfix
    pub fn claim_needed_on(&self, id: PlayerId) -> bool {
        self.rule_on(id, self.rule(id).claim_needed, "goldfix", "nogoldfix")
    }
    /// military.naval_flee; navalflee, nonavalflee
    pub fn naval_flee_on(&self, id: PlayerId) -> bool {
        self.rule_on(id, self.rule(id).naval_flee, "navalflee", "nonavalflee")
    }
    /// economy.early_town_centers (0: the original's timers); noupgrade, nonoupgrade
    pub fn early_town_centers(&self, id: PlayerId) -> i32 {
        if self.experiment(id, "noupgrade") {
            return 2;
        }
        if self.experiment(id, "nonoupgrade") {
            0
        } else {
            self.rule(id).early_town_centers
        }
    }
    /// economy.early_trainers (0: no cap); fewbarracks, manybarracks
    pub fn early_trainers(&self, id: PlayerId) -> i32 {
        if self.experiment(id, "fewbarracks") {
            return 2;
        }
        if self.experiment(id, "manybarracks") {
            0
        } else {
            self.rule(id).early_trainers
        }
    }
    /// economy.patch_expand; patchexpand, nopatchexpand
    pub fn patch_expand_on(&self, id: PlayerId) -> bool {
        self.rule_on(id, self.rule(id).patch_expand, "patchexpand", "nopatchexpand")
    }
    /// epoch_pressure.safe_bonus; safedash, nosafedash
    pub fn safe_bonus(&self, id: PlayerId) -> f32 {
        if self.experiment(id, "safedash") {
            return 0.25;
        }
        if self.experiment(id, "nosafedash") {
            0.0
        } else {
            self.rule(id).safe_bonus
        }
    }
    /// not military.stone_attacks; stonepeace, nostonepeace
    pub fn stone_peace_on(&self, id: PlayerId) -> bool {
        self.rule_on(id, !self.rule(id).stone_attacks, "stonepeace", "nostonepeace")
    }
    /// not military.prehistoric_attacks; prepeace, noprepeace
    pub fn prehistoric_peace_on(&self, id: PlayerId) -> bool {
        self.rule_on(id, !self.rule(id).prehistoric_attacks, "prepeace", "noprepeace")
    }
    /// economy.forage_patches with the claim range; oldpatches keeps forage_patches without it
    pub fn claim_range_on(&self, id: PlayerId) -> bool {
        self.forage_patches_on(id) && !self.experiment(id, "oldpatches")
    }
    /// epoch_pressure.stone_span in minutes (0: the timer); stone22, stone30, nostone
    pub fn stone_span(&self, id: PlayerId) -> f32 {
        if self.experiment(id, "stone22") {
            return 22.0;
        }
        if self.experiment(id, "stone30") {
            return 30.0;
        }
        if self.experiment(id, "nostone") {
            0.0
        } else {
            self.rule(id).stone_span
        }
    }
    /// economy.demand_split; TEST ONLY: EE_AI_DEMAND overrides it
    pub fn demand_split_on(&self, id: PlayerId) -> bool {
        let demand = switches::pick(&self.switches.demand, id).copied();
        demand.unwrap_or_else(|| self.rule(id).demand_split)
    }

    /// `EECPCheats`: the game's difficulty's cheats (gameoptions.yaml ai_cheats) narrowed by EE_AI_CHEATS (the
    /// player's set; nature's is player 1's).
    pub fn cheats(&self, id: PlayerId, difficulty: u32) -> AiCheats {
        let allowed = switches::pick(&self.switches.cheats, id).copied().unwrap_or(AiCheats::ALL);
        let list = &self.data.rules.game_options.difficulties;
        list.get(difficulty as usize).map_or(AiCheats::NONE, |d| AiCheats::from_bits(d.ai_cheats)).within(allowed)
    }

    /// `EECPCheatOn`: whether that cheat stays on
    pub fn cheat_on(&self, id: PlayerId, difficulty: u32, cheat: AiCheats) -> bool {
        self.cheats(id, difficulty).has(cheat)
    }

    /// `EECPCheatNames`: the cheats that are on ("cost,reveal,..." or "none")
    pub fn cheat_names(&self, id: PlayerId, difficulty: u32) -> String {
        self.cheats(id, difficulty).names()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probes_before_player_init_do_not_cache_a_disabled_trace() {
        let flags = TraceFlags::default();
        assert!(!flags.decisions());
        assert!(!flags.hashes());
        flags.initialize(|| true);
        flags.initialize(|| panic!("second player must reuse session switches"));
        assert!(flags.hashes() && flags.decisions());
    }

    #[test]
    fn logging_enables_decisions_without_sim_hashes() {
        let session = crate::ai::Session::default();
        let flags = &session.trace;
        flags.game_log.store(true, Ordering::Relaxed);
        flags.initialize(|| false);
        assert!(flags.decisions());
        assert!(!flags.hashes());
        let second = TraceFlags::default();
        assert!(!second.decisions());
        second.initialize(|| true);
        assert!(second.hashes() && second.decisions());
    }

    fn seat(number: u8) -> PlayerId {
        PlayerId::new(number).unwrap()
    }

    fn rules(n: usize, assign: Vec<i32>) -> AIPersonalityRules {
        AIPersonalityRules {
            personalities: (0..n)
                .map(|k| AIPersonalityRule { id: format!("p{k}").into_bytes(), ..AIPersonalityRule::default() })
                .collect(),
            assign,
        }
    }

    #[test]
    fn players_take_the_assignment_in_turn() {
        let r = rules(3, vec![2, 0]);
        let settings = switches::Switches::default();
        assert_eq!(for_player(&r, seat(1)).id, b"p2");
        assert_eq!(for_player(&r, seat(2)).id, b"p0");
        assert_eq!(for_player(&r, seat(3)).id, b"p2");
        // player 0 takes the first entry; a bad position the first personality
        assert_eq!(for_player(&r, seat(0)).id, b"p2");
        assert_eq!(for_player(&rules(2, vec![5]), seat(4)).id, b"p0");
        assert_eq!(for_player(&rules(2, vec![]), seat(4)).id, b"p0");
        assert_eq!(for_player(&rules(0, vec![]), seat(4)).id, b"balanced");
        assert_eq!(settings.position(&r, seat(2)), Some(0));
        assert_eq!(settings.position(&rules(0, vec![]), seat(2)), None);
    }

    #[test]
    fn names_find_their_position() {
        let r = rules(3, vec![0]);
        assert_eq!(find(&r, "p1"), 1);
        assert_eq!(find(&r, "nope"), -1);
    }

    #[test]
    fn controller_warnings_are_owned_and_emitted_only_on_first_resolution() {
        let session = crate::ai::Session::default();
        session.configure(crate::ai::Inputs { personalities: Some("missing0,missing1".into()), ..Default::default() });
        let mut warnings = Warnings::default();
        session.resolve_switches(Default::default(), &mut warnings);
        session.resolve_switches(Default::default(), &mut warnings);
        assert_eq!(warnings.0.len(), 2);
        assert!(warnings.0[0].contains("missing0"));
        assert!(warnings.0[1].contains("missing1"));
    }

    #[test]
    fn the_switches_follow_the_default_rules_without_experiments() {
        let session = crate::ai::Session::default();
        let settings = session.switches_for(Default::default());
        let p = settings.rule(seat(2));
        assert_eq!(settings.militia_on(seat(2)), p.militia);
        assert_eq!(settings.stone_peace_on(seat(2)), !p.stone_attacks);
        assert_eq!(settings.prehistoric_peace_on(seat(2)), !p.prehistoric_attacks);
        assert_eq!(settings.claim_range_on(seat(2)), settings.forage_patches_on(seat(2)));
        assert_eq!(settings.stone_span(seat(2)), p.stone_span);
        assert_eq!(settings.early_trainers(seat(2)), p.early_trainers);
        assert!(!settings.experiment(seat(2), "nomilitia"));
        assert_eq!(settings.cheats(seat(2), u32::MAX), AiCheats::NONE);
        assert_eq!(settings.cheat_names(seat(2), u32::MAX), "none");
    }

    #[test]
    fn personality_names_and_difficulty_masks_are_resolved_in_their_world() {
        use ee_data::generated::rules_gen::DifficultyRule;
        let make = |name: &str, cheats| {
            let mut data = ee_data::tables::SimulationData::default();
            data.rules.ai_personalities = rules(2, vec![0]);
            data.rules.ai_personalities.personalities[1].id = name.as_bytes().to_vec();
            data.rules.game_options.difficulties = vec![DifficultyRule { ai_cheats: cheats, ..Default::default() }];
            let mut world = crate::World::new();
            world.install_data(data.into());
            world.ai_session().configure(crate::ai::Inputs { personalities: Some(name.into()), ..Default::default() });
            world
        };
        let first = make("first", 1);
        let other = make("other", 4);
        let a = first.ai_session().switches_for(first.data().clone());
        let b = other.ai_session().switches_for(other.data().clone());
        assert_eq!(a.rule(seat(1)).id, b"first");
        assert_eq!(b.rule(seat(1)).id, b"other");
        assert_eq!(a.cheats(seat(1), 0), AiCheats::COST);
        assert_eq!(b.cheats(seat(1), 0), AiCheats::EPOCHS);
    }

    #[test]
    fn override_lists_are_local_to_the_player_session() {
        let configured = crate::ai::Session::default();
        configured.configure(crate::ai::Inputs {
            demand: Some("0/1".into()),
            experiments: Some("stone22/nomilitia+stone30".into()),
            cheats: Some("none/all".into()),
            ..Default::default()
        });
        let local = configured.switches_for(Default::default());
        assert!(!local.demand_split_on(seat(1)));
        assert!(local.demand_split_on(seat(2)));
        assert_eq!(local.stone_span(seat(1)), 22.0);
        assert_eq!(local.stone_span(seat(2)), 30.0);
        assert_eq!(local.experiment_names(seat(4)), c",nomilitia,stone30,");
        assert_eq!(local.switches.cheats, [AiCheats::NONE, AiCheats::ALL]);
        let other = crate::ai::Session::default();
        assert_eq!(other.switches_for(Default::default()).switches, &switches::Switches::default());
    }
}
