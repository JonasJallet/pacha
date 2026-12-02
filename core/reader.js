// Seul fichier qui connaît les formats de Claude Code : événements de session,
// registre des sessions, données de la barre d'état, et /proc.
//
// Lecture tolérante : un champ absent ou inattendu ne fait jamais échouer la
// lecture ; un contenu illisible rend null. Aucune dépendance.
import {clip, clipEnd, folderOf, oneLine} from './text.js';

const MAX_FIELD = 400;
const MAX_MESSAGE = 4000;

function text(value, max = MAX_FIELD) {
    return typeof value === 'string' ? clip(value, max) : null;
}

function number(value) {
    return typeof value === 'number' && Number.isFinite(value) ? value : null;
}

function parse(source) {
    if (typeof source !== 'string' || source.trim() === '')
        return null;
    try {
        const data = JSON.parse(source);
        return data !== null && typeof data === 'object' ? data : null;
    } catch {
        return undefined;
    }
}

/** Ce qu'une demande de permission porte de plus parlant : la commande, ou le nom du fichier. */
function describeTool(input) {
    if (input === null || typeof input !== 'object')
        return '';
    if (typeof input.command === 'string')
        return input.command;
    for (const key of ['file_path', 'path', 'notebook_path']) {
        if (typeof input[key] === 'string')
            return folderOf(input[key]);
    }
    for (const key of ['url', 'pattern', 'query', 'description', 'prompt']) {
        if (typeof input[key] === 'string')
            return input[key];
    }
    return '';
}

function blankEvent() {
    return {
        event: '', sessionId: null, cwd: null, title: null, source: null, reason: null,
        notificationType: null, message: null, tool: null, toolDetail: '',
        lastMessage: null, backgroundTasks: 0, error: null, errorDetails: null, partial: false,
    };
}

function field(source, name, max) {
    const match = new RegExp(`"${name}"\\s*:\\s*"((?:[^"\\\\]|\\\\.){0,${max}})"`).exec(source);
    if (!match)
        return null;
    try {
        return JSON.parse(`"${match[1]}"`);
    } catch {
        return match[1];
    }
}

/** Un JSON coupé (événement trop long) garde ses premiers champs : on les récupère. */
function salvage(source) {
    const sessionId = field(source, 'session_id', 80);
    if (!sessionId)
        return null;
    return {
        ...blankEvent(),
        event: field(source, 'hook_event_name', 60) ?? '',
        sessionId,
        cwd: field(source, 'cwd', 1000),
        title: field(source, 'session_title', 200),
        notificationType: field(source, 'notification_type', 60),
        error: field(source, 'error', 60),
        partial: true,
    };
}

/**
 * Lit un événement de session déposé par hooks/event.sh.
 * Rend aussi les commandes internes du chat ({"chat_meme": "test"}).
 */
export function parseHook(source) {
    const data = parse(source);
    if (data === null)
        return null;
    if (data === undefined)
        return salvage(source);
    if (typeof data.chat_meme === 'string')
        return {command: clip(data.chat_meme, 40), argument: text(data.argument)};
    const sessionId = text(data.session_id, 80);
    if (!sessionId)
        return null;
    return {
        ...blankEvent(),
        event: text(data.hook_event_name, 60) ?? '',
        sessionId,
        cwd: text(data.cwd, 1000),
        title: text(data.session_title, 200),
        source: text(data.source, 40),
        reason: text(data.reason, 40),
        notificationType: text(data.notification_type, 60),
        message: text(data.message),
        tool: text(data.tool_name, 80),
        toolDetail: clip(oneLine(describeTool(data.tool_input)), MAX_FIELD),
        lastMessage: typeof data.last_assistant_message === 'string'
            ? clipEnd(data.last_assistant_message, MAX_MESSAGE) : null,
        backgroundTasks: Array.isArray(data.background_tasks) ? data.background_tasks.length : 0,
        error: text(data.error, 60),
        errorDetails: text(data.error_details),
    };
}

/**
 * Lit une fiche du registre ~/.claude/sessions/<pid>.json (format non documenté).
 * Seuls les champs utiles sont repris ; le chemin du socket de messagerie n'est jamais lu.
 */
export function parseRegistry(source) {
    const data = parse(source);
    if (!data)
        return null;
    const sessionId = text(data.sessionId, 80);
    if (!Number.isInteger(data.pid) || data.pid <= 0 || !sessionId)
        return null;
    return {
        pid: data.pid,
        sessionId,
        cwd: text(data.cwd, 1000),
        name: text(data.name, 200),
        nameSource: text(data.nameSource, 40),
        status: text(data.status, 40),
        waitingFor: text(data.waitingFor, 80),
        statusUpdatedAt: number(data.statusUpdatedAt),
        procStart: data.procStart === undefined || data.procStart === null ? null : String(data.procStart).slice(0, 40),
        kind: text(data.kind, 40),
    };
}

function limit(value) {
    const pct = number(value?.used_percentage);
    if (pct === null)
        return null;
    const resets = number(value.resets_at);
    return {pct, resetsAt: resets === null ? null : resets * 1000};
}

/** Lit les données que Claude Code passe à la barre d'état (déposées par hooks/statusline.sh). */
export function parseStatus(source) {
    const data = parse(source);
    if (!data)
        return null;
    const sessionId = text(data.session_id, 80);
    if (!sessionId)
        return null;
    return {
        sessionId,
        sessionName: text(data.session_name, 200),
        contextPct: number(data.context_window?.used_percentage),
        fiveHour: limit(data.rate_limits?.five_hour),
        sevenDay: limit(data.rate_limits?.seven_day),
        cost: number(data.cost?.total_cost_usd),
    };
}

/** Lit /proc/<pid>/stat : processus qui tourne, suspendu, ou mort. */
export function parseProcStat(source) {
    if (typeof source !== 'string')
        return null;
    const end = source.lastIndexOf(')');
    if (end < 0)
        return null;
    const fields = source.slice(end + 2).trim().split(' ');
    if (fields.length < 20)
        return null;
    let state = 'running';
    if (fields[0] === 'T' || fields[0] === 't')
        state = 'stopped';
    else if (fields[0] === 'Z' || fields[0] === 'X' || fields[0] === 'x')
        state = 'missing';
    return {state, startTime: fields[19], ppid: Number(fields[1])};
}

/**
 * Le dernier titre que Claude Code a écrit dans le journal d'une session (lignes
 * `{"type":"ai-title","aiTitle":"…"}`), ou null. `text` peut n'être que la fin du journal :
 * un titre coupé par la lecture ne compte pas.
 */
export function lastAiTitle(text) {
    if (typeof text !== 'string')
        return null;
    let found = null;
    for (const match of text.matchAll(/"aiTitle"\s*:\s*"((?:[^"\\]|\\.){1,400})"/g))
        found = match[1];
    if (found === null)
        return null;
    try {
        const title = oneLine(JSON.parse(`"${found}"`));
        return title === '' ? null : title;
    } catch {
        return null;
    }
}
