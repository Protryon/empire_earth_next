// C:\EEX\Low-Level Engine\File System\FSArchive.h (RECONSTRUCTION). Whole in Rust (ee_base fs archive_obj.rs).
#ifndef LLE_FSARCHIVE_H
#define LLE_FSARCHIVE_H
#include <vector>
#include "lle/FSMemoryFile.h"
#include "rust/base/fs.h"
class LLE_API FSArchive {
public:
    FSArchive() { ee_fs_arch_init(Rec(this)); }
    FSArchive(const FSFileSpec& inFile) { ee_fs_arch_init_file(Rec(this), Spec(&inFile)); }
    ~FSArchive() { ee_fs_arch_finish(Rec(this)); }
    FSArchive(const FSArchive& inArchive) : mArchiveFile(inArchive.mArchiveFile) { ee_fs_arch_init_copy(Rec(this), Rec(&inArchive)); }
    FSArchive& operator=(const FSArchive& inArchive)
    {
        ee_fs_arch_assign(Rec(this), Rec(&inArchive));
        return *this;
    }
    long Close() { return ee_fs_arch_close(Rec(this)); }
    long GetTag(const UWideString& inName, UWideString& outValue) const
        { return ee_fs_archive_get_tag(this->mTable, (const char*)inName, AssignTag, &outValue); }
    long Open() { return ee_fs_arch_open(Rec(this)); }
    static void AssignTag(void* inValue, const char* inText) { *static_cast<UWideString*>(inValue) = inText; }
    static EeFsArchiveObj* Rec(FSArchive* inArchive) { return reinterpret_cast<EeFsArchiveObj*>(inArchive); }
    static const EeFsArchiveObj* Rec(const FSArchive* inArchive) { return reinterpret_cast<const EeFsArchiveObj*>(inArchive); }
    static const EeFsSpec* Spec(const FSFileSpec* inSpec) { return reinterpret_cast<const EeFsSpec*>(inSpec); }
    FSFileSpec mArchiveFile;
    EeFsArchive* mTable;
    PlatFileMapping* mMapping;
    const unsigned char* mView;
    unsigned long mViewLength;
};
static_assert(sizeof(FSArchive) == sizeof(EeFsArchiveObj), "FSArchive is an EeFsArchiveObj");
#endif
