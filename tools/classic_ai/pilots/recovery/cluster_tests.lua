-- Run from the repository root with the private lib/groups.lua overlay as argument.
package.path = "data/ai/?.lua;" .. package.path
local G = dofile(assert(arg[1]))
local function get(fn, name)
    for i = 1, math.huge do
        local n, value = debug.getupvalue(fn, i)
        assert(n, name)
        if n == name then return value end
    end
end
local step = get(G.step, "group_step")
local mark = get(step, "mark_ore")
local fight = get(step, "fight")
local g = {id=3, aims={}}
local citizen = function(id, x, action)
    return {kind="citizen", p=1, u={id=id, x=x, y=0, action=action or "busy"}}
end
local other = citizen(20,1)
local soldiers = {{id=1, x=0, y=0}}
local mine, kind, supply, attacked = 8, "gold", 200
ai = {
    resources=function(q) return q.kind == kind and {3} or {} end,
    get=function() return {x={mine},y={0},amount={supply}} end,
    keys=function(values)
        local result = {}
        for key in pairs(values) do result[#result+1]=key end
        table.sort(result)
        return result
    end,
    attack=function(ids, target)
        assert(not attacked and #ids == 1 and ids[1] == 1)
        attacked = target
    end,
}
local function check(candidates, target)
    g.aims = {}
    attacked = nil
    mark(g, candidates, 0, 0)
    assert(fight(g, soldiers, candidates) == 1)
    assert(attacked == target)
end
local function crew()
    return {other,citizen(30,6,"move"),citizen(31,7),citizen(32,8),citizen(33,9)}
end
local c = crew()
check(c,30)
for i = 2,5 do assert(c[i].ore) end
assert(not c[1].ore)
c = crew()
c[3].u.action = "idle"
check(c,20)
c = crew()
c[5].u.x = 11
check(c,20)
c = crew()
table.remove(c,1)
check(c,30)
for i = 1,4 do assert(not c[i].ore) end
kind = "iron"
check(crew(),30)
supply = 0
check(crew(),20)
print("mine crew checks passed")
