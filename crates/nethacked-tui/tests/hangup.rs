//! Finding F76: a closed window or a lost ssh saves the game and ends it, as
//! C's `hangup` / `end_of_input` do. Each test starts the real binary in a
//! pseudo terminal, closes the terminal (the kernel sends SIGHUP and the
//! terminal reads as hung up), and starts the binary again on the same data
//! folder. HOME and XDG_DATA_HOME are a folder of the test: the player's own
//! saves are never touched.

#![cfg(unix)]

use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq)]
enum Hup {
    Default,
    Ignored,
}

/// A client in a pseudo terminal.
struct Client {
    child: Child,
    writer: Option<File>,
    out: Arc<Mutex<Vec<u8>>>,
    stop: Arc<AtomicBool>,
    reader: Option<JoinHandle<()>>,
}

fn pty() -> Option<(File, OwnedFd)> {
    let (mut master, mut slave) = (0, 0);
    let mut size = libc::winsize {
        ws_row: 24,
        ws_col: 80,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    // SAFETY: openpty fills two descriptors that this function then owns.
    let rc = unsafe {
        libc::openpty(
            &mut master,
            &mut slave,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::addr_of_mut!(size),
        )
    };
    if rc != 0 {
        return None;
    }
    // A client of another test must not inherit this terminal's master: the
    // terminal would never read as closed.
    for fd in [master, slave] {
        // SAFETY: fcntl on a descriptor that is open.
        unsafe { libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) };
    }
    // SAFETY: both descriptors are open and owned by nobody else.
    unsafe { Some((File::from_raw_fd(master), OwnedFd::from_raw_fd(slave))) }
}

impl Client {
    /// `None` where there is no pseudo terminal: the test is skipped.
    fn start(dir: &Path, hup: Hup, args: &[&str]) -> Option<Client> {
        Client::start_with(dir, hup, args, false)
    }

    /// With `stderr_on_pty` the client's stderr is the terminal too, as in a
    /// real hangup: there is no pipe to read its message from.
    fn start_with(dir: &Path, hup: Hup, args: &[&str], stderr_on_pty: bool) -> Option<Client> {
        // One start at a time: no other fork sees the descriptors before
        // they are close-on-exec.
        static STARTING: Mutex<()> = Mutex::new(());
        let _one = STARTING.lock().unwrap_or_else(|e| e.into_inner());
        let (master, slave) = pty()?;
        let stderr = if stderr_on_pty {
            Stdio::from(slave.try_clone().ok()?)
        } else {
            Stdio::piped()
        };
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_nethacked"));
        cmd.args(args)
            .env("HOME", dir)
            .env("XDG_DATA_HOME", dir)
            .env("TERM", "xterm")
            .env_remove("NETHACKED_DEV")
            // noon of 2026-12-15: no full or new moon, no Friday the 13th
            .env("NETHACKED_TIME", "1797336000")
            .stdin(Stdio::from(slave.try_clone().ok()?))
            .stdout(Stdio::from(slave.try_clone().ok()?))
            .stderr(stderr);
        drop(slave);
        // SAFETY: setsid, ioctl and signal are async-signal-safe.
        unsafe {
            cmd.pre_exec(move || {
                libc::setsid();
                libc::ioctl(0, libc::TIOCSCTTY as _, 0);
                let handler = if hup == Hup::Ignored {
                    libc::SIG_IGN
                } else {
                    libc::SIG_DFL
                };
                libc::signal(libc::SIGHUP, handler);
                Ok(())
            });
        }
        let child = cmd.spawn().ok()?;
        let out = Arc::new(Mutex::new(Vec::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let writer = master.try_clone().ok()?;
        let reader = {
            let (out, stop) = (out.clone(), stop.clone());
            std::thread::spawn(move || drain(master, &out, &stop))
        };
        Some(Client {
            child,
            writer: Some(writer),
            out,
            stop,
            reader: Some(reader),
        })
    }

    fn send(&mut self, keys: &str) {
        let w = self.writer.as_mut().expect("terminal open");
        w.write_all(keys.as_bytes()).expect("keys written");
    }

    fn screen(&self) -> String {
        String::from_utf8_lossy(&self.out.lock().unwrap()).into_owned()
    }

    /// Wait until the output holds `text`; panics with the output otherwise.
    fn wait_for(&self, text: &str) {
        let end = Instant::now() + Duration::from_secs(20);
        while Instant::now() < end {
            if self.screen().contains(text) {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let screen = self.screen();
        let tail: String = screen
            .chars()
            .rev()
            .take(1500)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        panic!("no {text:?} in the end of the screen: {tail:?}");
    }

    /// Close the terminal. Returns the exit code and the stderr text, and
    /// asserts that the client ended within two seconds.
    fn hang_up(&mut self) -> (Option<i32>, String) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(r) = self.reader.take() {
            r.join().unwrap();
        }
        self.writer = None; // the last descriptor of the master
        let closed = Instant::now();
        let status = loop {
            if let Some(s) = self.child.try_wait().unwrap() {
                break s;
            }
            assert!(
                closed.elapsed() < Duration::from_secs(2),
                "the client did not end within two seconds"
            );
            std::thread::sleep(Duration::from_millis(10));
        };
        let mut err = String::new();
        if let Some(mut e) = self.child.stderr.take() {
            let _ = e.read_to_string(&mut err);
        }
        (status.code(), err)
    }

    /// CPU time used so far, in seconds (from `ps`).
    fn cpu_seconds(&self) -> f64 {
        let out = Command::new("ps")
            .args(["-o", "time=", "-p", &self.child.id().to_string()])
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&out.stdout);
        let (min, sec) = text.trim().rsplit_once(':').unwrap_or(("0", "0"));
        let min: f64 = min.rsplit(':').next().unwrap_or("0").parse().unwrap_or(0.0);
        min * 60.0 + sec.parse::<f64>().unwrap_or(0.0)
    }
}

impl Drop for Client {
    /// A client that is still there is stopped by its own PID.
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if self.child.try_wait().ok().flatten().is_none() {
            let _ = self.child.kill();
        }
        let _ = self.child.wait();
    }
}

/// What the terminal gets from the client, until the stop flag.
fn drain(mut master: File, out: &Mutex<Vec<u8>>, stop: &AtomicBool) {
    let mut buf = [0u8; 4096];
    while !stop.load(Ordering::Relaxed) {
        let mut fd = libc::pollfd {
            fd: master.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        // SAFETY: one valid pollfd.
        if unsafe { libc::poll(&mut fd, 1, 50) } <= 0 {
            continue;
        }
        match master.read(&mut buf) {
            Ok(n) if n > 0 => out.lock().unwrap().extend_from_slice(&buf[..n]),
            _ => return,
        }
    }
}

/// A folder of its own for each test and each way the signal is set.
fn test_dir(name: &str, hup: Hup) -> PathBuf {
    let mode = if hup == Hup::Ignored { "ign" } else { "dfl" };
    let dir = std::env::temp_dir().join(format!("nh-hup-{name}-{mode}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn save_files(dir: &Path) -> Vec<PathBuf> {
    let Ok(rd) = std::fs::read_dir(dir.join("nethacked/save")) else {
        return Vec::new();
    };
    rd.filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "ned"))
        .collect()
}

/// The turn the one save in `dir` was made on.
fn saved_turn(dir: &Path) -> u64 {
    let files = save_files(dir);
    assert_eq!(files.len(), 1, "one save in {dir:?}");
    let json: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&files[0]).unwrap()).unwrap();
    json["world"]["scheduler"]["turn"]
        .as_u64()
        .unwrap_or_else(|| panic!("no turn in the save"))
}

