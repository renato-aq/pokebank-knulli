//! Gera imagens das telas, sem janela, para conferir o visual no computador.
//!
//! cargo run --example telas -- <pasta com saves> <pasta das imagens> <botões>
//!
//! Os botões são letras: U D L R (direções), A, B, < (L1) e > (R1). Cada um gera uma imagem.

use std::{env, fs::File, io::BufWriter, path::Path};

use pokebank_app::{App, Button, Canvas, canvas, view};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    let [saves, output, buttons] = args.as_slice() else {
        return Err("uso: telas <pasta com saves> <pasta das imagens> <botões>".into());
    };
    let mut app = App::new(saves);
    let mut sheet = Canvas::default();
    save(&app, &mut sheet, &Path::new(output).join("00.png"))?;
    for (index, letter) in buttons.chars().enumerate() {
        app.press(match letter {
            'U' => Button::Up,
            'D' => Button::Down,
            'L' => Button::Left,
            'R' => Button::Right,
            'A' => Button::A,
            'B' => Button::B,
            '<' => Button::L1,
            '>' => Button::R1,
            other => return Err(format!("botão desconhecido: {other}").into()),
        });
        save(
            &app,
            &mut sheet,
            &Path::new(output).join(format!("{:02}.png", index + 1)),
        )?;
        if app.has_pending_write() {
            app.write();
            save(
                &app,
                &mut sheet,
                &Path::new(output).join(format!("{:02}-gravado.png", index + 1)),
            )?;
        }
    }
    Ok(())
}

fn save(app: &App, sheet: &mut Canvas, path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    view::draw(app, sheet);
    let bytes: Vec<u8> = sheet
        .pixels()
        .iter()
        .flat_map(|color| {
            let [_, red, green, blue] = color.0.to_be_bytes();
            [red, green, blue]
        })
        .collect();
    let file = BufWriter::new(File::create(path)?);
    let mut encoder = png::Encoder::new(file, canvas::WIDTH as u32, canvas::HEIGHT as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.write_header()?.write_image_data(&bytes)?;
    Ok(())
}
