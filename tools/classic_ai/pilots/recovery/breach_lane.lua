-- Test-only assault for breach_probe.py. Both seats run this fixture.
-- Use the ordinary group step for the attackers. The defenders have
-- their normal tower weapons and no scripted repairs or reinforcements.
local G = require("lib.groups")
local siege = PROBE_CONTROLLER
local M = {}
local guns, foot, depth, task, guards, goal, riders, split, layout, improve = PROBE_SETTING
-- Range takes time to research. Hold the attackers off the map
-- until the defenders have finished paying for the improvement.
local delay = improve and 120000 or 0
-- Keep the starting formation outside the improved tower's reach.
local offset = improve and 2 or 0
local pursuit = layout == "pursuit"
local cavalry_at = (pursuit and 18000 or 40000) + delay
local cat, spear = "gun_siege04_catapult", "inf02_spearman"
local wall, tower = "b_wall_bronze", "b_guard_tower_bronze"
local half = 7

function M.init()
    ai.reflex{militia = false, danger = false}
end

local function land(x, y)
    local t = ai.test_tile(x, y)
    return t and t.continent > 0 and t.terrain ~= 1 and t.terrain ~= 10 and t.terrain ~= 9 and t.terrain ~= 12
end

-- Check the same sites in all versions, including inside and outside
-- the wall and all formation sizes. Reject both towns' starting areas.
local function site(x, y)
    for player = 1, 2 do
        local a, b = ai.test_town(player)
        if math.abs(x-a) < half+4 and math.abs(y-b) < 17 then return false end
    end
    for _, dy in ipairs({0, 10, -10, 13, -6, 5}) do
        if not land(x,y+dy) then return false end
    end
    for dx = -half, half do
        if not land(x+dx, y) then return false end
        if layout == "double" and not land(x+dx, y-7) then return false end
    end
    for dy = -12, 13 + offset do
        local width = dy >= 10 and 3 or (math.abs(dy) == 4 and 2 or 1)
        for dx = -width, width do
            if not land(x+dx, y+dy) then return false end
        end
    end
    if not ai.reach(x, y-12, x, y+13+offset) then return false end
    if not pursuit then return true end
    -- Only the retreat destination must fit behind the starting
    -- formation. Keep it reachable and away from either town.
    for _, dy in ipairs({22, 21, 20, 19}) do
        for _, dx in ipairs({0, 1, -1, 2, -2, 3, -3}) do
            local hx, hy = x+dx, y+dy
            local ok = land(hx, hy)
            for player = 1, 2 do
                local a, b = ai.test_town(player)
                if math.abs(hx-a) < 8 and math.abs(hy-b) < 8 then ok = false end
            end
            if ok and ai.reach(x, y+13+offset, hx, hy) then return true, hx, hy end
        end
    end
    return false
end

local function prepare(mem)
    mem.scan = (mem.scan or 0) + 1
    for x = 28 + (mem.scan-1)*6, 33 + (mem.scan-1)*6 do
        for y = 27, 78 do
            local found, hx, hy = site(x, y)
            if found then
                mem.x, mem.y = x, y
                mem.hx, mem.hy = hx, hy
                print(string.format("breach.geometry x=%d y=%d half=%d", x, y, half))
                return
            end
        end
    end
    if mem.scan == 10 then error("no suitable dry approach") end
end

local function place_fort(x, y)
    for i = -half, half do assert(ai.test_spawn(wall, x+i, y, 2)) end
    if layout == "double" then
        for i = -half, half do assert(ai.test_spawn(wall, x+i, y-7, 2)) end
    end
    for i = 1, guards do
        local back = (layout == "double" or layout == "layer") and i == 2
        assert(ai.test_spawn(tower, x+(i == 1 and 2 or -2), y+(back and -depth or depth), 2))
    end
    if goal == 1 then assert(ai.test_spawn("b_settlement", x, y-10, 2)) end
end

