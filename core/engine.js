import {FALLBACK_FORMAT, cleanFormat, fill, finalQuestion, folderOf, formatClock, formatDuration, lastSentence, oneLine, truncate} from './text.js';

const SNAPSHOT_VERSION = 1;
const STATES = ['busy', 'permission', 'question', 'done', 'idle', 'failed'];
const ATTENTION = ['permission', 'question', 'failed'];
const SAME_WINDOW_MS = 600000;
const JOURNAL_MAX = 200;
const NAME_MAX = 32;
const DETAIL_MAX = 90;
const REQUEST_GAP_MS = 5000;
const ENDED_KEPT_MS = 60000;

const PRIORITY = {
    permission: 100, test: 95, question: 90, failed: 80, welcomeBack: 75,
    quotaHigh: 70, contextHigh: 65, quota: 50, context: 45, done: 40,
    quotaBack: 35, suspended: 30, forgotten: 25, cleared: 20, say: 15, hookup: 12, hello: 10, pet: 5,
};

const MOODS = {
    failed: 'error', done: 'happy', doneMany: 'happy', welcomeBack: 'happy',
    quota5h: 'quota', quota5hHigh: 'quota', quota7d: 'quota', quota7dHigh: 'quota', quotaBack: 'happy',
    context: 'context', contextHigh: 'context', cleared: 'party', pet: 'happy', test: 'happy',
    sick: 'sick', hookupDone: 'happy', hookupFailed: 'error',
};

const CHOICES = {
    hookup: [
        {key: 'hookup', label: 'Connect', action: {type: 'hookup'}},
        {key: 'later', label: 'Later', action: {type: 'hookupLater'}},
    ],
    hookupUpdate: [
        {key: 'update', label: 'Update', action: {type: 'hookup'}},
        {key: 'later', label: 'Later', action: {type: 'hookupLater'}},
    ],
};

function highestStep(steps, pct) {
    let reached = 0;
    for (const step of steps ?? []) {
        if (pct >= step && step > reached)
            reached = step;
    }
    return reached;
}

function attentionMood(shown) {
    if (shown >= 3)
        return 'shouting';
    return shown === 2 ? 'insisting' : 'waiting';
}

export class Engine {
    constructor({settings, phrases, format = FALLBACK_FORMAT}) {
        this._settings = settings;
        this._phrases = phrases;
        this._format = {...FALLBACK_FORMAT, ...cleanFormat(format)};
        this._sessions = new Map();
        this._notices = new Map();
        this._effects = [];
        this._journal = [];
        this._stats = {events: 0, registry: 0, bubblesShown: 0, bubblesMuted: 0};
        this._env = {quiet: false, discreet: false, sick: false};
        this._nicknames = new Map();
        this._quota = {fiveHour: null, sevenDay: null};
        this._quotaBackAt = null;
        this._quotaBackWanted = false;
        this._quotaBackDoneFor = null;
        this._ended = new Map();
        this._shown = null;
        this._hiddenAt = -Infinity;
        this._lastForgottenAt = -Infinity;
        this._attentionPeak = 0;
        this._replaying = false;
        this._replayChanged = new Set();
        this._phraseTurns = {};
        this._sequence = 0;
        this._bubbleId = 0;
        this._now = 0;
    }

    configure({settings, phrases, format}) {
        if (settings)
            this._settings = settings;
        if (phrases)
            this._phrases = phrases;
        if (format)
            this._format = {...FALLBACK_FORMAT, ...cleanFormat(format)};
    }

    hookEvent(event, at) {
        if (!event || typeof event.sessionId !== 'string')
            return;
        this._stats.events++;
        let session = this._sessions.get(event.sessionId);
        if (event.event === 'RequestEnd') {
            if (session)
                this._end(session, event.requestId, at);
            this._evaluate(at);
            return;
        }
        if (event.event === 'SessionEnd') {
            if (session)
                this._remove(session, at, 'session ended');
            this._rememberEnded(event.sessionId, at);
            this._evaluate(at);
            return;
        }
        const endedAt = this._ended.get(event.sessionId);
        if (endedAt !== undefined) {
            if (event.event !== 'SessionStart' && at - endedAt < ENDED_KEPT_MS) {
                this._log(at, 'skipped', {session: event.sessionId, why: 'event after the session ended'});
                return;
            }
            this._ended.delete(event.sessionId);
        }
        if (!session)
            session = this._create(event.sessionId, at);
        session.tracked = true;
        session.lastEventAt = at;
        if (event.cwd)
            session.cwd = event.cwd;
        if (event.title)
            session.title = oneLine(event.title);

        switch (event.event) {
        case 'UserPromptSubmit':
            this._setState(session, 'busy', at, {why: 'prompt submitted'});
            session.background = 0;
            this._effects.push({type: 'readStatus', sessionId: session.id});
            break;
        case 'PermissionRequest': {
            const detail = [event.tool, event.toolDetail].filter(part => part).join(this._format.detail);
            const again = session.state === 'permission' &&
                (at - session.since > REQUEST_GAP_MS || (detail !== '' && session.detail !== '' && detail !== session.detail));
            const confirmed = again && session.waitConfirmed;
            if (again)
                session.state = 'busy';
            this._setState(session, 'permission', at, {detail, why: 'permission request', confirmed});
            if (event.requestId)
                this._hold(session, event, at);
            break;
        }
        case 'Notification':
            this._notification(session, event, at);
            break;
        case 'Stop': {
            const question = finalQuestion(event.lastMessage);
            const agents = event.partial ? 0 : event.backgroundAgents ?? 0;
            if (agents > 0 && !question) {
                this._setState(session, 'busy', at, {why: 'end of turn, agents still running'});
                session.background = agents;
            } else {
                if (!event.partial)
                    session.background = event.backgroundTasks ?? 0;
                this._setState(session, question ? 'question' : 'done', at,
                    {detail: question || lastSentence(event.lastMessage), why: 'end of turn'});
            }
            this._effects.push({type: 'readStatus', sessionId: session.id});
            break;
        }
        case 'StopFailure': {
            const reasons = this._phrases.reasons ?? {};
            const detail = reasons[event.error] ?? reasons.unknown ?? 'error';
            this._setState(session, 'failed', at, {detail, why: 'stopped on an error'});
            if (event.error === 'rate_limit') {
                this._quotaBackWanted = true;
                this._scheduleQuotaBack(at);
            }
            this._effects.push({type: 'readStatus', sessionId: session.id});
            break;
        }
        default:
            break;
        }
        this._evaluate(at);
    }

