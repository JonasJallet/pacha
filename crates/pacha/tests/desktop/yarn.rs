use std::io::BufRead;
use std::time::{Duration, Instant};

use serde_json::json;

use crate::cat::{Cat, numbers};
use crate::clock::{pause, wait};
use crate::desktop::Desktop;
use crate::film::{Recorder, film, never_doubled};
use crate::rect::{Rect, usual_size};
use crate::scene::Scene;

const AWAY: (f64, f64) = (5.0, 5.0);
const AWAKE: u64 = 40_000;
const FALLS_ASLEEP: usize = 2;
const ON_THE_SPOT: [&str; 2] = ["juggle", "nibble"];
const SETTLES: Duration = Duration::from_millis(700);
const TURNS: u64 = 300;
const LONG_RUN: f64 = 0.5;
const GAMES: usize = 6;
const LONG_ENOUGH: Duration = Duration::from_millis(1100);

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Act {
    name: String,
    rank: usize,
}

#[derive(Clone)]
struct Sample {
    at: Instant,
    act: Act,
    cat: Option<Rect>,
    ball: Option<Rect>,
    ball_in_front: bool,
}

pub(crate) fn play(scene: &Scene) {
    scene.settings(&json!({"yarnAwakeMs": AWAKE}));
    scene.write_prefs(&json!({"hookupAsked": true, "language": "fr"}));
    scene.hand.move_to(AWAY, 200);
    scene.picture("background");
    let cat = scene.launch_greeted("cat");
    pause(2500);
    let first = watch(scene, &cat);
    starts_from_the_board(scene, &cat);
    is_filmed(scene);
    lets_clicks_through(scene, &cat);
    stops_at_a_click_on_the_head(scene, &cat);
    let first = first.stop();
    judge(scene, &first);
    let last = watch(scene, &cat);
    gives_way_to_a_bubble(scene, &cat);
    naps_against_its_ball(scene, &cat);
    plays_on_the_spot(scene, &cat);
    judge_the_ball(scene, &[first, last.stop()].concat());
}

impl Act {
    fn read(&mut self, line: &str) {
        let act = line.split_once("cat: ").map(|(_, act)| act.split(' '));
        let Some([verb, name]) = act.and_then(|mut words| Some([words.next()?, words.next()?]))
        else {
            return;
        };
        if ["pose", "play", "stroll"].contains(&verb) {
            name.clone_into(&mut self.name);
            self.rank += 1;
        } else if verb == "stop" {
            self.name.clear();
            self.rank += 1;
        }
    }
}

fn watch(scene: &Scene, cat: &Cat) -> Recorder<Sample> {
    let desk = Desktop::open(&scene.display);
    let mut trace = cat.follow();
    let mut line = String::new();
    let mut act = Act::default();
    Recorder::start(6, move || {
        while trace.read_line(&mut line).is_ok_and(|read| read > 0) && line.ends_with('\n') {
            act.read(&line);
            line.clear();
        }
        let shown = desk.shown();
        let cat = shown.cat.filter(|cat| cat.place.size() == usual_size());
        Sample {
            at: Instant::now(),
            act: act.clone(),
            cat: cat.or(shown.panel).map(|cat| cat.place),
            ball: shown.ball.map(|ball| ball.place),
            ball_in_front: shown.ball_in_front,
        }
    })
}

fn starts_from_the_board(scene: &Scene, cat: &Cat) {
    scene.open_board(cat);
    scene.click_on(cat, "Pelote");
    let started = wait(5000, || cat.count("yarn: started") == 1);
    scene.check("the yarn game starts from the board", started, ());
    let shown = wait(3000, || scene.desk.ball().is_some());
    scene.check("a small window has the ball", shown, ());
}

fn is_filmed(scene: &Scene) {
    pause(9000);
    let frames = film(scene, "yarn", None, 0);
    pause(2000);
    let is_cat = |shape: &Rect| shape.height > 40;
    never_doubled(scene, "a yarn game", &frames.stop(), is_cat);
}

