#ifndef EE_EECOLORTABLE_H
#define EE_EECOLORTABLE_H
#include "lle/GEColor.h"
#include "rust/data/tables.h"
class EEColorTable {
public:
    template <class F> static long Load(F* inFile) { return EEDbLoadList(inFile, EeDataList::Colors); }
    static GEColor GetColor(unsigned long inIndex) { float c[3]; ee_data_player_color(inIndex, 0, c); return GEColor(c[0], c[1], c[2]); }
};
#endif
