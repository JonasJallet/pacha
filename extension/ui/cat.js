// Le chat à l'écran : une tête qui dépasse du bord bas, trois poses (caché, au
// guet, sorti), une pastille, un accessoire selon l'humeur, la bulle et le menu.
//
// Ce fichier ne décide de rien : il montre ce que le moteur lui donne et lui
// rapporte les gestes de Jonas. Aucune animation ne tourne en boucle.
import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {Bubble} from './bubble.js';
import {TableMenu} from './menu.js';
import {Play} from './play.js';
import {now} from './scheduler.js';
import * as Style from './style.js';

const Mode = Clutter.AnimationMode;

// Part de la tête cachée sous le bord de l'écran, pour chaque pose.
const POSE = {up: 0, peek: 0.44, hidden: 0.74};

const KIND_PROPS = {
    permission: '🔑', question: '❓', failed: '💥', done: '✅', doneMany: '✅', welcomeBack: '👋',
    quota5h: '🍽️', quota5hHigh: '🍽️', quota7d: '🍽️', quota7dHigh: '🍽️', quotaBack: '🍗',
    context: '🧶', contextHigh: '🧶', cleared: '🎉', hello: '👋', pet: '💗', test: '✅',
    playEnd: '😼', sick: '🤒', suspended: '⏸️', forgotten: '💤', forgottenMany: '💤',
};
const STAGE_PROPS = ['', '❗', '‼️'];

const BOB = [
    {scale_y: 1.07, scale_x: 0.96, d: 130, m: Mode.EASE_OUT_QUAD},
    {scale_y: 1, scale_x: 1, d: 320, m: Mode.EASE_OUT_BOUNCE},
];
const MOVES = {
    calme: BOB, attend: BOB, quota: BOB, contexte: BOB,
    insiste: [
        {rotation_angle_z: -6, d: 90}, {rotation_angle_z: 6, d: 120},
        {rotation_angle_z: -4, d: 110}, {rotation_angle_z: 0, d: 140, m: Mode.EASE_OUT_QUAD},
    ],
    crie: [
        {scale_x: 1.12, scale_y: 1.12, rotation_angle_z: -9, d: 90}, {rotation_angle_z: 9, d: 110},
        {rotation_angle_z: -9, d: 110}, {rotation_angle_z: 9, d: 110},
        {scale_x: 1, scale_y: 1, rotation_angle_z: 0, d: 200, m: Mode.EASE_OUT_BACK},
    ],
    erreur: [
        {rotation_angle_z: 10, d: 500, m: Mode.EASE_OUT_QUAD},
        {rotation_angle_z: 0, d: 600, delay: 1200},
    ],
    content: [
        {translation_y: -14, d: 160, m: Mode.EASE_OUT_QUAD},
        {translation_y: 0, d: 380, m: Mode.EASE_OUT_BOUNCE},
    ],
    fete: [
        {translation_y: -22, rotation_angle_z: -8, d: 180, m: Mode.EASE_OUT_QUAD},
        {translation_y: 0, rotation_angle_z: 8, d: 200},
        {translation_y: -14, rotation_angle_z: -4, d: 160},
        {translation_y: 0, rotation_angle_z: 0, d: 360, m: Mode.EASE_OUT_BOUNCE},
    ],
};
const PURR = [
    {scale_y: 0.93, scale_x: 1.06, d: 120}, {scale_y: 1.03, scale_x: 0.98, d: 140},
    {scale_y: 0.96, scale_x: 1.03, d: 120}, {scale_y: 1, scale_x: 1, d: 260, m: Mode.EASE_OUT_BOUNCE},
];
const NEUTRAL = {scale_x: 1, scale_y: 1, rotation_angle_z: 0, translation_y: 0};

function clamp(value, low, high) {
    return Math.max(low, Math.min(value, high));
}

