//! Lire une photo pour la montrer à l'écran, en petit (vignette) ou en grand.
//!
//! Décoder une photo prend du temps : ces fonctions sont appelées depuis un fil
//! séparé, jamais depuis le fil de l'interface.
//! La photo est tournée dans le bon sens (orientation enregistrée par le téléphone).
//! Pour une vidéo, on montre une image tirée de la vidéo ([`image_d_une_video`]).

use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Cursor, Read, Seek};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, RgbImage};

/// Côté des vignettes carrées de « Mes photos » et du choix, en pixels.
/// Elles sont gardées en mémoire pour toutes les photos : rester petit (≈ 90 Ko chacune).
pub const COTE_VIGNETTE: u32 = 176;
/// Octets lus au début d'une photo du téléphone pour y trouver sa petite image (EXIF).
/// Bien plus rapide par le câble que de lire toute la photo (souvent 3 à 8 Mo).
pub const DEBUT_A_LIRE: usize = 96 * 1024;
/// Taille d'une photo montrée en grand.
pub const COTE_GRANDE: u32 = 1800;
/// Temps laissé à un programme pour tirer une image d'une vidéo (elle peut être sur le
/// téléphone, lue par le câble).
const ATTENTE_IMAGE_DE_VIDEO: Duration = Duration::from_secs(20);

/// Comment réduire une photo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// Toute la photo, dans un carré de ce côté (pour la voir en grand).
    Entiere(u32),
    /// Le centre de la photo, en carré de ce côté (vignettes des grilles).
    Carree(u32),
}

/// La photo n'a pas pu être lue.
#[derive(Debug)]
pub struct ErreurImage {
    /// Détail technique, pour le journal seulement.
    pub detail: String,
}

impl ErreurImage {
    pub fn message_pour_utilisateur(&self) -> String {
        "Je n'arrive pas à montrer cette photo.".into()
    }
}

impl From<image::ImageError> for ErreurImage {
    fn from(erreur: image::ImageError) -> Self {
        Self {
            detail: erreur.to_string(),
        }
    }
}

impl From<std::io::Error> for ErreurImage {
    fn from(erreur: std::io::Error) -> Self {
        Self {
            detail: erreur.to_string(),
        }
    }
}

/// Lit la photo `chemin`, réduite selon `format`.
pub fn depuis_fichier(chemin: &Path, format: Format) -> Result<RgbImage, ErreurImage> {
    decoder(BufReader::new(File::open(chemin)?), format)
}

/// Lit une photo déjà en mémoire (par exemple lue sur le téléphone).
pub fn depuis_octets(octets: &[u8], format: Format) -> Result<RgbImage, ErreurImage> {
    decoder(Cursor::new(octets), format)
}

/// Vignette d'une photo de l'ordinateur : sa petite image EXIF si elle en a une
/// (on ne lit alors que le début du fichier), sinon toute la photo.
pub fn vignette_de_fichier(chemin: &Path, cote: u32) -> Result<RgbImage, ErreurImage> {
    let mut debut = Vec::with_capacity(DEBUT_A_LIRE);
    File::open(chemin)?
        .take(DEBUT_A_LIRE as u64)
        .read_to_end(&mut debut)?;
    match depuis_petite_image_exif(&debut, Format::Carree(cote)) {
        Some(vignette) => Ok(vignette),
        None => depuis_fichier(chemin, Format::Carree(cote)),
    }
}

