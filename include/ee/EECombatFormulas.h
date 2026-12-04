// EECombatFormulas.h
#ifndef EE_EECOMBATFORMULAS_H
#define EE_EECOMBATFORMULAS_H
#include <stdint.h>
#include <vector>

#include "rust/sim/combat.h"

template <class In, class Out> inline void EECombatCapture(unsigned int inTag, const In& inInput, const Out& inOutput)
{
    ee_combat_capture(inTag, (const uint8_t*)&inInput, sizeof(In), (const uint8_t*)&inOutput, sizeof(Out));
}

#define EE_COMBAT_TAG(a, b, c, d) ((unsigned int)(a) | ((unsigned int)(b) << 8) | ((unsigned int)(c) << 16) | ((unsigned int)(d) << 24))
inline int32_t EECombatConversionCost(const EeCombatConversionCostIn& in) { return ee_combat_conversion_cost_captured(&in); }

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
