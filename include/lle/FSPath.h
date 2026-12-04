// C:\EEX\Low-Level Engine\File System\FSPath.h (RECONSTRUCTION). Whole in Rust (ee_base fs path_obj.rs).
#ifndef LLE_FSPATH_H
#define LLE_FSPATH_H
#include <set>
#include "lle/UReferenceCounter.h"
#include "rust/base/fs.h"
class LLE_API FSPath : public UReferenceCounter {
public:
    FSPath() : UReferenceCounter(URefKind<FSPath>(EeRefKind::FsPath)) { this->mRust = ee_fs_path_new(&kCalls); }
    FSPath(const FSPath& inPath) : UReferenceCounter(URefKind<FSPath>(EeRefKind::FsPath)) { this->mRust = ee_fs_path_new_copy(inPath.mRust); }
    FSPath& operator=(const FSPath& inPath) { ee_fs_path_assign(this->mRust, inPath.mRust); return *this; }
    long FindFile(const UString& inName) { return ee_fs_path_has_file(this->mRust, inName); }
    long FindFile(const UString& inName, FSFileSpec*& outFile)
        { return ee_fs_path_find_file(this->mRust, Text(&inName), reinterpret_cast<EeFsSpec**>(&outFile), NULL); }
    const FSArchive& GetArchive(unsigned long inIndex) const { return *reinterpret_cast<const FSArchive*>(ee_fs_path_archive(this->mRust, inIndex)); }
    ~FSPath() { ee_fs_path_free(this->mRust); }
    static const EeFsString* Text(const UString* inText) { return reinterpret_cast<const EeFsString*>(inText); }
    static const EeFsPathCalls kCalls;
    EeFsPath* mRust;
};
inline const EeFsPathCalls FSPath::kCalls = {
    [](const EeFsArchiveObj* a) -> EeFsArchiveObj* { return reinterpret_cast<EeFsArchiveObj*>(&(*new FSArchive = *reinterpret_cast<const FSArchive*>(a))); },
    [](EeFsArchiveObj* a) { delete reinterpret_cast<FSArchive*>(a); },
    [](const EeFsSpec* s) -> EeFsSpec* { return reinterpret_cast<EeFsSpec*>(new FSFileSpec(*reinterpret_cast<const FSFileSpec*>(s))); },
    [](EeFsSpec* s) { FSDeleteFile(reinterpret_cast<FSFileSpec*>(s)); },
    [](EeFsMemFile* m) -> EeFsSpec* { return reinterpret_cast<EeFsSpec*>(static_cast<FSFileSpec*>(new FSMemoryFile(m, true))); },
    [](void* set) { static_cast<std::set<UString>*>(set)->clear(); },
    [](void* set, const char* name) { static_cast<std::set<UString>*>(set)->insert(UString(name)); },
    [](void* path) { delete static_cast<FSPath*>(path); },
    FSPath::Text(&gStartupVolume),
    FSPath::Text(&gStartupDirectory),
};
#endif
