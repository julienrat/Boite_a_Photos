//! Copie des photos (et des vidéos) du téléphone vers l'ordinateur.
//!
//! Garanties (à ne jamais casser) :
//! - on ne **modifie ni ne supprime** rien sur le téléphone ici ;
//! - une photo est écrite dans un fichier temporaire, par morceaux (une vidéo de
//!   plusieurs Go n'est jamais entière en mémoire), vérifiée (taille), puis renommée :
//!   il n'existe jamais de photo « à moitié copiée » avec son vrai nom ;
//! - relancer la copie ne crée pas de doublons ;
//! - deux photos différentes portant le même nom ne s'écrasent pas.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use crate::empreinte::empreinte_du_fichier;
use crate::rangement::dossier_du_mois;
use crate::telephone::{ErreurDeFlux, ErreurTelephone, PhotoDuTelephone, Telephone};

/// Un raté passager du câble au milieu d'une grosse vidéo : la photo est recommencée
/// depuis le début, jusqu'à ce nombre d'essais.
const ESSAIS_DE_COPIE: u32 = 3;
const PAUSE_ENTRE_ESSAIS: Duration = Duration::from_millis(500);

/// Résultat d'une copie réussie.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct BilanCopie {
    /// Photos nouvellement copiées.
    pub copiees: usize,
    /// Photos qui étaient déjà sur l'ordinateur.
    pub deja_presentes: usize,
    /// `(année, mois)` de la photo copiée la plus récente : sert à montrer
    /// où retrouver les photos. `None` si rien n'a été copié.
    pub mois_le_plus_recent: Option<(i32, u32)>,
}

impl BilanCopie {
    /// Message de fin, affiché sous « C'est fait ! ».
    pub fn message_pour_utilisateur(&self) -> String {
        match self.copiees {
            0 => "Toutes vos photos étaient déjà sur l'ordinateur. Elles sont à l'abri.".into(),
            1 => "La nouvelle photo est maintenant à l'abri sur l'ordinateur.".into(),
            n => format!("Les {n} nouvelles photos sont maintenant à l'abri sur l'ordinateur."),
        }
    }
}

/// Ce qui peut empêcher la copie.
#[derive(Debug)]
pub enum ErreurCopie {
    Telephone(ErreurTelephone),
    Disque(io::Error),
    /// La photo copiée n'a pas la bonne taille.
    Verification {
        photo: String,
    },
}

impl ErreurCopie {
    /// Message clair, sans jargon, qui dit quoi faire.
    pub fn message_pour_utilisateur(&self) -> String {
        match self {
            Self::Telephone(erreur) => erreur.message_pour_utilisateur(),
            Self::Disque(erreur) if erreur.kind() == io::ErrorKind::StorageFull => {
                "L'ordinateur n'a plus de place pour ranger les photos. \
                 Demandez de l'aide à un proche."
                    .into()
            }
            Self::Disque(_) => "Je n'arrive pas à ranger les photos sur l'ordinateur. \
                 Les photos sont toujours sur le téléphone. Demandez de l'aide à un proche."
                .into(),
            Self::Verification { photo } => format!(
                "La photo « {photo} » n'a pas été copiée correctement. \
                 Elle est toujours sur le téléphone. Appuyez de nouveau sur « Copier »."
            ),
        }
    }
}

impl From<io::Error> for ErreurCopie {
    fn from(erreur: io::Error) -> Self {
        Self::Disque(erreur)
    }
}

impl From<ErreurTelephone> for ErreurCopie {
    fn from(erreur: ErreurTelephone) -> Self {
        Self::Telephone(erreur)
    }
}

impl From<ErreurDeFlux> for ErreurCopie {
    fn from(erreur: ErreurDeFlux) -> Self {
        match erreur {
            ErreurDeFlux::Telephone(erreur) => Self::Telephone(erreur),
            ErreurDeFlux::Destination(erreur) => Self::Disque(erreur),
        }
    }
}

/// Copie `photos` depuis `telephone` vers `racine/année/mois`.
///
/// `progression(fait, total)` est appelé après chaque photo.
pub fn copier_photos(
    telephone: &dyn Telephone,
    photos: &[PhotoDuTelephone],
    racine: &Path,
    mut progression: impl FnMut(usize, usize),
) -> Result<BilanCopie, ErreurCopie> {
    let total = photos.len();
    let mut bilan = BilanCopie::default();

    for (index, photo) in photos.iter().enumerate() {
        let dossier = dossier_du_mois(racine, photo.annee, photo.mois);
        match emplacement(&dossier, photo) {
            Emplacement::DejaPresente(_) => bilan.deja_presentes += 1,
            Emplacement::Libre(cible) => {
                fs::create_dir_all(&dossier)?;
                copier_puis_verifier(telephone, photo, &cible)?;
                bilan.copiees += 1;
                let mois = (photo.annee, photo.mois);
                if bilan.mois_le_plus_recent.is_none_or(|record| mois > record) {
                    bilan.mois_le_plus_recent = Some(mois);
                }
            }
        }
        progression(index + 1, total);
    }
    Ok(bilan)
}

