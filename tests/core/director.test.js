import {assert, test} from './harness.js';
import {readText} from './env.js';
import {Director, soundFor} from '../../core/director.js';

const SOUND_NAMES = ['meow', 'meowLong', 'meowDouble', 'meowSad', 'mrrp', 'purr'];
const MOVES = JSON.parse(readText(import.meta.url, '../../skins/polite/moves.json'));
const T0 = 1_800_000_000_000;
const DOZE = 20000;

const state = (sessions, badge = null, mood = 'calm', extra = {}) =>
    ({sessions: sessions.map(name => ({state: name})), badge, mood, sick: false, ...extra});
const CALM = state([]);
const WORKING = state(['busy']);
const WAITING = state(['permission'], {count: 1, tone: 'urgent'}, 'waiting');
const FINISHED = state(['done'], {count: 1, tone: 'info'}, 'happy');
const FAILED = state(['failed'], {count: 1, tone: 'urgent'}, 'error');

function newDirector(settings = {}, seed = 7) {
    return new Director({settings: {life: 'lively', dozeMs: DOZE, ...settings}, seed});
}

function advance(director, until) {
    const commands = [...director.drain()];
    for (let guard = 0; guard < 20000; guard++) {
        const next = director.nextDeadline();
        if (next === null || next > until)
            break;
        director.tick(next);
        commands.push(...director.drain());
    }
    director.tick(until);
    commands.push(...director.drain());
    return commands;
}

const poses = commands => commands.filter(command => command.type === 'pose').map(command => command.name);
const plays = commands => commands.filter(command => command.type === 'play').map(command => command.name);
const stops = commands => commands.filter(command => command.type === 'stop').map(command => command.name);
const count = (list, name) => list.filter(item => item === name).length;

test('with no session at work, the cat sleeps', () => {
    const director = newDirector();
    director.view(CALM, T0);
    const commands = director.drain();
    assert.deepEqual(poses(commands), ['loaf']);
    assert.equal(commands[0].seconds, 0, 'at start, it is already lying down');
    assert.equal(director.attitude, 'sleep');
});

test('the same state repeated gives no new command', () => {
    const director = newDirector();
    director.view(CALM, T0);
    director.drain();
    director.view(CALM, T0 + 10);
    director.view(state([]), T0 + 20);
    assert.deepEqual(director.drain(), []);
});

test('a session at work wakes it up: it sits and stretches', () => {
    const director = newDirector();
    director.view(CALM, T0);
    director.drain();
    director.view(WORKING, T0 + 5000);
    const commands = advance(director, T0 + 6000);
    assert.deepEqual(poses(commands), ['sit']);
    assert.ok(plays(commands).includes('stretch'), plays(commands).join());
    assert.equal(director.attitude, 'watch');
});

test('it waits for the calm to last before lying down again', () => {
    const director = newDirector();
    director.view(WORKING, T0);
    director.drain();
    director.view(CALM, T0 + 1000);
    assert.deepEqual(poses(advance(director, T0 + 1000 + DOZE - 1)), [], 'not yet');
    const commands = advance(director, T0 + 1000 + DOZE + 500);
    assert.deepEqual(poses(commands), ['loaf']);
    assert.ok(plays(commands).includes('plop'));
});

test('if work resumes before that, it stays seated', () => {
    const director = newDirector();
    director.view(WORKING, T0);
    director.view(CALM, T0 + 1000);
    director.view(WORKING, T0 + 5000);
    assert.deepEqual(poses(advance(director, T0 + 3 * DOZE)).filter(pose => pose === 'loaf'), []);
});

test('a session waiting for the user: it stands alert', () => {
    const director = newDirector();
    director.view(WAITING, T0);
    assert.deepEqual(poses(director.drain()), ['alert']);
    assert.equal(director.attitude, 'waiting');
});

