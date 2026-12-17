//! Accès au téléphone.
//!
//! Le reste du programme ne parle qu'au trait [`Telephone`]. Deux implémentations :
//! - [`faux::FauxTelephone`] : téléphone simulé, pour développer et tester sans matériel ;
//! - [`mtp::TelephoneMtp`] : vrai téléphone (Android en mode « Transfert de fichiers »,
//!   ou iPhone), lu à travers gvfs.

pub mod faux;
pub mod mtp;

use std::io;

/// Extensions des vidéos : elles sont copiées et montrées avec les photos (le téléphone
/// les range au même endroit, dans `DCIM`).
pub const EXTENSIONS_VIDEOS: [&str; 5] = ["mp4", "3gp", "mov", "m4v", "webm"];

/// Taille des morceaux lus d'un coup quand une photo (ou une vidéo) est lue par morceaux.
pub const TAILLE_DES_MORCEAUX: usize = 1024 * 1024;

/// Vrai si ce nom de fichier est celui d'une vidéo (d'après son extension).
pub fn est_une_video(nom: &str) -> bool {
    nom.rsplit_once('.')
        .map(|(_, extension)| extension.to_lowercase())
        .is_some_and(|extension| EXTENSIONS_VIDEOS.contains(&extension.as_str()))
}

/// Une photo (ou vidéo) présente sur le téléphone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhotoDuTelephone {
    /// Chemin sur le téléphone, par ex. `DCIM/Camera/IMG_20261105_142233.jpg`.
    pub chemin: String,
    /// Nom du fichier seul, par ex. `IMG_20261105_142233.jpg`.
    pub nom: String,
    /// Taille en octets, utilisée pour vérifier la copie.
    pub taille_octets: u64,
    /// Année de prise de vue.
    pub annee: i32,
    /// Mois de prise de vue (1 à 12).
    pub mois: u32,
}

impl PhotoDuTelephone {
    /// Vrai si c'est une vidéo.
    pub fn est_une_video(&self) -> bool {
        est_une_video(&self.nom)
    }
}

/// Ce qui peut interrompre une lecture par morceaux (voir [`Telephone::lire_par_morceaux`]) :
/// le téléphone, ou ce qu'on fait des morceaux (les écrire sur l'ordinateur…).
#[derive(Debug)]
pub enum ErreurDeFlux {
    Telephone(ErreurTelephone),
    Destination(io::Error),
}

/// Ce qui peut mal se passer avec le téléphone.
///
/// Chaque cas a un message clair, sans jargon, qui dit **quoi faire**.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErreurTelephone {
    /// Aucun téléphone détecté.
    PasBranche,
    /// Téléphone branché mais l'accès aux photos n'a pas été autorisé
    /// (téléphone verrouillé, ou mode « Recharge seule »).
    AccesNonAutorise,
    /// Le câble a été retiré pendant l'opération.
    Debranche,
    /// La photo n'existe plus sur le téléphone.
    PhotoIntrouvable(String),
    /// Le téléphone est là, mais la photo n'a pas pu être lue (même après plusieurs essais).
    LectureImpossible(String),
    /// Le téléphone a refusé d'enlever la photo.
    EnlevementImpossible(String),
}

impl ErreurTelephone {
    /// Message affiché pour la personne.
    pub fn message_pour_utilisateur(&self) -> String {
        match self {
            Self::PasBranche => {
                "Je ne vois pas votre téléphone. Branchez-le à l'ordinateur avec son câble.".into()
            }
            Self::AccesNonAutorise => "Je vois le téléphone, mais il ne me laisse pas encore \
                 regarder les photos. Déverrouillez-le et suivez les étapes sur son écran."
                .into(),
            Self::Debranche => "Le téléphone a été débranché. Rebranchez-le : \
                 les photos déjà copiées sont à l'abri."
                .into(),
            Self::PhotoIntrouvable(nom) => {
                format!("La photo « {nom} » n'est plus sur le téléphone. Ce n'est pas grave.")
            }
            Self::LectureImpossible(nom) => format!(
                "Je n'arrive pas à lire la photo « {nom} » sur le téléphone. \
                 Les photos déjà copiées sont à l'abri. Appuyez de nouveau sur « Copier »."
            ),
            Self::EnlevementImpossible(nom) => format!(
                "Je n'arrive pas à enlever la photo « {nom} » du téléphone. \
                 Elle est toujours sur le téléphone, et à l'abri sur l'ordinateur."
            ),
        }
    }
}

/// Un téléphone dont on peut lire les photos.
/// Ce qu'on voit du téléphone, très vite (sans lister les photos) : sert à détecter
/// tout seul qu'il vient d'être branché, autorisé ou débranché.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Presence {
    Absent,
    /// Branché, mais verrouillé ou l'accès n'est pas encore autorisé.
    Verrouille,
    Pret,
}

pub trait Telephone: Send + Sync {
    /// Où en est le téléphone. Doit être rapide : appelé toutes les deux secondes.
    fn presence(&self) -> Presence {
        match self.lister_photos() {
            Ok(_) => Presence::Pret,
            Err(ErreurTelephone::AccesNonAutorise) => Presence::Verrouille,
            Err(_) => Presence::Absent,
        }
    }

    /// Nom à afficher, par ex. « Téléphone de Jeannine ».
    fn nom(&self) -> String;

    /// Liste toutes les photos du téléphone.
    fn lister_photos(&self) -> Result<Vec<PhotoDuTelephone>, ErreurTelephone>;

    /// Lit le contenu complet d'une photo. **Pas pour les vidéos** (plusieurs Go) : pour
    /// copier, comparer ou vérifier, utiliser [`Telephone::lire_par_morceaux`].
    fn lire_photo(&self, photo: &PhotoDuTelephone) -> Result<Vec<u8>, ErreurTelephone>;

    /// Lit la photo (ou la vidéo) morceau par morceau et donne chaque morceau à `morceau` :
    /// une grosse vidéo n'est jamais entièrement en mémoire. Une erreur renvoyée par
    /// `morceau` arrête la lecture (`ErreurDeFlux::Destination`). Renvoie le nombre
    /// d'octets lus.
    fn lire_par_morceaux(
        &self,
        photo: &PhotoDuTelephone,
        morceau: &mut dyn FnMut(&[u8]) -> io::Result<()>,
    ) -> Result<u64, ErreurDeFlux> {
        let contenu = self.lire_photo(photo).map_err(ErreurDeFlux::Telephone)?;
        for bout in contenu.chunks(TAILLE_DES_MORCEAUX) {
            morceau(bout).map_err(ErreurDeFlux::Destination)?;
        }
        Ok(contenu.len() as u64)
    }

    /// Enlève la photo du téléphone. **Ne jamais appeler directement** : passer par
    /// `menage::enlever_du_telephone`, qui vérifie d'abord la copie sur l'ordinateur.
    fn enlever_photo(&self, photo: &PhotoDuTelephone) -> Result<(), ErreurTelephone>;

    /// Lit seulement les `taille` premiers octets d'une photo (pour sa petite image
    /// EXIF), sans tout transférer.
    fn lire_debut(
        &self,
        photo: &PhotoDuTelephone,
        taille: usize,
    ) -> Result<Vec<u8>, ErreurTelephone> {
        let mut contenu = self.lire_photo(photo)?;
        contenu.truncate(taille);
        Ok(contenu)
    }
}
