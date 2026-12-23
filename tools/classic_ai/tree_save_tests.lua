-- From the repository root: a reload keeps the tech tree copy Classic was deciding on.
package.path = "data/ai/?.lua;" .. package.path
local techs, used = nil, 0
local function tech(id, makes, researched, wood)
    return {id = id, makes = makes, researched = researched, available = true, obsolete = false, producible = true,
            affordable = false, obsolete_epoch = 15, cost = {food = 0, wood = wood, stone = 0, gold = 0, iron = 0}}
end
ai = {
    used = function() used = used + 1; return used end,
    -- (as the host: the given list's records brought up to date in place, the list as text, whether all were kept)
    techs = function(query)
        local list, rows = query.into, {}
        local same = #list == 2
        for i, t in ipairs({tech(2023, "b_dock", techs.dock, 175), tech(2001, "raft", false, techs.raft)}) do
            list[i] = list[i] or {}
            for name, value in pairs(t) do list[i][name] = value end
            local flags = (t.researched and 1 or 0) + 2 + 8
            rows[i] = table.concat({t.id, flags, t.obsolete_epoch, 0, t.cost.wood, 0, 0, 0}, ",")
        end
        return list, table.concat(rows, ";"), same
    end,
}
local function fresh()
    package.loaded["classic_lua.units"] = nil
    return require("classic_lua.units")
end
local function dock(U, view)
    local t = U.tree(view)
    return t.byClass.b_dock.researched, t.byId[2001].cost.wood
end
local function expect(U, time, researched, wood)
    local r, w = dock(U, {time = time, epoch = 1, epoch_count = 15})
    assert(r == researched and w == wood, string.format("%d: %s %s", time, tostring(r), tostring(w)))
end

local memory = {}
local played = fresh()
played.bind_tree(memory)
techs = {dock = false, raft = 125}
expect(played, 1000, false, 125)
-- The dock is researched and the raft gets cheaper. The copy is only rebuilt 30 s after it was made.
techs = {dock = true, raft = 100}
expect(played, 20000, false, 125)
local saved = {tree = {epoch = memory.tree.epoch, time = memory.tree.time, techs = memory.tree.techs}}
local loaded = fresh()
loaded.bind_tree(saved)
expect(loaded, 20000, false, 125)
assert(loaded.tree_work({time = 20000}) > 0 and loaded.tree_work({time = 21000}) == 0)
for _, U in ipairs({played, loaded}) do
    expect(U, 30999, false, 125)
    expect(U, 31000, true, 100)
end
assert(memory.tree.techs == saved.tree.techs and memory.tree.time == saved.tree.time)

-- Without a copy in the save, with one of other tables, or with one that is out of date, the tree is read again.
for _, tree in ipairs({false, {epoch = 1, time = 1000, techs = "7,1,15,0,0,0,0,0"}, {epoch = 0, time = 19000, techs = saved.tree.techs}}) do
    local U = fresh()
    U.bind_tree({tree = tree or nil})
    expect(U, 20000, true, 100)
end
print("Classic tech tree save checks passed")