fn lets_clicks_through(scene: &Scene, cat: &Cat) {
    let ball_apart = || {
        let (cat, ball) = (scene.desk.cat()?.place, scene.desk.ball()?.place);
        let middle = ball.middle().0;
        let beside = middle > f64::from(cat.right() + 5) || middle < f64::from(cat.x - 5);
        beside.then_some(ball)
    };
    let mut ball = None;
    wait(45_000, || {
        ball = ball_apart();
        ball.is_some()
    });
    scene.check("the ball rolls away from the cat at times", ball.is_some(), ());
    if let Some(ball) = ball {
        scene.hand.quick_click(ball.middle());
        pause(600);
        let quiet = cat.count("yarn: over") == 0 && cat.count("yarn: click") == 0;
        scene.check("a click on the ball does not stop the game", quiet, ());
    }
    scene.hand.quick_click(scene.cat_place().at(0.02, 0.02));
    pause(600);
    let quiet = cat.count("yarn: over") == 0;
    let is = "a click beside the cat does not stop the game";
    scene.check(is, quiet, cat.lines("yarn: "));
}

fn turns(cat: &Cat) -> Vec<bool> {
    let trace = cat.trace();
    let lines: Vec<&str> = trace.lines().collect();
    let turns = lines.windows(3).filter(|lines| {
        let gaits = ["cat: play run", "cat: play walk"];
        let lasts = || numbers(lines[2]).last().copied();
        lines[0].contains("yarn: faces ")
            && gaits.iter().any(|gait| lines[1].contains(gait))
            && lines[2].contains("yarn: runs")
            && lasts().is_some_and(|seconds| seconds > LONG_RUN)
    });
    turns.map(|lines| lines[0].contains("faces right")).collect()
}

fn stops_at_a_click_on_the_head(scene: &Scene, cat: &Cat) {
    let mut stopped = Vec::new();
    for _ in 0..GAMES {
        let overs = cat.count("yarn: over");
        if cat.count("yarn: started") == overs {
            scene.run(&["yarn"]);
            wait(5000, || cat.count("yarn: started") > overs);
        }
        let before = turns(cat).len();
        if wait(20_000, || turns(cat).len() > before) {
            pause(TURNS);
            let right = turns(cat).pop().unwrap_or_default();
            let across = if right { 0.72 } else { 0.28 };
            scene.hand.quick_click(scene.cat_place().at(across, 0.55));
            stopped.push(wait(2000, || cat.count("yarn: over") > overs));
        }
        if cat.count("yarn: over") == overs {
            scene.hand.quick_click(scene.cat_place().body());
            wait(3000, || cat.count("yarn: over") > overs);
        }
        pause(1200);
        if stopped.len() == 3 {
            break;
        }
    }
    scene.check(
        "a click on the head right after a turn stops the game, every time",
        stopped == [true; 3],
        stopped,
    );
    scene.picture("clicked");
    let late = shapes_after_turns(cat);
    scene.check(
        "after every turn, the shape that takes clicks follows within 150 ms",
        late.len() >= 3 && late.iter().all(|late| *late <= 0.15),
        late,
    );
    let gone = wait(3000, || scene.desk.ball().is_none());
    scene.check("then the ball goes away", gone, ());
    let wakes: Vec<Vec<f64>> = wakes(&cat.trace());
    scene.check(
        "never more than 60 images a second",
        !wakes.is_empty() && wakes.iter().all(|wakes| wakes[1] <= wakes[2] * 61.0),
        wakes,
    );
}

fn shapes_after_turns(cat: &Cat) -> Vec<f64> {
    let mut faced = None;
    let mut late = Vec::new();
    for line in cat.trace().lines() {
        let at = || Some(*numbers(line.rsplit_once(" at ")?.1).first()?);
        if line.contains("yarn: faces ") {
            if let (Some(from), Some(to)) = (faced, at()) {
                late.push(to - from);
            }
            faced = at();
        } else if line.contains("shape: the silhouette ")
            && let (Some(from), Some(to)) = (faced.take(), at())
        {
            late.push(to - from);
        }
    }
    late
}

