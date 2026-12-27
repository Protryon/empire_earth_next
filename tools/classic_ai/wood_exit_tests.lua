-- Exercise a wood drop on each edge of a forest, including a
-- shoreline where shifting a blocked site just moves the trap.
package.path = "data/ai/?.lua;" .. package.path
local T = require("classic_lua.tune")
local R = require("classic_lua.resource")
local B = require("classic_lua.build")
local E = require("classic_lua.econ")
local C = T.C
local view = {time = 60000, era = require("lib.era").copper, town_x = 25, town_y = 20}
local memory = {spears = {}, bm = {stalls = {}}}
R.begin_step(view)
R.class_of = function(class) return {size = class == "tree" and 1 or 2} end
local woods, unseen, reads, land = {}, {}, 0, 3
local function cell(x, y) return x * 100 + y end
ai = {
    keys = function(t) assert(next(t) == nil) return {} end,
    tile = function(x, y)
        reads = reads + 1
        if x < 0 or y < 0 or x > 63 or y > 63 then return nil end
        if unseen[cell(x, y)] then return {explored = false} end
        return {continent = woods[cell(x, y)] or land}
    end,
    can_place = function(_, x, y) return ai.tile(x, y).continent == 3 end,
}
local function blocked(x, y)
    reads = 0
    local closed = B.blocks_cutters(view, memory, C.settlement, x or 20, y or 20)
    assert(reads < 500, "site search exceeded local area")
    return closed
end
assert(not blocked() and not blocked(0, 0))
for _, side in ipairs({{19, 20}, {22, 21}, {21, 19}, {20, 22}}) do
    local x, y = side[1], side[2]
    for _, delta in ipairs({{-1, 0}, {1, 0}, {0, -1}, {0, 1}}) do
        local a, b = x + delta[1], y + delta[2]
        if a < 20 or b < 20 or a > 21 or b > 21 then woods[cell(a, b)] = 0 end
    end
    assert(blocked())
    for k in pairs(woods) do
        unseen[k] = true
        assert(not blocked(), "unexplored land cannot prove a trap")
        unseen[k], woods[k] = nil, nil
        assert(not blocked(), "a newly cleared tree must reopen the site")
        break
    end
    woods = {}
end

-- The western edge of the map closes the last side of this inlet.
woods[cell(0, 20)], woods[cell(0, 22)] = 0, 0
assert(blocked(1, 20))
woods, land = {}, 0
assert(not blocked())
for x = 19, 22 do for y = 20, 21 do woods[cell(x, y)] = 3 end end
assert(not blocked(), "an isolated small island has no known mainland side")
woods, land = {}, 3
for length = 1, 13 do
    woods = {}
    for i = 1, length do
        woods[cell(21 + i, 20)], woods[cell(21 + i, 22)] = 0, 0
    end
    woods[cell(22 + length, 21)] = 7
    assert(blocked() == (length <= 12))
end

-- Try the closest aligned site first. Its second row would close
-- off the tree cutter at (23,21). The next valid site is south.
woods = {[cell(20, 20)] = 0, [cell(23, 20)] = 0, [cell(23, 22)] = 0, [cell(24, 21)] = 0}
local tree = {kind = "wood", type = "tree", x = 20, y = 20, id = 42}
local function expect(class, x, y)
    local a, b = E.drop_site(view, memory, class, tree, 5)
    assert(a == x and b == y, string.format("wanted %d,%d found %s,%s", x, y, tostring(a), tostring(b)))
end
for _, class in ipairs({C.settlement, C.town_center}) do
    expect(class, 20, 21)
    tree.kind = "gold"
    expect(class, 21, 20)
    tree.kind = "wood"
end
woods[cell(24, 21)] = nil
expect(C.settlement, 21, 20)
print("Classic wood exits and alternative placement checks passed")
