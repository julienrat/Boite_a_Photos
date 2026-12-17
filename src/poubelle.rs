//! La poubelle de l'ordinateur : une photo enlevée du téléphone sans être rangée sur
//! l'ordinateur y est gardée **30 jours**. On peut la « remettre » (elle est alors rangée
//! à l'abri, dans `année › mois`). Après 30 jours, elle disparaît pour de bon.
//!
//! Emplacement : `~/.local/share/boite-a-photos/poubelle` (indépendant de l'endroit où
//! sont rangées les photos). Chaque photo y a un petit fichier `.info` à côté d'elle :
//! son nom d'origine, son mois, et la date où elle a été jetée.
//!
//! Écriture sûre, comme pour la copie : fichier temporaire (écrit par morceaux) →
//! vérification (contenu identique, par son empreinte) → renommage.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::copie::{nom_numerote, rendre_disponible};
use crate::empreinte::{CalculEmpreinte, empreinte_du_fichier};
use crate::rangement::dossier_du_mois;
use crate::telephone::{ErreurDeFlux, ErreurTelephone, PhotoDuTelephone, Telephone};

/// Combien de temps une photo reste dans la poubelle.
pub const DUREE_EN_JOURS: u64 = 30;
const SECONDES_PAR_JOUR: u64 = 24 * 60 * 60;
const EXTENSION_INFO: &str = "info";

/// Une photo dans la poubelle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhotoALaPoubelle {
    /// Le fichier de la photo dans la poubelle.
    pub fichier: PathBuf,
    /// Son nom d'origine (sur le téléphone).
    pub nom: String,
    pub annee: i32,
    pub mois: u32,
    /// Quand elle a été jetée (secondes depuis 1970).
    pub jetee_le: u64,
}

impl PhotoALaPoubelle {
    /// Jours avant qu'elle disparaisse (0 : elle va disparaître).
    pub fn jours_restants(&self, maintenant: SystemTime) -> u64 {
        let ecoule = secondes(maintenant).saturating_sub(self.jetee_le) / SECONDES_PAR_JOUR;
        DUREE_EN_JOURS.saturating_sub(ecoule)
    }
}

/// Ce qui peut mal se passer avec la poubelle.
#[derive(Debug)]
pub enum ErreurPoubelle {
    Telephone(ErreurTelephone),
    Disque(io::Error),
    /// La photo écrite dans la poubelle n'est pas identique à celle du téléphone.
    Verification,
}

impl ErreurPoubelle {
    pub fn message_pour_utilisateur(&self) -> String {
        match self {
            Self::Telephone(erreur) => erreur.message_pour_utilisateur(),
            Self::Disque(erreur) if erreur.kind() == io::ErrorKind::StorageFull => {
                "L'ordinateur n'a plus de place. Rien n'a été enlevé du téléphone. \
                 Demandez de l'aide à un proche."
                    .into()
            }
            Self::Disque(_) => "Je n'arrive pas à utiliser la poubelle de l'ordinateur. \
                                Rien n'a été enlevé. Demandez de l'aide à un proche."
                .into(),
            Self::Verification => "Je n'ai pas réussi à mettre la photo de côté correctement : \
                                   par prudence, je la laisse sur le téléphone."
                .into(),
        }
    }
}

impl From<io::Error> for ErreurPoubelle {
    fn from(erreur: io::Error) -> Self {
        Self::Disque(erreur)
    }
}

impl From<ErreurTelephone> for ErreurPoubelle {
    fn from(erreur: ErreurTelephone) -> Self {
        Self::Telephone(erreur)
    }
}

/// `~/.local/share/boite-a-photos/poubelle` (ou `$XDG_DATA_HOME/boite-a-photos/poubelle`).
pub fn dossier_de_la_poubelle() -> Option<PathBuf> {
    let donnees = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|maison| PathBuf::from(maison).join(".local/share"))
        })?;
    Some(donnees.join("boite-a-photos").join("poubelle"))
}

/// Met de côté, dans la poubelle, une photo du téléphone (sans l'enlever du téléphone :
/// c'est à l'appelant de le faire, **seulement si** ceci a réussi).
pub fn garder_depuis_le_telephone(
    telephone: &dyn Telephone,
    photo: &PhotoDuTelephone,
    poubelle: &Path,
    maintenant: SystemTime,
) -> Result<PhotoALaPoubelle, ErreurPoubelle> {
    fs::create_dir_all(poubelle)?;
    let jetee_le = secondes(maintenant);

    // Nom unique dans la poubelle : « 1794390000-IMG_1234.jpg », « … (2).jpg »…
    let base = format!("{jetee_le}-{}", photo.nom);
    let fichier = (1..)
        .map(|numero| poubelle.join(nom_numerote(&base, numero)))
        .find(|candidat| !candidat.exists() && !chemin_info(candidat).exists())
        .ok_or(ErreurPoubelle::Verification)?;

    let temporaire = poubelle.join(format!(".{}.en-cours", photo.nom));
    let lue = match ecrire_par_morceaux(telephone, photo, &temporaire) {
        Ok(empreinte) => empreinte,
        Err(erreur) => {
            let _ = fs::remove_file(&temporaire);
            return Err(erreur);
        }
    };
    // Relire ce qui a été écrit : est-ce bien ce qui a été lu sur le téléphone ?
    if empreinte_du_fichier(&temporaire)? != lue.finir() {
        let _ = fs::remove_file(&temporaire);
        return Err(ErreurPoubelle::Verification);
    }
    fs::rename(&temporaire, &fichier)?;

    let rangee = PhotoALaPoubelle {
        fichier,
        nom: photo.nom.clone(),
        annee: photo.annee,
        mois: photo.mois,
        jetee_le,
    };
    ecrire_info(&rangee)?;
    Ok(rangee)
}