/// Une image tirée du début d'une vidéo, réduite selon `format`.
///
/// On demande l'aide d'un programme du bureau, le premier qui est là :
/// `ffmpegthumbnailer` (vignettes des vidéos dans le gestionnaire de fichiers de Linux
/// Mint), `totem-video-thumbnailer` (fourni avec le lecteur « Vidéos » d'Ubuntu et de GNOME),
/// puis `ffmpeg`. Sans eux, une erreur : l'écran montre alors un dessin à la place.
/// `chemin` peut être sur le téléphone (dossier gvfs) : seul le début de la vidéo est lu.
pub fn image_d_une_video(chemin: &Path, format: Format) -> Result<RgbImage, ErreurImage> {
    let cote = match format {
        Format::Entiere(cote) | Format::Carree(cote) => cote,
    };
    // Assez grande pour être recadrée en carré sans perdre de détails.
    let taille = cote.max(512).to_string();
    let sortie = fichier_temporaire("png");
    let (entree, image_tiree) = (chemin.as_os_str(), sortie.as_os_str());
    let ffmpegthumbnailer: Vec<OsString> = vec![
        "-i".into(),
        entree.into(),
        "-o".into(),
        image_tiree.into(),
        "-s".into(),
        taille.as_str().into(),
        "-c".into(),
        "png".into(),
    ];
    let totem: Vec<OsString> = vec![
        "-s".into(),
        taille.as_str().into(),
        entree.into(),
        image_tiree.into(),
    ];
    let ffmpeg: Vec<OsString> = vec![
        "-v".into(),
        "error".into(),
        "-y".into(),
        "-i".into(),
        entree.into(),
        "-frames:v".into(),
        "1".into(),
        "-vf".into(),
        format!("scale={taille}:-2").into(),
        image_tiree.into(),
    ];

    let reussi = [
        ("ffmpegthumbnailer", ffmpegthumbnailer),
        ("totem-video-thumbnailer", totem),
        ("ffmpeg", ffmpeg),
    ]
    .into_iter()
    .any(|(programme, arguments)| {
        lancer_et_attendre(programme, &arguments, ATTENTE_IMAGE_DE_VIDEO) && sortie.is_file()
    });
    let image = if reussi {
        depuis_fichier(&sortie, format)
    } else {
        Err(ErreurImage {
            detail: "aucun programme (ffmpegthumbnailer, totem-video-thumbnailer, ffmpeg) \
                     n'a pu tirer une image de la vidéo"
                .into(),
        })
    };
    let _ = fs::remove_file(&sortie);
    image
}

/// Lance `programme` et attend qu'il ait fini, au plus `delai` (sinon il est arrêté).
/// Vrai s'il a réussi.
fn lancer_et_attendre(programme: &str, arguments: &[OsString], delai: Duration) -> bool {
    let Ok(mut processus) = Command::new(programme)
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return false; // Programme absent.
    };
    let debut = Instant::now();
    loop {
        match processus.try_wait() {
            Ok(Some(statut)) => return statut.success(),
            Ok(None) if debut.elapsed() < delai => thread::sleep(Duration::from_millis(50)),
            _ => {
                let _ = processus.kill();
                let _ = processus.wait();
                return false;
            }
        }
    }
}

/// Un nom de fichier temporaire qui n'est utilisé qu'une fois.
fn fichier_temporaire(extension: &str) -> PathBuf {
    static COMPTEUR: AtomicU64 = AtomicU64::new(0);
    let numero = COMPTEUR.fetch_add(1, Ordering::SeqCst);
    std::env::temp_dir().join(format!(
        "boite-a-photos-{}-{numero}.{extension}",
        std::process::id()
    ))
}

/// La petite image (environ 160 × 120) que l'appareil photo enregistre au début de
/// chaque photo JPEG (données EXIF), tournée dans le bon sens.
/// `debut` : les premiers octets de la photo (voir [`DEBUT_A_LIRE`]).
/// `None` si la photo n'en a pas (captures d'écran PNG, certains téléphones).
pub fn depuis_petite_image_exif(debut: &[u8], format: Format) -> Option<RgbImage> {
    let (miniature, orientation) = petite_image_exif(debut)?;
    let photo = image::load_from_memory_with_format(miniature, ImageFormat::Jpeg).ok()?;
    let mut photo = reduire(photo, format);
    if let Some(orientation) = orientation.and_then(Orientation::from_exif) {
        photo.apply_orientation(orientation);
    }
    Some(photo.to_rgb8())
}

/// Réduit (jamais n'agrandit) la photo selon `format`.
fn reduire(photo: DynamicImage, format: Format) -> DynamicImage {
    match format {
        Format::Entiere(cote) if photo.width() > cote || photo.height() > cote => {
            photo.thumbnail(cote, cote)
        }
        Format::Entiere(_) => photo,
        Format::Carree(cote) => {
            let cote_carre = photo.width().min(photo.height());
            let carre = photo.crop_imm(
                (photo.width() - cote_carre) / 2,
                (photo.height() - cote_carre) / 2,
                cote_carre,
                cote_carre,
            );
            if cote_carre > cote {
                carre.thumbnail_exact(cote, cote)
            } else {
                carre
            }
        }
    }
}

