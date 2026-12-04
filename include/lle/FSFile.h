#ifndef LLE_FSFILE_H
#define LLE_FSFILE_H
#include <stdint.h>
#include <stdio.h>
#include <type_traits>
#include "rust/base/lle_enums.h"
#include "rust/base/fs.h"
#include "platform/PlatFile.h"
#include "lle/UString.h"
#include "lle/UWideString.h"
#include "lle/LLEForward.h"
static_assert(sizeof(short) == 2 && sizeof(float) == 4 && sizeof(double) == 8 && sizeof(bool) == 1, "FSFile value widths");
class LLE_API FSFile {
public:
    long Delete() { return ee_fs_file_delete(Rec()); }
    const UString& GetFile() const { return mFile; }
    const UString& GetVolume() const { return mVolume; }
    void SetDirectory(const UString& d) { mDirectory = d; }
    void SetFile(const UString& f) { mFile = f; }
    void SetVolume(const UString& v) { mVolume = v; }
    long Close() { return ee_fs_file_close(Rec()); }
    long Create() { return ee_fs_file_create(Rec()); }
    long FOpen(char* m) { return ee_fs_file_fopen(Rec(), m); }
    bool GetIsOpen() const { return mKind == EE_FS_KIND_MEMORY || mIsOpen; }
    long GetLength(unsigned long& l) const { return ee_fs_file_get_length(Rec(), &l); }
    long GetPosition(long& p) const { return ee_fs_file_get_position(Rec(), &p); }
    long Open(unsigned long a) { return ee_fs_file_open(Rec(), a); }
    long Read(unsigned char* d, unsigned long l, unsigned long& r) { return ee_fs_file_read(Rec(), d, l, &r); }
    long Read(char* d, unsigned long l, unsigned long& r) { return ee_fs_file_read(Rec(), reinterpret_cast<unsigned char*>(d), l, &r); }
    long Write(const unsigned char* d, unsigned long l, unsigned long& w) { return ee_fs_file_write(Rec(), d, l, &w); }
    long Write(const char* d, unsigned long l, unsigned long& w) { return ee_fs_file_write(Rec(), reinterpret_cast<const unsigned char*>(d), l, &w); }
    operator FILE*() const { return mStream; }
    template <class T> using Scalar = std::integral_constant<bool, std::is_same<T, uint32_t>::value || std::is_same<T, int32_t>::value ||
        std::is_same<T, unsigned short>::value || std::is_same<T, short>::value || std::is_same<T, unsigned char>::value ||
        std::is_same<T, signed char>::value || std::is_same<T, float>::value || std::is_same<T, double>::value || std::is_same<T, bool>::value>;
    template <class T, typename std::enable_if<Scalar<T>::value, int>::type = 0> long Read(T& v) { return ee_fs_file_read(Rec(), reinterpret_cast<uint8_t*>(&v), sizeof(T), NULL); }
    template <class T, typename std::enable_if<Scalar<T>::value, int>::type = 0> long Write(const T& v) { return ee_fs_file_write(Rec(), reinterpret_cast<const uint8_t*>(&v), sizeof(T), NULL); }
    long Write(const int32_t& v) { return ee_fs_file_write(Rec(), reinterpret_cast<const uint8_t*>(&v), sizeof(v), NULL); }
    long Read(long& v) { return ee_fs_read_long(this, &v); }
    long Read(unsigned long& v) { return ee_fs_read_ulong(this, &v); }
    long Write(const long& v) { return Write(static_cast<int32_t>(v)); }
    long Write(const unsigned long& v) { return Write(static_cast<uint32_t>(v)); }
    EeFsSpec* Rec() { return reinterpret_cast<EeFsSpec*>(this); }
    const EeFsSpec* Rec() const { return reinterpret_cast<const EeFsSpec*>(this); }
    static const EeFsString* Startup(const UString* p) { return reinterpret_cast<const EeFsString*>(p); }
protected:
    FSFile() : mVolume(256), mDirectory(256), mFile(256) { ee_fs_basic_init(Rec()); }
    FSFile(const FSFile& f) : mHandle(NULL), mStream(NULL) { ee_fs_basic_init_copy(Rec(), f.Rec()); }
    ~FSFile() {}
#if defined(_MSC_VER)
    static void operator delete(void*) = delete;
#endif
public:
    void* mReserved = nullptr;
    UString mVolume, mDirectory, mFile;
    unsigned long mFileAccess, mVersion;
    bool mIsOpen;
    unsigned char mKind;
    void* mHandle;
    FILE* mStream;
};
#endif
