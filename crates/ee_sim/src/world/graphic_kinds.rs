//! The kinds of graphic effects by name: what the database's rows, the saves and the renderer all call them.

use super::graphic_effects::GraphicKind;

impl GraphicKind {
    pub const ICON: GraphicKind = GraphicKind(0x2);
    pub const EXHAUST_TRAIL: GraphicKind = GraphicKind(0x3);
    pub const EXPLOSION: GraphicKind = GraphicKind(0x4);
    pub const FIRE: GraphicKind = GraphicKind(0x5);
    pub const IMPACT: GraphicKind = GraphicKind(0x6);
    pub const IMPACT_BLOOD: GraphicKind = GraphicKind(0x7);
    pub const LIGHTNING: GraphicKind = GraphicKind(0x8);
    pub const MUZZLE_FLASH: GraphicKind = GraphicKind(0x9);
    pub const PLASMA_PULSE: GraphicKind = GraphicKind(0xa);
    /// a puff of a smoke plume
    pub const SMOKE_PLUME: GraphicKind = GraphicKind(0xb);
    pub const VELOCITY_PARTICLE: GraphicKind = GraphicKind(0xc);
    pub const LIGHT_GLOW: GraphicKind = GraphicKind(0xd);
    pub const FIRE_TRAIL: GraphicKind = GraphicKind(0xe);
    pub const SQUARE_ICONS: GraphicKind = GraphicKind(0xf);
    pub const CIRCULAR_ICONS: GraphicKind = GraphicKind(0x10);
    pub const SHOCKWAVE: GraphicKind = GraphicKind(0x12);
    pub const SMOKE_MUZZLE_BLAST: GraphicKind = GraphicKind(0x14);
    pub const WINTER_BREATH: GraphicKind = GraphicKind(0x16);
    pub const BLAST_WAVE: GraphicKind = GraphicKind(0x18);
    pub const EARTHQUAKE: GraphicKind = GraphicKind(0x1a);
    pub const WATER_SPLASH: GraphicKind = GraphicKind(0x1b);
    pub const DESTRUCTION_SMOKE: GraphicKind = GraphicKind(0x1e);
    pub const VOLCANO: GraphicKind = GraphicKind(0x20);
    pub const TRACERS: GraphicKind = GraphicKind(0x21);
    pub const WATER_RIPPLE: GraphicKind = GraphicKind(0x22);
    pub const DISEASE: GraphicKind = GraphicKind(0x23);
    pub const HURRICANE: GraphicKind = GraphicKind(0x24);
    pub const LINEAR_PROJECTILE: GraphicKind = GraphicKind(0x25);
    pub const SHELLS: GraphicKind = GraphicKind(0x26);
    pub const ADDITIVE_PASS: GraphicKind = GraphicKind(0x27);
    pub const NUCLEAR_EXPLOSION: GraphicKind = GraphicKind(0x28);
    pub const FARM: GraphicKind = GraphicKind(0x29);
    pub const RAIN: GraphicKind = GraphicKind(0x2a);
    pub const SMOKE_GENERATOR: GraphicKind = GraphicKind(0x2b);
    pub const DAMAGE_SMOKE: GraphicKind = GraphicKind(0x2c);
    pub const MARCHING_LINE: GraphicKind = GraphicKind(0x2d);
    /// the pooled particle
    pub const PARTICLE_2D: GraphicKind = GraphicKind(0x2e);
    pub const PULSE_WAVE: GraphicKind = GraphicKind(0x2f);
    pub const PROJECTILE_2D: GraphicKind = GraphicKind(0x30);
    pub const VORTEX: GraphicKind = GraphicKind(0x31);
    pub const DECAL: GraphicKind = GraphicKind(0x32);
    /// the citizens' beam
    pub const CITIZEN_BEAM: GraphicKind = GraphicKind(0x33);
    pub const ENERGY_WALL: GraphicKind = GraphicKind(0x34);
    pub const DAMAGE_VENT: GraphicKind = GraphicKind(0x35);
    pub const PARTICLE_3D: GraphicKind = GraphicKind(0x39);
    pub const EMITTER: GraphicKind = GraphicKind(0x3a);
    /// three linked effects made at once; never saved
    pub const MULTI_EFFECT: GraphicKind = GraphicKind(0x3b);
    pub const GOAL: GraphicKind = GraphicKind(0x3c);
    pub const SNOW: GraphicKind = GraphicKind(0x3d);
    /// the damage controller
    pub const DAMAGED: GraphicKind = GraphicKind(0x3e);
    pub const TELEPORT: GraphicKind = GraphicKind(0x3f);
    pub const TRACER_BEAM: GraphicKind = GraphicKind(0x40);
    pub const CONFIRMATION: GraphicKind = GraphicKind(0x41);
    pub const VIRUS: GraphicKind = GraphicKind(0x42);
    pub const PULSE_CANNON_BALL: GraphicKind = GraphicKind(0x43);
    pub const TIME_WARP: GraphicKind = GraphicKind(0x44);
    pub const SHIELD: GraphicKind = GraphicKind(0x45);
    pub const SCREEN_FLASH: GraphicKind = GraphicKind(0x46);
    pub const ENERGY_WAVE: GraphicKind = GraphicKind(0x47);

