-- A real convoy on an unedited Large Islands map. Only deployment
-- and final scoring inspect the fixture. Neither side sees through fog.
local map = require("island_site")
local A = require("airlift")
local N, spec
local M = {}
local TANK = "tank12_m1a1"
local SHIP = "s10_atomic_age_transport"
local LIFT = "a_helicopterxprt12_chinook_transport_12"
local AIRPORT = "b_airport"
local CARRIER = "s11_enterprise_aircraft_carrier"
local OBSERVER = "a_helicopter_apache_longbow_12"
local CRUISER = "s10_cruiser"

function M.configure(settings)
    spec = settings
    N = spec.version == "prior" and require("fleet_prior") or require("fleet_current")
    return M
end

function M.init() ai.reflex{militia=false, danger=false} end
function M.micro() return {} end

local function deploy(m)
    local a, b = map.site(1, 2), map.site(2, 1)
    if not a or not b or a.sea ~= b.sea or a.home == b.home then
        print("wave.skip no_pair")
        m.done = true
        return
    end
    map.put(a, "b_dock", 0, 6)
    if spec.spotter == 1 then map.put(a, OBSERVER, -2, 0) end
    for i = 0, spec.vessels-1 do map.put(a, SHIP, 2+i//5, i%5-2) end
    for i = 0, spec.hulls-1 do map.put(a, LIFT, -1-i//5, i%5-2) end
    map.put(b, "domestic_wolf", -3, 0)
    for i = 0, spec.n-1 do map.put(a, TANK, -3-(i//5)%4, i%5-2) end
    if spec.patrol == 1 then
        assert(ai.test_spawn(AIRPORT, b.x-7*b.dx, b.y-7*b.dy, 2), AIRPORT)
    else
        local sea = spec.defense == "subs" or spec.defense == "battleships"
        local d = sea and 3 or -4
        for i = 1, spec.batteries do
            local w = -((spec.batteries-1)*3)//2 + (i-1)*3
            assert(ai.test_spawn(spec.defender, b.x+b.dx*d-b.dy*w, b.y+b.dy*d+b.dx*w, 2), spec.defender)
        end
    end
    if spec.cover == "airport" or spec.cover == "relay" then
        map.put(a, AIRPORT, -9, 4)
        if spec.cruisers == 1 then
            map.put(a, CRUISER, 1, -1)
            map.put(a, CRUISER, 1, 1)
        end
    elseif spec.cover == "carrier" then
        map.put(b, CARRIER, 3, 0)
    elseif spec.cover == "trident" or spec.cover == "pair" then
        for i = 1, spec.support do map.put(b, spec.escort, 11, i == 1 and 2 or -2) end
    elseif spec.cover == "flank" then
        map.put(b, spec.escort, 5, 6)
        map.put(b, spec.escort, 5, -6)
    elseif spec.advance ~= "beach" then
        for i = 1, spec.support do map.put(a, spec.escort, 1, i == 1 and 1 or -1) end
    elseif spec.cover == "cruiser" then
        map.put(b, spec.escort, 2, 1)
    elseif spec.cover ~= "none" then
        map.put(b, spec.escort, 2, 1)
        map.put(b, spec.escort, 2, -1)
    end
    m.a, m.b = a, b
    m.escorts, m.deployed = {}, 0
end

local function train(base, name, n)
    local code, why, paid = ai.train(base, name, n)
    assert(code == "ok" and paid == n, name .. " " .. tostring(why))
end

-- Interceptors need a functioning airfield and fuel. Deploying them
-- in the air without a home would disable their return flight.
local function defend(now, m)
    if spec.defense == "none" then return end
    if spec.patrol == 1 and not m.training then
        local base = ai.units{type=AIRPORT}[1]
        if not base then return end
        train(base, spec.defender, spec.batteries)
        m.training = true
    end
    local ids = ai.units{type=spec.defender}
    if #ids == spec.batteries and not m.present then
        m.present = true
        print("wave.defense ready")
    end
    -- Strike aircraft can already sortie against a carrier offshore
    -- while the convoy is loading. Marshal before that engagement.
    local launch = spec.defense == "strike" and spec.wait - 30000 or spec.wait
    if spec.patrol == 1 and not m.patrol and now >= launch and #ids == spec.batteries then
        local b = map.site(2, 1)
        assert(ai.move(ids, b.x, b.y, {forced=true}) == "ok")
        m.patrol = true
        print("wave.patrol ready")
    end
    if spec.defense == "strike" and not m.patrol then return end
    if m.present and #ids == 0 and not m.destroyed then
        m.destroyed = now
        print("wave.defense cleared ms=" .. now)
    end
    if #ids == 0 or spec.defense == "tower" or spec.defense == "digital" or spec.defense == "guns" then return end
    for _, id in ipairs(ai.seen{enemy=true}) do
        local u = ai.unit(id)
        if u and (u.type == LIFT or u.type == SHIP or u.type == spec.escort
                or spec.cruisers == 1 and u.type == CRUISER)
                and ai.can_hurt(spec.defender, u.type) then
            if m.target ~= id or now - m.last >= 10000 then
                local code = ai.attack(ids, id)
                -- A fighter can engage incoming escorts before the
                -- scheduled patrol. A casualty may prevent another
                -- launch with the original three-plane formation.
                if spec.defense == "fighters" and not m.patrol and not m.scrambled
                        and #ids == spec.batteries and code == "ok" then
                    print("wave.scramble ready")
                    m.scrambled = true
                end
                m.target, m.last = id, now
            end
            break
        end
    end
end

local function approach(now, m, ids)
    if spec.advance == "beach" then return end
    local b = m.b
    if not m.sortie and (spec.advance == "ahead" or now >= spec.wait) then
        assert(ai.move(ids, b.x + b.dx * 2, b.y + b.dy * 2, {forced=true}) == "ok")
        m.sortie = true
    end
    if m.arrival or #ids < spec.support then return end
    for _, id in ipairs(ids) do
        local u = ai.unit(id)
        if not u or (u.x - b.x)^2 + (u.y - b.y)^2 > 8^2 then return end
    end
    m.arrival = now
    print("wave.arrival ms=" .. now)
end

local function support(now, m)
    if spec.cover == "none" then return end
    local base = (spec.cover == "airport" or spec.cover == "relay") and AIRPORT
        or spec.cover == "carrier" and CARRIER
    if base and not m.training then
        train(assert(ai.units{type=base}[1]), spec.escort, spec.support)
        m.training = true
    end
    local ids = ai.units{type=spec.escort}
    if spec.cruisers == 1 then
        local ships = ai.units{type=CRUISER}
        if not m.gone and #ships == 2 then
            assert(ai.move(ships, m.b.x + 2*m.b.dx, m.b.y + 2*m.b.dy, {forced=true}) == "ok")
            print("wave.screen ready")
            m.gone = now
        end
        if not m.watch or now >= m.watch then
            m.watch = now + 3000
            for _, vessel in ipairs(ships) do
                local ship = ai.unit(vessel)
                if ship and ship.action ~= "attack" then
                    for _, id in ipairs(ai.seen{enemy=true,near={ship.x,ship.y,11}}) do
                        local v = ai.unit(id)
                        if v and not v.inside and ai.can_hurt(ship.type, v.type) then
                            ai.attack({vessel}, id)
                            break
                        end
                    end
                end
            end
        end
    end
    -- A carrier can sink with aircraft still in its production queue.
    -- Count only completed aircraft when reporting losses.
    for _, id in ipairs(ids) do
        if not m.escorts[id] then
            m.deployed = m.deployed + 1
            m.escorts[id] = true
        end
    end
    if spec.spotter == 1 and not m.checked and m.aim and not m.ids then
        -- A stopped gun may have lost contact. Send one scout to
        -- check before the transports commit their passengers.
        local aiming = false
        for _, id in ipairs(ids) do
            local u = ai.unit(id)
            if u and u.action == "attack" and u.target == m.aim then aiming = true end
        end
        if aiming then
            m.engaged = true
        elseif m.engaged then
            local scout = ai.units{type=OBSERVER}
            if #scout == 1 then
                local b = m.b
                local code = ai.move(scout, b.x, b.y, {forced=true})
                if code == "ok" then
                    m.checked = true
                    print("wave.probe ms=" .. now)
                end
            end
        end
    end
    if #ids == 0 then return end
    approach(now, m, ids)
    if base and not m.sortie and now >= spec.wait - (base == AIRPORT and 42000 or 25000) then
        ai.move(ids, m.b.x, m.b.y, {forced=true})
        m.sortie = true
    end
    -- The first pair can be on its way home before a long
    -- crossing ends. Send the next trained fighter during loading.
    if spec.sweep == 1 and base == AIRPORT and m.sortie and m.air and not m.fly
            and (m.air.state == "ready" or m.air.state == "fly") and not m.back and not m.relief then
        local reserve = {}
        for _, id in ipairs(ids) do
            local u = ai.unit(id)
            if u and u.inside then reserve[#reserve+1] = id end
        end
        local need = spec.cover == "relay" and 2 or 1
        if #reserve >= need and ai.move(reserve,m.b.x,m.b.y,{forced=true}) == "ok" then
            print("wave.relief n=" .. #reserve)
            m.relief = true
        end
    end
    -- Use the fighters already in the air to defend themselves.
    -- Keep replacements out of a fight the convoy can bypass.
    if spec.reserve == 1 and m.sortie then
        local active = {}
        for _, id in ipairs(ids) do
            local u = ai.unit(id)
            if u and not u.inside then active[#active+1] = id end
        end
        ids = active
        if #ids == 0 then return end
    end
    for _, id in ipairs(ai.seen{enemy=true}) do
        local u = ai.unit(id)
        if u and u.type == spec.defender and ai.can_hurt(spec.escort, u.type) then
            if m.aim ~= id or now - m.fire >= 9000 then
                local code = ai.attack(ids, id)
                if not m.aim then print("wave.support target=" .. id .. " code=" .. tostring(code)) end
                m.tx, m.ty = u.x, u.y
                m.aim, m.fire = id, now
            end
            break
        end
    end
end

local function board(m)
    local ids = ai.units{type=TANK}
    assert(#ids == spec.n, "incomplete force")
    local class = assert(ai.class(TANK))
    assert(class.transport_size == 2 and class.can_board_sea and class.can_board_air,
        "rebuild EE-SIM with transport class fields")
    local ships, air = N.transports("sea"), N.transports("air")
    assert(#ships == spec.vessels and #air == spec.hulls, "incomplete fleet")
    local a, b = m.a, m.b
    m.ids, m.peak, m.formed = ids, 0, {}
    m.rx, m.ry = b.x-11*b.dx, b.y-11*b.dy
    if spec.choose == 1 then
        -- Offer the same hardware regardless of what the defender
        -- brought. Only visible units and player memory inform the call.
        local route = require("lift")
        local zone = {x=b.x, y=b.y, dx=-b.dx, dy=-b.dy, rx=m.rx, ry=m.ry}
        local home = {x=a.x, y=a.y, dx=-a.dx, dy=-a.dy}
        local risk = route.survey(home, zone, SHIP, LIFT)
        local sea, flight = route.routes(ids, ships, air, risk)
        local pick = flight and (sea and "mixed" or "air") or (sea and "sea" or "hold")
        print(string.format("wave.select route=%s visible=%d cover=%d aa=%s gun=%s",
            pick, risk.visible and 1 or 0, risk.cover, risk.aa or "-", risk.gun or "-"))
        if sea then
            m.sea = assert(N.plan({x=b.x, y=b.y, player=2}, sea.units, sea.ships, {site_x=b.x, site_y=b.y}))
            if flight then m.sea.mixed = true end
        else
            m.sail = "none"
        end
        if flight then m.air = assert(A.plan(flight, zone, home)) else m.fly = "none" end
        return
    end
    if #ships > 0 then
        local lift = N.manifest(ids, ships, "sea", spec.by_sea)
        assert(#lift.units == spec.by_sea)
        m.sea = assert(N.plan({x=b.x, y=b.y, player=2}, lift.units, lift.ships, {site_x=b.x, site_y=b.y}))
    else
        m.sail = "none"
    end
    if #air > 0 then
        local passengers = {}
        for i = spec.by_sea+1, spec.n do passengers[#passengers+1] = ids[i] end
        local lift = N.manifest(passengers, air, "air")
        assert(#lift.units == #passengers)
        m.air = assert(A.plan(lift, {x=b.x, y=b.y, dx=-b.dx, dy=-b.dy, rx=m.rx, ry=m.ry},
            {x=a.x, y=a.y, dx=-a.dx, dy=-a.dy}))
    else
        m.fly = "none"
    end
end

local function cross(m)
    if not m.fly then
        local order = "go"
        if spec.choose == 1 then
            local cancel
            order, cancel = require("lift").orders(m.air, m.sea, SHIP, LIFT, m.sail == "aborted")
            if order == "recall" and not m.recall then
                m.recall = true
                print(string.format("wave.recall ms=%d phase=%s why=%s", ai.time(), m.air.state,
                    m.air.warning or "abort"))
            end
            if cancel then
                N.return_home(m.sea)
                m.back = true
            end
        end
        m.fly = A.step(m.air, order)
        if m.fly == "aborted" and spec.choose == 1 and m.sea and m.sea.state == "board" then
            N.return_home(m.sea)
            m.back = true
        end
    end
    if m.sail then return end
    -- Both versions get the same orders to clear the shore.
    if not m.back and m.sea.state == "unload" then
        for _, id in ipairs(m.sea.soldiers) do
            local b, u = m.b, ai.unit(id)
            if u and not u.inside and not m.formed[id] and ai.reach(u.x, u.y, b.x, b.y) then
                local w, d = id%9-4, 8+id%5
                ai.move({id}, b.x-b.dx*d-b.dy*w, b.y-b.dy*d+b.dx*w, {forced=true})
                m.formed[id] = true
            end
        end
    end
    local status, result = N.landing_step(m.sea)
    if status == "aborted" and m.sea.mixed and m.sea.state == "board" and not m.back then
        N.return_home(m.sea)
        m.back = true
        m.air.stand_down = true
        return
    elseif status == "landed" and m.back then
        status = "returned"
    elseif status == "landed" then
        for _, id in ipairs(result) do
            if not m.formed[id] then ai.move({id}, m.rx, m.ry, {forced=true}) end
        end
    end
    m.sail = status
end

-- Score from live positions and ownership. An unload order or
-- a tactic returning "landed" does not count as a delivered unit.
local function measure(m, elapsed)
    local aboard, there, home, other, close = 0, 0, 0, 0, 0
    for _, id in ipairs(m.ids) do
        local u = ai.unit(id)
        if u and u.player == 1 then
            if u.inside then
                aboard = aboard + 1
            else
                local land = ai.test_tile(u.x, u.y).continent
                if land == m.b.home then
                    there = there + 1
                    if (u.x-m.rx)^2 + (u.y-m.ry)^2 <= 81 then close = close + 1 end
                elseif land == m.a.home then
                    home = home + 1
                else
                    other = other + 1
                end
            end
        end
    end
    m.peak = math.max(m.peak, aboard)
    if there > 0 then m.first = m.first or elapsed end
    if close*2 >= spec.n then m.halfway = m.halfway or elapsed end
    if there > (m.top or 0) then m.top, m.last = there, elapsed end
    if not m.finished or elapsed - m.finished < 30000 then return end
    -- If the immediate decision was to hold, still account for
    -- the last fighter in the paid training queue.
    if spec.cover == "relay" and m.deployed < spec.support and elapsed < 60000 then return end
    local active = spec.support > 0 and #ai.units{type=spec.escort} or 0
    local carrier_lost = spec.cover == "carrier" and #ai.units{type=CARRIER} == 0
    local result = there == spec.n and "all" or there > 0 and "partial" or "none"
    if spec.spotter == 1 then print("wave.scout live=" .. #ai.units{type=OBSERVER}) end
    if not (m.sail and m.fly) then result = "timeout" end
    if spec.cruisers == 1 then print("wave.screen live=" .. #ai.units{type=CRUISER}) end
    print(string.format("wave.finish result=%s ms=%d sea=%s air=%s first=%d last=%d peak=%d halfway=%d"
        .. " landed=%d assembled=%d lost=%d home=%d other=%d aboard=%d ships_lost=%d aircraft_lost=%d"
        .. " deployed=%d escorts_lost=%d carrier_lost=%d",
        result, m.finished, m.sail or "timeout", m.fly or "timeout",
        m.first or 0, m.last or 0, m.peak, m.halfway or 0, there, close, spec.n-there-other-home-aboard,
        home, other, aboard, spec.vessels-#ai.units{type=SHIP}, spec.hulls-#ai.units{type=LIFT},
        m.deployed, m.deployed-active, carrier_lost and 1 or 0))
    m.done = true
end

-- Only the attacker can release the landing. Losing sight of the
-- target never counts as clearance. Mark timeouts for the scorer.
local function cleared(m)
    if not m.tx then return false end
    local tile = ai.tile(m.tx, m.ty)
    if not (tile and tile.visible) then return false end
    return #ai.seen{enemy=true, type=spec.defender, near={m.tx, m.ty, 2}, limit=1} == 0
end

function M.step(view, m)
    if ai.me() == 2 then defend(view.time, m) return {} end
    if m.done then return {} end
    if not m.a then deploy(m) return {} end
    -- The nominal six-tile offset can hit a cliff or map object.
    -- A test spawn can be accepted without creating the building.
    -- Check once on the first tick after setup, before either side
    -- has fought. Do not replace losses during the battle.
    if not m.dock_checked then
        m.dock_checked = true
        if #ai.units{type="b_dock"} == 0 then
            map.put(m.a, "b_dock", 0, -6)
            print("wave.dock opposite")
        end
    end
    support(view.time, m)
    if view.time < spec.wait then return {} end
    if not m.ids then
        m.release = spec.wait
        if spec.sweep == 1 then
            local route = require("lift")
            local status = route.survey(m.a, m.b, SHIP, LIFT)
            local why = route.swept(status)
            -- The first contact may be a fight the escort is about
            -- to win. Use our own sightings to reassess before boarding.
            if spec.recheck == 1 and why and view.time < spec.wait + 90000 then
                local ids = ai.units{type=TANK}
                local sea, air = route.routes(ids, N.transports("sea"), N.transports("air"), status)
                if not sea and not air then
                    if not m.delayed then
                        print("wave.pending ms=" .. view.time)
                        m.delayed = true
                    end
                    return {}
                end
            end
            if not why and view.time < spec.wait + 90000 then return {} end
            m.release = view.time
            print(string.format("wave.sweep ms=%d why=%s near=%d",view.time,why or "timeout",status.near and 1 or 0))
        end
        if spec.confirm == 1 then
            local ready = cleared(m)
            if not ready and view.time < spec.wait + 180000 then return {} end
            m.release = view.time
            print("wave.release ms=" .. view.time .. " why=" .. (ready and "clear" or "timeout"))
        end
        board(m)
    end
    local elapsed = view.time - m.release
    if not m.finished then
        cross(m)
        if m.sail and m.fly or elapsed >= 470000 then m.finished = elapsed end
    end
    measure(m, elapsed)
    return {}
end
return M
