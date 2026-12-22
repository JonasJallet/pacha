use super::moves::{Class, Edit, Move};
use super::world::HOUR;
use super::{Rings, RustSide, advance_js, advance_rust, fresh_js, rest_js, rest_rust};
use pacha_core::brain::{Brain, Input};
use pacha_core::director::{Field, Gesture};
use pacha_core::host::{ChangeKind, Host, Paths};
use pacha_core::memory::Memory;
use pacha_core::time::Millis;
use pacha_oracle::brain::JsBrain;
use pacha_oracle::desk::{VERSION, paths};
use serde_json::{Map, Value, json};

fn field_json(field: &Field) -> Value {
    let mut object = Map::new();
    object.insert("x".to_owned(), json!(field.x));
    object.insert("min".to_owned(), json!(field.min));
    object.insert("max".to_owned(), json!(field.max));
    object.insert("scale".to_owned(), json!(field.scale));
    for (key, value) in [
        ("top", field.top),
        ("left", field.left),
        ("right", field.right),
    ] {
        if let Some(value) = value {
            object.insert(key.to_owned(), json!(value));
        }
    }
    if !field.floors.is_empty() {
        let floors: Vec<Value> = field
            .floors
            .iter()
            .map(|floor| {
                json!({"left": floor.left, "right": floor.right, "ground": floor.ground, "top": floor.top})
            })
            .collect();
        object.insert("floors".to_owned(), Value::Array(floors));
    }
    if let Some(points) = field.yarn_points {
        object.insert(
            "yarnPoints".to_owned(),
            json!({"near": points.near, "far": points.far, "belly": points.belly}),
        );
    }
    Value::Object(object)
}

fn folder(p: &Paths, mv: &Move) -> String {
    if matches!(mv, Move::Record(..)) {
        p.registry.clone()
    } else {
        p.config.clone()
    }
}

pub(super) fn touch(world: &mut Memory, mv: &Move, now: Millis) {
    let p = paths();
    world.set_time(now);
    match mv {
        Move::Drop(files) => {
            for file in files {
                if file.class == Class::Left {
                    let path = format!("{}/{}", p.events, file.name);
                    world.put_at(&path, &file.text, now - Millis(HOUR));
                } else {
                    world.drop_file(&p.events, &file.name, &file.text);
                }
            }
        }
        Move::Complete(name, text) => world.put(&format!("{}/{name}", p.events), text),
        Move::Ignored(folder, name, kind) => world.emit(folder, name, *kind),
        Move::Record(name, Some(text)) | Move::Config(name, Some(text)) => {
            world.drop_file(&folder(&p, mv), name, text);
        }
        Move::Record(name, None) | Move::Config(name, None) => {
            let folder = folder(&p, mv);
            world.remove(&format!("{folder}/{name}")).ok();
            world.emit(&folder, name, ChangeKind::Deleted);
        }
        Move::Status(id, text) => world.put(&format!("{}/{id}.json", p.status), text),
        Move::Process(pid, info) => world.set_process(*pid, info.clone()),
        Move::Fault(rule) => {
            world.heal();
            if let Some((operation, prefix)) = rule {
                world.fail(*operation, prefix);
            }
        }
        Move::Wiring(wiring) => world.set_wiring(wiring.clone()),
        Move::Hookup(hookup) => world.set_hookup(hookup.clone()),
        Move::Gone(folder) => world.emit(folder, "", ChangeKind::Gone),
        Move::Start(edits) => {
            for edit in edits {
                match edit {
                    Edit::Put(path, text, mtime) => world.put_at(path, text, *mtime),
                    Edit::Delete(path) => {
                        world.remove(path).ok();
                    }
                    Edit::Heal => world.heal(),
                    Edit::Fail(operation, prefix) => world.fail(*operation, prefix),
                }
            }
        }
        _ => {}
    }
}

fn delivered(mv: &Move) -> bool {
    matches!(
        mv,
        Move::Drop(_) | Move::Ignored(..) | Move::Record(..) | Move::Config(..) | Move::Gone(_)
    )
}

