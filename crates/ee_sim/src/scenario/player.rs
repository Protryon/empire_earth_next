//! Resolve player attributes from the retained scenario view. Compound
//! writes share one edit. Resource recursion gets its own capture per item.

use crate::game_ids::ResourceType;
use crate::scenario::kinds::{AmountMode, PlayerValue};
use crate::units::player_stats::Statistic;
use crate::world::player_fields::EeUnitsPlayerSaved;

#[derive(Clone, Copy, Debug)]
pub struct SetAttribute {
    pub attribute: u32,
    pub mode: i32,
    pub amount: i32,
}

pub(super) enum Change {
    Resource(usize, i32),
    Population { bonus: i32, pending_player: u32, amount: u32 },
    Difficulty(u32),
    Variable(usize, u32),
    Tribute { index: usize, series: Statistic, delta: i32, value: u32 },
    AddTribute { received: bool, resource: ResourceType, amount: i32 },
    StatisticAdd(Statistic, i32),
    StatisticSet(Statistic, i32),
    MiningLimit(i32),
}

pub(super) enum Plan {
    Skip,
    RandomResource,
    AllResources,
    Apply(Change),
}

struct Current<'a> {
    saved: &'a EeUnitsPlayerSaved,
    id: u32,
    population: i32,
    share: i32,
    difficulty: Option<u32>,
    mining: i32,
}

impl SetAttribute {
    pub(super) fn plan(
        self,
        world: &crate::World,
        view: Option<crate::world::WorldView<'_>>,
        slot: crate::ids::PlayerId,
    ) -> Plan {
        let Some(view) = view else { return Plan::Skip };
        let Some(player) = view.in_arena(world).player(slot.index()) else { return Plan::Skip };
        self.for_player(player.player(), view.player_population_limit() as i32)
    }

    pub(super) fn for_player(self, p: &crate::world::Player, population: i32) -> Plan {
        self.decide(Current {
            saved: &p.saved,
            id: p.raw_id(),
            population,
            share: p.fields.share_bonus,
            difficulty: p.computer.as_deref().map(|cp| cp.fields.difficulty),
            mining: p.fields.mining_limit,
        })
    }

