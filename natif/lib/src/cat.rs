//! Le chat sans sa fenêtre : son cerveau (JavaScript embarqué) relié à son bureau
//! (fichiers, alarmes, dossiers surveillés). La fenêtre n'a plus qu'à le réveiller
//! (`pump`), lui rapporter les gestes de Jonas et montrer ce qu'il décide.
use std::cell::RefCell;
use std::rc::Rc;

use serde_json::{Value, json};

use crate::brain::Brain;
use crate::desk::{Desk, Paths};

pub struct Cat {
    brain: Brain,
    desk: Rc<RefCell<Desk>>,
}

impl Cat {
    /// Prépare le chat. `waker` sera appelé depuis un autre fil quand un dossier
    /// surveillé change : à la fenêtre de se réveiller et d'appeler `pump`.
    pub fn new(waker: impl Fn() + Send + Sync + 'static) -> Result<Cat, String> {
        let desk = Rc::new(RefCell::new(Desk::new(waker)));
        let brain = Brain::new(desk.clone())?;
        Ok(Cat { brain, desk })
    }

    pub fn desk(&self) -> &Rc<RefCell<Desk>> {
        &self.desk
    }

    /// Démarre : relit le disque, surveille les dossiers, puis parle s'il y a lieu.
    pub fn start(&self, paths: &Paths, version: &str) -> Result<(), String> {
        self.brain.send("start", json!([paths.to_json(), version])).map(|_| ())
    }

    pub fn stop(&self) -> Result<(), String> {
        self.brain.send("stop", json!([])).map(|_| ())
    }

    /// Fait avancer le chat : changements de dossiers, puis alarmes dues.
    pub fn pump(&self) -> Result<(), String> {
        let changes = {
            let mut desk = self.desk.borrow_mut();
            let clock = desk.clock();
            desk.changes(clock)
        };
        for change in changes {
            self.brain.send("watchEvent", json!([change.watch, change.name, change.kind]))?;
        }
        // Une alarme peut en armer une autre déjà due : on reprend tant qu'il en sonne.
        for _ in 0..50 {
            let due = {
                let mut desk = self.desk.borrow_mut();
                let clock = desk.clock();
                desk.due_alarms(clock)
            };
            if due.is_empty() {
                break;
            }
            for id in due {
                self.brain.send("fire", json!([id]))?;
            }
        }
        Ok(())
    }

    /// Dans combien de millisecondes le chat aura de nouveau quelque chose à faire, s'il
    /// y a lieu (zéro : tout de suite).
    pub fn wait(&self) -> Option<f64> {
        let desk = self.desk.borrow();
        desk.next_wake().map(|wake| (wake - desk.clock()).max(0.0))
    }

    /// Ce que le chat veut montrer depuis le dernier appel : (méthode de la vue, données).
    pub fn take_views(&self) -> Vec<(String, Value)> {
        std::mem::take(&mut self.desk.borrow_mut().views)
    }

    /// Les poses et mouvements demandés depuis le dernier appel.
    pub fn take_commands(&self) -> Vec<Value> {
        std::mem::take(&mut self.desk.borrow_mut().cat)
    }

    /// Un geste de Jonas rapporté par la vue : `{type: "seen", …}`, `{type: "bubbleClosed"}`…
    pub fn action(&self, gesture: Value) -> Result<(), String> {
        self.brain.send("action", json!([gesture])).map(|_| ())
    }

    /// Un geste sur le chat lui-même : « pet » ou « hover ».
    pub fn gesture(&self, kind: &str) -> Result<(), String> {
        self.brain.send("gesture", json!([kind])).map(|_| ())
    }

    /// Le jeu du laser commence (`field` : le terrain, voir `Director.play` dans le
    /// noyau) ou s'arrête (`None`).
    pub fn play(&self, field: Option<Value>) -> Result<(), String> {
        let on = field.is_some();
        self.brain.send("play", json!([on, field])).map(|_| ())
    }

    /// Le point rouge du jeu : sa place à l'écran (x, et hauteur au-dessus du sol, en points),
    /// ou `None` s'il a quitté l'écran de jeu.
    pub fn pointer(&self, at: Option<(f32, f32)>) -> Result<(), String> {
        let (x, y) = at.map_or((None, None), |(x, y)| (Some(x), Some(y)));
        self.brain.send("pointer", json!([x, y])).map(|_| ())
    }

    /// Attrapé par la main de Jonas (`true`) ou lâché : il pend, puis se reçoit.
    pub fn carry(&self, on: bool) -> Result<(), String> {
        self.brain.send("carry", json!([on])).map(|_| ())
    }

    /// Ce que le chat sait de lui-même (diagnostic).
    pub fn probe(&self) -> Result<Value, String> {
        self.brain.send("probe", json!([]))
    }

    pub fn stopped(&self) -> bool {
        self.desk.borrow().stopped
    }
}
