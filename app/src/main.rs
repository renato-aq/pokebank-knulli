//! A ponte entre o aplicativo e o aparelho: abre a tela, traduz os botões e chama o resto.
//!
//! O SDL2 é uma biblioteca em C que já vem no Knulli. Ela esconde as diferenças de tela e de
//! controle entre aparelhos, um pouco como o navegador faz para o React.

mod pads;

use std::{
    env,
    path::PathBuf,
    process::ExitCode,
    time::{Duration, Instant},
};

use pads::{Change, Pads};
use pokebank_app::{App, Canvas, canvas, input::Repeater, view};
use sdl2::{
    event::Event,
    keyboard::{Keycode, Mod},
    pixels::PixelFormatEnum,
};

const SAVES: &str = "/userdata/saves";
/// Quando nada acontece, basta acordar de vez em quando: poupa bateria.
const IDLE: Duration = Duration::from_millis(400);
const WHILE_HOLDING: Duration = Duration::from_millis(15);

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            // O script de abertura manda isto para o log.txt.
            eprintln!("Erro: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let folder = env::args_os()
        .nth(1)
        .map_or_else(|| SAVES.into(), PathBuf::from);

    sdl2::hint::set("SDL_RENDER_SCALE_QUALITY", "linear");
    let sdl = sdl2::init()?;
    let video = sdl.video()?;
    let driver = video.current_video_driver();
    let mut window = video.window("pokebank", canvas::WIDTH as u32, canvas::HEIGHT as u32);
    // No computador, uma janela comum. No portátil, a tela inteira.
    if matches!(driver, "x11" | "wayland" | "cocoa" | "windows") {
        window.position_centered();
    } else {
        window.fullscreen_desktop();
    }
    let window = window.build().map_err(|error| error.to_string())?;
    sdl.mouse().show_cursor(false);

    let mut screen = window
        .into_canvas()
        .build()
        .map_err(|error| error.to_string())?;
    // Numa TV pelo HDMI a imagem cresce mantendo a proporção.
    screen
        .set_logical_size(canvas::WIDTH as u32, canvas::HEIGHT as u32)
        .map_err(|error| error.to_string())?;
    eprintln!(
        "SDL {}, vídeo {driver}, desenho {}, tela {:?}, saves em {}",
        sdl2::version::version(),
        screen.info().name,
        screen.output_size()?,
        folder.display()
    );
    let textures = screen.texture_creator();
    let mut texture = textures
        .create_texture_streaming(
            PixelFormatEnum::ARGB8888,
            canvas::WIDTH as u32,
            canvas::HEIGHT as u32,
        )
        .map_err(|error| error.to_string())?;

    let mut pads = Pads::new(sdl.game_controller()?, sdl.joystick()?);
    let mut events = sdl.event_pump()?;
    let mut repeater = Repeater::default();
    let mut app = App::new(folder);
    let mut sheet = Canvas::default();

    let mut show = |app: &App| -> Result<(), String> {
        view::draw(app, &mut sheet);
        texture.with_lock(None, |bytes, row| sheet.copy_to_bgrx(bytes, row))?;
        screen.clear();
        screen.copy(&texture, None, None)?;
        screen.present();
        Ok(())
    };

    while app.is_running {
        show(&app)?;
        if app.has_pending_write() {
            // O aviso "Gravando" já está na tela.
            app.write();
            // Botões apertados durante a gravação não valem para a tela seguinte.
            for event in events.poll_iter() {
                if matches!(event, Event::Quit { .. }) {
                    app.is_running = false;
                }
                pads.translate(&event);
            }
            repeater = Repeater::default();
            continue;
        }

        let wait = if repeater.is_holding() {
            WHILE_HOLDING
        } else {
            IDLE
        };
        let first = events.wait_event_timeout(wait.as_millis() as u32);
        for event in first.into_iter().chain(events.poll_iter()) {
            if is_quit(&event) {
                return Ok(());
            }
            for change in pads.translate(&event) {
                match change {
                    Change::Pressed(button) => {
                        repeater.press(button, Instant::now());
                        app.press(button);
                    }
                    Change::Released(button) => repeater.release(button),
                }
                if app.has_pending_write() || !app.is_running {
                    break;
                }
            }
            // Mostra "Gravando" antes de olhar outros botões.
            if app.has_pending_write() || !app.is_running {
                break;
            }
        }
        if let Some(button) = repeater.due(Instant::now()) {
            app.press(button);
        }
    }
    Ok(())
}

/// O Knulli pede para fechar com um sinal, que o SDL transforma em `Quit`, ou com Alt+F4.
fn is_quit(event: &Event) -> bool {
    match event {
        Event::Quit { .. } => true,
        Event::KeyDown {
            keycode: Some(Keycode::F4),
            keymod,
            ..
        } => keymod.intersects(Mod::LALTMOD | Mod::RALTMOD),
        _ => false,
    }
}
