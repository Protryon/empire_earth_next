#ifndef LLE_USINGLETON_H
#define LLE_USINGLETON_H
template<class T> class USingleton {
public:
    ~USingleton() { sInstance = NULL; }
    static T* GetInstance() { if (!sInstance) sInstance = new T; return sInstance; }
    static void DestroyInstance() { delete sInstance; sInstance = NULL; }
    static T* sInstance;
};
template<class T> T* USingleton<T>::sInstance = 0;
#endif
