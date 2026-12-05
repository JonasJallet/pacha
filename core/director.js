import {YARN, roll} from './yarn.js';

const DEFAULTS = {life: 'lively', dozeMs: 20000, playIdleStopMs: 30000, playMaxMs: 120000, yarnAwakeMs: 180000};

const LIFE = {
    awake: {blink: [2500, 6500], tailSwish: [9000, 22000], ear: [12000, 30000], look: [25000, 60000], headTilt: [40000, 90000]},
    sleep: {snooze: [6500, 10500], ear: [35000, 80000]},
    slow: {blink: [4000, 8000], droop: [14000, 24000]},
    sick: {sway: [9000, 16000]},
};
const PACE = {lively: 1, calm: 2.5};

const PET_MS = 1500;
const HOVER_GAP_MS = 5000;
const PLAY = {
    run: 600, walk: 220, runFrom: 320, reach: 100, same: 30, flee: 250, crouchMs: 180, wiggleMs: 620, leapSeconds: 0.32, pounceMs: 420,
    hop: 60, hopHigh: 1.8, reachUp: 120, sit: 340, edge: 300, climbMargin: 0, climb: 220,
    bigLeapSeconds: 0.75, dropSeconds: 0.3, watchMin: 3000, watchMax: 5000,
    stepMin: 4, stepLand: 30, stepDownPeak: 20, stepDownSeconds: 0.35, stepUpPeak: 30, stepUpSeconds: 0.45,
    climbMax: 260, clingMs: 350, slideSeconds: 0.5, retryMs: 1500, landMs: 250,
};
const LATE_MS = 2000;
const YARN_PLAY = {
    reach: 100, reactionMs: 300, watchChance: 0.25, watchMs: [2000, 4000], playMs: [3000, 6000], beatMs: 300, strideMs: 50,
    hop: 48, settleMs: 300, wiggle: 3, wiggleMs: 900, liftChance: 0.3, lift: [250, 500], swatHitMs: 140, napReach: 1.2,
    pounceShare: 1 / 3, juggleShare: 1 / 14, nibbleShare: 1 / 6,
};

function yarnPoints(field) {
    const points = field?.yarnPoints;
    const pair = value => Array.isArray(value) && value.length === 2 && value.every(isNumber);
    if (!points || !pair(points.near) || !pair(points.far) || !pair(points.belly))
        return null;
    return {near: [...points.near], far: [...points.far], belly: [...points.belly]};
}

const tenth = value => Math.round(value * 10) / 10;

const ATTITUDES = {
    sleep: {pose: 'loaf', seconds: 0.45, ease: 'inout', enter: [{play: 'plop', moved: true}], life: 'sleep'},
    watch: {pose: 'sit', life: 'awake'},
    waiting: {pose: 'alert', life: 'awake'},
    pleased: {pose: 'sit', life: 'awake'},
    error: {pose: 'sad', life: 'slow'},
    lament: {pose: 'sad', enter: [{play: 'droop', after: 300}], life: 'slow'},
    sick: {pose: 'sad', life: 'sick'},
    speak: {pose: 'sit', enter: [{play: 'talk', after: 150}, {play: 'nod', after: 900}], life: 'awake'},
    call: {pose: 'wave', enter: [{play: 'talk', after: 200}], burst: {play: 'waving', lasts: 1800, every: 7000}, life: 'awake'},
    insist: {pose: 'wave', enter: [{play: 'hop'}, {play: 'talk', after: 600}], burst: {play: 'waving', lasts: 1800, every: 4500}, life: 'awake'},
    scream: {pose: 'scream', burst: {play: 'shake', lasts: 0, every: 2600}, life: null},
    joy: {pose: 'happy', enter: [{play: 'hop', after: 120}], then: {after: 1400, attitude: 'speak'}, life: null},
    party: {pose: 'happy', enter: [{play: 'hop', after: 120}, {play: 'hop', after: 720}], then: {after: 1900, attitude: 'speak'}, life: null},
    purr: {pose: 'happy', loop: 'purr', life: null},
    purrAsleep: {pose: 'loaf', loop: 'purr', life: null},
    play: {pose: 'stand', seconds: 0.22, ease: 'out', life: null},
    yarnNap: {pose: 'loaf', seconds: 0.45, ease: 'inout', enter: [{play: 'plop', moved: true}], life: 'sleep'},
    held: {pose: 'held', loop: 'dangle', seconds: 0.15, ease: 'out', life: null},
    landed: {pose: 'crouch', seconds: 0.1, ease: 'out', life: null},
};
const LANDING_MS = 250;
const BUBBLE_ATTITUDES = {
    waiting: 'call', insisting: 'insist', shouting: 'scream', error: 'lament', happy: 'joy', party: 'party', sick: 'sick',
};
const MEOW_GAP_MS = 5000;
const CALL_SOUNDS = {waiting: 'meow', insisting: 'meowLong', shouting: 'meowDouble'};

export function soundFor(effect) {
    switch (effect?.kind) {
    case 'permission':
    case 'question':
        return CALL_SOUNDS[effect.mood] ?? 'meow';
    case 'failed':
        return 'meowSad';
    case 'done':
    case 'doneMany':
    case 'test':
        return 'mrrp';
    default:
        return null;
    }
}

const ACTIVE_STATES = ['busy', 'permission', 'question'];
const AWAKE_GROUNDS = ['watch', 'waiting', 'pleased'];

function generator(seed) {
    let state = seed >>> 0;
    return () => {
        state = (state + 0x6D2B79F5) >>> 0;
        let mixed = state;
        mixed = Math.imul(mixed ^ (mixed >>> 15), mixed | 1);
        mixed ^= mixed + Math.imul(mixed ^ (mixed >>> 7), mixed | 61);
        return ((mixed ^ (mixed >>> 14)) >>> 0) / 4294967296;
    };
}

const clamp = (value, low, high) => Math.max(low, Math.min(value, high));
const isNumber = value => typeof value === 'number' && Number.isFinite(value);

