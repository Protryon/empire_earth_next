// C:\EEX\Low-Level Engine\File System\FSFile.h (file name inferred): the abstract file interface.
// Requires LLE_API (lle/LowLevelEngineCore.h).
//
// The original's vtable 0x10097390 (RTTI .?AVFSFile@@): every slot pure (_purecall) except Pop/PushIndentHint (an empty
// inline body). The classes have no vtable since game core round 24; the members keep the slot offsets as comments.
//
// Value widths in a file are fixed on every data model (LP64 too, where long is 8 bytes): 4 bytes for the
// int32_t/uint32_t overloads and for long/unsigned long (non-virtual adapters below: a long is written as its low
// 32 bits and read back sign-extended, an unsigned long zero-extended), 2 for short, 1 for char and bool, 4/8 for
// float/double. Saved games, record files and network buffers are the same bytes on every platform.
#ifndef LLE_FSFILE_H
#define LLE_FSFILE_H
#include "rust/base/lle_enums.h"
#include "rust/base/fs.h"

#include <stdint.h>
#include <stdio.h>
#include <type_traits>
#include "platform/PlatFile.h"
#include "lle/UString.h"       // their Load and Save (below)
#include "lle/UWideString.h"

static_assert(sizeof(short) == 2 && sizeof(float) == 4 && sizeof(double) == 8 && sizeof(bool) == 1,
              "FSFile value widths");

// (Open()'s access modes are FSFileAccess, rust/base/lle_enums.h: kFileAccessRead 1, kFileAccessWrite 2; the original's
// assert texts spelled them kfsaRead and kfsaWrite.)

#include "lle/LLEForward.h"

// The file classes are one class (LLE round 12): FSFile holds what FSBasicFile (the names, access, version, open flag)
// and FSFileSpec (a file on disk: the platform handle and stream) had, its members whole in Rust
// (rust/crates/ee_base/src/fs/spec.rs) over the object from its first word on (EeFsSpec; the layout is pinned in
// lle/FSFileSpec.h). FSFileSpec keeps its constructors (FSBasicFile went). The original's FSFile was abstract (every
// slot pure) and FSMemoryFile overrode the slots; since game core round 24 the three classes have no vtable: each
// member is one call of an ee_fs_file_* function (ee_base fs cppfile.rs), which runs the spec's or the memory file's
// body by mKind, and an object whose class is not known is deleted by FSDeleteFile (lle/FSMemoryFile.h). The comments'
// offsets are the original's slots.
class LLE_API FSFile {
public:
    long Delete() { return ee_fs_file_delete(Rec()); }                         // +0x10
    void GetDirectory(UString& outDirectory) const { outDirectory = this->mDirectory; }   // +0x18
    const UString& GetDirectory() const { return this->mDirectory; }           // +0x14
    void GetFile(UString& outFile) const { outFile = this->mFile; }           // +0x20
    const UString& GetFile() const { return this->mFile; }                     // +0x1c
    void GetVolume(UString& outVolume) const { outVolume = this->mVolume; }   // +0x2c
    const UString& GetVolume() const { return this->mVolume; }                 // +0x28
    void SetDirectory(const UString& inDirectory) { this->mDirectory = inDirectory; }     // +0x68
    void SetFile(const UString& inFile) { this->mFile = inFile; }             // +0x6c
    void SetVolume(const UString& inVolume) { this->mVolume = inVolume; }     // +0x70

    unsigned long GetFileAccess() const { return this->mFileAccess; }  // inline: GESurface/GETexture read +0x34 directly; export folded 0x4c365

