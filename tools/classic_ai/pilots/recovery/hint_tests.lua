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
local now, visible, tower, land = 120000
local log = {}
ai = {
    time=function() return now end,
    memory=function(f)
        if f.buildings then
            assert(f.near[3] == G.TOWER_AVOID)
            return tower and {{type="b_tower"}} or {}
        end
        assert(f.category == "citizen" and f.player == 2 and f.since == now-90000)
        local out = {}
        for _, u in ipairs(log) do
            if u.seen >= f.since then out[#out+1] = u end
        end
        return out
    end,
    class=function(t) return {attack=20} end,
    tile=function(x, y) return {visible=visible} end,
    resources=function(f) return f.kind == "gold" and {40} or {} end,
    get=function(ids, names) return {x=ids, y={10}, amount={100}} end,
    reach=function(cx, cy, x) return x ~= land end,
}
local function add(x, age) log[#log+1] = {x=x,y=10,seen=now-age} end
local function choice(crew, age, nx)
    local x, y, n, last = aim(g, 10, 10, true, nx, 10)
    if crew then assert(x == 40 and y == 10 and n == crew and last == age) else assert(not x) end
end
add(40, 90001)
add(41, 89500)
add(39, 88000)
choice()
add(38, 90000)
choice(3, 90000)
choice(nil, nil, 34)
choice(3, 90000, 33)
assert(not aim(g, 10, 10, false))
assert(not aim(g, 34, 10, true))
visible = true
choice()
add(39, 0)
add(40, 0)
add(43, 0)
choice()
add(41, 0)
choice(3, 0)
land = 40
choice()
land, tower = nil, true
choice()
tower, visible = nil, false
log = {}
add(39, 3000)
add(40, 3001)
add(41, 1000)
choice()
add(40, 1000)
choice(3, 3000)
print("mine sighting checks passed")