function validFloors(field) {
    const floors = field.floors;
    if (!Array.isArray(floors) || floors.length === 0)
        return null;
    const good = floors.every(floor => floor !== null && typeof floor === 'object' && isNumber(floor.left) && isNumber(floor.right)
        && floor.left < floor.right && isNumber(floor.ground) && isNumber(floor.top) && floor.top >= floor.ground);
    return good ? [...floors].sort((a, b) => a.left - b.left).map(({left, right, ground, top}) => ({left, right, ground, top})) : null;
}

function usable(field) {
    return field !== null && typeof field === 'object' && isNumber(field.x) && isNumber(field.min) && isNumber(field.max)
        && isNumber(field.scale) && field.scale > 0 && field.min <= field.max;
}

export class Director {
    constructor({settings = {}, seed = 1, safe = false} = {}) {
        this._random = generator(seed);
        this._safe = safe === true;
        this._settings = {...DEFAULTS};
        this._apply(settings);
        this._commands = [];
        this._queue = [];
        this._timers = new Map();
        this._loops = new Set();
        this._played = new Map();
        this._spoke = false;
        this._attitude = null;
        this._pose = null;
        this._state = null;
        this._ground = null;
        this._calmAt = null;
        this._bubble = null;
        this._bubbleAttitude = null;
        this._petUntil = null;
        this._game = null;
        this._yarn = null;
        this._carried = false;
        this._landingUntil = null;
        this._lastCatches = 0;
        this._soundAt = {meow: -Infinity, mrrp: -Infinity};
    }

    get attitude() {
        return this._attitude;
    }

    get yarning() {
        return this._yarn !== null;
    }

    get catches() {
        return this._game ? this._game.catches : this._lastCatches;
    }

    configure(settings, at) {
        this._apply(settings);
        if (this._attitude === null)
            return;
        this._resolve(at);
        this._schedule(at);
    }

    view(state, at) {
        this._state = state;
        if (state?.sick) {
            this._stopGame(at);
            this._stopYarn(at);
        }
        this._resolve(at);
    }

    bubble(effect, at) {
        this._stopGame(at);
        this._stopYarn(at);
        this._bubble = effect;
        this._bubbleAttitude = BUBBLE_ATTITUDES[effect?.mood] ?? 'speak';
        const sound = soundFor(effect);
        const family = sound === 'mrrp' ? 'mrrp' : 'meow';
        if (sound !== null && at - this._soundAt[family] >= MEOW_GAP_MS) {
            this._soundAt[family] = at;
            this._emit({type: 'sound', name: sound});
        }
        this._resolve(at, true);
    }

    bubbleGone(id, at) {
        if (!this._bubble || this._bubble.id !== id)
            return;
        this._bubble = null;
        this._bubbleAttitude = null;
        this._resolve(at);
    }

    play(on, at, field) {
        if (!on) {
            if (this._stopGame(at))
                this._resolve(at);
            return;
        }
        if (this._game || this._yarn || this._carried || this._safe || this._attitude === null || this._state?.sick || !usable(field))
            return;
        const x = clamp(field.x, field.min, field.max);
        const top = isNumber(field.top) ? Math.max(0, field.top) : 0;
        const floors = validFloors(field) ?? [{left: -Infinity, right: Infinity, ground: 0, top}];
        const ground = (floors.find(floor => x < floor.right) ?? floors[floors.length - 1]).ground;
        this._game = {
            min: field.min, max: field.max, scale: field.scale, top, floors,
            edgeLeft: isNumber(field.left) ? Math.min(field.left, field.min) : field.min,
            edgeRight: isNumber(field.right) ? Math.max(field.right, field.max) : field.max,
            from: x, to: x, fromY: ground, toY: ground, peak: 0, startAt: at, endAt: at,
            right: null, gait: null, dot: null, caught: null, phase: 'idle', wall: null,
            catches: 0, startedAt: at, movedAt: at,
        };
        this._petUntil = null;
        this._emit({type: 'playing'});
        this._resolve(at);
    }

    yarn(on, at, field) {
        if (!on) {
            if (this._stopYarn(at))
                this._resolve(at);
            return;
        }
        if (this._yarn || this._game || this._carried || this._safe || this._bubble || this._attitude === null || this._state?.sick || !usable(field))
            return;
        const x = clamp(field.x, field.min, field.max);
        const top = isNumber(field.top) ? Math.max(0, field.top) : 0;
        const floors = validFloors(field) ?? [{left: -Infinity, right: Infinity, ground: 0, top}];
        const ground = (floors.find(floor => x < floor.right) ?? floors[floors.length - 1]).ground;
        this._yarn = {
            min: field.min, max: field.max, scale: field.scale, top, floors,
            edgeLeft: isNumber(field.left) ? Math.min(field.left, field.min) : field.min,
            edgeRight: isNumber(field.right) ? Math.max(field.right, field.max) : field.max,
            from: x, to: x, fromY: ground, toY: ground, peak: 0, startAt: at, endAt: at,
            right: null, gait: null, phase: 'idle', ball: {x, y: ground, until: at}, startedAt: at, bouts: 0, watched: false,
            points: yarnPoints(field),
        };
        this._petUntil = null;
        this._emit({type: 'yarnPlaying'});
        this._resolve(at);
        this._yarnServe(at);
    }

    pointer(x, y, at) {
        const game = this._game;
        if (!game)
            return;
        if (!isNumber(x)) {
            game.dot = null;
            if (game.phase === 'chase')
                this._halt(at);
            else if (game.phase === 'watch')
                this._unwatch(at);
            if (game.wall)
                this._descend(at, () => {});
            return;
        }
        game.movedAt = at;
        const ground = this._groundAt(x);
        game.dot = {x, y: clamp(isNumber(y) ? y : ground, ground, Math.max(ground, this._topAt(x)))};
        this._chase(at);
    }

