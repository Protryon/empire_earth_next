// C:\EEX\Low-Level Engine\Sound Engine\SESoundManager.h (RECONSTRUCTION). Whole in Rust (ee_audio managerobj.rs).
#ifndef LLE_SESOUNDMANAGER_H
#define LLE_SESOUNDMANAGER_H

#include "rust/base/lle_enums.h"
#include "rust/audio/sound.h"
#include "rust/audio/mixer.h"
#include "lle/LLEForward.h"
#include "lle/SESMInstanceNode.h"

inline unsigned long EeSoundWide(uint32_t inValue)
{
    return inValue >= 0xfffffffeu ? (unsigned long)(long)(int32_t)inValue : (unsigned long)inValue;
}

class LLE_API SESoundManager : URustView {
public:
    bool GetIsLooping(SESMInstanceNode* inNode) { return ee_sound_manager_node_is_looping(Rust(), Node(inNode)); }
    unsigned long GetSampleID(SESMInstanceNode* inNode) { return EeSoundWide(ee_sound_manager_node_sample_id(Rust(), Node(inNode))); }
    static void InitializeSoundsPool(unsigned long, unsigned long, unsigned long) {}
    unsigned long Play(unsigned long inSampleID, float inVolume, float inPan, float inPitch, bool inLooping, char*)
    {
        return EeSoundWide(ee_sound_manager_play(Rust(), (uint32_t)inSampleID, inVolume, inPan, inPitch, inLooping));
    }
    long SetSoundParameters(SESMInstanceNode* inNode, float inVolume, float inPan, float inPitch) { return ee_sound_manager_node_set_parameters(Rust(), Node(inNode), inVolume, inPan, inPitch); }
    long Stop(SESMInstanceNode* inNode, bool inImmediately) { return ee_sound_manager_stop_node(Rust(), Node(inNode), inImmediately); }
    EeSoundManager* Rust() { return reinterpret_cast<EeSoundManager*>(this); }
    static EeSoundNode* Node(SESMInstanceNode* inNode) { return reinterpret_cast<EeSoundNode*>(inNode); }
};

#endif
