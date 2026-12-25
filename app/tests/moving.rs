//! O aplicativo inteiro, dos botões ao disco, com saves sintéticos.

#[path = "../../pokebank/tests/common/mod.rs"]
mod common;

use std::{fs, path::PathBuf};

use common::{BLOCK_B, Builder, Mon, TempDir, Version, assert_block_is_sound};
use pokebank::{Location, SaveFile, Slot};
use pokebank_app::{
    App, Button, Canvas,
    app::{Boxes, Dialog, Screen, Side},
    view,
};

struct Fixture {
    folder: TempDir,
    fire_red: PathBuf,
    emerald: PathBuf,
}

impl Fixture {
    fn new(fire_red: Builder, emerald: Builder) -> Self {
        let folder = TempDir::new();
        Self {
            fire_red: folder.file("FireRed.srm", &fire_red.build()),
            emerald: folder.file("Emerald.srm", &emerald.build()),
            folder,
        }
    }

    fn standard() -> Self {
        Self::new(
            Builder::new(Version::FireRed)
                .party(&[Mon::named("CHARIZARD", 6), Mon::named("SNORLAX", 143)])
                .boxed(1, 1, &Mon::named("PIKACHU", 25))
                .boxed(1, 8, &Mon::named("EEVEE", 133)),
            Builder::new(Version::Emerald).boxed(1, 1, &Mon::named("MARILL", 183)),
        )
    }

    fn app(&self) -> App {
        App::new(self.folder.path())
    }
}

/// Aperta os botões e grava quando o aplicativo pede, como faz o `main.rs`. Também desenha
/// cada passo, para nenhuma tela quebrar sem alguém notar.
fn play(app: &mut App, buttons: &[Button]) {
    let mut canvas = Canvas::default();
    for &button in buttons {
        app.press(button);
        view::draw(app, &mut canvas);
        if app.has_pending_write() {
            app.write();
            view::draw(app, &mut canvas);
        }
    }
}

fn boxes(app: &App) -> &Boxes {
    match &app.screen {
        Screen::Boxes(boxes) => boxes,
        Screen::Picker(_) => panic!("esperava a tela das boxes"),
    }
}

fn nickname(path: &PathBuf, at: Location) -> Option<String> {
    match SaveFile::open(path).unwrap().save().slot(at) {
        Slot::Occupied(pokemon) => Some(pokemon.nickname()),
        _ => None,
    }
}

fn pc(box_number: u8, slot: u8) -> Location {
    Location::pc(box_number, slot).unwrap()
}

use Button::{A, B, Down, L1, Left, R1, Right, Up};

#[test]
fn moves_from_fire_red_to_emerald_with_backups() {
    let fixture = Fixture::standard();
    let originals = [&fixture.fire_red, &fixture.emerald].map(|path| fs::read(path).unwrap());
    let mut app = fixture.app();

    // Abre, pega o primeiro, solta na vaga sugerida e confirma.
    play(&mut app, &[A, A, A, A]);

    assert!(matches!(boxes(&app).dialog, Some(Dialog::Done(_))));
    assert_eq!(nickname(&fixture.fire_red, pc(1, 1)), None);
    assert_eq!(
        nickname(&fixture.emerald, pc(1, 2)).as_deref(),
        Some("PIKACHU")
    );
    assert_eq!(
        nickname(&fixture.emerald, pc(1, 1)).as_deref(),
        Some("MARILL")
    );
    for path in [&fixture.fire_red, &fixture.emerald] {
        assert_block_is_sound(&fs::read(path).unwrap(), BLOCK_B);
    }

    let backups: Vec<_> = fixture
        .folder
        .names()
        .into_iter()
        .filter(|name| name.ends_with(".bak"))
        .map(|name| fs::read(fixture.folder.path().join(name)).unwrap())
        .collect();
    assert_eq!(backups.len(), 2);
    for original in originals {
        assert!(
            backups.contains(&original),
            "o backup é igual ao save de antes"
        );
    }
}

