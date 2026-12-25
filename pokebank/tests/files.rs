//! Gravar no disco, com backup.

mod common;

use std::fs;

use common::{Builder, Mon, TempDir, Version};
use pokebank::{Error, Location, PcSlot, SaveFile, Slot, commit_transfer, move_pokemon};

fn first() -> PcSlot {
    PcSlot::new(1, 1).unwrap()
}

fn saves(folder: &TempDir) -> (SaveFile, SaveFile) {
    let fire_red = Builder::new(Version::FireRed).boxed(1, 1, &Mon::default());
    let source = folder.file("FireRed.srm", &fire_red.build());
    let destination = folder.file("Emerald.srm", &Builder::new(Version::Emerald).build());
    (
        SaveFile::open(source).unwrap(),
        SaveFile::open(destination).unwrap(),
    )
}

fn move_first(source: &mut SaveFile, destination: &mut SaveFile) {
    let at = first();
    move_pokemon(
        source.save_mut(),
        Location::Pc(at),
        destination.save_mut(),
        at,
    )
    .unwrap();
}

#[test]
fn a_transfer_writes_both_files_and_keeps_backups() {
    let folder = TempDir::new();
    let (mut source, mut destination) = saves(&folder);
    let before = (
        fs::read(source.path()).unwrap(),
        fs::read(destination.path()).unwrap(),
    );
    move_first(&mut source, &mut destination);

    // Até o commit, nada mudou no disco.
    assert!(before.0 == fs::read(source.path()).unwrap());
    assert_eq!(folder.names(), ["Emerald.srm", "FireRed.srm"]);

    let backups = commit_transfer(&mut source, &mut destination).unwrap();
    assert!(before.0 == fs::read(&backups.source).unwrap());
    assert!(before.1 == fs::read(&backups.destination).unwrap());
    assert_eq!(folder.names().len(), 4, "sobrou um arquivo temporário");

    let at = Location::Pc(first());
    let source = SaveFile::open(source.path()).unwrap();
    let destination = SaveFile::open(destination.path()).unwrap();
    assert_eq!(source.save().slot(at), Slot::Empty);
    assert!(matches!(destination.save().slot(at), Slot::Occupied(_)));
}

#[test]
fn a_backup_never_replaces_another() {
    let folder = TempDir::new();
    let (mut source, _) = saves(&folder);
    let backups: Vec<_> = (0..3).map(|_| source.commit().unwrap()).collect();
    assert!(backups.iter().all(|backup| backup.exists()));
    assert!(backups[0] != backups[1] && backups[1] != backups[2] && backups[0] != backups[2]);
}

#[test]
fn refuses_when_the_file_changed_after_opening() {
    let folder = TempDir::new();
    let (mut source, mut destination) = saves(&folder);
    move_first(&mut source, &mut destination);

    // O emulador gravou no destino enquanto isso.
    let newer = Builder::new(Version::Emerald)
        .boxed(2, 2, &Mon::default())
        .build();
    fs::write(destination.path(), &newer).unwrap();
    let source_before = fs::read(source.path()).unwrap();

    let error = commit_transfer(&mut source, &mut destination).unwrap_err();
    assert!(matches!(error, Error::ChangedOnDisk(path) if path == destination.path()));
    assert!(newer == fs::read(destination.path()).unwrap());
    assert!(source_before == fs::read(source.path()).unwrap());
    assert!(!folder.names().iter().any(|name| name.ends_with("-tmp")));
}

#[test]
fn refuses_the_same_file_twice() {
    let folder = TempDir::new();
    let (mut source, _) = saves(&folder);
    // Outro jeito de escrever o mesmo caminho.
    let mut again = SaveFile::open(folder.path().join(".").join("FireRed.srm")).unwrap();
    assert!(matches!(
        commit_transfer(&mut source, &mut again),
        Err(Error::SameFile)
    ));
}

#[test]
fn a_failure_while_preparing_changes_neither_file() {
    let folder = TempDir::new();
    let (mut source, mut destination) = saves(&folder);
    move_first(&mut source, &mut destination);

    // Um temporário com o mesmo nome que é uma pasta impede a preparação da origem: nada muda.
    let blocker = folder.path().join("FireRed.srm.pokebank-tmp");
    fs::create_dir(&blocker).unwrap();
    let before = fs::read(destination.path()).unwrap();
    let error = commit_transfer(&mut source, &mut destination).unwrap_err();
    assert!(matches!(error, Error::Io { path, .. } if path == blocker));
    assert!(before == fs::read(destination.path()).unwrap());
}

#[test]
fn a_missing_file_is_named_in_the_error() {
    let error = SaveFile::open("nao-existe.srm").unwrap_err();
    assert!(error.to_string().starts_with("nao-existe.srm: "));
}