    /// The kinds that are drawn flat, at a position.
    pub const FLAT: [GraphicKind; 25] = [
        GraphicKind::EXHAUST_TRAIL,
        GraphicKind::EXPLOSION,
        GraphicKind::FIRE,
        GraphicKind::IMPACT,
        GraphicKind::IMPACT_BLOOD,
        GraphicKind::LIGHTNING,
        GraphicKind::MUZZLE_FLASH,
        GraphicKind::PLASMA_PULSE,
        GraphicKind::SMOKE_PLUME,
        GraphicKind::VELOCITY_PARTICLE,
        GraphicKind::LIGHT_GLOW,
        GraphicKind::FIRE_TRAIL,
        GraphicKind::SQUARE_ICONS,
        GraphicKind::CIRCULAR_ICONS,
        GraphicKind::SHOCKWAVE,
        GraphicKind::SMOKE_MUZZLE_BLAST,
        GraphicKind::WINTER_BREATH,
        GraphicKind::WATER_RIPPLE,
        GraphicKind::PARTICLE_2D,
        GraphicKind::PULSE_WAVE,
        GraphicKind::PROJECTILE_2D,
        GraphicKind::VORTEX,
        GraphicKind::DECAL,
        GraphicKind::DAMAGED,
        GraphicKind::CONFIRMATION,
    ];

    /// The kinds that stand on the map with a transformation of their own.
    pub const STANDING: [GraphicKind; 34] = [
        GraphicKind::ICON,
        GraphicKind::BLAST_WAVE,
        GraphicKind::EARTHQUAKE,
        GraphicKind::WATER_SPLASH,
        GraphicKind::DESTRUCTION_SMOKE,
        GraphicKind::VOLCANO,
        GraphicKind::TRACERS,
        GraphicKind::DISEASE,
        GraphicKind::HURRICANE,
        GraphicKind::LINEAR_PROJECTILE,
        GraphicKind::SHELLS,
        GraphicKind::ADDITIVE_PASS,
        GraphicKind::NUCLEAR_EXPLOSION,
        GraphicKind::FARM,
        GraphicKind::RAIN,
        GraphicKind::SMOKE_GENERATOR,
        GraphicKind::DAMAGE_SMOKE,
        GraphicKind::MARCHING_LINE,
        GraphicKind::CITIZEN_BEAM,
        GraphicKind::ENERGY_WALL,
        GraphicKind::DAMAGE_VENT,
        GraphicKind::PARTICLE_3D,
        GraphicKind::EMITTER,
        GraphicKind::MULTI_EFFECT,
        GraphicKind::GOAL,
        GraphicKind::SNOW,
        GraphicKind::TELEPORT,
        GraphicKind::TRACER_BEAM,
        GraphicKind::VIRUS,
        GraphicKind::PULSE_CANNON_BALL,
        GraphicKind::TIME_WARP,
        GraphicKind::SHIELD,
        GraphicKind::SCREEN_FLASH,
        GraphicKind::ENERGY_WAVE,
    ];

    /// Drawn flat, at a position.
    pub fn is_2d(self) -> bool {
        Self::FLAT.contains(&self)
    }

    /// A kind that a saved game holds: every one but the multi-effect and the command confirmation. A row of a mod may
    /// name a kind that is none of these; it has no effects.
    pub fn loadable(self) -> bool {
        (self.is_2d() || Self::STANDING.contains(&self)) && !matches!(self, Self::MULTI_EFFECT | Self::CONFIRMATION)
    }

    /// The icons that march around an area effect's unit.
    pub fn is_area_icon(self) -> bool {
        matches!(self, Self::SQUARE_ICONS | Self::CIRCULAR_ICONS)
    }
}

impl std::fmt::Display for GraphicKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:#x}", self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_classes_part_the_kinds() {
        assert!(GraphicKind::FLAT.iter().all(|k| !GraphicKind::STANDING.contains(k)));
        let k = GraphicKind;
        assert!(k(0x2e).is_2d() && k(0x41).is_2d() && !k(0x39).is_2d() && !k(0x2a).is_2d());
        assert_eq!((0..0x60).filter(|&n| k(n).loadable()).count(), 57);
        assert!(!k(0x11).loadable() && !k(0x3b).loadable() && !k(0x41).loadable());
        assert!(k(0x3e).loadable() && k(0x2d).loadable());
    }
}
