// Le metteur en scène : il décide de la tenue du chat (pose et mouvements) d'après
// ce que le moteur sait des sessions, la bulle montrée et les gestes de Jonas.
//
// Ce que la tenue veut dire, d'un coup d'œil :
//   couché, il dort      rien ne tourne ;
//   assis, éveillé       une session travaille ;
//   en alerte            une session attend Jonas (la pastille est là) ;
//   patte levée          il le dit dans une bulle ; il insiste, puis crie, si ça dure ;
//   il saute             une bonne nouvelle ;
//   oreilles basses      une session a échoué ; s'il se balance, c'est le chat lui-même qui va mal.
//
// Comme le moteur, ce module ne touche à rien : on lui donne l'heure à chaque appel,
// il rend des commandes (drain) et sa prochaine échéance (nextDeadline). Les noms de
// poses et d'animations sont ceux du pantin (skins/<chat>/moves.json).
//
//   {type: 'pose', name, seconds, ease}   changer de pose en `seconds` secondes
//   {type: 'play', name}                  lancer une animation (une boucle tourne jusqu'à « stop »)
//   {type: 'stop', name}                  arrêter une boucle
//
// Et pendant le jeu du laser (play, pointer), où le chat court après un point rouge :
//
//   {type: 'playing'}                     la partie commence (une demande refusée ne rend rien)
//   {type: 'move', x, y, seconds}         aller en `x` (son milieu, en points d'écran), à vitesse constante, au
//                                         sol `y` (hauteur au-dessus du sol le plus bas, 0 sur un seul écran)
//   {type: 'face', right}                 regarder à droite, ou à gauche (son sens habituel)
//   {type: 'played', catches, x}          la partie est finie : ses prises, et où il s'est arrêté

const DEFAULTS = {life: 'vif', dozeMs: 20000, playIdleStopMs: 30000, playMaxMs: 120000};

// Entre deux petits mouvements de repos, en millisecondes : [au plus tôt, au plus tard].
const LIFE = {
    awake: {blink: [2500, 6500], tailSwish: [9000, 22000], ear: [12000, 30000], look: [25000, 60000], headTilt: [40000, 90000]},
    sleep: {snooze: [6500, 10500], ear: [35000, 80000]},
    slow: {blink: [4000, 8000], droop: [14000, 24000]},
    sick: {sway: [9000, 16000]},
};
// « vif » : tel quel ; « calme » : les mêmes mouvements, plus rares ; « fige » : aucun.
const PACE = {vif: 1, calme: 2.5};

const PET_MS = 1500;
const HOVER_GAP_MS = 5000;
// Le jeu du laser, en unités du dessin (par seconde pour les vitesses) : il court
// au-delà de `runFrom`, s'arrête à `reach` du point, ne rebondit pas sur un point qui a
// bougé de moins de `same`, renonce à bondir si le point a filé à plus de `flee`.
const PLAY = {
    run: 600, walk: 220, runFrom: 320, reach: 100, same: 30, flee: 250, crouchMs: 180, wiggleMs: 620, leapSeconds: 0.32, pounceMs: 420,
    // Tout l'écran (28/11/2026), en unités du dessin : hauteur d'un bond ordinaire, et
    // combien plus haut une fois sur trois ; portée verticale d'un bond ; hauteur du chat
    // assis (un grand saut monte jusqu'à deux fois plus) ; zone d'escalade depuis un bord ;
    // marge sous le haut de sa zone (`top` ôte déjà sa taille) ; vitesse d'escalade (unités
    // par seconde). Au mur, sa hauteur est celle de ses pattes de devant : la fenêtre le
    // dessine ainsi (natif/app/src/stage.rs, `cling_support`).
    hop: 60, hopHigh: 1.8, reachUp: 120, sit: 340, edge: 300, climbMargin: 0, climb: 220,
    bigLeapSeconds: 0.75, dropSeconds: 0.3, watchMin: 3000, watchMax: 5000,
    // Plusieurs écrans (01/12/2026) : une marche de plus de `stepMin` points se franchit d'un
    // saut, qui retombe `stepLand` unités au-delà du bord ; sommet et durée vers le bas et
    // vers le haut.
    stepMin: 4, stepLand: 30, stepDownPeak: 20, stepDownSeconds: 0.35, stepUpPeak: 30, stepUpSeconds: 0.45,
    // Un chat ne grimpe pas un mur (demande de Jonas du 01/12/2026) : il monte au plus de
    // `climbMax` unités, s'y tient `clingMs`, glisse jusqu'au sol en `slideSeconds`, et ne
    // retente pas avant `retryMs`.
    climbMax: 260, clingMs: 350, slideSeconds: 0.5, retryMs: 1500,
};
// Un réveil plus en retard que cela (l'ordinateur a dormi) : son mouvement est passé.
const LATE_MS = 2000;