// a seed whose first turns are quiet: no pet's fight stands before the status line
const BASE: [&str; 3] = ["--seed", "1", "--dev"];

/// Play to `setup`, close the terminal, check that the client saved and
/// ended, then start again: the save is restored at the same turn, and
/// `after` is on the screen. Returns nothing; panics on a failure.
fn round_trip(name: &str, hup: Hup, extra: &[&str], setup: &str, wait: &str, after: &str) {
    let dir = test_dir(name, hup);
    let mut args = BASE.to_vec();
    args.extend_from_slice(extra);
    let Some(mut first) = Client::start(&dir, hup, &args) else {
        eprintln!("no pseudo terminal: skipped");
        return;
    };
    first.wait_for("Valkyrie");
    first.send("v");
    first.wait_for("--More--");
    first.send(" ");
    first.wait_for("Dlvl:1");
    first.send(setup);
    first.wait_for(wait);
    let (code, err) = first.hang_up();
    assert_eq!(code, Some(0), "stderr: {err}");
    let turn = saved_turn(&dir);

    // The next start restores it (the saved game is deleted once read).
    let mut second = Client::start(&dir, hup, &BASE).expect("pty");
    second.wait_for("Valkyrie");
    second.send("v");
    second.wait_for(after);
    assert!(save_files(&dir).is_empty(), "the save is read once");
    // Close again: the same turn is saved, nothing was played.
    let (code, err) = second.hang_up();
    assert_eq!(code, Some(0), "stderr: {err}");
    assert_eq!(saved_turn(&dir), turn);
    let _ = std::fs::remove_dir_all(&dir);
}

fn on_the_map(hup: Hup) {
    round_trip("map", hup, &[], "sss", "T:4", "T:4");
}

fn in_a_menu(hup: Hup) {
    round_trip("menu", hup, &[], "ss", "T:3", "T:3");
    // the menu itself
    let dir = test_dir("menu2", hup);
    let Some(mut c) = Client::start(&dir, hup, &BASE) else {
        return;
    };
    c.wait_for("Valkyrie");
    c.send("v");
    c.wait_for("--More--");
    c.send(" ");
    c.wait_for("Dlvl:1");
    c.send("ss");
    c.wait_for("T:3");
    c.send("i");
    c.wait_for("(end)");
    let (code, err) = c.hang_up();
    assert_eq!(code, Some(0), "stderr: {err}");
    assert_eq!(saved_turn(&dir), 3);
    let _ = std::fs::remove_dir_all(&dir);
}

