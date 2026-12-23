use std::io::Write;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use pacha_desk::paths::Paths;
use pacha_desk::setup;

use crate::cli::{refusal, shown};
use crate::platform;

const PAUSE: Duration = Duration::from_millis(50);
const LOOKS: u32 = 200;
const LEAVES_WITHIN: Duration = Duration::from_secs(5);

pub(crate) fn hindrance(paths: &Paths) -> Option<String> {
    if let Some(error) = refusal(paths) {
        return Some(format!(
            "The exchange folder is refused, the cat cannot start ({error})."
        ));
    }
    let (what, error) = match paths.unmakeable() {
        Some(error) => ("A folder cannot be made", error),
        None => ("A file cannot be written", paths.unwritable()?),
    };
    Some(format!(
        "{what}, the cat cannot start ({}).",
        shown(&error.to_string())
    ))
}

pub(crate) fn spawn_apart(program: &mut Command) -> std::io::Result<Child> {
    program
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    platform::leave_session(program);
    program.spawn()
}

fn launch(paths: &Paths, program: &mut Command, looks: u32) -> Result<&'static str, String> {
    let marker = paths.for_brain().marker;
    let stamp = || std::fs::read_to_string(&marker).ok();
    let before = stamp();
    let mut cat = spawn_apart(program).map_err(|error| error.to_string())?;
    let up = || {
        let now = stamp();
        now.is_some() && now != before && paths.running()
    };
    let mut gone = false;
    for _ in 0..looks {
        if up() {
            return Ok("The cat is started again.");
        }
        gone = matches!(cat.try_wait(), Ok(Some(_)));
        if gone {
            break;
        }
        std::thread::sleep(PAUSE);
    }
    match (paths.running(), gone) {
        (true, false) => Ok("The cat is started again."),
        (true, true) => Ok("The cat is already running."),
        (false, false) => Err("The cat is not answering.".into()),
        (false, true) => Err(paths.failing().map_or_else(
            || "The cat stopped as soon as it started: \"pacha run\" says why.".into(),
            |error| format!("The cat cannot start ({}).", shown(&error.to_string())),
        )),
    }
}

fn stop_file(paths: &Paths) -> PathBuf {
    paths.config.join("stop")
}

fn has_left(paths: &Paths, within: Duration) -> bool {
    let asked = Instant::now();
    let Some(leaving) = paths.cat() else {
        return true;
    };
    while paths.cat() == Some(leaving) {
        if asked.elapsed() >= within {
            return false;
        }
        std::thread::sleep(PAUSE);
    }
    true
}

fn lift_the_stop(paths: &Paths) -> Result<(), String> {
    let stop = stop_file(paths);
    match std::fs::remove_file(&stop) {
        Err(error) if stop.exists() => Err(format!(
            "The stop cannot be lifted ({}: {error}).",
            shown(&stop.to_string_lossy())
        )),
        _ => Ok(()),
    }
}

fn ask_to_stop(paths: &Paths, within: Duration) -> Result<&'static str, String> {
    std::fs::create_dir_all(&paths.config)
        .and_then(|()| std::fs::write(stop_file(paths), ""))
        .map_err(|error| error.to_string())?;
    if !has_left(paths, within) {
        return Err("The cat was told to stop and is still running. \
                    It stops as soon as it can."
            .into());
    }
    Ok("The cat is stopped and will not start again before \"pacha start\".")
}

fn restart(paths: &Paths, program: &mut Command, within: Duration) -> Result<&'static str, String> {
    if stop_file(paths).exists() && !has_left(paths, within) {
        return Err("The cat was told to stop and is still running. \
                    Try \"pacha start\" again in a moment."
            .into());
    }
    lift_the_stop(paths)?;
    if paths.running() {
        return Ok("The cat is already running.");
    }
    if let Some(told) = hindrance(paths) {
        return Err(told);
    }
    launch(paths, program, LOOKS)
}

pub(crate) fn stop(paths: &Paths) -> i32 {
    say(ask_to_stop(paths, LEAVES_WITHIN))
}

