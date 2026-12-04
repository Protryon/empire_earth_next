// C:\EEX\Low-Level Engine\Utilities\USingleton.h (RECONSTRUCTION; file name and place inferred: the U prefix is the
#ifndef LLE_USINGLETON_H
#define LLE_USINGLETON_H
template<class T> class USingleton {
public:
    ~USingleton() { USingleton::sInstance = NULL; }
    static T* GetInstance();
#ifdef LLE_EXE_HEADERS
    static void DestroyInstance() { delete USingleton::sInstance; USingleton::sInstance = NULL; }
#endif
    static T* sInstance;                    // 0x4e5fb0 for EECalamityManager
};
template<class T> T* USingleton<T>::GetInstance()
{
    if (USingleton::sInstance == NULL)
        USingleton::sInstance = new T;
    return USingleton::sInstance;
}
template<class T> T* USingleton<T>::sInstance = 0;
#endif