// Chaque tenue : sa pose, ce qu'elle joue en arrivant (« moved » : seulement s'il a
// changé de pose), ce qu'elle répète, sa vie au repos.
const ATTITUDES = {
    sleep: {pose: 'loaf', seconds: 0.45, ease: 'inout', enter: [{play: 'plop', moved: true}], life: 'sleep'},
    watch: {pose: 'sit', life: 'awake'},
    waiting: {pose: 'alert', life: 'awake'},
    pleased: {pose: 'sit', life: 'awake'},
    // Triste parce qu'une session a échoué : « error » tant que la pastille est là,
    // « lament » le temps de le dire. L'abattement ne se joue qu'en le disant : l'état
    // et sa bulle arrivent à moins d'une seconde d'écart, il ne se joue pas deux fois.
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
    // Attrapé par la peau du cou, il pend et se balance ; lâché, il se reçoit aplati.
    held: {pose: 'held', loop: 'dangle', seconds: 0.15, ease: 'out', life: null},
    landed: {pose: 'crouch', seconds: 0.1, ease: 'out', life: null},
};
// Le temps de se recevoir, aplati, avant de reprendre sa tenue.
const LANDING_MS = 250;
// La tenue que prend le chat pour dire une bulle, selon l'humeur que le moteur lui donne.
const BUBBLE_ATTITUDES = {
    attend: 'call', insiste: 'insist', crie: 'scream', erreur: 'lament', content: 'joy', fete: 'party', malade: 'sick',
};
// Les sons : pas plus d'un miaou toutes les cinq secondes, ni d'un « mrrp » ; un « mrrp »
// n'empêche pas le miaou d'une session qui attend juste après.
const MEOW_GAP_MS = 5000;
const CALL_SOUNDS = {attend: 'miaou', insiste: 'miaouLong', crie: 'miaouDouble'};

/**
 * Le son d'une bulle, selon son genre : un miaou quand une session t'attend (plus long
 * quand elle insiste, double quand elle crie), un miaou triste pour une erreur, un
 * « mrrp » pour une fin de tour ou un essai ; rien pour les autres.
 */
