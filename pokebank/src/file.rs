//! A única parte que mexe no disco, e ela nunca grava sem fazer backup antes.

use std::{
    ffi::OsString,
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use crate::{Error, Save};

/// Um arquivo de save aberto. As mudanças ficam na memória até [`SaveFile::commit`] ou
/// [`commit_transfer`].
#[derive(Debug)]
pub struct SaveFile {
    path: PathBuf,
    /// O conteúdo lido na abertura, para perceber se alguém mexeu no arquivo depois.
    original: Vec<u8>,
    save: Save,
}

impl SaveFile {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, Error> {
        // O caminho real, sem atalhos: é o arquivo de verdade que será trocado.
        let path = fs::canonicalize(path.as_ref()).map_err(io_error(path.as_ref()))?;
        let original = read(&path)?;
        let save = Save::from_bytes(original.clone())?;
        Ok(Self {
            path,
            original,
            save,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn save(&self) -> &Save {
        &self.save
    }

    pub fn save_mut(&mut self) -> &mut Save {
        &mut self.save
    }

    /// Faz o backup, grava e devolve o caminho do backup.
    pub fn commit(&mut self) -> Result<PathBuf, Error> {
        let staged = self.stage()?;
        staged.publish().map_err(io_error(&self.path))?;
        self.original = self.save.as_bytes().to_vec();
        Ok(staged.backup.clone())
    }

    /// Prepara tudo ao lado do save, sem tocar nele: o backup e o arquivo novo.
    fn stage(&self) -> Result<Staged, Error> {
        if read(&self.path)? != self.original {
            return Err(Error::ChangedOnDisk(self.path.clone()));
        }

        let backup = self.write_backup()?;
        let staged = Staged {
            temporary: with_suffix(&self.path, ".pokebank-tmp"),
            target: self.path.clone(),
            backup,
        };
        let file = File::create(&staged.temporary).map_err(io_error(&staged.temporary))?;
        write_and_verify(file, &staged.temporary, self.save.as_bytes())?;
        // Mantém as permissões do save. Cartões em FAT não têm isso, então não é um erro.
        if let Ok(metadata) = fs::metadata(&self.path) {
            let _ = fs::set_permissions(&staged.temporary, metadata.permissions());
        }
        Ok(staged)
    }

    fn write_backup(&self) -> Result<PathBuf, Error> {
        let seconds = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_secs());

        // `create_new` falha se o arquivo já existe, então um backup nunca apaga outro.
        let mut attempt = 0;
        loop {
            let path = with_suffix(&self.path, &format!(".{seconds}-{attempt}.bak"));
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(file) => {
                    write_and_verify(file, &path, &self.original)?;
                    return Ok(path);
                }
                Err(cause) if cause.kind() == io::ErrorKind::AlreadyExists => attempt += 1,
                Err(cause) => return Err(Error::Io { path, cause }),
            }
        }
    }
}

/// Onde ficaram os backups de uma transferência.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Backups {
    pub source: PathBuf,
    pub destination: PathBuf,
}

/// Grava os dois saves de uma transferência.
///
/// O destino vai primeiro. Se a energia acabar no meio, o Pokémon fica nos dois saves, o que
/// dá para consertar com o backup, em vez de sumir dos dois.
pub fn commit_transfer(
    source: &mut SaveFile,
    destination: &mut SaveFile,
) -> Result<Backups, Error> {
    if source.path == destination.path {
        return Err(Error::SameFile);
    }

    // Backup e arquivo novo dos dois lados antes de trocar qualquer um.
    let staged_source = source.stage()?;
    let staged_destination = destination.stage()?;
    let backups = Backups {
        source: staged_source.backup.clone(),
        destination: staged_destination.backup.clone(),
    };

    staged_destination
        .publish()
        .map_err(io_error(&destination.path))?;
    destination.original = destination.save.as_bytes().to_vec();

    staged_source
        .publish()
        .map_err(|cause| Error::SourceNotWritten {
            source_backup: backups.source.clone(),
            destination_backup: backups.destination.clone(),
            cause,
        })?;
    source.original = source.save.as_bytes().to_vec();

    Ok(backups)
}

/// Um arquivo novo, pronto para tomar o lugar do save.
struct Staged {
    temporary: PathBuf,
    target: PathBuf,
    backup: PathBuf,
}

impl Staged {
    /// Renomear troca o arquivo de uma vez: nunca sobra um save gravado pela metade.
    fn publish(&self) -> io::Result<()> {
        fs::rename(&self.temporary, &self.target)?;
        // Pede ao sistema que registre a troca agora. Nem todo sistema de arquivos aceita,
        // e a troca já aconteceu, então uma falha aqui não é um erro.
        if let Some(folder) = self.target.parent() {
            let _ = File::open(folder).and_then(|folder| folder.sync_all());
        }
        Ok(())
    }
}

/// `Drop` é o `Dispose` do C#, mas Rust chama sozinho quando a variável sai de cena. Se algo
/// falhou antes do `publish`, o temporário some aqui; depois dele, já não existe.
impl Drop for Staged {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.temporary);
    }
}

fn write_and_verify(mut file: File, path: &Path, bytes: &[u8]) -> Result<(), Error> {
    file.write_all(bytes)
        .and_then(|()| file.sync_all())
        .map_err(io_error(path))?;
    drop(file);
    if read(path)? == bytes {
        Ok(())
    } else {
        Err(Error::VerificationFailed(path.to_owned()))
    }
}

fn read(path: &Path) -> Result<Vec<u8>, Error> {
    fs::read(path).map_err(io_error(path))
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = OsString::from(path);
    name.push(suffix);
    name.into()
}

/// Junta o caminho ao erro do sistema, que sozinho não diz qual foi o arquivo.
fn io_error(path: &Path) -> impl FnOnce(io::Error) -> Error + use<> {
    let path = path.to_owned();
    move |cause| Error::Io { path, cause }
}
