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

const MAX_LINES = 2000;
const MAX_LINE = 12000;
const HIDDEN = /[\x00-\x08\x0b-\x1f\x7f-\x9f‪-‮⁦-⁩]/g;

function visible(text) {
    return text.replace(/\t/g, '  ').replace(HIDDEN, letter => {
        const code = letter.charCodeAt(0);
        return code <= 0xff ? `\\x${code.toString(16).padStart(2, '0')}` : `\\u${code.toString(16).padStart(4, '0')}`;
    });
}

function questionsOf(input) {
    const questions = Array.isArray(input.questions) ? input.questions : [];
    return questions.filter(entry => entry !== null && typeof entry === 'object').map(entry => ({
        question: clip(oneLine(entry.question), MAX_LINE),
        labels: (Array.isArray(entry.options) ? entry.options : [])
            .map(option => clip(oneLine(option?.label), 80)).filter(label => label !== ''),
        multiSelect: entry.multiSelect === true,
    }));
}

function describeRequest(tool, input, clipped) {
    const data = input !== null && typeof input === 'object' ? input : {};
    if (tool === 'AskUserQuestion')
        return {kind: 'question', lines: [], questions: questionsOf(data), truncated: false};
    if (tool === 'ExitPlanMode')
        return {kind: 'plan', lines: [], questions: [], truncated: false};
    const lines = [];
    let cut = clipped === true;
    const add = (value, tone, room = MAX_LINES - lines.length) => {
        if (typeof value !== 'string')
            return 0;
        const all = value.split('\n');
        const kept = all.slice(0, Math.max(0, room));
        cut = cut || all.length > kept.length;
        for (const text of kept) {
            const shown = visible(text);
            cut = cut || shown.length > MAX_LINE;
            lines.push({text: clip(shown, MAX_LINE), tone});
        }
        return kept.length;
    };
    const fields = (skip, tone) => {
        for (const [key, value] of Object.entries(data)) {
            if (skip.includes(key) || value === null || value === undefined || value === '')
                continue;
            add(`${key}: ${typeof value === 'string' ? value : JSON.stringify(value)}`, tone);
        }
    };
    const path = data.file_path ?? data.notebook_path ?? data.path;
    let kind;
    if (typeof data.command === 'string') {
        kind = 'command';
        add(data.command, 'plain');
        if (data.dangerouslyDisableSandbox === true)
            add('dangerouslyDisableSandbox: true', 'removed');
        if (tool !== 'Bash')
            fields(['command', 'description', 'dangerouslyDisableSandbox'], 'muted');
    } else if (tool === 'Edit' || tool === 'MultiEdit') {
        kind = 'edit';
        add(path, 'muted', 1);
        const edits = (Array.isArray(data.edits) ? data.edits : [data]).filter(edit => edit !== null && typeof edit === 'object');
        if (data.replace_all === true || edits.some(edit => edit.replace_all === true))
            add('replace_all: true', 'muted');
        const room = MAX_LINES - lines.length;
        let removedLeft = Math.ceil(room / 2);
        let addedLeft = room - removedLeft;
        for (const edit of edits) {
            removedLeft -= add(edit.old_string, 'removed', removedLeft);
            addedLeft -= add(edit.new_string, 'added', addedLeft);
        }
    } else if (tool === 'Write') {
        kind = 'write';
        add(path, 'muted', 1);
        add(data.content, 'plain');
    } else {
        kind = 'other';
        fields([], 'plain');
    }
    return {kind, lines, questions: [], truncated: cut};
}

function blankEvent() {
    return {
        event: '', sessionId: null, cwd: null, title: null, source: null, reason: null,
        notificationType: null, message: null, tool: null, toolDetail: '',
        lastMessage: null, backgroundTasks: 0, backgroundAgents: 0, error: null, errorDetails: null, partial: false,
        requestId: null, request: null,
    };
}

function background(tasks) {
    const running = (Array.isArray(tasks) ? tasks : [])
        .filter(task => task !== null && typeof task === 'object' && (task.status === undefined || task.status === 'running'));
    const agents = running.filter(task => task.type === 'subagent').length;
    const others = running.filter(task => task.type !== 'subagent' && task.type !== 'monitor').length;
    return {agents, others};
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
        requestId: field(source, 'pacha_request', 64),
        partial: true,
    };
}

export function parseHook(source) {
    const data = parse(source);
    if (data === null)
        return null;
    if (data === undefined)
        return salvage(source);
    if (typeof data.pacha === 'string')
        return {command: clip(data.pacha, 40), argument: text(data.argument)};
    const sessionId = text(data.session_id, 80);
    if (!sessionId)
        return null;
    const tasks = background(data.background_tasks);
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
        backgroundTasks: tasks.others,
        backgroundAgents: tasks.agents,
        error: text(data.error, 60),
        errorDetails: text(data.error_details),
        requestId: text(data.pacha_request, 64),
        request: data.hook_event_name === 'PermissionRequest' ? describeRequest(data.tool_name, data.tool_input, data.pacha_clipped) : null,
    };
}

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
