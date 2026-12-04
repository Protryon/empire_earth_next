// EEGraphicObject.h: database graphic object, turret parts, and orbitals.
#ifndef EE_EEGRAPHICOBJECT_H
#define EE_EEGRAPHICOBJECT_H
#include "rust/render/gfx.h"
#include <vector>
#include "ee/EEMedia.h"
#include "rust/data/records.h"
#include "rust/data/tables.h"
#include "rust/game/records.h"
#include "rust/game/preload_media.h"

struct EeGfxGraphicTags;
class GETexture;
class GETransformation;
class GE3DPoint;
class GEModel;
class EEWheel;
class EESoundObject;
class EETagPointList;
class UString;

struct EETurretPart {
    GE3DPoint mPosition;
    GETransformation mTransformation;
    GEModel* mModel;
    EETurretPart(const GE3DPoint& inPosition, const GETransformation& inTransformation, GEModel* inModel)
        : mPosition(inPosition), mTransformation(inTransformation), mModel(inModel) {}
};

class EEOrbital {
public:
    EEOrbital(GEModel* inModel);
    EEOrbital(const EEOrbital& inOrbital) : mModel(inOrbital.mModel), mSpeed(inOrbital.mSpeed), mAngle(inOrbital.mAngle) {}
    GEModel* mModel;                        // +0x04
    float mSpeed;                           // +0x08
    float mAngle;                           // +0x0c
};

class EEGraphicObject : public EEMedia, public EeDataGraphicObjectFields, public EeDataMediaUse {
public:
    EEGraphicObject() : EEMedia(EE_MEDIA_KIND_GRAPHIC), EeDataMediaUse() { ee_data_graphic_object_default(this); }
    ~EEGraphicObject() { ee_preload_graphic_free(static_cast<EEMedia*>(this)); }

    std::vector<EETurretPart*> mTurretParts;    // +0x004
    std::vector<EEOrbital*> mOrbitals;          // +0x014
    std::vector<EEWheel*> mWheels;              // +0x024
    EETagPointList* mTagPoints[14] = {};        // +0x114
    EeGfxGraphicTags* mTags = NULL;
    GE3DPoint mDefaultPoint;                    // +0x158
    GE3DPoint mTopPoint;                        // +0x174
    GE3DPoint mBar;                             // +0x180
    UString* mFileName = NULL;                  // +0x18c
    UString* mTextureName = NULL;               // +0x190
    UString* mShadowModelName = NULL;           // +0x194
    UString* mShadowTextureName = NULL;         // +0x198
    UString* mModelNames[14] = {};              // +0x19c
    UString* mTextureNames[14] = {};            // +0x1d4
    GETexture* mTextures[14] = {};              // +0x20c
    GEModel* mModels[14] = {};                  // +0x244
    GEModel* mModel = NULL;                     // +0x27c
    GETexture* mTexture = NULL;                 // +0x280
    GEModel* mShadowModel = NULL;               // +0x284
    GETexture* mShadowTexture = NULL;           // +0x288
    EESoundObject* mSounds1[14] = {};
    EESoundObject* mSounds2[14] = {};           // +0x2c4
};

#endif
