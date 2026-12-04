#ifndef LLE_FSARCHIVE_H
#define LLE_FSARCHIVE_H
#include "lle/FSFileSpec.h"
#include "rust/base/fs.h"
class LLE_API FSArchive {
public:
    FSArchive() { ee_fs_arch_init(Rec(this)); }
    FSArchive(const FSFileSpec& f) { ee_fs_arch_init_file(Rec(this), reinterpret_cast<const EeFsSpec*>(&f)); }
    ~FSArchive() { ee_fs_arch_finish(Rec(this)); }
    FSArchive(const FSArchive& a) : mArchiveFile(a.mArchiveFile) { ee_fs_arch_init_copy(Rec(this), Rec(&a)); }
    FSArchive& operator=(const FSArchive& a) { ee_fs_arch_assign(Rec(this), Rec(&a)); return *this; }
    long Close() { return ee_fs_arch_close(Rec(this)); }
    long GetTag(const UWideString& n, UWideString& v) const { return ee_fs_archive_get_tag(this->mTable, (const char*)n, AssignTag, &v); }
    long Open() { return ee_fs_arch_open(Rec(this)); }
    static void AssignTag(void* v, const char* t) { *static_cast<UWideString*>(v) = t; }
    static EeFsArchiveObj* Rec(FSArchive* a) { return reinterpret_cast<EeFsArchiveObj*>(a); }
    static const EeFsArchiveObj* Rec(const FSArchive* a) { return reinterpret_cast<const EeFsArchiveObj*>(a); }
    FSFileSpec mArchiveFile;
    EeFsArchive* mTable;
    PlatFileMapping* mMapping;
    const unsigned char* mView;
    unsigned long mViewLength;
};
static_assert(sizeof(FSArchive) == sizeof(EeFsArchiveObj), "FSArchive is an EeFsArchiveObj");
#endif
