// WONFile, cut from ee/wonapi/WONLobbyResource.h (R6 WON round 54: the game no longer uses the class; its file is
// wonfile.rs's EeWonFile): included at its namespace scope when EE_WON_DRIVER is defined (tools/xbuild.py build_won_test)
// a file name split into its parts (0x70 bytes: EELobbyFileDialog 0x29136a has it at [ebp-0x80] below a string
// temporary at [ebp-0x10]; six strings, then the file's details read on demand; class name and
// members provisional). Its implicit dtor is out of line (0x29141e, a COMDAT of the lobby glue).
class WONFile {
public:
    // the path, its parts, the stat details and the cache flags are ee_won's (wonfile.rs EeWonFile; WONFile.cpp is
    // deleted: net round 27); the getters return copies
    WONFile(const std::string& inPath) : mFile(ee_won_file_new(B(inPath), inPath.size())) {}
    WONFile(const WONFile& inFile) : mFile(ee_won_file_clone(inFile.mFile)) {}
    WONFile& operator=(const WONFile& inFile) { ee_won_file_assign(this->mFile, inFile.mFile); return *this; }
    ~WONFile() { ee_won_file_free(this->mFile); }
    bool NormalizePath() { return this->Num(EE_WON_FILE_NORMALIZE) != 0; } // false for an empty path
    std::string GetRelativePath(const WONFile& inSub) { return this->Text(EE_WON_FILE_RELATIVE, inSub.mFile); }
    bool SetReadOnly(bool inReadOnly) { return this->Num(EE_WON_FILE_SET_READ_ONLY, inReadOnly) != 0; }
    std::string GetFileDirectory() { return this->Text(EE_WON_FILE_DIRECTORY); }
    std::string GetFileExtension() { return this->Text(EE_WON_FILE_EXTENSION); }
    std::string GetFullPath() { return this->Text(EE_WON_FILE_FULL_PATH); }
    std::string GetFileNameNoExtension() { return this->Text(EE_WON_FILE_NAME_NO_EXTENSION); } // the member as it is
    static const char PATH_SEP = '\\';
    void Reset() { this->Num(EE_WON_FILE_RESET); }
    std::string GetFilePath() { return this->Text(EE_WON_FILE_PATH); }
    void SetFilePath(const std::string& inPath) { ee_won_file_op(this->mFile, EE_WON_FILE_SET_PATH, 0, B(inPath), inPath.size()); }
    std::string GetFileName() { return this->Text(EE_WON_FILE_NAME); }
    long GetModifyTime() { return static_cast<long>(this->Num(EE_WON_FILE_MODIFY_TIME)); }
    unsigned long GetSize() { return static_cast<unsigned long>(this->Num(EE_WON_FILE_SIZE)); }
    bool Delete(bool inEvenIfReadOnly) { return this->Num(EE_WON_FILE_DELETE, inEvenIfReadOnly) != 0; }
    EeWonFile* mFile;
private:
    explicit WONFile(EeWonFile* inFile) : mFile(inFile) {}
    static const uint8_t* B(const std::string& inText) { return reinterpret_cast<const uint8_t*>(inText.data()); }
    static void Sink(void* inText, const uint8_t* inBytes, size_t inLength)
    { static_cast<std::string*>(inText)->assign(reinterpret_cast<const char*>(inBytes), inLength); }
    // where the original's substr threw (2: a full path or NormalizePath of ".")
    static void Check(long long inResult) { if (inResult == 2) throw std::out_of_range("invalid string position"); }
    long long Num(int inWhich, long long inValue = 0)
    { long long r = ee_won_file_op(this->mFile, inWhich, inValue, NULL, 0); if (inWhich == EE_WON_FILE_CALC_FULL_PATH || inWhich == EE_WON_FILE_NORMALIZE) Check(r); return r; }
    std::string Text(int inWhich, const EeWonFile* inOther = NULL)
    { std::string s; Check(ee_won_file_text(this->mFile, inWhich, inOther, Sink, &s)); return s; }
};
