// Le metteur en scène : de l'état des sessions aux poses et aux mouvements du chat.
import {assert, test} from './harness.js';
import {readText} from './env.js';
import {Director, soundFor} from '../../core/director.js';

const SOUND_NAMES = ['miaou', 'miaouLong', 'miaouDouble', 'miaouTriste', 'mrrp', 'ronron'];
const MOVES = JSON.parse(readText(import.meta.url, '../../skins/poli/moves.json'));
const T0 = 1_800_000_000_000;
const DOZE = 20000;

const state = (sessions, badge = null, mood = 'calme', extra = {}) =>
    ({sessions: sessions.map(name => ({state: name})), badge, mood, sick: false, ...extra});
const CALM = state([]);
const WORKING = state(['busy']);
const WAITING = state(['permission'], {count: 1, tone: 'urgent'}, 'attend');
const FINISHED = state(['done'], {count: 1, tone: 'info'}, 'content');
const FAILED = state(['failed'], {count: 1, tone: 'urgent'}, 'erreur');

function newDirector(settings = {}, seed = 7) {
    return new Director({settings: {life: 'vif', dozeMs: DOZE, ...settings}, seed});
}

/** Avance jusqu'à `until` en réveillant le metteur en scène à chacune de ses échéances. */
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

test('sans session au travail, le chat dort', () => {
    const director = newDirector();
    director.view(CALM, T0);
    const commands = director.drain();
    assert.deepEqual(poses(commands), ['loaf']);
    assert.equal(commands[0].seconds, 0, 'au démarrage, il est déjà couché');
    assert.equal(director.attitude, 'sleep');
});

test('le même état répété ne redonne aucune commande', () => {
    const director = newDirector();
    director.view(CALM, T0);
    director.drain();
    director.view(CALM, T0 + 10);
    director.view(state([]), T0 + 20);
    assert.deepEqual(director.drain(), []);
});

test('une session au travail le réveille : il s\'assoit et s\'étire', () => {
    const director = newDirector();
    director.view(CALM, T0);
    director.drain();
    director.view(WORKING, T0 + 5000);
    const commands = advance(director, T0 + 6000);
    assert.deepEqual(poses(commands), ['sit']);
    assert.ok(plays(commands).includes('stretch'), plays(commands).join());
    assert.equal(director.attitude, 'watch');
});

test('il attend que le calme dure avant de se recoucher', () => {
    const director = newDirector();
    director.view(WORKING, T0);
    director.drain();
    director.view(CALM, T0 + 1000);
    assert.deepEqual(poses(advance(director, T0 + 1000 + DOZE - 1)), [], 'pas encore');
    const commands = advance(director, T0 + 1000 + DOZE + 500);
    assert.deepEqual(poses(commands), ['loaf']);
    assert.ok(plays(commands).includes('plop'));
});

test('si le travail reprend avant, il reste assis', () => {
    const director = newDirector();
    director.view(WORKING, T0);
    director.view(CALM, T0 + 1000);
    director.view(WORKING, T0 + 5000);
    assert.deepEqual(poses(advance(director, T0 + 3 * DOZE)).filter(pose => pose === 'loaf'), []);
});

test('une session qui l\'attend : il se tient en alerte', () => {
    const director = newDirector();
    director.view(WAITING, T0);
    assert.deepEqual(poses(director.drain()), ['alert']);
    assert.equal(director.attitude, 'waiting');
});

test('une bulle de demande : patte levée, il appelle, puis recommence de temps en temps', () => {
    const director = newDirector();
    director.view(WAITING, T0);
    director.drain();
    director.bubble({id: 1, kind: 'permission', mood: 'attend'}, T0 + 100);
    const first = advance(director, T0 + 1500);
    assert.deepEqual(poses(first), ['wave']);
    assert.ok(plays(first).includes('waving') && plays(first).includes('talk'), plays(first).join());
    const next = advance(director, T0 + 3000);
    assert.ok(stops(next).includes('waving'), 'il baisse la patte entre deux appels');
    const later = advance(director, T0 + 12000);
    assert.ok(plays(later).includes('waving'), 'il rappelle');

    director.bubbleGone(1, T0 + 12500);
    const after = director.drain();
    assert.deepEqual(poses(after), ['alert'], 'la bulle partie, il reste en alerte');
    assert.equal(count(plays(advance(director, T0 + 60000)), 'waving'), 0, 'plus d\'appel sans bulle');
});

