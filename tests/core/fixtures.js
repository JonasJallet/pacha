// Données et raccourcis communs aux tests du moteur.
import {Engine} from '../../core/engine.js';
import {readText} from './env.js';

function load(name) {
    return JSON.parse(readText(import.meta.url, `../../data/${name}`));
}

export const SETTINGS = load('settings.json');
export const PHRASES = load('langues/fr.json').phrases;
/** Relances d'avant le 01/12/2026 : le mécanisme reste, pour qui les remet dans ses réglages. */
export const REMINDERS = {remind: {permission: [120000, 600000], question: [300000, 1200000], failed: [600000]}};

export const T0 = 1_800_000_000_000;
export const A = 'aaaaaaaa-0000-4000-8000-000000000001';
export const B = 'bbbbbbbb-0000-4000-8000-000000000002';
export const C = 'cccccccc-0000-4000-8000-000000000003';

export function newEngine(overrides = {}) {
    return new Engine({settings: {...SETTINGS, ...overrides}, phrases: PHRASES});
}

/** Événement de session tel que le rend reader.parseHook. */
export function hook(sessionId, event, fields = {}) {
    return {
        event, sessionId, cwd: '/home/x/Dev/test', title: null, source: null, reason: null,
        notificationType: null, message: null, tool: null, toolDetail: '',
        lastMessage: null, backgroundTasks: 0, error: null, errorDetails: null, partial: false,
        ...fields,
    };
}

/** Fiche du registre telle que la rend reader.parseRegistry. */
export function record(sessionId, pid, fields = {}) {
    return {
        pid, sessionId, cwd: '/home/x/Dev/test', name: `test-${String(pid).slice(-2)}`,
        nameSource: 'derived', status: 'idle', waitingFor: null, statusUpdatedAt: T0 - 60000,
        procStart: '1000', kind: 'interactive',
        ...fields,
    };
}

export function session(engine, sessionId, at = T0) {
    return engine.view(at).sessions.find(s => s.id === sessionId);
}

export function bubbles(effects) {
    return effects.filter(e => e.type === 'bubble');
}

/**
 * Fait avancer l'horloge jusqu'à `until` en réveillant le moteur à chacune de ses
 * échéances, comme le fait le minuteur unique de l'extension. Rend tous les effets.
 */
export function advance(engine, until) {
    const effects = [...engine.drainEffects()];
    for (let guard = 0; guard < 1000; guard++) {
        const next = engine.nextDeadline();
        if (next === null || next > until)
            break;
        engine.tick(next);
        effects.push(...engine.drainEffects());
    }
    engine.tick(until);
    effects.push(...engine.drainEffects());
    return effects;
}