test('a request bubble: paw raised, it calls, then calls again from time to time', () => {
    const director = newDirector();
    director.view(WAITING, T0);
    director.drain();
    director.bubble({id: 1, kind: 'permission', mood: 'waiting'}, T0 + 100);
    const first = advance(director, T0 + 1500);
    assert.deepEqual(poses(first), ['wave']);
    assert.ok(plays(first).includes('waving') && plays(first).includes('talk'), plays(first).join());
    const next = advance(director, T0 + 3000);
    assert.ok(stops(next).includes('waving'), 'it lowers its paw between two calls');
    const later = advance(director, T0 + 12000);
    assert.ok(plays(later).includes('waving'), 'it calls again');

    director.bubbleGone(1, T0 + 12500);
    const after = director.drain();
    assert.deepEqual(poses(after), ['alert'], 'once the bubble is gone, it stays alert');
    assert.equal(count(plays(advance(director, T0 + 60000)), 'waving'), 0, 'no more calls without a bubble');
});

test('closing a bubble other than the one shown is ignored', () => {
    const director = newDirector();
    director.view(WAITING, T0);
    director.bubble({id: 4, kind: 'permission', mood: 'waiting'}, T0);
    director.drain();
    director.bubbleGone(3, T0 + 100);
    assert.deepEqual(director.drain(), []);
    assert.equal(director.attitude, 'call');
});

test('it insists, then shouts', () => {
    const director = newDirector();
    director.view(WAITING, T0);
    director.bubble({id: 1, kind: 'permission', mood: 'insisting'}, T0);
    const insist = advance(director, T0 + 1000);
    assert.deepEqual(poses(insist), ['alert', 'wave']);
    assert.ok(plays(insist).includes('hop'));
    director.bubble({id: 2, kind: 'permission', mood: 'shouting'}, T0 + 2000);
    const scream = advance(director, T0 + 6000);
    assert.deepEqual(poses(scream), ['scream']);
    assert.ok(count(plays(scream), 'shake') >= 2, 'it shakes several times');
});

test('good news: it jumps for joy, then sits back down to tell it', () => {
    const director = newDirector();
    director.view(FINISHED, T0);
    director.drain();
    director.bubble({id: 1, kind: 'done', mood: 'happy'}, T0);
    const commands = advance(director, T0 + 3000);
    assert.deepEqual(poses(commands), ['happy', 'sit']);
    assert.ok(plays(commands).includes('hop') && plays(commands).includes('talk'));
    director.bubbleGone(1, T0 + 9000);
    assert.deepEqual(poses(director.drain()), [], 'already seated');
    assert.equal(director.attitude, 'pleased');
});

test('a failed session: it is sad', () => {
    const director = newDirector();
    director.view(FAILED, T0);
    director.bubble({id: 1, kind: 'failed', mood: 'error'}, T0 + 10);
    const commands = advance(director, T0 + 1000);
    assert.deepEqual(poses(commands), ['sad']);
    assert.ok(plays(commands).includes('droop'));
});

test('when sick, it sways sadly from time to time and does nothing else', () => {
    const director = newDirector();
    director.view({...CALM, sick: true}, T0);
    const commands = advance(director, T0 + 120000);
    assert.deepEqual(poses(commands), ['sad']);
    assert.deepEqual([...new Set(plays(commands))], ['sway']);
    const sways = count(plays(commands), 'sway');
    assert.ok(sways >= 5 && sways <= 14, `sways in two minutes: ${sways}`);
    assert.deepEqual(stops(commands), [], 'a sway ends on its own, nothing loops');
    assert.ok(!MOVES.animations.sway.loop, 'played from time to time, "sway" must not be a loop');
    director.view(WORKING, T0 + 121000);
    assert.equal(count(plays(advance(director, T0 + 240000)), 'sway'), 0, 'once healed, it no longer sways');
});

test('sick with life "frozen": the sad pose, without a single move', () => {
    const director = newDirector({life: 'frozen'});
    director.view({...CALM, sick: true}, T0);
    const commands = advance(director, T0 + 120000);
    assert.deepEqual(poses(commands), ['sad']);
    assert.deepEqual(plays(commands), []);
    assert.equal(director.nextDeadline(), null);
});