#[test]
fn moves_from_emerald_to_fire_red_in_a_chosen_slot() {
    let fixture = Fixture::standard();
    let mut app = fixture.app();
    // Atravessa a grade até o outro jogo, pega o primeiro e desce uma linha antes de soltar.
    play(&mut app, &[A, Right, Right, Right, Right, Right, Right]);
    assert_eq!(boxes(&app).side, Side::Right);
    play(&mut app, &[A, Down, A, A]);
    // A primeira vaga era a 2; a linha de baixo é a 8, ocupada pela Eevee. O segundo A fecha
    // o aviso, e o Marill continua na mão.
    assert!(boxes(&app).dialog.is_none() && boxes(&app).carrying.is_some());
    assert_eq!(
        nickname(&fixture.emerald, pc(1, 1)).as_deref(),
        Some("MARILL")
    );

    play(&mut app, &[Right, A, A]);
    assert_eq!(nickname(&fixture.emerald, pc(1, 1)), None);
    assert_eq!(
        nickname(&fixture.fire_red, pc(1, 9)).as_deref(),
        Some("MARILL")
    );
}

#[test]
fn moves_from_the_party_to_another_box() {
    let fixture = Fixture::standard();
    let mut app = fixture.app();
    play(&mut app, &[A, L1, Down, A, R1, R1, A, A]);
    assert_eq!(
        nickname(&fixture.emerald, pc(3, 2)).as_deref(),
        Some("SNORLAX")
    );
    let fire_red = SaveFile::open(&fixture.fire_red).unwrap();
    assert_eq!(fire_red.save().party().len(), 1);
}

#[test]
fn moves_there_and_back_again() {
    let fixture = Fixture::standard();
    let before = [&fixture.fire_red, &fixture.emerald].map(|path| fs::read(path).unwrap());
    let mut app = fixture.app();
    play(&mut app, &[A, A, A, A, A]);
    // O cursor ficou em cima dele no Emerald: devolve para a mesma vaga.
    play(&mut app, &[A, A, A, A]);
    let after = [&fixture.fire_red, &fixture.emerald].map(|path| fs::read(path).unwrap());
    assert!(
        before == after,
        "ida e volta deixa os dois arquivos iguais aos originais"
    );
}

#[test]
fn nothing_is_written_before_the_confirmation() {
    let fixture = Fixture::standard();
    let before = fixture.folder.names();
    let mut app = fixture.app();
    play(&mut app, &[A, A, A, B, B, Up, Left, L1, R1, B]);
    assert!(matches!(app.screen, Screen::Picker(_)));
    assert_eq!(fixture.folder.names(), before);
    assert_eq!(
        nickname(&fixture.fire_red, pc(1, 1)).as_deref(),
        Some("PIKACHU")
    );
}

#[test]
fn refuses_to_empty_the_party_before_asking() {
    let fixture = Fixture::new(
        Builder::new(Version::FireRed),
        Builder::new(Version::Emerald),
    );
    let mut app = fixture.app();
    play(&mut app, &[A, L1, A, A]);
    let Some(Dialog::Problem { message, .. }) = &boxes(&app).dialog else {
        panic!("esperava um aviso");
    };
    assert!(
        message.contains("nenhum Pokémon capaz de lutar"),
        "{message}"
    );
}

#[test]
fn refuses_mail_as_soon_as_it_is_picked_up() {
    let fixture = Fixture::new(
        Builder::new(Version::FireRed).boxed(
            1,
            1,
            &Mon {
                item: 121,
                ..Mon::default()
            },
        ),
        Builder::new(Version::Emerald),
    );
    let mut app = fixture.app();
    play(&mut app, &[A, A]);
    assert!(matches!(boxes(&app).dialog, Some(Dialog::Problem { .. })));
    assert!(boxes(&app).carrying.is_none());
}

