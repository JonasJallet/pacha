// Bulle de parole du chat : une ou deux lignes, et deux boutons quand elle parle d'une session.
import Clutter from 'gi://Clutter';
import Pango from 'gi://Pango';
import St from 'gi://St';

import * as Style from './style.js';

// Mesures en points ; elles sont multipliées par l'échelle de l'écran.
const TAIL = 14;
const EDGE = 8;

function wrapping(label) {
    label.clutter_text.set({
        line_wrap: true,
        line_wrap_mode: Pango.WrapMode.WORD_CHAR,
        ellipsize: Pango.EllipsizeMode.NONE,
    });
    return label;
}

/** Bouton de la bulle ; son style suit le survol (le chat n'a pas de feuille de style, voir style.js). */
function button(label, styles, onClick) {
    const actor = new St.Button({label, style: styles.normal, can_focus: false, track_hover: true});
    actor.connect('notify::hover', () => {
        actor.style = actor.hover ? styles.hover : styles.normal;
    });
    actor.connect('clicked', onClick);
    return actor;
}

export class Bubble {
    /**
     * @param {object} callbacks - onGo(sessionId), onSeen(sessionId), onClose()
     */
    constructor({onGo, onSeen, onClose}) {
        this._id = null;
        this._sessionId = null;

        // Conteneur : la pointe, puis la boîte par-dessus.
        this.actor = new St.Widget({reactive: false, visible: false, opacity: 0});
        this._tail = new St.Widget({style: Style.BUBBLE_TAIL});
        this._tail.set_pivot_point(0.5, 0.5);
        this._tail.rotation_angle_z = 45;
        this._box = new St.BoxLayout({
            style: Style.BUBBLE,
            orientation: Clutter.Orientation.VERTICAL,
            reactive: true,
        });
        this._title = wrapping(new St.Label({style: Style.BUBBLE_TITLE}));
        this._quote = wrapping(new St.Label({style: Style.BUBBLE_QUOTE}));
        this._actions = new St.BoxLayout({style: Style.BUBBLE_ACTIONS, x_align: Clutter.ActorAlign.END});
        this._box.connect('button-release-event', () => {
            onClose();
            return Clutter.EVENT_STOP;
        });
        this._actions.add_child(button('Vu', Style.BUTTON, () => onSeen(this._sessionId)));
        this._actions.add_child(button('Y aller', Style.BUTTON_PRIMARY, () => onGo(this._sessionId)));
        this._box.add_child(this._title);
        this._box.add_child(this._quote);
        this._box.add_child(this._actions);
        this.actor.add_child(this._tail);
        this.actor.add_child(this._box);
    }

    get id() {
        return this._id;
    }

    /**
     * Montre la bulle au-dessus du point (anchorX, anchorY), dans un espace large de `width`.
     * `duration` vaut 0 quand les animations sont coupées.
     */
    show(effect, anchorX, anchorY, width, duration) {
        this._id = effect.id;
        this._sessionId = effect.sessionId;
        this._title.text = effect.lines[0] ?? '';
        const quote = effect.lines[1] ?? '';
        this._quote.text = quote;
        this._quote.visible = quote !== '';
        this._actions.visible = effect.actions === true && effect.sessionId !== null;

        this.actor.visible = true;
        this.place(anchorX, anchorY, width);
        this.actor.remove_all_transitions();
        this.actor.set({opacity: 0, scale_x: 0.7, scale_y: 0.7});
        this.actor.ease({
            opacity: 255, scale_x: 1, scale_y: 1,
            duration, mode: Clutter.AnimationMode.EASE_OUT_BACK,
        });
    }

    /** Pose la bulle au-dessus du point donné (à l'affichage, ou quand les écrans changent). */
    place(anchorX, anchorY, width) {
        const scale = St.ThemeContext.get_for_stage(global.stage).scale_factor;
        const tail = TAIL * scale;
        const edge = EDGE * scale;
        const [, boxWidth] = this._box.get_preferred_width(-1);
        const [, boxHeight] = this._box.get_preferred_height(boxWidth);
        const x = Math.max(edge, Math.min(anchorX - boxWidth + 44 * scale, width - boxWidth - edge));
        const y = Math.max(edge, anchorY - boxHeight - tail);
        this.actor.set_position(Math.round(x), Math.round(y));
        this.actor.set_size(boxWidth, boxHeight + tail / 2);
        const tailX = Math.max(18 * scale, Math.min(anchorX - x - tail / 2, boxWidth - 18 * scale - tail));
        this._tail.set_position(Math.round(tailX), Math.round(boxHeight - tail / 2 - 1));
        this.actor.set_pivot_point(Math.max(0, Math.min((anchorX - x) / boxWidth, 1)), 1);
    }

    hide(duration) {
        if (!this.actor.visible)
            return;
        this._id = null;
        this.actor.remove_all_transitions();
        this.actor.ease({
            opacity: 0,
            duration, mode: Clutter.AnimationMode.EASE_OUT_QUAD,
            onStopped: () => {
                if (this._id === null)
                    this.actor.visible = false;
            },
        });
    }
}
