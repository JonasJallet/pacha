import {assert, test} from './harness.js';
import {readText} from './env.js';
import {Director} from '../../core/director.js';

const MOVES = JSON.parse(readText(import.meta.url, '../../skins/poli/moves.json'));
const T0 = 1_800_000_000_000;
const WORKING = {sessions: [{state: 'busy'}], badge: null, mood: 'calme', sick: false};
const CALM = {sessions: [], badge: null, mood: 'calme', sick: false};
const FINISHED = {sessions: [{state: 'done'}], badge: {count: 1, tone: 'info'}, mood: 'content', sick: false};
const FIELD = {x: 1000, min: 100, max: 1200, scale: 0.5};

function newDirector(settings = {}) {
    return new Director({settings: {life: 'fige', dozeMs: 20000, playIdleStopMs: 30000, playMaxMs: 120000, ...settings}, seed: 3});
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

test('le jeu commence : le chat se met debout et attend le point', () => {
    const director = started();
    const commands = director.drain();
    assert.equal(commands[0].type, 'playing', 'il dit d\'abord à la vue que la partie commence');
    assert.deepEqual(names(commands, 'pose'), ['stand']);
    assert.equal(director.attitude, 'play');
    assert.deepEqual(of(commands, 'move'), [], 'sans point rouge, il ne bouge pas');
});

test('le point est loin à gauche : il court vers lui, tourné vers la gauche', () => {
    const director = started();
    director.drain();
    director.pointer(400, 0, T0 + 2000);
    const commands = director.drain();
    assert.deepEqual(of(commands, 'face').map(command => command.right), [false]);
    assert.ok(names(commands, 'play').includes('run'), names(commands, 'play').join());
    const [move] = of(commands, 'move');
    assert.ok(move.x > 400 && move.x < 470, `il s'arrête à portée de patte : ${move.x}`);
    assert.ok(move.seconds > 1 && move.seconds < 4, `durée ${move.seconds}`);
});

test('le point est à droite : il se retourne', () => {
    const director = started();
    director.drain();
    director.pointer(1150, 0, T0 + 2000);
    const commands = director.drain();
    assert.deepEqual(of(commands, 'face').map(command => command.right), [true]);
    const [move] = of(commands, 'move');
    assert.ok(move.x < 1150 && move.x > 1080, `${move.x}`);
});

test('le point est tout près : il marche au lieu de courir', () => {
    const director = started();
    director.drain();
    director.pointer(900, 0, T0 + 2000);
    const commands = director.drain();
    assert.ok(names(commands, 'play').includes('walk') && !names(commands, 'play').includes('run'));
});

test('arrivé à portée, il s\'aplatit, remue, bondit, et compte une prise', () => {
    const director = started();
    director.drain();
    director.pointer(700, 0, T0 + 2000);
    const commands = advance(director, T0 + 9000);
    const poses = names(commands, 'pose');
    assert.ok(poses.includes('crouch'), poses.join());
    assert.ok(names(commands, 'play').includes('wiggle') && names(commands, 'play').includes('pounce'));
    assert.ok(names(commands, 'stop').includes('run') || names(commands, 'stop').includes('walk'), 'il cesse de courir avant de s\'aplatir');
    const leaps = of(commands, 'leap');
    assert.ok(leaps.length === 1 && Math.abs(leaps[0].x - 700) < 12 && leaps[0].y === 0, `le bond finit sur le point : ${JSON.stringify(leaps)}`);
    assert.equal(director.catches, 1);
});

test('le point bouge pendant la course : il change de cap sans repartir de son point de départ', () => {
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

test('le point ne sort jamais le chat de son terrain', () => {
    const director = started();
    director.drain();
    director.pointer(-500, 0, T0 + 2000);
    assert.ok(of(director.drain(), 'move')[0].x >= FIELD.min);
    director.pointer(99999, 0, T0 + 2100);
    assert.ok(of(director.drain(), 'move')[0].x <= FIELD.max);
});

test('fin du jeu demandée : il s\'assoit là où il est et dit son score', () => {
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
    assert.deepEqual(of(commands, 'face').map(command => command.right), [false], 'il se remet face à l\'écran');
    assert.equal(director.attitude, 'watch');
});

test('sans mouvement du point, le jeu s\'arrête de lui-même', () => {
    const director = started({playIdleStopMs: 5000});
    director.drain();
    director.pointer(900, 0, T0 + 2000);
    const commands = advance(director, T0 + 20000);
    assert.equal(of(commands, 'played').length, 1);
    assert.equal(director.attitude, 'watch');
});

test('le jeu ne dure jamais plus que sa durée maximale', () => {
    const director = started({playMaxMs: 8000, playIdleStopMs: 60000});
    director.drain();
    let commands = [];
    for (let step = 0; step < 40; step++) {
        director.pointer(step % 2 ? 300 : 1100, 0, T0 + 1500 + step * 500);
        commands.push(...advance(director, T0 + 1500 + step * 500 + 400));
    }
    assert.equal(of(commands, 'played').length, 1);
});

test('une bulle arrête le jeu : ce qu\'il a à dire passe avant', () => {
    const director = started();
    director.drain();
    director.pointer(300, 0, T0 + 2000);
    director.drain();
    director.bubble({id: 1, kind: 'permission', mood: 'attend'}, T0 + 2500);
    const commands = director.drain();
    assert.equal(of(commands, 'played').length, 1);
    assert.ok(names(commands, 'pose').includes('wave'));
    assert.equal(director.attitude, 'call');
});

test('le point sort de la bande : il s\'arrête sur place et attend', () => {
    const director = started();
    director.drain();
    director.pointer(300, 0, T0 + 2000);
    director.drain();
    director.pointer(null, 0, T0 + 2500);
    const commands = director.drain();
    assert.ok(names(commands, 'stop').includes('run'), JSON.stringify(commands));
    const [move] = of(commands, 'move');
    assert.ok(move.seconds === 0 && move.x < 1000 && move.x > 700, `il s'arrête où il est : ${JSON.stringify(move)}`);
    assert.deepEqual(of(advance(director, T0 + 6000), 'move'), [], 'et ne repart pas tout seul');
    assert.equal(director.attitude, 'play');
});

test('une fois le point attrapé, il ne bondit pas deux fois sur la même prise', () => {
    const director = started();
    director.drain();
    director.pointer(700, 0, T0 + 2000);
    advance(director, T0 + 9000);
    director.pointer(702, 0, T0 + 9100);
    const commands = advance(director, T0 + 15000);
    assert.equal(director.catches, 1, 'le point n\'a presque pas bougé');
    assert.equal(count(names(commands, 'play'), 'pounce'), 0);
    director.pointer(900, 0, T0 + 15100);
    advance(director, T0 + 22000);
    assert.equal(director.catches, 2, 'le point est reparti : nouvelle chasse, nouvelle prise');
});

test('le point file pendant qu\'il se prépare : il renonce au bond et repart à sa poursuite', () => {
    const director = started();
    director.drain();
    director.pointer(700, 0, T0 + 2000);
    advance(director, T0 + 3100);
    director.pointer(200, 0, T0 + 3150);
    const commands = advance(director, T0 + 3700);
    assert.equal(count(names(commands, 'play'), 'pounce'), 0, 'pas de bond dans le vide');
    assert.ok(names(commands, 'play').includes('run'), names(commands, 'play').join());
    assert.equal(director.catches, 0);
});

test('pendant le jeu, l\'état des sessions change sans l\'interrompre', () => {
    const director = started();
    director.drain();
    director.pointer(700, 0, T0 + 2000);
    director.view(FINISHED, T0 + 2200);
    assert.equal(director.attitude, 'play');
    director.play(false, T0 + 2600);
    assert.equal(director.attitude, 'pleased', 'le jeu fini, il prend la tenue qui convient à l\'état du moment');
});

test('pendant le jeu, caresses et survols ne comptent pas : la souris est le point rouge', () => {
    const director = started();
    director.drain();
    director.gesture('pet', T0 + 1500);
    director.gesture('hover', T0 + 1600);
    assert.deepEqual(director.drain(), []);
    assert.equal(director.attitude, 'play');
});

test('malade, le chat ne joue plus', () => {
    const director = started();
    director.drain();
    director.view({...WORKING, sick: true}, T0 + 2000);
    const commands = director.drain();
    assert.equal(of(commands, 'played').length, 1);
    assert.equal(director.attitude, 'sick');
    director.play(true, T0 + 3000, FIELD);
    assert.deepEqual(director.drain(), [], 'et ne commence pas de partie');
});

test('en mode sans échec, pas de jeu', () => {
    const director = new Director({settings: {life: 'vif'}, seed: 3, safe: true});
    director.view(WORKING, T0);
    director.drain();
    director.play(true, T0 + 1000, FIELD);
    director.pointer(300, 0, T0 + 2000);
    assert.deepEqual(director.drain(), []);
    assert.equal(director.attitude, 'watch');
});

test('un terrain inutilisable ne commence pas de partie', () => {
    for (const field of [undefined, null, {}, {x: 'a', min: 0, max: 10, scale: 1}, {x: 5, min: 10, max: 0, scale: 1}, {x: 5, min: 0, max: 10, scale: 0}]) {
        const director = newDirector();
        director.view(WORKING, T0);
        director.drain();
        director.play(true, T0 + 1000, field);
        assert.deepEqual(director.drain(), [], JSON.stringify(field));
        assert.equal(director.attitude, 'watch');
    }
});

test('demander le jeu deux fois ne recommence pas la partie', () => {
    const director = started();
    director.drain();
    director.pointer(700, 0, T0 + 2000);
    advance(director, T0 + 9000);
    director.play(true, T0 + 9100, FIELD);
    assert.deepEqual(director.drain(), []);
    assert.equal(director.catches, 1);
});

test('réveillé pour jouer, il se recouche une fois la partie finie et le calme revenu', () => {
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

test('la fin du jeu arrête la course en cours', () => {
    const director = started();
    director.drain();
    director.pointer(200, 0, T0 + 2000);
    director.drain();
    director.play(false, T0 + 2400);
    const commands = advance(director, T0 + 10000);
    assert.ok(names(commands, 'stop').includes('run'));
    assert.deepEqual(of(commands, 'move'), [], 'plus aucun déplacement une fois la partie finie');
    assert.equal(of(commands, 'played').length, 1);
    const [played] = of(commands, 'played');
    assert.ok(played.x < 1000 && played.x > 800, `il s'arrête où la course l'avait mené : ${played.x}`);
});

test('hors du jeu, le point rouge est ignoré', () => {
    const director = newDirector();
    director.view(WORKING, T0);
    director.drain();
    director.pointer(300, 0, T0 + 1000);
    assert.deepEqual(director.drain(), []);
});

test('pendant le jeu, chaque commande cite une pose ou une animation du chat', () => {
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
        assert.ok(next === null || next > at, 'échéance dans le passé');
    }
    for (const command of commands) {
        if (command.type === 'pose')
            assert.ok(MOVES.poses[command.name], `pose inconnue : ${command.name}`);
        else if (command.type === 'play' || command.type === 'stop')
            assert.ok(MOVES.animations[command.name], `animation inconnue : ${command.name}`);
        else if (command.type === 'move')
            assert.ok(command.x >= FIELD.min && command.x <= FIELD.max && command.seconds >= 0 && command.seconds < 10, JSON.stringify(command));
        else if (command.type === 'leap')
            assert.ok(command.x >= FIELD.min && command.x <= FIELD.max && command.y === 0 && command.seconds > 0 && command.seconds < 3, JSON.stringify(command));
        else
            assert.ok(['face', 'played', 'playing'].includes(command.type), `commande inconnue : ${JSON.stringify(command)}`);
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

test('parfois, le bond est plus haut', () => {
    const director = startedHigh(FIELD2, {playMaxMs: 3600000});
    const peaks = [];
    let at = T0 + 2000;
    for (let round = 0; round < 80 && peaks.length < 30; round++) {
        director.pointer(250 + (round * 173) % 850, 0, at);
        const commands = advance(director, at + 6000);
        peaks.push(...of(commands, 'leap').filter(leap => leap.y === 0).map(leap => leap.peak));
        at += 6000;
    }
    assert.ok(peaks.length >= 30, `${peaks.length} bonds`);
    peaks.length = 30;
    const ordinary = Math.min(...peaks);
    const high = peaks.filter(peak => peak >= ordinary * 1.7).length;
    assert.ok(high >= 5 && high <= 15, `${high} bonds plus hauts sur ${peaks.length} (${[...new Set(peaks)].join(', ')})`);
});

test('un point haut, à portée : un grand saut vers lui, et une prise', () => {
    const director = startedHigh();
    director.pointer(600, 250, T0 + 2000);
    const commands = advance(director, T0 + 9000);
    const leaps = of(commands, 'leap');
    assert.ok(leaps.length >= 1, 'il saute');
    const leap = leaps[leaps.length - 1];
    assert.ok(Math.abs(leap.peak - 250) <= 10 && Math.abs(leap.x - 600) < 12 && leap.y === 0, JSON.stringify(leap));
    assert.equal(director.catches, 1);
});

test('un point trop haut au milieu : il le regarde et tente sa chance', () => {
    const director = startedHigh();
    director.pointer(650, 590, T0 + 2000);
    const commands = advance(director, T0 + 8000);
    assert.ok(names(commands, 'pose').includes('curious'), names(commands, 'pose').join());
    const leaps = of(commands, 'leap');
    assert.ok(leaps.length >= 1 && leaps.every(leap => leap.y === 0), JSON.stringify(leaps));
    assert.equal(director.catches, 0, 'il n\'atteint pas le point');
    assert.deepEqual(of(commands, 'climb'), [], 'loin des bords, il ne grimpe pas');
});

const CLIMB_LIMIT = 130;

test('un point très haut près d\'un bord : il grimpe un peu, puis glisse jusqu\'au sol', () => {
    const director = startedHigh();
    director.pointer(1270, 500, T0 + 2000);
    const commands = advance(director, T0 + 6000);
    const moves = of(commands, 'move');
    assert.equal(moves[0].x, FIELD2.max, 'il court jusqu\'au bord');
    assert.deepEqual(of(commands, 'wall').map(wall => wall.side).slice(0, 2), ['right', null], 'accroché, puis il lâche');
    const climbs = of(commands, 'climb');
    assert.ok(climbs.length >= 2, JSON.stringify(climbs));
    assert.ok(climbs[0].y > 0 && climbs[0].y <= CLIMB_LIMIT, `il monte un peu : ${climbs[0].y}`);
    const slide = climbs[1];
    assert.ok(slide.y === 0 && slide.seconds >= 0.3, `puis il glisse jusqu'au sol : ${JSON.stringify(slide)}`);
    assert.equal(director.catches, 0, 'il ne l\'attrape pas');
});

test('il glisse sans faire de pas, puis réessaie un peu plus tard', () => {
    const director = startedHigh();
    director.pointer(1270, 500, T0 + 2000);
    const commands = advance(director, T0 + 14000);
    const slideAt = commands.findIndex(command => command.type === 'climb' && command.y === 0);
    assert.ok(slideAt > 0, 'une glissade');
    const before = commands.slice(0, slideAt).filter(command => ['play', 'stop'].includes(command.type) && command.name === 'walk');
    assert.equal(before.at(-1)?.type, 'stop', 'ses pattes s\'arrêtent avant de glisser');
    const walls = of(commands, 'wall').map(wall => wall.side);
    assert.ok(walls.filter(side => side === 'right').length >= 2, `il retente sa chance : ${JSON.stringify(walls)}`);
    assert.ok(of(commands, 'climb').every(climb => climb.y <= CLIMB_LIMIT), 'jamais plus haut que sa limite');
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

test('en bas de la glissade, il se remet sur ses pattes avant de repartir', () => {
    const scout = startedHigh();
    scout.pointer(1270, 500, T0 + 2000);
    const end = timed(scout, T0 + 6000).find(({command}) => command.type === 'wall' && command.side === null)?.at;
    assert.ok(end, 'une glissade jusqu\'en bas');
    const director = startedHigh();
    director.pointer(1270, 500, T0 + 2000);
    advance(director, end - 1);
    director.pointer(500, 0, end - 1);
    const after = timed(director, end + 1500);
    assert.deepEqual(after.filter(({command}) => command.type === 'wall').map(({at, command}) => [at, command.side]), [[end, null]],
        'il lâche le mur au même instant');
    const run = after.find(({command}) => ['move', 'leap', 'climb'].includes(command.type));
    assert.ok(run, 'puis il repart');
    assert.ok(run.at >= end + 250, `pas avant d'être retombé sur ses pattes : ${run.at - end} ms`);
});

test('le point s\'éloigne du bord : il redescend', () => {
    const director = startedHigh();
    director.pointer(1270, 500, T0 + 2000);
    const climbing = advance(director, T0 + 3300);
    assert.deepEqual(of(climbing, 'wall').map(wall => wall.side), ['right'], 'il est au mur');
    director.pointer(700, 0, T0 + 3300);
    const commands = advance(director, T0 + 3900);
    const leaps = of(commands, 'leap');
    assert.ok(leaps.length >= 1 && leaps[0].y === 0, JSON.stringify(leaps));
    assert.deepEqual(of(commands, 'wall').map(wall => wall.side), [null]);
});

test('fin de partie pendant l\'escalade : il est au sol ensuite', () => {
    const director = startedHigh();
    director.pointer(1270, 500, T0 + 2000);
    const climbing = advance(director, T0 + 3300);
    assert.deepEqual(of(climbing, 'wall').map(wall => wall.side), ['right'], 'il est au mur');
    director.play(false, T0 + 3300);
    const commands = director.drain();
    const leaps = of(commands, 'leap');
    assert.ok(leaps.length === 1 && leaps[0].y === 0, JSON.stringify(leaps));
    assert.deepEqual(of(commands, 'wall').map(wall => wall.side), [null]);
    const [played] = of(commands, 'played');
    assert.ok(played && played.x >= FIELD2.min && played.x <= FIELD2.max, JSON.stringify(played));
    assert.deepEqual(of(advance(director, T0 + 20000), 'climb'), []);
});

test('un écran bas plafonne les sauts', () => {
    const director = startedHigh({...FIELD2, top: 300});
    director.pointer(600, 290, T0 + 2000);
    const commands = advance(director, T0 + 9000);
    for (const leap of of(commands, 'leap'))
        assert.ok(leap.peak <= 300 && leap.y <= 300, JSON.stringify(leap));
});

test('sur tout l\'écran, le chat ne sort jamais de son terrain et finit au sol', () => {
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
        assert.ok(next === null || next > at, 'échéance dans le passé');
    }
    director.play(false, at);
    commands.push(...director.drain());
    let wall = null;
    let ended = false;
    for (const command of commands) {
        if (command.type === 'played')
            ended = true;
        else if (ended)
            assert.ok(!['leap', 'climb', 'move'].includes(command.type) || command.y === 0, `après la fin : ${JSON.stringify(command)}`);
        if (command.type === 'leap') {
            assert.ok(command.y >= 0 && command.y <= FIELD2.top && command.peak >= 0 && command.peak <= FIELD2.top, JSON.stringify(command));
            assert.ok(command.x >= FIELD2.left && command.x <= FIELD2.right, JSON.stringify(command));
        } else if (command.type === 'climb') {
            assert.ok(wall !== null, 'une escalade se fait accroché à un bord');
            assert.ok(command.y >= 0 && command.y <= FIELD2.top, JSON.stringify(command));
        } else if (command.type === 'wall') {
            wall = command.side;
        } else if (command.type === 'move') {
            assert.ok(wall === null, `pas de course au mur : ${JSON.stringify(command)}`);
            assert.ok(command.x >= FIELD2.min && command.x <= FIELD2.max, JSON.stringify(command));
        }
    }
    assert.equal(wall, null, 'la partie finie, il n\'est plus au mur');
});

test('au mur, un point trop haut ne s\'attrape plus, même sur un écran bas', () => {
    const director = startedHigh({...FIELD2, top: 470});
    director.pointer(1270, 450, T0 + 2000);
    const commands = advance(director, T0 + 12000);
    assert.equal(of(commands, 'wall')[0]?.side, 'right');
    assert.ok(of(commands, 'climb').every(climb => climb.y <= CLIMB_LIMIT), JSON.stringify(of(commands, 'climb')));
    assert.equal(director.catches, 0, 'il ne monte pas assez haut pour l\'attraper');
});

const STEPS = {
    x: 300, min: 50, max: 1500, scale: 0.5, left: 0, right: 1600, top: 700,
    floors: [{left: 0, right: 800, ground: 120, top: 700}, {left: 800, right: 1600, ground: 0, top: 700}],
};
const groundAt = x => (x < 800 ? 120 : 0);

test('une marche vers le bas se franchit d\'un saut', () => {
    const director = startedHigh(STEPS);
    director.pointer(1300, 0, T0 + 2000);
    const commands = advance(director, T0 + 8000);
    const moves = of(commands, 'move');
    const leaps = of(commands, 'leap');
    assert.ok(moves.length >= 2 && moves[0].x === 800 && moves[0].y === 120, `course jusqu'au bord : ${JSON.stringify(moves)}`);
    assert.ok(leaps.length >= 1 && leaps[0].y === 0 && leaps[0].x > 800, `puis un saut en bas : ${JSON.stringify(leaps)}`);
    assert.ok(moves.slice(1).some(move => move.x > 800 && move.y === 0), `puis la suite, en bas : ${JSON.stringify(moves)}`);
});

test('une marche vers le haut se franchit d\'un bond', () => {
    const director = startedHigh({...STEPS, x: 1300});
    director.pointer(300, 120, T0 + 2000);
    const commands = advance(director, T0 + 8000);
    const moves = of(commands, 'move');
    const leaps = of(commands, 'leap');
    assert.ok(moves.length >= 1 && moves[0].x === 800 && moves[0].y === 0, JSON.stringify(moves));
    assert.ok(leaps.length >= 1 && leaps[0].y === 120 && leaps[0].peak > 0 && leaps[0].x < 800, JSON.stringify(leaps));
});

test('le point sur l\'autre écran est attrapé', () => {
    const director = startedHigh(STEPS);
    director.pointer(1300, 0, T0 + 2000);
    advance(director, T0 + 12000);
    assert.ok(director.catches >= 1, `prises : ${director.catches}`);
});

test('il grimpe un peu au bord extérieur, depuis son sol local', () => {
    const director = startedHigh(STEPS);
    director.pointer(1590, 690, T0 + 2000);
    const commands = advance(director, T0 + 15000);
    assert.equal(of(commands, 'wall')[0]?.side, 'right');
    const climbs = of(commands, 'climb');
    assert.ok(climbs.length >= 1 && climbs.every(climb => climb.y >= 0 && climb.y <= CLIMB_LIMIT), JSON.stringify(climbs));
});

test('fin de partie : played.x est sur le segment où il a fini, et il ne tombe pas d\'une marche haute', () => {
    const resting = startedHigh(STEPS);
    resting.play(false, T0 + 2000);
    const still = resting.drain();
    assert.deepEqual(of(still, 'leap'), [], 'sur le sol haut, au repos : pas de chute');
    assert.equal(of(still, 'played')[0].x, 300);
    const director = startedHigh(STEPS);
    director.pointer(1300, 0, T0 + 2000);
    advance(director, T0 + 9000);
    director.play(false, T0 + 9000);
    const played = of(director.drain(), 'played')[0];
    assert.ok(played.x > 800 && played.x <= 1500, JSON.stringify(played));
});

test('sur deux écrans, le chat reste entre son sol et son plafond', () => {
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
            assert.ok(command.y === 120 || command.y === 0, `une course est au sol : ${JSON.stringify(command)}`);
        else if (command.type === 'leap')
            assert.equal(command.y, groundAt(command.x), `un saut retombe au sol : ${JSON.stringify(command)}`);
        else if (command.type === 'climb')
            assert.ok(command.y >= 0 && command.y <= 700, JSON.stringify(command));
    }
    const played = of(commands, 'played');
    assert.equal(played.length, 1);
    assert.ok(played[0].x >= STEPS.min && played[0].x <= STEPS.max);
});
