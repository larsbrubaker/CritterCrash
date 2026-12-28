//! critter-crash-native: the physics prototype (Docs/PROTO_PHYSICS.md) in a desktop window, with
//! the phone controller served beside it (`critter_pad`): the window shows a QR code, and a phone
//! on the same network that scans it becomes the two-stick controller. The sticks come from the
//! phone and the game's events (a trick, a hit, a smash, the goal) go back to it, to buzz and show.
//!
//! `critter-crash [lab.json] [--port n] [--screenshot out.png [--frames n] [--drive l r]]`
//! - a tuning file to read instead of the built-in one;
//! - `--port`: the phone page's port (47321 unless given, so a phone can reconnect);
//! - `--screenshot`: run `--frames` frames (120 unless given), save the last and exit;
//!   `--drive l r` holds the two sticks' forward values the whole run.

use std::path::PathBuf;
use std::process::ExitCode;
use std::rc::Rc;

use agg_gui::App;
use agg_gui_shell::{Frame, RedrawPolicy, ShellConfig, ShellHost};
use critter_crash::view::{LabState, LabView, PadLink, SharedLab};
use critter_crash::{Lab, Place, Sticks, Tuning};
use critter_pad::PadServer;
use glam::Vec2;
use web_time::Instant;

struct Host {
    state: SharedLab,
    last: Option<Instant>,
}

impl ShellHost for Host {
    fn on_frame(&mut self, _app: &mut App, _frame: &Frame) {
        let now = Instant::now();
        let dt = self
            .last
            .map_or(0.0, |l| now.duration_since(l).as_secs_f32());
        self.last = Some(now);
        self.state.borrow_mut().advance(dt.min(0.25));
    }
}

struct Options {
    tuning: Option<PathBuf>,
    port: u16,
    screenshot: Option<PathBuf>,
    frames: u32,
    drive: Option<(f32, f32)>,
}

fn parse() -> Result<Options, String> {
    let mut o = Options {
        tuning: None,
        port: 47321,
        screenshot: None,
        frames: 120,
        drive: None,
    };
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut value = |name: &str| args.next().ok_or_else(|| format!("{name} needs a value"));
        let number = |s: String| s.parse::<f32>().map_err(|_| format!("not a number: {s}"));
        match a.as_str() {
            "--port" => o.port = number(value("--port")?)? as u16,
            "--screenshot" => o.screenshot = Some(PathBuf::from(value("--screenshot")?)),
            "--frames" => o.frames = number(value("--frames")?)? as u32,
            "--drive" => {
                let l = number(value("--drive")?)?;
                let r = number(value("--drive")?)?;
                o.drive = Some((l, r));
            }
            other if other.starts_with("--") => return Err(format!("unknown option {other}")),
            other => o.tuning = Some(PathBuf::from(other)),
        }
    }
    Ok(o)
}

fn main() -> ExitCode {
    let o = match parse() {
        Ok(o) => o,
        Err(why) => {
            eprintln!("{why}");
            return ExitCode::from(2);
        }
    };
    let tuning = match &o.tuning {
        Some(path) => match std::fs::read_to_string(path)
            .map_err(|e| e.to_string())
            .and_then(|t| Tuning::parse(&t))
        {
            Ok(t) => t,
            Err(why) => {
                eprintln!("{}: {why}", path.display());
                return ExitCode::FAILURE;
            }
        },
        None => Tuning::embedded(),
    };
    let pad = if let Some((l, r)) = o.drive {
        let sticks = Sticks {
            left: Vec2::new(0.0, l),
            right: Vec2::new(0.0, r),
        };
        Some(PadLink {
            url: "(held by --drive)".into(),
            qr_size: 0,
            qr_dark: Vec::new(),
            read: Box::new(move || vec![(0, sticks)]),
            // Held sticks are no phone: there is nothing to tell.
            send: Box::new(|_, _| {}),
        })
    } else {
        match PadServer::start(o.port) {
            Ok(server) => {
                println!("phone controller: {}", server.url());
                let qr = server.qr();
                // One server, read by the lab and written to by it; it stops when both let go.
                let server = Rc::new(server);
                let reader = Rc::clone(&server);
                Some(PadLink {
                    url: server.url(),
                    qr_size: qr.size,
                    qr_dark: qr.dark,
                    read: Box::new(move || {
                        let sticks = |(left, right): ([f32; 2], [f32; 2])| Sticks {
                            left: Vec2::from(left),
                            right: Vec2::from(right),
                        };
                        let all = reader.pads().into_iter();
                        all.map(|(id, s)| (id, sticks(s))).collect()
                    }),
                    send: Box::new(move |to, event| server.send_to(to, event)),
                })
            }
            Err(why) => {
                eprintln!("no phone controller: {why}");
                None
            }
        }
    };
    let mut config = ShellConfig::new("Critter Crash")
        .with_logical_size(1280.0, 720.0)
        .with_redraw_policy(RedrawPolicy::Continuous)
        .with_device_label("critter-crash");
    if let Some(path) = &o.screenshot {
        config = config.with_screenshot(path.clone(), o.frames);
    }
    let result = agg_gui_shell::run(config, move |_init| {
        let state = LabState::share(Lab::at(tuning, Place::Yard), pad);
        let mut app = App::new(Box::new(LabView::new(state.clone())));
        app.focus_first();
        Ok((app, Host { state, last: None }))
    });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("the lab could not start: {why}");
            ExitCode::FAILURE
        }
    }
}
