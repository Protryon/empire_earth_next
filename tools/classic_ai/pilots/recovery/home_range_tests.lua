-- Use "post" for claimreach, "center" for postcenter and no flag for homebound.
package.path = "data/ai/?.lua;" .. package.path
local G = dofile(arg[1] or "data/ai/lib/groups.lua")
local ERA = require("lib.era")
local view = {time=5000, town_x=50, town_y=50, claim_range=25, era=ERA.copper}
local units, stopped, attacks, moves
local function keys(t)
    local a = {}
    for k in pairs(t) do a[#a + 1] = k end
    table.sort(a)
    return a
end
ai = {
    keys = keys,
    time = function() return view.time end,
    me = function() return 1 end,
    unit = function(id) return units[id] end,
    get = dofile("tools/classic_ai/unit_columns.lua"),
    seen = function(q)
        local ids = {}
        for _, id in ipairs(keys(units)) do
            local u = units[id]
            local r = q.near
            if u.player == 2 and (not q.category or u.category == q.category)
                and (not r or (u.x - r[1])^2 + (u.y - r[2])^2 <= r[3]^2) then
                ids[#ids + 1] = id
            end
        end
        return ids
    end,
    stop = function(ids)
        for _, id in ipairs(ids) do stopped[id] = true end
    end,
    attack = function(ids, target)
        for _, id in ipairs(ids) do attacks[id] = target end
    end,
    move = function(ids)
        for _, id in ipairs(ids) do moves[id] = true end
    end,
}
local function soldier(id, player, x)
    units[id] = {id=id, player=player, category="soldier", x=x, y=50,
                 hp=52, attack=7, type="spearman", action="idle"}
    return units[id]
end

local function setup(opts)
    opts = opts or {}
    local mem = {step_max=opts.max}
    local g = G.create(mem, {x=opts.post or 74, y=50, task=opts.task or "defend",
                             role=opts.role or "pool", radius=12})
    g.state, g.units, g.sea = "arrived", {1}, opts.sea
    stopped, attacks, moves, units, G.committed = {}, {}, {}, {}, {}
    soldier(1, 1, opts.x or 74)
    soldier(2, 2, opts.enemy or 76)
    return mem, g
end

if arg[2] == "center" then
    local function sees(opts, full, radius)
        local mem, g = setup(opts)
        g.radius = radius or 12
        G.step(view, mem, nil, full)
        return attacks[1] == 2
    end
    for _, role in ipairs({"pool", "army"}) do
        for _, max in ipairs({false, 1}) do
            local opts = {post=50, x=50, enemy=62, role=role, max=max or nil}
            assert(not sees(opts))
            assert(sees(opts, true))
            opts.enemy = 63
            assert(not sees(opts, true))
            opts.enemy = 75
            assert(sees(opts, true, 25))
            opts.enemy = 76
            assert(not sees(opts, true, 25))
        end
    end
    -- Keep personal range on a shorter post and leave other roles alone.
    assert(sees({post=50, x=50, enemy=56}, true, 3))
    assert(not sees({post=50, x=50, enemy=57}, true, 3))
    assert(not sees({post=50, x=50, enemy=62, sea=true}, true))
    assert(not sees({post=50, x=50, enemy=62, role="camp"}, true))
    for _, enabled in ipairs({true, false}) do
        assert(sees({post=50, x=49, enemy=62}, enabled))
        assert(sees({post=50, x=59, enemy=65}, enabled))
    end
    print("Post radius, personal range, opt-in and other roles passed")
    return
end

-- The same visible skirmish two tiles away. Only the home guard with
-- the range option enabled should leave the outside soldier alone.
for _, opts in ipairs({{}, {max=1, role="army"}, {post=75}, {post=70, x=75}}) do
    local mem, g = setup(opts)
    G.step(view, mem, nil, 25)
    assert(not attacks[1] and not g.aims[1] and not stopped[1])
    G.step(view, mem, nil)
    assert(attacks[1] == 2)
end
for _, opts in ipairs({{post=76}, {role="camp"}, {sea=true}, {task="attack"},
                       {enemy=75}, {post=75, enemy=75}}) do
    G.step(view, setup(opts), nil, 25)
    assert(attacks[1] == 2)
end
local mem, g = setup()
G.step(view, mem, nil, 30)
assert(attacks[1] == 2)

-- Cancel only the order the group still owns. A different target,
-- a move order and an outside commitment must all be left alone.
for _, mode in ipairs({"same", "other", "walking", "committed"}) do
    mem, g = setup()
    g.aims[1] = 2
    units[1].action = mode == "walking" and "move" or "attack"
    units[1].target = mode == "other" and 9 or 2
    G.committed[1] = mode == "committed"
    G.step(view, mem, nil, 25)
    assert((stopped[1] or false) == (mode == "same"))
    assert(not attacks[1] and not moves[1])
end
mem, g = setup()
g.aims[1], units[1].target, units[1].action = 2, 2, "attack"
soldier(3, 2, 72)
soldier(4, 2, 74)
soldier(5, 2, 78)
G.step(view, mem, nil, 25)
assert(stopped[1] and attacks[1] == 4 and g.aims[1] == 4)

if arg[2] == "post" then
    -- Exactly at the post the old six-tile personal search missed
    -- a visible soldier inside the twelve-tile defence radius.
    mem, g = setup({post=50, x=50, enemy=62})
    G.step(view, mem, nil, 25)
    assert(attacks[1] == 2)
    mem, g = setup({post=50, x=50, enemy=63})
    G.step(view, mem, nil, 25)
    assert(not attacks[1])
end
print("Land guard pursuit, posts, target ownership and other group roles passed")
