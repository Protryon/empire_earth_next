"""Play the registered Classic coverage fixtures on two releases with optional callback profiling."""
import argparse
import json
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
from typing import NamedTuple

sys.path.insert(0, str(Path(__file__).resolve().parent))
import local_duel as duel


class Start(NamedTuple):
    size: str
    kind: str
    players: int
    difficulty: str
    epoch: int
    resources: str
    minutes: int
    teams: tuple = ()


COVERAGE = {
    48101: Start("Medium", "Continental", 3, "Medium", 0, "Standard - High", 90),
    48102: Start("Large", "Continental", 4, "Hard", 3, "Standard - High", 75, (1, 1, 2, 2)),
    48103: Start("Medium", "Small Islands", 2, "Hard", 0, "Standard - Low", 90),
    48104: Start("Small", "Large Islands", 2, "Medium", 8, "Standard - High", 60),
    48105: Start("Medium", "Continental", 2, "Hard", 6, "Standard - High", 60),
    48106: Start("Small", "Small Islands", 2, "Hard", 10, "Deathmatch", 30),
    48107: Start("Medium", "Continental", 3, "Hard", 12, "Deathmatch", 30),
    48108: Start("Small", "Planets Earth", 2, "Hard", 14, "Deathmatch", 30),
}

SCOUTS = {
    48301: Start("Small", "Continental", 2, "Medium", 0, "Standard - Low", 150),
    48302: Start("Small", "Continental", 2, "Medium", 0, "Standard - High", 150),
    48303: Start("Small", "Small Islands", 2, "Hard", 3, "Standard - High", 90),
    48304: Start("Medium", "Large Islands", 2, "Medium", 3, "Standard - High", 90),
    48305: Start("Small", "Large Islands", 2, "Medium", 7, "Standard - High", 75),
    48306: Start("Small", "Continental", 2, "Hard", 7, "Standard - High", 75),
    48307: COVERAGE[48106]._replace(minutes=45),
    48308: COVERAGE[48108],
}

FLEETS = {
    48401: SCOUTS[48301]._replace(minutes=210),
    48402: SCOUTS[48302]._replace(minutes=210),
    48403: SCOUTS[48303]._replace(minutes=150),
    48404: SCOUTS[48304]._replace(minutes=150),
    48405: SCOUTS[48305]._replace(minutes=120),
    48406: SCOUTS[48307]._replace(minutes=90),
    48407: COVERAGE[48108]._replace(minutes=75),
    48408: COVERAGE[48108]._replace(difficulty="Medium", minutes=75),
}

# Each Earth opening is a new map. Reuse the non-space setups to check launches
# from airports and sea carriers and include an early era with no aircraft.
FLIGHTS = {
    **{n: COVERAGE[48108]._replace(difficulty="Hard" if n % 2 else "Medium")
       for n in range(48501, 48509)},
    48509: COVERAGE[48106],
    48510: COVERAGE[48107],
    48511: COVERAGE[48106]._replace(epoch=11, kind="Large Islands"),
    48512: COVERAGE[48106]._replace(epoch=12, kind="Continental"),
    48513: SCOUTS[48301]._replace(minutes=30),
    **{n: COVERAGE[48108]._replace(difficulty="Hard" if n % 2 else "Medium", minutes=20)
       for n in range(48521, 48529)},
    **{n: COVERAGE[48108]._replace(difficulty="Hard" if n % 2 else "Medium")
       for n in range(48531, 48539)},
}

# Repeat the other five starts with a fixed opponent in both seats.
FLIGHTS.update({n: FLIGHTS[n - 30]._replace(players=2) for n in range(48539, 48544)})

# Repeat the two Digital Continental setups and add Digital island starts.
FLIGHTS.update({
    n: (FLIGHTS[48540], FLIGHTS[48542], FLIGHTS[48541]._replace(epoch=12))[(n - 48551) % 3]
    ._replace(difficulty="Hard" if n % 2 else "Medium")
    for n in range(48551, 48563)
})
FLIGHTS[48563] = FLIGHTS[48531]
FLIGHTS[48564] = FLIGHTS[48543]
FLIGHTS.update({n: FLIGHTS[48540 if n % 2 else 48542]._replace(minutes=45)
                for n in range(48565, 48577)})

# All are two-seat fixtures so the opposing policy can stay fixed.
FARMS = {
    **{n: COVERAGE[48108]._replace(difficulty="Hard" if n % 2 else "Medium")
       for n in range(48601, 48605)},
    **{n: COVERAGE[48108]._replace(kind="Planets Earth" if n % 2 else "Continental",
                                  resources="Standard - High") for n in range(48605, 48609)},
    **{n: COVERAGE[48108]._replace(kind="Planets Earth" if n % 2 else "Continental",
                                  epoch=13, minutes=40) for n in range(48609, 48613)},
    48613: COVERAGE[48108]._replace(kind="Continental"),
    48614: COVERAGE[48108]._replace(kind="Continental", difficulty="Medium"),
    48615: SCOUTS[48302]._replace(epoch=3, minutes=30),
    48616: FLIGHTS[48543],
}

