// EEAIListView.h
#ifndef EE_EEAILISTVIEW_H
#define EE_EEAILISTVIEW_H
#include <stddef.h>
#include <stdint.h>
#include <vector>
#include "lle/U2DPoint.h"

template <class T> class EEAIListView {
public:
    template <class F, class... A> EEAIListView(F inGet, A... inArgs) : mSize(0) { this->mData = reinterpret_cast<const T*>(inGet(inArgs..., &this->mSize)); }
    const T* begin() const { return this->mData; }
    size_t size() const { return this->mSize; }

private:
    const T* mData;
    size_t mSize;
};

template <class T> class EEAIHandleView {
public:
    template <class F, class... A> EEAIHandleView(F inGet, A... inArgs) : mSize(0) { this->mData = inGet(inArgs..., &this->mSize); }
    T* operator[](size_t inIndex) const { return (T*)(uintptr_t)this->mData[inIndex]; }

private:
    const uint64_t* mData;
    size_t mSize;
};

template <class V> void EEAIClearList(void* inList) { static_cast<V*>(inList)->clear(); }
inline void EEAIPushPoint(void* inList, long inX, long inY) { static_cast<std::vector<U2DPoint<long> >*>(inList)->push_back(U2DPoint<long>(inX, inY)); }
inline void EEAIResizeIDs(void* inList, size_t inSize) { static_cast<std::vector<unsigned short>*>(inList)->resize(inSize); }
inline uint16_t* EEAIIDsData(void* inList) { return static_cast<std::vector<unsigned short>*>(inList)->data(); }
#endif
