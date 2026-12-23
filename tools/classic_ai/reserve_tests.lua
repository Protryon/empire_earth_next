-- Run from the repository root with Lua 5.5. Exercise the live modules.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local root = "data/ai/classic_lua/"
local T = dofile(root .. "tune.lua")
package.loaded["classic_lua.tune"] = T
local R = dofile(root .. "resource.lua")
package.loaded["classic_lua.resource"] = R
local U = dofile(root .. "units.lua")
local M = dofile(root .. "militia.lua")
local bronze = {food=2640, gold=1320, iron=1320}
local view, memory, rm, people, lines, share
local output = print
print = function(line) lines[#lines + 1] = line end
function U.workers() return 150 end
function U.reserve_share() return share, bronze end
ai = {
    get = dofile("tools/classic_ai/unit_columns.lua"),
    unit = function(id) return people[id] end,
    units = function(q) return q.category == "citizen" and {1, 2} or {} end,
    reach = function() return true end,
    seen = function() return {99} end,
    move = function(ids, x, y, flags)
        assert(x == view.town_x and y == view.town_y and flags.forced)
        print("move " .. table.concat(ids, ","))
        return "ok", nil, #ids
    end,
}

local function start(count, kind)
    lines, people, share = {}, {}, 1000
    view = {epoch=2, era=ERA.copper, time=5000, town_x=32, town_y=33,
            stock={food=3553, wood=38, stone=70, gold=1306, iron=1221}}
    R.begin_step(view)
    memory = {cp={epoch=2, era=ERA.copper}, civ={advancing=true}, me=2, town_x=32, town_y=33,
              t={personality={claim_needed=true, militia=true}, cheats={}}}
    rm = R.state(memory)
    rm.danger, rm.mine_orders = {{x=9, y=11, t=view.time}}, {}
    for i = 1, count do
        people[i] = {id=i, x=9, y=11, category="citizen", player=2, action="gather", hp=10, attack=1}
        R.add_gatherer(rm, i, kind or "iron")
        rm.mine_orders[i] = 88
    end
    people[99] = {id=99, x=9, y=12, category="soldier", player=3, hp=500, attack=80}
end

-- The first spending check on 494. The final iron worker leaving
-- lets production use gold. An affordable surplus does not do this.
start(12)
R.add_gatherer(rm, 20, "gold")
people[20] = {id=20, x=31, y=30, category="citizen", player=2}
M.flee(view, memory)
assert(lines[1] == "move 1,2,3,4,5,6,7,8,9,10,11,12")
assert(lines[2] == "classic_lua flee n=12 zones=1")
assert(lines[3] == "classic_lua reserve.empty source=danger gold=1/1 iron=12/0 pending=1")
assert(#rm.lists.idle == 12 and rm.lists.gold[1] == 20 and not next(rm.mine_orders))
local function can(cost, class, n)
    return U.can_afford(view, memory, cost, n or 1, class)
end
assert(can({food=913}, "soldier") and can({wood=1}, "ship"))
assert(can({food=914}, T.C.citizen) and can({food=914}, T.C.female_citizen))
assert(not can({gold=1307}, "priest") and #lines == 3)
assert(can({food=50, gold=125}, "priest", 2))
assert(lines[4] == "classic_lua reserve.release kind=iron share=1000 pending=1 gold=1 iron=0"
    .. " need=99 draw=gold class=priest n=2")
assert(can({food=914}, "soldier") and #lines == 4)
R.begin_step(view)
assert(can({food=914}) and #lines == 5)
assert(lines[5]:find("need=99 draw=food class=tech n=1", 1, true))
R.add_gatherer(rm, 21, "iron")
assert(not can({food=914}, "soldier") and can({food=913}, "soldier"))

-- A partial recall leaves the crew intact. A tower warning also
-- preserves the receipt and its reason as consecutive log entries.
start(2, "gold")
people[2].x = 25
view.stock.iron = 1320
M.flee(view, memory)
assert(#lines == 2 and lines[1] == "move 1" and rm.mine_orders[2] == 88)
assert(not can({gold=1}, "priest"))
memory.worker_towers = {{x=9, y=11, radius=4, until_ms=8000}}
M.flee(view, memory)
assert(lines[3] == "move 1,2" and lines[4] == "classic_lua tower.recall gather=2 build=0 other=0")
assert(lines[5] == "classic_lua reserve.empty source=tower gold=1/0 iron=0/0 pending=1")
assert(can({gold=1}, "priest") and lines[6]:find("kind=gold", 1, true))

start(2)
M.on_events(memory, {{kind="attacked", unit=1, attacker=99}}, view.time)
assert(table.concat(lines, "\n"):find("move 1,2\nclassic_lua reserve.empty source=militia", 1, true))
for _, reason in ipairs({"epoch", "share", "pending", "disabled"}) do
    start(2)
    view.stock.gold = 1320
    if reason == "epoch" then
        memory.cp.epoch, memory.cp.era = 3, ERA.bronze
        view.epoch, view.era = 3, ERA.bronze
    end
    if reason == "share" then share = 500 end
    if reason == "pending" then memory.civ.advancing = false end
    if reason == "disabled" then memory.t.personality.claim_needed = false end
    M.flee(view, memory)
    local before = #lines
    if reason == "epoch" then assert(before == 2) end
    if reason == "pending" then assert(lines[3]:find("pending=0", 1, true)) end
    assert(can({iron=30}, "soldier") == (reason ~= "disabled"))
    assert(#lines == before)
end
print = output
print("Classic Bronze reserve trace checks passed")