fn in_the_wish_line(hup: Hup) {
    let dir = test_dir("wish", hup);
    let stage = r#"{"question":{"kind":"wish","prompt":"For what do you wish?"}}"#;
    let args = [BASE[0], BASE[1], BASE[2], "--stage", stage];
    let Some(mut c) = Client::start(&dir, hup, &args) else {
        eprintln!("no pseudo terminal: skipped");
        return;
    };
    c.wait_for("Valkyrie");
    c.send("v");
    c.wait_for("--More--");
    // the welcome's pages, then `--More--` before the question (C `hooked_tty_getlin`)
    c.send("  ");
    c.wait_for("For what do you wish?");
    c.send("blessed +2 ax");
    let (code, err) = c.hang_up();
    assert_eq!(code, Some(0), "stderr: {err}");
    let turn = saved_turn(&dir);

    // The question stays in the save: the next start asks it first.
    let mut again = Client::start(&dir, hup, &BASE).expect("pty");
    again.wait_for("Valkyrie");
    again.send("v ");
    again.wait_for("For what do you wish?");
    again.send("blessed +2 axe\r");
    again.wait_for("axe");
    let (code, err) = again.hang_up();
    assert_eq!(code, Some(0), "stderr: {err}");
    assert!(saved_turn(&dir) >= turn);
    let _ = std::fs::remove_dir_all(&dir);
}

fn in_character_creation(hup: Hup) {
    let dir = test_dir("chargen", hup);
    let Some(mut c) = Client::start(&dir, hup, &BASE) else {
        eprintln!("no pseudo terminal: skipped");
        return;
    };
    c.wait_for("Valkyrie");
    let (code, err) = c.hang_up();
    assert_eq!(code, Some(0), "stderr: {err}");
    assert!(save_files(&dir).is_empty(), "nothing to save before a game");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn hangup_default_on_the_map() {
    on_the_map(Hup::Default);
}

#[test]
fn hangup_ignored_on_the_map() {
    on_the_map(Hup::Ignored);
}

#[test]
fn hangup_default_in_a_menu() {
    in_a_menu(Hup::Default);
}

#[test]
fn hangup_ignored_in_a_menu() {
    in_a_menu(Hup::Ignored);
}

#[test]
fn hangup_default_in_the_wish_line() {
    in_the_wish_line(Hup::Default);
}

#[test]
fn hangup_ignored_in_the_wish_line() {
    in_the_wish_line(Hup::Ignored);
}

#[test]
fn hangup_default_in_character_creation() {
    in_character_creation(Hup::Default);
}

#[test]
fn hangup_ignored_in_character_creation() {
    in_character_creation(Hup::Ignored);
}

#[test]
fn an_idle_client_uses_no_cpu() {
    let dir = test_dir("idle", Hup::Default);
    let Some(c) = Client::start(&dir, Hup::Default, &BASE) else {
        eprintln!("no pseudo terminal: skipped");
        return;
    };
    c.wait_for("Valkyrie");
    let before = c.cpu_seconds();
    std::thread::sleep(Duration::from_secs(2));
    let used = c.cpu_seconds() - before;
    assert!(used < 0.05, "an idle client used {used} s of CPU in 2 s");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_failed_save_says_why_and_ends_with_a_code() {
    let dir = test_dir("nosave", Hup::Ignored);
    let Some(mut c) = Client::start(&dir, Hup::Ignored, &BASE) else {
        eprintln!("no pseudo terminal: skipped");
        return;
    };
    c.wait_for("Valkyrie");
    c.send("v");
    c.wait_for("--More--");
    c.send(" ");
    c.wait_for("Dlvl:1");
    // `save` is a file where the save folder should be: the write fails.
    std::fs::create_dir_all(dir.join("nethacked")).unwrap();
    std::fs::write(dir.join("nethacked/save"), b"in the way").unwrap();
    let (code, err) = c.hang_up();
    assert_eq!(code, Some(1), "stderr: {err}");
    assert!(err.contains("not saved"), "stderr: {err}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_failed_save_exits_1_when_stderr_is_the_closed_terminal_too() {
    // T21: a failed save ends with exit 1. With stderr on the terminal that is gone,
    // the message has nowhere to go and must not panic (101).
    let dir = test_dir("nosave-tty", Hup::Ignored);
    let Some(mut c) = Client::start_with(&dir, Hup::Ignored, &BASE, true) else {
        eprintln!("no pseudo terminal: skipped");
        return;
    };
    c.wait_for("Valkyrie");
    c.send("v");
    c.wait_for("--More--");
    c.send(" ");
    c.wait_for("Dlvl:1");
    std::fs::create_dir_all(dir.join("nethacked")).unwrap();
    std::fs::write(dir.join("nethacked/save"), b"in the way").unwrap();
    let (code, _) = c.hang_up();
    assert_eq!(code, Some(1));
    let _ = std::fs::remove_dir_all(&dir);
}