test('awake and idle, it blinks and swishes its tail', () => {
    const director = newDirector();
    director.view(WORKING, T0);
    const commands = advance(director, T0 + 60000);
    assert.deepEqual(poses(commands), ['sit']);
    assert.ok(count(plays(commands), 'blink') >= 6, `blinks: ${count(plays(commands), 'blink')}`);
    assert.ok(count(plays(commands), 'tailSwish') >= 2, plays(commands).join());
    assert.equal(count(plays(commands), 'snooze'), 0);
});

test('asleep, it breathes and does not blink', () => {
    const director = newDirector();
    director.view(CALM, T0);
    const commands = advance(director, T0 + 60000);
    assert.ok(count(plays(commands), 'snooze') >= 4, plays(commands).join());
    assert.equal(count(plays(commands), 'blink'), 0);
});

test('life "frozen": when idle nothing moves and nothing is scheduled', () => {
    const director = newDirector({life: 'frozen'});
    director.view(WORKING, T0);
    director.drain();
    assert.equal(director.nextDeadline(), null);
    assert.deepEqual(advance(director, T0 + 600000), []);
    director.bubble({id: 1, kind: 'permission', mood: 'waiting'}, T0 + 600001);
    assert.ok(plays(director.drain()).includes('waving'), 'the useful signals remain');
});

test('life "calm": the same moves, much less often', () => {
    const lively = newDirector({life: 'lively'});
    const quiet = newDirector({life: 'calm'});
    lively.view(WORKING, T0);
    quiet.view(WORKING, T0);
    const many = count(plays(advance(lively, T0 + 600000)), 'blink');
    const few = count(plays(advance(quiet, T0 + 600000)), 'blink');
    assert.ok(few > 5 && few * 2 <= many, `${few} versus ${many}`);
});

test('an unknown life setting means "lively"', () => {
    const director = newDirector({life: 'turbo'});
    director.view(WORKING, T0);
    assert.ok(count(plays(advance(director, T0 + 60000)), 'blink') >= 6);
});

test('configure changes the life setting live', () => {
    const director = newDirector();
    director.view(WORKING, T0);
    advance(director, T0 + 10000);
    director.configure({life: 'frozen', dozeMs: DOZE}, T0 + 10000);
    assert.deepEqual(plays(advance(director, T0 + 300000)), []);
    director.configure({life: 'lively', dozeMs: DOZE}, T0 + 300000);
    assert.ok(plays(advance(director, T0 + 330000)).includes('blink'));
});

test('a pet: it purrs, then goes back to its place', () => {
    const director = newDirector();
    director.view(WORKING, T0);
    director.drain();
    director.gesture('pet', T0 + 1000);
    const start = director.drain();
    assert.deepEqual(poses(start), ['happy']);
    assert.deepEqual(plays(start), ['purr']);
    director.gesture('pet', T0 + 1800);
    assert.deepEqual(director.drain(), [], 'the petting goes on');
    const end = advance(director, T0 + 4000);
    assert.ok(stops(end).includes('purr'));
    assert.deepEqual(poses(end), ['sit']);
});

test('petted while asleep, it purrs without getting up', () => {
    const director = newDirector();
    director.view(CALM, T0);
    director.drain();
    director.gesture('pet', T0 + 1000);
    const commands = director.drain();
    assert.deepEqual(poses(commands), []);
    assert.deepEqual(plays(commands), ['purr']);
});

test('hovered, it tilts its head, asleep, it twitches an ear', () => {
    const awake = newDirector({life: 'frozen'});
    awake.view(WORKING, T0);
    awake.drain();
    awake.gesture('hover', T0 + 1000);
    assert.deepEqual(plays(awake.drain()), ['headTilt']);
    awake.gesture('hover', T0 + 2000);
    assert.deepEqual(awake.drain(), [], 'not twice in a row');
    awake.gesture('hover', T0 + 9000);
    assert.deepEqual(plays(awake.drain()), ['headTilt']);

    const asleep = newDirector({life: 'frozen'});
    asleep.view(CALM, T0);
    asleep.drain();
    asleep.gesture('hover', T0 + 1000);
    assert.match(plays(asleep.drain()).join(), /^earTwitch/);
});