HUNTS = {
    n: FARMS[48616]._replace(resources="Standard - High" if n % 4 in (0, 3) else "Standard - Low")
    for n in range(49101, 49125)
}

# Check ordinary starts and the late docks that exercise the shore search.
SHORES = {
    49301: FLEETS[48401],
    49302: FLEETS[48402],
    49303: SCOUTS[48303],
    49304: SCOUTS[48304],
    49305: SCOUTS[48305]._replace(epoch=9),
    49306: SCOUTS[48306]._replace(epoch=9),
    49307: COVERAGE[48106]._replace(minutes=60),
    49308: FLIGHTS[48511]._replace(minutes=60),
}

# Test the last sea contact with a complete Prehistoric game and later starts.
PATROLS = {
    **{n: HUNTS[n - 300]._replace(minutes=300) for n in range(49401, 49409)},
    49409: SCOUTS[48303]._replace(minutes=180),
    49410: SCOUTS[48304]._replace(minutes=180),
    49411: SCOUTS[48305]._replace(minutes=180),
    49412: FLIGHTS[48542]._replace(minutes=90),
}

# Construction receipts include queued orders and assignments to existing plots.
RECEIPTS = {
    49601: SCOUTS[48301]._replace(minutes=90),
    49602: SCOUTS[48302]._replace(minutes=90),
    49603: SCOUTS[48303]._replace(minutes=75),
    49604: SCOUTS[48304]._replace(minutes=75),
    49605: FARMS[48605]._replace(minutes=90),
    49606: FARMS[48606]._replace(minutes=90),
    49607: FARMS[48609],
    49608: FARMS[48601],
}

# Landing decisions on both quiet coasts and crowded islands.
LANDINGS = {
    **{n: SCOUTS[48303]._replace(minutes=180) for n in range(49701, 49705)},
    49705: SCOUTS[48304]._replace(minutes=180),
    49706: SCOUTS[48304]._replace(difficulty="Hard", minutes=180),
    49707: SCOUTS[48305]._replace(minutes=150),
    49708: SCOUTS[48307]._replace(minutes=90),
}

# Home farming raids from Prehistoric, then other sizes, ages and coasts.
SHELTERS = {
    **{n: SCOUTS[48301 if n % 4 in (1, 2) else 48302] for n in range(49501, 49521)},
    49521: SCOUTS[48301]._replace(size="Medium", difficulty="Hard"),
    49522: SCOUTS[48302]._replace(epoch=3),
    49523: SCOUTS[48303]._replace(minutes=120),
    49524: SCOUTS[48306]._replace(minutes=120),
}

# New maps for a group move that leaves single farmers at work.
FARM_GROUPS = {
    **{n: SHELTERS[49501 + (n - 50101) % 4] for n in range(50101, 50165)},
    **{n + 644: SHELTERS[n] for n in range(49521, 49525)},
}

# Space with citizen-free farms. The last four are short checks where
# the new granary reserve should stay inactive.
AUTO_FOOD = {
    **{n: FARMS[48605 if n % 2 else 48606]._replace(
        minutes=300, resources="Standard - High" if n % 4 in (0, 3) else "Standard - Low")
        for n in range(49201, 49225)},
    49225: FARMS[48601],
    49226: FARMS[48610],
    49227: FARMS[48615],
    49228: FARMS[48616],
}

# Repeat the complete design on fresh maps after a first-turn order
# changed the second civilization. Use --match-opponent-civ.
FIXED_FOOD = {n + 32: start for n, start in AUTO_FOOD.items()}

STARTS = COVERAGE | SCOUTS | FLEETS | FLIGHTS | FARMS | AUTO_FOOD | FIXED_FOOD | HUNTS | SHORES | PATROLS | RECEIPTS | LANDINGS | SHELTERS | FARM_GROUPS | {
    n: COVERAGE[48108]._replace(minutes=20) for n in range(48203, 48207)
}


# Fixed plots that can become blocked while the queue waits for a purchase.
FIXED_SITES = {
    **{n: FARMS[48605 if n % 2 else 48606]._replace(
        minutes=45, resources="Standard - High" if n % 4 in (0, 3) else "Standard - Low")
        for n in range(50201, 50209)},
    50209: SCOUTS[48301]._replace(minutes=60),
    50210: SCOUTS[48302]._replace(minutes=60),
    50211: SCOUTS[48303]._replace(minutes=60),
    50212: SCOUTS[48304]._replace(minutes=60),
}
STARTS.update(FIXED_SITES)

