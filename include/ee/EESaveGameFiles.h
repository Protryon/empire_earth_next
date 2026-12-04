// EESaveGameFiles.h
#ifndef EE_EESAVEGAMEFILES_H
#define EE_EESAVEGAMEFILES_H
#include <functional>
#include <vector>

class FSFileSpec;

extern const unsigned long kSaveGameMajorVersion;
extern const unsigned long kSaveGameMinorVersion;
#include "rust/sim/save_versions.h"

long EEOpenSaveGameFile(const UString& inName, const UString& inDirectory, FSFileSpec*& outFile);
#endif
