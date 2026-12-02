// Tableau des sessions : le menu qui s'ouvre au clic sur le chat. Il sert aussi
// de mode d'emploi, puisque chaque geste y a sa commande.
import Clutter from 'gi://Clutter';
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';

import {formatClock} from '../core/text.js';
import * as Style from './style.js';

const MAX_LINES = 12;
const DOTS = {permission: '🔴', question: '🔴', failed: '🔴', done: '🟡', busy: '🟢', idle: '⚪'};

function dotFor(line) {
    if (line.suspended)
        return '⏸️';
    if (line.uncertain)
        return '❔';
    if (line.seen && line.state !== 'busy')
        return '⚪';
    return DOTS[line.state] ?? '⚪';
}

function quotaText(quota) {
    const parts = [];
    const five = quota?.fiveHour;
    if (five) {
        const back = five.resetsAt === null ? '' : ` (retour ${formatClock(five.resetsAt)})`;
        parts.push(five.stale ? `5 h : donnée ancienne${back}` : `5 h : ${five.pct} %${back}`);
    }
    const seven = quota?.sevenDay;
    if (seven)
        parts.push(seven.stale ? '7 j : donnée ancienne' : `7 j : ${seven.pct} %`);
    return parts.length > 0 ? `Quota · ${parts.join(' · ')}` : 'Quota : pas encore de donnée';
}

export class TableMenu {
    /**
     * @param {Clutter.Actor} source - acteur au-dessus duquel le menu se place
     * @param {Clutter.Actor} owner - acteur qui ouvre et ferme le menu (la tête du chat)
     * @param {object} hooks - onAction(action), onOpenChanged(open), describeHealth()
     */
    constructor(source, owner, {onAction, onOpenChanged, describeHealth}) {
        this._onAction = onAction;
        this._describeHealth = describeHealth;
        this._signature = '';
        this._acting = false;
        this._menu = new PopupMenu.PopupMenu(source, 0.5, St.Side.BOTTOM);
        Main.uiGroup.add_child(this._menu.actor);
        this._menu.actor.hide();
        this._manager = new PopupMenu.PopupMenuManager(owner);
        this._manager.addMenu(this._menu);
        this._menu.connect('open-state-changed', (menu, open) => onOpenChanged(open));
    }

    get isOpen() {
        return this._menu.isOpen;
    }

    toggle(view, extras) {
        if (!this._menu.isOpen)
            this.refresh(view, extras, true);
        this._menu.toggle();
    }

    close() {
        this._menu.close();
    }

    /** Reconstruit le contenu si quelque chose a changé. */
    refresh(view, extras = {}, force = false) {
        // Pendant qu'un clic sur une ligne est traité, on ne touche pas aux lignes :
        // les détruire empêcherait le Shell de fermer le menu et de rendre le clavier.
        if (!view || this._acting)
            return;
        const health = this._describeHealth();
        const signature = JSON.stringify([view.sessions.map(line => [line.id, line.name, line.label,
            line.sinceText, line.contextPct, line.background, line.seen]), view.quota, view.quiet,
        view.discreet, view.badge, extras, health]);
        if (!force && signature === this._signature)
            return;
        this._signature = signature;
        const menu = this._menu;
        menu.removeAll();

        const count = view.sessions.length;
        this._title(count === 0 ? 'Aucune session Claude Code' : `${count} session${count > 1 ? 's' : ''} Claude Code`);
        for (const line of view.sessions.slice(0, MAX_LINES)) {
            const item = new PopupMenu.PopupMenuItem(`${dotFor(line)}  ${line.name}`);
            const parts = [line.label, line.sinceText];
            if (line.contextPct !== null)
                parts.push(`contexte ${line.contextPct} %`);
            if (line.background > 0)
                parts.push(`${line.background} tâche(s) de fond`);
            item.add_child(new St.Label({
                text: parts.join(' · '),
                style_class: 'dim-label',
                style: Style.MENU_DETAIL,
                x_expand: true,
                x_align: Clutter.ActorAlign.END,
                y_align: Clutter.ActorAlign.CENTER,
            }));
            item.connect('activate', () => this._act({type: 'go', sessionId: line.id}));
            menu.addMenuItem(item);
        }
        if (count > MAX_LINES)
            this._title(`… et ${count - MAX_LINES} autres`);

        menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem());
        this._title(quotaText(view.quota));
        menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem());

        if (view.badge)
            this._command('Tout marquer comme vu', {type: 'seenAll'});
        this._switch('Silence', view.quiet, value => ({type: 'quiet', value}));
        this._switch('Mode discret (aucun mot des sessions)', view.discreet, value => ({type: 'discreet', value}));
        if (!extras.safe) {
            this._command('Caresser', {type: 'petCommand'});
            this._command('Jouer au laser (clic du milieu)', {type: 'play'});
        }
        if (extras.moved)
            this._command('Revenir dans le coin', {type: 'resetHome'});
        menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem());
        this._title(health);
    }

    destroy() {
        this._manager.removeMenu(this._menu);
        this._menu.destroy();
    }

    _act(action) {
        this._acting = true;
        try {
            this._onAction(action);
        } finally {
            this._acting = false;
        }
    }

    _title(text) {
        const item = new PopupMenu.PopupMenuItem(text, {reactive: false});
        item.label.add_style_class_name('dim-label');
        this._menu.addMenuItem(item);
    }

    _command(text, action) {
        const item = new PopupMenu.PopupMenuItem(text);
        item.connect('activate', () => this._act(action));
        this._menu.addMenuItem(item);
    }

    _switch(text, active, toAction) {
        const item = new PopupMenu.PopupSwitchMenuItem(text, active === true);
        item.connect('toggled', (source, value) => {
            this._act(toAction(value));
            // Basculé par son bouton ou au clavier, l'interrupteur ne ferme pas le menu
            // de lui-même : on le ferme, pour ne pas laisser un tableau périmé à l'écran.
            this._menu.close();
        });
        this._menu.addMenuItem(item);
    }
}