# Robotic plot construction. The last four starts check ordinary
# farmers, Deathmatch and an epoch before automatic fields.
PLOT_CREWS = {
    **{n: FIXED_SITES[50201 + (n - 50401) % 4] for n in range(50401, 50417)},
    50417: FIXED_SITES[50209]._replace(minutes=35),
    50418: FIXED_SITES[50211]._replace(minutes=35),
    50419: COVERAGE[48108],
    50420: FARMS[48610]._replace(minutes=25),
}
STARTS.update(PLOT_CREWS)

# Standard starts at a Space dock, followed by four controls.
STANDARD_SHIPS = {
    **{n: FARMS[48605]._replace(minutes=90, resources="Standard - Low" if n % 2 else "Standard - High")
       for n in range(50601, 50613)},
    50613: FARMS[48601],
    50614: FARMS[48602],
    50615: FARMS[48606]._replace(minutes=45),
    50616: FARMS[48606]._replace(minutes=45, resources="Standard - Low"),
}
STARTS.update(STANDARD_SHIPS)
FLIGHTS.update(STANDARD_SHIPS)

# Hold the first-ship purchase rule fixed and vary only the use of
# already parked aircraft. The last four starts are negative controls.
SPARE_FIGHTERS = {n + 600: start for n, start in STANDARD_SHIPS.items()}
STARTS.update(SPARE_FIGHTERS)
FLIGHTS.update(SPARE_FIGHTERS)

# Stage the first workers at a mineral outpost. The final two are
# Deathmatch controls with different terrain.
MINE_APPROACH = {
    **{n: HUNTS[n - 1600]._replace(minutes=110) for n in range(50701, 50709)},
    50709: COVERAGE[48106],
    50710: COVERAGE[48108],
}
STARTS.update(MINE_APPROACH)

# The same starts on fresh maps. Keep an alternative of the same resource.
MINE_CHOICES = {n: MINE_APPROACH[n - 600] for n in range(51301, 51311)}
STARTS.update(MINE_CHOICES)

# One additional early town beside a working mine, then four
# negative controls that should keep the old settlement limit.
COPPER_TOWNS = {
    **{n: SCOUTS[48301 if n % 4 in (1, 2) else 48302]._replace(minutes=90)
       for n in range(50501, 50525)},
    50525: SCOUTS[48301]._replace(epoch=3, minutes=45),
    50526: SCOUTS[48302]._replace(epoch=3, minutes=45),
    50527: SCOUTS[48301]._replace(epoch=2, resources="Deathmatch", minutes=30),
    50528: SCOUTS[48302]._replace(epoch=2, difficulty="Hard", resources="Deathmatch", minutes=30),
}
STARTS.update(COPPER_TOWNS)

# Same terrain and resource rotation on the repaired building queue.
REPAIRED_FOOD = {n + 1100: start for n, start in AUTO_FOOD.items()}
STARTS.update(REPAIRED_FOOD)

# Both players finish local plots and budget for a first combat ship.
GUARDED_FOOD = {n + 1900: start for n, start in AUTO_FOOD.items()}
STARTS.update(GUARDED_FOOD)


# Take the reading after the original callback and before logging the charge. Only use in a repeat.
METER = b"""
local function instrument(name, callback)
    return function(view, memory)
        local result = callback(view, memory)
        local used, budget = ai.used()
        print(string.format("coverage.call %s used=%d budget=%d", name, used, budget))
        return result
    end
end
M.init = instrument("init", M.init)
M.step = instrument("step", M.step)
M.micro = instrument("micro", M.micro)
"""


# Flight observations run after the instruction reading. Keep them out of
# production scripts and require an identical uninstrumented replay.
FLIGHT_METER = b"""
local step = M.step
function M.step(view, memory)
    -- Classic passes this list to strategy, appends new events and replaces
    -- memory.hits. Never call ai.events() from a meter. It drains the queue.
    local events = memory.hits
    local result = step(view, memory)
    if events and events ~= memory.hits then
        for _, e in ipairs(events) do
            if e.kind == "attacked" and e.attacker then
                print(string.format("coverage.hit ms=%d source=%d player=%d target=%d",
                    e.time, e.attacker, e.player, e.unit))
            end
        end
    end
    if view.time % 5000 < 1026 then
        local ids = ai.units{category = "air"}
        for _, id in ipairs(ai.units{type = "sp15_space_fighter"}) do ids[#ids+1] = id end
        print("coverage.hangar count=" .. #ids)
        if #ids > 0 then
            local u = ai.get(ids, {"x", "y", "type", "inside", "base"})
            for i, id in ipairs(ids) do
                if u.type[i] then
                    print(string.format("coverage.plane id=%d unit=%s inside=%d base=%d x=%d y=%d",
                        id, u.type[i], u.inside[i] or 0, u.base[i] or 0, u.x[i] or -1, u.y[i] or -1))
                end
            end
        end
    end
    return result
end
"""


