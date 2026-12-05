import {assert, test} from './harness.js';
import {readText} from './env.js';
import {Director} from '../../core/director.js';
import {YARN} from '../../core/yarn.js';

const MOVES = JSON.parse(readText(import.meta.url, '../../skins/polite/moves.json'));
const T0 = 1_800_000_000_000;
const WORKING = {sessions: [{state: 'busy'}], badge: null, mood: 'calm', sick: false};
const SCALE = 0.5;
const REACH = 100 * SCALE;
const RADIUS = YARN.radius * SCALE;
const POINTS = {near: [-60, 40], far: [-66, 44], belly: [-70, 0]};
const FLAT = {x: 700, min: 100, max: 1880, scale: SCALE, top: 600, left: 0, right: 2000, floors: [{left: 0, right: 2000, ground: 0, top: 600}], yarnPoints: POINTS};
const STEPPED = {
    ...FLAT,
    floors: [{left: 0, right: 1000, ground: 0, top: 600}, {left: 1000, right: 2000, ground: 48, top: 648}],
};
const PERMISSION = {id: 1, kind: 'permission', mood: 'waiting'};
const groundAt = (field, x) => (field.floors.find(floor => x < floor.right) ?? field.floors[field.floors.length - 1]).ground;

function newDirector(settings = {}, seed = 3) {
    return new Director({settings: {life: 'frozen', dozeMs: 20000, ...settings}, seed});
}

function timed(director, from, until) {
    const out = director.drain().map(command => ({at: from, command}));
    for (let guard = 0; guard < 50000; guard++) {
        const next = director.nextDeadline();
        if (next === null || next > until)
            break;
        director.tick(next);
        out.push(...director.drain().map(command => ({at: next, command})));
    }
    director.tick(until);
    out.push(...director.drain().map(command => ({at: until, command})));
    return out;
}

const plain = list => list.map(item => item.command);
const of = (commands, type) => commands.filter(command => command.type === type);
const names = (commands, type) => of(commands, type).map(command => command.name);

function started(settings = {}, field = FLAT, seed = 3) {
    const director = newDirector(settings, seed);
    director.view(WORKING, T0);
    director.drain();
    director.yarn(true, T0 + 1000, field);
    return director;
}

const span = path => Math.abs(path[path.length - 1][1] - path[0][1]);

test('the yarn game starts: the cat stands up and the ball rolls away', () => {
    const director = started();
    const commands = director.drain();
    assert.equal(commands[0].type, 'yarnPlaying', 'it first tells the view that the game starts');
    assert.ok(names(commands, 'pose').includes('stand'), names(commands, 'pose').join());
    const [ball] = of(commands, 'ball');
    assert.ok(Array.isArray(ball?.path), JSON.stringify(ball));
    assert.ok(span(ball.path) >= YARN.rollMin - 1 && span(ball.path) <= YARN.rollMax + 1, `rolled ${span(ball.path)}`);
    assert.equal(director.attitude, 'play');
    assert.ok(director.yarning);
});

test('the cat runs to the ball and stops within paw reach', () => {
    const director = started();
    const [ball] = of(director.drain(), 'ball');
    const end = ball.path[ball.path.length - 1];
    const commands = plain(timed(director, T0 + 1000, T0 + 1000 + end[0] + 400));
    const [move] = of(commands, 'move');
    assert.ok(move, 'it runs');
    const side = end[1] > FLAT.x ? 1 : -1;
    assert.ok(Math.abs(move.x - (end[1] - side * REACH)) <= 2, `stops at ${move.x}, ball at ${end[1]}`);
    assert.deepEqual(of(commands, 'face').map(command => command.right).slice(-1), [side > 0], 'it faces the ball');
});

test('at the ball it pounces, swats, juggles or nibbles', () => {
    const director = started();
    const commands = plain(timed(director, T0 + 1000, T0 + 171000));
    const played = names(commands, 'play');
    for (const move of ['pounce', 'swat', 'swatUp', 'nibble', 'wiggle'])
        assert.ok(played.includes(move), `${move} in ${[...new Set(played)].join()}`);
    for (const pose of ['sitPlay', 'belly', 'crouch'])
        assert.ok(names(commands, 'pose').includes(pose), pose);
});

