// Suites d'événements tirées au hasard (graines fixes, donc rejouables) : à chaque
// pas, les règles du moteur doivent tenir, quel que soit l'ordre des événements.
import {assert, test} from './harness.js';
import {SETTINGS, T0, hook, newEngine, record} from './fixtures.js';

const SECRET = 'MOTSECRET';
const SESSIONS = [1, 2, 3, 4, 5].map(n => ({
    id: `${String(n).repeat(8)}-0000-4000-8000-00000000000${n}`,
    pid: 100 + n,
}));
const MESSAGES = [
    `J'ai fini ${SECRET}.`, `On continue avec ${SECRET} ?`, 'Voilà.\n\nTu valides ? (oui/non)',
    `Plan :\n- a\n- b\n\nQuelle option ${SECRET} ?\n- 1\n- 2`, '', null, '```\ncode\n```',
];
const NOTIFICATIONS = ['permission_prompt', 'idle_prompt', 'elicitation_dialog', 'agent_needs_input', 'auth_success', 'inconnu'];
const STATUSES = ['busy', 'idle', 'waiting', 'statut-futur'];
const WAITS = ['dialog open', 'input needed', 'permission prompt', null];
const ATTENTION = ['permission', 'question', 'failed'];

function generator(seed) {
    let state = seed >>> 0;
    return () => {
        state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
        return state / 4294967296;
    };
}