pub(crate) fn start(paths: &Paths) -> i32 {
    let told = setup::current()
        .map_err(|error| error.to_string())
        .and_then(|program| restart(paths, &mut Command::new(program), LEAVES_WITHIN));
    say(told)
}

fn say(told: Result<&'static str, String>) -> i32 {
    match told {
        Ok(told) => {
            println!("{told}");
            0
        }
        Err(told) => {
            eprintln!("{told}");
            1
        }
    }
}

#[cfg(unix)]
#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;
    use std::sync::mpsc::{RecvTimeoutError, channel};

    struct Home(PathBuf);

    impl Home {
        fn new(name: &str) -> Home {
            let root = std::env::temp_dir().join(format!("pacha-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(&root).unwrap();
            Home(root)
        }

        fn paths(&self) -> Paths {
            let run = self.0.join("run").display().to_string();
            Paths::from_env(&self.0, |name| {
                (name == "XDG_RUNTIME_DIR").then(|| run.clone())
            })
        }
    }

    impl Drop for Home {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn close(folder: &Path, mode: u32) {
        std::fs::set_permissions(folder, std::fs::Permissions::from_mode(mode)).unwrap();
    }

    fn stand_in(script: &str, paths: &Paths) -> Command {
        let mut program = Command::new("sh");
        program.args(["-c", script, "sh", &paths.for_brain().marker]);
        program
    }

    #[test]
    fn what_keeps_the_cat_from_starting_is_told_with_its_folder() {
        let home = Home::new("hindrance");
        let paths = home.paths();
        assert_eq!(hindrance(&paths), None);
        assert_eq!(std::fs::read_dir(&home.0).unwrap().count(), 0);

        close(&home.0, 0o500);
        let told = hindrance(&paths);
        close(&home.0, 0o700);
        let expected = format!(
            "A folder cannot be made, the cat cannot start \
             ({}: Permission denied (os error 13)).",
            paths.state.display()
        );
        assert_eq!(told, Some(expected));

        std::fs::create_dir_all(paths.runtime.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(&home.0, &paths.runtime).unwrap();
        let expected = format!(
            "The exchange folder is refused, the cat cannot start \
             ({}: not a folder of this user).",
            paths.runtime.display()
        );
        assert_eq!(hindrance(&paths), Some(expected));
    }

    #[test]
    fn a_state_folder_that_cannot_be_written_is_told_before_the_start() {
        let home = Home::new("unwritable");
        let paths = home.paths();
        let launched = home.0.join("launched");
        let mut program = Command::new("touch");
        program.arg(&launched);
        std::fs::create_dir_all(&paths.state).unwrap();
        close(&paths.state, 0o500);
        let told = hindrance(&paths);
        let answer = restart(&paths, &mut program, LEAVES_WITHIN);
        close(&paths.state, 0o700);
        let expected = format!(
            "A file cannot be written, the cat cannot start \
             ({}: Permission denied (os error 13)).",
            paths.state.join("pacha.lock").display()
        );
        assert_eq!(told.as_ref(), Some(&expected));
        assert_eq!(answer, Err(expected));
        assert!(!launched.exists(), "nothing is launched");
        assert_eq!(hindrance(&paths), None);
    }

    #[test]
    fn a_cat_is_started_again_only_once_it_runs() {
        let home = Home::new("launch");
        let paths = home.paths();
        let marker = paths.for_brain().marker;
        let running = "The cat is already running.";
        let started = "The cat is started again.";
        let leaves = "exit 0";
        let stays = "sleep 1";
        let boots = "sleep 0.1; printf 2 > \"$1\"; sleep 1";
        let boots_and_leaves = "printf 3 > \"$1\"";

        let stopped = "The cat stopped as soon as it started: \"pacha run\" says why.";
        let told = launch(&paths, &mut stand_in(leaves, &paths), 100);
        assert_eq!(told, Err(stopped.into()), "nothing keeps it from starting");
        std::fs::write(&marker, "1").unwrap();
        let told = launch(&paths, &mut stand_in(boots_and_leaves, &paths), 100);
        assert_eq!(told, Err(stopped.into()), "a mark without a cat");
        let told = launch(&paths, &mut stand_in(stays, &paths), 2);
        assert_eq!(told, Err("The cat is not answering.".into()));

        let cat = paths.take().unwrap();
        std::fs::write(&marker, "1").unwrap();
        let told = launch(&paths, &mut stand_in(boots, &paths), 100);
        assert_eq!(told, Ok(started));
        std::fs::write(&marker, "1").unwrap();
        let told = launch(&paths, &mut stand_in(leaves, &paths), 100);
        assert_eq!(told, Ok(running), "another cat came first");
        let told = launch(&paths, &mut stand_in(stays, &paths), 2);
        assert_eq!(told, Ok(started), "a cat that cannot leave its mark");
        drop(cat);

        let lock = paths.state.join("pacha.lock");
        std::fs::remove_file(&lock).unwrap();
        std::fs::create_dir(&lock).unwrap();
        let told = launch(&paths, &mut stand_in(leaves, &paths), 100);
        let expected = format!(
            "The cat cannot start ({}: Is a directory (os error 21)).",
            lock.display()
        );
        assert_eq!(told, Err(expected), "a lock that does not work");

        let missing = home.0.join("no-program");
        let told = launch(&paths, &mut Command::new(missing), 100);
        assert_eq!(told, Err("No such file or directory (os error 2)".into()));
    }

    #[test]
    fn a_start_that_is_refused_launches_nothing() {
        let home = Home::new("restart");
        let paths = home.paths();
        let launched = home.0.join("launched");
        let mut program = Command::new("touch");
        program.arg(&launched);
        let mut start = || {
            let told = restart(&paths, &mut program, LEAVES_WITHIN);
            assert!(!launched.exists(), "{told:?}");
            told
        };

        std::fs::create_dir_all(&paths.config).unwrap();
        let stop = paths.config.join("stop");
        std::fs::write(&stop, "").unwrap();
        close(&paths.config, 0o500);
        let told = start();
        close(&paths.config, 0o700);
        let expected = format!(
            "The stop cannot be lifted ({}: Permission denied (os error 13)).",
            stop.display()
        );
        assert_eq!(told, Err(expected));

        close(&home.0, 0o500);
        let told = start();
        close(&home.0, 0o700);
        let expected = format!(
            "A folder cannot be made, the cat cannot start \
             ({}: Permission denied (os error 13)).",
            paths.state.display()
        );
        assert_eq!(told, Err(expected));
        assert!(!stop.exists(), "the stop is lifted all the same");

        let _cat = paths.take().unwrap();
        assert_eq!(start(), Ok("The cat is already running."));
    }

    #[test]
    fn the_cat_leaves_the_group_that_a_ctrl_c_reaches() {
        let home = Home::new("group");
        let paths = home.paths();
        let groups = home.0.join("groups");
        std::fs::create_dir_all(&home.0).unwrap();
        let tells = format!("(echo $$; ps -o pgid= -p $$) > '{}'", groups.display());
        assert!(launch(&paths, &mut stand_in(&tells, &paths), LOOKS).is_err());
        let told = std::fs::read_to_string(&groups).unwrap();
        let ids: Vec<&str> = told.split_whitespace().collect();
        assert_eq!(ids.len(), 2, "the process and its group: {told}");
        assert_eq!(ids.first(), ids.last(), "the cat leads its own group");
    }

    fn leaves_after(delay: Duration, cat: std::fs::File) -> std::thread::JoinHandle<()> {
        std::thread::spawn(move || {
            std::thread::sleep(delay);
            drop(cat);
        })
    }

    const A_WHILE: Duration = Duration::from_millis(200);
    const STOPPED: &str = "The cat is stopped and will not start again before \"pacha start\".";

    #[test]
    fn a_stop_is_told_once_the_cat_has_left() {
        let home = Home::new("stop");
        let paths = home.paths();
        let stop = paths.config.join("stop");
        let asked = Instant::now();
        assert_eq!(ask_to_stop(&paths, LEAVES_WITHIN), Ok(STOPPED));
        assert!(asked.elapsed() < LEAVES_WITHIN, "no cat, no wait");
        assert!(stop.exists());

        let leaving = leaves_after(A_WHILE, paths.take().unwrap());
        let asked = Instant::now();
        assert_eq!(ask_to_stop(&paths, LEAVES_WITHIN), Ok(STOPPED));
        assert!(!paths.running(), "the prompt comes back once it has left");
        assert!(asked.elapsed() < LEAVES_WITHIN, "and no later");
        assert!(stop.exists());
        leaving.join().unwrap();

        std::fs::remove_file(&stop).unwrap();
        let _cat = paths.take().unwrap();
        let told = "The cat was told to stop and is still running. \
                    It stops as soon as it can.";
        assert_eq!(ask_to_stop(&paths, A_WHILE), Err(told.into()));
        assert!(stop.exists(), "the cat can still read it");
    }

    #[test]
    fn a_wait_ends_with_the_cat_that_was_there_whoever_comes_next() {
        let home = Home::new("next");
        let paths = home.paths();
        let stop = paths.config.join("stop");
        let launched = home.0.join("launched");
        let boots = format!(": > '{}'", launched.display());
        let cat = paths.take().unwrap();
        let (done, over) = channel::<()>();
        let next = std::thread::spawn(move || {
            while over.recv_timeout(PAUSE) == Err(RecvTimeoutError::Timeout) {
                let taken = cat.metadata().unwrap().modified().unwrap();
                cat.set_modified(taken + LEAVES_WITHIN).unwrap();
            }
        });

        assert_eq!(ask_to_stop(&paths, LEAVES_WITHIN), Ok(STOPPED));
        assert!(stop.exists());
        let told = restart(&paths, &mut stand_in(&boots, &paths), LEAVES_WITHIN);
        assert_eq!(told, Ok("The cat is already running."));
        assert!(!launched.exists(), "nothing is launched beside it");
        assert!(!stop.exists());
        drop(done);
        next.join().unwrap();
    }

    #[test]
    fn a_stop_that_cannot_be_written_says_why() {
        let home = Home::new("stop-refused");
        let paths = home.paths();
        std::fs::create_dir_all(paths.config.parent().unwrap()).unwrap();
        std::fs::write(&paths.config, "").unwrap();
        let told = ask_to_stop(&paths, LEAVES_WITHIN);
        assert_eq!(told, Err("File exists (os error 17)".into()));
    }

    #[test]
    fn a_cat_told_to_stop_leaves_before_another_one_starts() {
        let home = Home::new("stop-start");
        let paths = home.paths();
        let marker = paths.for_brain().marker;
        let stop = paths.config.join("stop");
        let launched = home.0.join("launched");
        let taken = home.0.join("taken");
        let boots = format!(
            "[ -e '{}' ] || : > '{}'
            while [ -e '{home}' ] && [ ! -e '{}' ]; do sleep 0.01; done
            printf 2 > \"$1\"
            while [ -e '{home}' ]; do sleep 0.05; done",
            stop.display(),
            launched.display(),
            taken.display(),
            home = home.0.display()
        );
        std::fs::create_dir_all(&paths.config).unwrap();
        std::fs::write(&stop, "").unwrap();

        let cat = paths.take().unwrap();
        std::fs::write(&marker, "1").unwrap();
        let told = restart(&paths, &mut stand_in(&boots, &paths), A_WHILE);
        let still = "The cat was told to stop and is still running. \
                     Try \"pacha start\" again in a moment.";
        assert_eq!(told, Err(still.into()));
        assert!(stop.exists(), "the cat can still read it");
        assert!(!launched.exists(), "nothing is launched");

        let (done, over) = channel::<()>();
        let next = std::thread::spawn({
            let (paths, launched) = (home.paths(), launched.clone());
            move || {
                std::thread::sleep(A_WHILE);
                drop(cat);
                while !launched.exists() {
                    std::thread::sleep(Duration::from_millis(5));
                }
                let _cat = paths.take().unwrap();
                std::fs::write(taken, "").unwrap();
                let _ = over.recv();
            }
        });
        let told = restart(&paths, &mut stand_in(&boots, &paths), LEAVES_WITHIN);
        assert_eq!(told, Ok("The cat is started again."));
        assert!(launched.exists(), "once the stop is lifted");
        assert!(!stop.exists());
        drop(done);
        next.join().unwrap();
    }
}