    carry(on, at) {
        if (on) {
            if (this._carried)
                return;
            this._stopGame(at);
            this._stopYarn(at);
            this._carried = true;
            this._petUntil = null;
            this._landingUntil = null;
            this._resolve(at);
            return;
        }
        if (!this._carried)
            return;
        this._carried = false;
        if (this._ground === 'sleep') {
            this._ground = 'watch';
            this._calmAt = at;
        }
        this._landingUntil = at + LANDING_MS;
        this._resolve(at);
        this._later(this._landingUntil, time => {
            this._landingUntil = null;
            this._resolve(time);
        }, at);
    }

    gesture(type, at) {
        if (this._game || this._yarn || this._carried)
            return;
        if (type === 'pet') {
            this._petUntil = at + PET_MS;
            this._resolve(at);
        } else if (type === 'hover') {
            if (this._safe || this._bubble || this._petUntil !== null)
                return;
            const life = ATTITUDES[this._attitude]?.life;
            const move = life === 'awake' ? 'headTilt' : life === 'sleep' ? 'ear' : null;
            if (move === null || at - (this._played.get(move) ?? -Infinity) < HOVER_GAP_MS)
                return;
            this._idle(move, at);
            if (this._timers.has(move))
                this._timers.set(move, at + this._interval(move));
        }
    }

    tick(at) {
        if (this._game && at >= this._gameEnd() && this._stopGame(at))
            this._resolve(at);
        if (this._petUntil !== null && at >= this._petUntil) {
            this._petUntil = null;
            if (this._calmAt !== null)
                this._calmAt = at;
            this._resolve(at);
        }
        const doze = this._dozeAt();
        if (doze !== null && at >= doze)
            this._resolve(at);
        for (let guard = 0; guard < 200; guard++) {
            const due = this._queue.findIndex(item => item.at <= at);
            if (due < 0)
                break;
            const [item] = this._queue.splice(due, 1);
            item.run(at);
        }
        for (const [name, time] of [...this._timers]) {
            if (time > at)
                continue;
            if (at - time <= LATE_MS)
                this._idle(name, at);
            this._timers.set(name, at + this._interval(name));
        }
    }

    drain() {
        const commands = this._commands;
        this._commands = [];
        return commands;
    }

    nextDeadline() {
        let next = Infinity;
        for (const item of this._queue)
            next = Math.min(next, item.at);
        for (const time of this._timers.values())
            next = Math.min(next, time);
        const doze = this._dozeAt();
        if (doze !== null)
            next = Math.min(next, doze);
        if (this._petUntil !== null)
            next = Math.min(next, this._petUntil);
        if (this._game)
            next = Math.min(next, this._gameEnd());
        return next === Infinity ? null : next;
    }

    _apply(settings) {
        const life = settings?.life;
        this._settings.life = life === 'calm' || life === 'frozen' ? life : 'lively';
        const doze = settings?.dozeMs;
        this._settings.dozeMs = typeof doze === 'number' && doze >= 0 ? doze : DEFAULTS.dozeMs;
        for (const key of ['playIdleStopMs', 'playMaxMs', 'yarnAwakeMs'])
            this._settings[key] = isNumber(settings?.[key]) && settings[key] > 0 ? settings[key] : DEFAULTS[key];
    }

    _wanted() {
        const state = this._state;
        if (!state)
            return 'sleep';
        if (state.sick)
            return 'sick';
        if (state.badge) {
            if (state.mood === 'error')
                return 'error';
            return state.mood === 'happy' ? 'pleased' : 'waiting';
        }
        const active = (state.sessions ?? []).some(session => ACTIVE_STATES.includes(session.state));
        return active ? 'watch' : 'sleep';
    }

    _dozeAt() {
        return this._calmAt === null || this._petUntil !== null ? null : this._calmAt + this._settings.dozeMs;
    }

    _resolve(at, restart = false) {
        let ground = this._wanted();
        if (ground === 'sleep' && this._ground !== null && this._ground !== 'sleep') {
            if (this._calmAt === null)
                this._calmAt = at;
            const doze = this._dozeAt();
            if (doze === null || at < doze)
                ground = 'watch';
            else
                this._calmAt = null;
        } else {
            this._calmAt = null;
        }
        this._ground = ground;

        let attitude = ground;
        if (this._carried)
            attitude = 'held';
        else if (this._landingUntil !== null)
            attitude = 'landed';
        else if (this._game)
            attitude = 'play';
        else if (this._yarn)
            attitude = this._yarn.phase === 'nap' ? 'yarnNap' : 'play';
        else if (this._petUntil !== null)
            attitude = ground === 'sleep' ? 'purrAsleep' : 'purr';
        else if (this._bubble)
            attitude = this._bubbleAttitude;
        if (attitude !== this._attitude || (restart && this._bubble && attitude === this._bubbleAttitude))
            this._enter(attitude, at);
    }

    _enter(name, at) {
        const previous = this._attitude;
        const attitude = ATTITUDES[name];
        this._attitude = name;
        this._queue = [];
        if (this._spoke)
            this._emit({type: 'stop', name: 'talk'});
        this._spoke = false;
        for (const loop of this._loops)
            this._emit({type: 'stop', name: loop});
        this._loops.clear();
        const purring = attitude.loop === 'purr';
        const wasPurring = ATTITUDES[previous]?.loop === 'purr';
        if (purring && !wasPurring)
            this._emit({type: 'sound', name: 'purr'});
        else if (wasPurring && !purring)
            this._emit({type: 'hush'});

        const moved = attitude.pose !== this._pose;
        if (moved) {
            const first = this._pose === null;
            this._pose = attitude.pose;
            this._emit({
                type: 'pose', name: attitude.pose,
                seconds: first || this._safe ? 0 : attitude.seconds ?? 0.25,
                ease: attitude.ease ?? 'back',
            });
        }
        if (!this._safe) {
            const waking = (previous === 'sleep' || previous === 'purrAsleep' || previous === 'yarnNap') && AWAKE_GROUNDS.includes(name);
            const entrance = waking ? [{play: 'stretch', after: 250}] : previous === null ? [] : attitude.enter ?? [];
            for (const step of entrance) {
                if (!step.moved || moved)
                    this._later(at + (step.after ?? 0), () => this._play(step.play), at);
            }
            if (attitude.loop) {
                this._loops.add(attitude.loop);
                this._play(attitude.loop);
            }
            if (attitude.burst)
                this._burst(attitude.burst, at);
        }
        if (attitude.then) {
            this._later(at + attitude.then.after, time => {
                this._bubbleAttitude = attitude.then.attitude;
                this._resolve(time);
            }, at);
        }
        this._schedule(at);
    }

