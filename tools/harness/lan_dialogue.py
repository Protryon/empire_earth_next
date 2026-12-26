"""Open seats and a wait for dialogue, made only in the LAN fixture's staged install."""
import wave

import synth_scenario as scn

CASES = ('host', 'joiner', 'everyone', 'voice', 'notice', 'resume', 'migration')
VOICE = 'LANDialogueProbe.wav'
EVERYONE = 3
HOST = scn.HUMAN
JOINER = HOST + 1
SECOND_SCENE = 45
CAMP = scn.CAMERA


def trigger(number, cinematic, effects):
    return dict(mName=scn._z(f'Cue {number}'), mText=scn.EMPTY, mIsOn=1, mIsLooping=0, mHasFired=0,
                mIsInCinematic=cinematic, mConditionDuration=0, mConditionStartTime=0, mID=number,
                conds=[(0, 0, 0)], effs=effects)


def script(case):
    """Effect references start at 1. Trigger entries are (seconds, and/end, effect)."""
    effects = []

    def effect(name, **fields):
        index = len(effects) + 1
        effects.append(dict(scn.EFFECT_DEFAULT, mName=scn._z(name), mID=index, **fields))
        return index

    def speak(text, to, duration):
        sound = scn._z(VOICE) if case == 'voice' else scn.EMPTY
        return effect('Speak', mType=4, mMediaAction=2, mMessagePlayer=to, mMessage=scn._z(text),
                      mDuration=duration, mFileName=sound)

    start = effect('Start cinematic', mType=5, mGameAction=4)
    end = effect('Wait for speech', mType=5, mGameAction=5)
    units = effect('Create units', mType=1, mObjectAction=0, mObject=1)
    if case == 'resume':
        # Save with a private line playing and a broadcast still in the queue.
        first = speak('Look for the green flag.', JOINER, 44)
        second = speak('A second line.', EVERYONE, 10)
        last = speak('Last scene.', HOST, 6)
        return [trigger(1, False, [(4, 1, first), (5, 1, second), (30, 0, units)]),
                trigger(2, True, [(65, 1, start), (66, 1, last), (67, 0, end)])], effects

    if case == 'voice':
        # 130 effects using a single recording. Only the one in the last packet plays.
        for _ in range(129):
            speak('Unused.', EVERYONE, 1)
    to = {'host': HOST, 'joiner': JOINER}.get(case, EVERYONE)
    line = speak('Look for the green flag.', to, {'voice': 3, 'notice': 130, 'migration': 180}.get(case, 9))
    cues = [(5, 1, start), (6, 1, line)]
    if case == 'notice':
        notice = effect('Notice', mType=4, mMediaAction=3, mMessagePlayer=EVERYONE,
                        mMessage=scn._z('Read this before we sail.'), mDuration=0)
        cues.append((6, 1, notice))
    cues.append((7, 0, end))
    triggers = [trigger(1, True, cues), trigger(2, False, [(30, 0, units)])]
    if case == 'migration':
        # A departure ends the running cinematic and discards its pending effects.
        # Fire the next trigger later so we can also test who may skip then.
        later = speak('Under new command.', EVERYONE, 130)
        second = trigger(3, True, [(1, 1, start), (2, 1, later), (3, 0, end)])
        second['mConditionDuration'] = SECOND_SCENE
        triggers.append(second)
        # Seat three commands airports and bombers in the original mission.
        # A move there goes to the planes, leaving the airport without a
        # location goal. Give this exercise a group of infantry instead.
        clear = effect('Clear camp', mType=1, mObjectAction=4, mObject=2)
        planes = effect('Remove air force', mType=1, mObjectAction=4, mObject=3)
        triggers[1] = trigger(2, False, [(30, 1, clear), (30, 1, planes), (30, 0, units)])
    return triggers, effects


def stage(root, case):
    base = scn.read_base(root / scn.BASE_SSA, scn.BASE_MEMBER)
    header, chunks = scn.split_file(base)
    h = scn.parse_header(header[4:])
    path = root / 'Data' / 'Scenarios' / f'Dialogue-{case}.scn'
    path.parent.mkdir(exist_ok=True)
    h['mName'] = scn._z(path.name)
    h['media'] = {key: scn.EMPTY for key in h['media']}
    h['mLockTeams'] = 0
    h['players'][1]['mB36'] = False  # open the second seat
    if case == 'migration':
        h['players'][2]['mB36'] = False
    left, top, right, bottom = scn.AREAS['base']
    area = dict(mName=scn._z('Camp'), mText=scn.EMPTY, ax=0., ay=0., left=left, top=top, right=right,
                bottom=bottom, mHasRectangle=1, mHasAnchor=0, mSelectMode=0, mTilesTime=0, mID=1)
    areas = [area]
    if case == 'migration':
        # Clear the whole base, keeping the new infantry within sight of
        # the camp. Otherwise the original garrison fights the ordered units.
        areas.append(dict(area, mName=scn._z('Base'), mID=2))
        x, y = CAMP
        area.update(left=x - 3, top=y - 3, right=x + 3, bottom=y + 3)
    group = dict(scn.OBJECT_DEFAULT, mName=scn._z('Group'), mClass=31, mMinCount=4, mMaxCount=4,
                 mInAreaCheck=1, mArea=2, mOwner=JOINER + 1 if case == 'migration' else HOST)
    groups = [group]
    if case == 'migration':
        groups.extend([
            dict(scn.OBJECT_DEFAULT, mName=scn._z('Camp occupants'), mOwner=JOINER,
                 mMinCount=1, mMaxCount=100000, mInAreaCheck=1, mArea=3),
            dict(scn.OBJECT_DEFAULT, mName=scn._z('Air force'), mOwner=JOINER + 1,
                 mMinCount=1, mMaxCount=100000),
        ])
    triggers, effects = script(case)
    with path.open('xb') as out:  # a stage may contain hard links into the user's install
        out.write(scn.write_script(h, chunks, triggers, effects, groups, areas, no_media=True))
    return path


def stage_voice(host, joiner):
    """Create seven seconds of silence only after the joiner's copy has been made."""
    rel = 'Data/Sounds/' + VOICE
    if (joiner / rel).exists():
        raise RuntimeError(f'the joiner already has {VOICE}')
    with (host / rel).open('xb') as out, wave.open(out, 'wb') as sound:
        sound.setparams((1, 2, 16000, 0, 'NONE', 'not compressed'))
        sound.writeframes(bytes(7 * 16000 * 2))


def check_wait(ends, case):
    """Both ends must enter and finish the cinematic. Also detect a host reporting zero for the test recording."""
    for g in ends:
        g.wait(lambda s: s['telemetry'].get('cinematic') == 1, 'the dialogue cinematic', 120)
    finished = {}
    for g in ends:
        state = g.wait(lambda s: s['telemetry'].get('cinematic') == 0, 'the end of the dialogue cinematic', 90)
        ms = state['telemetry']['game_ms']
        if ms < {'voice': 18000, 'resume': 72000}.get(case, 15000):
            raise RuntimeError(f'[{g.label}] {case} cinematic ended early at {ms} ms')
        g.note(f'DIALOGUE {case} cinematic ended by {ms} ms')
        finished[g.label] = ms
    return finished
