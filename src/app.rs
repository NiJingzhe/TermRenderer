use std::{
    env,
    io::{stdout, Stdout, Write},
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};

use anyhow::{anyhow, bail, Context, Result};
use crossterm::{
    cursor::{self, MoveTo},
    event::{self, Event, KeyCode, KeyEvent, KeyModifiers},
    execute, queue,
    style::{Color, Print, ResetColor, SetForegroundColor},
    terminal::{
        self, Clear, ClearType, DisableLineWrap, EnableLineWrap, EnterAlternateScreen,
        LeaveAlternateScreen,
    },
};
use termrender::{kitty, Camera, Mesh, Quality, SurfaceConfig, TerminalSurface, Viewport};

const TARGET_FRAME_TIME: Duration = Duration::from_millis(33);
const STATUS_ROWS: u16 = 2;

pub fn run() -> Result<()> {
    let cli = Cli::parse()?;
    if cli.show_help {
        print_help();
        return Ok(());
    }

    let mesh = match &cli.path {
        Some(path) => Mesh::from_path(path)?.normalized(),
        None => Mesh::demo_mesh(),
    };

    let _terminal = TerminalGuard::enter()?;
    let mut out = stdout();
    let mut surface = TerminalSurface::new(SurfaceConfig {
        quality: cli.quality,
    });

    let mut camera = Camera::default();
    let mut auto_spin = !cli.no_spin;
    let mut fps = 0.0_f32;

    loop {
        let frame_start = Instant::now();

        while event::poll(Duration::from_millis(0))? {
            match event::read()? {
                Event::Key(key) => {
                    if handle_key(key, &mut camera, &mut auto_spin) {
                        return Ok(());
                    }
                }
                Event::Resize(_, _) => {}
                _ => {}
            }
        }

        if auto_spin {
            camera.yaw += 0.45 * TARGET_FRAME_TIME.as_secs_f32();
        }

        let (cols, rows) = terminal::size().context("failed to get terminal size")?;
        let viewport = Viewport::full_screen(cols, rows, STATUS_ROWS);
        surface.render_and_present(&mut out, &mesh, camera, viewport)?;
        draw_status(
            &mut out,
            &mesh,
            cli.quality,
            camera,
            auto_spin,
            fps,
            cols,
            rows,
        )?;

        let elapsed = frame_start.elapsed();
        if elapsed > Duration::ZERO {
            let instant_fps = 1.0 / elapsed.as_secs_f32();
            fps = if fps == 0.0 {
                instant_fps
            } else {
                fps * 0.9 + instant_fps * 0.1
            };
        }

        if let Some(remaining) = TARGET_FRAME_TIME.checked_sub(elapsed) {
            thread::sleep(remaining);
        }
    }
}

fn handle_key(key: KeyEvent, camera: &mut Camera, auto_spin: &mut bool) -> bool {
    if key.modifiers.contains(KeyModifiers::CONTROL) && matches!(key.code, KeyCode::Char('c')) {
        return true;
    }

    match key.code {
        KeyCode::Esc | KeyCode::Char('q') => return true,
        KeyCode::Left | KeyCode::Char('a') => {
            camera.yaw -= 0.12;
            *auto_spin = false;
        }
        KeyCode::Right | KeyCode::Char('d') => {
            camera.yaw += 0.12;
            *auto_spin = false;
        }
        KeyCode::Up | KeyCode::Char('w') => {
            camera.pitch += 0.12;
            *auto_spin = false;
        }
        KeyCode::Down | KeyCode::Char('s') => {
            camera.pitch -= 0.12;
            *auto_spin = false;
        }
        KeyCode::Char('=') | KeyCode::Char('+') | KeyCode::PageUp => {
            camera.zoom = (camera.zoom * 1.12).clamp(0.45, 2.5);
        }
        KeyCode::Char('-') | KeyCode::Char('_') | KeyCode::PageDown => {
            camera.zoom = (camera.zoom / 1.12).clamp(0.45, 2.5);
        }
        KeyCode::Char(' ') => {
            *auto_spin = !*auto_spin;
        }
        KeyCode::Char('r') => {
            *camera = Camera::default();
            *auto_spin = true;
        }
        _ => {}
    }

    false
}