test('the bubble that closely follows the failure does not replay the droop', () => {
    const director = newDirector({life: 'frozen'});
    director.view(WORKING, T0);
    director.view(FAILED, T0 + 5000);
    const before = advance(director, T0 + 5600);
    director.bubble({id: 1, kind: 'failed', mood: 'error'}, T0 + 5700);
    const after = advance(director, T0 + 8000);
    assert.deepEqual(poses([...before, ...after]), ['sit', 'sad']);
    assert.equal(count(plays([...before, ...after]), 'droop'), 1, plays([...before, ...after]).join());
});

test('a second bubble with the same mood is said again', () => {
    const director = newDirector({life: 'frozen'});
    director.view(WAITING, T0);
    director.bubble({id: 1, kind: 'permission', mood: 'waiting'}, T0);
    const first = advance(director, T0 + 1000);
    director.bubble({id: 2, kind: 'question', mood: 'waiting'}, T0 + 10000);
    const second = advance(director, T0 + 11000);
    assert.equal(count(plays(first), 'talk'), 1);
    assert.equal(count(plays(second), 'talk'), 1, 'it says it again');
    assert.deepEqual(poses(second), [], 'without changing pose');
});

test('petted while asleep, it does not lie down again, it never moved', () => {
    const director = newDirector({life: 'frozen'});
    director.view(CALM, T0);
    director.drain();
    director.gesture('pet', T0 + 1000);
    const commands = advance(director, T0 + 5000);
    assert.equal(director.attitude, 'sleep');
    assert.deepEqual(poses(commands), []);
    assert.deepEqual(plays(commands), ['purr']);
    assert.deepEqual(stops(commands), ['purr']);
});

test('while petted, it does not lie down, the wait resumes when the hand leaves', () => {
    const director = newDirector({life: 'frozen', dozeMs: 1000});
    director.view(WORKING, T0);
    director.view(CALM, T0 + 100);
    director.gesture('pet', T0 + 200);
    const petted = advance(director, T0 + 1699);
    assert.deepEqual(poses(petted), ['sit', 'happy'], 'the delay has passed, but the hand is still there');
    const released = advance(director, T0 + 2699);
    assert.deepEqual(poses(released), ['sit'], 'once the hand is gone, it sits back down and waits again');
    const asleep = advance(director, T0 + 2700);
    assert.deepEqual(poses(asleep), ['loaf']);
    assert.ok(plays(asleep).includes('plop'), plays(asleep).join());
});

function firstIdle(name, wanted) {
    const director = newDirector();
    director.view(wanted, T0);
    director.drain();
    for (let guard = 0; guard < 20000; guard++) {
        const next = director.nextDeadline();
        director.tick(next);
        if (plays(director.drain()).some(play => play.startsWith(name)))
            return next;
    }
    throw new Error(`never any ${name}`);
}

test('hovered just before tilting its head on its own, it tilts it only once', () => {
    const due = firstIdle('headTilt', WORKING);
    const director = newDirector();
    director.view(WORKING, T0);
    advance(director, due - 300);
    director.gesture('hover', due - 200);
    assert.deepEqual(plays(director.drain()), ['headTilt']);
    assert.equal(count(plays(advance(director, due + 4000)), 'headTilt'), 0, 'the planned move is postponed');
});

test('hovered just after tilting its head on its own, it does not do it again', () => {
    const due = firstIdle('headTilt', WORKING);
    const director = newDirector();
    director.view(WORKING, T0);
    assert.equal(count(plays(advance(director, due)), 'headTilt'), 1);
    director.gesture('hover', due + 400);
    assert.deepEqual(director.drain(), []);
});

test('asleep and hovered just before twitching an ear on its own, it twitches it only once', () => {
    const due = firstIdle('earTwitch', CALM);
    const director = newDirector();
    director.view(CALM, T0);
    advance(director, due - 300);
    director.gesture('hover', due - 200);
    assert.match(plays(director.drain()).join(), /^earTwitchL?$/);
    assert.equal(plays(advance(director, due + 4000)).filter(play => play.startsWith('earTwitch')).length, 0);
});

