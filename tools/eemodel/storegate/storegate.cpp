// storegate (tools/eemodel/storegate.py): loads every model and texture of a data folder through the game's own
// GEModelManager / GETextureManager code (the units of the game build, linked as they are) and prints a digest of
// what each stores: the GEModel (counts, names, transforms, boxes, materials, every frame's vertex array and tag
// points, the polygon arrays, the sub-models) and the GETexture (frames, sizes, MIP levels, every surface's pixels).
// The renderer's surfaces and screen are the game's own Rust objects as memory surfaces (ee_render dx7
// surfstore.rs, on with the store capture). Run against two builds, the outputs must be equal; the gate keeps the
// digests of the last accepted build.
//   storegate <Data folder> <output> [--models] [--textures] [--subset N]
#include "storegate.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <algorithm>
#include <new>

#include "lle/FSFileSpec.h"
#include "lle/FSArchive.h"
#include "lle/FSPath.h"
LLE_API void FSInitialize(const UString& inPath);   // File System.cpp (lle/LowLevelEngine.h declares it)
#include "lle/GEModel.h"
#include "lle/GEModelManager.h"
#include "rust/render/ge.h"

// Every allocation zero-filled: what a loader leaves unset reads the same in every build
void* operator new(size_t inSize)
{
    void* p = calloc(1, inSize ? inSize : 1);
    if (!p)
        throw std::bad_alloc();
    return p;
}
void* operator new[](size_t inSize) { return operator new(inSize); }
void operator delete(void* p) noexcept { free(p); }
void operator delete[](void* p) noexcept { free(p); }
void operator delete(void* p, size_t) noexcept { free(p); }
void operator delete[](void* p, size_t) noexcept { free(p); }

// -------------------------------------------------------------------------------------------------------- main --

// The stems of the files in a folder with one of the extensions (sorted, case as on disk, no duplicates)
static std::vector<std::string> StoreStems(const std::string& inFolder, const std::vector<std::string>& inExtensions,
                                           bool inSkipFrames)
{
    std::vector<std::string> theStems;
    WIN32_FIND_DATAA theData;
    HANDLE theFind = FindFirstFileA((inFolder + "\\*").c_str(), &theData);
    if (theFind == INVALID_HANDLE_VALUE)
        return theStems;
    do {
        std::string theName = theData.cFileName;
        size_t theDot = theName.rfind('.');
        if (theDot == std::string::npos)
            continue;
        std::string theExtension = theName.substr(theDot);
        for (char& c : theExtension)
            c = (char)tolower((unsigned char)c);
        if (std::find(inExtensions.begin(), inExtensions.end(), theExtension) == inExtensions.end())
            continue;
        std::string theStem = theName.substr(0, theDot);
        if (inSkipFrames && theStem.find('@') != std::string::npos)
            continue;
        theStems.push_back(theStem);
    } while (FindNextFileA(theFind, &theData));
    FindClose(theFind);
    std::sort(theStems.begin(), theStems.end());
    theStems.erase(std::unique(theStems.begin(), theStems.end()), theStems.end());
    return theStems;
}

static bool sTrace = getenv("STOREGATE_TRACE") != NULL;   // each load's name to stderr before it starts

static void StoreTrace(const std::string& inName)
{
    if (sTrace) {
        fprintf(stderr, "%s\n", inName.c_str());
        fflush(stderr);
    }
}

static void StoreLine(FILE* inOut, const char* inFormat, ...)
{
    va_list theArgs;
    va_start(theArgs, inFormat);
    vfprintf(inOut, inFormat, theArgs);
    va_end(theArgs);
    fputc('\n', inOut);
}

static const char* const kSharingNames[] = {"none", "odd", "all"};

// The frames a model shares (EEGraphicObject's maps): none, every odd frame with the one before (offset -1), every
// frame but the first with the one before
static std::vector<EeGeSharedFrame> StoreSharing(int inMode)
{
    std::vector<EeGeSharedFrame> theFrames;
    for (unsigned long f = 1; f < 512 && inMode > 0; f++)
        if (inMode == 2 || f % 2 == 1)
            theFrames.push_back({(uint32_t)f, -1});
    return theFrames;
}

struct StoreDescription {
    const char* mName;
    GETextureDescription mDescription;
    bool mPack;
};