fn draw_status(
    out: &mut Stdout,
    mesh: &Mesh,
    quality: Quality,
    camera: Camera,
    auto_spin: bool,
    fps: f32,
    cols: u16,
    rows: u16,
) -> Result<()> {
    let file_label = mesh
        .source
        .as_ref()
        .and_then(|path| path.file_name())
        .and_then(|name| name.to_str())
        .unwrap_or(&mesh.name);

    let status = format!(
        "termrender  {file_label}  tris:{}  fps:{fps:>5.1}  zoom:{:>4.2}  quality:{}  spin:{}",
        mesh.triangles.len(),
        camera.zoom,
        quality.label(),
        if auto_spin { "on" } else { "off" }
    );
    let controls = "controls  wasd/arrows rotate  +/- zoom  space toggle spin  r reset  q quit";

    let status_row = rows.saturating_sub(2);
    let controls_row = rows.saturating_sub(1);
    let max_width = cols as usize;

    queue!(
        out,
        MoveTo(0, status_row),
        Clear(ClearType::CurrentLine),
        SetForegroundColor(Color::Rgb {
            r: 224,
            g: 213,
            b: 191
        }),
        Print(truncate(&status, max_width)),
        MoveTo(0, controls_row),
        Clear(ClearType::CurrentLine),
        SetForegroundColor(Color::Rgb {
            r: 160,
            g: 173,
            b: 188
        }),
        Print(truncate(controls, max_width)),
        ResetColor
    )?;
    out.flush()?;
    Ok(())
}

fn truncate(input: &str, max_len: usize) -> String {
    input.chars().take(max_len).collect()
}

struct Cli {
    path: Option<PathBuf>,
    quality: Quality,
    no_spin: bool,
    show_help: bool,
}

impl Cli {
    fn parse() -> Result<Self> {
        let mut path = None;
        let mut quality = Quality::Medium;
        let mut no_spin = false;
        let mut show_help = false;

        let mut args = env::args().skip(1);
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "-h" | "--help" => {
                    show_help = true;
                }
                "--no-spin" => {
                    no_spin = true;
                }
                "--quality" => {
                    let value = args.next().context("--quality requires a value")?;
                    quality = Quality::from_str(&value).ok_or_else(|| {
                        anyhow!("unknown quality '{value}', expected low|medium|high")
                    })?;
                }
                value if value.starts_with('-') => {
                    bail!("unknown option '{value}'");
                }
                value => {
                    if path.is_some() {
                        bail!("only one STL path can be provided");
                    }
                    path = Some(PathBuf::from(value));
                }
            }
        }

        Ok(Self {
            path,
            quality,
            no_spin,
            show_help,
        })
    }
}

fn print_help() {
    println!(
        "termrender\n\nUsage:\n  cargo run -- [path/to/model.stl] [--quality low|medium|high] [--no-spin]\n\nIf no STL is provided, a built-in demo mesh is rendered.\nDesigned for kitty graphics protocol terminals such as Ghostty and kitty."
    );
}

struct TerminalGuard;

impl TerminalGuard {
    fn enter() -> Result<Self> {
        terminal::enable_raw_mode()?;
        let mut out = stdout();
        execute!(
            out,
            EnterAlternateScreen,
            DisableLineWrap,
            cursor::Hide,
            Clear(ClearType::All),
            MoveTo(0, 0)
        )?;
        Ok(Self)
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = terminal::disable_raw_mode();
        let mut out = stdout();
        let _ = kitty::delete_visible(&mut out);
        let _ = execute!(
            out,
            ResetColor,
            cursor::Show,
            EnableLineWrap,
            LeaveAlternateScreen
        );
    }
}