test('it stops talking when changing attitude', () => {
    const director = newDirector({life: 'frozen'});
    director.view(WAITING, T0);
    director.bubble({id: 1, kind: 'permission', mood: 'waiting'}, T0 + 100);
    advance(director, T0 + 400);
    director.bubble({id: 2, kind: 'permission', mood: 'shouting'}, T0 + 500);
    const commands = director.drain();
    assert.ok(stops(commands).includes('talk'), JSON.stringify(commands));
    const names = commands.map(command => `${command.type} ${command.name}`);
    assert.ok(names.indexOf('stop talk') < names.indexOf('pose scream'), 'it stops talking before changing pose');
});

test('without having talked, there is nothing to silence', () => {
    const director = newDirector({life: 'frozen'});
    director.view(WORKING, T0);
    director.view(WAITING, T0 + 1000);
    director.view(FINISHED, T0 + 2000);
    assert.deepEqual(stops(advance(director, T0 + 3000)), []);
});

test('safe mode: immediate poses, no moves, no needless wakeups', () => {
    const director = new Director({settings: {life: 'lively', dozeMs: DOZE}, seed: 7, safe: true});
    director.view(CALM, T0);
    director.view(WORKING, T0 + 1000);
    const commands = advance(director, T0 + 60000);
    assert.equal(director.nextDeadline(), null, 'awake and idle, nothing is scheduled');
    director.bubble({id: 1, kind: 'permission', mood: 'waiting'}, T0 + 60000);
    commands.push(...advance(director, T0 + 90000));
    director.bubble({id: 2, kind: 'done', mood: 'happy'}, T0 + 90000);
    commands.push(...advance(director, T0 + 95000));
    director.bubbleGone(2, T0 + 95000);
    director.gesture('pet', T0 + 96000);
    commands.push(...advance(director, T0 + 98000));
    director.gesture('hover', T0 + 99000);
    director.view({...CALM, sick: true}, T0 + 100000);
    commands.push(...advance(director, T0 + 200000));
    assert.deepEqual(commands.filter(command => command.type !== 'pose'), []);
    assert.deepEqual(poses(commands), ['loaf', 'sit', 'wave', 'happy', 'sit', 'happy', 'sit', 'sad']);
    assert.ok(commands.every(command => command.seconds === 0), 'without transitions');
});

test('configure updates the wait before lying down again: shorter', () => {
    const director = newDirector({life: 'frozen'});
    director.view(WORKING, T0);
    director.view(CALM, T0 + 1000);
    director.configure({life: 'frozen', dozeMs: 5000}, T0 + 2000);
    assert.equal(director.nextDeadline(), T0 + 6000);
    assert.deepEqual(poses(advance(director, T0 + 5999)), ['sit']);
    assert.deepEqual(poses(advance(director, T0 + 6000)), ['loaf']);
});

test('configure updates the wait before lying down again: already over, it lies down', () => {
    const director = newDirector({life: 'frozen'});
    director.view(WORKING, T0);
    director.view(CALM, T0 + 1000);
    director.drain();
    director.configure({life: 'frozen', dozeMs: 500}, T0 + 4000);
    assert.deepEqual(poses(director.drain()), ['loaf']);
});

test('configure updates the wait before lying down again: longer', () => {
    const director = newDirector({life: 'frozen'});
    director.view(WORKING, T0);
    director.view(CALM, T0 + 1000);
    director.configure({life: 'frozen', dozeMs: 60000}, T0 + 2000);
    assert.deepEqual(poses(advance(director, T0 + 60999)), ['sit']);
    assert.deepEqual(poses(advance(director, T0 + 61000)), ['loaf']);
});

test('configure before the first state decides nothing', () => {
    const director = newDirector();
    director.configure({life: 'calm', dozeMs: DOZE}, T0);
    assert.deepEqual(director.drain(), []);
    assert.equal(director.attitude, null);
});

