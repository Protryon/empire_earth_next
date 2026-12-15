//! The renderer and simulation both use the current world's CPU minimap.

pub use ee_sim::app::minimap_state::EeRtsMiniMapFields;

#[cfg(not(test))]
pub(crate) fn install() {
    crate::sim_world::shared().minimap.install();
}

pub(crate) fn remove() {
    crate::sim_world::shared().minimap.remove();
}

pub(crate) fn installed() -> bool {
    crate::sim_world::shared().minimap.installed()
}

pub(crate) fn with_map_mut<R>(visit: impl FnOnce(&mut EeRtsMiniMapFields) -> R) -> Option<R> {
    crate::sim_world::shared().minimap.visit(visit)
}
pub(crate) fn with_map<R>(read: impl FnOnce(&EeRtsMiniMapFields) -> R) -> Option<R> {
    with_map_mut(|map| read(map))
}