test('la fermeture d\'une autre bulle que celle montrée est ignorée', () => {
    const director = newDirector();
    director.view(WAITING, T0);
    director.bubble({id: 4, kind: 'permission', mood: 'attend'}, T0);
    director.drain();
    director.bubbleGone(3, T0 + 100);
    assert.deepEqual(director.drain(), []);
    assert.equal(director.attitude, 'call');
});

test('il insiste, puis crie', () => {
    const director = newDirector();
    director.view(WAITING, T0);
    director.bubble({id: 1, kind: 'permission', mood: 'insiste'}, T0);
    const insist = advance(director, T0 + 1000);
    assert.deepEqual(poses(insist), ['alert', 'wave']);
    assert.ok(plays(insist).includes('hop'));
    director.bubble({id: 2, kind: 'permission', mood: 'crie'}, T0 + 2000);
    const scream = advance(director, T0 + 6000);
    assert.deepEqual(poses(scream), ['scream']);
    assert.ok(count(plays(scream), 'shake') >= 2, 'il s\'agite plusieurs fois');
});

test('une bonne nouvelle : il saute de joie, puis se rassoit pour la dire', () => {
    const director = newDirector();
    director.view(FINISHED, T0);
    director.drain();
    director.bubble({id: 1, kind: 'done', mood: 'content'}, T0);
    const commands = advance(director, T0 + 3000);
    assert.deepEqual(poses(commands), ['happy', 'sit']);
    assert.ok(plays(commands).includes('hop') && plays(commands).includes('talk'));
    director.bubbleGone(1, T0 + 9000);
    assert.deepEqual(poses(director.drain()), [], 'déjà assis');
    assert.equal(director.attitude, 'pleased');
});

test('une session en échec : il est triste', () => {
    const director = newDirector();
    director.view(FAILED, T0);
    director.bubble({id: 1, kind: 'failed', mood: 'erreur'}, T0 + 10);
    const commands = advance(director, T0 + 1000);
    assert.deepEqual(poses(commands), ['sad']);
    assert.ok(plays(commands).includes('droop'));
});

test('malade, il se balance tristement de temps en temps et ne fait rien d\'autre', () => {
    const director = newDirector();
    director.view({...CALM, sick: true}, T0);
    const commands = advance(director, T0 + 120000);
    assert.deepEqual(poses(commands), ['sad']);
    assert.deepEqual([...new Set(plays(commands))], ['sway']);
    const sways = count(plays(commands), 'sway');
    assert.ok(sways >= 5 && sways <= 14, `balancements en deux minutes : ${sways}`);
    assert.deepEqual(stops(commands), [], 'un balancement se finit tout seul : rien ne tourne en boucle');
    assert.ok(!MOVES.animations.sway.loop, 'lancé de temps en temps, « sway » ne doit pas être une boucle');
    director.view(WORKING, T0 + 121000);
    assert.equal(count(plays(advance(director, T0 + 240000)), 'sway'), 0, 'guéri, il ne se balance plus');
});

test('malade et vie « fige » : la pose triste, sans un mouvement', () => {
    const director = newDirector({life: 'fige'});
    director.view({...CALM, sick: true}, T0);
    const commands = advance(director, T0 + 120000);
    assert.deepEqual(poses(commands), ['sad']);
    assert.deepEqual(plays(commands), []);
    assert.equal(director.nextDeadline(), null);
});

