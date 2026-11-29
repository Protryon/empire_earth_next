// storegate: the game's own GEModelManager, GEModel, GETextureManager and GETexture code runs without a renderer:
// the screen and the surfaces the loaders make are the game's Rust objects as memory surfaces (ee_render dx7
// surfstore.rs; ee_dx7sf_store reads one's pixels). The vertex and polygon arrays are the game's own (GEVertexArray,
// GEPolygonArray, Rust arrays): with the capture on (ee_ge_store_capture; ee_render geval vertarr_capture.rs) each keeps a shadow of what was set,
// as the gate's own memory arrays kept it before (every field as floats, 32-bit indices, the sets past the end
// counted), and the digests read the shadows.
#ifndef STOREGATE_H
#define STOREGATE_H

#include <windows.h>
#include <map>
#include <string>
#include <type_traits>
#include <vector>

#include "lle/LowLevelEngineCore.h"
#include "lle/UString.h"
#include "lle/UWideString.h"
#include "lle/GE2DPoint.h"
#include "lle/GE3DPoint.h"
#include "lle/GE3DLine.h"
#include "lle/GETransformation.h"
#include "lle/TSScheduler.h"
#include "lle/UReferenceCounter.h"
#include "lle/GEColor.h"
#include "lle/U2DPoint.h"
#include "lle/U2DRectangle.h"
#include "lle/GERectangle.h"
#include "lle/GESurface.h"
#include "lle/GETextureCoordinate.h"
#include "lle/GETextureManager.h"
#include "lle/GETexture.h"
#include "lle/GEScreen.h"
#include "lle/GEViewport.h"
#include "lle/GEVertexArray.h"
#include "rust/render/gestate.h"
#include "lle/GERasterizer.h"
#include "rust/render/dx7.h"

// digest.cpp: the stored state, read through the classes' members
unsigned long long StoreDigestModel(GEModel* inModel);
unsigned long long StoreDigestTexture(GETexture* inTexture);
unsigned long long StoreDigestTextureManager(GETextureManager* inManager);

#endif