function track(list) {
    let x = null;
    let right = false;
    return list.map(({at, command}) => {
        if (command.type === 'move' || command.type === 'leap')
            x = command.x;
        if (command.type === 'face')
            right = command.right;
        return {at, command, x, right};
    });
}

function occurrences(list, poseName) {
    return list.flatMap((item, index) => item.command.type === 'pose' && item.command.name === poseName ? [index] : []);
}

function checkJuggle(states, index, start) {
    const {x, right} = states[index];
    const cat = x ?? start;
    const spot = point => ({x: cat + (right ? -point[0] : point[0]), y: point[1]});
    const near = spot(POINTS.near);
    const far = spot(POINTS.far);
    const play = states.findIndex((item, at) => at > index && item.command.type === 'play' && item.command.name === 'swatUp');
    assert.ok(play > index, 'it starts juggling');
    const path = states.find((item, at) => at > index && item.at === states[play].at && item.command.type === 'ball')?.command.path;
    assert.ok(Array.isArray(path), 'a ball path comes with the juggling');
    const last = path[path.length - 1][0];
    assert.ok(last >= 3000 && last <= 6000 && last % 600 === 0, `juggled for ${last} ms`);
    for (const [ms, bx, by] of path) {
        if (ms % 300 === 0) {
            const expected = (ms / 300) % 2 === 0 ? near : far;
            assert.ok(Math.abs(bx - expected.x) <= 1 && Math.abs(by - expected.y) <= 1, `at ${ms} ms the ball is at ${bx}, ${by}, not ${expected.x}, ${expected.y}`);
        } else if (ms % 300 === 150) {
            assert.ok(by > Math.max(near.y, far.y), `between two touches the ball flies: ${by} at ${ms} ms`);
        }
    }
    const stop = states.findIndex((item, at) => at > play && item.command.type === 'stop' && item.command.name === 'swatUp');
    if (stop < 0 && states[play].at + last > states[states.length - 1].at)
        return right;
    assert.ok(stop > play && states[stop].at - states[play].at === last, 'it stops juggling on the last touch');
    const drop = states.find((item, at) => at > stop && item.command.type === 'ball')?.command.path;
    assert.equal(drop[drop.length - 1][2], 0, 'the ball falls back to the floor');
    return right;
}

test('A1: it juggles the ball with both paws, a touch every 300 ms', () => {
    const director = started();
    const states = track(timed(director, T0 + 1000, T0 + 171000));
    const found = occurrences(states, 'sitPlay');
    assert.ok(found.length > 0, 'it juggles');
    for (const index of found)
        checkJuggle(states, index, FLAT.x);
});

test('facing right, the contact points are mirrored', () => {
    let sides = new Set();
    for (let seed = 1; seed <= 12 && sides.size < 2; seed++) {
        const director = started({}, FLAT, seed);
        const states = track(timed(director, T0 + 1000, T0 + 121000));
        for (const index of occurrences(states, 'sitPlay'))
            sides.add(checkJuggle(states, index, FLAT.x));
    }
    assert.deepEqual([...sides].sort(), [false, true], 'juggles facing both ways');
});

test('A2: lying flat, it nibbles the ball between its paws', () => {
    const director = started();
    const states = track(timed(director, T0 + 1000, T0 + 171000));
    const found = occurrences(states, 'belly');
    assert.ok(found.length > 0, 'it nibbles');
    for (const index of found) {
        const {x, right, at} = states[index];
        const spot = (x ?? FLAT.x) + (right ? -POINTS.belly[0] : POINTS.belly[0]);
        const path = states.find((item, i) => i >= index && item.at === at && item.command.type === 'ball')?.command.path;
        assert.ok(Array.isArray(path), 'the ball goes between its paws');
        const held = path.filter(([ms]) => ms >= 300);
        assert.ok(held.every(([, bx, by]) => Math.abs(bx - spot) <= 4 && by === 0), JSON.stringify(held.slice(0, 3)));
        const lasted = path[path.length - 1][0] - 300;
        assert.ok(lasted >= 2950 && lasted <= 6000, `nibbled for ${lasted} ms`);
        const nibble = states.find((item, i) => i > index && item.command.type === 'play' && item.command.name === 'nibble');
        assert.ok(nibble, 'nibble is played');
        if (at + path[path.length - 1][0] > T0 + 171000)
            continue;
        const stand = states.findIndex((item, i) => i > index && item.command.type === 'pose' && item.command.name === 'stand');
        const roll = states.find((item, i) => i > stand && item.command.type === 'ball' && item.command.path);
        assert.ok(stand > index && roll, 'then it gets up and sends the ball rolling');
    }
});

