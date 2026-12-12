//! The one place the client reads events from the terminal (finding F76).
//!
//! C's tty port ends the game when the terminal goes away: `hangup` and
//! `end_of_input` (cmd.c) save and exit, `HUPSKIP` (wintty.c) stops any more
//! terminal I/O. crossterm 0.28 does neither: `event::read` ignores a read of
//! 0 bytes and an EIO and loops on them, at full CPU.
//!
//! So this module reads the bytes itself, with `poll(2)` on the terminal and on
//! two self-pipes that signal-hook writes to, and turns them into crossterm's
//! `Event`s. Two things end the input, and both come back as the same
//! [`gone`] error from [`read_event`], to every caller:
//! - a hangup signal: SIGHUP, SIGXCPU (C `sethanguphandler`) and SIGTERM;
//! - a terminal that is gone: `poll` says POLLHUP or POLLERR, or a read gives
//!   0 bytes or EIO.
//!
//! The idle client sleeps in `poll` with no timeout: it uses no CPU.

use crossterm::event::Event;
use std::io;

/// What a caller gets when the terminal or its session is gone.
#[derive(Debug)]
pub(crate) struct Hangup;

impl std::fmt::Display for Hangup {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the terminal is gone")
    }
}

impl std::error::Error for Hangup {}

/// The error every read returns once the input has ended.
pub(crate) fn gone() -> io::Error {
    io::Error::new(io::ErrorKind::BrokenPipe, Hangup)
}

/// The error is the end of the input, or a write to a terminal that is gone
/// (EPIPE, EIO): the game saves and ends, it does not report an I/O error.
pub(crate) fn is_gone(e: &io::Error) -> bool {
    e.kind() == io::ErrorKind::BrokenPipe || e.raw_os_error() == Some(5)
}

/// Catch the hangup signals and open the input. Call before the terminal
/// mode changes, so that a hangup during the start-up is caught too.
pub(crate) fn install() -> io::Result<()> {
    imp::install()
}

/// The next event; `Err` with [`is_gone`] at the end of the input.
pub(crate) fn read_event() -> io::Result<Event> {
    imp::read_event()
}

#[cfg(unix)]
mod parse;

#[cfg(not(unix))]
mod imp {
    use crossterm::event::{self, Event};
    use std::io;

    pub(super) fn install() -> io::Result<()> {
        Ok(())
    }

    pub(super) fn read_event() -> io::Result<Event> {
        event::read()
    }
}

#[cfg(unix)]
mod imp {
    use super::gone;
    use super::parse::parse;
    use crossterm::event::Event;
    use signal_hook::consts::{SIGHUP, SIGTERM, SIGWINCH, SIGXCPU};
    use std::collections::VecDeque;
    use std::fs::File;
    use std::io;
    use std::os::fd::{AsRawFd, RawFd};
    use std::os::unix::net::UnixStream;
    use std::sync::{Mutex, PoisonError};
    use std::time::{Duration, Instant};

    /// How long the rest of a started key sequence may take to arrive.
    const SEQUENCE_MS: u64 = 100;
    /// Without a pollable terminal (`/dev/tty` on macOS) the terminal is read
    /// without blocking at this interval; signals still wake at once.
    const TICK_MS: i32 = 500;

    static READER: Mutex<Option<Reader>> = Mutex::new(None);

    pub(super) fn install() -> io::Result<()> {
        let mut guard = READER.lock().unwrap_or_else(PoisonError::into_inner);
        if guard.is_none() {
            *guard = Some(Reader::open()?);
        }
        Ok(())
    }

    pub(super) fn read_event() -> io::Result<Event> {
        install()?;
        let mut guard = READER.lock().unwrap_or_else(PoisonError::into_inner);
        guard.as_mut().ok_or_else(gone)?.next_event()
    }

    enum Wake {
        Input,
        Resize,
        Timeout,
    }

    enum Fill {
        Bytes,
        Resize,
        Timeout,
    }

    struct Reader {
        tty: RawFd,
        /// Keeps `/dev/tty` open when stdin is not a terminal.
        _file: Option<File>,
        /// Readable once SIGHUP, SIGTERM or SIGXCPU came.
        hup: UnixStream,
        /// Readable once SIGWINCH came.
        winch: UnixStream,
        bytes: Vec<u8>,
        queue: VecDeque<Event>,
        /// `poll` does not work on the terminal: see [`TICK_MS`].
        tick: bool,
    }

    /// A self-pipe: its read end, its write end registered for `signals`.
    fn signal_pipe(signals: &[i32]) -> io::Result<UnixStream> {
        let (read, write) = UnixStream::pair()?;
        read.set_nonblocking(true)?;
        write.set_nonblocking(true)?;
        for &sig in signals {
            // Replaces SIG_IGN too: as in C, a hangup ends the game even
            // under `nohup`.
            signal_hook::low_level::pipe::register(sig, write.try_clone()?)?;
        }
        Ok(read)
    }

    impl Reader {
        fn open() -> io::Result<Reader> {
            let hup = signal_pipe(&[SIGHUP, SIGTERM, SIGXCPU])?;
            let winch = signal_pipe(&[SIGWINCH])?;
            // crossterm reads stdin when it is a terminal, else `/dev/tty`.
            let (tty, file) = if unsafe { libc::isatty(0) } == 1 {
                (0, None)
            } else {
                let f = File::options().read(true).write(true).open("/dev/tty")?;
                (f.as_raw_fd(), Some(f))
            };
            Ok(Reader {
                tty,
                _file: file,
                hup,
                winch,
                bytes: Vec::new(),
                queue: VecDeque::new(),
                tick: false,
            })
        }