# Observe the live upgrade independently of the AI's cached tech tree.
FARM_METER = b"""
local step = M.step
function M.step(view, memory)
    local result = step(view, memory)
    if view.time % 30000 < 1026 and memory.civ and memory.rm then
        local tech = ai.techs{id=15036}[1]
        print(string.format("coverage.fields era=%d robot=%d plan=%d ordinary=%d automatic=%d want=%d",
            view.era, tech and tech.researched and 1 or 0,
            memory.civ.farm_type == "b_robotic_farm" and 1 or 0,
            #ai.units{type="b_farm", built=true}, #ai.units{type="b_robotic_farm", built=true},
            memory.rm.wanted.food))
    end
    return result
end
"""


# Observe starts and completions by ID after reading the callback charge.
# Only the profile replay should scan foundations. A worker can be
# interrupted after accepting an order, before any wood is actually paid.
PLOT_METER = b"""
local step, state = M.step, {}
function M.step(view, memory)
    local result = step(view, memory)
    for _, id in ipairs(ai.units{type="b_robotic_farm", built=false}) do
        if not state[id] then state[id] = "new" end
    end
    for _, id in ipairs(ai.keys(state)) do
        local u = ai.unit(id)
        local phase = not u and "gone" or u.built and "built" or u.hp > 1 and "working" or "foundation"
        if phase ~= state[id] then
            print(string.format("coverage.plot id=%d phase=%s hp=%d", id, phase, u and u.hp or 0))
            state[id] = phase
        end
        if phase == "built" or phase == "gone" then state[id] = nil end
    end
    return result
end
"""


def prepare(out, overlay, profile, flights=False, opponent=None, seat=1, farms=False, plots=False):
    def metered(path, folder):
        if not profile:
            return path
        main = (path / "main.lua").read_bytes().rstrip()
        if not main.endswith(b"\nreturn M"):
            raise ValueError("unexpected Classic entry point")
        wrapper = out / folder
        shutil.copytree(path, wrapper, ignore=lambda _, names: [
            n for n in names if n != "lib" and not n.endswith(".lua")])
        meter = METER + (FLIGHT_METER if flights else b"") + (FARM_METER if farms else b"")
        if plots:
            meter += PLOT_METER
        (wrapper / "main.lua").write_bytes(main.removesuffix(b"return M") + meter + b"\nreturn M\n")
        return wrapper

    candidate = metered(overlay, "meter")
    if opponent is None:
        duel.pair.prepare(out / "scripts", None, common=candidate)
    else:
        other = metered(opponent, "control")
        duel.pair.prepare(out / "scripts", candidate, common=other, control=other,
                          candidate_engine=duel.ENGINES[seat - 1], control_engine=duel.ENGINES[2 - seat])


def flags(out, seed, start):
    args = ["--seed", str(seed), "--ai", str(start.players - 1), "--map-size", start.size,
            "--map-type", start.kind, "--difficulty", start.difficulty, "--lobby", f"181={start.resources}",
            "--lobby", f"183=#{start.epoch}", "--pt-rate", "44", "--cheats", "none", "--personality", "balanced",
            "--local-ai", "classic_alt", "--engine", "classic_lua", "--game-seconds", str(60 * start.minutes),
            "--wall-timeout", "1800", "--sample-seconds", "30", "--ai-trace", "--trace", str(out / "trace"),
            "--game-log", str(out / "game.log"), "--report", str(out / "report.json"),
            "--checksum-trace", str(out / "ticks")]
    for control, team in enumerate(start.teams, 62):
        args += ["--lobby", f"{control}={team}"]
    return args


def opponent_file(name):
    """Return the simulator's premade file stem for a civilization from the game log."""
    if not name or name == "-":
        raise ValueError("missing civilization for player two")
    return "Classical Greece" if name == "Ancient_Greece" else name.replace("_", " ")


def matched_pair(args, seed):
    """Player one can consume random draws before player two picks a civilization."""
    if STARTS[seed].players != 2:
        raise ValueError("matching the opponent civilization needs two players")
    if code := run(args, seed, "prior", False):
        return code
    prior = args.output / str(seed) / "prior" / "game.log"
    _, players, *_ = duel.game_log.read(prior)
    opponent = opponent_file(players[2]["civ"])
    codes = [run(args, seed, "current", False, opponent_civ=opponent)]
    if args.profile:
        codes += [run(args, seed, "prior", True), run(args, seed, "current", True, opponent_civ=opponent)]
    return next((code for code in codes if code), 0)


