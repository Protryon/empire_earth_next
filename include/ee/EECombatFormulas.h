// New (port): the combat and unit formulas as plain data (docs/RUST_PLAN.md R5b.2): the damage of a hit, the attack
// factor's difficulty scale, the elevation factor, morale, hit points and healing, conversion, the ballistic pitch,
// the projectile's arc and the reach and range tests. The C++ unit methods gather each formula's inputs from the
// world into a record and get the result back; nothing here reads the world.
//
// With EE_SIM_CAPTURE set (ee/EESimCapture.h, tools/sim_capture.py) every call appends one record: the tag, the
// input record's bytes, the output's bytes (every field 4 bytes, no padding). Requires lle/LowLevelEngine.h.
#ifndef EE_EECOMBATFORMULAS_H
#define EE_EECOMBATFORMULAS_H

#include <stdint.h>
#include <vector>

#include "rust/sim/combat.h"

// The records (EeCombat*In, EeCombat*Out) and the formulas are ee_combat's (rust/crates/ee_sim/src/combat; the field order
// is the capture's layout). The C++ formulas they replace were deleted after the capture equalled theirs.

// ---- the calls (and the capture)

template <class In, class Out> inline void EECombatCapture(unsigned int inTag, const In& inInput, const Out& inOutput)
{
    ee_combat_capture(inTag, (const uint8_t*)&inInput, sizeof(In), (const uint8_t*)&inOutput, sizeof(Out));
}

#define EE_COMBAT_TAG(a, b, c, d) ((unsigned int)(a) | ((unsigned int)(b) << 8) | ((unsigned int)(c) << 16) | ((unsigned int)(d) << 24))

// The formula and its record are one Rust call (ee_sim combat captured.rs). The formulas only Rust calls (the heal
// step, the ballistic pitch, the arc, the range and reach tests) have no C++ name any more.
inline int32_t EECombatConversionCost(const EeCombatConversionCostIn& in) { return ee_combat_conversion_cost_captured(&in); }

// ---- the weapon point's other users, the flight steps, the screens (round 4)

// The round 4 records (ee_combat launch.rs, flight.rs, screen.rs; recorded from the unmodified C++ first): CBLS
// (LaunchShot), CBLT (LaunchFromTurret), CBAP (EEApproachAttachPoint): EeCombatLaunchIn, the tag point's model chain
// (16 floats a link), EeCombatLaunchOut. CBPJ, CBPS (EEPMProjectile::Step0, Step2), CBMA, CBMH (EEPMMissile::Accelerate,
// Home): EeCombatFlightIn, EeCombatFlightOut. CBFS: a screen's EeCombatScreenIn and its result; CBHD:
// EEGetHitDistanceSquared's EeCombatHitDistanceIn and the distance.

// A tag point's local point at a frame and its model chain's internal transforms (the point's model first), as
// EETagPoint's walks take them (TagPoint is EETagPoint: ee/EEGraphicObject.h)
template <class TagPoint> inline void EECombatTagPointChain(TagPoint* inPoint, unsigned long inFrame, float* outPoint,
                                                           std::vector<float>& outChain, int32_t& outCount)
{
    const auto& theLocal = inPoint->mModel->GetTagPoint(inPoint->mIndex, inFrame);
    outPoint[0] = theLocal.GetX();
    outPoint[1] = theLocal.GetY();
    outPoint[2] = theLocal.GetZ();
    for (auto theLink = inPoint->mModel; theLink != NULL; theLink = theLink->GetParentModel()) {
        const auto& theStep = theLink->GetInternalTransform(inFrame);
        outChain.insert(outChain.end(), &theStep.mMatrix[0][0], &theStep.mMatrix[0][0] + 16);
        outCount++;
    }
}

template <class In, class Out>
inline void EECombatChainCapture(unsigned int inTag, const In& inInput, const std::vector<float>& inChain, const Out& inOutput)
{
    ee_combat_chain_capture(inTag, (const uint8_t*)&inInput, sizeof(In), inChain.data(), inChain.size(), (const uint8_t*)&inOutput, sizeof(Out));
}

#endif