    _burst(burst, at) {
        this._play(burst.play);
        if (burst.lasts > 0) {
            this._loops.add(burst.play);
            this._later(at + burst.lasts, () => {
                this._loops.delete(burst.play);
                this._emit({type: 'stop', name: burst.play});
            }, at);
        }
        this._later(at + burst.every, time => this._burst(burst, time), at);
    }

    _gameEnd() {
        return Math.min(this._game.movedAt + this._settings.playIdleStopMs, this._game.startedAt + this._settings.playMaxMs);
    }

    _position(at) {
        const {from, to, startAt, endAt} = this._active();
        return at >= endAt || endAt <= startAt ? to : from + (to - from) * (at - startAt) / (endAt - startAt);
    }

    _height(at) {
        const {fromY, toY, peak, startAt, endAt} = this._active();
        if (at >= endAt || endAt <= startAt)
            return toY;
        const t = (at - startAt) / (endAt - startAt);
        const lift = Math.max(fromY, toY) + peak - (fromY + toY) / 2;
        return fromY + (toY - fromY) * t + (peak > 0 ? 4 * lift * t * (1 - t) : 0);
    }

    _stopGame(at) {
        const game = this._game;
        if (!game)
            return false;
        const x = Math.round(clamp(this._position(at), game.min, game.max));
        const y = this._height(at);
        const ground = this._groundAt(x);
        this._game = null;
        if (game.wall)
            this._emit({type: 'wall', side: null});
        if (game.wall || Math.abs(y - ground) > 0.5)
            this._emit({type: 'leap', x, y: Math.round(ground), seconds: PLAY.dropSeconds, peak: 0});
        this._lastCatches = game.catches;
        this._emit({type: 'played', catches: game.catches, x});
        this._emit({type: 'face', right: false});
        if (this._ground === 'sleep')
            this._ground = 'watch';
        return true;
    }

    _active() {
        return this._game ?? this._yarn;
    }

    _stopYarn(at) {
        const yarn = this._yarn;
        if (!yarn)
            return false;
        const x = Math.round(clamp(this._position(at), yarn.min, yarn.max));
        const y = this._height(at);
        const ground = this._groundAt(x);
        this._forget('game');
        this._yarn = null;
        if (Math.abs(y - ground) > 0.5)
            this._emit({type: 'leap', x, y: Math.round(ground), seconds: PLAY.dropSeconds, peak: 0});
        this._emit({type: 'yarnPlayed', x});
        this._emit({type: 'face', right: false});
        if (this._ground === 'sleep')
            this._ground = 'watch';
        return true;
    }

    _ballRange() {
        const yarn = this._yarn;
        const radius = YARN.radius * yarn.scale;
        return [yarn.edgeLeft + radius, Math.max(yarn.edgeLeft + radius, yarn.edgeRight - radius)];
    }

    _away(x, side) {
        const [low, high] = this._ballRange();
        const room = side > 0 ? high - x : x - low;
        return room < YARN.rollMin ? -side : side;
    }

    _rollBall(from, direction, at, lift = 0) {
        const yarn = this._yarn;
        const distance = YARN.rollMin + this._random() * (YARN.rollMax - YARN.rollMin);
        const ground = {floors: yarn.floors, left: yarn.edgeLeft, right: yarn.edgeRight, scale: yarn.scale};
        const {path, end} = roll(from, {distance, direction, lift}, ground);
        yarn.ball = {x: end.x, y: end.y, until: at + path[path.length - 1][0]};
        this._emit({type: 'ball', path});
    }

    _yarnServe(at) {
        const yarn = this._yarn;
        const here = this._position(at);
        const side = this._away(here, this._random() < 0.5 ? -1 : 1);
        this._rollBall({x: here + side * YARN_PLAY.reach * yarn.scale, y: this._groundAt(here)}, side, at);
        this._later(at + YARN_PLAY.reactionMs, time => this._yarnNext(time), at, 'game');
    }

    _yarnRun(target, side, gait, at, then) {
        const yarn = this._yarn;
        const units = Math.abs(target - this._position(at)) / yarn.scale;
        const pace = gait ?? (units > PLAY.runFrom ? 'run' : 'walk');
        this._strike('stand', 0.14, 'out');
        this._turn(side > 0);
        yarn.phase = 'chase';
        this._go(target, pace, units / PLAY[pace], at, then, then);
    }

    _yarnNext(at) {
        const yarn = this._yarn;
        if (!yarn)
            return;
        this._gait(null);
        yarn.phase = 'idle';
        if (at - yarn.startedAt >= this._settings.yarnAwakeMs) {
            this._yarnNap(at);
            return;
        }
        const here = this._position(at);
        const ball = yarn.ball;
        const side = ball.x >= here ? 1 : -1;
        const target = Math.round(clamp(ball.x - side * YARN_PLAY.reach * yarn.scale, yarn.min, yarn.max));
        if (Math.abs(target - here) >= 2) {
            this._yarnRun(target, side, null, at, time => this._yarnNext(time));
            return;
        }
        this._turn(side > 0);
        if (at < ball.until) {
            this._later(ball.until, time => this._yarnNext(time), at, 'game');
            return;
        }
        if (yarn.bouts > 0 && !yarn.watched && this._random() < YARN_PLAY.watchChance) {
            this._yarnWatch(at);
            return;
        }
        yarn.watched = false;
        yarn.bouts++;
        const pick = this._random();
        if (pick < YARN_PLAY.pounceShare) {
            this._yarnPounce(at);
            return;
        }
        const onTheSpot = 1 - YARN_PLAY.juggleShare - YARN_PLAY.nibbleShare;
        if (pick >= onTheSpot) {
            const juggling = pick < onTheSpot + YARN_PLAY.juggleShare;
            if (this._onTheSpot(juggling ? ['near', 'far'] : ['belly'], at)) {
                if (juggling)
                    this._yarnJuggle(at);
                else
                    this._yarnNibble(at);
                return;
            }
        }
        this._yarnSwat(at);
    }