test('after a long absence, late moves do not all start at once', () => {
    const director = newDirector();
    director.view(WORKING, T0);
    director.drain();
    director.tick(T0 + 3600000);
    assert.deepEqual(plays(director.drain()), []);
    assert.ok(director.nextDeadline() > T0 + 3600000);
    const resumed = plays(advance(director, T0 + 3660000));
    assert.ok(count(resumed, 'blink') >= 6, 'life then goes on as usual');
    assert.ok(count(resumed, 'tailSwish') <= 8 && count(resumed, 'headTilt') <= 2, resumed.join());
});

test('a barely late wakeup still plays its move', () => {
    const director = newDirector();
    director.view(WORKING, T0);
    director.drain();
    const next = director.nextDeadline();
    director.tick(next + 250);
    assert.equal(plays(director.drain()).length, 1);
});

test('an animation that does not loop starts from rest and returns to it', () => {
    for (const [name, animation] of Object.entries(MOVES.animations)) {
        if (animation.loop)
            continue;
        for (const [part, tracks] of Object.entries(animation.tracks)) {
            for (const [key, track] of Object.entries(tracks)) {
                if (!track || !Array.isArray(track.wave))
                    continue;
                const [, phase = 0, cycles = 1] = track.wave;
                assert.equal(phase, 0, `${name}: wave out of phase on ${part}.${key}`);
                assert.ok(Number.isInteger(cycles), `${name}: ${cycles} cycles on ${part}.${key}`);
            }
        }
    }
});

test('an unknown gesture is ignored', () => {
    const director = newDirector();
    director.view(WORKING, T0);
    director.drain();
    director.gesture('dance', T0 + 10);
    assert.deepEqual(director.drain(), []);
});

test('the same seed gives the same life', () => {
    const run = seed => {
        const director = newDirector({}, seed);
        director.view(WORKING, T0);
        return JSON.stringify(advance(director, T0 + 120000));
    };
    assert.equal(run(3), run(3));
    assert.ok(run(3) !== run(4));
});

test('whatever happens, every command names a pose or an animation of the cat', () => {
    const states = [CALM, WORKING, WAITING, FINISHED, FAILED, {...CALM, sick: true}, state(['busy', 'done', 'question'])];
    const moods = ['waiting', 'insisting', 'shouting', 'error', 'happy', 'party', 'calm', 'quota', 'context', 'sick', 'unknown'];
    for (let seed = 1; seed <= 40; seed++) {
        let random = seed * 2654435761 % 4294967296;
        const roll = () => (random = (Math.imul(random, 1664525) + 1013904223) >>> 0) / 4294967296;
        const pick = list => list[Math.floor(roll() * list.length)];
        const safe = seed % 5 === 0;
        const director = new Director({settings: {life: pick(['lively', 'calm', 'frozen']), dozeMs: DOZE}, seed, safe});
        let at = T0;
        let bubbleId = 0;
        let lastPose = null;
        const looping = new Set();
        let purring = false;
        for (let step = 0; step < 150; step++) {
            const commands = advance(director, at += Math.floor(roll() * (roll() < 0.2 ? 120000 : 4000)) + 1);
            const choice = roll();
            if (choice < 0.35)
                director.view(pick(states), at);
            else if (choice < 0.55)
                director.bubble({id: ++bubbleId, kind: 'x', mood: pick(moods)}, at);
            else if (choice < 0.7)
                director.bubbleGone(roll() < 0.8 ? bubbleId : bubbleId - 1, at);
            else if (choice < 0.9)
                director.gesture(pick(['pet', 'hover', 'leave', 'other']), at);
            else
                director.configure({life: pick(['lively', 'calm', 'frozen']), dozeMs: DOZE}, at);
            commands.push(...director.drain());
            assert.ok(commands.length < 400, `too many commands at once: ${commands.length} (seed ${seed})`);
            for (const command of commands) {
                if (command.type === 'pose') {
                    assert.ok(MOVES.poses[command.name], `unknown pose: ${command.name}`);
                    assert.ok(command.name !== lastPose, `pose "${command.name}" requested twice in a row (seed ${seed})`);
                    assert.ok(command.seconds >= 0 && command.seconds < 2 && typeof command.ease === 'string');
                    lastPose = command.name;
                } else if (command.type === 'play' || command.type === 'stop') {
                    assert.ok(MOVES.animations[command.name], `unknown animation: ${command.name}`);
                    assert.ok(!safe, `move in safe mode: ${command.name} (seed ${seed})`);
                    if (command.type === 'stop')
                        looping.delete(command.name);
                    else if (MOVES.animations[command.name].loop)
                        looping.add(command.name);
                    assert.ok(looping.size <= 1, `loops at the same time: ${[...looping].join()} (seed ${seed})`);
                } else if (command.type === 'sound' || command.type === 'hush') {
                    assert.ok(!safe, `sound in safe mode (seed ${seed})`);
                    if (command.type === 'sound') {
                        assert.ok(SOUND_NAMES.includes(command.name), `unknown sound: ${command.name}`);
                        if (command.name === 'purr') {
                            assert.ok(!purring, `purr restarted without having been hushed (seed ${seed})`);
                            purring = true;
                        }
                    } else {
                        assert.ok(purring, `hush requested without a purr (seed ${seed})`);
                        purring = false;
                    }
                } else {
                    assert.ok(false, `unknown command: ${JSON.stringify(command)}`);
                }
            }
            const next = director.nextDeadline();
            assert.ok(next === null || next > at, `deadline in the past (seed ${seed})`);
        }
    }
});

