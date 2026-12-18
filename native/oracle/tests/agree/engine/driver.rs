pub(super) const DRIVER: &str = r"
(() => {
    const {Engine} = globalThis.engine;
    const offset = t => (Math.floor(t / 3600000) % 2 === 0 ? 330 : -150);
    const clock = t => {
        const minutes = Math.floor(t / 60000) + offset(t);
        return ((minutes % 1440) + 1440) % 1440;
    };
    Date.prototype.getHours = function () {
        return Math.floor(clock(this.getTime()) / 60);
    };
    Date.prototype.getMinutes = function () {
        return clock(this.getTime()) % 60;
    };
    const environment = change => (change.closeMs === 'auto' ? {...change, closeMs: undefined} : change);
    let numbered = 0;
    const log = Engine.prototype._log;
    Engine.prototype._log = function (...entry) {
        numbered += 1;
        return log.apply(this, entry);
    };
    let kept = null;
    let engine = null;
    const observe = at => ({
        effects: engine.drainEffects(),
        deadline: engine.nextDeadline(),
        bubbleShown: engine.bubbleShown,
        stats: engine.stats(),
        view: engine.view(at),
        snapshot: engine.snapshot(),
        journal: engine.journal().slice(-10),
    });
    globalThis.__drive = {
        start(settings, phrases, format) {
            kept = {settings, phrases, format};
            engine = new Engine({settings, phrases, format});
        },
        step(op) {
            switch (op.op) {
            case 'hook':
                engine.hookEvent(op.event, op.at);
                break;
            case 'record':
                engine.registryRecord(op.record, op.at);
                break;
            case 'gone':
                engine.registryGone(op.pid, op.at);
                break;
            case 'sync':
                engine.registrySync(op.pids, op.at);
                break;
            case 'process':
                engine.processInfo(op.pid, op.info, op.at);
                break;
            case 'status':
                engine.statusInfo(op.info, op.at);
                break;
            case 'act':
                engine.action(op.action, op.at);
                break;
            case 'command':
                engine.command(op.name, op.at, op.vars);
                break;
            case 'environment':
                engine.setEnvironment(environment(op.change), op.at);
                break;
            case 'refresh':
                engine.requestRefresh(op.at);
                break;
            case 'beginReplay':
                engine.beginReplay();
                break;
            case 'endReplay':
                engine.endReplay(op.at);
                break;
            case 'tick':
                engine.tick(op.at);
                break;
            case 'nickname':
                engine.setNickname(op.sessionId, op.name);
                break;
            case 'title':
                engine.sessionTitle(op.sessionId, op.title, op.at);
                break;
            case 'configure':
                engine.configure({settings: op.settings, phrases: op.phrases, format: op.format});
                kept = {
                    settings: op.settings || kept.settings,
                    phrases: op.phrases || kept.phrases,
                    format: op.format || kept.format,
                };
                break;
            case 'restore':
                engine = new Engine({...kept});
                engine.restore(op.snapshot, op.at);
                break;
            default:
                throw new Error(`unknown step ${op.op}`);
            }
            return observe(op.at);
        },
        journal() {
            return engine.journal();
        },
        numbered() {
            return numbered;
        },
    };
})();
";