#[test]
fn stops_when_the_game_saved_in_the_meantime() {
    let fixture = Fixture::standard();
    let mut app = fixture.app();
    play(&mut app, &[A, A, A]);
    let newer = Builder::new(Version::Emerald)
        .boxed(2, 1, &Mon::named("ZUBAT", 41))
        .build();
    fs::write(&fixture.emerald, &newer).unwrap();
    play(&mut app, &[A]);

    let Some(Dialog::Problem { message, .. }) = &boxes(&app).dialog else {
        panic!("esperava um aviso");
    };
    assert!(message.contains("mudou depois de aberto"), "{message}");
    assert_eq!(fs::read(&fixture.emerald).unwrap(), newer);
    assert_eq!(
        nickname(&fixture.fire_red, pc(1, 1)).as_deref(),
        Some("PIKACHU")
    );

    // Os saves foram reabertos, então uma segunda tentativa parte do save novo e dá certo.
    play(&mut app, &[A, B, A, A, A, A]);
    assert_eq!(nickname(&fixture.fire_red, pc(1, 1)), None);
    assert_eq!(
        nickname(&fixture.emerald, pc(1, 1)).as_deref(),
        Some("PIKACHU")
    );
    assert_eq!(
        nickname(&fixture.emerald, pc(2, 1)).as_deref(),
        Some("ZUBAT")
    );
}

#[test]
fn a_full_destination_is_reported() {
    let mut emerald = Builder::new(Version::Emerald);
    for box_number in 1..=14 {
        for slot in 1..=30 {
            emerald = emerald.boxed(box_number, slot, &Mon::default());
        }
    }
    let fixture = Fixture::new(
        Builder::new(Version::FireRed).boxed(1, 1, &Mon::default()),
        emerald,
    );
    let mut app = fixture.app();
    play(&mut app, &[A, A]);
    assert!(matches!(boxes(&app).dialog, Some(Dialog::Problem { .. })));
}

#[test]
fn the_picker_finds_only_real_saves() {
    let folder = TempDir::new();
    let gba = folder.path().join("gba");
    fs::create_dir(&gba).unwrap();
    let fire_red = Builder::new(Version::FireRed).build();
    fs::write(gba.join("B.srm"), &fire_red).unwrap();
    fs::write(gba.join("a.SAV"), &fire_red).unwrap();
    // Um backup, um arquivo escondido do Mac, um save de outro jogo e um arquivo pequeno.
    fs::write(gba.join("B.srm.1-0.bak"), &fire_red).unwrap();
    fs::write(gba.join("._B.srm"), &fire_red).unwrap();
    fs::write(gba.join("Outro.srm"), vec![0; 128 * 1024]).unwrap();
    fs::write(gba.join("Pequeno.srm"), [0; 512]).unwrap();

    let mut app = App::new(folder.path());
    let Screen::Picker(picker) = &app.screen else {
        panic!("esperava a escolha dos saves");
    };
    let names: Vec<_> = picker.saves[0].iter().map(|save| save.name()).collect();
    assert_eq!(names, ["a", "B"]);
    assert!(picker.saves[1].is_empty());

    // Sem Emerald não abre, e diz o que falta.
    play(&mut app, &[A]);
    assert!(matches!(&app.screen, Screen::Picker(picker) if picker.notice.is_some()));
    play(&mut app, &[B]);
    assert!(!app.is_running);
}

#[test]
fn an_automatic_save_state_is_noticed() {
    let fixture = Fixture::standard();
    fixture.folder.file("Emerald.state.auto", b"");
    let mut app = fixture.app();
    play(&mut app, &[A]);
    assert!(!boxes(&app).panel(Side::Left).has_auto_state);
    assert!(boxes(&app).panel(Side::Right).has_auto_state);
}

#[test]
fn an_empty_folder_shows_a_message_instead_of_failing() {
    let mut app = App::new("/pasta/que/nao/existe");
    play(&mut app, &[Down, Right, A, Up]);
    assert!(app.is_running);
}