export class CatView {
    /**
     * @param {object} options
     * @param {object} options.settings - réglages (size, marginRight, animationBudgetMs…)
     * @param {string} options.imagesDir - dossier des portraits livrés avec l'extension
     * @param {object} options.portraits - portraits de Jonas, par humeur : {malade: {key, icon}}
     * @param {boolean} options.safe - mode sans échec : ni animation ni jeu
     * @param {number|null} options.home - place du chat, de 0 (gauche) à 1 (droite)
     * @param {object} options.scheduler - minuteur unique de l'extension
     * @param {Function} options.onAction - reçoit les gestes de Jonas
     * @param {Function} options.onError - reçoit toute erreur d'un rappel
     * @param {Function} options.describeHealth - texte d'état pour le bas du menu
     */
    constructor({settings, imagesDir, portraits, safe, home, scheduler, onAction, onError, describeHealth}) {
        this._settings = settings;
        this._imagesDir = imagesDir;
        this._portraits = portraits ?? {};
        this._safe = safe === true;
        // La place : un nombre, ou {screen, fraction} (programme natif, plusieurs écrans) dont
        // l'extension ne prend que la fraction, sur son écran.
        const fraction = typeof home === 'number' ? home : home?.fraction;
        this._home = typeof fraction === 'number' ? clamp(fraction, 0, 1) : null;
        this._scheduler = scheduler;
        this._emit = onAction;
        this._onError = onError;
        this._destroyed = false;
        this._pose = 'hidden';
        this._restPose = 'hidden';
        this._bubbleId = null;
        this._menuOpen = false;
        this._hover = false;
        this._view = null;
        this._image = null;
        this._propText = '';
        this._badgeText = '';
        this._size = settings.size;
        this._budget = {hour: -1, used: 0};
        this._stroke = {x: null, direction: 0, turns: [], last: 0};
        this._play = null;
        this._signals = [];

        this._guard = callback => (...args) => {
            if (this._destroyed)
                return Clutter.EVENT_PROPAGATE;
            try {
                return callback(...args) ?? Clutter.EVENT_PROPAGATE;
            } catch (error) {
                this._onError(error);
                return Clutter.EVENT_PROPAGATE;
            }
        };

        // Racine aux dimensions de l'écran, non réactive : les clics la traversent.
        // Le Shell la cache seul quand une fenêtre passe en plein écran.
        this._root = new St.Widget({name: 'chatMemeRoot', reactive: false, clip_to_allocation: true});
        this._layer = new St.Widget({reactive: false});
        this._root.add_child(this._layer);
        // La racine est placée sur l'écran principal avant d'être confiée au Shell :
        // c'est d'après sa place qu'il décide de la cacher en plein écran.
        const monitor = Main.layoutManager.primaryMonitor;
        if (monitor) {
            this._root.set_position(monitor.x, monitor.y);
            this._root.set_size(monitor.width, monitor.height);
        }
        try {
            Main.layoutManager.addChrome(this._root, {trackFullscreen: true});
            this._build(describeHealth);
            this.relayout();
        } catch (error) {
            this.destroy();
            throw error;
        }
    }

    _build(describeHealth) {
        this._box = new St.Widget({reactive: false});
        this._head = new St.Icon();
        this._head.set_pivot_point(0.5, 1);
        this._prop = new St.Label({style: Style.PROP, opacity: 0});
        this._prop.set_pivot_point(0.5, 0.5);
        this._badge = new St.Label({visible: false});
        this._badge.set_pivot_point(0.5, 0.5);
        this._button = new St.Button({
            reactive: true, track_hover: true, can_focus: false,
            button_mask: St.ButtonMask.ONE | St.ButtonMask.TWO | St.ButtonMask.THREE,
        });
        for (const child of [this._head, this._prop, this._badge, this._button])
            this._box.add_child(child);
        this._layer.add_child(this._box);
        // Point d'accroche du menu : fixe, au sommet de la tête sortie, pour que le
        // menu ne recouvre pas le chat quand celui-ci se lève.
        this._anchor = new St.Widget({reactive: false});
        this._layer.add_child(this._anchor);

        // La bulle et le menu ne sont fabriqués qu'à leur première utilisation : un
        // chat qui n'a rien dit ne coûte que sa tête.
        this._bubble = null;
        this._menu = null;
        this._describeHealth = describeHealth;

        this._connect(this._button, 'clicked', (button, which) => {
            if (this.playing)
                this._play.stop();
            else if (which === 2)
                this.startPlay();
            else
                this._ensureMenu().toggle(this._view, this._menuExtras());
        });
        this._connect(this._button, 'notify::hover', () => {
            this._hover = this._button.hover;
            if (!this._hover)
                this._stroke = {...this._stroke, x: null, direction: 0, turns: []};
            this._settle();
        });
        this._connect(this._button, 'scroll-event', (actor, event) => {
            this._petted(event.get_time());
            return Clutter.EVENT_STOP;
        });
        this._connect(this._button, 'motion-event', (actor, event) => this._onStroke(event));
        const theme = St.ThemeContext.get_for_stage(global.stage);
        this._connect(theme, 'notify::scale-factor', () => this.relayout());
        this._setImage('calme');
    }