test('near an edge it does not juggle into the wall', () => {
    const far = {near: [-120, 40], far: [-126, 44], belly: [-130, 0]};
    for (let seed = 1; seed <= 20; seed++) {
        const director = started({}, {...FLAT, x: FLAT.min, yarnPoints: far}, seed);
        for (const {command} of timed(director, T0 + 1000, T0 + 61000)) {
            if (command.type === 'ball' && command.path)
                assert.ok(command.path.every(([, x]) => x >= RADIUS && x <= 2000 - RADIUS), `seed ${seed}: ${JSON.stringify(command.path.slice(0, 2))}`);
        }
    }
});

test('without contact points it only pounces and swats', () => {
    const director = started({}, {...FLAT, yarnPoints: undefined});
    const commands = plain(timed(director, T0 + 1000, T0 + 171000));
    const poses = names(commands, 'pose');
    assert.ok(!poses.includes('sitPlay') && !poses.includes('belly'), poses.join());
    assert.ok(names(commands, 'play').includes('pounce') && names(commands, 'play').includes('swat'));
});

test('it never rolls onto its back any more', () => {
    const director = started();
    const commands = plain(timed(director, T0 + 1000, T0 + 171000));
    assert.ok(!names(commands, 'pose').includes('back'));
    assert.ok(!names(commands, 'play').some(name => name === 'bat' || name === 'kick'));
    assert.ok(!of(commands, 'ball').some(command => command.hold));
});

test('now and then it sits to watch the ball', () => {
    const director = started();
    const list = timed(director, T0 + 1000, T0 + 171000);
    const sit = list.findIndex(({command}) => command.type === 'pose' && command.name === 'sit');
    assert.ok(sit >= 0, 'it sits during the game');
    const next = list.findIndex(({command}, index) => index > sit && command.type === 'pose');
    const waited = list[next].at - list[sit].at;
    assert.ok(waited >= 2000 && waited <= 4000, `it watches for ${waited} ms`);
    assert.ok(director.yarning, 'the game goes on');
});

test('no run is longer than the longest roll', () => {
    const director = started();
    const commands = plain(timed(director, T0 + 1000, T0 + 171000));
    let here = FLAT.x;
    for (const command of commands) {
        if (command.type === 'move') {
            assert.ok(Math.abs(command.x - here) <= YARN.rollMax + REACH + 1, `from ${here} to ${command.x}`);
            here = command.x;
        } else if (command.type === 'leap') {
            here = command.x;
        }
    }
});

test('after yarnAwakeMs it curls up against the ball and sleeps until stopped', () => {
    const director = started({yarnAwakeMs: 20000, life: 'lively'});
    timed(director, T0 + 1000, T0 + 40000);
    assert.equal(director.attitude, 'yarnNap');
    assert.ok(director.yarning, 'the game is still open');
    const later = plain(timed(director, T0 + 40000, T0 + 640000));
    assert.deepEqual(of(later, 'move').concat(of(later, 'leap'), of(later, 'ball')), [], 'it no longer moves');
    assert.ok(names(later, 'play').includes('snooze'), 'it breathes in its sleep');
});

test('it naps in a loaf next to the ball', () => {
    const director = started({yarnAwakeMs: 20000});
    const list = timed(director, T0 + 1000, T0 + 40000);
    const poses = names(plain(list), 'pose');
    assert.equal(poses[poses.length - 1], 'loaf');
    const balls = of(plain(list), 'ball').filter(command => Array.isArray(command.path));
    const rest = balls[balls.length - 1].path.slice(-1)[0][1];
    let here = FLAT.x;
    for (const {command} of list) {
        if (command.type === 'move' || command.type === 'leap')
            here = command.x;
    }
    assert.ok(Math.abs(here - rest) <= 2 * REACH, `cat at ${here}, ball at ${rest}`);
});

