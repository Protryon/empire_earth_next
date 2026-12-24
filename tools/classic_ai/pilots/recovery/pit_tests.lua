-- Run against the patched groups.lua.
package.path = "data/ai/?.lua;" .. package.path
local G = dofile(assert(arg[1]))
local function get(fn, name)
    for i = 1, math.huge do
        local n, v = debug.getupvalue(fn, i)
        assert(n, name)
        if n == name then return v end
    end
end
local aim = get(get(G.step, "group_step"), "staffed_mine")
local g = {task="raid", role="raid", target=2, same_land=true, x=-1, y=-1}
local workers, visible, tower, land, left = {}, {}, nil, nil, 20
local function worker(x, action, player)
    workers[#workers+1] = {x=x, y=10, player=player or 2, action=action or "busy"}
    visible[#visible+1] = #workers
end
ai = {
    seen=function(f)
        assert(f.enemy and f.player == 2 and f.category == "citizen")
        return visible
    end,
    unit=function(k) return workers[k] end,
    memory=function(f)
        assert(f.buildings and f.near[3] == G.TOWER_AVOID)
        return tower == f.near[1] and {{type="tower"}} or {}
    end,
    class=function(t) return {attack=32} end,
    resources=function(f) return f.kind == "gold" and {70} or {40} end,
    get=function(ids, names)
        return {x=ids,y={10},amount={ids[1] == 40 and left or 20}}
    end,
    reach=function(cx, cy, x) return x ~= land end,
}
local function choice(x, n)
    local i, y, k = aim(g, 10, 10, true)
    assert(i == x, "expected "..tostring(x).." got "..tostring(i))
    if x then assert(y == 10 and k == n) end
end
worker(68)
worker(69)
worker(70, "move")
worker(70, "busy", 3)
worker(73)
choice()
worker(72)
choice(70, 3)
assert(not aim(g, 10, 10, false))
g.role = "army"
choice()
g.role, g.sea = "raid", true
choice()
g.sea, g.same_land = nil, false
choice()
g.same_land = true
worker(40)
worker(41)
worker(42)
choice(40, 3)
left = 0
choice(70, 3)
left, tower = 20, 40
choice(70, 3)
land = 70
choice()
land, tower = 40, nil
choice(70, 3)
land = nil
worker(70)
choice(70, 4)
g.x, g.y = 71, 10
choice(40, 3)
assert(not aim(g, 40, 10, true))
visible = {}
choice()
print("raid destination checks passed")
