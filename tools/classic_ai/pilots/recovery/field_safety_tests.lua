-- Pass the build module and either "all" (plotclear) or "fixed" (plotfixed).
package.path = "data/ai/?.lua;" .. package.path
local R = require("classic_lua.resource")
local C = require("classic_lua.tune").C
local B = dofile(assert(arg[1]))
assert(arg[2] == "all" or arg[2] == "fixed")
local view = {time=5000000, town_x=50, town_y=50, epoch=2, era=2}
local memory = {t={epoch_count=14, personality={claim_range=true}}}
local sites, calls, enemies, observed, buildings
ai = {
    keys = function(t)
        assert(next(t) == nil)
        return {}
    end,
    memory = function(query)
        assert(query.enemy and query.armed)
        if query.buildings then
            assert(arg[2] == "fixed")
            return buildings
        end
        observed = observed + 1
        return enemies
    end,
    find_site = function(kind, x, y, opts)
        assert(kind == C.granary and x == 50 and y == 50 and opts.safe and opts.farms)
        assert(opts.min >= 4 and opts.min <= opts.max and 2 * opts.max ^ 2 <= R.claim_range(memory) ^ 2)
        calls[#calls + 1] = opts
        local answer = assert(sites[#calls], "unexpected extra search")
        return table.unpack(answer)
    end,
}
local function choose(attackers, choices, prior, structures)
    R.begin_step(view)
    enemies, sites, calls, observed = attackers, choices, {}, 0
    buildings = structures or attackers
    if prior then R.memo("find_site_budget", function() return {n=prior} end) end
    local x, y, foundation = B.find_site(view, memory, C.granary)
    assert(not foundation and observed <= 1)
    return x, y
end
local near, far = {56,50,8}, {34,50,7}
local attackers = {{x=59,y=50}}

assert(choose({}, {near}) == 56 and #calls == 1)
assert(choose(attackers, {near, far}) == 34 and #calls == 2, "all eight fields were inside enemy influence")
assert(choose({{x=68,y=50}}, {{54,50,8}}) == 54, "the western fields are still accessible")
assert(choose({}, {{}, {}, {}}) == nil and #calls == 3, "an empty search needs no extra rings")

local x = choose(attackers, {near, {66,50,8}, near, {42,50,7}})
assert(x == 42 and #calls == 4 and calls[4].min == 4 and calls[4].max == 8 and not calls[4].margin)
assert(choose(attackers, {near, {}, near}, 13) == nil and #calls == 3 and R.site_budget_spent())
assert(choose({}, {{56,50}, {}, {}}) == 56, "older two-value site result")
if arg[2] == "fixed" then
    assert(choose(attackers, {near}, nil, {}) == 56, "keep the site during a raid")
    assert(choose(attackers, {near}, nil, {{x=72,y=50}}) == 56, "distant tower")
    R.sees_all = true
    ai.enemy_near = function(x, y) return x > 50 end
    assert(choose({}, {near}) == 56, "influence without a known armed building")
    assert(choose(attackers, {near, far}) == 34, "lasting enemy position")
    ai.enemy_near = function() return false end
    assert(choose(attackers, {near}) == 56, "memory alone cannot close a field")
end
print("Checked threatened fields, the influence boundary, search rings and the site budget")
