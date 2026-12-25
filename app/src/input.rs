//! Os botões que o aplicativo entende, com o nome escrito no portátil.

use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Up,
    Down,
    Left,
    Right,
    A,
    B,
    L1,
    R1,
}

impl Button {
    /// Só direção e troca de caixa repetem ao segurar. A e B não, para ninguém confirmar uma
    /// gravação sem querer.
    fn repeats(self) -> bool {
        !matches!(self, Self::A | Self::B)
    }
}

const FIRST_REPEAT: Duration = Duration::from_millis(350);
const NEXT_REPEATS: Duration = Duration::from_millis(110);

/// Faz um botão segurado contar como vários toques.
#[derive(Default)]
pub struct Repeater {
    held: Option<(Button, Instant)>,
}

impl Repeater {
    pub fn press(&mut self, button: Button, now: Instant) {
        self.held = button.repeats().then_some((button, now + FIRST_REPEAT));
    }

    pub fn release(&mut self, button: Button) {
        if self.held.is_some_and(|(held, _)| held == button) {
            self.held = None;
        }
    }

    pub fn is_holding(&self) -> bool {
        self.held.is_some()
    }

    /// Devolve o botão quando chega a hora de repetir.
    pub fn due(&mut self, now: Instant) -> Option<Button> {
        let (button, next) = self.held.as_mut()?;
        if now < *next {
            return None;
        }
        *next = now + NEXT_REPEATS;
        Some(*button)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directions_repeat_while_held() {
        let start = Instant::now();
        let mut repeater = Repeater::default();
        repeater.press(Button::Down, start);
        assert_eq!(repeater.due(start + Duration::from_millis(100)), None);
        let later = start + FIRST_REPEAT;
        assert_eq!(repeater.due(later), Some(Button::Down));
        assert_eq!(repeater.due(later), None);
        assert_eq!(repeater.due(later + NEXT_REPEATS), Some(Button::Down));
        repeater.release(Button::Down);
        assert_eq!(repeater.due(later + FIRST_REPEAT), None);
    }

    #[test]
    fn confirm_and_cancel_never_repeat() {
        let start = Instant::now();
        let mut repeater = Repeater::default();
        for button in [Button::A, Button::B] {
            repeater.press(button, start);
            assert_eq!(repeater.due(start + FIRST_REPEAT * 10), None);
        }
    }
}
