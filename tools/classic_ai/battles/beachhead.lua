-- An amphibious assault on a real Large Islands map. Privileged
-- calls only arrange the two armies. Orders use ordinary sight.
local G = require("landing_groups")
local S = require("landing_siege")
local N = require("landing_navy")
local map = require("island_site")
local M, spec = {}, {}
local LINE, GUN = "inf04_phalanx", "gun_siege04_catapult"
local SHIP, RIDER = "s04_bronze_transport", "cav03_horseman"
local TOWER, BOW = "b_guard_tower_bronze", "arch03_simple_bowman_flaming"

function M.configure(settings) spec = settings return M end
function M.init() ai.reflex{militia=false, danger=false} end
function M.micro() return {} end

local function xy(s, depth, across)
    return s.x + s.dx * depth - s.dy * across, s.y + s.dy * depth + s.dx * across
end

local function deploy(m)
    local a, b = map.site(1, 2), map.site(2, 1)
    if not a or not b or a.sea ~= b.sea or a.home == b.home then
        print("beach.skip no_pair")
        m.done = true
        return
    end
    m.a, m.b = a, b
    map.put(a, "b_dock", 0, 6)
    for i = 0, spec.hulls - 1 do map.put(a, SHIP, 2 + i // 5, i % 5 - 2) end
    for i = 0, spec.line + spec.guns - 1 do
        map.put(a, i < spec.line and LINE or GUN, -2 - (i // 5) % 5, i % 5 - 2)
    end
    local spacing = {-2, 2, -1, 1}
    for i = 1, spec.support do map.put(a, spec.cover, 1, spacing[i]) end
    -- Reveal the landing tile to the planner as in the convoy tests.
    map.put(b, "domestic_wolf", -2, 0)
    local gx, gy = xy(b, -spec.depth, 0)
    assert(ai.test_spawn(TOWER, gx, gy, 2), TOWER)
    for i = 0, spec.horses - 1 do
        local x, y = xy(b, -4 - i // 3, i % 3 - 1)
        assert(ai.test_spawn(RIDER, x, y, 2), RIDER)
    end
    for i = 0, spec.bows - 1 do
        local x, y = xy(b, -5 - i // 2, (i%2 == 0 and -2 or 2))
        assert(ai.test_spawn(BOW,x,y,2), BOW)
    end
    m.gx, m.gy = gx, gy
    print(string.format("beach.site x=%d y=%d tower=%d,%d sea=%d", b.x,b.y,gx,gy,b.sea))
end

local function company(m, ids, x, y, hold)
    m.army = {}
    local g = G.create(m.army, {role="army", task=hold and "defend" or "attack",
        x=x, y=y, radius=10, target=3-ai.me(), home_x=x, home_y=y})
    g.mission, g.phase, g.state = hold and 1 or 2, "task", "moving"
    G.add(m.army, g, ids)
    return g
end

local function start(m)
    local ids = ai.units{type={LINE,GUN}}
    local transports = N.transports("sea")
    assert(#ids == spec.line + spec.guns and #transports == spec.hulls, "incomplete troop deployment")
    if spec.support > 0 then
        m.ships = ai.units{type=spec.cover}
        assert(#m.ships == spec.support, "incomplete escort deployment")
        ai.take(m.ships)
    end
    ai.take(ids)
    local lift = N.manifest(ids, transports, "sea")
    assert(#ids == #lift.units and lift.missing == 0 and lift.excluded == 0, "insufficient lift")
    local plan, why = N.plan({x=m.gx, y=m.gy, player=2}, ids, lift.ships,
                              {site_x=m.b.x, site_y=m.b.y, crossing=true})
    if not plan then
        print("beach.stop reason=plan_"..why)
        m.done = true
        return
    end
    m.plan, m.passengers = plan, ids
    m.off = {}
end

local function cover(m, now)
    if not m.ships or now < (m.review or 0) then return end
    m.review = now + 3000
    local x, y = m.plan.water_x, m.plan.water_y
    local ids = ai.units{type=spec.cover}
    if #ids == 0 then return end
    local targets = ai.seen{enemy=true,armed=true,near={x,y,12}}
    for _, id in ipairs(ids) do
        local ship, best, priority = ai.unit(id)
        local r = (ship.range or 0) // 100
        for _, uid in ipairs(targets) do
            local u = ai.unit(uid)
            local d = (u.x-ship.x)^2+(u.y-ship.y)^2
            if d <= (r+1)^2 and ai.can_hurt(ship.type,u.type) and (not best or d < priority) then
                best, priority = uid, d
            end
        end
        if best then
            if ship.target ~= best or ship.action ~= "attack" then ai.attack({id},best) end
        elseif (ship.x-x)^2+(ship.y-y)^2 > 25 then
            ai.move({id},x,y,{forced=true})
        end
    end
end

local function landed(m, now)
    local plan = m.plan
    if plan.state ~= "unload" and plan.state ~= "ashore" then return end
    for _, id in ipairs(m.passengers) do
        if not m.off[id] then
            local u = ai.unit(id)
            if u and u.player == 1 and not u.inside and N.same_island(u.x, u.y, plan.site_x, plan.site_y) then
                m.off[id] = true
                print(string.format("beach.off ms=%d unit=%d gun=%d",now,id,u.type == GUN and 1 or 0))
            end
        end
    end
end

local function survivors(ids)
    local line, guns = 0, 0
    for _, id in ipairs(ids) do
        local u = ai.unit(id)
        if u and u.player == 1 and (u.hp or 0) > 0 then
            if u.type == GUN then guns = guns + 1 else line = line + 1 end
        end
    end
    return line, guns
end

local function defend(view, m)
    if not m.guard then
        local tower = ai.units{type=TOWER}[1]
        if not tower then return end
        local u, guards = ai.unit(tower), ai.units{type={RIDER,BOW}}
        assert(#guards == spec.horses + spec.bows, "incomplete defense")
        m.guard = tower
        if #guards > 0 then company(m, guards, u.x, u.y, true) end
        print(string.format("beach.guard tower=%d x=%d y=%d hp=%d range=%d", tower,u.x,u.y,u.hp,u.range))
    end
    if m.army then G.step(view, m.army, 0, true, S) end
    local u = ai.unit(m.guard)
    local hp, n = u and math.max(0, u.hp) or 0, #ai.units{type={RIDER,BOW}}
    if hp ~= m.hp or n ~= m.n or view.time >= (m.report or 0) then
        print(string.format("beach.defense ms=%d hp=%d guards=%d",view.time,hp,n))
        m.hp, m.n, m.report = hp, n, view.time+15000
    end
end

function M.step(view, m)
    if m.done then return {} end
    G.committed = {}
    if ai.me() == 2 then defend(view, m) return {} end
    if not m.a then deploy(m) return {} end
    if not m.plan then start(m) end
    if m.done then return {} end
    cover(m, view.time)
    if not m.arrival then
        local code, out = N.landing_step(m.plan)
        landed(m, view.time)
        if code == "aborted" or (not code and view.time >= spec.latest) then
            print(string.format("beach.stop ms=%d reason=%s", view.time, tostring(out or "timeout")))
            m.done = true
        elseif code == "landed" then
            m.arrival, m.ids = view.time, out
            local g = company(m, out, m.gx, m.gy, false)
            g.same_land = true
            local line, guns = survivors(out)
            print(string.format("beach.land ms=%d line=%d guns=%d",view.time,line,guns))
        end
    end
    if m.arrival then
        G.step(view, m.army, 0, true, spec.siege == 1 and S or nil)
        local t = view.time - m.arrival
        for _, s in ipairs({30, 90, 300}) do
            if t >= s*1000 and not m["seen"..s] then
                m["seen"..s] = true
                local line, guns = survivors(m.ids)
                local ships = spec.support > 0 and #ai.units{type=spec.cover} or 0
                print(string.format("beach.follow ms=%d at=%d line=%d guns=%d ships=%d",view.time,s,line,guns,ships))
                if s == 300 then m.done = true end
            end
        end
    end
    return {}
end

return M