    registryRecord(record, at) {
        if (!record || typeof record.sessionId !== 'string')
            return;
        this._stats.registry++;
        for (const other of [...this._sessions.values()]) {
            if (other.pid === record.pid && other.id !== record.sessionId)
                this._remove(other, at, 'session replaced under the same pid');
        }
        let session = this._sessions.get(record.sessionId);
        const isNew = !session;
        if (isNew)
            session = this._create(record.sessionId, at);
        if (session.pid !== record.pid)
            this._effects.push({type: 'checkProcess', pid: record.pid});
        session.pid = record.pid;
        session.procStart = record.procStart ?? null;
        if (record.cwd)
            session.cwd = record.cwd;
        if (record.name) {
            if (record.nameSource && record.nameSource !== 'derived')
                session.givenName = oneLine(record.name);
            else
                session.derivedName = oneLine(record.name);
        }

        const stamp = Math.min(record.statusUpdatedAt ?? at, at);
        const waitingAs = /permission|sandbox/i.test(record.waitingFor ?? '') ? 'permission' : 'question';
        if (isNew) {
            if (record.status === 'busy')
                this._setState(session, 'busy', stamp, {why: 'registry'});
            else if (record.status === 'waiting')
                this._setState(session, waitingAs, stamp, {why: 'registry', confirmed: true, announceAt: at});
            else
                session.since = stamp;
        } else if (record.status === 'waiting') {
            if (session.state === 'permission' || (session.state === 'question' && waitingAs === 'question')) {
                if (stamp >= session.since - 5000) {
                    session.waitConfirmed = true;
                    if (session.uncertain) {
                        session.uncertain = false;
                        if (this._replaying) {
                            this._replayChanged.add(session.id);
                        } else if (!session.seen) {
                            this._addNotice(`attn:${session.id}`, session.state, at + this._settings.settleMs, at,
                                {sessionId: session.id, stage: session.shown});
                        }
                    }
                }
            } else if (stamp > session.since) {
                this._setState(session, waitingAs, stamp, {why: 'registry', confirmed: true, announceAt: at});
            }
        } else if (stamp > session.since) {
            if (record.status === 'busy' && session.state !== 'busy')
                this._setState(session, 'busy', stamp, {why: 'registry'});
            else if (record.status === 'idle' && this._idleEndsTurn(session, stamp))
                this._setState(session, 'done', stamp, {why: 'registry', announceAt: at});
        }
        this._evaluate(at);
    }

    registryGone(pid, at) {
        for (const session of [...this._sessions.values()]) {
            if (session.pid === pid)
                this._remove(session, at, 'registry record gone');
        }
        this._evaluate(at);
    }

    registrySync(pids, at) {
        const alive = new Set(pids);
        for (const session of [...this._sessions.values()]) {
            if (session.pid !== null) {
                if (alive.has(session.pid))
                    this._effects.push({type: 'checkProcess', pid: session.pid});
                else
                    this._remove(session, at, 'missing from the registry scan');
            } else if (session.lastEventAt === null || session.lastEventAt < at - this._settings.doneRestMs) {
                this._remove(session, at, 'no known pid and silent');
            }
        }
        this._evaluate(at);
    }

    processInfo(pid, info, at) {
        const session = [...this._sessions.values()].find(s => s.pid === pid);
        if (!session || !info)
            return;
        const reused = info.startTime && session.procStart && info.startTime !== session.procStart;
        if (info.state === 'missing' || reused) {
            this._remove(session, at, reused ? 'pid reused' : 'program gone');
        } else if (info.state === 'stopped') {
            if (!session.suspended) {
                session.suspended = true;
                this._addNotice(`suspended:${session.id}`, 'suspended', at + this._settings.settleMs, at, {sessionId: session.id});
                this._log(at, 'state', {session: session.id, state: 'suspended', why: 'program stopped'});
            }
        } else if (session.suspended) {
            session.suspended = false;
            this._dropNotice(`suspended:${session.id}`, at);
        }
        this._evaluate(at);
    }

    statusInfo(info, at) {
        if (!info)
            return;
        const session = this._sessions.get(info.sessionId);
        if (session) {
            if (info.sessionName)
                session.title = oneLine(info.sessionName);
            if (typeof info.cost === 'number')
                session.cost = info.cost;
            if (typeof info.contextPct === 'number')
                this._context(session, info.contextPct, at);
        }
        this._mergeQuota('fiveHour', info.fiveHour, at);
        this._mergeQuota('sevenDay', info.sevenDay, at);
        this._evaluate(at);
    }

    action(action, at) {
        switch (action?.type) {
        case 'seen': {
            const session = this._sessions.get(action.sessionId);
            if (session)
                this._markSeen(session, at);
            break;
        }
        case 'seenAll':
            for (const session of this._sessions.values())
                this._markSeen(session, at);
            break;
        case 'decide':
        case 'answer':
            this._decide(action, at);
            break;
        case 'bubbleClosed':
            if (this._shown) {
                this._shown = null;
                this._hiddenAt = at;
            }
            break;
        case 'pet':
            this._pet(at);
            break;
        case 'bubbleHover':
            if (this._shown) {
                this._shown.hovered = action.on === true;
                this._shown.hideAt = this._shown.hovered ? Infinity : this._shown.until ?? at + this._shown.duration;
            }
            break;
        default:
            break;
        }
        this._evaluate(at);
    }

