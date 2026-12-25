"""TEST ONLY: the renderer's reference scenes (docs/progress/renderer-simplification-plan.md R1), played by
fixture_game.py --exercise scenes --scenes NAME and compared by tools/render_compare.py.

A set is a list of sessions; a session is one random-map game (its lobby: map type, start epoch, computers, Reveal
Map; paced=True: every tick up to a halt is drawn once, for what moves on in each drawn frame) and its steps, run in
order:
  dict(halt=PT)                         the simulation runs to physics tick PT and stops there (fixture `halt`)
  dict(shot=NAME, at=(DX, DY), zoom=P)  the camera's focus DX, DY tiles from the session's home (the focus when
                                        the game started; abs=(X, Y) for a point of the map instead), the zoom P
                                        percent (100 the original's farthest); the frame captured as NAME.bmp
  dict(cast=CALAMITY, offset=N)         a calamity cast N tiles east of the camera's focus (fixture `cast`)
  dict(effects=[(ROW, SITE, DX, DY)..]) graphic effects made DX, DY tiles from the session's home (in the editor: of
                                        the map's corner), all in the tick the simulation is halted at (fixture
                                        `effect`; its sites are PLACED ..); a fifth number is the kind to make instead
                                        of the row's own, for the kinds that no row has
  dict(units=[(OBJECT, DX, DY)..])      finished units of dbobjects.csv's rows for the player, on the tiles DX, DY from
                                        the session's home (fixture `unit`); a fourth number is the player they are
                                        for (0: the local one), a fifth how much of a building is built, in percent
  dict(remove=[(DX, DY)..])             the player's units nearest those tiles taken out of the game
Every capture is taken with the simulation halted and the graphics thread's clock frozen (fixture `freeze`), with
the pointer held at PARK: the same build and seed give the same frame from run to run, and two renderers can be
compared pixel for pixel.

The seed (fixture_game.py --seed) and the PT rate (--pt-rate) are the set's (SEED, PT_RATE); the time factor too.
"""

SEED = 7
PT_RATE = 20
TIME_FACTOR = '4'
# the graphics thread's frozen clock (ms): the same in every run, and later than the clock (TMGetTime: ms since
# the machine started, 32 bits) so that the water's animation frame is this time's own (fixture/scene.rs); 46 days
FROZEN_MS = 4_000_000_000
# where the pointer is held during captures (window fractions: over the panel at the bottom left)
PARK = (0.04, 0.965)
# editor sessions: hold pointer on the bottom frame border away from the left toolbar tabs and off the 3D terrain
EDITOR_PARK = (0.50, 0.992)
# frames taken past the first two of a shot when they differ (a frame begun before the camera moved, on a busy
# machine): the shot is the first of two in a row that agree; still differing after these, it is flagged unsteady
SETTLE_FRAMES = 4
# the wait for one frame: the editor's take over ten seconds on a loaded machine without a GPU
FRAME_SECONDS = 90

# zoom levels: 100 the original's farthest, the camera.maximum_zoom_out default 200
NEAR, MID, FAR, FARTHEST = 40, 70, 100, 200

# where an effect is made (crates/ee_game/src/fixture/effect.rs)
PLACED, ON_UNIT, TO_POINT, BETWEEN_UNITS, WEATHER, BETWEEN_POINTS, LINE = range(7)


def effect_steps(name, start, effects, ages=(2, 10, 30), at=(0, 0), zoom=NEAR):
    """The effects made at PT `start`, and a shot of them at each age (in PTs of 50 ms)."""
    steps = [dict(halt=start), dict(effects=effects)]
    for age in ages:
        steps += [dict(halt=start + age), dict(shot=f'{name}-{age}', at=at, zoom=zoom)]
    return steps


