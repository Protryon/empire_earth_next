use ee_sim::world::game_hooks::WorldStore;
pub fn install(store: &WorldStore, changed: bool) {
    use ee_sim::app::storm::{StormContinent, StormSector, StormTerrain};
    use ee_sim::astar::continent_grid::TilePoint;
    let links: Vec<_> = (2u16..=145).map(|next| [next]).collect();
    let sectors: Vec<_> = links
        .iter()
        .enumerate()
        .map(|(index, next)| {
            let point = [(index / 12) as i32, (index % 12) as i32];
            StormSector {
                center: point,
                location: point,
                kind: if changed && index == 12 { 2 } else { 1 },
                neighbors: if index == 143 { &[] } else { next },
            }
        })
        .collect();
    let input = StormTerrain {
        continents: &[StormContinent { category: 1, tiles: &[TilePoint { x: 11, y: 11 }] }],
        sectors: &sectors,
        grid: &(1..=144).collect::<Vec<_>>(),
    };
    store.update(|world| input.install(world)).unwrap();
}

pub fn advance(store: &WorldStore) {
    use ee_sim::astar::pm::{PathPhase, PathUpdate};
    let mut paths = PathUpdate::begin(store).unwrap();
    while let Some(phase) = paths.run() {
        let PathPhase::Read(schedule) = phase else {
            panic!("an isolated graph cannot repair sectors or strand units")
        };
        store.inspect(|world| schedule.prepare(world));
    }
}