    command(name, at, vars = {}) {
        if (name === 'hookupLater' || name === 'hookupDone' || name === 'hookupFailed') {
            this._dropNotice('hookup');
            if (this._shown?.key === 'hookup')
                this._hide(at);
        }
        if (name === 'hookup' || name === 'hookupUpdate')
            this._addNotice('hookup', 'hookup', at + this._settings.settleMs, at, {phrase: name});
        else if (name === 'hookupDone' || name === 'hookupFailed')
            this._addNotice('say:hookup', 'say', at, at, {phrase: name, vars});
        else if (name === 'test')
            this._addNotice('test', 'test', at, at, {phrase: 'test'});
        else if (name === 'hello')
            this._addNotice('hello', 'hello', at + this._settings.settleMs, at, {phrase: 'hello'});
        else if (name === 'sick')
            this._addNotice(`say:${name}`, 'say', at, at, {phrase: name, vars});
        this._evaluate(at);
    }

    setEnvironment(environment, at) {
        const wasQuiet = this._env.quiet;
        const wasDiscreet = this._env.discreet;
        this._env = {...this._env, ...environment};
        if (!wasQuiet && this._env.quiet) {
            for (const session of this._sessions.values())
                this._release(session);
        }
        if (wasDiscreet !== this._env.discreet && this._shown?.decision) {
            const session = this._sessions.get(this._shown.sessionId);
            this._hide(at);
            if (session?.request)
                this._addNotice(`attn:${session.id}`, 'permission', at, at, {sessionId: session.id, stage: 0});
        }
        if (wasQuiet && !this._env.quiet) {
            for (const notice of this._notices.values())
                notice.muted = false;
        }
        if (this._shown && ((!wasQuiet && this._env.quiet) || (!wasDiscreet && this._env.discreet)))
            this._hide(at);
        this._evaluate(at);
    }

    beginReplay() {
        this._replaying = true;
        this._replayChanged = new Set();
    }

    endReplay(at) {
        this._replaying = false;
        for (const id of this._replayChanged) {
            const session = this._sessions.get(id);
            if (session && !session.seen && !session.uncertain && ATTENTION.includes(session.state) && session.shown === 0) {
                this._addNotice(`attn:${session.id}`, session.state, at + this._settings.settleMs, at,
                    {sessionId: session.id, stage: 0});
            }
        }
        for (const [key, notice] of [...this._notices]) {
            if (!key.startsWith('attn:') && notice.createdAt <= at && !['test', 'quotaBack', 'say'].includes(notice.kind))
                this._notices.delete(key);
        }
        this._replayChanged = new Set();
        this._evaluate(at);
    }

    tick(at) {
        this._evaluate(at);
    }

    requestRefresh(at) {
        for (const session of this._sessions.values()) {
            if (session.pid !== null)
                this._effects.push({type: 'checkProcess', pid: session.pid});
            this._effects.push({type: 'readStatus', sessionId: session.id});
        }
        this._evaluate(at);
    }

    drainEffects() {
        const effects = this._effects;
        this._effects = [];
        return effects;
    }

    nextDeadline() {
        const settings = this._settings;
        let next = Infinity;
        const consider = time => {
            if (typeof time === 'number' && time < next)
                next = time;
        };
        if (this._shown)
            consider(this._shown.hideAt);
        if (!this._replaying) {
            for (const notice of this._notices.values()) {
                if (notice.dueAt === null || (this._env.quiet && notice.muted))
                    continue;
                if (notice.dueAt > this._now)
                    consider(notice.dueAt);
                else if (this._env.quiet)
                    consider(this._now + 1);
                else
                    consider(this._shown ? this._shown.hideAt : this._hiddenAt + settings.gapMs);
            }
        }
        for (const session of this._sessions.values()) {
            if (session.state === 'done')
                consider(session.since + settings.doneRestMs);
            if (session.state === 'permission' && !session.uncertain && !session.waitConfirmed)
                consider(session.since + settings.staleMs);
            if (session.request)
                consider(session.request.since + settings.requestWaitMs);
            if (session.state === 'idle' && !session.forgottenAnnounced && session.since + settings.forgottenMs > this._now)
                consider(session.since + settings.forgottenMs);
        }
        consider(this._quotaBackAt);
        if (next === Infinity)
            return null;
        return Math.max(next, this._now + 1);
    }

