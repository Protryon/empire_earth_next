// EEDbList.h
#ifndef EE_EEDBLIST_H
#define EE_EEDBLIST_H
#include <stddef.h>

#include "rust/data/tables.h"

template <class T, EeDataList K> struct EEDbList {
    T* operator[](size_t inIndex) const { return reinterpret_cast<T*>(ee_data_list_get(K, inIndex)); }
    size_t size() const { return ee_data_list_count(K); }
    void clear() const { ee_data_list_clear(K); }
};
#endif