/// Cherche le bloc EXIF (APP1) dans les en-têtes d'un JPEG.
fn petite_image_exif(jpeg: &[u8]) -> Option<(&[u8], Option<u8>)> {
    if jpeg.get(..2)? != [0xFF, 0xD8] {
        return None;
    }
    let mut position = 2;
    loop {
        if *jpeg.get(position)? != 0xFF {
            return None;
        }
        let marqueur = *jpeg.get(position + 1)?;
        // Début des données de l'image : il n'y avait pas d'EXIF.
        if marqueur == 0xDA || marqueur == 0xD9 {
            return None;
        }
        let longueur = usize::from(u16::from_be_bytes([
            *jpeg.get(position + 2)?,
            *jpeg.get(position + 3)?,
        ]));
        let donnees = jpeg.get(position + 4..position + 2 + longueur)?;
        if marqueur == 0xE1 && donnees.starts_with(b"Exif\0\0") {
            return lire_tiff(&donnees[6..]);
        }
        position += 2 + longueur;
    }
}

/// Lit, dans les données EXIF (format TIFF), l'orientation (IFD0, étiquette 0x0112)
/// et l'emplacement de la petite image (IFD1, étiquettes 0x0201 et 0x0202).
fn lire_tiff(tiff: &[u8]) -> Option<(&[u8], Option<u8>)> {
    let gros_boutiste = match tiff.get(..2)? {
        b"MM" => true,
        b"II" => false,
        _ => return None,
    };
    let lire_u16 = |position: usize| -> Option<u16> {
        let o = tiff.get(position..position + 2)?;
        Some(if gros_boutiste {
            u16::from_be_bytes([o[0], o[1]])
        } else {
            u16::from_le_bytes([o[0], o[1]])
        })
    };
    let lire_u32 = |position: usize| -> Option<usize> {
        let o = tiff.get(position..position + 4)?;
        let valeur = if gros_boutiste {
            u32::from_be_bytes([o[0], o[1], o[2], o[3]])
        } else {
            u32::from_le_bytes([o[0], o[1], o[2], o[3]])
        };
        usize::try_from(valeur).ok()
    };
    // Une IFD : un nombre d'entrées de 12 octets, puis la position de l'IFD suivante.
    let entrees = |ifd: usize| -> Option<(Vec<(u16, usize)>, usize)> {
        let nombre = usize::from(lire_u16(ifd)?);
        let mut liste = Vec::with_capacity(nombre);
        for i in 0..nombre {
            let entree = ifd + 2 + i * 12;
            let etiquette = lire_u16(entree)?;
            let genre = lire_u16(entree + 2)?;
            // Type 3 (SHORT) : valeur sur 2 octets ; sinon (LONG) sur 4.
            let valeur = if genre == 3 {
                usize::from(lire_u16(entree + 8)?)
            } else {
                lire_u32(entree + 8)?
            };
            liste.push((etiquette, valeur));
        }
        Some((liste, lire_u32(ifd + 2 + nombre * 12)?))
    };
    let valeur = |liste: &[(u16, usize)], etiquette: u16| {
        liste.iter().find(|(e, _)| *e == etiquette).map(|(_, v)| *v)
    };

    let (ifd0, suivante) = entrees(lire_u32(4)?)?;
    let orientation = valeur(&ifd0, 0x0112).and_then(|o| u8::try_from(o).ok());
    if suivante == 0 {
        return None;
    }
    let (ifd1, _) = entrees(suivante)?;
    let debut = valeur(&ifd1, 0x0201)?;
    let longueur = valeur(&ifd1, 0x0202)?;
    Some((tiff.get(debut..debut.checked_add(longueur)?)?, orientation))
}