test('éveillé et au repos, il cligne des yeux et remue la queue', () => {
    const director = newDirector();
    director.view(WORKING, T0);
    const commands = advance(director, T0 + 60000);
    assert.deepEqual(poses(commands), ['sit']);
    assert.ok(count(plays(commands), 'blink') >= 6, `clignements : ${count(plays(commands), 'blink')}`);
    assert.ok(count(plays(commands), 'tailSwish') >= 2, plays(commands).join());
    assert.equal(count(plays(commands), 'snooze'), 0);
});

test('endormi, il respire et ne cligne pas', () => {
    const director = newDirector();
    director.view(CALM, T0);
    const commands = advance(director, T0 + 60000);
    assert.ok(count(plays(commands), 'snooze') >= 4, plays(commands).join());
    assert.equal(count(plays(commands), 'blink'), 0);
});

test('vie « fige » : au repos plus rien ne bouge et rien n\'est programmé', () => {
    const director = newDirector({life: 'fige'});
    director.view(WORKING, T0);
    director.drain();
    assert.equal(director.nextDeadline(), null);
    assert.deepEqual(advance(director, T0 + 600000), []);
    director.bubble({id: 1, kind: 'permission', mood: 'attend'}, T0 + 600001);
    assert.ok(plays(director.drain()).includes('waving'), 'les signaux utiles restent');
});

test('vie « calme » : les mêmes mouvements, bien moins souvent', () => {
    const lively = newDirector({life: 'vif'});
    const quiet = newDirector({life: 'calme'});
    lively.view(WORKING, T0);
    quiet.view(WORKING, T0);
    const many = count(plays(advance(lively, T0 + 600000)), 'blink');
    const few = count(plays(advance(quiet, T0 + 600000)), 'blink');
    assert.ok(few > 5 && few * 2 <= many, `${few} contre ${many}`);
});

test('un réglage de vie inconnu vaut « vif »', () => {
    const director = newDirector({life: 'turbo'});
    director.view(WORKING, T0);
    assert.ok(count(plays(advance(director, T0 + 60000)), 'blink') >= 6);
});

test('configure change la vie à chaud', () => {
    const director = newDirector();
    director.view(WORKING, T0);
    advance(director, T0 + 10000);
    director.configure({life: 'fige', dozeMs: DOZE}, T0 + 10000);
    assert.deepEqual(plays(advance(director, T0 + 300000)), []);
    director.configure({life: 'vif', dozeMs: DOZE}, T0 + 300000);
    assert.ok(plays(advance(director, T0 + 330000)).includes('blink'));
});

test('une caresse : il ronronne, puis reprend sa place', () => {
    const director = newDirector();
    director.view(WORKING, T0);
    director.drain();
    director.gesture('pet', T0 + 1000);
    const start = director.drain();
    assert.deepEqual(poses(start), ['happy']);
    assert.deepEqual(plays(start), ['purr']);
    director.gesture('pet', T0 + 1800);
    assert.deepEqual(director.drain(), [], 'la caresse continue');
    const end = advance(director, T0 + 4000);
    assert.ok(stops(end).includes('purr'));
    assert.deepEqual(poses(end), ['sit']);
});

test('caressé dans son sommeil, il ronronne sans se lever', () => {
    const director = newDirector();
    director.view(CALM, T0);
    director.drain();
    director.gesture('pet', T0 + 1000);
    const commands = director.drain();
    assert.deepEqual(poses(commands), []);
    assert.deepEqual(plays(commands), ['purr']);
});

test('survolé, il penche la tête ; endormi, il remue une oreille', () => {
    const awake = newDirector({life: 'fige'});
    awake.view(WORKING, T0);
    awake.drain();
    awake.gesture('hover', T0 + 1000);
    assert.deepEqual(plays(awake.drain()), ['headTilt']);
    awake.gesture('hover', T0 + 2000);
    assert.deepEqual(awake.drain(), [], 'pas deux fois de suite');
    awake.gesture('hover', T0 + 9000);
    assert.deepEqual(plays(awake.drain()), ['headTilt']);

    const asleep = newDirector({life: 'fige'});
    asleep.view(CALM, T0);
    asleep.drain();
    asleep.gesture('hover', T0 + 1000);
    assert.match(plays(asleep.drain()).join(), /^earTwitch/);
});

