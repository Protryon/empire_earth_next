// EEColorTable.h
#ifndef EE_EECOLORTABLE_H
#define EE_EECOLORTABLE_H
#include "lle/GEColor.h"
#include "rust/data/tables.h"

class EEColorTable {
public:
    enum { kMain = 0, kSecond, kDark };
    template <class F> static long Load(F* inFile) { return EEDbLoadList(inFile, EeDataList::Colors); }
    static unsigned long FindIndex(const GEColor& inColor)
        { return (unsigned long)ee_data_player_color_find(inColor.mRed, inColor.mGreen, inColor.mBlue); }
    static GEColor Get(unsigned long inIndex, unsigned int inWhich)
    {
        float theColor[3];
        ee_data_player_color(inIndex, inWhich, theColor);
        return GEColor(theColor[0], theColor[1], theColor[2]);
    }
    static GEColor GetColor(unsigned long inIndex) { return EEColorTable::Get(inIndex, kMain); }
    static GEColor GetDarkColor(unsigned long inIndex) { return EEColorTable::Get(inIndex, kDark); }
    static GEColor GetColor2(unsigned long inIndex) { return EEColorTable::Get(inIndex, kSecond); }
};
#endif