int main(int argc, char** argv)
{
    if (argc < 3) {
        fprintf(stderr, "usage: storegate <Data folder> <output> [--models] [--textures] [--subset N]\n");
        return 2;
    }
    std::string theData = argv[1];
    while (!theData.empty() && (theData.back() == '\\' || theData.back() == '/'))
        theData.pop_back();
    for (char& c : theData)
        if (c == '/')
            c = '\\';
    bool theModels = false, theTextures = false;
    unsigned long theSubset = 1;
    for (int i = 3; i < argc; i++) {
        if (!strcmp(argv[i], "--models"))
            theModels = true;
        else if (!strcmp(argv[i], "--textures"))
            theTextures = true;
        else if (!strcmp(argv[i], "--subset") && i + 1 < argc)
            theSubset = strtoul(argv[++i], NULL, 10);
    }
    if (!theModels && !theTextures)
        theModels = theTextures = true;
    if (theSubset == 0)
        theSubset = 1;
    ee_ge_store_capture(true);   // the arrays' shadows (digest.cpp) and the memory surfaces
    FILE* theOut = fopen(argv[2], "w");
    if (!theOut) {
        fprintf(stderr, "cannot write %s\n", argv[2]);
        return 2;
    }

    FSInitialize(UString((theData + "\\").c_str()));
    FSPath* thePath = new FSPath;
    FSFileSpec theDirectory;   // the startup volume and directory: the Data folder
    thePath->AddDirectory(theDirectory, true);
    GERasterizer* theRasterizer = new GERasterizer(UString("storegate"));   // no device (LLE round 12)
    theRasterizer->Activate();
    GEScreen* theScreen = new GEScreen(NULL, NULL, UString("storegate"), false, false);

    unsigned long theCount = 0;
    if (theModels) {
        std::vector<std::string> theStems = StoreStems(theData + "\\Models", {".gltf", ".glb"}, false);
        for (int theMode = 0; theMode < 3; theMode++) {
            GEModelManager* theManager = new GEModelManager(thePath);
            for (size_t i = 0; i < theStems.size(); i += theSubset) {
                std::vector<EeGeSharedFrame> theShared = StoreSharing(theMode);
                StoreTrace(theStems[i]);
                GEModel* theModel = theManager->LoadModel(UString(("models\\" + theStems[i]).c_str()),
                                                          EeGeSharedFrames{theShared.data(), theShared.size()});
                if (theModel)
                    StoreLine(theOut, "model %s %s %016llx", theStems[i].c_str(), kSharingNames[theMode],
                              StoreDigestModel(theModel));
                else
                    StoreLine(theOut, "model %s %s null", theStems[i].c_str(), kSharingNames[theMode]);
                theCount++;
            }
            StoreLine(theOut, "models %s footprint %lu", kSharingNames[theMode], theManager->GetMemoryFootprint());
            theManager->RemoveAllModels();
            delete theManager;
        }
    }
    if (theTextures) {
        std::vector<std::string> theStems = StoreStems(theData + "\\Textures", {".png"}, true);
        // {volatility, frame format, depth, drop, 3D, transparency, alpha, MIP maps, pack}
        const StoreDescription kDescriptions[] = {
            {"f0-32-alpha", {1, 0, 32, 0, true, false, true, false, true}, false},
            {"f0-32-mip", {1, 0, 32, 0, true, false, false, true, true}, false},
            {"f0-16-alpha-mip-drop1", {1, 0, 16, 1, true, false, true, true, true}, false},
            {"f0-16-drop2", {1, 0, 16, 2, true, true, false, false, true}, false},
            {"f1-32-alpha", {1, 1, 32, 0, false, false, true, false, true}, false},
            {"f1-16", {1, 1, 16, 0, false, false, false, false, true}, false},
            {"f0-32-pack", {1, 0, 32, 0, true, false, true, false, true}, true},
        };
        for (const StoreDescription& theCase : kDescriptions) {
            if (theCase.mPack)
                GETextureManager::SetTexturePack("textures", 1, 1);
            GETextureManager* theManager = new GETextureManager(thePath);
            theManager->SetScreen(theScreen);
            std::vector<GETexture*> theLoaded;
            for (size_t i = 0; i < theStems.size(); i += theSubset) {
                StoreTrace(theStems[i]);
                GETexture* theTexture =
                    theManager->LoadTexture(UString(("textures\\" + theStems[i]).c_str()), theCase.mDescription);
                if (theTexture)
                    StoreLine(theOut, "texture %s %s %016llx", theStems[i].c_str(), theCase.mName,
                              StoreDigestTexture(theTexture));
                else
                    StoreLine(theOut, "texture %s %s null", theStems[i].c_str(), theCase.mName);
                theLoaded.push_back(theTexture);
                theCount++;
            }
            StoreLine(theOut, "textures %s footprint %lu count %lu", theCase.mName, theManager->GetMemoryFootprint(),
                      theManager->GetTextureCount());
            if (&theCase == &kDescriptions[0] || theCase.mPack) {
                // the cache's names lead back to the files: a reload of each, then of all
                for (size_t i = 0, k = 0; i < theStems.size(); i += theSubset, k++) {
                    if (!theLoaded[k])
                        continue;
                    long theResult =
                        theManager->ReloadTexture(UString(("textures\\" + theStems[i]).c_str()), theCase.mDescription);
                    StoreLine(theOut, "reload %s %s %ld %016llx", theStems[i].c_str(), theCase.mName, theResult,
                              StoreDigestTexture(theLoaded[k]));
                }
                long theResult = theManager->RefreshAllTextures();
                StoreLine(theOut, "refresh %s %ld %016llx", theCase.mName, theResult,
                          StoreDigestTextureManager(theManager));
            }
            theManager->RemoveAllTextures();
            delete theManager;
            if (theCase.mPack)
                GETextureManager::SetTexturePack(NULL, 0, 0);
        }
    }
    fclose(theOut);
    printf("storegate: %lu loads -> %s\n", theCount, argv[2]);
    return 0;
}