SETS = {
    # the reference set: seed 7's Small Continental map (home at about 91.5, 56.5 of 116 tiles; water at the top
    # middle and on the left, the map's corners show the sky), one computer
    'core': [
        dict(name='stone', lobby={}, ai_players=1, steps=[
            dict(halt=60),
            dict(shot='stone-home-near', at=(0, 0), zoom=NEAR),
            dict(shot='stone-home-mid', at=(0, 0), zoom=MID),
            dict(shot='stone-home-far', at=(0, 0), zoom=FAR),
            dict(shot='stone-home-farthest', at=(0, 0), zoom=FARTHEST),
            dict(shot='stone-fog-edge', at=(16, 4), zoom=FAR),
            dict(shot='stone-unexplored', abs=(40, 40), zoom=FAR),
            dict(halt=1200),
            dict(shot='stone-later-mid', at=(0, 0), zoom=MID),
            dict(cast='volcano', offset=4),
            dict(halt=1240),
            dict(shot='stone-volcano', at=(4, 0), zoom=MID),
            dict(halt=1320),
            dict(shot='stone-volcano-later', at=(4, 0), zoom=FAR),
        ]),
        dict(name='revealed', lobby={}, lobby_check={215: 1}, ai_players=1, steps=[
            dict(halt=60),
            dict(shot='map-coast', abs=(60, 100), zoom=MID),
            dict(shot='map-water', abs=(10, 60), zoom=FAR),
            dict(shot='map-island', abs=(35, 85), zoom=FARTHEST),
            dict(shot='map-sky-corner', abs=(10, 106), zoom=FAR),
            dict(shot='map-sky-far', abs=(106, 106), zoom=FARTHEST),
            dict(shot='map-forest', abs=(60, 60), zoom=MID),
            dict(halt=3600),
            dict(shot='map-home-later', at=(0, 0), zoom=FAR),
            dict(shot='map-overview', abs=(58, 58), zoom=FARTHEST),
        ]),
        dict(name='middle', lobby={183: 'Middle Ages'}, ai_players=1, steps=[
            dict(halt=60),
            dict(shot='middle-home-near', at=(0, 0), zoom=NEAR),
            dict(shot='middle-home-far', at=(0, 0), zoom=FAR),
        ]),
        dict(name='industrial', lobby={183: 'Industrial Age'}, ai_players=1, steps=[
            dict(halt=60),
            dict(shot='industrial-home-near', at=(0, 0), zoom=NEAR),
            dict(shot='industrial-home-far', at=(0, 0), zoom=FAR),
        ]),
        # the scenario editor's terrain tools on a 40 x 40 blank map (a diamond around 40, 40; tools/sim_editor's
        # script): painted terrains, raised ground and hills, the brush's highlight. No units: placing one faulted
        # the renderer in drawn_complex (a dangling model) in these runs (PORT_LEARNINGS, the renderer's scenes)
        dict(name='editor', editor=True, steps=[
            dict(edit=['tab 0', 'blank 40 40 3', 'tab 2', 'terrain 20 32 45 38 40', 'terrain 22 42 50 47 46',
                       'terrain 31 44 38 50 33', 'terrain 41 30 36 35 31', 'tab 1', 'elevation raise 3 34 52 38 48',
                       'elevation hills 2 48 52 52 48', 'elevation level 0 36 50 37 49']),
            dict(shot='editor-mid', abs=(40, 42), zoom=MID),
            dict(shot='editor-far', abs=(40, 42), zoom=FAR),
            dict(shot='editor-hills', abs=(46, 50), zoom=NEAR),
            dict(edit=['tab 2', 'brushhl 40 40 1']),
            dict(shot='editor-brush', abs=(40, 40), zoom=MID),
        ]),
        dict(name='nano', lobby={183: 'Nano Age'}, ai_players=1, steps=[
            dict(halt=60),
            dict(shot='nano-home-near', at=(0, 0), zoom=NEAR),
            dict(shot='nano-home-far', at=(0, 0), zoom=FAR),
        ]),
    ],
    # extended R3 coverage: in-world 2D (R3.7: bars, selection rings, dragged box, building placement ghost & dotted
    # lines, floating labels), minimap region check (R3.8), pointer over 3D view (R3.9), editor grid mode, space map
    # star boxes, trilinear filtering, and orthographic camera view
    'extended': [
        dict(name='ui-world2d', lobby={}, lobby_check={215: 1}, ai_players=1, steps=[
            dict(halt=60),
            dict(box_select=(0.15, 0.15, 0.85, 0.85), halt=1000),
            dict(shot='world2d-bars', at=(0, 0), zoom=MID, minimap_check=True),
            dict(shot='pointer-3d', at=(0, 0), zoom=MID, pointer=(0.50, 0.45), minimap_check=True),
            dict(lclick=(0.32, 0.878), what='build house', sleep=0.8),
            dict(shot='world2d-placement', at=(2, 0), zoom=MID, pointer=(0.55, 0.45)),
            dict(screenevent=0x0b01, sleep=0.5),
            dict(shot='world2d-dragbox', at=(0, 0), zoom=MID, drag=(0.20, 0.25, 0.72, 0.62)),
            dict(camera='home', sleep=0.3),
            dict(lclick=(0.42, 0.46), what='select capitol', sleep=0.8),
            dict(shot='world2d-damaged-bldg', at=(0, 0), zoom=MID, minimap_check=True),
        ]),
        # floating unit label & non-own hover (R3.7): allied AI on Team 1 shares line-of-sight from PT 0 (a 2nd AI on
        # Team 2 keeps the match live), so hovering over the allied AI's capitol populates debug_unit & debug_text in
        # fill.rs (both classic and wgpu skip DrawLabels text when command_type != 0 per classic 0x516692)
        dict(name='labels', lobby={62: '1', 63: '1', 64: '2'}, lobby_check={215: 1}, ai_players=2, steps=[
            dict(halt=60),
            dict(shot='world2d-labels', abs=(92.5, 57.0), zoom=MID, pointer=(0.55, 0.51)),
        ]),
        dict(name='ortho', lobby={}, ai_players=1, steps=[
            dict(halt=60),
            dict(screenevent=0x0b1f, sleep=0.1),
            dict(screenevent=0x0b1f, sleep=5.0),
            dict(shot='ortho-home-mid', at=(0, 0), zoom=MID),
            dict(shot='ortho-home-far', at=(0, 0), zoom=FAR),
        ]),
        dict(name='editor-grid', editor=True, steps=[
            dict(edit=['tab 0', 'blank 40 40 3', 'tab 2', 'terrain 20 32 45 38 40', 'terrain 22 42 50 47 46',
                       'terrain 31 44 38 50 33', 'terrain 41 30 36 35 31', 'tab 1', 'elevation raise 3 34 52 38 48',
                       'elevation hills 2 48 52 52 48', 'elevation level 0 36 50 37 49']),
            dict(key=0x14, ms=120, sleep=0.8),
            dict(shot='editor-grid-mid', abs=(40, 42), zoom=MID),
            dict(shot='editor-grid-far', abs=(40, 42), zoom=FAR),
        ]),
        dict(name='space', lobby={179: 'Planets Small', 183: 'Space Age'}, lobby_check={215: 1}, ai_players=1, steps=[
            dict(halt=60),
            dict(shot='space-home-mid', at=(0, 0), zoom=MID),
            dict(shot='space-home-far', at=(0, 0), zoom=FAR),
            dict(shot='space-stars-farthest', abs=(58, 58), zoom=FARTHEST),
        ]),
        dict(name='trilinear', lobby={}, ai_players=1, config=['graphics.trilinear_filter=true'], steps=[
            dict(halt=60),
            dict(shot='trilinear-home-near', at=(0, 0), zoom=NEAR),
            dict(shot='trilinear-home-far', at=(0, 0), zoom=FAR),
        ]),
    ],
    # the procedural models (R4.5b step 3, built in Rust since): the earthquake's mesh, the hurricane's rain, the
    # computer's base later, and placed farms (their ground and crops); the selection rings are the extended set's
    'procmodels': [
        dict(name='procmodels', lobby={}, lobby_check={215: 1}, ai_players=1, steps=[
            dict(halt=60),
            dict(cast='earthquake', offset=4),
            dict(halt=140),
            dict(shot='pm-quake', at=(4, 0), zoom=MID),
            dict(cast='hurricane', offset=4),
            dict(halt=220),
            dict(shot='pm-hurricane', at=(4, 0), zoom=MID),
            dict(halt=3600),
            dict(shot='pm-overview', abs=(58, 58), zoom=FARTHEST),
            dict(shot='pm-overview-far', abs=(30, 60), zoom=FAR),
        ]),
        # farms up close (their ground and crops: R4.5b step 3 rest, built in Rust): the computer builds none in the
        # games above, so two are placed in the scenario editor on a blank map
        dict(name='farms', editor=True, steps=[
            dict(edit=['tab 0', 'blank 40 40 3', 'place 1 42 40 40 0', 'place 1 42 44 37 0']),
            dict(shot='pm-farm-near', abs=(41, 39), zoom=NEAR),
            dict(shot='pm-farm-mid', abs=(41, 39), zoom=MID),
        ]),
    ],
    # The hurricane in effects-late covers the precipitation. Same terrain, ticks and camera in each game here,
    # including the clear view. Give the rain time to reach full strength and the snow time to reach the ground.
    'weather': [
        dict(name=name, paced=True, lobby={}, lobby_check={215: 1}, ai_players=1,
             steps=effect_steps(name, 60, [(row, WEATHER, 0, 0)] if row else [], ages=(10, 60, 160, 330, 600), zoom=MID))
        for name, row in [('clear', None), ('rain', 84), ('snow', 172)]
    ],
    # every kind of graphic effect the fixture can make, each at least once (docs/progress/rust-dx1.md has the list, and
    # the kinds that are missing): rows of dbgfxeffects.csv
    'effects': [
        dict(name='effects', paced=True, lobby={}, lobby_check={215: 1}, ai_players=1, steps=(
            # indicator, sparks, lightning, smoke, shockwave, 3D explosion, water splash, ripple
            effect_steps('fx-placed', 60, [
                (94, PLACED, -4, -4), (15, PLACED, -1, -4), (21, PLACED, 2, -4), (36, PLACED, 5, -4),
                (63, PLACED, -4, 4), (203, PLACED, -1, 4), (2, PLACED, 2, 4), (13, PLACED, 5, 4)], zoom=MID)
            # smoke generator, 2D particle, decal, 3D particle, emitter, multi-effect, waypoint
            + effect_steps('fx-parts', 400, [
                (90, PLACED, -4, -4), (108, PLACED, -1, -4), (259, PLACED, 2, -4), (119, PLACED, 5, -4),
                (117, PLACED, -4, 4), (123, PLACED, 0, 4), (130, PLACED, 4, 4)], zoom=MID)
            # line of smoke, flies between points, earthquake, order line, vortex (no row: the first smoke's)
            + effect_steps('fx-lines', 800, [
                (99, LINE, -4, -4), (42, BETWEEN_POINTS, 2, -4), (37, BETWEEN_POINTS, -4, 0),
                (96, BETWEEN_POINTS, 3, 0), (36, PLACED, -2, 4, 0x31)], zoom=MID)
            # missile trail, explosion, fire, blood, glow, hoop, fire damage, teleport, time warp (no row: a teleport's)
            + effect_steps('fx-units', 1200, [
                (17, ON_UNIT, -4, -4), (10, ON_UNIT, 4, -4), (8, ON_UNIT, -4, 4), (16, ON_UNIT, 4, 4),
                (107, ON_UNIT, 0, 6), (1, ON_UNIT, 6, 0), (175, ON_UNIT, 0, 0), (149, ON_UNIT, -6, 0),
                (149, ON_UNIT, 0, -6, 0x44)])
            # pulse ball, square and circle icon, destruction smoke, leprosy, fireball, vehicle's smoke
            + effect_steps('fx-carried', 1600, [
                (20, ON_UNIT, 4, -4), (52, ON_UNIT, 0, 0), (55, ON_UNIT, 0, 0), (100, ON_UNIT, -4, 4),
                (40, ON_UNIT, 4, 4), (50, ON_UNIT, 0, 6), (91, ON_UNIT, 6, 0)])
        )),
        # (a second game, so that no part takes more than ten minutes)
        dict(name='effects-late', paced=True, lobby={}, lobby_check={215: 1}, ai_players=1, steps=(
            # pulse cannon, nano virus, hurricane
            effect_steps('fx-storms', 60, [
                (157, ON_UNIT, -4, -4), (190, ON_UNIT, 4, 4), (41, ON_UNIT, 0, 6)], zoom=MID)
            # breath, tracers, shells, beam, citizen's beam, confirmation, pulse cannon ball (no row: an explosion's)
            + effect_steps('fx-shots', 660, [
                (86, BETWEEN_UNITS, 4, -4), (19, BETWEEN_UNITS, -4, 4), (48, BETWEEN_UNITS, 4, 4),
                (150, BETWEEN_UNITS, 6, 0), (271, TO_POINT, 3, -3), (184, TO_POINT, 3, 3),
                (203, TO_POINT, -3, 3, 0x43)], zoom=MID)
            + effect_steps('fx-rain', 1060, [(84, WEATHER, 0, 0)], zoom=MID)
            + effect_steps('fx-snow', 1460, [(172, WEATHER, 0, 0)], zoom=MID)
            + effect_steps('fx-nuclear', 1860, [(64, ON_UNIT, 0, 0)], zoom=MID)
            + effect_steps('fx-flash', 2260, [(285, ON_UNIT, 0, 0)], zoom=MID)
        )),
        # models with parts that circle around them, which the program that draws must supply: the rally flags of a
        # building, a fighter, a bomber, an atomic bomber and a paratrooper, and the swirl on top of a priest tower
        dict(name='effects-turning', paced=True, lobby={}, lobby_check={215: 1}, ai_players=1, steps=[
            dict(halt=60),
            dict(units=[(752, 4, 0)])]
            + effect_steps('fx-turning', 80, [
                (210, PLACED, -4, -3), (212, PLACED, 0, -4), (213, PLACED, 4, 3), (214, PLACED, -4, 4),
                (245, PLACED, 0, 4), (247, ON_UNIT, 4, 0)], zoom=FAR)
        ),
        # the kinds made for one sort of building: venting, shield battery, cloaked capitol
        dict(name='effects-buildings', paced=True, lobby={}, lobby_check={215: 1}, ai_players=1, steps=(
            effect_steps('fx-buildings', 60, [
                (278, ON_UNIT, 0, 0), (153, ON_UNIT, 0, 0), (254, ON_UNIT, 0, 0)], zoom=MID)
        )),
        # the kinds that need a weapon (muzzle flash and smoke, the calamities' shots), a farm's ground and crops, a
        # space gate's energy wall between its posts and the next wall pieces, and the volcano's effect alone
        dict(name='effects-armed', paced=True, lobby={}, lobby_check={215: 1}, ai_players=1, steps=[
            dict(halt=60),
            dict(units=[(29, -6, -3), (154, 6, -3), (42, -5, 5), (766, 2, 7), (767, 5, 7), (766, 8, 7)]),
            dict(halt=80),
            dict(shot='fx-farm-gate', at=(0, 4), zoom=NEAR)]
            + effect_steps('fx-weapons', 100, [
                (5, ON_UNIT, -6, -3), (205, ON_UNIT, 6, -3), (81, TO_POINT, -6, -3), (83, BETWEEN_UNITS, 6, -3),
                (156, TO_POINT, 6, -3), (151, BETWEEN_UNITS, -6, -3)], zoom=MID)
            + effect_steps('fx-volcano', 400, [(35, PLACED, 6, 0)], ages=(10, 60), zoom=MID)
        ),
    ],
    # a house being placed by the citizens while effects are drawn among the units, near and far: the ripples of the
    # ground, arrows and shells in flight; in the low view of the nearest zoom the far ones stand in the scene's fog
    'placing': [
        dict(name='placing', lobby={}, lobby_check={215: 1}, ai_players=1, steps=[
            dict(halt=60),
            dict(box_select=(0.15, 0.15, 0.85, 0.85), halt=1000),
            dict(lclick=(0.32, 0.878), what='build house', sleep=0.8),
            dict(effects=[(13, PLACED, 0, dy) for dy in (-6, -3, 3, 6, 9, 12, 16, 20)]
                 + [(13, PLACED, 4, dy) for dy in (-6, -3, 3, 6, 9, 12, 16, 20)]
                 + [(62, BETWEEN_UNITS, 0, 12), (200, BETWEEN_UNITS, 4, 12)]),
            dict(halt=1004),
            dict(shot='placing-nearest', at=(-8, 0), zoom=5, pointer=(0.55, 0.45)),
            dict(shot='placing-near', at=(-8, 0), zoom=NEAR, pointer=(0.55, 0.45)),
            dict(shot='placing-far', at=(-8, 0), zoom=FAR, pointer=(0.55, 0.45)),
        ]),
    ],
    # buildings of the other player that are only remembered, once the citizens that saw them are gone: a house, one that
    # is half built, and a radar centre whose dish was turning, beside one that is still seen and turns on
    'remembered': [
        dict(name='remembered', lobby={183: 'Atomic Age - WW1'}, ai_players=1, steps=[
            dict(halt=60),
            dict(units=[(32, 25, -2), (32, 28, 1), (37, 24, -3, 2), (37, 26, -1, 2, 50), (384, 26, 2, 2)]),
            dict(halt=80),
            dict(shot='seen', at=(26, -1), zoom=MID),
            dict(remove=[(25, -2), (28, 1)]),
            dict(halt=100),
            dict(units=[(32, 33, 7), (384, 31, 5, 2)]),
            dict(halt=160),
            dict(shot='remembered-near', at=(26, -1), zoom=NEAR),
            dict(shot='remembered-mid', at=(26, -1), zoom=MID),
            dict(shot='remembered-far', at=(29, 2), zoom=FAR),
        ]),
    ],
    # buildings of several parts, a gate in its wall, an airport with its runway, and some units
    'buildings': [
        dict(name='walls', paced=True, lobby={183: 'Atomic Age - WW1'}, lobby_check={215: 1}, ai_players=1, steps=[
            dict(halt=60),
            dict(units=[(471, 0, 7), (471, 1, 7), (442, 3, 7), (471, 5, 7), (471, 6, 7), (465, 8, 7), (766, 2, 11),
                        (767, 5, 11), (766, 8, 11), (29, -6, -3), (29, -7, -3), (90, 9, 4)]),
            dict(halt=80),
            dict(shot='walls-near', at=(3, 7), zoom=NEAR),
            dict(shot='walls-mid', at=(3, 7), zoom=MID),
            dict(halt=200),
            dict(shot='walls-later', at=(3, 7), zoom=MID),
        ]),
        dict(name='airport', paced=True, lobby={183: 'Atomic Age - WW1'}, lobby_check={215: 1}, ai_players=1, steps=[
            dict(halt=60),
            dict(units=[(66, 0, 9)]),
            dict(halt=80),
            dict(shot='airport-near', at=(0, 9), zoom=NEAR),
            dict(shot='airport-mid', at=(0, 9), zoom=MID),
            dict(halt=200),
            dict(shot='airport-later', at=(0, 9), zoom=MID),
        ]),
    ],
    # buildings that are seen through (the HUD's button, always transparent), one behind the other: each is blended over
    # what stands behind it
    'seen-through': [
        dict(name='seen-through', lobby={183: 'Middle Ages'}, lobby_check={215: 1}, ai_players=1, steps=[
            dict(halt=60),
            dict(units=[(39, -4, 5), (34, 0, 5), (64, 4, 5), (62, -4, 9), (54, 0, 9), (39, 4, 9), (34, 0, 13)]),
            dict(halt=80),
            dict(shot='solid-near', at=(0, 8), zoom=NEAR),
            dict(lclick=(0.944, 0.975), what='buildings always transparent', sleep=0.8),
            dict(shot='seen-through-near', at=(0, 8), zoom=NEAR),
            dict(shot='seen-through-mid', at=(0, 8), zoom=MID),
        ]),
    ],
    # a first look: where things are (the home, the zooms) for a new seed or map type
    'survey': [
        dict(name='survey', lobby={}, ai_players=1, steps=[
            dict(halt=60),
            dict(shot='home-near', at=(0, 0), zoom=NEAR),
            dict(shot='home-far', at=(0, 0), zoom=FAR),
            dict(shot='home-farthest', at=(0, 0), zoom=FARTHEST),
            dict(shot='east-far', at=(20, 0), zoom=FAR),
            dict(shot='north-far', at=(0, 20), zoom=FAR),
        ]),
    ],
    # the whole map revealed, seen from a grid of points: where the water, the coasts and the edges are
    'survey-map': [
        dict(name='survey-map', lobby={}, lobby_check={215: 1}, ai_players=1, steps=[dict(halt=60)] + [
            dict(shot=f'grid-{x}-{y}', abs=(x, y), zoom=FARTHEST) for y in (10, 35, 60, 85, 106)
            for x in (10, 35, 60, 85, 106)
        ]),
    ],
    # two games in one session: verifies persistent static models survive map_destroy() (`clear_dynamic_meshes`)
    # and the second game retains Game 1's static draw share (`total_static / (total_static + total_dynamic)`).
    'two-games': [
        dict(name='two-games', lobby={}, ai_players=1, render_stats=1, steps=[
            dict(halt=60),
            dict(shot='two-games-g1-near', at=(0, 0), zoom=NEAR),
            dict(restart_game=60),
            dict(shot='two-games-g2-near', at=(0, 0), zoom=NEAR),
            dict(shot='two-games-g2-mid', at=(0, 0), zoom=MID),
            dict(assert_static_draws=True),
        ]),
    ],
}


def steps_named(sessions):
    """The shot names of a set, in order."""
    return [s['shot'] for session in sessions for s in session['steps'] if 'shot' in s]
