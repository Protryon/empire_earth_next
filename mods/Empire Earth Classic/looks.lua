-- Buttons, models, graphic effects and terrain.
-- Made by tools/eedata/classic.py: do not edit.

button "Cancel" { mFileName = "textures\\act_stop" }
button "Hovercraft1" { mPosition = 4 }
button "Hovercraft2" { mPosition = 4 }
button "Missile Base - Atomic" { mPosition = 38 }
button "Missile Base - Nano" { mPosition = 38 }
button "Barb Wire" { mHotKey = none }
button "xSP Radar Instal." { mPosition = 47 }
button "zTown Center" { mPosition = 3 }

graphic "Long Sword" { mSharesFrames0 = false }
graphic "Nuclear Missile" { mShadowTextureName = "textures\\sha_unitdefault_00T" }
graphic "Parachute" { mFileName = "models\\u_parachute_10", mTextureName = "textures\\u_parachute_10T" }
graphic "Explosion 2 DELETE rg" { mLastFrame0 = 23, mTextureName = "textures\\sfx_boom2" }
graphic "Explosion 1 DELETE rg" { mLastFrame0 = 25, mTextureName = "textures\\sfx_boom1" }
graphic "Explosion 3 DELETE rg" { mLastFrame0 = 25, mTextureName = "textures\\sfx_boom3" }
graphic "Laser Red" { mHasAlpha = false, mOpacity = 0.0001, mMipMapBias = -1.0 }
graphic "x Statue, Moai" { mSharesFrames0 = true }
graphic "ShockWave" { mTextureName = "textures\\sfx_shockwave" }
graphic "x Roman Legionnaire" {
    mModelNames = { [1] = "", [5] = "", [6] = "", [8] = "", [9] = "", [12] = "", [14] = "" },
    mFirstFrame0 = 30,
    mLastFrame0 = 45,
    mFrameTime0 = 120,
    mSound1Frame0 = 35,
    mLastFrame13 = 14,
    mFrameTime13 = 48,
    mSharesFrames7 = true,
    mFirstFrame7 = 15,
    mLastFrame7 = 29,
    mHoldTime7 = 12000,
    mSharesFrames8 = true,
    mFirstFrame8 = 15,
    mLastFrame8 = 29,
    mHoldTime8 = 6000,
    mFirstFrame4 = 46,
    mLastFrame4 = 52,
    mFrameTime4 = 200,
    mFirstFrame5 = 52,
    mLastFrame5 = 52,
    mLastFrame11 = 0,
    mFrameTime11 = 0,
    mHoldTime11 = 0,
    mSound1Frame11 = 0,
    mSound1Index11 = none,
    mFileName = "models\\men_romanlegionnaire_04",
    mTextureName = "textures\\men_romanlegionnaire_04T",
}
graphic "Programmer  Farm" {
    mTextureNames = { [2] = "", [4] = "", [7] = "", [8] = "", [9] = "", [10] = "", [11] = "", [12] = "" },
    mLoops8 = false,
}
graphic "Light Glow" { mOpacity = 0.0001 }
graphic "Mech Furies II" { mSharesFrames0 = true }
graphic "Rally Flag - Paratrooper" {
    mLoops0 = true,
    mSound1Index0 = "Arrow",
    mLastFrame13 = 0,
    mFrameTime13 = 0,
    mIsSpeedScaled13 = true,
    mLoops7 = true,
    mHoldTime7 = 5500,
    mLoops8 = true,
    mHoldTime8 = 7000,
    mAlphaReference = 50,
    mFileName = "",
    mTextureName = "",
    mShadowTextureName = "textures\\sha_unitdefault_00T",
}
graphic "AA Skywatcher" { mSound1Index13 = none }

each(graphic_effect, { mLinkedEffectIndex1 = none }, {
    "Tracers (units)", "Laser Blue/Small", "Laser Red/Large", "Laser Green/Small", "Laser Blue/Large",
    "Laser Green/Large", "Laser Red/Small", "Plama Pulse - quick",
})

each(graphic_effect, { mParam4 = 0.0, mParam5 = 0.0, mParam6 = 0.0 }, {
    "Smoke - effect", "Black Smoke", "Smoke (volcano)", "Dust - Effect",
})

each(graphic_effect, { mParam9 = 0.0 }, {
    "Priest Conversion Indiator", "Waypoint Indicator", "Rally Flag - Building", "Rally Flag - Fighter",
    "Rally Flag - Bomber", "Rally Flag - Atomic Bomber",
})

graphic_effect "Laser Red/Huge" { mLinkedEffectIndex1 = "None" }
graphic_effect "Disband Unit (particle)" { mStartSize = 0.15, mHeight = 0.15, mParam1 = 0.8 }
graphic_effect "Disband Unit (emitter)" { mIntParam1 = 20, mParam1 = 0.5, mParam2 = 0.5, mParam5 = 0.03 }
graphic_effect "Flies (special)" { mLinkedEffectIndex1 = "None" }

terrain "Ocean Water" { mTextureName = "textures\\Water_Ocean" }
