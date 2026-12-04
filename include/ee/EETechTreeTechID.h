// ee/EETechTreeTechID.h (RECONSTRUCTION): the tech tree ids, moved out of ee/EEPlayer.h (which includes it) so that
// units without ee/EEPlayer.h can name them. Each comment gives the evidence for its name; (provisional name) marks an
// inferred one.
#ifndef EE_EETECHTREETECHID_H
#define EE_EETECHTREETECHID_H

// The tech ids and the prerequisite bits: Rust's enums (ee_sim tech_tree_ids.rs), emitted back as plain C++ enums with
// their evidence comments.
#include "rust/sim/tech_tree_ids.h"

const long kTechFirstNodeID = 1000;

#endif // EE_EETECHTREETECHID_H