    view(at) {
        const labels = this._phrases.labels ?? {};
        const lines = [];
        let urgent = 0;
        let info = 0;
        let shownMax = 0;
        let failedOnly = true;
        for (const session of this._sessions.values()) {
            const attention = ATTENTION.includes(session.state) && !session.seen && !session.uncertain;
            const finished = session.state === 'done' && !session.seen;
            if (attention) {
                urgent++;
                shownMax = Math.max(shownMax, session.shown);
                if (session.state !== 'failed')
                    failedOnly = false;
            } else if (finished) {
                info++;
            }
            let label = labels[session.state] ?? session.state;
            if (session.state === 'busy' && session.background > 0 && typeof labels.busyBackground === 'string')
                label = fill(labels.busyBackground, {n: session.background});
            if (session.uncertain)
                label = labels.uncertain ?? label;
            if (session.suspended)
                label = labels.suspended ?? 'suspended';
            if (!session.tracked)
                label = `${label} (${labels.untracked ?? 'not tracked'})`;
            let rank = 3;
            if (attention)
                rank = 0;
            else if (finished)
                rank = 1;
            else if (session.state === 'busy')
                rank = 2;
            lines.push({
                id: session.id,
                pid: session.pid,
                name: this._name(session),
                nickname: this._env.discreet ? null : this._nicknames.get(session.id) ?? null,
                folder: folderOf(session.cwd),
                state: session.state,
                label,
                since: session.since,
                sinceText: formatDuration(at - session.since, this._format),
                seen: session.seen,
                tracked: session.tracked,
                suspended: session.suspended,
                uncertain: session.uncertain,
                detail: this._env.discreet ? '' : session.detail,
                background: session.background,
                contextPct: session.contextPct === null ? null : Math.round(session.contextPct),
                rank,
            });
        }
        lines.sort((a, b) => a.rank - b.rank || (a.rank < 2 ? a.since - b.since : b.since - a.since));

        let mood = 'calm';
        if (this._env.sick)
            mood = 'sick';
        else if (urgent > 0)
            mood = failedOnly ? 'error' : attentionMood(shownMax);
        else if (info > 0)
            mood = 'happy';

        const quota = {};
        for (const key of ['fiveHour', 'sevenDay']) {
            const reading = this._quota[key];
            quota[key] = reading ? {
                pct: Math.round(reading.pct),
                resetsAt: reading.resetsAt,
                stale: reading.resetsAt !== null && at > reading.resetsAt,
                at: reading.at,
            } : null;
        }

        const total = urgent + info;
        return {
            sessions: lines,
            badge: total > 0 ? {count: total, tone: urgent > 0 ? 'urgent' : 'info'} : null,
            pose: this._env.sick || total > 0 ? 'peek' : 'hidden',
            mood,
            quota,
            quiet: this._env.quiet,
            discreet: this._env.discreet,
            sick: this._env.sick,
        };
    }

    stats() {
        return {...this._stats, sessions: this._sessions.size, notices: this._notices.size};
    }

    journal() {
        return [...this._journal];
    }

    get bubbleShown() {
        return this._shown !== null;
    }

    snapshot() {
        return {
            version: SNAPSHOT_VERSION,
            sessions: [...this._sessions.values()].map(session => ({...session})),
            notices: [...this._notices.values()].filter(notice => notice.key.startsWith('attn:')).map(notice => ({...notice})),
            quota: {
                fiveHour: this._quota.fiveHour ? {...this._quota.fiveHour} : null,
                sevenDay: this._quota.sevenDay ? {...this._quota.sevenDay} : null,
            },
            quotaBackAt: this._quotaBackAt,
            quotaBackWanted: this._quotaBackWanted,
            quotaBackDoneFor: this._quotaBackDoneFor,
            lastForgottenAt: Number.isFinite(this._lastForgottenAt) ? this._lastForgottenAt : null,
            attentionPeak: this._attentionPeak,
        };
    }

    restore(saved, at) {
        if (!saved || typeof saved !== 'object' || saved.version !== SNAPSHOT_VERSION || !Array.isArray(saved.sessions))
            return;
        const text = value => (typeof value === 'string' ? value : null);
        const count = value => (typeof value === 'number' && Number.isFinite(value) ? value : null);
        for (const raw of saved.sessions) {
            if (!raw || typeof raw !== 'object' || typeof raw.id !== 'string' || !STATES.includes(raw.state))
                continue;
            const session = this._create(raw.id, count(raw.since) ?? at);
            Object.assign(session, {
                pid: Number.isInteger(raw.pid) ? raw.pid : null,
                procStart: text(raw.procStart),
                cwd: text(raw.cwd),
                derivedName: text(raw.derivedName),
                givenName: text(raw.givenName),
                title: text(raw.title),
                tracked: raw.tracked === true,
                state: raw.state,
                seen: raw.seen === true,
                uncertain: raw.uncertain === true,
                waitConfirmed: raw.waitConfirmed === true,
                detail: text(raw.detail) ?? '',
                background: count(raw.background) ?? 0,
                suspended: raw.suspended === true,
                forgottenAnnounced: raw.forgottenAnnounced === true,
                contextPct: count(raw.contextPct),
                contextStep: count(raw.contextStep) ?? 0,
                cost: count(raw.cost),
                shown: count(raw.shown) ?? 0,
                lastEventAt: count(raw.lastEventAt),
            });
        }
        for (const raw of Array.isArray(saved.notices) ? saved.notices : []) {
            const session = raw && typeof raw === 'object' ? this._sessions.get(raw.sessionId) : null;
            if (!session || raw.kind !== session.state || count(raw.dueAt) === null)
                continue;
            this._addNotice(`attn:${session.id}`, session.state, raw.dueAt, count(raw.createdAt) ?? at,
                {sessionId: session.id, stage: count(raw.stage) ?? 0});
        }
        for (const key of ['fiveHour', 'sevenDay']) {
            const reading = saved.quota?.[key];
            if (reading && count(reading.pct) !== null) {
                this._quota[key] = {
                    pct: reading.pct, resetsAt: count(reading.resetsAt), at: count(reading.at) ?? at,
                    step: count(reading.step) ?? 0,
                };
            }
        }
        this._quotaBackAt = count(saved.quotaBackAt);
        this._quotaBackWanted = saved.quotaBackWanted === true;
        this._quotaBackDoneFor = count(saved.quotaBackDoneFor);
        this._lastForgottenAt = count(saved.lastForgottenAt) ?? -Infinity;
        this._attentionPeak = count(saved.attentionPeak) ?? 0;
        this._now = at;
    }