test('a click during the nap wakes it with a stretch', () => {
    const director = started({yarnAwakeMs: 20000});
    timed(director, T0 + 1000, T0 + 40000);
    director.yarn(false, T0 + 41000);
    const commands = plain(timed(director, T0 + 41000, T0 + 42000));
    assert.equal(of(commands, 'yarnPlayed').length, 1);
    assert.ok(names(commands, 'play').includes('stretch'), names(commands, 'play').join());
    assert.ok(names(commands, 'pose').includes('sit'));
    assert.equal(director.attitude, 'watch');
    assert.ok(!director.yarning);
});

test('a bubble ends the game in every phase', () => {
    for (let at = T0 + 1000; at <= T0 + 61000; at += 700) {
        const director = started({yarnAwakeMs: 50000});
        const before = plain(timed(director, T0 + 1000, at));
        director.bubble(PERMISSION, at);
        const commands = director.drain();
        assert.equal(of(commands, 'yarnPlayed').length, 1, `at +${at - T0} ms`);
        const [played] = of(commands, 'yarnPlayed');
        for (const leap of of(commands, 'leap'))
            assert.equal(leap.y, groundAt(FLAT, leap.x), `at +${at - T0} ms it lands on the ground`);
        assert.ok(played.x >= FLAT.min && played.x <= FLAT.max, `at +${at - T0} ms: ${played.x}`);
        assert.equal(director.attitude, 'call', `at +${at - T0} ms`);
        assert.ok(!director.yarning);
        assert.deepEqual(of(plain(timed(director, at, at + 30000)), 'ball'), [], 'no ball afterwards');
        assert.ok(before.length > 0);
    }
});

test('carrying the cat ends the game', () => {
    const director = started();
    timed(director, T0 + 1000, T0 + 5000);
    director.carry(true, T0 + 5000);
    assert.equal(of(director.drain(), 'yarnPlayed').length, 1);
    assert.equal(director.attitude, 'held');
});

test('a sick cat stops playing', () => {
    const director = started();
    timed(director, T0 + 1000, T0 + 5000);
    director.view({...WORKING, sick: true}, T0 + 5000);
    assert.equal(of(director.drain(), 'yarnPlayed').length, 1);
    assert.ok(!director.yarning);
});

test('it does not start while a bubble is shown, in safe mode, when sick, while carried, or during a laser game', () => {
    const refused = [];
    const bubble = newDirector();
    bubble.view(WORKING, T0);
    bubble.bubble(PERMISSION, T0 + 100);
    refused.push(['bubble', bubble]);
    const safe = new Director({settings: {life: 'frozen'}, seed: 3, safe: true});
    safe.view(WORKING, T0);
    refused.push(['safe', safe]);
    const sick = newDirector();
    sick.view({...WORKING, sick: true}, T0);
    refused.push(['sick', sick]);
    const carried = newDirector();
    carried.view(WORKING, T0);
    carried.carry(true, T0 + 100);
    refused.push(['carried', carried]);
    const laser = newDirector();
    laser.view(WORKING, T0);
    laser.play(true, T0 + 100, FLAT);
    refused.push(['laser', laser]);
    const fresh = newDirector();
    refused.push(['not yet viewed', fresh]);
    for (const [why, director] of refused) {
        director.drain();
        director.yarn(true, T0 + 1000, FLAT);
        assert.deepEqual(of(director.drain(), 'yarnPlaying'), [], why);
        assert.ok(!director.yarning, why);
    }
    const twice = started();
    twice.drain();
    twice.yarn(true, T0 + 2000, FLAT);
    assert.deepEqual(of(twice.drain(), 'yarnPlaying'), [], 'one game at a time');
});

test('the laser does not start during a yarn game', () => {
    const director = started();
    director.drain();
    director.play(true, T0 + 2000, FLAT);
    assert.deepEqual(of(director.drain(), 'playing'), []);
    assert.ok(director.yarning);
});

