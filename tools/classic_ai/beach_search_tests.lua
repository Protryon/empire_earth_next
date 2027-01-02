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
    tile = function(x,y)
        for _,s in ipairs(sites) do
            if s[1]==x and s[2]==y+1 then return {sea=7,terrain=10} end
        end
        return {continent=8,terrain=0}
    end,
    area = function() return {category=1,id=13} end,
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
-- The apparent undefended beach is on a different island.
-- Both tiles have the same path id, even on the retry.
ai.area = function(x,y) return {category=1,id=y==11 and 25 or 13} end
check(42, 17, 24, 2)
ai.reach=function() return true end
assert(not N.same_island(42,11,42,17))
ai.reach=function() return false end
assert(N.same_island(42,17,55,23))
sites = {}
check(nil, nil, nil, 0)

-- The local bay is covered, a closer exposed beach belongs to
-- another island, and a wider approach reaches safe dry ground.
do
    local calls, far = 0, 0
    sites={{42,17},{60,30},{68,38}}
    ai.area=function(x) return {category=1,id=x==60 and 25 or 13} end
    ai.memory=function() return {} end
    ai.shore=function(x,y,opts)
        calls=calls+1
        assert(opts.sea==7 and opts.land==8)
        if opts.max==20 then return 42,17 end
        assert(opts.max==8)
        far=far+1
        if x==68 and y==38 then return 68,38 end
        return 60,30
    end
    local L={tx=44,ty=14,sea=7,destination=13,state="sail",order_t=8,site_x=42,site_y=17}
    local function safe(x) return x~=42 end
    assert(not N.beach({x=44,y=14},7,safe) and calls==13 and far==0)
    ai.used=function() return 75,100 end
    assert(not N.divert(L,safe) and calls==26 and far==0 and L.site_x==42 and L.order_t==8)
    ai.used=function() return 50,100 end
    assert(N.divert(L,safe) and L.site_x==68 and L.site_y==38 and L.order_t==nil)
    assert(L.water_x==68 and L.water_y==37 and far==12+24)
    far=0
    assert(N.beach({x=44,y=14},7,nil,true)==42 and far==0)
    ai.used=nil
end
-- Exploration rules still apply when the area information exists.
ai.tile=function() return {explored=false} end
ai.area=function() error("no geographical reads through fog") end
assert(not N.same_island(42,17,55,23))
print("Classic beach search checks passed")