    _create(id, at) {
        const session = {
            id, pid: null, procStart: null, cwd: null,
            derivedName: null, givenName: null, title: null, aiTitle: null,
            tracked: false, state: 'idle', since: at, seen: false,
            uncertain: false, waitConfirmed: false, detail: '', background: 0,
            suspended: false, forgottenAnnounced: false,
            contextPct: null, contextStep: 0, cost: null,
            shown: 0, lastEventAt: null, request: null,
        };
        this._sessions.set(id, session);
        return session;
    }

    _remove(session, at, why) {
        this._release(session);
        this._sessions.delete(session.id);
        for (const key of [`attn:${session.id}`, `suspended:${session.id}`, `context:${session.id}`])
            this._notices.delete(key);
        if (this._shown?.sessionId === session.id)
            this._hide(at);
        this._effects.push({type: 'forget', sessionId: session.id});
        this._log(at, 'state', {session: session.id, state: 'gone', why});
        this._countAttention(at);
    }

    _rememberEnded(sessionId, at) {
        this._ended.set(sessionId, at);
        for (const [id, endedAt] of this._ended) {
            if (at - endedAt > ENDED_KEPT_MS || this._ended.size > 100)
                this._ended.delete(id);
        }
    }

    _idleEndsTurn(session, stamp) {
        if (session.state === 'busy' || session.state === 'permission')
            return true;
        if (session.state !== 'question')
            return false;
        return session.waitConfirmed || !session.tracked || (this._replaying && stamp > session.since + 5000);
    }

    _name(session) {
        const folder = folderOf(session.cwd) || 'session';
        const twin = [...this._sessions.values()].some(other => other !== session && folderOf(other.cwd) === folder);
        const number = /-(\d+)$/.exec(session.derivedName ?? '')?.[1];
        const plain = twin && number ? `${folder} ${number}` : folder;
        if (this._env.discreet)
            return truncate(plain, NAME_MAX);
        return this._nicknames.get(session.id) ?? truncate(session.givenName ?? session.title ?? session.aiTitle ?? plain, NAME_MAX);
    }

    setNickname(sessionId, name) {
        if (typeof name === 'string' && name !== '')
            this._nicknames.set(sessionId, name);
        else
            this._nicknames.delete(sessionId);
    }

    sessionTitle(sessionId, title, at) {
        const session = this._sessions.get(sessionId);
        if (!session || typeof title !== 'string')
            return;
        const clean = oneLine(title);
        if (clean !== '' && clean !== session.aiTitle) {
            session.aiTitle = clean;
            this._evaluate(at);
        }
    }

    _notification(session, event, at) {
        const type = event.notificationType ?? '';
        if (type === 'permission_prompt') {
            this._setState(session, 'permission', at, {detail: oneLine(event.message), why: 'notification'});
        } else if (type === 'agent_needs_input' || type.startsWith('elicitation_dialog') || type === 'elicitation_url_dialog') {
            this._setState(session, 'question', at, {detail: oneLine(event.message), why: 'notification'});
        } else if (type === 'idle_prompt' && session.state === 'busy') {
            this._setState(session, 'done', at, {why: 'idle notification'});
        }
    }

    _setState(session, state, at, {detail = '', why = '', confirmed = false, announceAt = at} = {}) {
        if (session.state === state) {
            if (!session.detail && detail)
                session.detail = detail;
            if (confirmed)
                session.waitConfirmed = true;
            return;
        }
        this._release(session);
        this._dropNotice(`attn:${session.id}`, at);
        if (this._shown?.key === `attn:${session.id}`)
            this._hide(at);
        session.state = state;
        session.since = at;
        session.seen = false;
        session.uncertain = false;
        session.waitConfirmed = confirmed;
        session.detail = detail;
        session.shown = 0;
        session.forgottenAnnounced = false;
        if (state !== 'done')
            session.background = state === 'busy' ? 0 : session.background;
        this._log(at, 'state', {session: session.id, state, why});
        if (ATTENTION.includes(state) || state === 'done') {
            if (this._replaying) {
                this._replayChanged.add(session.id);
            } else {
                this._addNotice(`attn:${session.id}`, state, announceAt + this._settings.settleMs, announceAt,
                    {sessionId: session.id, stage: 0});
            }
        }
        this._countAttention(announceAt);
    }

    _hold(session, event, at) {
        if (session.request && session.request.id !== event.requestId)
            this._release(session);
        if (this._env.quiet) {
            this._effects.push({type: 'reply', requestId: event.requestId, body: {decision: 'gone'}});
            return;
        }
        const request = event.request ?? {kind: 'other', lines: [], questions: []};
        session.request = {
            id: event.requestId, kind: request.kind, tool: event.tool ?? '',
            lines: request.lines ?? [], questions: request.questions ?? [], truncated: request.truncated === true, since: at,
        };
        session.seen = false;
        if (this._shown?.sessionId === session.id)
            this._hide(at);
        this._addNotice(`attn:${session.id}`, 'permission', at + this._settings.settleMs, at, {sessionId: session.id, stage: 0});
    }

    _release(session) {
        if (!session.request)
            return;
        this._effects.push({type: 'reply', requestId: session.request.id, body: {decision: 'gone'}});
        session.request = null;
    }

    _end(session, requestId, at) {
        if (!session.request || session.request.id !== requestId)
            return;
        session.request = null;
        this._dropNotice(`attn:${session.id}`);
        if (this._shown?.sessionId === session.id)
            this._hide(at);
    }