    long Close() { return ee_fs_file_close(Rec()); }                            // +0x08
    long Copy(const UString& inDestination, bool inOverwrite, bool inKeepTimes)   // +0x0c
        { return ee_fs_file_copy(Rec(), inDestination, inOverwrite, inKeepTimes); }
    long Create() { return ee_fs_file_create(Rec()); }                          // +0x04
    long CreateDirectory() { return ee_fs_spec_create_directory(Rec()); }      // +0xa0 (a memory file's too)
    long DeleteDirectory() { return ee_fs_file_delete_directory(Rec()); }      // +0xa4
    long FOpen(char* inMode) { return ee_fs_file_fopen(Rec(), inMode); }       // +0xa8
    long GetFirstFile(FSFileSpec& outFile) { return this->GetFirstFile(UString("*.*"), outFile); }   // +0xb0 0x13e8
    long GetFirstFile(const UString& inPattern, FSFileSpec& outFile)           // +0xac
    {
        return ee_fs_file_first_file(Rec(), inPattern, Spec(&outFile), Startup(&gStartupVolume),
                                     Startup(&gStartupDirectory));
    }
    bool GetIsOpen() const { return this->mKind == EE_FS_KIND_MEMORY || this->mIsOpen; }   // +0x24 (a memory file: always)
    long GetLength(unsigned long& outLength) const { return ee_fs_file_get_length(Rec(), &outLength); }   // +0xb4
    long GetNextFile(FSFileSpec& outFile) { return ee_fs_file_next_file(Rec(), Spec(&outFile)); }   // +0xb8
    void GetParentDirectory(FSFileSpec& outDirectory) const { ee_fs_file_parent(Rec(), Spec(&outDirectory)); }   // +0xbc
    long GetPosition(long& outPosition) const { return ee_fs_file_get_position(Rec(), &outPosition); }   // +0xc0
    bool IsDirectory() const { return ee_fs_file_is_directory(Rec()); }        // +0xc4
    long Lock() { return ee_fs_file_lock(Rec(), false); }                       // +0xc8
    long Open(unsigned long inAccess) { return ee_fs_file_open(Rec(), inAccess); }   // +0x30
    long Read(unsigned char* outData, unsigned long inLength, unsigned long& outRead)   // +0x64
        { return ee_fs_file_read(Rec(), outData, inLength, &outRead); }
    long Read(char* outData, unsigned long inLength, unsigned long& outRead)             // +0x60 0x1420
        { return ee_fs_file_read(Rec(), reinterpret_cast<unsigned char*>(outData), inLength, &outRead); }
    long SetLength(unsigned long& ioLength, bool inTruncate) { return ee_fs_file_set_length(Rec(), ioLength); }   // +0xcc
    long SetPosition(long inOffset, unsigned long inOrigin, bool inExtend)     // +0xd0
        { return ee_fs_file_set_position(Rec(), inOffset, inOrigin, inExtend); }
    long Unlock() { return ee_fs_file_lock(Rec(), true); }                      // +0xd4
    long Write(const unsigned char* inData, unsigned long inLength, unsigned long& outWritten)   // +0x9c
        { return ee_fs_file_write(Rec(), inData, inLength, &outWritten); }
    long Write(const char* inData, unsigned long inLength, unsigned long& outWritten)           // +0x98 0x1434
        { return ee_fs_file_write(Rec(), reinterpret_cast<const unsigned char*>(inData), inLength, &outWritten); }
    operator FILE*() const { return this->mStream; }  // exported ??BFSFileSpec@@QBEPAU_iobuf@@XZ (inline; ESFilterDebugOutput)

