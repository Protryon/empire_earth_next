-- Load a prepared home refuge policy from the repository root.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local R = require("classic_lua.resource")
local M = dofile(assert(arg[1]))
local tag = assert(arg[2])
local function recall(opts)
    local dest
    local mem = {cp={era=opts.era or ERA.copper}, t={deathmatch=opts.deathmatch}, town_x=40, town_y=40}
    local rm = R.state(mem)
    rm.lists.wood = {1}
    rm.danger = {{x=opts.hit or 39, y=40, t=990, flee_radius2=16}}
    if opts.unsafe then rm.danger[2] = {x=53, y=40, t=995} end
    local citizen = {id=1, x=opts.hit or 39, y=40, category="citizen"}
    local tower = {id=2, x=53, y=40, hp=400, attack=20, type="b_guard_tower"}
    ai = {
        units=function(query)
            assert(query.category == "building" and query.built and query.near[3] == 24)
            return opts.none and {} or {2}
        end,
        unit=function(id) return id == 1 and citizen or tower end,
        reach=function() return not opts.water end,
        move=function(ids, x, y, flags)
            assert(#ids == 1 and ids[1] == 1 and flags.forced and y == 40)
            dest = x
        end,
        seen=function() return opts.enemy and {4} or {} end
    }
    R.tower_risk = function() return opts.cross end
    R.drops = function() return opts.drop and {{x=24,y=40,built=true}} or {} end
    M.flee({town_x=40,town_y=40,time=1000}, mem)
    assert(dest and #rm.lists.wood == 0 and rm.lists.idle[1] == 1)
    return dest
end
assert(recall({}) == (tag == "drywatch" and 40 or 53))
assert(recall({none=true,drop=true}) == (tag == "drydrop" and 24 or 40))
assert(recall({hit=33}) == (tag == "nearzone" and 53 or 40))
assert(recall({hit=27}) == 40)
assert(recall({water=true}) == 40)
assert(recall({enemy=true}) == 40)
assert(recall({cross=true}) == 40)
assert(recall({unsafe=true}) == 40)
assert(recall({deathmatch=true}) == 40)
assert(recall({era=ERA.stone}) == 40)
print("Classic home refuge checks passed")
