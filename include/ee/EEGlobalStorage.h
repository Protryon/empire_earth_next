// EEGlobalStorage.h
#ifndef EE_EEGLOBALSTORAGE_H
#define EE_EEGLOBALSTORAGE_H
#include <new>
#include <stdlib.h>
#include <type_traits>

#define EE_GLOBAL_FITS(Type, tag) \
    static_assert(sizeof(Type) <= EE_GAME_SIZE_##tag * EE_GAME_STORAGE_FACTOR && alignof(Type) <= 16, \
                  #tag ": the Rust storage is too small (ee_game gamecpp global_objects.rs EE_GAME_SIZE_" #tag ")")

#define EE_CONSTRUCT_GLOBAL(Type, name, args) \
    EE_GLOBAL_FITS(Type, name); \
    static const bool name##Constructed = (::new (static_cast<void*>(&name)) Type args, \
        std::is_trivially_destructible<Type>::value ? 0 : atexit([] { name.Type::~Type(); }), true)

#define EE_CONSTRUCT_GLOBAL_AS(Type, tag, object, args) \
    EE_GLOBAL_FITS(Type, tag); \
    static const bool tag##Constructed = (::new (static_cast<void*>(&(object))) Type args, \
        std::is_trivially_destructible<Type>::value ? 0 : atexit([] { using T = Type; (object).~T(); }), true)
#endif
