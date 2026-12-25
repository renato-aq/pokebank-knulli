//! Dos botões do SDL para os botões escritos no portátil.

use std::path::Path;

use pokebank_app::Button;
use sdl2::{
    GameControllerSubsystem, JoystickSubsystem,
    controller::{Axis, Button as Pad, GameController},
    event::Event,
    keyboard::Keycode,
};

/// Existe quando a opção "Xbox layout" está ligada para Ports no Knulli.
const XBOX_LAYOUT_FLAG: &str = "/var/run/ports_xbox_layout.flag";

/// Quanto o direcional analógico precisa andar para contar, e até onde voltar para soltar.
const STICK_ON: i16 = 18_000;
const STICK_OFF: i16 = 11_000;

#[derive(Clone, Copy)]
pub enum Change {
    Pressed(Button),
    Released(Button),
}

/// Os controles ligados e a tradução para os nomes escritos no portátil.
pub struct Pads {
    controllers: GameControllerSubsystem,
    joysticks: JoystickSubsystem,
    /// Um controle fechado para de mandar eventos, então eles ficam guardados aqui.
    open: Vec<GameController>,
    has_xbox_layout: bool,
    stick: [Option<Button>; 2],
}

impl Pads {
    pub fn new(controllers: GameControllerSubsystem, joysticks: JoystickSubsystem) -> Self {
        Self {
            controllers,
            joysticks,
            open: Vec::new(),
            has_xbox_layout: Path::new(XBOX_LAYOUT_FLAG).exists(),
            stick: [None, None],
        }
    }

    pub fn translate(&mut self, event: &Event) -> Vec<Change> {
        match *event {
            Event::JoyDeviceAdded { which, .. } => {
                self.connect(which);
                Vec::new()
            }
            Event::ControllerButtonDown { button, .. } => self
                .pad_button(button)
                .map(Change::Pressed)
                .into_iter()
                .collect(),
            Event::ControllerButtonUp { button, .. } => self
                .pad_button(button)
                .map(Change::Released)
                .into_iter()
                .collect(),
            Event::ControllerAxisMotion { axis, value, .. } => self.stick(axis, value),
            Event::KeyDown {
                keycode: Some(key),
                repeat: false,
                ..
            } => key_button(key).map(Change::Pressed).into_iter().collect(),
            Event::KeyUp {
                keycode: Some(key), ..
            } => key_button(key).map(Change::Released).into_iter().collect(),
            _ => Vec::new(),
        }
    }

    fn connect(&mut self, index: u32) {
        if !self.controllers.is_game_controller(index) {
            // O Knulli costuma passar o mapa dos botões pronto. Se não passou, usa o mapa que
            // o próprio Knulli tem para o RG40XX H.
            if let Ok(guid) = self.joysticks.device_guid(index) {
                let _ = self
                    .controllers
                    .add_mapping(&format!("{guid},{RG40XX_H_MAPPING}"));
            }
        }
        match self.controllers.open(index) {
            Ok(controller) => {
                eprintln!("Controle: {}", controller.mapping());
                self.open.push(controller);
            }
            Err(error) => eprintln!("Não abri o controle {index}: {error}"),
        }
    }

    /// O SDL chama de "A" o botão de baixo, como no Xbox. No portátil, como na Nintendo, o A
    /// fica à direita, e o Knulli avisa o SDL disso trocando os nomes. Aqui a troca é desfeita.
    fn pad_button(&self, button: Pad) -> Option<Button> {
        Some(match button {
            Pad::DPadUp => Button::Up,
            Pad::DPadDown => Button::Down,
            Pad::DPadLeft => Button::Left,
            Pad::DPadRight => Button::Right,
            Pad::A if self.has_xbox_layout => Button::A,
            Pad::B if self.has_xbox_layout => Button::B,
            Pad::A => Button::B,
            Pad::B => Button::A,
            Pad::LeftShoulder => Button::L1,
            Pad::RightShoulder => Button::R1,
            _ => return None,
        })
    }

    /// Transforma o direcional analógico em toques.
    fn stick(&mut self, axis: Axis, value: i16) -> Vec<Change> {
        let (slot, negative, positive) = match axis {
            Axis::LeftX => (0, Button::Left, Button::Right),
            Axis::LeftY => (1, Button::Up, Button::Down),
            _ => return Vec::new(),
        };
        let now = match value {
            value if value <= -STICK_ON => Some(negative),
            value if value >= STICK_ON => Some(positive),
            // Entre os dois limites, continua como estava: evita tremer na borda.
            value if value.saturating_abs() > STICK_OFF => return Vec::new(),
            _ => None,
        };
        let before = std::mem::replace(&mut self.stick[slot], now);
        if before == now {
            return Vec::new();
        }
        before
            .map(Change::Released)
            .into_iter()
            .chain(now.map(Change::Pressed))
            .collect()
    }
}

/// Os números vêm do `es_input.cfg` do Knulli, entrada "Anbernic RG40XX-H Controller", com os
/// nomes de A e B (e X e Y) trocados como o Knulli faz.
const RG40XX_H_MAPPING: &str = "RG40XX-H,platform:Linux,\
    b:b3,a:b4,x:b5,y:b6,leftshoulder:b7,rightshoulder:b8,back:b9,start:b10,\
    dpup:h0.1,dpright:h0.2,dpdown:h0.4,dpleft:h0.8,leftx:a0,lefty:a1,";

/// Teclado, só para testar no computador.
fn key_button(key: Keycode) -> Option<Button> {
    Some(match key {
        Keycode::Up => Button::Up,
        Keycode::Down => Button::Down,
        Keycode::Left => Button::Left,
        Keycode::Right => Button::Right,
        Keycode::Z => Button::A,
        Keycode::X => Button::B,
        Keycode::Q => Button::L1,
        Keycode::W => Button::R1,
        _ => return None,
    })
}