// ── défauts trouvés à la relecture du 25/11 ────────────────────────────────

test('la bulle qui suit de près l\'échec ne rejoue pas l\'abattement', () => {
    const director = newDirector({life: 'fige'});
    director.view(WORKING, T0);
    director.view(FAILED, T0 + 5000);
    const before = advance(director, T0 + 5600);
    director.bubble({id: 1, kind: 'failed', mood: 'erreur'}, T0 + 5700);
    const after = advance(director, T0 + 8000);
    assert.deepEqual(poses([...before, ...after]), ['sit', 'sad']);
    assert.equal(count(plays([...before, ...after]), 'droop'), 1, plays([...before, ...after]).join());
});

test('une deuxième bulle de la même humeur se redit', () => {
    const director = newDirector({life: 'fige'});
    director.view(WAITING, T0);
    director.bubble({id: 1, kind: 'permission', mood: 'attend'}, T0);
    const first = advance(director, T0 + 1000);
    director.bubble({id: 2, kind: 'question', mood: 'attend'}, T0 + 10000);
    const second = advance(director, T0 + 11000);
    assert.equal(count(plays(first), 'talk'), 1);
    assert.equal(count(plays(second), 'talk'), 1, 'il le redit');
    assert.deepEqual(poses(second), [], 'sans changer de pose');
});

test('caressé dans son sommeil, il ne se recouche pas : il n\'a pas bougé', () => {
    const director = newDirector({life: 'fige'});
    director.view(CALM, T0);
    director.drain();
    director.gesture('pet', T0 + 1000);
    const commands = advance(director, T0 + 5000);
    assert.equal(director.attitude, 'sleep');
    assert.deepEqual(poses(commands), []);
    assert.deepEqual(plays(commands), ['purr']);
    assert.deepEqual(stops(commands), ['purr']);
});

test('caressé, il ne se couche pas : l\'attente reprend quand la main s\'en va', () => {
    const director = newDirector({life: 'fige', dozeMs: 1000});
    director.view(WORKING, T0);
    director.view(CALM, T0 + 100);
    director.gesture('pet', T0 + 200);
    const petted = advance(director, T0 + 1699);
    assert.deepEqual(poses(petted), ['sit', 'happy'], 'le délai est passé, mais la main est encore là');
    const released = advance(director, T0 + 2699);
    assert.deepEqual(poses(released), ['sit'], 'la main partie, il se rassoit et attend de nouveau');
    const asleep = advance(director, T0 + 2700);
    assert.deepEqual(poses(asleep), ['loaf']);
    assert.ok(plays(asleep).includes('plop'), plays(asleep).join());
});

/** Heure du premier mouvement `name` que la vie au repos lance d'elle-même. */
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
    throw new Error(`jamais de ${name}`);
}

test('survolé juste avant de pencher la tête de lui-même, il ne la penche qu\'une fois', () => {
    const due = firstIdle('headTilt', WORKING);
    const director = newDirector();
    director.view(WORKING, T0);
    advance(director, due - 300);
    director.gesture('hover', due - 200);
    assert.deepEqual(plays(director.drain()), ['headTilt']);
    assert.equal(count(plays(advance(director, due + 4000)), 'headTilt'), 0, 'le mouvement prévu est repoussé');
});

test('survolé juste après avoir penché la tête de lui-même, il ne recommence pas', () => {
    const due = firstIdle('headTilt', WORKING);
    const director = newDirector();
    director.view(WORKING, T0);
    assert.equal(count(plays(advance(director, due)), 'headTilt'), 1);
    director.gesture('hover', due + 400);
    assert.deepEqual(director.drain(), []);
});

