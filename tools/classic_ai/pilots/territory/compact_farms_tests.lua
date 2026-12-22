-- Pass a copy of build.lua with the compact_farms patch.
local root = "data/ai/classic_lua/"
local T = dofile(root .. "tune.lua")
package.loaded["classic_lua.tune"] = T
local R = dofile(root .. "resource.lua")
package.loaded["classic_lua.resource"] = R
local B = dofile(assert(arg[1]))
local view = {time=60000, town_x=50, town_y=50, epoch=2}
local memory = {t={personality={claim_range=true}}}
R.state(memory).claim_steps = 4
local interior, fields, outer, extra
ai = {}
function ai.find_site(class, x, y, opts)
    assert(class == T.C.granary and x == 50 and y == 50 and opts.safe and opts.farms)
    if not opts.margin then
        assert(opts.min == 4 and opts.max == 13)
        extra = true
        if interior then return 44, 52, interior end
    elseif opts.max == 13 then
        return 41, 55, 4
    else
        return outer, 50, fields
    end
end
function ai.keys() return {} end
local function choose(count, close, offset)
    R.begin_step(view)
    fields, interior, outer, extra = count, close, offset + 50, false
    local x, y, farm = B.find_site(view, memory, T.C.granary)
    assert(farm == nil)
    return x
end
assert(choose(8, 7, 23) == 44)
assert(choose(8, 6, 23) == 73)
assert(choose(6, 6, 23) == 44)
assert(choose(8, nil, 23) == 73)
assert(choose(8, 8, 18) == 68 and not extra)
memory.rm.danger = {{x=44, y=52}}
assert(choose(8, 8, 23) == 73)
memory.rm.danger = nil
memory.t.deathmatch = true
assert(choose(8, 8, 23) == 73 and not extra)
memory.t.deathmatch = false
view.epoch = 1
assert(choose(8, 8, 23) == 73 and not extra)
print("Classic compact farm tests passed")
