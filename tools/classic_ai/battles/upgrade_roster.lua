-- A real ship upgrade. Sample both AI callbacks so we can catch the
-- interval between retiring the old hull and publishing its replacement.
local S = require("island_site")
local OLD, NEW = "s02_stone_frigate_war_raft", "s03_copper_frigate"
local TECH = 3042 -- super_war_raft_upgrade
local M = {}

function M.configure(options)
    M.delay = options.delay
    return M
end
function M.init() ai.reflex{militia=false, danger=false} end

local function deploy()
    local a = assert(S.site(1, 2))
    S.put(a, "b_dock", 0, 0)
    S.put(a, OLD, 2, 2)
    S.put(a, "b_barracks", -3, 3)
    S.put(a, "b_archery_range", -3, -3)
    S.put(a, "b_temple", -5, 0)
    S.put(a, "b_house", -2, 0)
end

local function observe(m)
    local ids = {m.hull}
    local u = assert(ai.unit(m.hull), "live frigate missing during upgrade")
    local batch = ai.get(ids, {"id", "hp", "held", "type"})
    local list = ai.units{category="ship", held="lua"}
    assert(u.hp > 0 and u.id > 0 and u.player == ai.me() and u.held == "lua")
    assert(batch.id[1] == u.id and batch.hp[1] == u.hp and batch.held[1] == u.held and batch.type[1] == u.type)
    assert(#list == 1 and list[1] == u.id and ai.strength(ids) > 0)
    if u.type == OLD then
        assert(u.id == m.hull)
    elseif u.id == m.hull then
        assert(u.type == NEW)
        if not m.saw then print("refit.pending") end
        m.saw = true
    else
        assert(u.type == NEW and ai.unit(u.id).hp == u.hp)
        print("refit.done")
        m.done = true
    end
end

function M.micro(_, m)
    if m.paid and not m.done then observe(m) end
    return {}
end

function M.step(view, m)
    if ai.me() ~= 1 or m.done then return {} end
    if not m.put then
        deploy()
        m.put = true
    elseif not m.hull then
        m.hull = assert(ai.units{type=OLD}[1])
        m.dock = assert(ai.units{type="b_dock"}[1])
        ai.take({m.hull})
    elseif not m.advancing then
        if view.time >= M.delay then
            assert(ai.epoch(2).available)
            assert(ai.research(ai.units{type="b_capitol"}[1], 2) == "ok")
            m.advancing = true
        end
    elseif not m.paid then
        if view.era == 2 then
            assert(ai.techs{id=TECH}[1].available)
            assert(ai.research(m.dock, TECH) == "ok")
            m.paid = true
        end
    else
        observe(m)
    end
    return {}
end
return M