    _connect(object, signal, callback) {
        this._signals.push([object, object.connect(signal, this._guard(callback))]);
    }

    _ensureBubble() {
        if (!this._bubble) {
            this._bubble = new Bubble({
                onGo: this._guard(sessionId => this._emit({type: 'go', sessionId})),
                onSeen: this._guard(sessionId => this._emit({type: 'seen', sessionId})),
                onClose: this._guard(() => {
                    this._bubbleId = null;
                    this._bubble.hide(this._time(160));
                    this._emit({type: 'bubbleClosed'});
                    this._refresh();
                }),
            });
            this._layer.add_child(this._bubble.actor);
        }
        return this._bubble;
    }

    _ensureMenu() {
        if (!this._menu) {
            this._menu = new TableMenu(this._anchor, this._button, {
                onAction: this._guard(action => {
                    if (action.type === 'petCommand')
                        this.pet();
                    else
                        this._emit(action);
                }),
                onOpenChanged: this._guard(open => {
                    this._menuOpen = open;
                    if (open)
                        this._emit({type: 'menuOpened'});
                    this._settle();
                }),
                describeHealth: this._describeHealth,
            });
        }
        return this._menu;
    }

    // ─────────────────────────── mise en place ───────────────────────────

    /** Replace le chat sur l'écran principal (au démarrage, ou quand les écrans changent). */
    relayout() {
        const monitor = Main.layoutManager.primaryMonitor;
        if (!monitor) {
            this._root.hide();
            return;
        }
        // Un jeu en cours s'arrête : sa bande est aux dimensions de l'ancien écran.
        if (this._play?.running)
            this._play.stop();
        const scale = St.ThemeContext.get_for_stage(global.stage).scale_factor;
        const size = Math.round(this._settings.size * scale);
        this._size = size;
        this._root.set_position(monitor.x, monitor.y);
        this._root.set_size(monitor.width, monitor.height);
        this._layer.set_position(0, 0);
        this._layer.set_size(monitor.width, monitor.height);
        this._head.icon_size = this._settings.size;
        this._head.set_position(0, 0);
        this._box.set_size(size, size);
        const span = Math.max(0, monitor.width - size);
        const corner = clamp(monitor.width - size - this._settings.marginRight * scale, 0, span);
        this._box.set_position(Math.round(this._home === null ? corner : this._home * span), monitor.height - size);
        this._box.translation_x = 0;
        this._box.translation_y = POSE[this._pose] * size;
        // Zone sensible : un rectangle inscrit dans la tête, pas tout le carré de l'image.
        this._button.set_position(Math.round(size * 0.14), Math.round(size * 0.04));
        this._button.set_size(Math.round(size * 0.72), Math.round(size * 0.96));
        // Accessoire sur l'oreille gauche, pastille sur l'oreille droite : ils ne se gênent pas.
        this._prop.set_position(-Math.round(size * 0.1), -Math.round(size * 0.1));
        this._badge.set_position(Math.round(size * 0.74), Math.round(size * 0.03));
        this._anchor.set_position(this._box.x, monitor.height - size - 4);
        this._anchor.set_size(size, 1);
        // Le Shell a pu décider du masquage en plein écran d'après l'ancienne place.
        this._root.visible = !(global.window_group.visible && monitor.inFullscreen);
        if (this._bubbleId !== null && this._bubble) {
            const [anchorX, anchorY] = this._bubbleAnchor();
            this._bubble.place(anchorX, anchorY, this._layer.width);
        }
    }

    applySettings(settings) {
        this._settings = settings;
        this.relayout();
    }

    setPortraits(portraits) {
        this._portraits = portraits ?? {};
        this._image = null;
        this._refresh();
    }

    /** Cache le chat pendant la vue d'ensemble. */
    setObscured(obscured) {
        this._layer.visible = !obscured;
    }

    resetHome() {
        this._home = null;
        this.relayout();
    }

    get moved() {
        return this._home !== null;
    }

    // ─────────────────────────── ce que dit le moteur ───────────────────────────

    /** Met à jour pose de repos, pastille, humeur et menu. */
    update(view) {
        this._view = view;
        this._restPose = view.pose;
        this._setBadge(view.badge);
        this._refresh();
        if (this._menu?.isOpen)
            this._menu.refresh(view, this._menuExtras());
    }