def run(args, seed, role, profile, *, opponent_civ=None):
    out = args.output / str(seed) / (role + ("-profile" if profile else ""))
    out.mkdir(parents=True)
    seat = getattr(args, "candidate_seat", None)
    opponent = args.sources / "prior" if seat and role != "prior" else None
    prepare(out, args.sources / role, profile, seed in FLIGHTS, opponent, seat, farms=seed in FARMS, plots=seed in PLOT_CREWS)
    env = duel.copper.game_env(out / "scripts")
    env["EE_AI_EXP"] = "deposits,spending"
    sim = duel.sim
    with tempfile.TemporaryDirectory() as tmp, (out / "log").open("x") as log:
        tree = sim.stage_tree(sim.data_tree(args.data), Path(tmp) / "stage")
        exe = args.prior_exe if role == "prior" and args.prior_exe else args.exe
        options = flags(out, seed, STARTS[seed])
        if opponent_civ:
            options += ["--opponent-civ", opponent_civ]
        command = sim.command(exe.resolve(), tree, options)
        try:
            return subprocess.run(command, env=env, stdout=log, stderr=subprocess.STDOUT, timeout=1900).returncode
        except subprocess.TimeoutExpired:
            print("coverage timeout", file=log)
            return 124


class Flights:
    """Observe transitions with the same player, ID and class. Never sum coalesced damage."""

    def __init__(self):
        self.waiting = set()
        self.departures = {}
        self.moving = set()
        self.hits = []
        self.inside = {}
        self.orders = {}
        self.scouts = set()
        self.order_ms = None
        self.ordered = set()

    def explore(self, ms, unit):
        # The meter runs after strategy. A newly parked fighter may
        # first appear later in the log at the exact order timestamp.
        if ms != self.order_ms:
            self.ordered.clear()
            self.order_ms = ms
        self.ordered.add(unit)
        # One interval of the five-second meter plus one game step.
        if unit in self.inside:
            actor, when = self.inside[unit]
            if 0 <= ms - when <= 6100:
                self.orders[actor] = ms

    def sample(self, ms, row):
        actor = (int(row["id"]), row["unit"])
        pos = int(row["x"]), int(row["y"])
        if int(row["inside"]) > 0:
            self.waiting.add(actor)
            self.inside[actor[0]] = actor, ms
            if ms == self.order_ms and actor[0] in self.ordered:
                self.orders[actor] = ms
            return
        self.inside.pop(actor[0], None)
        if actor in self.waiting and min(pos) >= 0:
            if actor in self.orders and 0 <= ms - self.orders.pop(actor) <= 30000:
                self.scouts.add(actor)
            _, first = self.departures.setdefault(actor, (ms, pos))
            if first != pos:
                self.moving.add(actor)

    def report(self):
        by_source = {}
        for source, time in self.hits:
            by_source[source] = max(time, by_source.get(source, 0))
        result = {}
        space = {a for a in self.waiting if a[1] == "sp15_space_fighter"}
        air = self.waiting - space
        deck = {a for a in air if a[1].startswith(("a_carrierfighter", "a_carrier_fighter"))}
        for key, parked in (("air", air), ("space", space), ("deck", deck)):
            flights = self.departures.keys() & parked
            result[key + "_parked"] = len(parked)
            result[key + "_launched"] = len(flights)
            result[key + "_moving"] = len(flights & self.moving)
            result[key + "_scouts"] = len(flights & self.scouts)
            result[key + "_first_ms"] = min((self.departures[a][0] for a in flights), default=None)
            result[key + "_engaged"] = sum(by_source.get(a[0], -1) >= self.departures[a][0] for a in flights)
        return result


def purchases(commands, rows):
    """Accepted quantities in the first twenty minutes. Keep ground receipts separate from ship orders."""
    from fisheries import ship_classes
    units = ship_classes()[2]
    for row in rows.values():
        row.update(citizen_20=0, non_space_20=0, fighter_20=0, carrier_20=0, warship_20=0)
    for line in commands:
        if " next.cmd train " not in line or " result=ok " not in line:
            continue
        _, stamp, seat, _ = line.split(maxsplit=3)
        if int(stamp) > 1200000:
            continue
        cmd = duel.game_log.kv(line)
        name = units[int(cmd["a"])]
        row = rows[int(seat[1:])]
        if name in ("citizen", "female_citizen"):
            key = "citizen_20"
        elif name == "sp15_space_fighter":
            key = "fighter_20"
        elif name == "sp15_space_carrier":
            key = "carrier_20"
        elif name in ("sp15_space_corvette", "sp15_capital_ship"):
            key = "warship_20"
        elif name.startswith("sp15_"):
            continue
        else:
            key = "non_space_20"
        row[key] += int(cmd["n"])


def field_sample(row, event):
    f = duel.game_log.kv(event)
    row["field_samples"] += 1
    row["field_mismatch"] += int(f["plan"] != f["robot"])
    row["field_manual"] = int(f["ordinary"])
    row["field_automatic"] = int(f["automatic"])
    if int(f["era"]) >= 14 and f["robot"] == "0" and row["field_manual"] > 0:
        row["field_unupgraded"] += 1
        row["field_wanted"] += int(int(f["want"]) > 0)


