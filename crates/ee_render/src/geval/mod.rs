//! The Graphics Engine's value types the renderer still keeps: the vertex colour packing (`vertarr.rs`) and `GEViewport`
//! (`ee_sim::geom::viewport`, re-exported under its old path). The value types' file codecs are `ee_data`'s
//! (`value_codecs`), the field stream `ee_base`'s (`fs::field_io`).

pub mod vertarr;
pub use ee_sim::geom::viewport;