    showBubble(effect) {
        this._bubbleId = effect.id;
        this._setImage(effect.mood);
        const stage = STAGE_PROPS[Math.min(effect.stage ?? 0, STAGE_PROPS.length - 1)];
        this._setProp(stage || KIND_PROPS[effect.kind] || '');
        this._settle();
        this._express(effect.mood);
        const [anchorX, anchorY] = this._bubbleAnchor();
        this._ensureBubble().show(effect, anchorX, anchorY, this._layer.width, this._time(220));
    }

    /** Point que la bulle désigne : le sommet de la tête sortie. */
    _bubbleAnchor() {
        return [
            this._box.x + this._box.translation_x + this._size / 2,
            this._box.y + POSE.up * this._size + this._size * 0.02,
        ];
    }

    hideBubble(id) {
        if (this._bubbleId !== id)
            return;
        this._bubbleId = null;
        this._bubble?.hide(this._time(160));
        this._refresh();
    }

    /** Caresse demandée par le menu ou par la commande `chat-meme caresse`. */
    pet() {
        this._purr();
        this._emit({type: 'pet'});
    }

    startPlay() {
        if (this._safe || this._play?.running)
            return;
        this._menu?.close();
        this._play?.destroy();
        this._play = new Play({
            layer: this._layer, box: this._box, head: this._head, size: this._size,
            settings: this._settings, scheduler: this._scheduler, guard: this._guard,
            onEnd: this._guard(({catches, x}) => {
                this._button.reactive = true;
                const span = Math.max(1, this._layer.width - this._size);
                this._home = clamp(x / span, 0, 1);
                this.relayout();
                this._emit({type: 'home', fraction: this._home});
                if (catches > 0)
                    this._emit({type: 'playEnd', n: catches});
                this._settle();
            }),
        });
        // Pendant le jeu, la tête laisse passer la souris : le point rouge qui la survole
        // n'est pas une caresse, et un clic n'importe où arrête le jeu.
        this._button.reactive = false;
        this._play.start();
        this._setProp('🔴');
        this._settle();
    }

    get playing() {
        return this._play?.running === true;
    }

    destroy() {
        if (this._destroyed)
            return;
        this._destroyed = true;
        for (const [object, id] of this._signals)
            object.disconnect(id);
        this._signals = [];
        this._play?.destroy();
        this._play = null;
        this._menu?.destroy();
        this._menu = null;
        Main.layoutManager.removeChrome(this._root);
        this._root.destroy();
    }

    // ─────────────────────────── apparence ───────────────────────────

    _menuExtras() {
        return {safe: this._safe, moved: this.moved};
    }

    /** Hors bulle : portrait et accessoire de repos, puis pose. */
    _refresh() {
        if (this._bubbleId === null && !this.playing) {
            const sick = this._safe || this._view?.sick === true;
            this._setImage(sick ? 'malade' : 'calme');
            this._setProp(sick ? '🤒' : '');
            this._head.rotation_angle_z = sick ? 10 : 0;
        }
        this._settle();
    }

    _settle() {
        let pose = this._restPose;
        if (this._bubbleId !== null || this._menuOpen || this.playing)
            pose = 'up';
        else if (this._hover && pose === 'hidden')
            pose = 'peek';
        if (pose === this._pose)
            return;
        this._pose = pose;
        const rising = pose === 'up';
        this._box.ease({
            translation_y: POSE[pose] * this._size,
            duration: this._time(rising ? 420 : 320),
            mode: rising ? Mode.EASE_OUT_BACK : Mode.EASE_IN_OUT_QUAD,
        });
    }

    _setImage(mood) {
        // Portrait de Jonas pour cette humeur s'il existe, sinon ceux livrés avec le chat.
        const own = this._portraits[mood] ?? (mood === 'malade' ? null : this._portraits.calme);
        const path = `${this._imagesDir}/${mood === 'malade' ? 'malade.png' : 'poli.png'}`;
        const key = own?.key ?? path;
        if (key === this._image)
            return;
        this._image = key;
        this._head.gicon = own?.icon ?? new Gio.FileIcon({file: Gio.File.new_for_path(path)});
    }

    _setProp(text) {
        if (text === this._propText)
            return;
        this._propText = text;
        this._prop.remove_all_transitions();
        if (text === '') {
            this._prop.ease({opacity: 0, duration: this._time(160), mode: Mode.EASE_OUT_QUAD});
            return;
        }
        this._prop.text = text;
        this._prop.set({opacity: 255, scale_x: 0.3, scale_y: 0.3});
        this._prop.ease({scale_x: 1, scale_y: 1, duration: this._time(260), mode: Mode.EASE_OUT_BACK});
    }

