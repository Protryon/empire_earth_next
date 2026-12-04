// EEAIRandom.h
#ifndef EE_EEAIRANDOM_H
#define EE_EEAIRANDOM_H
#include <algorithm>

struct EEAIRandomGenerator {
    long operator()(long inRange)
    {
        long theMaximum = inRange - 1;
        if (theMaximum < 0)
            theMaximum = 0;
        return gPhysics->GetRandom(0L, theMaximum);
    }
};

template<class _RI> void EEAIRandomShuffle(const _RI& inFirst, const _RI& inLast)
{
    EEAIRandomGenerator theGenerator;
    if (inFirst == inLast)
        return;
    _RI theAt = inFirst;
    for (long theCount = 2; ++theAt != inLast; ++theCount)
        std::iter_swap(theAt, inFirst + theGenerator(theCount));
}
#endif
