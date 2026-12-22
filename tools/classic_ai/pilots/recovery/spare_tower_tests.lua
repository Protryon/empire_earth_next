-- Run in the repository root against a prepared secondpost or closepost overlay.
package.path = "data/ai/?.lua;" .. package.path
local policy = assert(arg[2])
local ERA = require("lib.era")
local R = require("classic_lua.resource")
local M = dofile(arg[1])
local function request(opts)
    local victim = {id=1, player=1, x=40, y=40, category="citizen", hp=50, attack=2, action="gather"}
    local tower = {id=10, x=opts.first or 39, y=40, hp=500, attack=10, type="b_guard_tower"}
    local second = {id=11, x=opts.second or 51, y=40, hp=opts.hp or 500, attack=10, type="b_guard_tower"}
    local units = {[1]=victim, [10]=tower, [11]=second}
    for i = 2, 4 do
        units[i] = {id=i, player=2, x=37, y=40, category="soldier", hp=800, attack=50}
    end
    local memory = {me=1, cp={era=opts.era or ERA.copper}, town_x=40, town_y=40,
        t={personality={militia=true, militia_towers=not opts.disabled}, deathmatch=opts.deathmatch}}
    local destination
    ai = {
        unit = function(id) return units[id] end,
        units = function(q)
            if q.category == "citizen" then return {1} end
            if q.category == "building" then assert(q.built); return {10,11} end
            return {}
        end,
        seen = function(q)
            if q.player == 2 then return {2,3,4} end
            assert(q.enemy and q.armed and q.near[3] == 8 and q.limit == 1)
            return opts.blocked and {8} or {}
        end,
        reach = function(x, y, a) return a ~= opts.water end,
        move = function(ids, x, y, opts)
            assert(not destination and opts.forced and y == 40 and #ids == 1 and ids[1] == 1)
            destination = x
        end,
    }
    R.drops = function() return {{x=opts.drop or 16, y=40, built=true}} end
    R.tower_risk = function(_, a, b, inspect)
        assert(a == victim and b == second and inspect)
        return opts.cross
    end
    if opts.danger then R.state(memory).danger = {{x=51, y=40, t=100}} end
    M.on_events(memory, {{kind="attacked", unit=1, attacker=2}}, 500)
    return destination
end
assert(request({}) == 51)
assert(request({drop=56}) == (policy == "secondpost" and 56 or 51))
assert(request({drop=56,water=56}) == 51)
assert(request({first=49}) == 49)
assert(request({second=41}) == 16)
assert(request({second=44}) == 16)
assert(request({second=66}) == 16)
assert(request({second=22}) == 16)
assert(request({hp=0}) == 16)
assert(request({blocked=true}) == 16)
assert(request({water=51}) == 16)
assert(request({cross=true}) == 16)
assert(request({disabled=true}) == 16)
assert(request({danger=true}) == 16)
assert(request({deathmatch=true}) == 16)
assert(request({era=ERA.stone}) == 16)
print("Classic second tower tests passed")