    _decide(action, at) {
        const session = [...this._sessions.values()].find(candidate => candidate.request && candidate.request.id === action.requestId);
        if (!session)
            return;
        const request = session.request;
        let answer;
        if (action.type === 'decide' && (action.value === 'allow' || action.value === 'deny') && !['question', 'plan'].includes(request.kind)) {
            answer = {body: {decision: action.value}, phrase: `decided.${action.value}`, vars: {}, mood: action.value === 'allow' ? 'happy' : 'calm'};
        } else if (action.type === 'answer' && request.kind === 'question' && typeof action.label === 'string' &&
            (request.questions[0]?.labels ?? []).includes(action.label)) {
            answer = {body: {decision: 'answer', label: action.label}, phrase: 'answered', vars: {answer: action.label}, mood: 'happy'};
        } else {
            return;
        }
        this._effects.push({type: 'reply', requestId: request.id, body: answer.body});
        session.request = null;
        session.seen = true;
        this._dropNotice(`attn:${session.id}`);
        this._show({key: `decided:${session.id}`, kind: 'decided', priority: PRIORITY.permission}, {
            kind: 'decided', stage: 0, sessionId: session.id, lines: [this._phrase(answer.phrase, answer.vars)],
            mood: answer.mood, sticky: false, actions: false, duration: this._settings.decisionResultMs,
        }, at);
    }

    _decision(session) {
        const request = session.request;
        if (!request || request.kind === 'plan')
            return null;
        const base = {requestId: request.id, kind: request.kind, tool: request.tool, name: this._name(session)};
        if (request.kind === 'question') {
            const only = request.questions.length === 1 ? request.questions[0] : null;
            if (!only || only.multiSelect || only.labels.length < 2 || only.labels.length > 3 || this._env.discreet)
                return null;
            return {line: only.question, payload: {...base, lines: [], choices: [...only.labels], masked: false, truncated: false}};
        }
        const key = {command: 'ask.command', edit: 'ask.edit', write: 'ask.write'}[request.kind] ?? 'ask.other';
        return {line: this._phrase(key, {tool: request.tool}),
            payload: {...base, lines: request.lines, choices: null, masked: this._env.discreet, truncated: request.truncated}};
    }

    _markSeen(session, at) {
        if (!ATTENTION.includes(session.state) && session.state !== 'done')
            return;
        session.seen = true;
        this._dropNotice(`attn:${session.id}`, at);
        if (this._shown?.sessionId === session.id)
            this._hide(at);
        if (session.state === 'done')
            session.state = 'idle';
        this._log(at, 'seen', {session: session.id});
    }

    _countAttention(at) {
        let count = 0;
        for (const session of this._sessions.values()) {
            if (ATTENTION.includes(session.state))
                count++;
        }
        if (count > this._attentionPeak)
            this._attentionPeak = count;
        if (count === 0)
            this._attentionPeak = 0;
    }

    _pet(at) {
        const shown = this._shown;
        if (shown?.key?.startsWith('attn:')) {
            const session = this._sessions.get(shown.sessionId);
            if (session)
                this._markSeen(session, at);
            return;
        }
    }

    _context(session, pct, at) {
        const settings = this._settings;
        const step = highestStep(settings.contextSteps, pct);
        if (session.contextPct === null) {
            session.contextStep = step;
        } else if (step > session.contextStep) {
            session.contextStep = step;
            const kind = pct >= settings.contextHigh ? 'contextHigh' : 'context';
            this._addNotice(`context:${session.id}`, kind, at + settings.settleMs, at,
                {sessionId: session.id, phrase: kind, vars: {pct: Math.round(pct)}});
        } else if (step < session.contextStep) {
            session.contextStep = step;
        }
        session.contextPct = pct;
    }

    _mergeQuota(key, reading, at) {
        if (!reading || typeof reading.pct !== 'number')
            return;
        const settings = this._settings;
        const steps = settings.quotaSteps?.[key] ?? [];
        const current = this._quota[key];
        const fresh = () => ({pct: reading.pct, resetsAt: reading.resetsAt ?? null, at, step: highestStep(steps, reading.pct)});
        if (!current) {
            this._quota[key] = fresh();
        } else if (reading.resetsAt !== null && current.resetsAt !== null && reading.resetsAt > current.resetsAt + SAME_WINDOW_MS) {
            this._quota[key] = fresh();
        } else if (reading.resetsAt !== null && current.resetsAt !== null && reading.resetsAt < current.resetsAt - SAME_WINDOW_MS) {
            return;
        } else if (reading.pct > current.pct) {
            current.pct = reading.pct;
            current.at = at;
            if (current.resetsAt === null)
                current.resetsAt = reading.resetsAt ?? null;
            const step = highestStep(steps, reading.pct);
            if (step > current.step) {
                current.step = step;
                const high = reading.pct >= settings.quotaHigh;
                const phrase = `${key === 'fiveHour' ? 'quota5h' : 'quota7d'}${high ? 'High' : ''}`;
                this._addNotice(`quota:${key}`, high ? 'quotaHigh' : 'quota', at + settings.settleMs, at, {
                    phrase,
                    vars: {
                        pct: Math.round(reading.pct),
                        time: current.resetsAt === null ? '?' : formatClock(current.resetsAt),
                    },
                });
            }
        }
        if (key === 'fiveHour' && (this._quota.fiveHour.pct >= settings.quotaHigh || this._quotaBackWanted))
            this._scheduleQuotaBack(at);
    }

    _scheduleQuotaBack(at) {
        const reading = this._quota.fiveHour;
        if (!reading || reading.resetsAt === null || reading.resetsAt <= at || reading.resetsAt === this._quotaBackDoneFor)
            return;
        this._quotaBackAt = reading.resetsAt;
        this._quotaBackWanted = false;
    }

    _addNotice(key, kind, dueAt, createdAt, data = {}) {
        this._notices.set(key, {
            key, kind, dueAt, createdAt, muted: false,
            priority: PRIORITY[kind] ?? 1, sequence: ++this._sequence,
            sessionId: data.sessionId ?? null, stage: data.stage ?? 0,
            phrase: data.phrase ?? null, vars: data.vars ?? {},
        });
    }