test('endormi et survolé juste avant de remuer l\'oreille de lui-même, il ne la remue qu\'une fois', () => {
    const due = firstIdle('earTwitch', CALM);
    const director = newDirector();
    director.view(CALM, T0);
    advance(director, due - 300);
    director.gesture('hover', due - 200);
    assert.match(plays(director.drain()).join(), /^earTwitchL?$/);
    assert.equal(plays(advance(director, due + 4000)).filter(play => play.startsWith('earTwitch')).length, 0);
});

test('il se tait en changeant de tenue', () => {
    const director = newDirector({life: 'fige'});
    director.view(WAITING, T0);
    director.bubble({id: 1, kind: 'permission', mood: 'attend'}, T0 + 100);
    advance(director, T0 + 400);
    director.bubble({id: 2, kind: 'permission', mood: 'crie'}, T0 + 500);
    const commands = director.drain();
    assert.ok(stops(commands).includes('talk'), JSON.stringify(commands));
    const names = commands.map(command => `${command.type} ${command.name}`);
    assert.ok(names.indexOf('stop talk') < names.indexOf('pose scream'), 'il se tait avant de changer de pose');
});

test('sans avoir parlé, rien à faire taire', () => {
    const director = newDirector({life: 'fige'});
    director.view(WORKING, T0);
    director.view(WAITING, T0 + 1000);
    director.view(FINISHED, T0 + 2000);
    assert.deepEqual(stops(advance(director, T0 + 3000)), []);
});

test('mode sans échec : des poses immédiates, aucun mouvement, aucun réveil inutile', () => {
    const director = new Director({settings: {life: 'vif', dozeMs: DOZE}, seed: 7, safe: true});
    director.view(CALM, T0);
    director.view(WORKING, T0 + 1000);
    const commands = advance(director, T0 + 60000);
    assert.equal(director.nextDeadline(), null, 'éveillé au repos, rien n\'est programmé');
    director.bubble({id: 1, kind: 'permission', mood: 'attend'}, T0 + 60000);
    commands.push(...advance(director, T0 + 90000));
    director.bubble({id: 2, kind: 'done', mood: 'content'}, T0 + 90000);
    commands.push(...advance(director, T0 + 95000));
    director.bubbleGone(2, T0 + 95000);
    director.gesture('pet', T0 + 96000);
    commands.push(...advance(director, T0 + 98000));
    director.gesture('hover', T0 + 99000);
    director.view({...CALM, sick: true}, T0 + 100000);
    commands.push(...advance(director, T0 + 200000));
    assert.deepEqual(commands.filter(command => command.type !== 'pose'), []);
    assert.deepEqual(poses(commands), ['loaf', 'sit', 'wave', 'happy', 'sit', 'happy', 'sit', 'sad']);
    assert.ok(commands.every(command => command.seconds === 0), 'sans glissement');
});

test('configure revoit l\'attente avant de se recoucher : plus courte', () => {
    const director = newDirector({life: 'fige'});
    director.view(WORKING, T0);
    director.view(CALM, T0 + 1000);
    director.configure({life: 'fige', dozeMs: 5000}, T0 + 2000);
    assert.equal(director.nextDeadline(), T0 + 6000);
    assert.deepEqual(poses(advance(director, T0 + 5999)), ['sit']);
    assert.deepEqual(poses(advance(director, T0 + 6000)), ['loaf']);
});

test('configure revoit l\'attente avant de se recoucher : déjà dépassée, il se couche', () => {
    const director = newDirector({life: 'fige'});
    director.view(WORKING, T0);
    director.view(CALM, T0 + 1000);
    director.drain();
    director.configure({life: 'fige', dozeMs: 500}, T0 + 4000);
    assert.deepEqual(poses(director.drain()), ['loaf']);
});

test('configure revoit l\'attente avant de se recoucher : plus longue', () => {
    const director = newDirector({life: 'fige'});
    director.view(WORKING, T0);
    director.view(CALM, T0 + 1000);
    director.configure({life: 'fige', dozeMs: 60000}, T0 + 2000);
    assert.deepEqual(poses(advance(director, T0 + 60999)), ['sit']);
    assert.deepEqual(poses(advance(director, T0 + 61000)), ['loaf']);
});