    fn decide(self, player: Current<'_>) -> Plan {
        use Change::*;
        let mode = AmountMode::of_player(self.mode);
        let exact = mode == AmountMode::Exactly;
        let amount = if mode == AmountMode::Decrease { self.amount.wrapping_neg() } else { self.amount };
        let level = |old: i32| if exact { amount } else { old.wrapping_add(amount) };
        let Some(value) = PlayerValue::from_number(self.attribute) else { return Plan::Skip };
        Plan::Apply(match value {
            PlayerValue::Random => return Plan::RandomResource,
            PlayerValue::AllResources => return Plan::AllResources,
            PlayerValue::Resource(resource) => {
                let index = resource.index();
                Resource(index, level(player.saved.resource_caps[index]))
            }
            PlayerValue::PopulationLimit => {
                let bonus = if exact { amount.wrapping_sub(player.population) } else { level(player.share) };
                Population {
                    bonus,
                    pending_player: player.id.wrapping_add(6),
                    amount: player.population.wrapping_add(bonus) as u32,
                }
            }
            PlayerValue::Difficulty => {
                let Some(old) = player.difficulty else { return Plan::Skip };
                let value = level(old as i32).min(2);
                Difficulty(if exact { value } else { value.max(0) } as u32)
            }
            PlayerValue::Variable(index) => {
                let index = index as usize;
                Variable(index, level(player.saved.scenario_variables[index] as i32) as u32)
            }
            PlayerValue::Sent(resource) | PlayerValue::Received(resource) => {
                let received = matches!(value, PlayerValue::Received(_));
                if exact {
                    // The five resources, from food on, sent and then received.
                    let index = usize::from(received) * 5 + resource.stock_index() as usize;
                    Tribute {
                        index,
                        series: if received { Statistic::TributeReceived } else { Statistic::TributeSent },
                        delta: amount.wrapping_sub(player.saved.tributes[index] as i32),
                        value: amount as u32,
                    }
                } else {
                    AddTribute { received, resource, amount }
                }
            }
            PlayerValue::Statistic(series) => {
                if exact {
                    StatisticSet(series, amount)
                } else {
                    StatisticAdd(series, amount)
                }
            }
            PlayerValue::MiningLimit => MiningLimit(level(player.mining)),
            PlayerValue::Population | PlayerValue::UnitCount => return Plan::Skip,
        })
    }
}

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use std::fmt::Write as _;

    /// The driver's stand-in world (golden_player_attribute.txt, gen_pa_driver.py): player slot 3 (none, a human,
    /// a computer at difficulty 1), the world's population limit 200, a random stream `a + seq % (b - a + 1)`.
    struct Mock {
        exists: bool,
        computer: Option<u32>,
        saved: EeUnitsPlayerSaved,
        share: i32,
        mining: i32,
        seq: u32,
        log: String,
    }

    impl Mock {
        fn new(kind: u32) -> Self {
            Mock {
                exists: kind > 0,
                computer: (kind == 2).then_some(1),
                saved: EeUnitsPlayerSaved {
                    resource_caps: std::array::from_fn(|i| 1000 + 10 * i as i32),
                    scenario_variables: std::array::from_fn(|i| 100 + i as u32),
                    tributes: std::array::from_fn(|i| 200 + i as u32),
                    ..Default::default()
                },
                share: 5,
                mining: 7,
                seq: 0,
                log: String::new(),
            }
        }
        /// The driver's dump (32-bit `%ld` / `%lu`).
        fn dump(&mut self) {
            self.log.push_str(" |");
            for r in self.saved.resource_caps {
                write!(self.log, " {}", r).unwrap();
            }
            write!(self.log, " sb={}", self.share).unwrap();
            if let Some(d) = self.computer {
                write!(self.log, " d={}", d).unwrap();
            }
            self.log.push_str(" v=");
            for v in self.saved.scenario_variables {
                write!(self.log, "{},", v).unwrap();
            }
            self.log.push_str(" t=");
            for t in self.saved.tributes {
                write!(self.log, "{},", t).unwrap();
            }
            write!(self.log, " m={}", self.mining).unwrap();
        }
    }

    impl Mock {
        fn resource(&mut self, request: SetAttribute, attribute: u32) {
            write!(self.log, " R(3,{},{},{})", attribute, request.mode, request.amount).unwrap();
            self.apply(SetAttribute { attribute, ..request });
        }

        fn apply(&mut self, request: SetAttribute) {
            if !self.exists {
                return;
            }
            let plan = request.decide(Current {
                saved: &self.saved,
                id: 3,
                population: 200,
                share: self.share,
                difficulty: self.computer,
                mining: self.mining,
            });
            let change = match plan {
                Plan::Skip => return,
                Plan::RandomResource => {
                    let v = 2 + self.seq % 5;
                    self.seq += 1;
                    write!(self.log, " Random(2,6)={v}").unwrap();
                    self.resource(request, v);
                    return;
                }
                Plan::AllResources => {
                    for attribute in 2..=6 {
                        self.resource(request, attribute);
                    }
                    return;
                }
                Plan::Apply(change) => change,
            };
            match change {
                Change::Resource(index, value) => self.saved.resource_caps[index] = value,
                Change::Population { bonus, pending_player, amount } => {
                    self.share = bonus;
                    write!(self.log, " Pending({pending_player},0,{amount})").unwrap();
                }
                Change::Difficulty(value) => self.computer = Some(value),
                Change::Variable(index, value) => self.saved.scenario_variables[index] = value,
                Change::Tribute { index, series, delta, value } => {
                    write!(self.log, " StatAdd({},{delta})", series.index()).unwrap();
                    self.saved.tributes[index] = value;
                }
                Change::AddTribute { received, resource, amount } => {
                    let direction = i32::from(received);
                    let index = (direction * 5 + resource.stock_index()) as usize;
                    self.saved.tributes[index] = self.saved.tributes[index].wrapping_add(amount as u32);
                    write!(self.log, " AddTribute({direction},{},{amount})", resource.raw()).unwrap();
                }
                Change::StatisticAdd(b, c) => write!(self.log, " StatAdd({},{c})", b.index()).unwrap(),
                Change::StatisticSet(b, c) => write!(self.log, " StatSet({},{c})", b.index()).unwrap(),
                Change::MiningLimit(value) => self.mining = value,
            }
        }
    }

    /// Every line of the original's driver (3 player kinds x 73 attributes x 4 modes x 9 amounts) again: the same
    /// calls in order and the same numbers after. Where `long` is 64 bits the amounts at the 32-bit limits wrap
    /// differently (as the C++ there): those lines are compared on Windows only.
    #[test]
    fn golden_matches_the_original_body() {
        let golden = include_str!("golden_player_attribute.txt");
        let mut n = 0;
        for line in golden.lines() {
            let (head, want) = line.split_once(':').unwrap();
            let v: Vec<i64> = head.split(' ').map(|x| x.parse().unwrap()).collect();
            let (kind, attribute, mode, amount) = (v[0] as u32, v[1] as u32, v[2] as i32, v[3]);
            if cfg!(not(windows)) && (amount == 2_147_483_647 || amount == -2_147_483_648) {
                continue;
            }
            let mut m = Mock::new(kind);
            m.apply(SetAttribute { attribute, mode, amount: amount as i32 });
            m.dump();
            assert_eq!(m.log, want, "{head}");
            n += 1;
        }
        assert!(n >= 6000, "{n}");
    }
}