fn wakes(trace: &str) -> Vec<Vec<f64>> {
    let lines = trace.lines().filter_map(|line| line.split_once("wakes at "));
    lines.map(|(_, wakes)| numbers(wakes)).collect()
}

fn judge(scene: &Scene, samples: &[Sample]) {
    let screens = scene.desk.screens();
    let on_a_screen = |place: Option<Rect>| {
        place.is_none_or(|place| screens.iter().any(|screen| screen.holds(place.middle())))
    };
    let lost = samples.iter().find(|sample| !on_a_screen(sample.cat));
    let is = "the cat always has its middle on a screen";
    scene.check(is, lost.is_none(), lost.map(|lost| lost.cat));
    let lost = samples.iter().find(|sample| !on_a_screen(sample.ball));
    let is = "the ball always has its middle on a screen";
    scene.check(is, lost.is_none(), lost.map(|lost| lost.ball));

    let far = |one: Option<Rect>, other: Option<Rect>, most: i32| {
        let (Some(one), Some(other)) = (one, other) else {
            return false;
        };
        (one.x - other.x).abs() > most || (one.y - other.y).abs() > most
    };
    let pairs = || samples.windows(2).map(|pair| (&pair[0], &pair[1]));
    let jumps: Vec<_> = pairs()
        .filter(|(one, other)| far(one.cat, other.cat, 40) || far(one.ball, other.ball, 80))
        .map(|(one, other)| (one.cat, other.cat, one.ball, other.ball, other.at - one.at))
        .collect();
    let is = "the cat and its ball never jump";
    scene.check(is, jumps.is_empty(), jumps.first());
    let moves = pairs().filter(|(one, other)| one.cat != other.cat).count();
    scene.check("the window follows the cat", moves > 30, moves);
    let sizes = pairs().filter(|(one, other)| {
        let size = |sample: &Sample| sample.cat.map(|cat| cat.size());
        size(one) != size(other)
    });
    let sizes = sizes.count();
    scene.check("its window never changes size", sizes == 0, sizes);
    let start = samples[0].at;
    let spans = samples.chunk_by(|one, other| one.ball_in_front == other.ball_in_front);
    let behind = spans.filter(|span| !span[0].ball_in_front);
    let behind: Vec<_> = behind
        .map(|span| (span[0].at - start, span[span.len() - 1].at - span[0].at, span[0].cat, span[0].ball))
        .collect();
    let is = "the ball is in front of the cat";
    scene.check(is, behind.is_empty(), behind);
}

fn plays_on_the_spot(scene: &Scene, cat: &Cat) {
    let plays = |verb: &str| {
        let lines = ON_THE_SPOT.map(|act| cat.count(&format!("cat: {verb} {act}")));
        lines.iter().sum::<usize>()
    };
    for _ in 0..GAMES {
        if plays("stop") > 0 {
            break;
        }
        let overs = cat.count("yarn: over");
        scene.run(&["yarn"]);
        wait(30_000, || plays("stop") > 0);
        scene.hand.click(scene.cat_place().body());
        wait(3000, || cat.count("yarn: over") > overs);
    }
}

fn judge_the_ball(scene: &Scene, samples: &[Sample]) {
    let mut stays = Vec::new();
    for stay in samples.chunk_by(|one, other| one.act == other.act) {
        let settled = stay[0].at + SETTLES;
        let seen = |sample: &&Sample| sample.at >= settled && sample.ball.is_some();
        let kept: Vec<&Sample> = stay.iter().filter(seen).collect();
        let (Some(first), Some(last)) = (kept.first(), kept.last()) else {
            continue;
        };
        let on_the_spot = ON_THE_SPOT.contains(&first.act.name.as_str());
        if on_the_spot && last.at - first.at >= LONG_ENOUGH {
            let moves = kept.windows(2).filter(|pair| pair[0].ball != pair[1].ball);
            stays.push((first.act.name.clone(), moves.count()));
        }
    }
    let still = stays.iter().all(|(_, moves)| *moves <= 4);
    scene.check(
        "while it plays on the spot, the ball's window stays still",
        !stays.is_empty() && still,
        &stays,
    );
}