fn decoder(lecteur: impl BufRead + Seek, format: Format) -> Result<RgbImage, ErreurImage> {
    let mut decodeur = ImageReader::new(lecteur)
        .with_guessed_format()?
        .into_decoder()?;
    let orientation = decodeur.orientation()?;
    let mut photo = reduire(DynamicImage::from_decoder(decodeur)?, format);
    photo.apply_orientation(orientation);
    Ok(photo.to_rgb8())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageFormat, Rgb, RgbImage};

    fn photo_png(largeur: u32, hauteur: u32) -> Vec<u8> {
        let mut octets = Vec::new();
        RgbImage::from_pixel(largeur, hauteur, Rgb([200, 100, 50]))
            .write_to(&mut Cursor::new(&mut octets), ImageFormat::Png)
            .unwrap();
        octets
    }

    #[test]
    fn grande_photo_reduite_en_gardant_la_forme() {
        let vignette = depuis_octets(&photo_png(800, 400), Format::Entiere(200)).unwrap();
        assert_eq!((vignette.width(), vignette.height()), (200, 100));
        let carree = depuis_octets(&photo_png(800, 400), Format::Carree(100)).unwrap();
        assert_eq!((carree.width(), carree.height()), (100, 100));
    }

    #[test]
    fn petite_photo_pas_agrandie() {
        let vignette = depuis_octets(&photo_png(50, 30), Format::Entiere(200)).unwrap();
        assert_eq!((vignette.width(), vignette.height()), (50, 30));
    }

    /// Un JPEG minimal avec, dans son EXIF, une petite image 40 × 20 et l'orientation
    /// 6 (« tourner d'un quart de tour »).
    fn jpeg_avec_petite_image() -> Vec<u8> {
        let mut miniature = Vec::new();
        RgbImage::from_pixel(40, 20, Rgb([10, 200, 10]))
            .write_to(&mut Cursor::new(&mut miniature), ImageFormat::Jpeg)
            .unwrap();
        let mut tiff = Vec::new();
        tiff.extend(b"II");
        tiff.extend(42u16.to_le_bytes());
        tiff.extend(8u32.to_le_bytes());
        // IFD0 (position 8) : orientation = 6 ; IFD suivante en 26.
        tiff.extend(1u16.to_le_bytes());
        tiff.extend([0x12, 0x01, 3, 0]);
        tiff.extend(1u32.to_le_bytes());
        tiff.extend([6, 0, 0, 0]);
        tiff.extend(26u32.to_le_bytes());
        // IFD1 (position 26) : petite image en 56.
        tiff.extend(2u16.to_le_bytes());
        tiff.extend([0x01, 0x02, 4, 0]);
        tiff.extend(1u32.to_le_bytes());
        tiff.extend(56u32.to_le_bytes());
        tiff.extend([0x02, 0x02, 4, 0]);
        tiff.extend(1u32.to_le_bytes());
        tiff.extend((miniature.len() as u32).to_le_bytes());
        tiff.extend(0u32.to_le_bytes());
        assert_eq!(tiff.len(), 56);
        tiff.extend(&miniature);

        let mut jpeg = vec![0xFF, 0xD8, 0xFF, 0xE1];
        jpeg.extend(((2 + 6 + tiff.len()) as u16).to_be_bytes());
        jpeg.extend(b"Exif\0\0");
        jpeg.extend(&tiff);
        jpeg.extend([0xFF, 0xDA, 0, 2]); // la suite (la grande image) n'est pas lue
        jpeg
    }

    #[test]
    fn petite_image_exif_tournee() {
        let jpeg = jpeg_avec_petite_image();
        let petite = depuis_petite_image_exif(&jpeg, Format::Entiere(500)).unwrap();
        assert_eq!((petite.width(), petite.height()), (20, 40));
        let carree = depuis_petite_image_exif(&jpeg, Format::Carree(500)).unwrap();
        assert_eq!((carree.width(), carree.height()), (20, 20));
    }

    #[test]
    fn pas_de_petite_image() {
        let format = Format::Carree(100);
        assert!(depuis_petite_image_exif(&photo_png(10, 10), format).is_none());
        assert!(depuis_petite_image_exif(&[0xFF, 0xD8, 0xFF, 0xDA], format).is_none());
        // Début coupé au milieu de l'EXIF : pas de plantage.
        let jpeg = jpeg_avec_petite_image();
        assert!(depuis_petite_image_exif(&jpeg[..40], format).is_none());
    }

    #[test]
    fn fichier_abime_donne_une_erreur_claire() {
        let erreur = depuis_octets(b"pas une photo", Format::Entiere(200)).unwrap_err();
        assert!(!erreur.message_pour_utilisateur().is_empty());
    }
}