    _dropNotice(key) {
        this._notices.delete(key);
    }

    _hide(at) {
        if (!this._shown)
            return;
        this._effects.push({type: 'hideBubble', id: this._shown.id});
        this._shown = null;
        this._hiddenAt = at;
    }

    _log(at, what, fields = {}) {
        this._journal.push({at, what, ...fields});
        if (this._journal.length > JOURNAL_MAX)
            this._journal.splice(0, this._journal.length - JOURNAL_MAX);
    }

    _phrase(key, vars = {}) {
        const pick = source => {
            const value = source?.[key];
            const texts = (Array.isArray(value) ? value : [value]).filter(text => typeof text === 'string' && text !== '');
            return texts.length > 0 ? texts : null;
        };
        let variants = pick(this._phrases[this._settings.tone]) ?? pick(this._phrases.sober);
        if (!variants) {
            const staged = /^(.+)\.(\d+)$/.exec(key);
            if (staged && Number(staged[2]) > 0)
                return this._phrase(`${staged[1]}.${Number(staged[2]) - 1}`, vars);
            variants = [key];
        }
        const turn = this._phraseTurns[key] ?? 0;
        this._phraseTurns[key] = turn + 1;
        return variants[turn % variants.length].replace(/\{(\w+)\}/g, (whole, name) => (name in vars ? String(vars[name]) : whole));
    }

    _quote(detail) {
        const clean = oneLine(detail);
        const [open, close] = this._format.quote;
        return clean && !this._env.discreet ? [`${open}${truncate(clean, DETAIL_MAX)}${close}`] : [];
    }

    _choices(phrase) {
        const choices = CHOICES[phrase];
        if (!choices)
            return null;
        const buttons = this._phrases.buttons ?? {};
        return choices.map(({key, label, action}) => ({label: buttons[key] || label, action}));
    }

    _evaluate(at) {
        this._now = at;
        const settings = this._settings;
        let forgotten = false;
        for (const session of this._sessions.values()) {
            if (session.state === 'done' && at >= session.since + settings.doneRestMs) {
                session.state = 'idle';
                this._dropNotice(`attn:${session.id}`);
                if (this._shown?.key === `attn:${session.id}`)
                    this._hide(at);
            }
            if (session.state === 'permission' && !session.uncertain && !session.waitConfirmed &&
                at >= session.since + settings.staleMs) {
                session.uncertain = true;
                this._dropNotice(`attn:${session.id}`);
                if (this._shown?.key === `attn:${session.id}`)
                    this._hide(at);
                this._log(at, 'state', {session: session.id, state: 'uncertain', why: 'unconfirmed wait'});
            }
            if (session.state === 'idle' && !session.forgottenAnnounced && at >= session.since + settings.forgottenMs)
                forgotten = true;
            if (session.request && at >= session.request.since + settings.requestWaitMs)
                this._end(session, session.request.id, at);
        }
        if (forgotten && !this._env.quiet && !this._notices.has('forgotten') && !this._replaying) {
            const due = Math.max(at + settings.settleMs, this._lastForgottenAt + settings.forgottenGapMs);
            this._addNotice('forgotten', 'forgotten', due, at);
        }
        if (this._quotaBackAt !== null && at >= this._quotaBackAt) {
            this._quotaBackDoneFor = this._quotaBackAt;
            this._quotaBackAt = null;
            const week = this._quota.sevenDay;
            if (!(week && week.pct >= 100 && week.resetsAt !== null && week.resetsAt > at))
                this._addNotice('quotaBack', 'quotaBack', at, at, {phrase: 'quotaBack'});
        }
        if (this._shown && at >= this._shown.hideAt)
            this._hide(at);
        this._pick(at);
    }

    _pick(at) {
        if (this._replaying)
            return;
        const due = [...this._notices.values()].filter(notice => notice.dueAt !== null && notice.dueAt <= at);
        if (due.length === 0)
            return;
        if (this._env.quiet) {
            for (const notice of due) {
                if (!notice.muted) {
                    notice.muted = true;
                    this._stats.bubblesMuted++;
                    this._log(at, 'muted', {kind: notice.kind, session: notice.sessionId, why: 'quiet mode'});
                }
                if (!notice.key.startsWith('attn:') || notice.kind === 'done')
                    this._notices.delete(notice.key);
            }
            return;
        }
        due.sort((a, b) => b.priority - a.priority || a.createdAt - b.createdAt || a.sequence - b.sequence);
        if (this._shown?.decision)
            return;
        if (this._shown) {
            const best = due[0];
            const yields = this._shown.hideAt === Infinity && !this._shown.hovered;
            if (!yields && (!ATTENTION.includes(best.kind) || best.priority <= this._shown.priority))
                return;
            this._hide(at);
        } else if (at < this._hiddenAt + this._settings.gapMs) {
            return;
        }
        for (const notice of due) {
            const content = this._compose(notice, at);
            if (!content) {
                this._notices.delete(notice.key);
                continue;
            }
            this._show(notice, content, at);
            return;
        }
    }

