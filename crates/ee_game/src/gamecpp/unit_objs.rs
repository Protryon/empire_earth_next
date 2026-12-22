//! Unit object invariants.

#[cfg(test)]
mod tests {
    use ee_sim::world::unit::Unit;

    #[test]
    fn unit_object_invariants() {
        let simple = Unit::new(false);
        assert_eq!(simple.reference_count, 1);
        assert!(!simple.is_complex_alloc());
        let complex = Unit::new(true);
        assert!(complex.is_complex_alloc());
        assert_eq!(complex.physical_model.scale, 1.0);
    }
}