def resources_at_finish(series):
    """Keep automatic production, refunds and worker receipts distinguishable.

    These runs start at game creation. 'got' measures interval credits, which
    include refunds. 'collected_total' comes from the cumulative statistics
    series and includes robotic harvests. Leave it blank for older logs.
    """
    fields = duel.RESOURCES
    credits = dict.fromkeys(fields, 0)
    for _, sample in series:
        for key, value in zip(fields, sample["got"].split("/"), strict=True):
            credits[key] += int(value)
    totals = series[-1][1].get("collected_total")
    values = map(int, totals.split("/")) if totals is not None else [None] * len(fields)
    result = {"credits_" + name: value for name, value in credits.items()}
    result.update(("collected_" + name, value) for name, value in zip(fields, values, strict=True))
    return result


def farm_economy(series):
    # Census credits include automatic income that bypasses the worker deposit log.
    food = metal = dry = samples = 0
    for ms, s in series:
        f, _, _, g, i = map(int, s["got"].split("/"))
        food += f
        metal += g + i
        if ms >= 600000 and not int(s["result"]) and int(s["buildings"]):
            samples += 1
            dry += int(int(s["stock"].split("/")[0]) < 50)
    last = series[-1][1]
    return dict(food=food, metal=metal, low_food=dry, economy_samples=samples,
                workers_end=int(last["citizens"]), army_end=int(last["army"]), unfinished=int(last["unfinished"]))


SPACE_COMBAT = {"sp15_space_fighter", "sp15_space_corvette", "sp15_capital_ship"}


def casualty(stats, player, event):
    """An off-map promotion can retain a previous attacker. Never award that kill."""
    fields = duel.game_log.kv(event)
    unit = fields["unit"]
    citizen = unit in ("citizen", "female_citizen")
    victim = stats[player]
    if citizen and duel.game_log.off_map_citizen(" " + event + " "):
        victim["citizens_off_map"] += 1
        return
    if citizen:
        victim["citizen_deaths"] += 1
    if unit in SPACE_COMBAT:
        victim["space_losses"] += 1
    killer = fields.get("killer", "").split(":")
    if len(killer) != 3:
        return
    source = int(killer[0])
    if source == player or source not in stats:
        return
    if citizen:
        victim["citizen_combat_deaths"] += 1
    if unit in SPACE_COMBAT:
        victim["space_combat_losses"] += 1
    if killer[1] in SPACE_COMBAT:
        stats[source]["space_kills"] += 1
        stats[source]["space_worker_kills"] += int(citizen)


def activity(lines, players, profiled):
    """Track gaps while a seat still has workers and a building. A dead seat cannot stall."""
    stats = {p: dict(order_gap=0, deposit_gap=0, orders=0, deposits=0, ship_ms=None, docks=0,
                     reported_fleet_retirements=0, fleet_paid_at_cap=0,
                     init_calls=0, step_calls=0, micro_calls=0, init_peak=0, step_peak=0, micro_peak=0)
             for p in players}
    hangars = {p: Flights() for p in players}
    for p in players:
        stats[p].update(hangar_samples=0, field_samples=0, field_mismatch=0, field_manual=0,
                        field_automatic=0, field_unupgraded=0, field_wanted=0, granaries=0,
                        citizen_deaths=0, citizen_combat_deaths=0, citizens_off_map=0,
                        space_losses=0, space_combat_losses=0, space_kills=0, space_worker_kills=0)
    last = {p: dict(orders=0, deposits=0) for p in players}
    commands = []
    for line in lines:
        if not line.startswith(("EE-AI ", "EE-GAME ")):
            continue
        _, stamp, seat, event = line.split(maxsplit=3)
        p, ms = int(seat[1:]), int(stamp)
        if p not in stats:
            continue
        item = stats[p]
        if " next.cmd " in event:
            commands.append(line)
            if " result=ok " in event + " ":
                last[p]["orders"] = ms
                item["orders"] += 1
                if " next.cmd build " in event and " a=52 " in event:
                    item["granaries"] += 1
                if " next.cmd explore " in event:
                    order = duel.game_log.kv(event)
                    if order["n"] == "1":
                        hangars[p].explore(ms, int(order["first"]))
        elif event.startswith("- deposit "):
            last[p]["deposits"] = ms
            item["deposits"] += 1
        elif event.startswith("sample "):
            fields = duel.game_log.kv(event)
            if (int(fields["result"]) or not int(fields["buildings"])
                    or int(fields["citizens"]) <= int(fields["boats"])):
                last[p] = dict(orders=ms, deposits=ms)
                continue
            for key in ("order", "deposit"):
                name = key + "_gap"
                item[name] = max(item[name], ms - last[p][key + "s"])
        elif " next.death unit=" in event or event.startswith("cp unit.death unit="):
            casualty(stats, p, event)
        elif " next.print coverage.fields " in event:
            if not profiled:
                raise ValueError("unexpected farm observations")
            field_sample(item, event)
        elif " next.print coverage.hangar " in event:
            item["hangar_samples"] += 1
        elif " next.print coverage.plane " in event:
            if not profiled or not item["hangar_samples"]:
                raise ValueError("unexpected aircraft sample")
            hangars[p].sample(ms, duel.game_log.kv(event))
        elif " next.print coverage.hit " in event:
            row = duel.game_log.kv(event)
            player = int(row["player"])
            if player != p and player in hangars:
                hangars[player].hits.append((int(row["source"]), int(row["ms"])))
        elif " next.print coverage.call " in event:
            name = event.split()[3]
            fields = duel.game_log.kv(event)
            if not profiled or int(fields["budget"]) != (300000 if name == "micro" else 2000000):
                raise ValueError(f"unexpected profile at {ms} for p{p}")
            item[name + "_calls"] += 1
            item[name + "_peak"] = max(item[name + "_peak"], int(fields["used"]))
        elif " next.print classic_lua army.kill " in event and event.split()[3:5] in (
                ["army.kill", "naval"], ["army.kill", "space"]):
            item["reported_fleet_retirements"] += int(duel.game_log.kv(event)["citizens"])
        elif " next.print classic_lua fleet.paid " in event:
            item["fleet_paid_at_cap"] += int(duel.game_log.kv(event)["n"])
        elif " next.print classic_lua fleet " in event:
            fleet = duel.game_log.kv(event)
            item["docks"] = max(item["docks"], int(fleet["docks"]))
            if item["ship_ms"] is None and any(int(fleet[k]) for k in ("corvettes", "fighters", "capitals")):
                item["ship_ms"] = ms
    if profiled and any(x["init_calls"] != 1 or not x["step_calls"] or not x["micro_calls"] for x in stats.values()):
        raise ValueError("incomplete profile")
    for p in players:
        stats[p].update(hangars[p].report())
    return stats, commands