fn gives_way_to_a_bubble(scene: &Scene, cat: &Cat) {
    pause(1500);
    let [started, over] = ["yarn: started", "yarn: over"].map(|words| cat.count(words));
    let answer = scene.run(&["yarn"]);
    let again = wait(5000, || cat.count("yarn: started") == started + 1);
    let is = "\"pacha yarn\" starts a game";
    scene.check(is, again && answer.code == Some(0), answer.said);
    pause(2500);
    scene.run(&["test"]);
    let shown = wait(6000, || {
        cat.count("yarn: over") == over + 1 && scene.has_panel()
    });
    pause(600);
    scene.picture("bubble");
    let place = scene.cat_place();
    let above = scene.desk.panel().is_some_and(|panel| {
        let panel = panel.place;
        let over_it = panel.bottom() <= place.y + place.height / 2;
        over_it && panel.x < place.right() && panel.right() > place.x
    });
    let is = "a bubble stops the game and shows above the cat";
    scene.check(is, shown && above, place);

    let refused = scene.run(&["yarn"]);
    let said = refused.said.contains("A bubble is waiting");
    scene.check(
        "while the bubble is there, \"pacha yarn\" says why and does nothing",
        refused.code == Some(1) && said && cat.count("yarn: started") == started + 1,
        refused.said,
    );
    let offered = cat.count("yarn: offered");
    scene.open_board(cat);
    scene.click_on(cat, "Pelote");
    pause(800);
    scene.check(
        "and the board starts nothing",
        cat.count("yarn: offered") == offered && cat.count("yarn: started") == started + 1,
        cat.lines("yarn"),
    );
    scene.hand.move_to(AWAY, 200);
    wait(20_000, || !scene.has_panel());
    pause(1000);
}

fn naps_against_its_ball(scene: &Scene, cat: &Cat) {
    let over = cat.count("yarn: over");
    let mark = cat.mark();
    for _ in 0..4 {
        scene.run(&["yarn"]);
        if wait(3000, || cat.since(mark).contains("yarn: started")) {
            break;
        }
    }
    let napped = wait(60_000, || cat.since(mark).contains("cat: pose loaf"));
    let is = "after a while, the cat naps against its ball";
    scene.check(is, napped, cat.lines("yarn"));
    let mark = cat.mark();
    pause(2000);
    let resting = scene.cat_place();
    pause(24_000);
    let still = scene.cat_place() == resting;
    scene.check("asleep, its window does not move", still, resting);
    let slept = cat.since(mark);
    let breathes = ["pose doze", "pose curl", "pose side", "play "];
    let breathes = breathes.iter().any(|words| slept.contains(words));
    scene.check("it moves in its sleep", breathes, cat.lines("cat: "));
    let slept = wakes(&slept);
    let images: Vec<f64> = slept.iter().map(|found| found[1] / found[2]).collect();
    let asleep = images.get(FALLS_ASLEEP..).unwrap_or_default();
    let usual = asleep.iter().sum::<f64>() / asleep.len() as f64;
    scene.check(
        "the nap costs less than the game: at most 40 images a second",
        usual <= 40.0,
        &images,
    );
    scene.picture("nap");
    let mark = cat.mark();
    scene.hand.click(resting.body());
    let woken = wait(3000, || cat.count("yarn: over") == over + 1);
    pause(400);
    let trace = cat.since(mark);
    let stretches = ["play wake", "play stretch"].iter().any(|words| trace.contains(words));
    let is = "a click wakes it up and ends the game";
    scene.check(is, woken && stretches, trace);
}
