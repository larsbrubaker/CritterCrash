//! obliterhex-native: ObliterHex in a desktop window, for development. The window, its loop and
//! its input are agg-gui-shell's; the game is `obliterhex`. The content is read from `assets/`
//! (the folder given as the first argument, else `assets` in the working folder, else the copy
//! built in), so a change to the data shows on the next start with no rebuild.
//!
//! `--screenshot <png>` draws `--frames <n>` frames (90 unless given), writes the last to the
//! file and exits; `--hold <n|e|s|w>` holds a direction key the whole run, so a picture of the
//! tank walking can be taken with no hands. Usage:
//! `obliterhex [assets folder] [--screenshot out.png [--frames 90] [--hold n]]`.

use std::path::PathBuf;
use std::process::ExitCode;

use agg_gui::App;
use agg_gui_shell::{Frame, RedrawPolicy, ShellConfig, ShellHost};
use gfg_drive::Direction;
use obliterhex::{Content, Game, SharedGame, Visuals};
use web_time::Instant;

struct GameHost {
    game: SharedGame,
    last: Option<Instant>,
    hold: Option<Direction>,
}

/// What the command line asks for.
struct Options {
    assets: PathBuf,
    screenshot: Option<PathBuf>,
    frames: u32,
    hold: Option<Direction>,
}

fn parse(args: impl Iterator<Item = String>) -> Result<Options, String> {
    let mut o = Options {
        assets: PathBuf::from("assets"),
        screenshot: None,
        frames: 90,
        hold: None,
    };
    let mut args = args.peekable();
    while let Some(a) = args.next() {
        let mut value = |name: &str| args.next().ok_or_else(|| format!("{name} needs a value"));
        match a.as_str() {
            "--screenshot" => o.screenshot = Some(PathBuf::from(value("--screenshot")?)),
            "--frames" => {
                o.frames = value("--frames")?
                    .parse()
                    .map_err(|_| "--frames takes a whole number".to_string())?
            }
            "--hold" => {
                o.hold = Some(match value("--hold")?.as_str() {
                    "n" => Direction::North,
                    "s" => Direction::South,
                    "e" => Direction::East,
                    "w" => Direction::West,
                    other => return Err(format!("--hold takes n, e, s or w, not {other}")),
                })
            }
            other if other.starts_with("--") => return Err(format!("unknown option {other}")),
            other => o.assets = PathBuf::from(other),
        }
    }
    Ok(o)
}

impl ShellHost for GameHost {
    fn on_frame(&mut self, _app: &mut App, _frame: &Frame) {
        let now = Instant::now();
        let elapsed = self
            .last
            .map_or(0.0, |l| now.duration_since(l).as_secs_f64());
        self.last = Some(now);
        if let Some(d) = self.hold.take() {
            self.game.borrow_mut().keys_mut().press(d);
        }
        obliterhex::advance(&self.game, elapsed.min(0.25));
    }
}

fn content(dir: &std::path::Path) -> Result<Content, String> {
    if dir.join("tank.json").is_file() {
        println!("content: {}", dir.display());
        Content::load(dir)
    } else {
        println!("content: built in");
        Content::embedded()
    }
}

fn main() -> ExitCode {
    let options = match parse(std::env::args().skip(1)) {
        Ok(o) => o,
        Err(why) => {
            eprintln!("{why}");
            return ExitCode::from(2);
        }
    };
    let content = match content(&options.assets) {
        Ok(c) => c,
        Err(why) => {
            eprintln!("The content could not be read: {why}");
            return ExitCode::FAILURE;
        }
    };
    let mut config = ShellConfig::new("ObliterHex")
        // A phone held upright, for trying the portrait layout on a desktop.
        .with_logical_size(430.0, 860.0)
        .with_redraw_policy(RedrawPolicy::Continuous)
        .with_device_label("obliterhex");
    if let Some(path) = &options.screenshot {
        config = config.with_screenshot(path.clone(), options.frames);
    }
    let visuals = match Visuals::new(&content) {
        Ok(v) => v,
        Err(why) => {
            eprintln!("A model could not be read: {why}");
            return ExitCode::FAILURE;
        }
    };
    let hold = options.hold;
    let result = agg_gui_shell::run(config, move |_init| {
        let game = obliterhex::share(Game::new(content));
        let app = obliterhex::build_app(game.clone(), visuals);
        Ok((
            app,
            GameHost {
                game,
                last: None,
                hold,
            },
        ))
    });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("The game could not start: {why}");
            ExitCode::FAILURE
        }
    }
}
