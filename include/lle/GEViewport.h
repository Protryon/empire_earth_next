#pragma once
#include "rust/render/geval.h"
#include "rust/render/records.h"
class GEViewport : public EeGeViewport { public: GEViewport() { ee_ge_viewport_default(this); } };