    // The scalars (uint32_t, int32_t, unsigned short, short, unsigned char, signed char, float, double, bool): their
    // bytes through ReadBytes/WriteBytes, a file's two scalar calls (the original's eighteen slots, one per type and
    // direction: +0x3c..+0x5c, +0x74..+0x94; LLE/UI round 2); kErrorFailed on a short read. A value promoted to int (a
    // char, an enum) is written as the int32_t, as the overloads chose.
    template <class T> using Scalar = std::integral_constant<bool, std::is_same<T, uint32_t>::value ||
        std::is_same<T, int32_t>::value || std::is_same<T, unsigned short>::value || std::is_same<T, short>::value ||
        std::is_same<T, unsigned char>::value || std::is_same<T, signed char>::value || std::is_same<T, float>::value ||
        std::is_same<T, double>::value || std::is_same<T, bool>::value>;
    template <class T, typename std::enable_if<Scalar<T>::value, int>::type = 0> long Read(T& outValue) { return this->ReadBytes(&outValue, sizeof(T)); }
    template <class T, typename std::enable_if<Scalar<T>::value, int>::type = 0> long Write(const T& inValue) { return this->WriteBytes(&inValue, sizeof(T)); }
    long Write(const int32_t& inValue) { return this->WriteBytes(&inValue, sizeof(inValue)); }
    long ReadBytes(void* outValue, size_t inSize) { return ee_fs_file_read(Rec(), static_cast<uint8_t*>(outValue), (unsigned long)inSize, NULL); }
    long WriteBytes(const void* inValue, size_t inSize) { return ee_fs_file_write(Rec(), static_cast<const uint8_t*>(inValue), (unsigned long)inSize, NULL); }
    long Read(long& outValue) { return ee_fs_read_long(this, &outValue); }   // (ee_base fs cppfile.rs)
    long Read(unsigned long& outValue) { return ee_fs_read_ulong(this, &outValue); }
    long Write(const long& inValue) { return this->Write(static_cast<int32_t>(inValue)); }
    long Write(const unsigned long& inValue) { return this->Write(static_cast<uint32_t>(inValue)); }

    EeFsSpec* Rec() { return reinterpret_cast<EeFsSpec*>(this); }
    const EeFsSpec* Rec() const { return reinterpret_cast<const EeFsSpec*>(this); }
    static EeFsSpec* Spec(FSFileSpec* inSpec) { return reinterpret_cast<EeFsSpec*>(inSpec); }
    static const EeFsString* Startup(const UString* inPath) { return reinterpret_cast<const EeFsString*>(inPath); }

    // On the Itanium ABI (clang on Linux and macOS), `new` needs an accessible operator delete: a throwing
    // constructor has to be able to free the memory. This is the global deallocation, which is what FSDeleteFile's
    // `::delete` already uses, and it is public so a `new FSFileSpec` outside the class can see it. The MSVC ABI
    // (clang-cl, which also defines __clang__) does not need it, so there the operator stays deleted: a plain
    // delete of an FSFile* or FSFileSpec* does not compile and goes through FSDeleteFile.
#if !defined(_MSC_VER)
    static void operator delete(void* inObject) { ::operator delete(inObject); }
#endif

protected:
    FSFile() : mVolume(256), mDirectory(256), mFile(256) { ee_fs_basic_init(Rec()); }
    // the names copied; access, version and the open flag reset; no handle or stream
    FSFile(const FSFile& inFile) : mHandle(NULL), mStream(NULL) { ee_fs_basic_init_copy(Rec(), inFile.Rec()); }
    ~FSFile() {}   // (never deleted as an FSFile: FSDeleteFile)
#if defined(_MSC_VER)
    static void operator delete(void*) = delete;
#endif

public:
    void* mReserved = nullptr;                        // +0x00: the original's vtable pointer's word, kept so that
                                                      // EeFsSpec and every embedding record keep their offsets
    UString mVolume;                                  // +0x04
    UString mDirectory;                               // +0x14
    UString mFile;                                    // +0x24
    unsigned long mFileAccess;                        // +0x34: Open(inAccess) stores it; 1 = read
    unsigned long mVersion;                           // +0x38
    bool mIsOpen;                                     // +0x3c
    unsigned char mKind;                              // new (LLE/UI round 7): EE_FS_KIND_SPEC or _MEMORY: which class
                                                      // the object is (the members and FSDeleteFile dispatch by it)
    void* mHandle;                                    // +0x40: the open PlatFile*, or a search's PlatFind*
                                                      // (a Win32 HANDLE in the original)
    FILE* mStream;                                    // +0x44: FOpen's stream (Close: fclose)
};


#endif