test('configure avant le premier état ne décide de rien', () => {
    const director = newDirector();
    director.configure({life: 'calme', dozeMs: DOZE}, T0);
    assert.deepEqual(director.drain(), []);
    assert.equal(director.attitude, null);
});

test('après une longue absence, les mouvements en retard ne partent pas tous à la fois', () => {
    const director = newDirector();
    director.view(WORKING, T0);
    director.drain();
    // L'ordinateur a dormi une heure : aucun réveil entre-temps.
    director.tick(T0 + 3600000);
    assert.deepEqual(plays(director.drain()), []);
    assert.ok(director.nextDeadline() > T0 + 3600000);
    const resumed = plays(advance(director, T0 + 3660000));
    assert.ok(count(resumed, 'blink') >= 6, 'la vie reprend ensuite son cours');
    assert.ok(count(resumed, 'tailSwish') <= 8 && count(resumed, 'headTilt') <= 2, resumed.join());
});

test('un réveil à peine en retard joue quand même son mouvement', () => {
    const director = newDirector();
    director.view(WORKING, T0);
    director.drain();
    const next = director.nextDeadline();
    director.tick(next + 250);
    assert.equal(plays(director.drain()).length, 1);
});

test('une animation qui ne tourne pas en boucle part du repos et y revient', () => {
    // Une boucle entre et sort en fondu ; les autres n'ont pas de fondu : une onde
    // décalée, ou qui ne finit pas son tour, ferait sauter la pièce au début ou à la fin.
    for (const [name, animation] of Object.entries(MOVES.animations)) {
        if (animation.loop)
            continue;
        for (const [part, tracks] of Object.entries(animation.tracks)) {
            for (const [key, track] of Object.entries(tracks)) {
                if (!track || !Array.isArray(track.wave))
                    continue;
                const [, phase = 0, cycles = 1] = track.wave;
                assert.equal(phase, 0, `${name} : onde décalée sur ${part}.${key}`);
                assert.ok(Number.isInteger(cycles), `${name} : ${cycles} tours sur ${part}.${key}`);
            }
        }
    }
});

test('un geste inconnu est ignoré', () => {
    const director = newDirector();
    director.view(WORKING, T0);
    director.drain();
    director.gesture('danse', T0 + 10);
    assert.deepEqual(director.drain(), []);
});

test('la même graine donne la même vie', () => {
    const run = seed => {
        const director = newDirector({}, seed);
        director.view(WORKING, T0);
        return JSON.stringify(advance(director, T0 + 120000));
    };
    assert.equal(run(3), run(3));
    assert.ok(run(3) !== run(4));
});

