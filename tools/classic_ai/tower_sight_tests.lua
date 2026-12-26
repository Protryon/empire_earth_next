-- Live tower sightings can precede the building list by an update.
package.path = "data/ai/?.lua;" .. package.path
local G = require("lib.groups")
local observed, records, visible, scans = {}, {}, {}, 0
local function in_area(u, a)
    return not a or (u.x - a[1])^2 + (u.y - a[2])^2 <= a[3]^2
end
ai = {
    seen = function(f)
        assert(f.enemy and f.armed and f.category == "building")
        scans = scans + 1
        local ids = {}
        for _, id in ipairs(observed) do
            if not visible[id] or in_area(visible[id], f.near) then ids[#ids+1] = id end
        end
        return ids
    end,
    unit = function(id) return visible[id] end,
    memory = function(f)
        assert(f.buildings and f.near)
        local out = {}
        for _, m in ipairs(records) do
            if in_area(m, f.near) then out[#out+1] = m end
        end
        return out
    end,
    class = function(t)
        if t == "tower" then return {attack = 20, range = 700} end
    end,
    keys = function(spots)
        local ids = {}
        for i in ipairs(spots) do ids[#ids+1] = i end
        return ids
    end,
}
local function nearby(margin) return G.defences_near(20, 30, 15, margin) end
assert(#nearby() == 0)
observed = {1, 2, 3, 4, 5, 6}
visible = {
    {id=1, type="tower", x=20, y=30, attack=20, range=950},
    {id=2, type="b_wall_stone", x=17, y=30, attack=20, range=900},
    {id=3, type="aa_gun", x=24, y=30, attack=20, range=900},
    {id=4, type="b_gate_stone", x=19, y=30, attack=20, range=900},
    {id=5, type="fort", x=18, y=30, attack=20, range=100},
    -- 6 went out of sight before the unit read.
}
local first = nearby()
assert(#first == 1 and first[1].r == 9 + G.LEASH_MARGIN)
local tower = {id=1, type="tower", x=20, y=30}
records = {tower, {id=7, type="tower", x=30, y=30}, {id=8, type="missing", x=23, y=29}}
local both = nearby(1)
assert(#both == 2 and both[1].r == 10 and both[2].r == 8)
assert(G.defended(both, 10, 30) and not G.defended(both, 9, 30))
local stale = visible[1]
visible[1] = nil
local fog = nearby(0)
assert(#fog == 2 and fog[1].r == 7 and fog[2].r == 7)
assert(#G.defences_near(30, 30, 9) == 1)

-- Prefer the freshest safe spot. Test the boundary of the existing
-- fixed exclusion radius separately from the weapon's actual reach.
visible[1], observed, records = stale, {1, 6}, {}
local view = {enemies = {{player = 2, town_x = 81, town_y = 27}}}
local last = {x = 20 + G.TOWER_AVOID, y = 30, t = 40}
local mem = {gspots = {[2] = {{x = 60, y = 30, t = 30}, last}}}
local function target() return G.raid_place(view, mem, 2, -1, -1) end
scans = 0
assert(target() == 60 and scans == 1)
last.x = last.x + 1
assert(target() == last.x)
last.x, observed, records = 20, {}, {tower}
assert(target() == 60)
records = {}
assert(target() == 20)
observed, records = {1}, {{id=7, type="tower", x=60, y=30}}
assert(target() == 81)
mem.gspots[2], scans = {}, 0
assert(target() == 81 and scans == 0)
print("Classic visible and remembered tower tests passed")