def samples_reach_finish(report, samples, seats, log_end):
    """The game log samples every 30s. The driver can finish on the next clock boundary."""
    end = report["game_ms"]
    if log_end is not None and log_end != end:
        return False
    if any(not samples.get(p) for p in seats):
        return False
    last = samples[seats[0]][-1][0]
    if any(samples[p][-1][0] != last for p in seats):
        return False
    period = 30000
    if 0 <= end - last <= period:
        return True

    # A natural finish can precede the last EE-GAME sample by one
    # driver step. Require the driver's terminal frame, every previous
    # 30s sample on both sides, and no end marker claiming otherwise.
    bucket, phase = divmod(end, period)
    if (log_end is not None or report["outcome"] != "game-end" or phase >= 1000
            or not report["samples"] or report["samples"][-1]["game_ms"] != end):
        return False
    times = [t for t, _ in samples[seats[0]]]
    return (len(times) == bucket and all(0 <= t - i * period < 1000 for i, t in enumerate(times))
            and all([t for t, _ in samples[p]] == times for p in seats[1:]))


def inspect(folder, seed, start, profiled):
    """Read the actual lobby, sampled armies and game events, including every player in a team."""
    report = json.loads((folder / "report.json").read_text())
    setup = report["setup"]
    seats = list(range(1, start.players+1))
    lobby = {v["control"]: v["line"] for v in setup["lobby"]}
    choices = {177: start.size, 179: start.kind, 181: start.resources, 207: start.difficulty}
    teams = tuple(lobby[61+p] for p in seats)
    end = report["game_ms"]
    if (setup["seed"] != seed or setup["pt_rate"] != 44 or setup["cheats"] != "none"
            or setup["personality"] != "balanced" or setup["game_seconds"] != 60*start.minutes
            or any(lobby[k] != value for k, value in choices.items())
            or teams != (tuple(map(str, start.teams)) or ("-",)*start.players)
            or report["exit_code"] or report["outcome"] not in ("game-end", "time-cap")
            or (report["outcome"] == "time-cap" and not 0 <= end - start.minutes*60000 < 1000)):
        raise ValueError(f"incorrect setup or outcome in {folder}")
    head, players, samples, _, at, *_ = duel.game_log.read(folder / "game.log")
    if (int(head["seed"]) != seed or sorted(players) != seats or
            not samples_reach_finish(report, samples, seats, at) or
            any(players[p]["engine"] != ("classic_alt" if p == 1 else "classic_lua") or
                players[p]["civ"] == "-" or int(samples[p][0][1]["epoch"]) != start.epoch for p in seats)):
        raise ValueError(f"invalid start or game log in {folder}")
    opening = [(players[p]["civ"], players[p]["upgrades"], samples[p][0]) for p in seats]
    ticks = (folder / "ticks").read_bytes().splitlines()
    if not ticks or f" ms={end} ".encode() not in ticks[-1]:
        raise ValueError(f"incomplete recording in {folder}")
    stats, commands = activity(duel.game_log.path_lines(folder / "game.log"), seats, profiled)
    if seed in FLIGHTS:
        purchases(commands, stats)
    if seed in FLIGHTS and profiled and any(not stats[p]["hangar_samples"] for p in seats):
        raise ValueError("missing aircraft observations")
    for p in seats:
        frames = [r for sample in report["samples"] for r in sample["players"] if r["index"] == p]
        row = stats[p]
        row.update(resources_at_finish(samples[p]))
        if seed in FARMS:
            if profiled and not row["field_samples"]:
                raise ValueError("missing farm observations")
            row.update(farm_economy(samples[p]))
        row.update(civ=players[p]["civ"], naval=max(x["naval"] for x in frames), air=max(x["air"] for x in frames),
                   army=max(x["army"] for x in frames), epoch=frames[-1]["epoch"], ticks=len(ticks),
                   outcome=report["outcome"], winners=",".join(map(str, report["winners"])), end_ms=end)
    return opening, stats, ticks, commands