const sounds = commands => commands.filter(command => command.type === 'sound').map(command => command.name);
const hushes = commands => commands.filter(command => command.type === 'hush').length;

test('a permission makes it meow', () => {
    const director = newDirector();
    director.view(WAITING, T0);
    director.drain();
    director.bubble({id: 1, kind: 'permission', mood: 'waiting'}, T0);
    assert.deepEqual(sounds(director.drain()), ['meow']);
});

test('the reminder insists, then shouts', () => {
    const director = newDirector();
    director.view(WAITING, T0);
    director.drain();
    director.bubble({id: 1, kind: 'question', mood: 'insisting'}, T0);
    assert.deepEqual(sounds(director.drain()), ['meowLong']);
    director.bubble({id: 2, kind: 'permission', mood: 'shouting'}, T0 + 6000);
    assert.deepEqual(sounds(director.drain()), ['meowDouble']);
});

test('an error makes a sad meow', () => {
    const director = newDirector();
    director.view(FAILED, T0);
    director.drain();
    director.bubble({id: 1, kind: 'failed', mood: 'error'}, T0);
    assert.deepEqual(sounds(director.drain()), ['meowSad']);
});

test('an end of turn makes a mrrp', () => {
    for (const kind of ['done', 'doneMany', 'test']) {
        const director = newDirector();
        director.view(FINISHED, T0);
        director.drain();
        director.bubble({id: 1, kind, mood: 'happy'}, T0);
        assert.deepEqual(sounds(director.drain()), ['mrrp'], kind);
    }
});

test('the other bubbles stay silent', () => {
    for (const kind of ['cleared', 'welcomeBack', 'quotaBack', 'playEnd', 'pet', 'quota5h', 'context']) {
        const director = newDirector();
        director.view(WORKING, T0);
        director.drain();
        director.bubble({id: 1, kind, mood: 'happy'}, T0);
        assert.deepEqual(sounds(director.drain()), [], kind);
        assert.equal(soundFor({kind, mood: 'happy'}), null, kind);
    }
});

test('two meows within 5 s make only one', () => {
    const director = newDirector();
    director.view(WAITING, T0);
    director.drain();
    director.bubble({id: 1, kind: 'permission', mood: 'waiting'}, T0);
    director.bubble({id: 2, kind: 'permission', mood: 'waiting'}, T0 + 4000);
    assert.deepEqual(sounds(director.drain()), ['meow']);
    director.bubble({id: 3, kind: 'permission', mood: 'waiting'}, T0 + 9100);
    assert.deepEqual(sounds(director.drain()), ['meow']);
});

