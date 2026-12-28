-- On 49409 nine of thirteen probes returned the same beach. A
-- crossing and two later raid decisions each exhausted a step.
package.path = "data/ai/?.lua;" .. package.path
local N = require("lib.navy")

local sites = {{42,17}, {45,17}, {55,23}}
local order = {1,2,1,1,1,3,1,1,1,3,1,3,1}
local near, probes, queries, reads, attack = {}, 0, 0, {}, 2
local function army(hp)
    return {{type="spear", hp=hp}, {type="spear", hp=2},
            {type="house", hp=400}, {type="gone", hp=50}}
end

ai = {
    tile = function() return {continent=8} end,
    shore = function(_, _, opts)
        assert(opts.sea == 7 and opts.land == 8 and opts.max == 20)
        probes = probes + 1
        local s = sites[order[probes]]
        if s then return s[1], s[2] end
    end,
    memory = function(opts)
        local x, y, r = table.unpack(opts.near)
        assert(r == 12)
        queries = queries + 1
        return near[x][y]
    end,
    class = function(name)
        reads[name] = (reads[name] or 0) + 1
        if name == "spear" then return {attack=attack} end
        if name == "house" then return {attack=0} end
    end,
}

local function check(x, y, strength, count)
    probes, queries, reads = 0, 0, {}
    local bx, by, weight = N.beach({x=44, y=14}, 7)
    assert(bx == x and by == y and weight == strength)
    assert(probes == 13 and queries == count, "evaluate each distinct beach once")
    if count == 0 then
        assert(next(reads) == nil)
    else
        assert(reads.spear == 1 and reads.house == 1 and reads.gone == 1)
    end
end

near = {[42]={[17]=army(6)}, [45]={[17]=army(8)}, [55]={[23]=army(14)}}
check(42, 17, 16, 3)
-- The next search must see changed defenders and class improvements.
near[45][17], attack = army(6), 3
check(45, 17, 24, 3)
-- Equal columns, equal distance and strength. Keep the first shore.
sites[2], near[42][11] = {42,11}, army(6)
check(42, 17, 24, 3)
near[42][11] = {}
check(42, 11, 0, 3)
sites = {}
check(nil, nil, nil, 0)
print("Classic beach search checks passed")