def compare(folder, seed, profile=True):
    rows = []
    reference = None
    for role in ("prior", "current"):
        games = []
        for metered in ([False, True] if profile else [False]):
            path = folder / (role + ("-profile" if metered else ""))
            try:
                log = (path / "log").read_text(errors="replace")
                failure = next((s for s in log.splitlines() if "SIM next.error" in s or
                                "budget_exceeded" in s or "coverage timeout" in s), "")
                if failure:
                    raise ValueError(failure)
                game = inspect(path, seed, STARTS[seed], metered)
                if reference is None:
                    reference = game[0]
                elif game[0] != reference:
                    raise ValueError("civilizations or opening samples changed")
                games.append(game)
            except (OSError, KeyError, ValueError, IndexError) as error:
                rows.append(dict(seed=seed, role=path.name, error=str(error)))
                games.append(None)
        if not games[0]:
            continue
        matched = None
        if profile and games[1]:
            matched = games[0][2:] == games[1][2:]
        for seat, stats in games[0][1].items():
            row = dict(seed=seed, role=role, seat=seat, profile_match=matched)
            for name, value in stats.items():
                flight = name.startswith(("space_", "air_", "deck_")) or name == "hangar_samples"
                field = name.startswith("field_")
                if field or flight or name.endswith(("_calls", "_peak")):
                    if matched and (not flight or seed in FLIGHTS) and (not field or seed in FARMS):
                        row[name] = games[1][1][seat][name]
                else:
                    row[name] = value
            rows.append(row)
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("sources", type=Path, help="prior/ and current/ from the release test")
    parser.add_argument("output", type=Path)
    parser.add_argument("--exe", type=Path, default=Path("build/rust/release/ee-sim"))
    parser.add_argument("--prior-exe", type=Path, help="use another engine build for the prior scripts")
    parser.add_argument("--data", default="build/data-root")
    parser.add_argument("--jobs", type=int, default=2)
    parser.add_argument("--seeds", type=int, nargs="+", choices=STARTS, default=list(COVERAGE))
    parser.add_argument("--candidate-seat", type=int, choices=(1, 2),
                        help="vary only this seat against a fixed prior opponent in two-player games")
    parser.add_argument("--match-opponent-civ", action="store_true",
                        help="reuse the mirror's second civilization even if the first order consumes a draw")
    parser.add_argument("--profile", action="store_true")
    parser.add_argument("--read", action="store_true", help="score existing games")
    args = parser.parse_args()
    if args.candidate_seat:
        if any(STARTS[seed].players != 2 for seed in args.seeds):
            parser.error("a fixed opponent needs two-player starts")
        if args.prior_exe and args.prior_exe.resolve() != args.exe.resolve():
            parser.error("a fixed opponent comparison needs the same simulator")
    if args.match_opponent_civ and any(STARTS[n].players != 2 for n in args.seeds):
        parser.error("matching the opponent civilization needs two players")
    args.output = args.output.resolve()
    args.sources = args.sources.resolve()
    if not args.read:
        with ThreadPoolExecutor(args.jobs) as pool:
            if args.match_opponent_civ:
                cases = [pool.submit(matched_pair, args, n) for n in args.seeds]
            else:
                cases = [pool.submit(run, args, n, role, profile) for n in args.seeds
                         for role in ("prior", "current") for profile in ([False, True] if args.profile else [False])]
            for task in cases:
                if code := task.result():
                    print(f"simulator exited with code {code}", file=sys.stderr)
    rows = [r for seed in args.seeds for r in compare(args.output / str(seed), seed, args.profile)]
    print(json.dumps(rows, indent=2))
    if any("error" in r or r.get("profile_match") is False for r in rows):
        sys.exit(1)


if __name__ == "__main__":
    main()
