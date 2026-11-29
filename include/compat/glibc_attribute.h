// Linux, the game's Microsoft dialect: -fms-compatibility stops clang defining __GNUC__, and glibc's <sys/cdefs.h>
// then defines __attribute__(xyz) away ("compilers that don't understand it"). clang's own intrinsics headers
// (LLVM 23's mmintrin.h and the rest, through LowLevelEngineCore.h's <xmmintrin.h>) type their vectors with
// __attribute__((__vector_size__)): with the macro, __m64 and __m128 became plain scalars and every unit failed.
// Forced in first (tools/xbuild.py -include) on Linux: glibc's macros were already chosen without __GNUC__, so
// taking the macro back only restores clang's native attribute syntax.
#pragma once
#include <sys/cdefs.h>
#undef __attribute__