    _spot(point, at) {
        const yarn = this._yarn;
        const here = this._position(at);
        return {x: here + (yarn.right ? -point[0] : point[0]), y: this._groundAt(here) + point[1]};
    }

    _onTheSpot(names, at) {
        const yarn = this._yarn;
        if (yarn.points === null)
            return false;
        const [low, high] = this._ballRange();
        const floor = this._groundAt(this._position(at));
        const margin = YARN_PLAY.wiggle * yarn.scale;
        const width = YARN.radius * yarn.scale + margin;
        return names.every(name => {
            const spot = this._spot(yarn.points[name], at);
            return [spot.x - margin, spot.x + margin].every(x => x >= low && x <= high) &&
                [spot.x - width, spot.x + width].every(x => this._groundAt(x) === floor);
        });
    }

    _playMs() {
        return YARN_PLAY.playMs[0] + this._random() * (YARN_PLAY.playMs[1] - YARN_PLAY.playMs[0]);
    }

    _ballPath(points, at) {
        const yarn = this._yarn;
        const path = points.map(([ms, x, y]) => [Math.round(ms), tenth(x), tenth(y)]);
        const [ms, x, y] = path[path.length - 1];
        yarn.ball = {x, y, until: at + ms};
        this._emit({type: 'ball', path});
    }

    _glide(from, to, ms) {
        const points = [];
        for (let time = 0; time <= ms; time += YARN_PLAY.strideMs) {
            const share = time / ms;
            points.push([time, from.x + (to.x - from.x) * share, from.y + (to.y - from.y) * share]);
        }
        return points;
    }

    _yarnJuggle(at) {
        const yarn = this._yarn;
        yarn.phase = 'juggle';
        const near = this._spot(yarn.points.near, at);
        const far = this._spot(yarn.points.far, at);
        this._strike('sitPlay', 0.3, 'out');
        this._ballPath(this._glide({x: yarn.ball.x, y: yarn.ball.y}, near, YARN_PLAY.settleMs), at);
        this._later(at + YARN_PLAY.settleMs, time => {
            const strokes = Math.round(this._playMs() / (2 * YARN_PLAY.beatMs));
            const hop = YARN_PLAY.hop * yarn.scale;
            const points = [];
            for (let beat = 0; beat < 2 * strokes; beat++) {
                const [from, to] = beat % 2 === 0 ? [near, far] : [far, near];
                for (let time = 0; time < YARN_PLAY.beatMs; time += YARN_PLAY.strideMs) {
                    const share = time / YARN_PLAY.beatMs;
                    points.push([beat * YARN_PLAY.beatMs + time, from.x + (to.x - from.x) * share, from.y + (to.y - from.y) * share + 4 * hop * share * (1 - share)]);
                }
            }
            const lasts = 2 * strokes * YARN_PLAY.beatMs;
            points.push([lasts, near.x, near.y]);
            this._loops.add('swatUp');
            this._play('swatUp');
            this._ballPath(points, time);
            this._later(time + lasts, end => {
                this._loops.delete('swatUp');
                this._emit({type: 'stop', name: 'swatUp'});
                this._strike('stand', 0.3, 'back');
                const floor = this._groundAt(near.x);
                const fall = [];
                for (let ms = 0; ms <= YARN_PLAY.settleMs; ms += YARN_PLAY.strideMs) {
                    const share = ms / YARN_PLAY.settleMs;
                    fall.push([ms, near.x, near.y + (floor - near.y) * share * share]);
                }
                this._ballPath(fall, end);
                this._later(end + YARN_PLAY.settleMs + YARN_PLAY.reactionMs / 2, next => this._yarnSwat(next), end, 'game');
            }, time, 'game');
        }, at, 'game');
    }

    _yarnNibble(at) {
        const yarn = this._yarn;
        yarn.phase = 'nibble';
        const spot = this._spot(yarn.points.belly, at);
        this._strike('belly', 0.3, 'out');
        const lasts = Math.round(this._playMs() / YARN_PLAY.strideMs) * YARN_PLAY.strideMs;
        const wiggle = YARN_PLAY.wiggle * yarn.scale;
        const points = this._glide({x: yarn.ball.x, y: yarn.ball.y}, spot, YARN_PLAY.settleMs);
        for (let time = YARN_PLAY.strideMs; time <= lasts; time += YARN_PLAY.strideMs)
            points.push([YARN_PLAY.settleMs + time, spot.x + wiggle * Math.sin(2 * Math.PI * time / YARN_PLAY.wiggleMs), spot.y]);
        this._ballPath(points, at);
        this._later(at + YARN_PLAY.settleMs, () => {
            this._loops.add('nibble');
            this._play('nibble');
        }, at, 'game');
        this._later(at + YARN_PLAY.settleMs + lasts, time => {
            this._loops.delete('nibble');
            this._emit({type: 'stop', name: 'nibble'});
            this._strike('stand', 0.3, 'back');
            this._later(time + YARN_PLAY.settleMs, next => this._yarnSwat(next), time, 'game');
        }, at, 'game');
    }

    _yarnSwat(at) {
        const yarn = this._yarn;
        yarn.phase = 'swat';
        const side = yarn.right ? 1 : -1;
        this._strike('stand', 0.14, 'out');
        this._play('swat');
        this._later(at + YARN_PLAY.swatHitMs, time => {
            const lifted = this._random() < YARN_PLAY.liftChance;
            const lift = lifted ? YARN_PLAY.lift[0] + this._random() * (YARN_PLAY.lift[1] - YARN_PLAY.lift[0]) : 0;
            this._rollBall({x: yarn.ball.x, y: yarn.ball.y}, this._away(yarn.ball.x, side), time, lift);
            this._later(time + YARN_PLAY.reactionMs, next => this._yarnNext(next), time, 'game');
        }, at, 'game');
    }

