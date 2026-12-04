// EEDbRecords.h
#ifndef EE_EEDBRECORDS_H
#define EE_EEDBRECORDS_H
#include <vector>

#include "rust/data/tables.h"

template <class F, class B, class L, class E>
long EEDbReadLeadRecords(F* inFile, size_t inSize, B inBegin, L inLead, E inEach, bool inStopOnError = false)
{
    std::vector<unsigned char> theRecord(inSize, 0);
    unsigned long theCount = 0;
    unsigned long theRead = 0;
    inFile->Open(kFileAccessRead);
    long theResult = inFile->Read(theCount);
    if (theResult == kErrorOK && inBegin(theCount)) {
        for (unsigned long i = 0; i < theCount; i++) {
            inLead(i);
            theResult = inFile->Read(theRecord.data(), (unsigned long)inSize, theRead);
            inEach(i, theRecord.data());
            if (inStopOnError && theResult != kErrorOK)
                break;
        }
    }
    inFile->Close();
    return theResult;
}

template <class F, class B, class E>
long EEDbReadRecords(F* inFile, size_t inSize, B inBegin, E inEach, bool inStopOnError = false)
{
    return EEDbReadLeadRecords(inFile, inSize, inBegin, [](unsigned long) {}, inEach, inStopOnError);
}

template <class F> long EEDbLoadList(F* inFile, EeDataList inList)
{
    return EEDbReadRecords(inFile, ee_data_list_record_size(inList),
        [inList](unsigned long inCount) { ee_data_list_begin(inList, inCount); return true; },
        [inList](unsigned long inIndex, const unsigned char* inRecord) { ee_data_list_load(inList, inIndex, inRecord); });
}

inline void EEDbCopyName(UString& outName, const EeDataName& inName)
{
    outName.Copy(inName.text, 0, (unsigned long)inName.length, 0, true);
}
#endif
