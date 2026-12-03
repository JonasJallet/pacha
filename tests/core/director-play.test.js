import {assert, test} from './harness.js';
import {readText} from './env.js';
import {Director} from '../../core/director.js';

const MOVES = JSON.parse(readText(import.meta.url, '../../skins/polite/moves.json'));
const T0 = 1_800_000_000_000;
const WORKING = {sessions: [{state: 'busy'}], badge: null, mood: 'calm', sick: false};
const CALM = {sessions: [], badge: null, mood: 'calm', sick: false};
const FINISHED = {sessions: [{state: 'done'}], badge: {count: 1, tone: 'info'}, mood: 'happy', sick: false};
const FIELD = {x: 1000, min: 100, max: 1200, scale: 0.5};

function newDirector(settings = {}) {
    return new Director({settings: {life: 'frozen', dozeMs: 20000, playIdleStopMs: 30000, playMaxMs: 120000, ...settings}, seed: 3});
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

const of = (commands, type) => commands.filter(command => command.type === type);
const names = (commands, type) => of(commands, type).map(command => command.name);
const count = (list, name) => list.filter(item => item === name).length;

function started(settings) {
    const director = newDirector(settings);
    director.view(WORKING, T0);
    director.drain();
    director.play(true, T0 + 1000, FIELD);
    return director;
}

test('the game starts: the cat stands up and waits for the dot', () => {
    const director = started();
    const commands = director.drain();
    assert.equal(commands[0].type, 'playing', 'it first tells the view that the game starts');
    assert.deepEqual(names(commands, 'pose'), ['stand']);
    assert.equal(director.attitude, 'play');
    assert.deepEqual(of(commands, 'move'), [], 'without a red dot, it does not move');
});

test('the dot is far to the left: it runs toward it, facing left', () => {
    const director = started();
    director.drain();
    director.pointer(400, 0, T0 + 2000);
    const commands = director.drain();
    assert.deepEqual(of(commands, 'face').map(command => command.right), [false]);
    assert.ok(names(commands, 'play').includes('run'), names(commands, 'play').join());
    const [move] = of(commands, 'move');
    assert.ok(move.x > 400 && move.x < 470, `it stops within paw reach: ${move.x}`);
    assert.ok(move.seconds > 1 && move.seconds < 4, `duration ${move.seconds}`);
});

test('the dot is to the right: it turns around', () => {
    const director = started();
    director.drain();
    director.pointer(1150, 0, T0 + 2000);
    const commands = director.drain();
    assert.deepEqual(of(commands, 'face').map(command => command.right), [true]);
    const [move] = of(commands, 'move');
    assert.ok(move.x < 1150 && move.x > 1080, `${move.x}`);
});

test('the dot is very close: it walks instead of running', () => {
    const director = started();
    director.drain();
    director.pointer(900, 0, T0 + 2000);
    const commands = director.drain();
    assert.ok(names(commands, 'play').includes('walk') && !names(commands, 'play').includes('run'));
});

test('once within reach, it crouches, wiggles, pounces, and counts a catch', () => {
    const director = started();
    director.drain();
    director.pointer(700, 0, T0 + 2000);
    const commands = advance(director, T0 + 9000);
    const poses = names(commands, 'pose');
    assert.ok(poses.includes('crouch'), poses.join());
    assert.ok(names(commands, 'play').includes('wiggle') && names(commands, 'play').includes('pounce'));
    assert.ok(names(commands, 'stop').includes('run') || names(commands, 'stop').includes('walk'), 'it stops running before crouching');
    const leaps = of(commands, 'leap');
    assert.ok(leaps.length === 1 && Math.abs(leaps[0].x - 700) < 12 && leaps[0].y === 0, `the pounce ends on the dot: ${JSON.stringify(leaps)}`);
    assert.equal(director.catches, 1);
});

test('the dot moves during the run: it changes course without going back to its starting point', () => {
    const director = started();
    director.drain();
    director.pointer(300, 0, T0 + 2000);
    director.drain();
    director.pointer(1100, 0, T0 + 2500);
    const commands = director.drain();
    assert.deepEqual(of(commands, 'face').map(command => command.right), [true]);
    const [move] = of(commands, 'move');
    assert.ok(move.x > 1000 && move.seconds < 1, `${JSON.stringify(move)}`);
});

test('the dot never takes the cat out of its field', () => {
    const director = started();
    director.drain();
    director.pointer(-500, 0, T0 + 2000);
    assert.ok(of(director.drain(), 'move')[0].x >= FIELD.min);
    director.pointer(99999, 0, T0 + 2100);
    assert.ok(of(director.drain(), 'move')[0].x <= FIELD.max);
});

test('end of game requested: it sits where it is and reports its score', () => {
    const director = started();
    director.drain();
    director.pointer(700, 0, T0 + 2000);
    advance(director, T0 + 9000);
    director.play(false, T0 + 9500);
    const commands = director.drain();
    const [played] = of(commands, 'played');
    assert.equal(played.catches, 1);
    assert.ok(Math.abs(played.x - 700) < 12, `${played.x}`);
    assert.ok(names(commands, 'pose').includes('sit'));
    assert.deepEqual(of(commands, 'face').map(command => command.right), [false], 'it faces the screen again');
    assert.equal(director.attitude, 'watch');
});

test('when the dot does not move, the game stops on its own', () => {
    const director = started({playIdleStopMs: 5000});
    director.drain();
    director.pointer(900, 0, T0 + 2000);
    const commands = advance(director, T0 + 20000);
    assert.equal(of(commands, 'played').length, 1);
    assert.equal(director.attitude, 'watch');
});

test('the game never lasts longer than its maximum duration', () => {
    const director = started({playMaxMs: 8000, playIdleStopMs: 60000});
    director.drain();
    let commands = [];
    for (let step = 0; step < 40; step++) {
        director.pointer(step % 2 ? 300 : 1100, 0, T0 + 1500 + step * 500);
        commands.push(...advance(director, T0 + 1500 + step * 500 + 400));
    }
    assert.equal(of(commands, 'played').length, 1);
});

test('a bubble stops the game: what it has to say comes first', () => {
    const director = started();
    director.drain();
    director.pointer(300, 0, T0 + 2000);
    director.drain();
    director.bubble({id: 1, kind: 'permission', mood: 'waiting'}, T0 + 2500);
    const commands = director.drain();
    assert.equal(of(commands, 'played').length, 1);
    assert.ok(names(commands, 'pose').includes('wave'));
    assert.equal(director.attitude, 'call');
});

test('the dot leaves the strip: it stops where it is and waits', () => {
    const director = started();
    director.drain();
    director.pointer(300, 0, T0 + 2000);
    director.drain();
    director.pointer(null, 0, T0 + 2500);
    const commands = director.drain();
    assert.ok(names(commands, 'stop').includes('run'), JSON.stringify(commands));
    const [move] = of(commands, 'move');
    assert.ok(move.seconds === 0 && move.x < 1000 && move.x > 700, `it stops where it is: ${JSON.stringify(move)}`);
    assert.deepEqual(of(advance(director, T0 + 6000), 'move'), [], 'and does not start again on its own');
    assert.equal(director.attitude, 'play');
});

test('once the dot is caught, it does not pounce twice on the same catch', () => {
    const director = started();
    director.drain();
    director.pointer(700, 0, T0 + 2000);
    advance(director, T0 + 9000);
    director.pointer(702, 0, T0 + 9100);
    const commands = advance(director, T0 + 15000);
    assert.equal(director.catches, 1, 'the dot barely moved');
    assert.equal(count(names(commands, 'play'), 'pounce'), 0);
    director.pointer(900, 0, T0 + 15100);
    advance(director, T0 + 22000);
    assert.equal(director.catches, 2, 'the dot moved away: new chase, new catch');
});

test('the dot runs off while it gets ready: it gives up the pounce and chases it again', () => {
    const director = started();
    director.drain();
    director.pointer(700, 0, T0 + 2000);
    advance(director, T0 + 3100);
    director.pointer(200, 0, T0 + 3150);
    const commands = advance(director, T0 + 3700);
    assert.equal(count(names(commands, 'play'), 'pounce'), 0, 'no pounce into thin air');
    assert.ok(names(commands, 'play').includes('run'), names(commands, 'play').join());
    assert.equal(director.catches, 0);
});

test('during the game, the session state changes without interrupting it', () => {
    const director = started();
    director.drain();
    director.pointer(700, 0, T0 + 2000);
    director.view(FINISHED, T0 + 2200);
    assert.equal(director.attitude, 'play');
    director.play(false, T0 + 2600);
    assert.equal(director.attitude, 'pleased', 'once the game is over, it takes the attitude that fits the current state');
});

test('during the game, petting and hovering do not count, the mouse is the red dot', () => {
    const director = started();
    director.drain();
    director.gesture('pet', T0 + 1500);
    director.gesture('hover', T0 + 1600);
    assert.deepEqual(director.drain(), []);
    assert.equal(director.attitude, 'play');
});

test('when sick, the cat stops playing', () => {
    const director = started();
    director.drain();
    director.view({...WORKING, sick: true}, T0 + 2000);
    const commands = director.drain();
    assert.equal(of(commands, 'played').length, 1);
    assert.equal(director.attitude, 'sick');
    director.play(true, T0 + 3000, FIELD);
    assert.deepEqual(director.drain(), [], 'and does not start a game');
});

test('in safe mode, no game', () => {
    const director = new Director({settings: {life: 'lively'}, seed: 3, safe: true});
    director.view(WORKING, T0);
    director.drain();
    director.play(true, T0 + 1000, FIELD);
    director.pointer(300, 0, T0 + 2000);
    assert.deepEqual(director.drain(), []);
    assert.equal(director.attitude, 'watch');
});

test('an unusable field does not start a game', () => {
    for (const field of [undefined, null, {}, {x: 'a', min: 0, max: 10, scale: 1}, {x: 5, min: 10, max: 0, scale: 1}, {x: 5, min: 0, max: 10, scale: 0}]) {
        const director = newDirector();
        director.view(WORKING, T0);
        director.drain();
        director.play(true, T0 + 1000, field);
        assert.deepEqual(director.drain(), [], JSON.stringify(field));
        assert.equal(director.attitude, 'watch');
    }
});

test('asking for the game twice does not restart it', () => {
    const director = started();
    director.drain();
    director.pointer(700, 0, T0 + 2000);
    advance(director, T0 + 9000);
    director.play(true, T0 + 9100, FIELD);
    assert.deepEqual(director.drain(), []);
    assert.equal(director.catches, 1);
});

test('woken up to play, it lies down again once the game is over and calm is back', () => {
    const director = newDirector();
    director.view(CALM, T0);
    director.drain();
    director.play(true, T0 + 1000, FIELD);
    assert.deepEqual(names(director.drain(), 'pose'), ['stand']);
    director.play(false, T0 + 5000);
    const commands = advance(director, T0 + 40000);
    assert.equal(names(commands, 'pose').pop(), 'loaf');
    assert.equal(director.attitude, 'sleep');
});

test('the end of the game stops the current run', () => {
    const director = started();
    director.drain();
    director.pointer(200, 0, T0 + 2000);
    director.drain();
    director.play(false, T0 + 2400);
    const commands = advance(director, T0 + 10000);
    assert.ok(names(commands, 'stop').includes('run'));
    assert.deepEqual(of(commands, 'move'), [], 'no more movement once the game is over');
    assert.equal(of(commands, 'played').length, 1);
    const [played] = of(commands, 'played');
    assert.ok(played.x < 1000 && played.x > 800, `it stops where the run had taken it: ${played.x}`);
});

test('outside the game, the red dot is ignored', () => {
    const director = newDirector();
    director.view(WORKING, T0);
    director.drain();
    director.pointer(300, 0, T0 + 1000);
    assert.deepEqual(director.drain(), []);
});

test('during the game, every command names a pose or an animation of the cat', () => {
    const director = started();
    const commands = [...director.drain()];
    let random = 12345;
    const roll = () => (random = (Math.imul(random, 1664525) + 1013904223) >>> 0) / 4294967296;
    let at = T0 + 1500;
    for (let step = 0; step < 300; step++) {
        at += Math.floor(roll() * 900) + 1;
        commands.push(...advance(director, at));
        director.pointer(roll() < 0.1 ? null : Math.floor(roll() * 1400), 0, at);
        commands.push(...director.drain());
        const next = director.nextDeadline();
        assert.ok(next === null || next > at, 'deadline in the past');
    }
    for (const command of commands) {
        if (command.type === 'pose')
            assert.ok(MOVES.poses[command.name], `unknown pose: ${command.name}`);
        else if (command.type === 'play' || command.type === 'stop')
            assert.ok(MOVES.animations[command.name], `unknown animation: ${command.name}`);
        else if (command.type === 'move')
            assert.ok(command.x >= FIELD.min && command.x <= FIELD.max && command.seconds >= 0 && command.seconds < 10, JSON.stringify(command));
        else if (command.type === 'leap')
            assert.ok(command.x >= FIELD.min && command.x <= FIELD.max && command.y === 0 && command.seconds > 0 && command.seconds < 3, JSON.stringify(command));
        else
            assert.ok(['face', 'played', 'playing'].includes(command.type), `unknown command: ${JSON.stringify(command)}`);
    }
});

const FIELD2 = {x: 1000, min: 100, max: 1200, top: 600, left: 0, right: 1300, scale: 0.5};

function startedHigh(field = FIELD2, settings = {}) {
    const director = newDirector(settings);
    director.view(WORKING, T0);
    director.drain();
    director.play(true, T0 + 1000, field);
    director.drain();
    return director;
}

test('sometimes, the pounce is higher', () => {
    const director = startedHigh(FIELD2, {playMaxMs: 3600000});
    const peaks = [];
    let at = T0 + 2000;
    for (let round = 0; round < 80 && peaks.length < 30; round++) {
        director.pointer(250 + (round * 173) % 850, 0, at);
        const commands = advance(director, at + 6000);
        peaks.push(...of(commands, 'leap').filter(leap => leap.y === 0).map(leap => leap.peak));
        at += 6000;
    }
    assert.ok(peaks.length >= 30, `${peaks.length} pounces`);
    peaks.length = 30;
    const ordinary = Math.min(...peaks);
    const high = peaks.filter(peak => peak >= ordinary * 1.7).length;
    assert.ok(high >= 5 && high <= 15, `${high} higher pounces out of ${peaks.length} (${[...new Set(peaks)].join(', ')})`);
});

test('a high dot within reach: a big leap toward it, and a catch', () => {
    const director = startedHigh();
    director.pointer(600, 250, T0 + 2000);
    const commands = advance(director, T0 + 9000);
    const leaps = of(commands, 'leap');
    assert.ok(leaps.length >= 1, 'it leaps');
    const leap = leaps[leaps.length - 1];
    assert.ok(Math.abs(leap.peak - 250) <= 10 && Math.abs(leap.x - 600) < 12 && leap.y === 0, JSON.stringify(leap));
    assert.equal(director.catches, 1);
});

test('a dot too high in the middle: it watches it and tries its luck', () => {
    const director = startedHigh();
    director.pointer(650, 590, T0 + 2000);
    const commands = advance(director, T0 + 8000);
    assert.ok(names(commands, 'pose').includes('curious'), names(commands, 'pose').join());
    const leaps = of(commands, 'leap');
    assert.ok(leaps.length >= 1 && leaps.every(leap => leap.y === 0), JSON.stringify(leaps));
    assert.equal(director.catches, 0, 'it does not reach the dot');
    assert.deepEqual(of(commands, 'climb'), [], 'far from the edges, it does not climb');
});

const CLIMB_LIMIT = 130;

test('a very high dot near an edge: it climbs a little, then slides down to the ground', () => {
    const director = startedHigh();
    director.pointer(1270, 500, T0 + 2000);
    const commands = advance(director, T0 + 6000);
    const moves = of(commands, 'move');
    assert.equal(moves[0].x, FIELD2.max, 'it runs to the edge');
    assert.deepEqual(of(commands, 'wall').map(wall => wall.side).slice(0, 2), ['right', null], 'hanging on, then it lets go');
    const climbs = of(commands, 'climb');
    assert.ok(climbs.length >= 2, JSON.stringify(climbs));
    assert.ok(climbs[0].y > 0 && climbs[0].y <= CLIMB_LIMIT, `it climbs a little: ${climbs[0].y}`);
    const slide = climbs[1];
    assert.ok(slide.y === 0 && slide.seconds >= 0.3, `then it slides down to the ground: ${JSON.stringify(slide)}`);
    assert.equal(director.catches, 0, 'it does not catch it');
});

test('it slides without taking steps, then tries again a little later', () => {
    const director = startedHigh();
    director.pointer(1270, 500, T0 + 2000);
    const commands = advance(director, T0 + 14000);
    const slideAt = commands.findIndex(command => command.type === 'climb' && command.y === 0);
    assert.ok(slideAt > 0, 'a slide');
    const before = commands.slice(0, slideAt).filter(command => ['play', 'stop'].includes(command.type) && command.name === 'walk');
    assert.equal(before.at(-1)?.type, 'stop', 'its legs stop before sliding');
    const walls = of(commands, 'wall').map(wall => wall.side);
    assert.ok(walls.filter(side => side === 'right').length >= 2, `it tries its luck again: ${JSON.stringify(walls)}`);
    assert.ok(of(commands, 'climb').every(climb => climb.y <= CLIMB_LIMIT), 'never higher than its limit');
});

function timed(director, until) {
    const out = [];
    const take = at => out.push(...director.drain().map(command => ({at, command})));
    take(null);
    for (let guard = 0; guard < 20000; guard++) {
        const next = director.nextDeadline();
        if (next === null || next > until)
            break;
        director.tick(next);
        take(next);
    }
    director.tick(until);
    take(until);
    return out;
}

test('at the bottom of the slide, it gets back on its feet before moving on', () => {
    const scout = startedHigh();
    scout.pointer(1270, 500, T0 + 2000);
    const end = timed(scout, T0 + 6000).find(({command}) => command.type === 'wall' && command.side === null)?.at;
    assert.ok(end, 'a slide all the way down');
    const director = startedHigh();
    director.pointer(1270, 500, T0 + 2000);
    advance(director, end - 1);
    director.pointer(500, 0, end - 1);
    const after = timed(director, end + 1500);
    assert.deepEqual(after.filter(({command}) => command.type === 'wall').map(({at, command}) => [at, command.side]), [[end, null]],
        'it lets go of the wall at the same moment');
    const run = after.find(({command}) => ['move', 'leap', 'climb'].includes(command.type));
    assert.ok(run, 'then it moves on');
    assert.ok(run.at >= end + 250, `not before landing on its feet: ${run.at - end} ms`);
});

test('the dot moves away from the edge: it comes back down', () => {
    const director = startedHigh();
    director.pointer(1270, 500, T0 + 2000);
    const climbing = advance(director, T0 + 3300);
    assert.deepEqual(of(climbing, 'wall').map(wall => wall.side), ['right'], 'it is on the wall');
    director.pointer(700, 0, T0 + 3300);
    const commands = advance(director, T0 + 3900);
    const leaps = of(commands, 'leap');
    assert.ok(leaps.length >= 1 && leaps[0].y === 0, JSON.stringify(leaps));
    assert.deepEqual(of(commands, 'wall').map(wall => wall.side), [null]);
});

test('end of game while climbing: it is on the ground afterwards', () => {
    const director = startedHigh();
    director.pointer(1270, 500, T0 + 2000);
    const climbing = advance(director, T0 + 3300);
    assert.deepEqual(of(climbing, 'wall').map(wall => wall.side), ['right'], 'it is on the wall');
    director.play(false, T0 + 3300);
    const commands = director.drain();
    const leaps = of(commands, 'leap');
    assert.ok(leaps.length === 1 && leaps[0].y === 0, JSON.stringify(leaps));
    assert.deepEqual(of(commands, 'wall').map(wall => wall.side), [null]);
    const [played] = of(commands, 'played');
    assert.ok(played && played.x >= FIELD2.min && played.x <= FIELD2.max, JSON.stringify(played));
    assert.deepEqual(of(advance(director, T0 + 20000), 'climb'), []);
});

test('a short screen caps the leaps', () => {
    const director = startedHigh({...FIELD2, top: 300});
    director.pointer(600, 290, T0 + 2000);
    const commands = advance(director, T0 + 9000);
    for (const leap of of(commands, 'leap'))
        assert.ok(leap.peak <= 300 && leap.y <= 300, JSON.stringify(leap));
});

test('across the whole screen, the cat never leaves its field and ends on the ground', () => {
    const director = startedHigh();
    let random = 777;
    const roll = () => (random = (Math.imul(random, 1664525) + 1013904223) >>> 0) / 4294967296;
    let at = T0 + 1500;
    const commands = [];
    for (let step = 0; step < 300; step++) {
        at += Math.floor(roll() * 900) + 1;
        commands.push(...advance(director, at));
        const x = Math.floor(roll() * 1300);
        director.pointer(roll() < 0.08 ? null : x, Math.floor(roll() * 650), at);
        commands.push(...director.drain());
        const next = director.nextDeadline();
        assert.ok(next === null || next > at, 'deadline in the past');
    }
    director.play(false, at);
    commands.push(...director.drain());
    let wall = null;
    let ended = false;
    for (const command of commands) {
        if (command.type === 'played')
            ended = true;
        else if (ended)
            assert.ok(!['leap', 'climb', 'move'].includes(command.type) || command.y === 0, `after the end: ${JSON.stringify(command)}`);
        if (command.type === 'leap') {
            assert.ok(command.y >= 0 && command.y <= FIELD2.top && command.peak >= 0 && command.peak <= FIELD2.top, JSON.stringify(command));
            assert.ok(command.x >= FIELD2.left && command.x <= FIELD2.right, JSON.stringify(command));
        } else if (command.type === 'climb') {
            assert.ok(wall !== null, 'a climb happens while hanging on an edge');
            assert.ok(command.y >= 0 && command.y <= FIELD2.top, JSON.stringify(command));
        } else if (command.type === 'wall') {
            wall = command.side;
        } else if (command.type === 'move') {
            assert.ok(wall === null, `no running on the wall: ${JSON.stringify(command)}`);
            assert.ok(command.x >= FIELD2.min && command.x <= FIELD2.max, JSON.stringify(command));
        }
    }
    assert.equal(wall, null, 'once the game is over, it is no longer on the wall');
});

test('on the wall, a dot too high can no longer be caught, even on a short screen', () => {
    const director = startedHigh({...FIELD2, top: 470});
    director.pointer(1270, 450, T0 + 2000);
    const commands = advance(director, T0 + 12000);
    assert.equal(of(commands, 'wall')[0]?.side, 'right');
    assert.ok(of(commands, 'climb').every(climb => climb.y <= CLIMB_LIMIT), JSON.stringify(of(commands, 'climb')));
    assert.equal(director.catches, 0, 'it does not climb high enough to catch it');
});

const STEPS = {
    x: 300, min: 50, max: 1500, scale: 0.5, left: 0, right: 1600, top: 700,
    floors: [{left: 0, right: 800, ground: 120, top: 700}, {left: 800, right: 1600, ground: 0, top: 700}],
};
const groundAt = x => (x < 800 ? 120 : 0);

test('a step down is crossed with a leap', () => {
    const director = startedHigh(STEPS);
    director.pointer(1300, 0, T0 + 2000);
    const commands = advance(director, T0 + 8000);
    const moves = of(commands, 'move');
    const leaps = of(commands, 'leap');
    assert.ok(moves.length >= 2 && moves[0].x === 800 && moves[0].y === 120, `run to the edge: ${JSON.stringify(moves)}`);
    assert.ok(leaps.length >= 1 && leaps[0].y === 0 && leaps[0].x > 800, `then a leap down: ${JSON.stringify(leaps)}`);
    assert.ok(moves.slice(1).some(move => move.x > 800 && move.y === 0), `then the rest, down below: ${JSON.stringify(moves)}`);
});

test('a step up is crossed with a jump', () => {
    const director = startedHigh({...STEPS, x: 1300});
    director.pointer(300, 120, T0 + 2000);
    const commands = advance(director, T0 + 8000);
    const moves = of(commands, 'move');
    const leaps = of(commands, 'leap');
    assert.ok(moves.length >= 1 && moves[0].x === 800 && moves[0].y === 0, JSON.stringify(moves));
    assert.ok(leaps.length >= 1 && leaps[0].y === 120 && leaps[0].peak > 0 && leaps[0].x < 800, JSON.stringify(leaps));
});

test('the dot on the other screen is caught', () => {
    const director = startedHigh(STEPS);
    director.pointer(1300, 0, T0 + 2000);
    advance(director, T0 + 12000);
    assert.ok(director.catches >= 1, `catches: ${director.catches}`);
});

test('it climbs a little at the outer edge, from its local ground', () => {
    const director = startedHigh(STEPS);
    director.pointer(1590, 690, T0 + 2000);
    const commands = advance(director, T0 + 15000);
    assert.equal(of(commands, 'wall')[0]?.side, 'right');
    const climbs = of(commands, 'climb');
    assert.ok(climbs.length >= 1 && climbs.every(climb => climb.y >= 0 && climb.y <= CLIMB_LIMIT), JSON.stringify(climbs));
});

test('end of game: played.x is on the segment where it ended, and it does not fall from a high step', () => {
    const resting = startedHigh(STEPS);
    resting.play(false, T0 + 2000);
    const still = resting.drain();
    assert.deepEqual(of(still, 'leap'), [], 'on the high ground, at rest: no fall');
    assert.equal(of(still, 'played')[0].x, 300);
    const director = startedHigh(STEPS);
    director.pointer(1300, 0, T0 + 2000);
    advance(director, T0 + 9000);
    director.play(false, T0 + 9000);
    const played = of(director.drain(), 'played')[0];
    assert.ok(played.x > 800 && played.x <= 1500, JSON.stringify(played));
});

test('on two screens, the cat stays between its ground and its ceiling', () => {
    const director = startedHigh(STEPS);
    let random = 4242;
    const roll = () => (random = (Math.imul(random, 1664525) + 1013904223) >>> 0) / 4294967296;
    let at = T0 + 1500;
    const commands = [];
    for (let step = 0; step < 300; step++) {
        at += Math.floor(roll() * 900) + 1;
        commands.push(...advance(director, at));
        director.pointer(roll() < 0.08 ? null : Math.floor(roll() * 1600), Math.floor(roll() * 720), at);
        commands.push(...director.drain());
    }
    director.play(false, at);
    commands.push(...director.drain());
    for (const command of commands) {
        if (command.type === 'move')
            assert.ok(command.y === 120 || command.y === 0, `a run is on the ground: ${JSON.stringify(command)}`);
        else if (command.type === 'leap')
            assert.equal(command.y, groundAt(command.x), `a leap lands on the ground: ${JSON.stringify(command)}`);
        else if (command.type === 'climb')
            assert.ok(command.y >= 0 && command.y <= 700, JSON.stringify(command));
    }
    const played = of(commands, 'played');
    assert.equal(played.length, 1);
    assert.ok(played[0].x >= STEPS.min && played[0].x <= STEPS.max);
});
