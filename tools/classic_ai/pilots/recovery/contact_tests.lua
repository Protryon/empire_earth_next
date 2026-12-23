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
local function check(c, expected, keep)
    g.aims = {[1]=keep}
    attacked = nil
    mark(g, {other,c}, 0, 0)
    assert(fight(g, soldiers, {other,c}) == 1)
    assert(attacked == expected)
end
check(citizen(30,6),30)
check(citizen(30,5),20)
check(citizen(30,8),20)
check(citizen(30,6,"idle"),20)
check(citizen(30,6),20,20)
kind = "iron"
check(citizen(30,6),30)
supply = 0
check(citizen(30,6),20)
supply = 5
local lower = citizen(30,6)
lower.p = 2
check(lower,20)
local alone = citizen(30,6)
mark(g, {alone}, 0, 0)
assert(not alone.ore)
print("raid targeting checks passed")