local function place_attack(x, y)
    y = y + offset
    -- A single gun, one tile beyond firing distance, directly in
    -- line with the upgraded tower. Infantry start behind the gun.
    if layout == "axis" then
        assert(guns == 1 and ai.test_spawn(cat, x+2, y+10, 1))
        y = y+1
    else
        for i = 1, guns do assert(ai.test_spawn(cat, x+i-1-guns//2, y+13, 1)) end
    end
    for i = 1, foot do
        local dx = (i-1)%7-3
        assert(ai.test_spawn(spear, x+dx, y+10+(i-1)//7, 1))
    end
end

local function describe_sites()
    for _, id in ipairs(ai.units{category = "building"}) do
        local u = ai.unit(id)
        if u.type == wall or u.type == tower or u.type == "b_settlement" then
            assert(u.built)
            print(string.format("breach.site id=%d class=%s at=%d,%d hp=%d range=%d",
                id, u.type, u.x, u.y, u.hp, u.range or 0))
        end
    end
end

local function form(mem, now)
    local ids = ai.units{type = cat}
    local soldiers = ai.units{type = spear}
    assert(#ids == guns and #soldiers == foot, "bad formation")
    for _, id in ipairs(soldiers) do ids[#ids+1] = id end
    for _, id in ipairs(ids) do
        local u = assert(ai.unit(id))
        assert(land(u.x, u.y), "starting tile")
        print(string.format("breach.member id=%d class=%s at=%d,%d hp=%d", id, u.type, u.x, u.y, u.hp))
    end
    local function group(units)
        return G.create(mem, {task = task, role = task == "attack" and "army" or task, target = 2,
                              units = units, x = mem.x, y = mem.y-12})
    end
    local extra = {}
    if split == 1 or split == 2 then
        for _ = 1, 7 do extra[#extra+1] = table.remove(ids, guns+1) end
        if split == 1 then mem.second = group(extra).id end
    end
    local g = group(ids)
    -- Put home behind the gun on this approach. In the other
    -- drills the random starting town can lie beyond the wall.
    if pursuit then
        g.home_x, g.home_y = mem.hx, mem.hy
        print(string.format("breach.home at=%d,%d", mem.hx, mem.hy))
    end
    if split == 2 then mem.second = group(extra).id end
    if mem.second then
        print(string.format("breach.support group=%d foot=%d", mem.second, #extra))
    end
    mem.party, mem.start = g.id, now
    mem.previous, mem.crossed, mem.through = {}, {}, {}
    print(string.format("breach.formed group=%d n=%d task=%s", g.id, #g.units+#extra, task))
    if layout == "rush" or pursuit then
        -- The infantry have already gone forward. Start giving the
        -- group orders once a soldier actually takes damage.
        assert(ai.move(soldiers, mem.x, mem.y+2, {forced=true}) == "ok")
        mem.rush = {}
        for _, id in ipairs(soldiers) do mem.rush[id] = ai.unit(id).hp end
    end
end

local function crossing(mem, g, now)
    local beyond, arrived = 0, 0
    for _, id in ipairs(g.units) do
        local u = ai.unit(id)
        if u then
            local x, y = u.x-mem.x, u.y-mem.y
            local last = mem.previous[id]
            if y < 0 and last and last >= 0 and not mem.crossed[id] then
                mem.crossed[id] = true
                print(string.format("breach.cross id=%d across=%d", id, x))
            end
            mem.previous[id] = y
            if y <= -2 then beyond = beyond + 1 end
            if y <= -6 and math.abs(x) <= 6 then
                arrived = arrived + 1
                if not mem.through[id] then
                    mem.through[id] = true
                    print(string.format("breach.through id=%d at=%d,%d", id, u.x, u.y))
                end
            end
        end
    end
    if now >= (mem.next_sample or 0) then
        mem.next_sample = now + 5000
        print(string.format("breach.sample group=%d alive=%d beyond=%d arrived=%d", g.id, #g.units, beyond, arrived))
    end
end

-- A delayed sortie from the outside of the wall. Use a visible gun
-- if one is available, otherwise the Horsemen acquire normally.
local function sortie(mem)
    local ids = ai.units{type = "cav03_horseman"}
    if #ids == 0 then return end
    assert(#ids == riders)
    local gun = ai.seen{enemy = true, type = cat, limit = 1}[1]
    if gun then assert(ai.attack(ids, gun) == "ok") end
    print(string.format("breach.sortie n=%d target=%d", #ids, gun or 0))
    mem.sent = true
end

function M.step(view, mem)
    if ai.me() == 2 then
        if improve and not mem.improved then
            local id = ai.units{type=tower, built=true, limit=1}[1]
            if id then
                assert(ai.improve(id, 11) == "ok", "tower range upgrade failed")
                mem.improved = true
            end
        end
        if view.time >= 16500 + delay and not mem.ready then
            assert(not improve or mem.improved, "missing range order")
            describe_sites()
            mem.ready = true
        end
        if riders > 0 and view.time >= cavalry_at and not mem.sent then sortie(mem) end
    elseif not mem.x then
        if (mem.scan or 0) < 10 then prepare(mem) end
    elseif view.time >= 14000 and not mem.placed then
        place_fort(mem.x, mem.y)
        if not improve then place_attack(mem.x, mem.y) end
        mem.placed = true
    elseif improve and mem.placed and not mem.deployed and view.time >= 14000 + delay then
        place_attack(mem.x, mem.y)
        mem.deployed = true
    elseif mem.placed and view.time >= 18000 + delay then
        if not mem.party then form(mem, view.time) end
        if mem.rush then
            for _, id in ipairs(mem.groups[mem.party].units) do
                local u = ai.unit(id)
                if mem.rush[id] and (not u or u.hp < mem.rush[id]) then
                    print(string.format("breach.wounded id=%d hp=%d", id, u and u.hp or 0))
                    mem.rush = nil
                    break
                end
            end
            if mem.rush then return {} end
        end
        if riders > 0 and view.time >= cavalry_at and not mem.sent then
            for i = 1, riders do
                local x = mem.x + (i-1)%3 - 1
                local y = mem.y + (pursuit and 7 or 5) + (i-1)//3
                assert(land(x, y) and ai.test_spawn("cav03_horseman", x, y, 2))
            end
            mem.sent = true
        end
        -- Classic clears the militia and tactic commitments every
        -- strategy step. Otherwise a guard sent to intercept one rider
        -- can stay unavailable for the rest of this drill.
        G.committed = {}
        for _, e in ipairs(ai.events()) do
            if e.kind == "attacked" and e.attacker then
                local u, by = ai.unit(e.unit), ai.unit(e.attacker)
                if u and by and by.player ~= ai.me() and by.armed
                        and (u.type == cat or by.category == "building") then
                    view.guard_hits = view.guard_hits or {}
                    view.guard_hits[e.unit] = e.attacker
                end
            end
        end
        G.step(view, mem, nil, true, siege)
        local g = mem.groups[mem.party]
        -- A single return to the same objective after a successful
        -- retreat. No reinforcements and no changes to enemy orders.
        if pursuit and g and g.task == "defend" and not mem.retried then
            mem.ready_at = mem.ready_at or view.time+30000
            if view.time >= mem.ready_at then
                g.task, g.x, g.y = task, mem.x, mem.y-12
                g.target, g.radius, g.state = 2, 0, "moving"
                g.aims, g.way_t = {}, 0
                mem.retried = true
                print(string.format("breach.retry group=%d n=%d", g.id, #g.units))
            end
        end
        if mem.second then
            local living = {}
            for _, party in ipairs(G.all(mem)) do
                for _, who in ipairs(party.units) do living[#living+1] = who end
            end
            g = {id=mem.party, units=living}
        end
        if g then crossing(mem, g, view.time) end
    end
    return {}
end

return M