    _yarnPounce(at) {
        const yarn = this._yarn;
        yarn.phase = 'crouch';
        this._strike('crouch', 0.16, 'out');
        this._later(at + PLAY.crouchMs, () => this._play('wiggle'), at, 'game');
        this._later(at + PLAY.crouchMs + PLAY.wiggleMs, time => {
            yarn.phase = 'pounce';
            const side = yarn.right ? 1 : -1;
            this._strike('stand', 0.1, 'out');
            this._play('pounce');
            const landing = Math.round(clamp(yarn.ball.x - side * YARN_PLAY.reach * yarn.scale * 0.4, yarn.min, yarn.max));
            const peak = PLAY.hop * yarn.scale * (this._random() < 1 / 3 ? PLAY.hopHigh : 1);
            this._leap(landing, this._groundAt(landing), peak, PLAY.leapSeconds, time, end => {
                this._rollBall({x: yarn.ball.x, y: yarn.ball.y}, this._away(yarn.ball.x, side), end);
                this._later(end + YARN_PLAY.reactionMs, next => this._yarnNext(next), end, 'game');
            });
        }, at, 'game');
    }

    _yarnWatch(at) {
        const yarn = this._yarn;
        yarn.phase = 'watch';
        yarn.watched = true;
        this._strike('sit', 0.25, 'back');
        this._later(at + 400, () => this._play('tailSwish'), at, 'game');
        const wait = YARN_PLAY.watchMs[0] + this._random() * (YARN_PLAY.watchMs[1] - YARN_PLAY.watchMs[0]);
        this._later(at + wait, time => {
            this._strike('stand', 0.2, 'out');
            this._yarnNext(time);
        }, at, 'game');
    }

    _yarnNap(at) {
        const yarn = this._yarn;
        if (!yarn)
            return;
        const ball = yarn.ball;
        if (at < ball.until) {
            this._later(ball.until, time => this._yarnNap(time), at, 'game');
            return;
        }
        const here = this._position(at);
        const side = ball.x >= here ? 1 : -1;
        const target = Math.round(clamp(ball.x - side * YARN_PLAY.reach * yarn.scale * YARN_PLAY.napReach, yarn.min, yarn.max));
        if (Math.abs(target - here) >= 2) {
            this._yarnRun(target, side, 'walk', at, time => this._yarnNap(time));
            return;
        }
        this._gait(null);
        this._turn(side > 0);
        yarn.phase = 'nap';
        this._resolve(at);
    }

    _strike(pose, seconds, ease) {
        if (this._pose === pose)
            return;
        this._pose = pose;
        this._emit({type: 'pose', name: pose, seconds, ease});
    }

    _gait(name) {
        const game = this._active();
        if (game.gait === name)
            return;
        if (game.gait) {
            this._loops.delete(game.gait);
            this._emit({type: 'stop', name: game.gait});
        }
        game.gait = name;
        if (name) {
            this._loops.add(name);
            this._play(name);
        }
    }

    _turn(right) {
        const game = this._active();
        if (game.right === right)
            return;
        if (game.right !== null)
            this._play('turn');
        game.right = right;
        this._emit({type: 'face', right});
    }

    _go(target, gait, seconds, at, then, next = time => this._chase(time)) {
        const game = this._active();
        const here = this._position(at);
        const y = this._height(at);
        const step = this._step(here, y, target);
        if (step !== null) {
            const direction = Math.sign(target - here);
            const toEdge = Math.abs(step.x - here);
            if (toEdge < 1)
                this._climbStep(step, direction, at, next);
            else
                this._move(step.x, y, gait, toEdge / game.scale / PLAY[gait], at, time => this._climbStep(step, direction, time, next));
            return;
        }
        this._move(target, y, gait, seconds, at, then);
    }

    _move(target, y, gait, seconds, at, then) {
        const game = this._active();
        this._forget('game');
        game.from = this._position(at);
        game.to = target;
        Object.assign(game, {fromY: y, toY: y, peak: 0});
        game.startAt = at;
        game.endAt = at + seconds * 1000;
        this._gait(gait);
        this._emit({type: 'move', x: target, y: Math.round(y), seconds: Math.round(seconds * 1000) / 1000});
        this._later(game.endAt, then, at, 'game');
    }

    _step(here, y, target) {
        const floors = this._active().floors;
        const right = target > here;
        const edges = floors.slice(1)
            .map(floor => ({x: floor.left, to: right ? floor.ground : this._groundAt(floor.left - 0.5)}))
            .filter(edge => (right ? edge.x >= here && edge.x < target : edge.x <= here && edge.x > target))
            .sort((a, b) => Math.abs(a.x - here) - Math.abs(b.x - here));
        return edges.find(edge => Math.abs(edge.to - y) > PLAY.stepMin) ?? null;
    }

    _climbStep(step, direction, at, next = time => this._chase(time)) {
        const game = this._active();
        const scale = game.scale;
        const up = step.to > this._height(at);
        const landing = clamp(step.x + direction * PLAY.stepLand * scale, game.min, game.max);
        game.phase = 'leap';
        this._leap(landing, step.to, (up ? PLAY.stepUpPeak : PLAY.stepDownPeak) * scale,
            up ? PLAY.stepUpSeconds : PLAY.stepDownSeconds, at, time => {
                game.phase = 'idle';
                next(time);
            });
    }

    _halt(at) {
        const game = this._active();
        const here = Math.round(this._position(at));
        const y = this._height(at);
        this._forget('game');
        this._gait(null);
        Object.assign(game, {from: here, to: here, fromY: y, toY: y, peak: 0, startAt: at, endAt: at, phase: 'idle'});
        this._emit({type: 'move', x: here, y: Math.round(y), seconds: 0});
    }

    _floor(x) {
        const floors = this._active().floors;
        return floors.find(floor => x < floor.right) ?? floors[floors.length - 1];
    }

    _groundAt(x) {
        return this._floor(x).ground;
    }