test('against a wall it sends the ball back toward open space', () => {
    const stuck = [];
    for (let seed = 1; seed <= 20; seed++) {
        const director = started({}, {...FLAT, x: FLAT.min}, seed);
        let farthest = FLAT.min;
        for (const command of plain(timed(director, T0 + 1000, T0 + 61000))) {
            if (command.type === 'move' || command.type === 'leap')
                farthest = Math.max(farthest, command.x);
        }
        if (farthest < FLAT.min + 400)
            stuck.push({seed, farthest});
    }
    assert.deepEqual(stuck, [], 'games that never left the wall');
});

test('random games keep the cat and the ball on the terrain', () => {
    for (let seed = 1; seed <= 30; seed++) {
        const director = started({}, STEPPED, seed);
        const list = timed(director, T0 + 1000, T0 + 241000);
        director.yarn(false, T0 + 241000);
        list.push(...director.drain().map(command => ({at: T0 + 241000, command})));
        let last = null;
        for (const {command} of list) {
            const where = `seed ${seed}: ${JSON.stringify(command).slice(0, 160)}`;
            if (command.type === 'pose')
                assert.ok(MOVES.poses[command.name], where);
            else if (command.type === 'play' || command.type === 'stop')
                assert.ok(MOVES.animations[command.name], where);
            else if (command.type === 'move' || command.type === 'leap') {
                assert.ok(command.x >= STEPPED.min && command.x <= STEPPED.max, where);
                const below = Math.min(groundAt(STEPPED, command.x - 1), groundAt(STEPPED, command.x + 1));
                assert.ok(command.y >= below - 0.5 || command.type === 'leap', where);
                last = command;
            } else if (command.type === 'ball' && command.path) {
                for (const [, x, y] of command.path) {
                    assert.ok(x >= STEPPED.left + RADIUS && x <= STEPPED.right - RADIUS, where);
                    assert.ok(y >= groundAt(STEPPED, x), where);
                }
            } else {
                assert.ok(['face', 'yarnPlaying', 'yarnPlayed', 'ball', 'sound', 'hush'].includes(command.type), where);
            }
        }
        if (last !== null) {
            const grounds = [groundAt(STEPPED, last.x - 1), groundAt(STEPPED, last.x + 1)];
            assert.ok(grounds.some(ground => Math.abs(last.y - ground) <= 0.5), `seed ${seed}: ends at ${JSON.stringify(last)}`);
        }
    }
});

test('beside a higher floor, the ball of A1 and A2 never sinks into it', () => {
    let checked = 0;
    for (let seed = 1; seed <= 60; seed++) {
        const director = started({}, STEPPED, seed);
        let pose = null;
        for (const {command} of timed(director, T0 + 1000, T0 + 171000)) {
            if (command.type === 'pose')
                pose = command.name;
            if (command.type !== 'ball' || !command.path || (pose !== 'sitPlay' && pose !== 'belly'))
                continue;
            checked++;
            for (const [ms, x, y] of command.path) {
                for (const side of [x - RADIUS + 0.5, x + RADIUS - 0.5])
                    assert.ok(y >= groundAt(STEPPED, side) - 0.5, `seed ${seed}, ${pose}: at ${ms} ms the ball at ${x}, ${y} reaches under the floor at ${side}`);
            }
        }
    }
    assert.ok(checked > 100, `${checked} paths checked`);
});

test('at the ball it juggles about one time in fourteen, against one in three for a pounce and one in six for a nibble', () => {
    let pounces = 0;
    let juggles = 0;
    let nibbles = 0;
    for (let seed = 1; seed <= 40; seed++) {
        const poses = names(plain(timed(started({}, FLAT, seed), T0 + 1000, T0 + 171000)), 'pose');
        pounces += poses.filter(name => name === 'crouch').length;
        juggles += poses.filter(name => name === 'sitPlay').length;
        nibbles += poses.filter(name => name === 'belly').length;
    }
    assert.ok(juggles / pounces > 0.15 && juggles / pounces < 0.28, `${juggles} juggles for ${pounces} pounces`);
    assert.ok(nibbles / pounces > 0.4 && nibbles / pounces < 0.6, `${nibbles} nibbles for ${pounces} pounces`);
});