/// Vrai si cette photo du téléphone est déjà à l'abri dans `racine`.
pub fn est_deja_copiee(racine: &Path, photo: &PhotoDuTelephone) -> bool {
    copie_sur_ordinateur(racine, photo).is_some()
}

/// Où est la copie de cette photo du téléphone sur l'ordinateur, s'il y en a une.
pub fn copie_sur_ordinateur(racine: &Path, photo: &PhotoDuTelephone) -> Option<PathBuf> {
    let dossier = dossier_du_mois(racine, photo.annee, photo.mois);
    match emplacement(&dossier, photo) {
        Emplacement::DejaPresente(chemin) => Some(chemin),
        Emplacement::Libre(_) => None,
    }
}

/// Les photos du téléphone qui ne sont pas encore sur l'ordinateur.
pub fn nouvelles_photos(racine: &Path, photos: &[PhotoDuTelephone]) -> Vec<PhotoDuTelephone> {
    photos
        .iter()
        .filter(|photo| !est_deja_copiee(racine, photo))
        .cloned()
        .collect()
}

enum Emplacement {
    DejaPresente(PathBuf),
    Libre(PathBuf),
}

/// Cherche `nom.jpg`, puis `nom (2).jpg`, `nom (3).jpg`…
/// Si l'un d'eux a déjà la même taille, la photo est considérée comme déjà copiée.
// TODO: comparer une empreinte (hash) en plus de la taille.
fn emplacement(dossier: &Path, photo: &PhotoDuTelephone) -> Emplacement {
    for numero in 1.. {
        let candidat = dossier.join(nom_numerote(&photo.nom, numero));
        match fs::metadata(&candidat) {
            Err(_) => return Emplacement::Libre(candidat),
            Ok(meta) if meta.len() == photo.taille_octets => {
                return Emplacement::DejaPresente(candidat);
            }
            Ok(_) => continue,
        }
    }
    unreachable!("la boucle se termine toujours")
}

/// Où ranger le fichier `source` sous le nom `nom` dans `dossier`, sans jamais écraser :
/// `nom`, puis `nom (2)`, `nom (3)`… `None` si une photo identique y est déjà.
pub(crate) fn rendre_disponible(
    dossier: &Path,
    nom: &str,
    source: &Path,
) -> io::Result<Option<PathBuf>> {
    let taille = fs::metadata(source)?.len();
    for numero in 1.. {
        let candidat = dossier.join(nom_numerote(nom, numero));
        match fs::metadata(&candidat) {
            Err(_) => return Ok(Some(candidat)),
            Ok(meta)
                if meta.len() == taille
                    && empreinte_du_fichier(&candidat)? == empreinte_du_fichier(source)? =>
            {
                return Ok(None);
            }
            Ok(_) => continue,
        }
    }
    unreachable!("la boucle se termine toujours")
}

/// `IMG.jpg` → `IMG (2).jpg` pour `numero = 2` ; inchangé pour `numero = 1`.
pub(crate) fn nom_numerote(nom: &str, numero: u32) -> String {
    if numero <= 1 {
        return nom.to_owned();
    }
    match nom.rsplit_once('.') {
        Some((base, extension)) if !base.is_empty() => format!("{base} ({numero}).{extension}"),
        _ => format!("{nom} ({numero})"),
    }
}

/// Copie `photo` dans un fichier temporaire, par morceaux, vérifie sa taille, puis lui
/// donne son vrai nom (`cible`).
fn copier_puis_verifier(
    telephone: &dyn Telephone,
    photo: &PhotoDuTelephone,
    cible: &Path,
) -> Result<(), ErreurCopie> {
    let temporaire = cible.with_file_name(format!(".{}.copie-en-cours", photo.nom));
    let mut essai = 1;
    loop {
        match ecrire_par_morceaux(telephone, photo, &temporaire) {
            Ok(()) => break,
            Err(ErreurCopie::Telephone(ErreurTelephone::LectureImpossible(_)))
                if essai < ESSAIS_DE_COPIE =>
            {
                thread::sleep(PAUSE_ENTRE_ESSAIS * essai);
                essai += 1;
            }
            Err(erreur) => {
                let _ = fs::remove_file(&temporaire);
                return Err(erreur);
            }
        }
    }
    let taille = fs::metadata(&temporaire)?.len();
    if taille != photo.taille_octets {
        let _ = fs::remove_file(&temporaire);
        return Err(ErreurCopie::Verification {
            photo: photo.nom.clone(),
        });
    }
    fs::rename(&temporaire, cible)?;
    Ok(())
}