export function soundFor(effect) {
    switch (effect?.kind) {
    case 'permission':
    case 'question':
        return CALL_SOUNDS[effect.mood] ?? 'miaou';
    case 'failed':
        return 'miaouTriste';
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

/** Suite de nombres au hasard, rejouable : la même graine donne la même suite. */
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

/** Un terrain de jeu sur lequel on peut compter. */
/** Les sols de plusieurs écrans, s'ils sont bien formés : [{left, right, ground, top}], triés. */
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
    /**
     * @param {object} options
     * @param {object} [options.settings] - `life` (« vif », « calme », « fige ») et `dozeMs`
     * @param {number} [options.seed] - graine du hasard (les essais la fixent)
     * @param {boolean} [options.safe] - mode sans échec : des poses prises d'un coup,
     *     aucun mouvement, aucun réveil pour en lancer
     */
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
        this._carried = false;
        this._landingUntil = null;
        this._lastCatches = 0;
        this._soundAt = {miaou: -Infinity, mrrp: -Infinity};
    }

    /** La tenue en cours : sleep, watch, waiting, pleased, error, sick, speak, call, insist, scream, lament, joy, party, purr, play… */
    get attitude() {
        return this._attitude;
    }

    /** Les prises de la partie en cours, ou de la dernière. */
    get catches() {
        return this._game ? this._game.catches : this._lastCatches;
    }

    configure(settings, at) {
        this._apply(settings);
        if (this._attitude === null)
            return;
        // L'attente avant de se recoucher a pu changer, et le rythme de la vie au repos.
        this._resolve(at);
        this._schedule(at);
    }

    /** L'état rendu par le moteur (Engine.view) vient de changer. */
    view(state, at) {
        this._state = state;
        // Un chat malade ne joue pas.
        if (state?.sick)
            this._stopGame(at);
        this._resolve(at);
    }

    /** Une bulle vient d'être montrée. */
    bubble(effect, at) {
        // Ce qu'il a à dire passe avant le jeu.
        this._stopGame(at);
        this._bubble = effect;
        this._bubbleAttitude = BUBBLE_ATTITUDES[effect?.mood] ?? 'speak';
        const sound = soundFor(effect);
        const family = sound === 'mrrp' ? 'mrrp' : 'miaou';
        if (sound !== null && at - this._soundAt[family] >= MEOW_GAP_MS) {
            this._soundAt[family] = at;
            this._emit({type: 'sound', name: sound});
        }
        this._resolve(at, true);
    }

    /** La bulle `id` n'est plus montrée. */
    bubbleGone(id, at) {
        if (!this._bubble || this._bubble.id !== id)
            return;
        this._bubble = null;
        this._bubbleAttitude = null;
        this._resolve(at);
    }

    /**
     * Le jeu du laser commence (`on`) ou s'arrête. `field` : où se tient le chat (`x`, son
     * milieu, en points d'écran), jusqu'où il peut aller au sol (`min`, `max`), combien de
     * points d'écran vaut une unité du dessin (`scale`) ; et, pour tout l'écran, la hauteur
     * disponible au-dessus du sol (`top`) et les bords de l'écran (`left`, `right`).
     */
    play(on, at, field) {
        if (!on) {
            if (this._stopGame(at))
                this._resolve(at);
            return;
        }
        if (this._game || this._carried || this._safe || this._attitude === null || this._state?.sick || !usable(field))
            return;
        const x = clamp(field.x, field.min, field.max);
        const top = isNumber(field.top) ? Math.max(0, field.top) : 0;
        // Un seul écran : un seul sol, à 0, sous tout le terrain.
        const floors = validFloors(field) ?? [{left: -Infinity, right: Infinity, ground: 0, top}];
        const ground = (floors.find(floor => x < floor.right) ?? floors[floors.length - 1]).ground;
        this._game = {
            min: field.min, max: field.max, scale: field.scale, top, floors,
            edgeLeft: isNumber(field.left) ? Math.min(field.left, field.min) : field.min,
            edgeRight: isNumber(field.right) ? Math.max(field.right, field.max) : field.max,
            // Son déplacement en cours : de (`from`, `fromY`) à (`to`, `toY`), entre `startAt`
            // et `endAt`, avec un saut de `peak` au-dessus du plus haut des deux bouts. Les
            // hauteurs sont mesurées au-dessus du sol le plus bas.
            from: x, to: x, fromY: ground, toY: ground, peak: 0, startAt: at, endAt: at,
            right: null, gait: null, dot: null, caught: null, phase: 'idle', wall: null,
            catches: 0, startedAt: at, movedAt: at,
        };
        this._petUntil = null;
        this._emit({type: 'playing'});
        this._resolve(at);
    }

    /**
     * Le point rouge est en `x` (points d'écran) et à `y` points au-dessus du sol le plus bas ;
     * ou nulle part (`x` nul) : il a quitté l'écran de jeu.
     */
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

    /**
     * Attrapé par la main de Jonas (`on`), ou lâché : il pend, suspendu par la nuque ; lâché,
     * il se reçoit aplati, puis reprend sa tenue. Le voyage le réveille.
     */
    carry(on, at) {
        if (on) {
            if (this._carried)
                return;
            this._stopGame(at);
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

    /** Un geste de Jonas sur le chat : « pet » (caresse), « hover » (survol). */
    gesture(type, at) {
        // Pendant le jeu, la souris est le point rouge ; porté, il ne sent que la main.
        if (this._game || this._carried)
            return;
        if (type === 'pet') {
            this._petUntil = at + PET_MS;
            this._resolve(at);
        } else if (type === 'hover') {
            if (this._safe || this._bubble || this._petUntil !== null)
                return;
            const life = ATTITUDES[this._attitude]?.life;
            const move = life === 'awake' ? 'headTilt' : life === 'sleep' ? 'ear' : null;
            // Pas deux fois de suite, que la dernière vienne d'un survol ou du chat lui-même.
            if (move === null || at - (this._played.get(move) ?? -Infinity) < HOVER_GAP_MS)
                return;
            this._idle(move, at);
            // Le même mouvement, qu'il allait faire de lui-même, est repoussé d'autant.
            if (this._timers.has(move))
                this._timers.set(move, at + this._interval(move));
        }
    }

    /** L'heure a tourné : joue ce qui est dû. */
    tick(at) {
        // Une partie finit d'elle-même : quand le point ne bouge plus, ou qu'elle a assez duré.
        if (this._game && at >= this._gameEnd() && this._stopGame(at))
            this._resolve(at);
        if (this._petUntil !== null && at >= this._petUntil) {
            this._petUntil = null;
            // La main partie, l'attente avant de se recoucher repart de zéro.
            if (this._calmAt !== null)
                this._calmAt = at;
            this._resolve(at);
        }
        const doze = this._dozeAt();
        if (doze !== null && at >= doze)
            this._resolve(at);
        // Ce qui est dû dans la file ; une action peut en programmer une autre.
        for (let guard = 0; guard < 200; guard++) {
            const due = this._queue.findIndex(item => item.at <= at);
            if (due < 0)
                break;
            const [item] = this._queue.splice(due, 1);
            item.run(at);
        }
        // Les petits mouvements de repos.
        for (const [name, time] of [...this._timers]) {
            if (time > at)
                continue;
            // Très en retard, ils partiraient tous ensemble : un mouvement manqué ne se rattrape pas.
            if (at - time <= LATE_MS)
                this._idle(name, at);
            this._timers.set(name, at + this._interval(name));
        }
    }

    /** Les commandes à exécuter, dans l'ordre. */
    drain() {
        const commands = this._commands;
        this._commands = [];
        return commands;
    }

    /** Heure du prochain réveil utile, ou null si rien n'est prévu. */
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

    // ───────────────────────────── choix de la tenue ─────────────────────────────

    _apply(settings) {
        const life = settings?.life;
        this._settings.life = life === 'calme' || life === 'fige' ? life : 'vif';
        const doze = settings?.dozeMs;
        this._settings.dozeMs = typeof doze === 'number' && doze >= 0 ? doze : DEFAULTS.dozeMs;
        for (const key of ['playIdleStopMs', 'playMaxMs'])
            this._settings[key] = isNumber(settings?.[key]) && settings[key] > 0 ? settings[key] : DEFAULTS[key];
    }

    /** La tenue de fond, hors bulle et hors caresse, d'après l'état des sessions. */
    _wanted() {
        const state = this._state;
        if (!state)
            return 'sleep';
        if (state.sick)
            return 'sick';
        if (state.badge) {
            if (state.mood === 'erreur')
                return 'error';
            return state.mood === 'content' ? 'pleased' : 'waiting';
        }
        const active = (state.sessions ?? []).some(session => ACTIVE_STATES.includes(session.state));
        return active ? 'watch' : 'sleep';
    }

    /** L'heure à laquelle il se recouchera si le calme dure, ou null : rien à attendre, ou une main le retient. */
    _dozeAt() {
        return this._calmAt === null || this._petUntil !== null ? null : this._calmAt + this._settings.dozeMs;
    }

    /** Choisit la tenue qui convient à l'instant `at` et y passe si elle a changé. */
    _resolve(at, restart = false) {
        let ground = this._wanted();
        // Il ne se recouche pas dès que le travail s'arrête : il attend que le calme dure,
        // et jamais sous la main qui le caresse.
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
        else if (this._petUntil !== null)
            attitude = ground === 'sleep' ? 'purrAsleep' : 'purr';
        else if (this._bubble)
            attitude = this._bubbleAttitude;
        // Une nouvelle bulle se redit, même si la tenue ne change pas.
        if (attitude !== this._attitude || (restart && this._bubble && attitude === this._bubbleAttitude))
            this._enter(attitude, at);
    }

    _enter(name, at) {
        const previous = this._attitude;
        const attitude = ATTITUDES[name];
        this._attitude = name;
        this._queue = [];
        // Il se tait : la bouche qui parle n'a pas sa place sur une autre tenue.
        if (this._spoke)
            this._emit({type: 'stop', name: 'talk'});
        this._spoke = false;
        for (const loop of this._loops)
            this._emit({type: 'stop', name: loop});
        this._loops.clear();
        // Le ronron s'entend tant qu'il ronronne, éveillé ou endormi.
        const purring = attitude.loop === 'purr';
        const wasPurring = ATTITUDES[previous]?.loop === 'purr';
        if (purring && !wasPurring)
            this._emit({type: 'sound', name: 'ronron'});
        else if (wasPurring && !purring)
            this._emit({type: 'hush'});

        const moved = attitude.pose !== this._pose;
        if (moved) {
            // Au tout premier appel, le chat est déjà dans sa pose : pas de glissement.
            const first = this._pose === null;
            this._pose = attitude.pose;
            this._emit({
                type: 'pose', name: attitude.pose,
                seconds: first || this._safe ? 0 : attitude.seconds ?? 0.25,
                ease: attitude.ease ?? 'back',
            });
        }
        if (!this._safe) {
            // Il s'étire en se réveillant, sauf s'il a tout de suite quelque chose à dire.
            const waking = (previous === 'sleep' || previous === 'purrAsleep') && AWAKE_GROUNDS.includes(name);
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

    /** Un appel répété : la patte s'agite un moment, se repose, recommence. */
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

    // ───────────────────────────── le jeu du laser ─────────────────────────────

    /** L'heure à laquelle la partie finira d'elle-même. */
    _gameEnd() {
        return Math.min(this._game.movedAt + this._settings.playIdleStopMs, this._game.startedAt + this._settings.playMaxMs);
    }

    _position(at) {
        const {from, to, startAt, endAt} = this._game;
        return at >= endAt || endAt <= startAt ? to : from + (to - from) * (at - startAt) / (endAt - startAt);
    }

    /** Sa hauteur au-dessus du sol : en ligne droite d'un bout à l'autre, plus l'arc d'un saut. */
    _height(at) {
        const {fromY, toY, peak, startAt, endAt} = this._game;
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
        // Accroché au mur ou en l'air : il redescend d'abord.
        if (game.wall)
            this._emit({type: 'wall', side: null});
        if (game.wall || Math.abs(y - ground) > 0.5)
            this._emit({type: 'leap', x, y: Math.round(ground), seconds: PLAY.dropSeconds, peak: 0});
        this._lastCatches = game.catches;
        this._emit({type: 'played', catches: game.catches, x});
        this._emit({type: 'face', right: false});
        // Il vient de courir : il ne se recouche pas dans la seconde.
        if (this._ground === 'sleep')
            this._ground = 'watch';
        return true;
    }

    /** Pendant le jeu, il change de pose sans changer de tenue. */
    _strike(pose, seconds, ease) {
        if (this._pose === pose)
            return;
        this._pose = pose;
        this._emit({type: 'pose', name: pose, seconds, ease});
    }

    _gait(name) {
        const game = this._game;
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
        const game = this._game;
        if (game.right === right)
            return;
        // Au premier pas de la partie, on dit son sens sans qu'il ait à se retourner.
        if (game.right !== null)
            this._play('turn');
        game.right = right;
        this._emit({type: 'face', right});
    }

    /**
     * Il part de là où il est, vers `target`, à l'allure `gait` ; `then` est appelé à l'arrivée.
     * Une marche sur le chemin (un autre écran, un autre sol) : il court jusqu'au bord, la
     * franchit d'un saut, puis reprend sa poursuite là où il a atterri.
     */
    _go(target, gait, seconds, at, then) {
        const game = this._game;
        const here = this._position(at);
        const y = this._height(at);
        const step = this._step(here, y, target);
        if (step !== null) {
            const direction = Math.sign(target - here);
            const toEdge = Math.abs(step.x - here);
            if (toEdge < 1)
                this._climbStep(step, direction, at);
            else
                this._move(step.x, y, gait, toEdge / game.scale / PLAY[gait], at, time => this._climbStep(step, direction, time));
            return;
        }
        this._move(target, y, gait, seconds, at, then);
    }

    /** Une course au sol, à la hauteur `y`, jusqu'en `target`. */
    _move(target, y, gait, seconds, at, then) {
        const game = this._game;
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

    /**
     * La première marche entre `here` et `target`, pour un chat à la hauteur `y` : le bord
     * (`x`) et le sol au-delà (`to`) ; ou null.
     */
    _step(here, y, target) {
        const floors = this._game.floors;
        const right = target > here;
        const edges = floors.slice(1)
            .map(floor => ({x: floor.left, to: right ? floor.ground : this._groundAt(floor.left - 0.5)}))
            .filter(edge => (right ? edge.x >= here && edge.x < target : edge.x <= here && edge.x > target))
            .sort((a, b) => Math.abs(a.x - here) - Math.abs(b.x - here));
        return edges.find(edge => Math.abs(edge.to - y) > PLAY.stepMin) ?? null;
    }

    /** Il saute la marche, dans le sens `direction`, puis reprend sa poursuite. */
    _climbStep(step, direction, at) {
        const game = this._game;
        const scale = game.scale;
        const up = step.to > this._height(at);
        const landing = clamp(step.x + direction * PLAY.stepLand * scale, game.min, game.max);
        game.phase = 'leap';
        this._leap(landing, step.to, (up ? PLAY.stepUpPeak : PLAY.stepDownPeak) * scale,
            up ? PLAY.stepUpSeconds : PLAY.stepDownSeconds, at, time => {
                game.phase = 'idle';
                this._chase(time);
            });
    }

    /** Il s'arrête où il est (au sol où il court). */
    _halt(at) {
        const game = this._game;
        const here = Math.round(this._position(at));
        const y = this._height(at);
        this._forget('game');
        this._gait(null);
        Object.assign(game, {from: here, to: here, fromY: y, toY: y, peak: 0, startAt: at, endAt: at, phase: 'idle'});
        this._emit({type: 'move', x: here, y: Math.round(y), seconds: 0});
    }

    /** Le sol sous `x` : son segment (le plus proche hors de tout écran). */
    _floor(x) {
        const floors = this._game.floors;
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
        // Trop haut pour un saut : près d'un bord, il grimpe ; ailleurs, il regarde.
        if (dot.y - this._groundAt(dot.x) > this._bigLeap(dot.x)) {
            const nearLeft = dot.x - game.edgeLeft <= PLAY.edge * scale;
            const nearRight = game.edgeRight - dot.x <= PLAY.edge * scale;
            // Il vient de glisser : il regarde un moment avant de réessayer.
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
            // Le point file pendant qu'il se prépare : il renonce et repart à sa poursuite.
            if (Math.abs(gap) <= PLAY.flee * scale)
                return;
            this._forget('game');
            game.phase = 'idle';
            this._strike('stand', 0.14, 'out');
        }
        const side = gap < 0 ? -1 : 1;
        const target = Math.round(clamp(dot.x - side * reach, game.min, game.max));
        const travel = Math.abs(target - here);
        // À portée de patte ; ou au bout de son terrain, le point juste au-delà.
        if (Math.abs(gap) <= reach * 1.15 || (travel < 2 && Math.abs(gap) <= PLAY.flee * scale)) {
            if (game.phase === 'chase' || game.phase === 'towall')
                this._halt(at);
            // Un point déjà attrapé, et qui n'a pas bougé, ne se rattrape pas.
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
        // Lancé à la course, il ne repasse pas au pas pour les derniers mètres.
        const gait = units > PLAY.runFrom || (game.phase === 'chase' && game.gait === 'run') ? 'run' : 'walk';
        game.phase = 'chase';
        this._go(target, gait, units / PLAY[gait], at, time => {
            this._gait(null);
            game.phase = 'idle';
            this._chase(time);
        });
    }

    /** La hauteur la plus grande d'un saut depuis le sol sous `x` : deux fois sa taille assis, et pas plus haut que l'écran. */
    _bigLeap(x) {
        return Math.min(2 * PLAY.sit * this._game.scale, Math.max(0, this._topAt(x) - this._groundAt(x)));
    }

    /** Un saut, de là où il est jusqu'à (`x`, `y`), avec un arc de `peak` points. */
    _leap(x, y, peak, seconds, at, then) {
        const game = this._game;
        this._forget('game');
        this._gait(null);
        game.from = this._position(at);
        game.fromY = this._height(at);
        Object.assign(game, {to: x, toY: y, peak, startAt: at, endAt: at + seconds * 1000});
        this._emit({type: 'leap', x: Math.round(x), y: Math.round(y), seconds: Math.round(seconds * 1000) / 1000, peak: Math.round(peak)});
        this._later(game.endAt, then, at, 'game');
    }

    /** Point trop haut au milieu de l'écran : il s'assoit, le regarde, et tente sa chance. */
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

    /** Dans 3 à 5 s, un grand saut qui n'atteindra pas le point ; puis il regarde de nouveau. */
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

    /** Il court au bord de son terrain, s'y accroche, et grimpe. */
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

    /** Accroché au bord : il monte (ou descend) jusqu'à avoir le point à portée de patte. */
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

    /** Arrêté au mur : le point à portée, il l'attrape ; un instant après, il glisse. */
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

    /** Il ne tient pas : il glisse le long du bord jusqu'au sol, pattes immobiles, puis lâche. */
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
            game.phase = 'idle';
            game.retryAt = time + PLAY.retryMs;
            this._chase(time);
        }, at, 'game');
    }

    /** Le point a bougé pendant qu'il est au mur : il grimpe encore, ou redescend. */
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

    /** Il lâche le mur et se laisse retomber au sol. */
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

    /** Il s'aplatit, remue l'arrière-train, puis bondit. */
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
        // Le plus haut des deux bouts du saut : le sommet se mesure au-dessus de lui.
        const high = Math.max(this._height(at), landY);
        const ground = spot.y - this._groundAt(spot.x) <= reachUp;
        const ceiling = this._topAt(spot.x) > 0 ? this._topAt(spot.x) - high : Infinity;
        let peak;
        let seconds;
        if (ground) {
            // Une fois sur trois, un bond plus haut, pour le plaisir.
            peak = Math.max(0, Math.min(PLAY.hop * scale * (this._random() < 1 / 3 ? PLAY.hopHigh : 1), ceiling));
            seconds = PLAY.leapSeconds;
        } else {
            // Un grand saut : le sommet au niveau du point.
            peak = Math.max(0, Math.min(spot.y - high, ceiling));
            seconds = PLAY.leapSeconds + (PLAY.bigLeapSeconds - PLAY.leapSeconds) * (peak / Math.max(1, this._bigLeap(spot.x)));
        }
        const apex = high + peak;
        this._leap(landing, landY, peak, seconds, at, () => {});
        this._later(at + Math.max(PLAY.pounceMs, seconds * 1000), time => {
            // Au sol, le point est attrapé ; en hauteur, s'il est encore là au sommet du saut.
            const now = game.dot;
            if (ground || (now !== null && Math.abs(now.x - spot.x) <= PLAY.flee * scale && Math.abs(now.y - apex) <= reachUp)) {
                game.catches++;
                game.caught = spot;
            }
            game.phase = 'idle';
            // Le point a pu repartir pendant le bond.
            this._chase(time);
        }, at, 'game');
    }

    // ───────────────────────────── rouages ─────────────────────────────

    _emit(command) {
        // En mode sans échec, des poses et rien d'autre.
        if (this._safe && command.type !== 'pose')
            return;
        this._commands.push(command);
    }

    _play(name) {
        if (name === 'talk')
            this._spoke = true;
        this._emit({type: 'play', name});
    }

    /** Un petit mouvement de repos : « ear » remue une oreille ou l'autre. */
    _idle(name, at) {
        this._played.set(name, at);
        this._play(name === 'ear' ? this._ear() : name);
    }

    /** Programme `run` à l'heure `time` ; tout de suite si c'est maintenant. `tag` : pour pouvoir l'oublier. */
    _later(time, run, at, tag = null) {
        if (time <= at)
            run(at);
        else
            this._queue.push({at: time, run, tag});
    }

    /** Oublie ce qui était programmé sous cette étiquette. */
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

    /** (Re)programme les petits mouvements de repos de la tenue en cours. */
    _schedule(at) {
        this._timers.clear();
        const life = ATTITUDES[this._attitude]?.life;
        if (!life || this._safe || this._settings.life === 'fige')
            return;
        for (const name of Object.keys(LIFE[life]))
            this._timers.set(name, at + this._interval(name));
    }
}