test('quoi qu\'il arrive, chaque commande cite une pose ou une animation du chat', () => {
    const states = [CALM, WORKING, WAITING, FINISHED, FAILED, {...CALM, sick: true}, state(['busy', 'done', 'question'])];
    const moods = ['attend', 'insiste', 'crie', 'erreur', 'content', 'fete', 'calme', 'quota', 'contexte', 'malade', 'inconnue'];
    for (let seed = 1; seed <= 40; seed++) {
        let random = seed * 2654435761 % 4294967296;
        const roll = () => (random = (Math.imul(random, 1664525) + 1013904223) >>> 0) / 4294967296;
        const pick = list => list[Math.floor(roll() * list.length)];
        const safe = seed % 5 === 0;
        const director = new Director({settings: {life: pick(['vif', 'calme', 'fige']), dozeMs: DOZE}, seed, safe});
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
                director.gesture(pick(['pet', 'hover', 'leave', 'autre']), at);
            else
                director.configure({life: pick(['vif', 'calme', 'fige']), dozeMs: DOZE}, at);
            commands.push(...director.drain());
            assert.ok(commands.length < 400, `trop de commandes d'un coup : ${commands.length} (graine ${seed})`);
            for (const command of commands) {
                if (command.type === 'pose') {
                    assert.ok(MOVES.poses[command.name], `pose inconnue : ${command.name}`);
                    assert.ok(command.name !== lastPose, `pose « ${command.name} » demandée deux fois de suite (graine ${seed})`);
                    assert.ok(command.seconds >= 0 && command.seconds < 2 && typeof command.ease === 'string');
                    lastPose = command.name;
                } else if (command.type === 'play' || command.type === 'stop') {
                    assert.ok(MOVES.animations[command.name], `animation inconnue : ${command.name}`);
                    assert.ok(!safe, `mouvement en mode sans échec : ${command.name} (graine ${seed})`);
                    // Une boucle lancée est toujours arrêtée avant qu'une autre ne parte.
                    if (command.type === 'stop')
                        looping.delete(command.name);
                    else if (MOVES.animations[command.name].loop)
                        looping.add(command.name);
                    assert.ok(looping.size <= 1, `boucles en même temps : ${[...looping].join()} (graine ${seed})`);
                } else if (command.type === 'sound' || command.type === 'hush') {
                    // Les sons : ceux de data/sons, jamais en mode sans échec ; un ronron
                    // n'est jamais relancé avant d'avoir été tu.
                    assert.ok(!safe, `son en mode sans échec (graine ${seed})`);
                    if (command.type === 'sound') {
                        assert.ok(SOUND_NAMES.includes(command.name), `son inconnu : ${command.name}`);
                        if (command.name === 'ronron') {
                            assert.ok(!purring, `ronron relancé sans avoir été tu (graine ${seed})`);
                            purring = true;
                        }
                    } else {
                        assert.ok(purring, `silence demandé sans ronron (graine ${seed})`);
                        purring = false;
                    }
                } else {
                    assert.ok(false, `commande inconnue : ${JSON.stringify(command)}`);
                }
            }
            const next = director.nextDeadline();
            assert.ok(next === null || next > at, `échéance dans le passé (graine ${seed})`);
        }
    }
});

// ───────────────────────────── les sons ─────────────────────────────
const sounds = commands => commands.filter(command => command.type === 'sound').map(command => command.name);
const hushes = commands => commands.filter(command => command.type === 'hush').length;

test('une permission fait miauler', () => {
    const director = newDirector();
    director.view(WAITING, T0);
    director.drain();
    director.bubble({id: 1, kind: 'permission', mood: 'attend'}, T0);
    assert.deepEqual(sounds(director.drain()), ['miaou']);
});

test('la relance insiste, puis crie', () => {
    const director = newDirector();
    director.view(WAITING, T0);
    director.drain();
    director.bubble({id: 1, kind: 'question', mood: 'insiste'}, T0);
    assert.deepEqual(sounds(director.drain()), ['miaouLong']);
    director.bubble({id: 2, kind: 'permission', mood: 'crie'}, T0 + 6000);
    assert.deepEqual(sounds(director.drain()), ['miaouDouble']);
});

test('une erreur fait un miaou triste', () => {
    const director = newDirector();
    director.view(FAILED, T0);
    director.drain();
    director.bubble({id: 1, kind: 'failed', mood: 'erreur'}, T0);
    assert.deepEqual(sounds(director.drain()), ['miaouTriste']);
});

test('une fin de tour fait mrrp', () => {
    for (const kind of ['done', 'doneMany', 'test']) {
        const director = newDirector();
        director.view(FINISHED, T0);
        director.drain();
        director.bubble({id: 1, kind, mood: 'content'}, T0);
        assert.deepEqual(sounds(director.drain()), ['mrrp'], kind);
    }
});

test('les autres bulles se taisent', () => {
    for (const kind of ['cleared', 'welcomeBack', 'quotaBack', 'playEnd', 'pet', 'quota5h', 'context']) {
        const director = newDirector();
        director.view(WORKING, T0);
        director.drain();
        director.bubble({id: 1, kind, mood: 'content'}, T0);
        assert.deepEqual(sounds(director.drain()), [], kind);
        assert.equal(soundFor({kind, mood: 'content'}), null, kind);
    }
});

