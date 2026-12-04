// C:\EEX\Low-Level Engine\File System\FSFile.h (file name inferred): the abstract file interface.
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
#include "lle/LLEForward.h"
class LLE_API FSFile {
public:
    long Delete() { return ee_fs_file_delete(Rec()); }                         // +0x10
    const UString& GetFile() const { return this->mFile; }                     // +0x1c
    const UString& GetVolume() const { return this->mVolume; }                 // +0x28
    void SetDirectory(const UString& inDirectory) { this->mDirectory = inDirectory; }     // +0x68
    void SetFile(const UString& inFile) { this->mFile = inFile; }             // +0x6c
    void SetVolume(const UString& inVolume) { this->mVolume = inVolume; }     // +0x70
    long Close() { return ee_fs_file_close(Rec()); }
    long Create() { return ee_fs_file_create(Rec()); }
    long FOpen(char* inMode) { return ee_fs_file_fopen(Rec(), inMode); }
    bool GetIsOpen() const { return this->mKind == EE_FS_KIND_MEMORY || this->mIsOpen; }
    long GetLength(unsigned long& outLength) const { return ee_fs_file_get_length(Rec(), &outLength); }
    long GetPosition(long& outPosition) const { return ee_fs_file_get_position(Rec(), &outPosition); }
    long Open(unsigned long inAccess) { return ee_fs_file_open(Rec(), inAccess); }
    long Read(unsigned char* outData, unsigned long inLength, unsigned long& outRead)
        { return ee_fs_file_read(Rec(), outData, inLength, &outRead); }
    long Read(char* outData, unsigned long inLength, unsigned long& outRead)
        { return ee_fs_file_read(Rec(), reinterpret_cast<unsigned char*>(outData), inLength, &outRead); }
    long Write(const unsigned char* inData, unsigned long inLength, unsigned long& outWritten)
        { return ee_fs_file_write(Rec(), inData, inLength, &outWritten); }
    long Write(const char* inData, unsigned long inLength, unsigned long& outWritten)
        { return ee_fs_file_write(Rec(), reinterpret_cast<const unsigned char*>(inData), inLength, &outWritten); }
    operator FILE*() const { return this->mStream; }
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
#if !defined(_MSC_VER)
    static void operator delete(void* inObject) { ::operator delete(inObject); }
#endif
protected:
    FSFile() : mVolume(256), mDirectory(256), mFile(256) { ee_fs_basic_init(Rec()); }
    FSFile(const FSFile& inFile) : mHandle(NULL), mStream(NULL) { ee_fs_basic_init_copy(Rec(), inFile.Rec()); }
    ~FSFile() {}   // (never deleted as an FSFile: FSDeleteFile)
#if defined(_MSC_VER)
    static void operator delete(void*) = delete;
#endif
public:
    void* mReserved = nullptr;                        // +0x00: the original's vtable pointer's word, kept so that
    UString mVolume;                                  // +0x04
    UString mDirectory;                               // +0x14
    UString mFile;                                    // +0x24
    unsigned long mFileAccess;                        // +0x34: Open(inAccess) stores it; 1 = read
    unsigned long mVersion;                           // +0x38
    bool mIsOpen;                                     // +0x3c
    unsigned char mKind;                              // new (LLE/UI round 7): EE_FS_KIND_SPEC or _MEMORY: which class
    void* mHandle;                                    // +0x40: the open PlatFile*, or a search's PlatFind*
    FILE* mStream;                                    // +0x44: FOpen's stream (Close: fclose)
};
#endif
