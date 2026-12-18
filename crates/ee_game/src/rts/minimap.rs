//! The renderer and simulation both use the current world's CPU minimap.

pub use ee_sim::app::minimap_state::EeRtsMiniMapFields;

#[cfg(not(test))]
pub(crate) fn install(minimap: &ee_sim::app::minimap_state::MiniMap) {
    minimap.install();
}

pub(crate) fn remove(minimap: &ee_sim::app::minimap_state::MiniMap) {
    minimap.remove();
}

pub(crate) fn installed() -> bool {
    crate::sim_world::shared().minimap.installed()
}

pub(crate) fn with_map_mut<R>(visit: impl FnOnce(&mut EeRtsMiniMapFields) -> R) -> Option<R> {
    let map = crate::sim_world::shared().minimap.clone();
    map.visit(visit)
}

pub(crate) fn with_map<R>(read: impl FnOnce(&EeRtsMiniMapFields) -> R) -> Option<R> {
    with_map_mut(|map| read(map))
}

#[test]
fn map_callbacks_keep_the_installed_layers_without_pinning_the_session() {
    let shared = crate::sim_world::shared();
    shared.minimap.install();
    let owners = std::sync::Arc::strong_count(&shared);
    with_map_mut(|old| {
        assert_eq!(std::sync::Arc::strong_count(&shared), owners);
        old.layers.width = 19;
        shared.minimap.install();
        with_map_mut(|new| new.layers.width = 42).unwrap();
        assert_eq!(old.layers.width, 19);
    })
    .unwrap();
    assert_eq!(with_map(|map| map.layers.width), Some(42));
    shared.minimap.remove();
}