function play(seed, steps) {
    const random = generator(seed);
    const pick = list => list[Math.floor(random() * list.length)];
    const where = () => `graine ${seed}`;
    let engine = newEngine();
    let at = T0;
    let shown = null;
    const env = {quiet: false, discreet: false, sick: false};

    const absorb = (effects, replaying = false) => {
        for (const effect of effects) {
            if (effect.type === 'hideBubble') {
                if (shown === effect.id)
                    shown = null;
            } else if (effect.type === 'bubble') {
                assert.ok(!replaying, `bulle pendant la relecture du disque (${where()})`);
                assert.ok(!env.quiet, `bulle « ${effect.kind} » en silence (${where()})`);
                assert.ok(shown === null, `deux bulles à la fois (${where()})`);
                assert.ok(effect.hideAt > at, `bulle déjà périmée (${where()})`);
                assert.ok(effect.lines.length >= 1 && typeof effect.lines[0] === 'string' && effect.lines[0] !== '',
                    `bulle sans texte (${where()})`);
                assert.ok(!/\{\w+\}|^[a-zA-Z]+\.\d+$/.test(effect.lines[0]), `phrase non remplie : ${effect.lines[0]} (${where()})`);
                if (env.discreet)
                    assert.ok(!effect.lines.join(' ').includes(SECRET), `mot de session en mode discret (${where()})`);
                shown = effect.id;
            }
        }
    };

    const invariants = () => {
        const next = engine.nextDeadline();
        assert.ok(next === null || next > at, `échéance dans le passé (${where()})`);
        assert.ok(engine._sessions.size <= SESSIONS.length, `trop de sessions (${where()})`);
        assert.ok(engine._notices.size <= SESSIONS.length * 3 + 12, `trop d'avis : ${engine._notices.size} (${where()})`);
        assert.ok(engine._ended.size <= 100 && engine.journal().length <= 200, `mémoire non bornée (${where()})`);
        for (const session of engine._sessions.values()) {
            const waiting = ATTENTION.includes(session.state) && !session.seen && !session.uncertain;
            assert.ok(!waiting || session.shown >= 1 || engine._notices.has(`attn:${session.id}`),
                `attente « ${session.state} » ni annoncée ni en file (${where()})`);
        }
        const view = engine.view(at);
        assert.ok(['hidden', 'peek'].includes(view.pose), `pose inconnue (${where()})`);
        if (env.discreet) {
            for (const line of view.sessions)
                assert.ok(!line.name.includes(SECRET) && line.detail === '', `tableau indiscret (${where()})`);
        }
    };

    const advance = target => {
        for (let wakeups = 0; ; wakeups++) {
            const next = engine.nextDeadline();
            if (next === null || next > target)
                break;
            assert.ok(wakeups < 300, `plus de 300 réveils d'affilée (${where()})`);
            at = Math.max(at, next);
            engine.tick(at);
            absorb(engine.drainEffects());
        }
        at = target;
        engine.tick(at);
        absorb(engine.drainEffects());
    };

    const randomHook = (session, when) => {
        const kind = pick(['UserPromptSubmit', 'PermissionRequest', 'Notification', 'Stop', 'Stop', 'StopFailure',
            'SessionEnd', 'SessionStart', 'FuturEvenement']);
        engine.hookEvent(hook(session.id, kind, {
            title: random() < 0.3 ? `Titre ${SECRET}` : null,
            tool: 'Bash', toolDetail: random() < 0.5 ? `commande ${SECRET} ${Math.floor(random() * 3)}` : '',
            notificationType: pick(NOTIFICATIONS), message: `message ${SECRET}`,
            lastMessage: pick(MESSAGES), backgroundTasks: Math.floor(random() * 3),
            error: pick(['rate_limit', 'server_error', 'autre']), partial: random() < 0.1,
        }), when);
    };
    const randomRecord = (session, when) => {
        // Un nom donné par Jonas peut être sensible ; un nom automatique vient du dossier.
        const given = random() < 0.2;
        engine.registryRecord(record(session.id, session.pid, {
            status: pick(STATUSES), waitingFor: pick(WAITS),
            statusUpdatedAt: when - Math.floor(random() * (random() < 0.2 ? 7200000 : 2000)),
            name: given ? `nom ${SECRET}` : `projet-${session.pid}`,
            nameSource: given ? 'user' : 'derived',
        }), when);
    };

    for (let step = 0; step < steps; step++) {
        const jump = random() < 0.1 ? random() * 8 * 3600000 : random() * 240000;
        advance(at + Math.floor(jump) + 1);
        const session = pick(SESSIONS);
        const roll = random();
        if (roll < 0.34) {
            randomHook(session, at);
        } else if (roll < 0.52) {
            randomRecord(session, at);
        } else if (roll < 0.57) {
            engine.processInfo(session.pid, {state: pick(['running', 'stopped', 'missing']), startTime: pick(['1000', '1000', '9']), ppid: 1}, at);
        } else if (roll < 0.62) {
            if (random() < 0.5)
                engine.registryGone(session.pid, at);
            else
                engine.registrySync(SESSIONS.filter(() => random() < 0.7).map(s => s.pid), at);
        } else if (roll < 0.72) {
            const window = random() < 0.8 ? at + 3600000 : at - 60000;
            engine.statusInfo({
                sessionId: session.id, sessionName: random() < 0.3 ? `Nom ${SECRET}` : null,
                contextPct: random() < 0.8 ? random() * 100 : null,
                fiveHour: random() < 0.8 ? {pct: random() * 100, resetsAt: random() < 0.9 ? window : null} : null,
                sevenDay: random() < 0.5 ? {pct: random() < 0.2 ? 100 : random() * 100, resetsAt: at + 86400000} : null,
                cost: 1,
            }, at);
        } else if (roll < 0.82) {
            const action = pick([{type: 'seen', sessionId: session.id}, {type: 'seenAll'}, {type: 'bubbleClosed'}, {type: 'pet'}]);
            if (action.type === 'bubbleClosed')
                shown = null;
            engine.action(action, at);
        } else if (roll < 0.9) {
            const key = pick(['quiet', 'quiet', 'discreet', 'sick']);
            env[key] = !env[key];
            engine.setEnvironment({[key]: env[key]}, at);
        } else if (roll < 0.93) {
            engine.command(pick(['test', 'hello', 'playEnd', 'sick', 'inconnue']), at, {n: 2});
        } else if (roll < 0.96) {
            engine.requestRefresh(at);
        } else {
            // Verrouillage d'écran : sauvegarde, nouveau moteur, relecture du disque, résumé.
            const saved = JSON.parse(JSON.stringify(engine.snapshot()));
            at += Math.floor(random() * 4 * 3600000);
            engine = newEngine();
            shown = null;
            engine.restore(saved, at);
            engine.beginReplay();
            engine.setEnvironment({...env}, at);
            for (let late = Math.floor(random() * 6); late > 0; late--)
                randomHook(pick(SESSIONS), at - Math.floor(random() * 3600000));
            for (const other of SESSIONS.filter(() => random() < 0.6))
                randomRecord(other, at);
            engine.registrySync(SESSIONS.filter(() => random() < 0.8).map(s => s.pid), at);
            absorb(engine.drainEffects(), true);
            engine.endReplay(at);
        }
        absorb(engine.drainEffects());
        invariants();
    }
    // Longue attente finale : rien ne doit tourner en boucle.
    advance(at + 2 * SETTINGS.forgottenMs);
    invariants();
}

test('400 suites d\'événements au hasard respectent les règles du moteur', () => {
    for (let seed = 1; seed <= 400; seed++)
        play(seed, 150);
});