test('deux miaous en moins de 5 s n\'en font qu\'un', () => {
    const director = newDirector();
    director.view(WAITING, T0);
    director.drain();
    director.bubble({id: 1, kind: 'permission', mood: 'attend'}, T0);
    director.bubble({id: 2, kind: 'permission', mood: 'attend'}, T0 + 4000);
    assert.deepEqual(sounds(director.drain()), ['miaou']);
    director.bubble({id: 3, kind: 'permission', mood: 'attend'}, T0 + 9100);
    assert.deepEqual(sounds(director.drain()), ['miaou']);
});

test('sans échec, aucun son', () => {
    const director = new Director({settings: {life: 'vif', dozeMs: DOZE}, seed: 7, safe: true});
    director.view(WAITING, T0);
    director.bubble({id: 1, kind: 'permission', mood: 'attend'}, T0);
    director.gesture('pet', T0 + 100);
    const commands = advance(director, T0 + 5000);
    assert.deepEqual(sounds(commands), []);
    assert.equal(hushes(commands), 0);
});

test('la caresse ronronne, puis se tait', () => {
    const director = newDirector();
    director.view(WORKING, T0);
    director.drain();
    director.gesture('pet', T0 + 1000);
    director.gesture('pet', T0 + 1400);
    director.gesture('pet', T0 + 1800);
    assert.deepEqual(sounds(director.drain()), ['ronron']);
    const end = advance(director, T0 + 5000);
    assert.deepEqual(sounds(end), []);
    assert.equal(hushes(end), 1);
});

test('endormi, caressé : un seul ronron, et il se tait quand la main s\'en va', () => {
    const director = newDirector();
    director.view(CALM, T0);
    director.drain();
    director.gesture('pet', T0 + 1000);
    assert.deepEqual(sounds(director.drain()), ['ronron']);
    assert.equal(hushes(advance(director, T0 + 5000)), 1);
});

test('une bulle pendant la caresse miaule sans relancer le ronron', () => {
    const director = newDirector();
    director.view(WORKING, T0);
    director.drain();
    director.gesture('pet', T0 + 1000);
    director.bubble({id: 1, kind: 'permission', mood: 'attend'}, T0 + 1200);
    assert.deepEqual(sounds(director.drain()), ['ronron', 'miaou']);
});

test('un « mrrp » n\'empêche pas le miaou d\'une session qui attend juste après', () => {
    const director = newDirector();
    director.view(FINISHED, T0);
    director.drain();
    director.bubble({id: 1, kind: 'done', mood: 'content'}, T0);
    director.bubble({id: 2, kind: 'permission', mood: 'attend'}, T0 + 2000);
    assert.deepEqual(sounds(director.drain()), ['mrrp', 'miaou']);
    director.bubble({id: 3, kind: 'doneMany', mood: 'content'}, T0 + 3000);
    assert.deepEqual(sounds(director.drain()), [], 'deux « mrrp » en moins de 5 s n\'en font qu\'un');
});

// ───────────────────────────── attrapé, porté, lâché (01/12/2026) ─────────────────────────────

test('porté : suspendu, pas de vie de repos, pas de jeu', () => {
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
    assert.deepEqual(poses(during), [], 'il reste suspendu');
    assert.deepEqual(plays(during), [], 'ni vie de repos, ni ronron, ni jeu');
    assert.ok(!during.some(command => command.type === 'playing' || command.type === 'sound'), JSON.stringify(during));
});

test('lâché : il s\'aplatit, puis s\'assoit', () => {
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

test('un transport pendant le sommeil le réveille', () => {
    const director = newDirector();
    director.view(CALM, T0);
    advance(director, T0 + DOZE + 5000);
    assert.equal(director.attitude, 'sleep');
    director.carry(true, T0 + DOZE + 6000);
    director.carry(false, T0 + DOZE + 8000);
    advance(director, T0 + DOZE + 9000);
    assert.equal(director.attitude, 'watch', 'il ne se recouche pas dans la seconde');
});