    _compose(notice, at) {
        const session = notice.sessionId ? this._sessions.get(notice.sessionId) : null;
        if (notice.sessionId && !session)
            return null;
        if (ATTENTION.includes(notice.kind)) {
            if (session.state !== notice.kind || session.seen)
                return null;
            if (notice.kind === 'permission' && notice.stage >= 1 && !session.waitConfirmed) {
                this._log(at, 'skipped', {kind: notice.kind, session: session.id, why: 'unconfirmed wait'});
                return null;
            }
            const decision = notice.kind === 'permission' ? this._decision(session) : null;
            if (decision) {
                return {
                    kind: 'permission', stage: notice.stage, sessionId: session.id, lines: [decision.line],
                    mood: attentionMood(notice.stage + 1), sticky: false, actions: true, decision: decision.payload,
                    until: session.request.since + this._settings.requestWaitMs,
                };
            }
            const stages = (this._settings.remind?.[notice.kind] ?? []).length;
            const vars = {name: this._name(session), duration: formatDuration(at - session.since, this._format), reason: session.detail};
            return {
                kind: notice.kind, stage: notice.stage, sessionId: session.id,
                lines: [this._phrase(`${notice.kind}.${Math.min(notice.stage, stages)}`, vars),
                    ...(notice.kind === 'failed' ? [] : this._quote(session.detail))],
                mood: notice.kind === 'failed' ? 'error' : attentionMood(notice.stage + 1),
                sticky: notice.stage >= 1 && notice.kind !== 'failed',
                actions: true,
            };
        }
        if (notice.kind === 'done') {
            if (session.state !== 'done' || session.seen)
                return null;
            const together = [...this._notices.values()]
                .filter(other => other.kind === 'done' && this._sessions.get(other.sessionId)?.state === 'done')
                .sort((a, b) => a.sequence - b.sequence);
            if (together.length >= 2) {
                const names = together.map(other => this._name(this._sessions.get(other.sessionId)));
                const separator = this._format.list;
                const listed = names.length > 3 ? `${names.slice(0, 3).join(separator)}…` : names.join(separator);
                return {
                    kind: 'doneMany', stage: 0, sessionId: null, merged: together.map(other => other.key),
                    lines: [this._phrase('doneMany', {n: together.length, names: listed})],
                    mood: 'happy', sticky: false, actions: false,
                };
            }
            const vars = {name: this._name(session), n: session.background};
            return {
                kind: 'done', stage: 0, sessionId: session.id,
                lines: [this._phrase(session.background > 0 ? 'doneBackground' : 'done.0', vars), ...this._quote(session.detail)],
                mood: 'happy', sticky: false, actions: true,
            };
        }
        if (notice.kind === 'forgotten') {
            const idle = [...this._sessions.values()].filter(candidate => candidate.state === 'idle' &&
                !candidate.forgottenAnnounced && at >= candidate.since + this._settings.forgottenMs);
            if (idle.length === 0)
                return null;
            for (const candidate of idle)
                candidate.forgottenAnnounced = true;
            this._lastForgottenAt = at;
            if (idle.length === 1) {
                return {
                    kind: 'forgotten', stage: 0, sessionId: idle[0].id,
                    lines: [this._phrase('forgotten', {name: this._name(idle[0]), duration: formatDuration(at - idle[0].since, this._format)})],
                    mood: 'calm', sticky: false, actions: false,
                };
            }
            return {
                kind: 'forgottenMany', stage: 0, sessionId: null,
                lines: [this._phrase('forgottenMany', {n: idle.length, duration: formatDuration(this._settings.forgottenMs, this._format)})],
                mood: 'calm', sticky: false, actions: false,
            };
        }
        if (notice.kind === 'suspended') {
            if (!session.suspended)
                return null;
            return {
                kind: 'suspended', stage: 0, sessionId: session.id,
                lines: [this._phrase('suspended', {name: this._name(session)})],
                mood: 'calm', sticky: false, actions: false,
            };
        }
        const phrase = notice.phrase ?? notice.kind;
        const vars = session ? {name: this._name(session), ...notice.vars} : notice.vars;
        return {
            kind: phrase, stage: 0, sessionId: session?.id ?? null,
            lines: [this._phrase(phrase, vars)],
            mood: MOODS[phrase] ?? 'calm', sticky: false, actions: false,
            choices: this._choices(phrase),
        };
    }

    _show(notice, content, at) {
        const settings = this._settings;
        const length = content.lines.join(' ').length;
        const close = this._env.closeMs;
        const duration = typeof content.duration === 'number' ? content.duration
            : close === null ? Infinity
            : typeof close === 'number' ? close
            : content.sticky ? settings.stickyMaxMs
            : Math.min(settings.bubbleMaxMs, settings.bubbleMs + settings.bubbleMsPerChar * length);
        const bubble = {
            type: 'bubble', id: ++this._bubbleId, kind: content.kind, sessionId: content.sessionId,
            stage: content.stage, lines: content.lines, mood: content.mood,
            sticky: content.sticky, actions: content.actions, hideAt: content.until ?? at + duration,
            choices: content.choices ? JSON.parse(JSON.stringify(content.choices)) : null,
            decision: content.decision ? JSON.parse(JSON.stringify(content.decision)) : null,
        };
        this._shown = {
            id: bubble.id, key: notice.key, sessionId: content.sessionId,
            priority: notice.priority, hideAt: bubble.hideAt, duration, hovered: false, decision: !!content.decision,
            until: content.until ?? null,
        };
        this._effects.push(bubble);
        this._stats.bubblesShown++;
        this._log(at, 'bubble', {kind: content.kind, session: content.sessionId, stage: content.stage});

        if (ATTENTION.includes(notice.kind)) {
            const session = this._sessions.get(notice.sessionId);
            session.shown = notice.stage + 1;
            const delays = settings.remind?.[notice.kind] ?? [];
            if (notice.stage < delays.length) {
                const spacing = delays[notice.stage] - (notice.stage > 0 ? delays[notice.stage - 1] : 0);
                notice.dueAt = Math.max(session.since + delays[notice.stage], at + spacing);
                notice.stage++;
                notice.createdAt = at;
            } else {
                this._notices.delete(notice.key);
            }
            return;
        }
        for (const key of content.merged ?? [notice.key]) {
            const merged = this._notices.get(key);
            const session = merged?.sessionId ? this._sessions.get(merged.sessionId) : null;
            if (session && merged.kind === 'done')
                session.shown = 1;
            this._notices.delete(key);
        }
    }
}