/// Écrit la photo du téléphone dans `fichier`, par morceaux, en calculant l'empreinte de
/// ce qui a été lu.
fn ecrire_par_morceaux(
    telephone: &dyn Telephone,
    photo: &PhotoDuTelephone,
    fichier: &Path,
) -> Result<CalculEmpreinte, ErreurPoubelle> {
    let mut sortie = File::create(fichier)?;
    let mut lue = CalculEmpreinte::nouveau();
    telephone
        .lire_par_morceaux(photo, &mut |morceau: &[u8]| {
            lue.ajouter(morceau);
            sortie.write_all(morceau)
        })
        .map_err(|erreur| match erreur {
            ErreurDeFlux::Telephone(erreur) => ErreurPoubelle::Telephone(erreur),
            ErreurDeFlux::Destination(erreur) => ErreurPoubelle::Disque(erreur),
        })?;
    sortie.flush()?;
    Ok(lue)
}

/// Les photos de la poubelle, les plus récemment jetées d'abord.
pub fn lister(poubelle: &Path) -> io::Result<Vec<PhotoALaPoubelle>> {
    let mut photos = Vec::new();
    if !poubelle.is_dir() {
        return Ok(photos);
    }
    for entree in fs::read_dir(poubelle)? {
        let chemin = entree?.path();
        let est_info = chemin.extension().is_some_and(|e| e == EXTENSION_INFO);
        let cache = chemin
            .file_name()
            .is_some_and(|nom| nom.to_string_lossy().starts_with('.'));
        if est_info || cache || !chemin.is_file() {
            continue;
        }
        if let Some(photo) = lire_info(&chemin) {
            photos.push(photo);
        }
    }
    photos.sort_by(|a, b| b.jetee_le.cmp(&a.jetee_le).then_with(|| a.nom.cmp(&b.nom)));
    Ok(photos)
}

/// Remet la photo : elle est rangée à l'abri dans `racine/année/mois` (sans jamais écraser
/// une autre photo), puis retirée de la poubelle. Renvoie où elle est rangée.
pub fn remettre(photo: &PhotoALaPoubelle, racine: &Path) -> Result<PathBuf, ErreurPoubelle> {
    let dossier = dossier_du_mois(racine, photo.annee, photo.mois);
    fs::create_dir_all(&dossier)?;
    let cible = rendre_disponible(&dossier, &photo.nom, &photo.fichier)?;
    if let Some(cible) = &cible {
        // Même disque : simple renommage. Sinon : copie vérifiée, puis on enlève l'original.
        if fs::rename(&photo.fichier, cible).is_err() {
            let temporaire = dossier.join(format!(".{}.copie-en-cours", photo.nom));
            fs::copy(&photo.fichier, &temporaire)?;
            if fs::read(&temporaire)? != fs::read(&photo.fichier)? {
                let _ = fs::remove_file(&temporaire);
                return Err(ErreurPoubelle::Verification);
            }
            fs::rename(&temporaire, cible)?;
        }
    }
    // Déjà présente à l'identique (`None`) ou rangée : on retire ce qui reste dans la poubelle.
    let _ = fs::remove_file(&photo.fichier);
    let _ = fs::remove_file(chemin_info(&photo.fichier));
    Ok(cible.unwrap_or(dossier))
}

/// Enlève pour de bon les photos jetées il y a plus de 30 jours. Renvoie combien.
pub fn vider_les_anciennes(poubelle: &Path, maintenant: SystemTime) -> io::Result<usize> {
    let mut enlevees = 0;
    for photo in lister(poubelle)? {
        if photo.jours_restants(maintenant) == 0 {
            fs::remove_file(&photo.fichier)?;
            let _ = fs::remove_file(chemin_info(&photo.fichier));
            enlevees += 1;
        }
    }
    Ok(enlevees)
}

fn secondes(quand: SystemTime) -> u64 {
    quand
        .duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::ZERO)
        .as_secs()
}

fn chemin_info(fichier: &Path) -> PathBuf {
    let mut nom = fichier.as_os_str().to_owned();
    nom.push(".");
    nom.push(EXTENSION_INFO);
    PathBuf::from(nom)
}

