// EEDbObject.h
#ifndef EE_EEDBOBJECT_H
#define EE_EEDBOBJECT_H
class EEDbObject {
public:
    char mRecord[0x7a8];                    // +0x004 (undecoded)
};

inline const char* const kDbObjectsFile = "db\\dbobjects.dat";
#endif