test('in safe mode, no sound', () => {
    const director = new Director({settings: {life: 'lively', dozeMs: DOZE}, seed: 7, safe: true});
    director.view(WAITING, T0);
    director.bubble({id: 1, kind: 'permission', mood: 'waiting'}, T0);
    director.gesture('pet', T0 + 100);
    const commands = advance(director, T0 + 5000);
    assert.deepEqual(sounds(commands), []);
    assert.equal(hushes(commands), 0);
});

test('petting purrs, then goes quiet', () => {
    const director = newDirector();
    director.view(WORKING, T0);
    director.drain();
    director.gesture('pet', T0 + 1000);
    director.gesture('pet', T0 + 1400);
    director.gesture('pet', T0 + 1800);
    assert.deepEqual(sounds(director.drain()), ['purr']);
    const end = advance(director, T0 + 5000);
    assert.deepEqual(sounds(end), []);
    assert.equal(hushes(end), 1);
});

test('asleep and petted: a single purr, and it goes quiet when the hand leaves', () => {
    const director = newDirector();
    director.view(CALM, T0);
    director.drain();
    director.gesture('pet', T0 + 1000);
    assert.deepEqual(sounds(director.drain()), ['purr']);
    assert.equal(hushes(advance(director, T0 + 5000)), 1);
});

test('a bubble during petting meows without restarting the purr', () => {
    const director = newDirector();
    director.view(WORKING, T0);
    director.drain();
    director.gesture('pet', T0 + 1000);
    director.bubble({id: 1, kind: 'permission', mood: 'waiting'}, T0 + 1200);
    assert.deepEqual(sounds(director.drain()), ['purr', 'meow']);
});

test('a "mrrp" does not prevent the meow of a session waiting right after', () => {
    const director = newDirector();
    director.view(FINISHED, T0);
    director.drain();
    director.bubble({id: 1, kind: 'done', mood: 'happy'}, T0);
    director.bubble({id: 2, kind: 'permission', mood: 'waiting'}, T0 + 2000);
    assert.deepEqual(sounds(director.drain()), ['mrrp', 'meow']);
    director.bubble({id: 3, kind: 'doneMany', mood: 'happy'}, T0 + 3000);
    assert.deepEqual(sounds(director.drain()), [], 'two "mrrp" within 5 s make only one');
});

test('carried: dangling, no idle life, no game', () => {
    const director = newDirector();
    director.view(WORKING, T0);
    director.drain();
    director.carry(true, T0 + 1000);
    const start = director.drain();
    assert.deepEqual(poses(start), ['held']);
    assert.ok(plays(start).includes('dangle'), JSON.stringify(start));
    assert.equal(director.attitude, 'held');
    director.gesture('pet', T0 + 1500);
    director.play(true, T0 + 1600, {x: 100, min: 0, max: 500, scale: 0.5});
    const during = advance(director, T0 + 60000);
    assert.deepEqual(poses(during), [], 'it keeps dangling');
    assert.deepEqual(plays(during), [], 'no idle life, no purr, no game');
    assert.ok(!during.some(command => command.type === 'playing' || command.type === 'sound'), JSON.stringify(during));
});

test('dropped: it crouches, then sits', () => {
    const director = newDirector();
    director.view(WORKING, T0);
    director.drain();
    director.carry(true, T0 + 1000);
    director.drain();
    director.carry(false, T0 + 5000);
    const landing = director.drain();
    assert.ok(stops(landing).includes('dangle'), JSON.stringify(landing));
    assert.deepEqual(poses(landing), ['crouch']);
    const after = advance(director, T0 + 5400);
    assert.deepEqual(poses(after), ['sit']);
    assert.equal(director.attitude, 'watch');
});

test('being carried while asleep wakes it up', () => {
    const director = newDirector();
    director.view(CALM, T0);
    advance(director, T0 + DOZE + 5000);
    assert.equal(director.attitude, 'sleep');
    director.carry(true, T0 + DOZE + 6000);
    director.carry(false, T0 + DOZE + 8000);
    advance(director, T0 + DOZE + 9000);
    assert.equal(director.attitude, 'watch', 'it does not lie down again right away');
});