    _setBadge(badge) {
        const text = badge ? `${badge.count}|${badge.tone}` : '';
        if (text === this._badgeText)
            return;
        this._badgeText = text;
        this._badge.remove_all_transitions();
        if (!badge) {
            this._badge.visible = false;
            return;
        }
        this._badge.text = String(badge.count);
        this._badge.style = badge.tone === 'urgent' ? Style.BADGE.urgent : Style.BADGE.info;
        this._badge.visible = true;
        this._badge.set({scale_x: 1.5, scale_y: 1.5});
        this._badge.ease({scale_x: 1, scale_y: 1, duration: this._time(240), mode: Mode.EASE_OUT_BACK});
    }

    // ─────────────────────────── mouvement ───────────────────────────

    /**
     * Durée accordée à une animation. Zéro en mode sans échec, ou quand le
     * budget de l'heure est dépensé : l'état final s'applique alors d'un coup.
     */
    _time(milliseconds) {
        if (this._safe)
            return 0;
        const hour = Math.floor(now() / 3600000);
        if (hour !== this._budget.hour)
            this._budget = {hour, used: 0};
        if (this._budget.used + milliseconds > this._settings.animationBudgetMs)
            return 0;
        this._budget.used += milliseconds;
        return milliseconds;
    }

    get animationSpent() {
        return this._budget.used;
    }

    _express(mood) {
        const steps = MOVES[mood];
        if (!steps)
            return;
        const total = steps.reduce((sum, step) => sum + step.d + (step.delay ?? 0), 0);
        this._sequence(steps, this._time(total) > 0);
    }

    _purr() {
        if (this._safe)
            return;
        this._sequence(PURR, true);
        for (const delay of [0, 180])
            this._heart(delay);
    }

    /** Enchaîne des étapes sur le portrait. Chaque suite se termine au repos. */
    _sequence(steps, allowed) {
        const head = this._head;
        // Une suite interrompue à mi-chemin laisserait le portrait déformé ou décalé :
        // chaque suite repart du repos.
        head.remove_all_transitions();
        head.set(NEUTRAL);
        if (!allowed)
            return;
        const run = index => {
            if (index >= steps.length || this._destroyed)
                return;
            const {d, m, delay, ...properties} = steps[index];
            head.ease({
                ...properties,
                duration: d,
                delay: delay ?? 0,
                mode: m ?? Mode.EASE_IN_OUT_QUAD,
                onComplete: () => run(index + 1),
            });
        };
        run(0);
    }

    _heart(delay) {
        const size = this._size;
        const heart = new St.Label({text: '💗', style: Style.HEART, opacity: 0});
        this._layer.add_child(heart);
        heart.set_position(
            Math.round(this._box.x + this._box.translation_x + size * (0.2 + Math.random() * 0.5)),
            Math.round(this._box.y + this._box.translation_y + size * 0.1));
        heart.ease({
            opacity: 255, duration: 120, delay,
            onComplete: () => heart.ease({
                translation_y: -size * 0.7, opacity: 0, duration: 800, mode: Mode.EASE_OUT_QUAD,
                onStopped: () => heart.destroy(),
            }),
            onStopped: finished => {
                if (!finished)
                    heart.destroy();
            },
        });
    }

    // ─────────────────────────── caresse ───────────────────────────

    /** Une caresse : la souris frotte la tête, c'est-à-dire change trois fois de sens en peu de temps. */
    _onStroke(event) {
        const [x] = event.get_coords();
        const time = event.get_time();
        const stroke = this._stroke;
        if (stroke.x === null) {
            stroke.x = x;
            return Clutter.EVENT_PROPAGATE;
        }
        const delta = x - stroke.x;
        if (Math.abs(delta) < 3)
            return Clutter.EVENT_PROPAGATE;
        const direction = Math.sign(delta);
        if (stroke.direction !== 0 && direction !== stroke.direction) {
            stroke.turns = stroke.turns.filter(turn => time - turn <= 1200);
            stroke.turns.push(time);
            if (stroke.turns.length >= 3) {
                stroke.turns = [];
                this._petted(time);
            }
        }
        stroke.direction = direction;
        stroke.x = x;
        return Clutter.EVENT_PROPAGATE;
    }

    _petted(time) {
        if (time - this._stroke.last < 900)
            return;
        this._stroke.last = time;
        this.pet();
    }
}
