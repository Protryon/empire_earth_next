-- Check the same-continent fallback against the public ai.tile fields.
local root = "data/ai/classic_lua/"
for _, name in ipairs({"classic_lua.units", "classic_lua.ferry", "lib.navy", "lib.groups", "lib.tactics"}) do
    package.loaded[name] = {}
end
package.loaded["classic_lua.tune"] = dofile(root .. "tune.lua")
package.loaded["classic_lua.resource"] = dofile(root .. "resource.lua")
local A = dofile(arg[1] or root .. "army.lua")
local visited = {}
local function find(fn, name)
    if visited[fn] then return end
    visited[fn] = true
    for i = 1, math.huge do
        local key, value = debug.getupvalue(fn, i)
        if not key then return end
        if key == name then return value end
        if type(value) == "function" then
            local found = find(value, name)
            if found then return found end
        end
    end
end
local point = assert(find(A.step, "continent_point"))
local here = {explored = true, continent = 2, sea = 0}
local draws, tiles
ai = {}
function ai.tile(x, y)
    if x == 1 and y == 1 then return here end
    assert(y == x + 1)
    return tiles[x // 2]
end
function ai.map() return {width = 100, height = 100} end
function ai.random(lo, hi)
    assert(lo == 0 and hi == 99)
    draws = draws + 1
    return draws + 1
end
draws, tiles = 0, {
    {explored = false},
    {explored = true, continent = 0, sea = 4},
    {explored = true, continent = 3, sea = 0},
    here,
}
local x, y = point({}, 1, 1)
assert(draws == 8 and x == 8 and y == 9)
draws, tiles = 0, {}
assert(not point({}, 1, 1) and draws == 16)
draws, here = 0, {explored = false}
assert(not point({}, 1, 1) and draws == 0)
here = {explored = true, continent = 0}
assert(not point({}, 1, 1) and draws == 0)
here = nil
assert(not point({}, 1, 1) and draws == 0)
print("Classic patrol region tests passed")
