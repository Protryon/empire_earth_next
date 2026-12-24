-- TEST ONLY: what no ordinary game of the computer players reaches (tools/sim_oracle.py crossings plays it): troops loaded
-- into ships, space transports and helicopters, carried over and unloaded at the enemy's shore, a battle of the big
-- ships, and the units' powers. Needs the test folder as EE_AI_SCRIPTS and EE_AI_TEST_SPAWN=1.
--
-- Both computer players run it against each other, with the same plan. The map says which one: a shore on space or on
-- the sea. Nothing is built or trained; every unit is made by ai.test_spawn, and every order is an ordinary command.
--   from 5 s     both towns' shores are looked for, a ring of tiles at a time
--   then         troops and their carriers; loaded; sent over; a carrier that is empty again fetches a second load
--   from 40 s    the casters at the enemy's town, one power after the other
--   from 250 s   the fleets, one against the other (the crossings are over: a fleet would sink a transport)
-- `crossings.*` lines go to the trace. The tool counts them.
--
-- A plan's casts: the caster's class, the power, what it is cast on and that unit's class. "foe" and "own" are units
-- made for it, "building" the enemy's nearest, "ground" the nearest tile where the class can stand (a volcano: with
-- nobody about), "wet" the water or space at the shore. `crowd`: soldiers stand on the place once the order is given.
-- `price`: it costs this much gold and no power. `after`: not before this time (the hurricane would sink the
-- transports, and the fleets its caster: it comes between them). `home`: at the own shore. `guard`: eight of these
-- come with it (the other side's stragglers killed the caster). A caster that dies before it has cast is replaced,
-- three times.
--
-- Two powers are in no plan: the flaming arrows and the pilum, both of early epochs.
local PLANS = {
    space = {
        terrain = {[12] = true},
        carriers = {"sp15_space_transport"},
        troops = {"inf15_watchman", "inf15_watchman", "inf15_watchman", "inf15_watchman", "tank15_dune_patrol", "mech_apollo"},
        fleet = {"sp15_capital_ship", "x_capital_ship_yamato", "sp15_space_carrier", "sp15_space_corvette",
            "sp15_space_corvette", "sp15_space_fighter", "sp15_space_fighter"},
        special = {"sp15_capital_ship", "capital_ship_weapon"},
        casts = {
            {"mech_apollo", "pulse_cannon", "building"}, {"mech_apollo", "shield_battery", "own", "inf15_watchman"},
            {"mech_hades", "nano_virus", "foe", "mech_minotaur"}, {"mech_hades", "time_warp", "own", "inf15_watchman"},
            {"mech_hades", "teleport", "ground"}, {"mech_tempest", "anti_matter_storm", "building"},
            {"mech_tempest", "inferno", "building"}, {"x_riot_police", "mind_control_riot_police_ability", "building"},
            {"inf15_cyber_ninja", "logic_bomb_cyber_ninja_ability", "building"}, {"prophet", "meteor_storm", "wet"},
        },
    },
    sea = {
        terrain = {[1] = true, [10] = true},
        carriers = {"s10_atomic_age_transport", "a_helicopterxprt12_chinook_transport_12"},
        troops = {"inf10_doughboy", "inf10_doughboy", "inf10_doughboy", "inf10_doughboy", "inf10_sas_explosive_expert", "priest"},
        fleet = {"s10_dreadnought_battleship", "s10_cruiser", "s10_good_hope_frigate", "s10_good_hope_frigate",
            "s10_u_boat", "s10_u_boat"},
        casts = {
            {"prophet", "zzzvolcano", "ground", "volcano", crowd = "inf10_doughboy"},
            {"prophet", "zzzfire_calamity", "building"}, {"prophet", "zzzplague", "foe", "inf10_doughboy"},
            {"h_marius_heal_conscript", "conscription_spell", "own", "citizen", price = 25},
            {"inf10_sas_explosive_expert", "sas_explosive_bomb", "building"},
            {"inf10_radio_man", "call_for_paratroopers", "ground", "inf10_doughboy"},
            {"prophet", "zzzfamine_leprosy", "building"}, {"prophet", "zzzearthquake", "building"},
            {"prophet", "zzzhurricane", "wet", after = 242000, home = true, guard = "inf10_doughboy"},
        },
    },
}
local MAX_RING = 45

local P = {}

local function say(what, ...)
    print(string.format("crossings." .. what, ...))
end

-- the ids of `kinds`' own units that no part of the plan has yet
local function fresh(mem, kinds)
    local out = {}
    for _, id in ipairs(ai.units{type = kinds}) do
        if not mem.used[id] then
            mem.used[id] = true
            out[#out + 1] = id
        end
    end
    return out
end

local function alive(ids)
    local out = {}
    for _, id in ipairs(ids) do
        if ai.unit(id) ~= nil then
            out[#out + 1] = id
        end
    end
    return out
end

-- one ring of tiles round a town: the first land tile beside the water (or space), and beyond it open water, three
-- tiles from anything else
local function look(s, wet)
    local function is_wet(x, y)
        local t = ai.test_tile(x, y)
        return t ~= nil and wet[t.terrain] == true
    end
    local function open(x, y)
        for dx = -3, 3, 3 do
            for dy = -3, 3, 3 do
                if not is_wet(x + dx, y + dy) then
                    return false
                end
            end
        end
        return true
    end
    s.ring = s.ring + 1
    local r = s.ring
    for k = -r, r do
        for _, p in ipairs({{k, -r}, {r, k}, {-k, r}, {-r, -k}}) do
            local x, y = s.x + p[1], s.y + p[2]
            local t = ai.test_tile(x, y)
            if t ~= nil and wet[t.terrain] and s.land_x ~= nil and s.deep_x == nil and open(x, y) then
                s.deep_x, s.deep_y = x, y
            elseif t ~= nil and not wet[t.terrain] and t.continent ~= 0 and s.land_x == nil then
                for _, d in ipairs({{1, 0}, {0, 1}, {-1, 0}, {0, -1}}) do
                    if is_wet(x + d[1], y + d[2]) and is_wet(x + 2 * d[1], y + 2 * d[2]) then
                        s.land_x, s.land_y, s.wet_x, s.wet_y = x, y, x + 2 * d[1], y + 2 * d[2]
                        break
                    end
                end
            end
        end
    end
    return s.deep_x ~= nil or r >= MAX_RING
end

local function find_shores(mem, foe)
    if mem.plan == nil then
        -- the towns' surroundings say what lies round this map's land
        local w = ai.map()
        for y = 0, w.height - 1, 8 do
            for x = 0, w.width - 1, 8 do
                local t = ai.test_tile(x, y)
                if t ~= nil and t.terrain == 12 then
                    mem.plan = "space"
                end
            end
        end
        mem.plan = mem.plan or "sea"
        mem.shores = {}
        for _, id in ipairs({ai.me(), foe}) do
            local x, y = ai.test_town(id)
            mem.shores[#mem.shores + 1] = {x = x, y = y, ring = 2}
        end
        return
    end
    local wet = PLANS[mem.plan].terrain
    for _, s in ipairs(mem.shores) do
        for _ = 1, 3 do
            if not s.done then
                s.done = look(s, wet)
            end
        end
    end
    if mem.shores[1].done and mem.shores[2].done then
        mem.found = true
        for k, s in ipairs(mem.shores) do
            say("shore %d plan=%s town=%d,%d land=%s,%s deep=%s,%s", k, mem.plan, s.x, s.y, tostring(s.land_x),
                tostring(s.land_y), tostring(s.deep_x), tostring(s.deep_y))
            assert(s.deep_x ~= nil, "no shore found")
        end
    end
end

-- a crossing: made -> loading -> sailing -> landed, then once more from the enemy's shore with what still lives
local function crossing_step(view, plan, c, mem)
    if c.state == "made" then
        c.ship = fresh(mem, c.kind)[1]
        c.troops = fresh(mem, plan.troops)
        if c.ship == nil then
            say("missing %s", c.kind)
            c.state = "over"
            return
        end
        ai.take({c.ship})
        ai.take(c.troops)
        c.state = "load"
    end
    local ship = ai.unit(c.ship)
    if ship == nil then
        if c.state ~= "over" then
            say("lost %s in %s", c.kind, c.state)
            c.state = "over"
        end
        return
    end
    c.troops = alive(c.troops)
    if c.state == "load" then
        local code, reason, n = ai.load(c.troops, c.ship)
        say("load %s trip=%d of=%d result=%s reason=%s n=%s", c.kind, c.trip, #c.troops, tostring(code), tostring(reason),
            tostring(n))
        c.state, c.since = "loading", view.time
    elseif c.state == "loading" then
        if (ship.cargo or 0) >= #c.troops or (view.time - c.since > 25000 and (ship.cargo or 0) > 0) then
            local to = mem.shores[c.trip == 1 and 2 or 1]
            local code, reason = ai.unload({c.ship}, to.land_x, to.land_y)
            c.cargo = ship.cargo
            say("loaded %s trip=%d cargo=%d at=%d,%d to=%d,%d result=%s reason=%s", c.kind, c.trip, ship.cargo, ship.x, ship.y,
                to.land_x, to.land_y, tostring(code), tostring(reason))
            c.state, c.since = "sailing", view.time
        elseif view.time - c.since > 40000 then
            say("not_loaded %s trip=%d", c.kind, c.trip)
            c.state = "over"
        end
    elseif c.state == "sailing" then
        if (ship.cargo or 0) == 0 then
            say("landed %s trip=%d cargo=%d at=%d,%d after=%d", c.kind, c.trip, c.cargo, ship.x, ship.y, view.time - c.since)
            if c.trip == 1 then
                c.trip, c.state, c.since = 2, "ashore", view.time
            else
                c.state = "over"
            end
        elseif view.time - c.since > 180000 then
            say("not_landed %s trip=%d cargo=%d at=%d,%d", c.kind, c.trip, ship.cargo, ship.x, ship.y)
            c.state = "over"
        elseif c.x == ship.x and c.y == ship.y then
            -- it lies still with its troops: once more, a few seconds after it stopped
            c.still = c.still + 1
            if c.still % 6 == 0 then
                local to = mem.shores[c.trip == 1 and 2 or 1]
                ai.unload({c.ship}, to.land_x, to.land_y)
            end
        else
            c.x, c.y, c.still = ship.x, ship.y, 0
        end
    elseif c.state == "ashore" and view.time - c.since > 6000 then
        c.state = #c.troops > 0 and "load" or "over"
    end
end

-- one power after the other: the caster made at the enemy's town (or shore), then its order, given again when nothing
-- comes of it, until its power falls
local CAST_TIME = 14000

local function cast_target(entry, u, foe, shore, try)
    local on, class = entry[3], entry[4]
    if on == "wet" then
        if try > 1 then
            return shore.deep_x, shore.deep_y
        end
        return shore.wet_x, shore.wet_y
    elseif on == "building" then
        return ai.seen{player = foe, category = "building", near = {u.x, u.y, 25}}[1]
    elseif on == "foe" then
        return ai.seen{player = foe, type = class, near = {u.x, u.y, 15}}[1]
    elseif on == "own" then
        for _, id in ipairs(ai.units{type = class, near = {u.x, u.y, 15}}) do
            if id ~= u.id then
                return id
            end
        end
        return nil
    end
    for r = 2, class == "volcano" and 14 or 8 do
        for dy = -r, r do
            for dx = -r, r, (dy == -r or dy == r) and 1 or 2 * r do
                local near = {u.x + dx, u.y + dy, 5}
                if ai.can_place(class or "inf15_watchman", u.x + dx, u.y + dy)
                    and (class ~= "volcano" or #ai.units{near = near} + #ai.seen{near = near} == 0) then
                    return u.x + dx, u.y + dy
                end
            end
        end
    end
end

local function cast_step(view, mem, foe, plan)
    local c = mem.cast
    local entry = plan.casts[c.at]
    if entry == nil then
        return
    end
    local there = mem.shores[entry.home and 1 or 2]
    local caster, power, on, class = entry[1], entry[2], entry[3], entry[4]
    if c.since == nil and view.time < (entry.after or 0) then
        return
    end
    if c.since == nil then
        c.deaths = c.deaths or 0
        c.since, c.id, c.before, c.try, c.astray, c.crowd, c.stock = view.time, nil, nil, 0, 0, nil, nil
        local x, y = there.x + 6, there.y + (c.at % 5) - 2
        if on == "wet" then
            x, y = there.land_x, there.land_y
        end
        ai.test_spawn(caster, x, y)
        for k = 1, entry.guard ~= nil and c.deaths == 0 and 8 or 0 do
            ai.test_spawn(entry.guard, x + k % 3 - 1, y + k // 3 - 1)
        end
        if on == "foe" or on == "own" then
            ai.test_spawn(class, x + 2, y + 1, on == "foe" and foe or ai.me())
        end
        return
    end
    c.id = c.id or fresh(mem, caster)[1]
    local u = c.id and ai.unit(c.id)
    local stock = view.stock.gold
    if u ~= nil and entry.price ~= nil and c.stock ~= nil and stock <= c.stock - entry.price then
        say("cast %s by=%s gold=%d->%d on=%s", power, caster, c.stock, stock, c.on)
        c.at, c.since, c.stock, c.deaths = c.at + 1, nil, nil, nil
    elseif c.id ~= nil and u == nil and c.deaths < 3 then
        -- killed before it cast: another one
        c.deaths, c.since = c.deaths + 1, nil
    elseif u == nil or u.power == nil then
        say("no_caster %s by=%s id=%s", power, caster, tostring(c.id))
        c.at, c.since, c.deaths = c.at + 1, nil, nil
    elseif c.before ~= nil and u.power < c.before then
        say("cast %s by=%s power=%d->%d on=%s", power, caster, c.before, u.power, c.on)
        c.at, c.since, c.deaths = c.at + 1, nil, nil
    elseif view.time - c.since >= 2000 + c.try * CAST_TIME then
        c.try = c.try + 1
        if c.try > (on == "wet" and 5 or 2) then
            say("not_cast %s by=%s power=%d at=%d,%d action=%s last=%s", power, caster, u.power, u.x, u.y, tostring(u.action),
                c.last)
            c.at, c.since, c.deaths = c.at + 1, nil, nil
            return
        end
        local target, y = cast_target(entry, u, foe, there, c.try)
        if target == nil and c.astray < 4 then
            -- nothing to cast on in sight: the way back to the town, and another look
            c.astray, c.try, c.since = c.astray + 1, c.try - 1, c.since + 4000
            if on == "foe" or on == "own" then
                -- the one made for it has died: another one
                ai.test_spawn(class, u.x + 1, u.y + 1, on == "foe" and foe or ai.me())
            end
            ai.move({c.id}, there.x + 5, there.y + 3)
            return
        end
        local code, reason
        if target ~= nil and y ~= nil then
            code, reason = ai.cast({c.id}, power, target, y)
            if entry.crowd ~= nil then
                -- the order is given: now soldiers stand on the place
                for k = 0, 2 do
                    ai.test_spawn(entry.crowd, target + k - 1, y)
                end
                c.crowd = {target, y}
            end
        elseif target ~= nil then
            code, reason = ai.cast({c.id}, power, target)
        end
        c.stock = stock
        c.before, c.on = u.power, string.format("%s:%s,%s", on, tostring(target), tostring(y))
        c.last = string.format("%s/%s on=%s", tostring(code), tostring(reason), c.on)
    else
        c.before = math.max(c.before or 0, u.power)
        if c.crowd ~= nil then
            say("crowd %s at=%d,%d action=%s there=%d", power, c.crowd[1], c.crowd[2], tostring(u.action),
                #ai.units{type = entry.crowd, near = {c.crowd[1], c.crowd[2], 1}})
            c.crowd = nil
        end
    end
end

local function fleet_step(view, mem, foe, plan)
    local f = mem.fleet
    local own, other = mem.shores[1], mem.shores[2]
    if f == nil then
        mem.fleet = {since = view.time, ids = {}}
        for k, kind in ipairs(plan.fleet) do
            ai.test_spawn(kind, own.deep_x + k % 3, own.deep_y + k // 3)
        end
        return
    end
    if f.made == nil then
        f.ids = fresh(mem, plan.fleet)
        f.made = #f.ids
        ai.take(f.ids)
        ai.stance(f.ids, 5)
        say("fleet made=%d of=%d", #f.ids, #plan.fleet)
        ai.move(f.ids, other.deep_x, other.deep_y)
        return
    end
    f.ids = alive(f.ids)
    if #f.ids == 0 or view.time % 3000 >= 1000 then
        return
    end
    local lead = ai.unit(f.ids[1])
    local target = ai.seen{player = foe, type = plan.fleet, near = {lead.x, lead.y, 30}, limit = 1}[1]
    if target ~= nil then
        ai.attack(f.ids, target)
        f.attacks = (f.attacks or 0) + 1
        if plan.special ~= nil and not f.special then
            for _, id in ipairs(f.ids) do
                local u = ai.unit(id)
                if u.type == plan.special[1] and (u.power or 0) >= (f.power or 0) then
                    f.power, f.caster = u.power, id
                    ai.cast({id}, plan.special[2], target)
                elseif id == f.caster and u.power < f.power then
                    say("cast %s by=%s power=%d->%d", plan.special[2], u.type, f.power, u.power)
                    f.special = true
                end
            end
        end
    end
    if view.time - f.since > 60000 and not f.told then
        f.told = true
        local hurt = 0
        for _, id in ipairs(f.ids) do
            local u = ai.unit(id)
            hurt = hurt + (u.hp < u.hp_max and 1 or 0)
        end
        say("battle left=%d of=%d hurt=%d attacks=%d", #f.ids, f.made, hurt, f.attacks or 0)
    end
end

function P.step(view, mem)
    if view.time < 5000 or view.town_x < 0 then
        return {}
    end
    local foe = 5 - ai.me()
    mem.used = mem.used or {}
    if not mem.found then
        find_shores(mem, foe)
        return {}
    end
    local plan = PLANS[mem.plan]
    if mem.crossings == nil then
        mem.crossings = {}
        mem.cast = {at = 1}
    end
    local n = #mem.crossings
    local last = mem.crossings[n]
    if n < #plan.carriers and (last == nil or last.state ~= "made") then
        -- the first carrier waits on the water, the second (it flies) beside the troops
        local s = mem.shores[1]
        local x, y = s.wet_x, s.wet_y
        if n > 0 then
            x, y = s.land_x, s.land_y
        end
        ai.test_spawn(plan.carriers[n + 1], x, y)
        for k, kind in ipairs(plan.troops) do
            ai.test_spawn(kind, s.land_x + k % 3 - 1, s.land_y + k // 3 - 1)
        end
        mem.crossings[n + 1] = {kind = plan.carriers[n + 1], state = "made", trip = 1}
        return {}
    end
    for _, c in ipairs(mem.crossings) do
        crossing_step(view, plan, c, mem)
    end
    if view.time >= 40000 then
        cast_step(view, mem, foe, plan)
    end
    if view.time >= 250000 then
        fleet_step(view, mem, foe, plan)
    end
    return {}
end

return P
