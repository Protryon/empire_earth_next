#ifndef LLE_FSPATH_H
#define LLE_FSPATH_H
#include <set>
#include "lle/UReferenceCounter.h"
#include "rust/base/fs.h"
class LLE_API FSPath : public UReferenceCounter {
public:
    FSPath() : UReferenceCounter(URefKind<FSPath>(EeRefKind::FsPath)), mRust(ee_fs_path_new(&kCalls)) {}
    FSPath(const FSPath& p) : UReferenceCounter(URefKind<FSPath>(EeRefKind::FsPath)), mRust(ee_fs_path_new_copy(p.mRust)) {}
    FSPath& operator=(const FSPath& p) { ee_fs_path_assign(mRust, p.mRust); return *this; }
    long FindFile(const UString& n) { return ee_fs_path_has_file(mRust, n); }
    long FindFile(const UString& n, FSFileSpec*& o) { return ee_fs_path_find_file(mRust, Text(&n), reinterpret_cast<EeFsSpec**>(&o), NULL); }
    const FSArchive& GetArchive(unsigned long i) const { return *reinterpret_cast<const FSArchive*>(ee_fs_path_archive(mRust, i)); }
    ~FSPath() { ee_fs_path_free(mRust); }
    static const EeFsString* Text(const UString* t) { return reinterpret_cast<const EeFsString*>(t); }
    static const EeFsPathCalls kCalls;
    EeFsPath* mRust;
};
inline const EeFsPathCalls FSPath::kCalls = {
    [](const EeFsArchiveObj* a) -> EeFsArchiveObj* { return reinterpret_cast<EeFsArchiveObj*>(&(*new FSArchive = *reinterpret_cast<const FSArchive*>(a))); },
    [](EeFsArchiveObj* a) { delete reinterpret_cast<FSArchive*>(a); },
    [](const EeFsSpec* s) -> EeFsSpec* { return reinterpret_cast<EeFsSpec*>(new FSFileSpec(*reinterpret_cast<const FSFileSpec*>(s))); },
    [](EeFsSpec* s) { FSDeleteFile(reinterpret_cast<FSFileSpec*>(s)); },
    [](EeFsMemFile* m) -> EeFsSpec* { return reinterpret_cast<EeFsSpec*>(static_cast<FSFileSpec*>(new FSMemoryFile(m, true))); },
    [](void* s) { static_cast<std::set<UString>*>(s)->clear(); },
    [](void* s, const char* n) { static_cast<std::set<UString>*>(s)->insert(UString(n)); },
    [](void* p) { delete static_cast<FSPath*>(p); },
    FSPath::Text(&gStartupVolume), FSPath::Text(&gStartupDirectory),
};
#endif