    _topAt(x) {
        return this._floor(x).top;
    }

    _chase(at) {
        const game = this._game;
        if (!game || game.dot === null || ['pounce', 'leap', 'drop', 'slide'].includes(game.phase))
            return;
        const dot = game.dot;
        const scale = game.scale;
        if (game.wall) {
            this._onWall(at);
            return;
        }
        if (dot.y - this._groundAt(dot.x) > this._bigLeap(dot.x)) {
            const nearLeft = dot.x - game.edgeLeft <= PLAY.edge * scale;
            const nearRight = game.edgeRight - dot.x <= PLAY.edge * scale;
            if ((nearLeft || nearRight) && at >= (game.retryAt ?? -Infinity))
                this._toWall(nearLeft ? 'left' : 'right', at);
            else
                this._watch(at);
            return;
        }
        if (game.phase === 'watch')
            this._unwatch(at);
        const here = this._position(at);
        const gap = dot.x - here;
        const reach = PLAY.reach * scale;
        if (game.phase === 'crouch') {
            if (Math.abs(gap) <= PLAY.flee * scale)
                return;
            this._forget('game');
            game.phase = 'idle';
            this._strike('stand', 0.14, 'out');
        }
        const side = gap < 0 ? -1 : 1;
        const target = Math.round(clamp(dot.x - side * reach, game.min, game.max));
        const travel = Math.abs(target - here);
        if (Math.abs(gap) <= reach * 1.15 || (travel < 2 && Math.abs(gap) <= PLAY.flee * scale)) {
            if (game.phase === 'chase' || game.phase === 'towall')
                this._halt(at);
            const caught = game.caught;
            if (caught === null || Math.abs(dot.x - caught.x) > PLAY.same * scale || Math.abs(dot.y - caught.y) > PLAY.same * scale)
                this._crouch(at);
            return;
        }
        if (travel < 2) {
            if (game.phase === 'chase' || game.phase === 'towall')
                this._halt(at);
            return;
        }
        this._turn(side > 0);
        const units = travel / scale;
        const gait = units > PLAY.runFrom || (game.phase === 'chase' && game.gait === 'run') ? 'run' : 'walk';
        game.phase = 'chase';
        this._go(target, gait, units / PLAY[gait], at, time => {
            this._gait(null);
            game.phase = 'idle';
            this._chase(time);
        });
    }

    _bigLeap(x) {
        return Math.min(2 * PLAY.sit * this._game.scale, Math.max(0, this._topAt(x) - this._groundAt(x)));
    }

    _leap(x, y, peak, seconds, at, then) {
        const game = this._active();
        this._forget('game');
        this._gait(null);
        game.from = this._position(at);
        game.fromY = this._height(at);
        Object.assign(game, {to: x, toY: y, peak, startAt: at, endAt: at + seconds * 1000});
        this._emit({type: 'leap', x: Math.round(x), y: Math.round(y), seconds: Math.round(seconds * 1000) / 1000, peak: Math.round(peak)});
        this._later(game.endAt, then, at, 'game');
    }

    _watch(at) {
        const game = this._game;
        if (game.phase !== 'watch') {
            if (game.phase === 'chase' || game.phase === 'towall' || game.phase === 'crouch')
                this._halt(at);
            this._forget('game');
            game.phase = 'watch';
            this._strike('curious', 0.2, 'out');
            this._hope(at);
        }
        this._turn(game.dot.x > this._position(at));
    }

    _hope(at) {
        const game = this._game;
        const wait = PLAY.watchMin + this._random() * (PLAY.watchMax - PLAY.watchMin);
        this._later(at + wait, time => {
            if (this._game !== game || game.phase !== 'watch')
                return;
            game.phase = 'leap';
            this._strike('stand', 0.1, 'out');
            this._play('pounce');
            const here = this._position(time);
            this._leap(here, this._groundAt(here), this._bigLeap(here), PLAY.bigLeapSeconds, time, end => {
                game.phase = 'idle';
                this._chase(end);
            });
        }, at, 'game');
    }

    _unwatch(at) {
        const game = this._game;
        this._forget('game');
        game.phase = 'idle';
        this._strike('stand', 0.14, 'out');
    }

    _toWall(side, at) {
        const game = this._game;
        if (game.phase === 'watch')
            this._unwatch(at);
        const target = side === 'left' ? game.min : game.max;
        const here = this._position(at);
        this._turn(side === 'right');
        if (Math.abs(target - here) >= 2) {
            if (game.phase === 'towall' && Math.abs(game.to - target) < 1)
                return;
            const units = Math.abs(target - here) / game.scale;
            const gait = units > PLAY.runFrom ? 'run' : 'walk';
            game.phase = 'towall';
            this._go(target, gait, units / PLAY[gait], at, time => {
                this._gait(null);
                game.phase = 'idle';
                this._chase(time);
            });
            return;
        }
        if (game.phase === 'chase' || game.phase === 'towall' || game.phase === 'crouch')
            this._halt(at);
        game.wall = side;
        this._emit({type: 'wall', side});
        this._strike('stand', 0.14, 'out');
        this._climb(at);
    }

    _climb(at) {
        const game = this._game;
        const scale = game.scale;
        const wall = this._position(at);
        const ground = this._groundAt(wall);
        const limit = Math.max(ground, Math.min(this._topAt(wall) - PLAY.climbMargin * scale, ground + PLAY.climbMax * scale));
        const target = clamp(game.dot.y - PLAY.reachUp * scale / 2, ground, limit);
        const y = this._height(at);
        if (game.phase === 'climb' && Math.abs(game.toY - target) < 4)
            return;
        if (Math.abs(target - y) < 2) {
            this._cling(at);
            return;
        }
        const here = this._position(at);
        const seconds = Math.abs(target - y) / (PLAY.climb * scale);
        this._forget('game');
        Object.assign(game, {phase: 'climb', from: here, to: here, fromY: y, toY: target, peak: 0, startAt: at, endAt: at + seconds * 1000});
        this._gait('walk');
        this._emit({type: 'climb', y: Math.round(target), seconds: Math.round(seconds * 1000) / 1000});
        this._later(game.endAt, time => {
            this._gait(null);
            this._cling(time);
        }, at, 'game');
    }