fn deliver_js(brain: &mut JsBrain, now: Millis) -> Result<(), String> {
    let changes = brain.world_mut().take_changes();
    for change in changes {
        let kind = serde_json::to_value(change.kind).map_err(|error| error.to_string())?;
        brain.send(
            "watchEvent",
            json!([change.watch.0, change.name, kind]),
            now,
        )?;
    }
    Ok(())
}

fn gesture(gesture: Gesture) -> &'static str {
    match gesture {
        Gesture::Pet => "pet",
        Gesture::Hover => "hover",
    }
}

fn game(on: Option<&Field>) -> Value {
    on.map_or_else(|| json!([false]), |field| json!([true, field_json(field)]))
}

pub(super) fn play_js(brain: &mut JsBrain, mv: &Move, now: Millis) -> Result<Rings, String> {
    let rings = move_js(brain, mv, now)?;
    if mv.timed() {
        return Ok(rings);
    }
    Ok(rings.and(rest_js(brain, now)?))
}

fn move_js(brain: &mut JsBrain, mv: &Move, now: Millis) -> Result<Rings, String> {
    touch(&mut brain.world_mut(), mv, now);
    if delivered(mv) {
        deliver_js(brain, now)?;
        return Ok(Rings::default());
    }
    let (entry, args) = match mv {
        Move::Action(action) => ("action", json!([action])),
        Move::Gesture(chosen) => ("gesture", json!([gesture(*chosen)])),
        Move::Pointer(point) => (
            "pointer",
            point.map_or_else(|| json!([null, null]), |point| json!([point.x, point.y])),
        ),
        Move::Play(field) => ("play", game(field.as_ref())),
        Move::Yarn(field) => ("yarn", game(field.as_ref())),
        Move::Carry(on) => ("carry", json!([on])),
        Move::Stop => ("stop", json!([])),
        Move::Advance(target) => return advance_js(brain, *target),
        Move::Sleep(target) => {
            brain.world_mut().set_time(*target);
            return rest_js(brain, *target);
        }
        Move::Start(_) => {
            let world = brain.world().clone();
            *brain = fresh_js(world)?;
            brain.start(&paths(), VERSION, now)?;
            return Ok(Rings::default());
        }
        _ => return Ok(Rings::default()),
    };
    brain.send(entry, args, now).map(|_| Rings::default())
}

pub(super) fn play_rust(side: &mut RustSide, mv: &Move, now: Millis) -> bool {
    let brain = &mut side.brain;
    let stuck = move_rust(brain, mv, now);
    side.moved
        .extend(std::iter::from_fn(|| brain.poll_output()));
    if mv.timed() {
        return stuck;
    }
    rest_rust(brain, now) || stuck
}

fn move_rust(brain: &mut Brain<Memory>, mv: &Move, now: Millis) -> bool {
    touch(brain.host_mut(), mv, now);
    if delivered(mv) {
        for change in brain.host_mut().take_changes() {
            brain.handle(Input::Changed(change), now);
        }
        return false;
    }
    let input = match mv {
        Move::Action(action) => Input::Action(action.clone()),
        Move::Gesture(chosen) => Input::Gesture(*chosen),
        Move::Pointer(point) => Input::Pointer(*point),
        Move::Play(field) => Input::Play(field.clone()),
        Move::Yarn(field) => Input::Yarn(field.clone()),
        Move::Carry(on) => Input::Carry(*on),
        Move::Stop => {
            brain.stop(now);
            return false;
        }
        Move::Advance(target) => return advance_rust(brain, *target),
        Move::Sleep(target) => {
            brain.host_mut().set_time(*target);
            return rest_rust(brain, *target);
        }
        Move::Start(_) => {
            let world = brain.host().clone();
            *brain = Brain::start(world, paths(), VERSION, now);
            return false;
        }
        _ => return false,
    };
    brain.handle(input, now);
    false
}
