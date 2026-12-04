#ifndef LLE_ULIST_H
#define LLE_ULIST_H
#include <typeinfo>
#include <vector>
#include "rust/base/util.h"
template <class T> class UMemoryPool {
public:
    UMemoryPool() : mRust(ee_util_pool_new(sizeof(T), EeUtilPoolHost{&NewArray, &DeleteArray, &NewOne, &DeleteOne})) {}
    ~UMemoryPool() { ee_util_pool_free(this->mRust); }
    bool SetSize(unsigned long cs, unsigned long mc, unsigned long cc) { return ee_util_pool_set_size(this->mRust, cs, mc, cc); }
    T* New() { return static_cast<T*>(ee_util_pool_new_object(this->mRust)); }
    void Delete(T* o) { ee_util_pool_delete(this->mRust, o); }
    void DumpStats(bool d) { ee_util_pool_dump_stats(this->mRust, typeid(T).name(), d); }
    bool Release() { return ee_util_pool_release(this->mRust); }
    void GetUsed(std::vector<T*>& o) { ee_util_pool_get_used(this->mRust, &o, &Push); }
    static void* NewArray(size_t c) { return new T[c]; }
    static void DeleteArray(void* o) { delete[] static_cast<T*>(o); }
    static void* NewOne() { return new T; }
    static void DeleteOne(void* o) { delete static_cast<T*>(o); }
    static void Push(void* l, void* o) { static_cast<std::vector<T*>*>(l)->push_back(static_cast<T*>(o)); }
    EeUtilPool* mRust;
};
template <class T> struct UListNode { UListNode() : mPrev(NULL), mNext(NULL) {} T mData; UListNode *mPrev, *mNext; };
template <class T> class UList {
public:
    UList() : mHead(NULL), mCount(0) {}
    ~UList() { this->Clear(); }
    void Remove(UListNode<T>* n) { ee_util_list_remove(reinterpret_cast<EeUtilList*>(this), sNodePool.mRust, reinterpret_cast<EeUtilListNode*>(n)); }
    void Clear() { ee_util_list_clear(reinterpret_cast<EeUtilList*>(this), sNodePool.mRust); }
    void AddHead(const T& d) { ee_util_list_add_head(reinterpret_cast<EeUtilList*>(this), sNodePool.mRust, (void*)d); }
    UListNode<T>* mHead;
    unsigned long mCount;
    static UMemoryPool<UListNode<T> > sNodePool;
};
template <class T> UMemoryPool<UListNode<T> > UList<T>::sNodePool;
#endif
