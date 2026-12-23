-- Technologies.
-- Made by tools/eedata/classic.py: do not edit.

technology "b  Town Center" { mButton = "Whoops", mNameID = 0 }
technology "(Radar Center)" {
    parents = { "x Single Player Settlement" },
    mCost3 = 1,
    mCost6 = 0,
    mBuildTime = 5000,
    mDefaultUnitClass = "x Single Player Settlement",
}
technology "(Pyramid)" { mUnitClass = "x Statue - Mounted", mButton = "xSP Statue Mounted" }
technology "Alexander - Battlecry" {
    parents = { "h1-4 Alexander the Great (heal)" },
    mDefaultUnitClass = "h1-4 Alexander the Great (heal)",
}
technology "b  Farm" { mFactor4 = 0.0 }
technology "h Gilgamesh" { mFirstNodeID = 0 }
technology "Pharmacy" { mFirstNodeID = 0 }
technology "xsp C-47" { mCost5 = 0, mCost6 = 0 }
technology "a   10ww2  Corsair" {
    parents = { "s11 Enterprise Aircraft Carrier", "s13 Nexus Carrier" },
    mDefaultUnitClass = "s13 Nexus Carrier",
}
