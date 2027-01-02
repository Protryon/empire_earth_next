-- A wolf scouts the shore and dies. After sight is lost, a fleet
-- approaches, damages a tower and leaves when a worker repairs it.
local S = require("island_site")
local SHIP = "s04_bronze_battleship_pentakonter"
local TOWER = "b_guard_tower_bronze"
local WORKER = "female_citizen"
local M = {}
function M.configure() return M end
function M.init() ai.reflex{militia=false, danger=false} end
function M.micro() return {} end

local function deploy(m)
    local a, b = S.site(1, 2), S.site(2, 1)
    assert(a and b and a.sea == b.sea and a.home ~= b.home)
    for _, i in ipairs({-2, 2, -1, 1}) do S.put(a, SHIP, 1, i) end
    S.put(b, "domestic_wolf", -1, 0)
    local x, y = b.x - 2*b.dx, b.y - 2*b.dy
    assert(ai.test_spawn(TOWER, x, y, 2))
    assert(ai.test_spawn(WORKER, x + 2*b.dy, y - 2*b.dx, 2))
    m.home = a
end

local function defend(view, m)
    if m.sent then
        if view.time > 215000 then
            assert(ai.unit(m.worker) and ai.unit(m.site))
            print("sight.alive")
            m.done = true
        end
        return
    end
    local id = ai.units{type=TOWER}[1]
    local tower = id and ai.unit(id)
    if not tower then return end
    if not m.worker then
        local crew = ai.units{type=WORKER, near={tower.x, tower.y, 5}}
        assert(#crew == 1)
        m.worker = crew[1]
        ai.take(crew)
    end
    if tower.hp * 100 < tower.hp_max * 85 then
        assert(ai.repair({m.worker}, id) == "ok")
        print("sight.ordered")
        m.sent, m.site = true, id
    end
end

local function observe(view, m)
    if not m.home then deploy(m) return end
    if not m.worker then
        m.tower = ai.seen{enemy=true, type=TOWER}[1]
        if not m.tower then return end
        local tower = ai.unit(m.tower)
        m.worker = ai.seen{enemy=true, type=WORKER, near={tower.x, tower.y, 5}}[1]
        if not m.worker then return end
        ai.take(ai.units{type=SHIP})
    end
    local u = ai.unit(m.worker)
    local cols = ai.get({m.worker}, {"action", "target"})
    assert(cols.action[1] == (u and u.action))
    assert(cols.target[1] == (u and u.target))
    if not u then
        if m.repair then
            print("sight.gone")
            m.done = true
        elseif view.time >= 30000 and not m.fired then
            assert(ai.attack(ai.units{type=SHIP}, m.tower) == "ok")
            m.fired = true
        end
        return
    end
    assert(not u.tx and not u.ty and not u.gathers)
    if u.action == "repair" then
        local t = ai.unit(m.tower)
        assert(t and t.built and u.target == t.id)
        if not m.repair then
            print("sight.repair")
            m.repair = true
            local a = m.home
            assert(ai.move(ai.units{type=SHIP}, a.x + a.dx, a.y + a.dy, {forced=true}) == "ok")
        end
    else
        assert(not u.target)
        if m.fired and not m.repair and u.action == "busy" and not m.busy then
            print("sight.approach")
            m.busy = true
        end
    end
end

function M.step(view, m)
    if not m.done then
        if ai.me() == 1 then observe(view, m) else defend(view, m) end
    end
    return {}
end
return M
