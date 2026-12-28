-- A landing can be due while construction still needs most of the
-- step. Try unfinished beaches on the next check without keeping
-- stale targets or authorizing a landing in defended territory.
package.path = "data/ai/?.lua;" .. package.path
local Sea = require("classic_lua.sea")
local N = require("lib.navy")
local function upvalue(f, name)
    for i=1,math.huge do
        local k, v = debug.getupvalue(f, i)
        assert(k, name)
        if k == name then return v end
    end
end
local aim = upvalue(Sea.land, "aim")
local enemy = {player=2,town_x=27,town_y=10}
local spots = {{x=11,y=2,t=3},{x=12,y=3,t=2},{x=13,y=4,t=1}}
local memory = {army={gspots={[2]=spots,[3]=spots}}}
local checked, used, free = {}, 0, 13
ai = {
    used=function() return used, 2000000 end,
    memory=function() return {} end,
    keys=function(list)
        local result = {}
        for i=1,#list do result[i]=i end
        return result
    end,
    tile=function() return {continent=2} end,
    reach=function() return true end,
}
N.dock_sea = function() return 7 end
N.beach = function(t, sea)
    assert(sea == 7)
    checked[#checked + 1] = t.x
    used = used + 510000
    return t.x, 7, t.x == free and 0 or 10
end

assert(not aim(memory, enemy))
assert(table.concat(checked,",") == "11,12")
used = 0
local x, y, bx, by = aim(memory, enemy)
assert(x == 13 and y == 4 and bx == 13 and by == 7)
assert(table.concat(checked,",") == "11,12,13")
-- A different enemy starts at its newest site.
used, checked = 0, {}
assert(not aim(memory, enemy))
used, free, enemy.player = 0, 11, 3
assert(aim(memory, enemy) == 11)
assert(table.concat(checked,",") == "11,12,11")
-- A remembered site can disappear. A shorter list must still work.
used, checked, free = 0, {}, 0
assert(not aim(memory, enemy))
used, free, spots[3] = 0, 11, nil
assert(aim(memory, enemy) == 11)
assert(table.concat(checked,",") == "11,12,11")
-- No stale permission to land if a defended site replaces a safe one.
used, checked, free = 950000, {}, 0
assert(not aim(memory, enemy))
assert(#checked == 0)
used = 0
assert(not aim(memory, enemy) and #checked == 2)
print("Classic landing search checks passed")