    _cling(at) {
        const game = this._game;
        if (game.phase !== 'cling') {
            game.phase = 'cling';
            this._later(at + PLAY.clingMs, time => this._slide(time), at, 'game');
        }
        const dot = game.dot;
        if (dot === null)
            return;
        const scale = game.scale;
        const near = Math.abs(dot.y - this._height(at)) <= PLAY.reachUp * scale;
        const caught = game.caught;
        const fresh = caught === null || Math.abs(dot.x - caught.x) > PLAY.same * scale || Math.abs(dot.y - caught.y) > PLAY.same * scale;
        if (near && fresh) {
            game.catches++;
            game.caught = {x: dot.x, y: dot.y};
        }
    }

    _slide(at) {
        const game = this._game;
        const here = this._position(at);
        const y = this._height(at);
        const ground = this._groundAt(here);
        this._forget('game');
        this._gait(null);
        Object.assign(game, {phase: 'slide', from: here, to: here, fromY: y, toY: ground, peak: 0, startAt: at, endAt: at + PLAY.slideSeconds * 1000});
        this._emit({type: 'climb', y: Math.round(ground), seconds: PLAY.slideSeconds});
        this._later(game.endAt, time => {
            game.wall = null;
            this._emit({type: 'wall', side: null});
            this._later(time + PLAY.landMs, landed => {
                game.phase = 'idle';
                game.retryAt = time + PLAY.retryMs;
                this._chase(landed);
            }, time, 'game');
        }, at, 'game');
    }

    _onWall(at) {
        const game = this._game;
        const dot = game.dot;
        const scale = game.scale;
        const zone = game.wall === 'left' ? dot.x - game.edgeLeft <= PLAY.edge * scale : game.edgeRight - dot.x <= PLAY.edge * scale;
        if (dot.y - this._groundAt(dot.x) > this._bigLeap(dot.x) && zone)
            this._climb(at);
        else
            this._descend(at, time => this._chase(time));
    }

    _descend(at, then) {
        const game = this._game;
        game.wall = null;
        this._emit({type: 'wall', side: null});
        game.phase = 'drop';
        const x = clamp(this._position(at), game.min, game.max);
        this._leap(x, this._groundAt(x), 0, PLAY.dropSeconds, at, time => {
            game.phase = 'idle';
            then(time);
        });
    }

    _crouch(at) {
        const game = this._game;
        game.phase = 'crouch';
        this._strike('crouch', 0.16, 'out');
        this._later(at + PLAY.crouchMs, () => this._play('wiggle'), at, 'game');
        this._later(at + PLAY.crouchMs + PLAY.wiggleMs, time => this._pounce(time), at, 'game');
    }

    _pounce(at) {
        const game = this._game;
        const here = this._position(at);
        const scale = game.scale;
        const dot = game.dot;
        if (dot === null || Math.abs(dot.x - here) > PLAY.flee * scale || dot.y - this._groundAt(dot.x) > this._bigLeap(dot.x)) {
            game.phase = 'idle';
            this._strike('stand', 0.14, 'out');
            this._chase(at);
            return;
        }
        const spot = {x: dot.x, y: dot.y};
        if (spot.x !== here)
            this._turn(spot.x > here);
        game.phase = 'pounce';
        this._strike('stand', 0.1, 'out');
        this._play('pounce');
        const reachUp = PLAY.reachUp * scale;
        const landing = clamp(spot.x, game.min, game.max);
        const landY = this._groundAt(landing);
        const high = Math.max(this._height(at), landY);
        const ground = spot.y - this._groundAt(spot.x) <= reachUp;
        const ceiling = this._topAt(spot.x) > 0 ? this._topAt(spot.x) - high : Infinity;
        let peak;
        let seconds;
        if (ground) {
            peak = Math.max(0, Math.min(PLAY.hop * scale * (this._random() < 1 / 3 ? PLAY.hopHigh : 1), ceiling));
            seconds = PLAY.leapSeconds;
        } else {
            peak = Math.max(0, Math.min(spot.y - high, ceiling));
            seconds = PLAY.leapSeconds + (PLAY.bigLeapSeconds - PLAY.leapSeconds) * (peak / Math.max(1, this._bigLeap(spot.x)));
        }
        const apex = high + peak;
        this._leap(landing, landY, peak, seconds, at, () => {});
        this._later(at + Math.max(PLAY.pounceMs, seconds * 1000), time => {
            const now = game.dot;
            if (ground || (now !== null && Math.abs(now.x - spot.x) <= PLAY.flee * scale && Math.abs(now.y - apex) <= reachUp)) {
                game.catches++;
                game.caught = spot;
            }
            game.phase = 'idle';
            this._chase(time);
        }, at, 'game');
    }

    _emit(command) {
        if (this._safe && command.type !== 'pose')
            return;
        this._commands.push(command);
    }

    _play(name) {
        if (name === 'talk')
            this._spoke = true;
        this._emit({type: 'play', name});
    }

    _idle(name, at) {
        this._played.set(name, at);
        this._play(name === 'ear' ? this._ear() : name);
    }

    _later(time, run, at, tag = null) {
        if (time <= at)
            run(at);
        else
            this._queue.push({at: time, run, tag});
    }

    _forget(tag) {
        this._queue = this._queue.filter(item => item.tag !== tag);
    }

    _ear() {
        return this._random() < 0.5 ? 'earTwitch' : 'earTwitchL';
    }

    _interval(name) {
        const [low, high] = LIFE[ATTITUDES[this._attitude].life][name];
        return Math.round((low + this._random() * (high - low)) * PACE[this._settings.life]);
    }

    _schedule(at) {
        this._timers.clear();
        const life = ATTITUDES[this._attitude]?.life;
        if (!life || this._safe || this._settings.life === 'frozen')
            return;
        for (const name of Object.keys(LIFE[life]))
            this._timers.set(name, at + this._interval(name));
    }
}