        fn next_event(&mut self) -> io::Result<Event> {
            loop {
                if let Some(event) = self.queue.pop_front() {
                    return Ok(event);
                }
                // A signal that came while no read was waiting counts too.
                self.check_hangup()?;
                let mut limit = None;
                if !self.bytes.is_empty() {
                    let (keys, used, more) = parse(&self.bytes);
                    self.bytes.drain(..used);
                    self.queue.extend(keys.into_iter().map(Event::Key));
                    if !self.queue.is_empty() {
                        continue;
                    }
                    if more {
                        limit = Some(Duration::from_millis(SEQUENCE_MS));
                    }
                }
                match self.fill(limit)? {
                    Fill::Bytes => {}
                    Fill::Resize => {
                        let (cols, rows) = crossterm::terminal::size()?;
                        return Ok(Event::Resize(cols, rows));
                    }
                    // The rest of the sequence did not come: drop it.
                    Fill::Timeout => self.bytes.clear(),
                }
            }
        }

        fn check_hangup(&self) -> io::Result<()> {
            let mut fd = libc::pollfd {
                fd: self.hup.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            };
            // SAFETY: one valid pollfd.
            let n = unsafe { libc::poll(&mut fd, 1, 0) };
            if n > 0 && fd.revents != 0 {
                return Err(gone());
            }
            Ok(())
        }

        /// Wait for bytes (and read them into `self.bytes`), a resize, or the
        /// end of `limit`.
        fn fill(&mut self, limit: Option<Duration>) -> io::Result<Fill> {
            let deadline = limit.map(|d| Instant::now() + d);
            loop {
                let left = deadline.map(|d| {
                    i32::try_from(d.saturating_duration_since(Instant::now()).as_millis())
                        .unwrap_or(i32::MAX)
                });
                let slice = match (self.tick, left) {
                    (true, Some(l)) => l.min(TICK_MS),
                    (true, None) => TICK_MS,
                    (false, l) => l.unwrap_or(-1),
                };
                match self.wait(slice)? {
                    Wake::Resize => return Ok(Fill::Resize),
                    Wake::Input => {
                        if self.read_some()? {
                            return Ok(Fill::Bytes);
                        }
                    }
                    Wake::Timeout => {
                        if self.tick && self.read_some()? {
                            return Ok(Fill::Bytes);
                        }
                        if left.is_some_and(|l| l <= slice) {
                            return Ok(Fill::Timeout);
                        }
                    }
                }
            }
        }

        /// `poll` on the pipes and the terminal. Err: a hangup signal, or the
        /// terminal says it is gone.
        fn wait(&mut self, timeout_ms: i32) -> io::Result<Wake> {
            let ev = libc::POLLIN;
            let mut fds = [
                libc::pollfd {
                    fd: self.hup.as_raw_fd(),
                    events: ev,
                    revents: 0,
                },
                libc::pollfd {
                    fd: self.winch.as_raw_fd(),
                    events: ev,
                    revents: 0,
                },
                libc::pollfd {
                    fd: self.tty,
                    events: ev,
                    revents: 0,
                },
            ];
            loop {
                let count = if self.tick { 2 } else { 3 };
                // SAFETY: `fds` holds `count` valid pollfd structs.
                let n = unsafe { libc::poll(fds.as_mut_ptr(), count, timeout_ms) };
                if n < 0 {
                    let e = io::Error::last_os_error();
                    if e.kind() == io::ErrorKind::Interrupted {
                        continue;
                    }
                    return Err(e);
                }
                if fds[0].revents != 0 {
                    return Err(gone());
                }
                if !self.tick {
                    let r = fds[2].revents;
                    if r & libc::POLLNVAL != 0 {
                        // Not pollable: read it without blocking instead.
                        self.tick = true;
                        set_nonblocking(self.tty)?;
                        return Ok(Wake::Timeout);
                    }
                    // Data and a hangup together: the hangup wins, as in C.
                    if r & (libc::POLLHUP | libc::POLLERR) != 0 {
                        return Err(gone());
                    }
                    if r & libc::POLLIN != 0 {
                        return Ok(Wake::Input);
                    }
                }
                if fds[1].revents & libc::POLLIN != 0 {
                    drain(&self.winch);
                    return Ok(Wake::Resize);
                }
                if n == 0 {
                    return Ok(Wake::Timeout);
                }
            }
        }

        /// One read of what the terminal has. `Ok(false)`: nothing yet.
        fn read_some(&mut self) -> io::Result<bool> {
            let mut buf = [0u8; 1024];
            // SAFETY: `buf` is valid for `buf.len()` bytes.
            let n = unsafe { libc::read(self.tty, buf.as_mut_ptr().cast(), buf.len()) };
            if n > 0 {
                self.bytes.extend_from_slice(&buf[..n as usize]);
                return Ok(true);
            }
            if n == 0 {
                return Err(gone());
            }
            let e = io::Error::last_os_error();
            match e.raw_os_error() {
                Some(libc::EINTR | libc::EAGAIN) => Ok(false),
                Some(libc::EIO) => Err(gone()),
                _ => Err(e),
            }
        }
    }

    fn set_nonblocking(fd: RawFd) -> io::Result<()> {
        // SAFETY: fcntl on a descriptor this module holds open.
        unsafe {
            let flags = libc::fcntl(fd, libc::F_GETFL);
            if flags < 0 || libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) < 0 {
                return Err(io::Error::last_os_error());
            }
        }
        Ok(())
    }

    fn drain(pipe: &UnixStream) {
        let mut buf = [0u8; 64];
        // SAFETY: `buf` is valid; the stream is non-blocking.
        while unsafe { libc::read(pipe.as_raw_fd(), buf.as_mut_ptr().cast(), buf.len()) } > 0 {}
    }
}