fn ecrire_info(photo: &PhotoALaPoubelle) -> io::Result<()> {
    let contenu = format!(
        "nom={}\nannee={}\nmois={}\njetee={}\n",
        photo.nom, photo.annee, photo.mois, photo.jetee_le
    );
    let info = chemin_info(&photo.fichier);
    let temporaire = info.with_file_name(format!(
        ".{}.en-cours",
        info.file_name()
            .map(|nom| nom.to_string_lossy().into_owned())
            .unwrap_or_default()
    ));
    fs::write(&temporaire, contenu)?;
    fs::rename(temporaire, info)
}

fn lire_info(fichier: &Path) -> Option<PhotoALaPoubelle> {
    let contenu = fs::read_to_string(chemin_info(fichier)).ok()?;
    let valeur = |cle: &str| {
        contenu
            .lines()
            .find_map(|ligne| ligne.strip_prefix(cle)?.strip_prefix('='))
            .map(str::to_owned)
    };
    Some(PhotoALaPoubelle {
        fichier: fichier.to_path_buf(),
        nom: valeur("nom")?,
        annee: valeur("annee")?.parse().ok()?,
        mois: valeur("mois")?.parse().ok()?,
        jetee_le: valeur("jetee")?.parse().ok()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::telephone::faux::FauxTelephone;

    struct DossierTemporaire(PathBuf);

    impl DossierTemporaire {
        fn nouveau(nom: &str) -> Self {
            let chemin = std::env::temp_dir().join(format!(
                "boite-a-photos-test-poubelle-{nom}-{}",
                std::process::id()
            ));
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

    fn jours(n: u64) -> Duration {
        Duration::from_secs(n * SECONDES_PAR_JOUR)
    }

    #[test]
    fn jeter_lister_remettre() {
        let dossier = DossierTemporaire::nouveau("remettre");
        let (poubelle, racine) = (dossier.0.join("poubelle"), dossier.0.join("photos"));
        let tel = FauxTelephone::exemple();
        let photos = tel.lister_photos().unwrap();
        let maintenant = SystemTime::now();

        let jetee = garder_depuis_le_telephone(&tel, &photos[0], &poubelle, maintenant).unwrap();
        assert_eq!(
            fs::read(&jetee.fichier).unwrap(),
            tel.lire_photo(&photos[0]).unwrap()
        );

        let liste = lister(&poubelle).unwrap();
        assert_eq!(liste, vec![jetee.clone()]);
        assert_eq!(liste[0].jours_restants(maintenant), DUREE_EN_JOURS);
        assert_eq!(liste[0].jours_restants(maintenant + jours(10)), 20);

        let rangee = remettre(&jetee, &racine).unwrap();
        assert!(rangee.starts_with(dossier_du_mois(&racine, photos[0].annee, photos[0].mois)));
        assert!(rangee.is_file());
        assert!(lister(&poubelle).unwrap().is_empty());
    }

    #[test]
    fn remettre_n_ecrase_jamais() {
        let dossier = DossierTemporaire::nouveau("homonyme");
        let (poubelle, racine) = (dossier.0.join("poubelle"), dossier.0.join("photos"));
        let tel = FauxTelephone::exemple();
        let photos = tel.lister_photos().unwrap();
        let jetee =
            garder_depuis_le_telephone(&tel, &photos[0], &poubelle, SystemTime::now()).unwrap();

        // Une autre photo porte déjà ce nom à cet endroit.
        let mois = dossier_du_mois(&racine, photos[0].annee, photos[0].mois);
        fs::create_dir_all(&mois).unwrap();
        fs::write(mois.join(&photos[0].nom), b"une autre photo").unwrap();

        let rangee = remettre(&jetee, &racine).unwrap();
        assert_ne!(rangee, mois.join(&photos[0].nom));
        assert_eq!(
            fs::read(mois.join(&photos[0].nom)).unwrap(),
            b"une autre photo"
        );
    }

    #[test]
    fn apres_trente_jours_elles_disparaissent() {
        let dossier = DossierTemporaire::nouveau("vider");
        let poubelle = dossier.0.join("poubelle");
        let tel = FauxTelephone::exemple();
        let photos = tel.lister_photos().unwrap();
        let il_y_a_31_jours = SystemTime::now() - jours(31);
        garder_depuis_le_telephone(&tel, &photos[0], &poubelle, il_y_a_31_jours).unwrap();
        garder_depuis_le_telephone(&tel, &photos[1], &poubelle, SystemTime::now()).unwrap();

        assert_eq!(
            vider_les_anciennes(&poubelle, SystemTime::now()).unwrap(),
            1
        );
        let restantes = lister(&poubelle).unwrap();
        assert_eq!(restantes.len(), 1);
        assert_eq!(restantes[0].nom, photos[1].nom);
    }

    #[test]
    fn poubelle_absente_ou_fichiers_etrangers() {
        let dossier = DossierTemporaire::nouveau("vide");
        assert!(lister(&dossier.0.join("pas-la")).unwrap().is_empty());
        fs::write(dossier.0.join("sans-info.jpg"), b"x").unwrap();
        assert!(lister(&dossier.0).unwrap().is_empty());
    }
}
