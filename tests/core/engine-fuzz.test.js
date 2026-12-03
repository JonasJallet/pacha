import {assert, test} from './harness.js';
import {SETTINGS, T0, hook, newEngine, record} from './fixtures.js';

const SECRET = 'SECRETWORD';
const SESSIONS = [1, 2, 3, 4, 5].map(n => ({
    id: `${String(n).repeat(8)}-0000-4000-8000-00000000000${n}`,
    pid: 100 + n,
}));
const MESSAGES = [
    `I am done ${SECRET}.`, `Shall we go on with ${SECRET}?`, 'There.\n\nDo you approve? (yes/no)',
    `Plan:\n- a\n- b\n\nWhich option ${SECRET}?\n- 1\n- 2`, '', null, '```\ncode\n```',
];
const NOTIFICATIONS = ['permission_prompt', 'idle_prompt', 'elicitation_dialog', 'agent_needs_input', 'auth_success', 'unknown'];
const STATUSES = ['busy', 'idle', 'waiting', 'future-status'];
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
    const where = () => `seed ${seed}`;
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
                assert.ok(!replaying, `bubble during the disk replay (${where()})`);
                assert.ok(!env.quiet, `bubble "${effect.kind}" in quiet mode (${where()})`);
                assert.ok(shown === null, `two bubbles at once (${where()})`);
                assert.ok(effect.hideAt > at, `bubble already expired (${where()})`);
                assert.ok(effect.lines.length >= 1 && typeof effect.lines[0] === 'string' && effect.lines[0] !== '',
                    `bubble without text (${where()})`);
                assert.ok(!/\{\w+\}|^[a-zA-Z]+\.\d+$/.test(effect.lines[0]), `phrase not filled in: ${effect.lines[0]} (${where()})`);
                if (env.discreet)
                    assert.ok(!effect.lines.join(' ').includes(SECRET), `session word in discreet mode (${where()})`);
                shown = effect.id;
            }
        }
    };

    const invariants = () => {
        const next = engine.nextDeadline();
        assert.ok(next === null || next > at, `deadline in the past (${where()})`);
        assert.ok(engine._sessions.size <= SESSIONS.length, `too many sessions (${where()})`);
        assert.ok(engine._notices.size <= SESSIONS.length * 3 + 12, `too many notices: ${engine._notices.size} (${where()})`);
        assert.ok(engine._ended.size <= 100 && engine.journal().length <= 200, `unbounded memory (${where()})`);
        for (const session of engine._sessions.values()) {
            const waiting = ATTENTION.includes(session.state) && !session.seen && !session.uncertain;
            assert.ok(!waiting || session.shown >= 1 || engine._notices.has(`attn:${session.id}`),
                `wait "${session.state}" neither announced nor queued (${where()})`);
        }
        const view = engine.view(at);
        assert.ok(['hidden', 'peek'].includes(view.pose), `unknown pose (${where()})`);
        if (env.discreet) {
            for (const line of view.sessions)
                assert.ok(!line.name.includes(SECRET) && line.detail === '', `indiscreet panel (${where()})`);
        }
    };

    const advance = target => {
        for (let wakeups = 0; ; wakeups++) {
            const next = engine.nextDeadline();
            if (next === null || next > target)
                break;
            assert.ok(wakeups < 300, `more than 300 wakeups in a row (${where()})`);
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
            'SessionEnd', 'SessionStart', 'FutureEvent']);
        engine.hookEvent(hook(session.id, kind, {
            title: random() < 0.3 ? `Title ${SECRET}` : null,
            tool: 'Bash', toolDetail: random() < 0.5 ? `command ${SECRET} ${Math.floor(random() * 3)}` : '',
            notificationType: pick(NOTIFICATIONS), message: `message ${SECRET}`,
            lastMessage: pick(MESSAGES), backgroundTasks: Math.floor(random() * 3),
            error: pick(['rate_limit', 'server_error', 'other']), partial: random() < 0.1,
        }), when);
    };
    const randomRecord = (session, when) => {
        const given = random() < 0.2;
        engine.registryRecord(record(session.id, session.pid, {
            status: pick(STATUSES), waitingFor: pick(WAITS),
            statusUpdatedAt: when - Math.floor(random() * (random() < 0.2 ? 7200000 : 2000)),
            name: given ? `name ${SECRET}` : `project-${session.pid}`,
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
                sessionId: session.id, sessionName: random() < 0.3 ? `Name ${SECRET}` : null,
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
            engine.command(pick(['test', 'hello', 'playEnd', 'sick', 'unknown']), at, {n: 2});
        } else if (roll < 0.96) {
            engine.requestRefresh(at);
        } else {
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
    advance(at + 2 * SETTINGS.forgottenMs);
    invariants();
}

test('400 random event sequences respect the engine rules', () => {
    for (let seed = 1; seed <= 400; seed++)
        play(seed, 150);
});