/// Écrit `photo` dans `fichier` (remis à zéro s'il existait), morceau par morceau.
fn ecrire_par_morceaux(
    telephone: &dyn Telephone,
    photo: &PhotoDuTelephone,
    fichier: &Path,
) -> Result<(), ErreurCopie> {
    let mut sortie = File::create(fichier)?;
    telephone.lire_par_morceaux(photo, &mut |morceau: &[u8]| sortie.write_all(morceau))?;
    sortie.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::telephone::faux::FauxTelephone;

    /// Dossier temporaire unique, supprimé à la fin du test.
    struct DossierTemporaire(PathBuf);

    impl DossierTemporaire {
        fn nouveau(nom: &str) -> Self {
            let chemin = std::env::temp_dir()
                .join(format!("boite-a-photos-test-{nom}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&chemin);
            fs::create_dir_all(&chemin).unwrap();
            Self(chemin)
        }
    }

    impl Drop for DossierTemporaire {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn copie_puis_relance_sans_doublon() {
        let dossier = DossierTemporaire::nouveau("relance");
        let tel = FauxTelephone::exemple();
        let photos = tel.lister_photos().unwrap();

        let total = photos.len();
        assert_eq!(nouvelles_photos(&dossier.0, &photos).len(), total);

        let mut appels = 0;
        let bilan = copier_photos(&tel, &photos, &dossier.0, |_, _| appels += 1).unwrap();
        assert_eq!(bilan.copiees, total);
        assert_eq!(appels, total);
        assert_eq!(bilan.mois_le_plus_recent, Some((2026, 11)));
        assert!(dossier.0.join("2026/11 - Novembre").is_dir());
        assert!(nouvelles_photos(&dossier.0, &photos).is_empty());

        let bilan = copier_photos(&tel, &photos, &dossier.0, |_, _| {}).unwrap();
        assert_eq!(
            bilan,
            BilanCopie {
                copiees: 0,
                deja_presentes: total,
                mois_le_plus_recent: None,
            }
        );
    }

    #[test]
    fn deux_photos_de_meme_nom_ne_s_ecrasent_pas() {
        let dossier = DossierTemporaire::nouveau("homonymes");
        let photo = |chemin: &str, taille: usize| {
            (
                PhotoDuTelephone {
                    chemin: chemin.into(),
                    nom: "IMG_0001.jpg".into(),
                    taille_octets: taille as u64,
                    annee: 2026,
                    mois: 5,
                },
                vec![1; taille],
            )
        };
        let tel = FauxTelephone::avec_photos(vec![photo("DCIM/a", 10), photo("DCIM/b", 20)]);
        let photos = tel.lister_photos().unwrap();

        let bilan = copier_photos(&tel, &photos, &dossier.0, |_, _| {}).unwrap();
        assert_eq!(bilan.copiees, 2);
        let mai = dossier.0.join("2026/05 - Mai");
        assert!(mai.join("IMG_0001.jpg").is_file());
        assert!(mai.join("IMG_0001 (2).jpg").is_file());

        // Relancer ne recopie ni l'une ni l'autre.
        let bilan = copier_photos(&tel, &photos, &dossier.0, |_, _| {}).unwrap();
        assert_eq!(bilan.deja_presentes, 2);
    }

    #[test]
    fn une_grosse_video_est_copiee_par_morceaux() {
        let dossier = DossierTemporaire::nouveau("video");
        // Plus de trois morceaux, et un dernier morceau incomplet.
        let contenu: Vec<u8> = (0..3 * crate::telephone::TAILLE_DES_MORCEAUX + 12_345)
            .map(|i| (i % 253) as u8)
            .collect();
        let video = PhotoDuTelephone {
            chemin: "DCIM/Camera/VID_20260704_101010.mp4".into(),
            nom: "VID_20260704_101010.mp4".into(),
            taille_octets: contenu.len() as u64,
            annee: 2026,
            mois: 7,
        };
        let tel = FauxTelephone::avec_photos(vec![(video.clone(), contenu.clone())]);
        let bilan =
            copier_photos(&tel, std::slice::from_ref(&video), &dossier.0, |_, _| {}).unwrap();
        assert_eq!(bilan.copiees, 1);
        let copie = copie_sur_ordinateur(&dossier.0, &video).unwrap();
        assert_eq!(fs::read(copie).unwrap(), contenu);
        // Aucun fichier temporaire ne reste.
        let restes: Vec<_> = fs::read_dir(dossier.0.join("2026/07 - Juillet"))
            .unwrap()
            .filter_map(Result::ok)
            .filter(|entree| entree.file_name().to_string_lossy().starts_with('.'))
            .collect();
        assert!(restes.is_empty());
    }

    #[test]
    fn numerotation_des_noms() {
        assert_eq!(nom_numerote("IMG.jpg", 1), "IMG.jpg");
        assert_eq!(nom_numerote("IMG.jpg", 2), "IMG (2).jpg");
        assert_eq!(nom_numerote("sans-extension", 3), "sans-extension (3)");
        assert_eq!(nom_numerote(".cache", 2), ".cache (2)");
    }

    #[test]
    fn messages_de_fin() {
        let un = BilanCopie {
            copiees: 1,
            ..BilanCopie::default()
        };
        assert!(
            un.message_pour_utilisateur()
                .contains("La nouvelle photo est")
        );
        assert!(
            BilanCopie::default()
                .message_pour_utilisateur()
                .contains("déjà")
        );
    }
}
