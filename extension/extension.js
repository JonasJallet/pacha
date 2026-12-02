import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';

import {Controller} from './ui/controller.js';

export default class ChatMemeExtension extends Extension {
    enable() {
        this._controller = new Controller(this);
        try {
            this._controller.start();
        } catch (error) {
            this._controller.stop();
            this._controller = null;
            throw error;
        }
    }

    disable() {
        this._controller?.stop();
        this._controller = null;
    }
}
