//! Toutes les photos de la personne, pour « Mes photos » : celles qui sont à l'abri
//! sur l'ordinateur et celles qui sont encore seulement sur le téléphone.
//!
//! Elles sont rangées par mois, les plus récentes d'abord, comme dans le dossier
//! `Images › Photos du téléphone › année › mois` (voir `rangement`).

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::copie::copie_sur_ordinateur;
use crate::rangement::{DOSSIER_DATE_INCONNUE, nom_du_mois};
use crate::telephone::{PhotoDuTelephone, est_une_video};

/// Extensions des photos que l'on sait montrer. Les vidéos aussi (avec une image tirée de
/// la vidéo, voir `vignettes::image_d_une_video`).
// TODO: les photos HEIC sont copiées mais pas encore montrées.
const EXTENSIONS_MONTREES: [&str; 3] = ["jpg", "jpeg", "png"];

/// Une photo telle qu'on la montre : sur l'ordinateur, sur le téléphone, ou les deux.
/// Les icônes « ordinateur » et « téléphone » de l'interface le disent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhotoDeLaBoite {
    /// La copie sur l'ordinateur (à l'abri), s'il y en a une.
    pub ordinateur: Option<PathBuf>,
    /// La photo sur le téléphone branché, s'il y est.
    pub telephone: Option<PhotoDuTelephone>,
    /// Nom du fichier : sert seulement à trier, jamais affiché.
    pub nom: String,
    /// Année de prise de vue ; 0 si inconnue.
    pub annee: i32,
    /// Mois de prise de vue (1 à 12) ; 0 si inconnu.
    pub mois: u32,
}

impl PhotoDeLaBoite {
    /// Vrai si la photo est sur l'ordinateur.
    pub fn est_a_l_abri(&self) -> bool {
        self.ordinateur.is_some()
    }

    /// Vrai si la photo est (aussi) sur le téléphone branché.
    pub fn est_sur_le_telephone(&self) -> bool {
        self.telephone.is_some()
    }

    /// Vrai si c'est une vidéo.
    pub fn est_une_video(&self) -> bool {
        est_une_video(&self.nom)
    }

    /// Où lire la photo : sur l'ordinateur si elle y est (plus rapide), sinon sur le
    /// téléphone (à travers gvfs, c'est aussi un chemin de fichier).
    pub fn chemin_a_lire(&self) -> Option<PathBuf> {
        self.ordinateur.clone().or_else(|| {
            self.telephone
                .as_ref()
                .map(|photo| PathBuf::from(&photo.chemin))
        })
    }

    /// Identifie la photo d'une liste à l'autre (après une copie, après l'avoir enlevée du
    /// téléphone…) : son chemin sur l'ordinateur, sinon sur le téléphone.
    pub fn cles(&self) -> Vec<String> {
        let mut cles = Vec::new();
        if let Some(chemin) = &self.ordinateur {
            cles.push(chemin.to_string_lossy().into_owned());
        }
        if let Some(photo) = &self.telephone {
            cles.push(photo.chemin.clone());
        }
        cles
    }
}

/// Un mois dans la liste triée : les photos `debut..debut + nombre`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupeDuMois {
    /// « Novembre 2026 » ou « Date inconnue ».
    pub titre: String,
    pub debut: usize,
    pub nombre: usize,
    /// Combien de ces photos sont sur l'ordinateur.
    pub a_l_abri: usize,
}

/// Les photos rangées dans `racine/année/mois` (et `racine/Date inconnue`).
///
/// Si `racine` n'existe pas encore (rien n'a été copié), la liste est vide.
pub fn photos_sur_ordinateur(racine: &Path) -> io::Result<Vec<PhotoDeLaBoite>> {
    let mut photos = Vec::new();
    if !racine.is_dir() {
        return Ok(photos);
    }
    for annee in sous_dossiers(racine)? {
        let nom_annee = nom_de(&annee);
        if nom_annee == DOSSIER_DATE_INCONNUE {
            ajouter_photos_du_dossier(&annee, 0, 0, &mut photos)?;
            continue;
        }
        let Ok(numero_annee) = nom_annee.parse::<i32>() else {
            continue; // Autre dossier (plus tard : les albums).
        };
        for mois in sous_dossiers(&annee)? {
            if let Some(numero_mois) = numero_du_mois(&nom_de(&mois)) {
                ajouter_photos_du_dossier(&mois, numero_annee, numero_mois, &mut photos)?;
            }
        }
    }
    Ok(photos)
}

/// Réunit les photos de l'ordinateur et celles du téléphone : une photo copiée qui est
/// encore sur le téléphone n'apparaît qu'une fois, avec ses deux emplacements.
/// Triées des plus récentes aux plus anciennes (date inconnue à la fin).
pub fn rassembler(
    mut sur_ordinateur: Vec<PhotoDeLaBoite>,
    sur_telephone: &[PhotoDuTelephone],
    racine: &Path,
) -> Vec<PhotoDeLaBoite> {
    let mut copiees: HashMap<PathBuf, PhotoDuTelephone> = HashMap::new();
    for photo in sur_telephone {
        match copie_sur_ordinateur(racine, photo) {
            Some(copie) => {
                copiees.insert(copie, photo.clone());
            }
            None => sur_ordinateur.push(PhotoDeLaBoite {
                ordinateur: None,
                telephone: Some(photo.clone()),
                nom: photo.nom.clone(),
                annee: photo.annee,
                mois: photo.mois,
            }),
        }
    }
    for photo in &mut sur_ordinateur {
        if let Some(chemin) = &photo.ordinateur {
            if let Some(sur_le_telephone) = copiees.remove(chemin) {
                photo.telephone = Some(sur_le_telephone);
            }
        }
    }
    // Les noms des téléphones (IMG_20261105_142233.jpg) suivent l'ordre des prises de vue.
    sur_ordinateur.sort_by(|a, b| {
        cle_de_tri(b)
            .cmp(&cle_de_tri(a))
            .then_with(|| b.nom.cmp(&a.nom))
    });
    sur_ordinateur
}

/// Une ligne d'une grille de photos (« Mes photos », choix des photos) :
/// le titre d'un mois, ou quelques photos côte à côte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LigneDeGrille {
    Mois {
        titre: String,
        resume: String,
        /// Mois replié par la personne : ses photos ne sont pas montrées.
        replie: bool,
    },
    /// Les photos `debut .. debut + nombre` de la liste.
    Photos { debut: usize, nombre: usize },
}

/// Découpe les mois en lignes de `colonnes` photos au plus. L'interface ne crée que les
/// lignes visibles à l'écran : même avec des milliers de photos, elle reste rapide.
/// `replies` : les titres des mois que la personne a repliés.
/// `avec_detail` : le résumé dit aussi combien sont sur l'ordinateur.
pub fn lignes_de_grille(
    groupes: &[GroupeDuMois],
    colonnes: usize,
    replies: &HashSet<String>,
    avec_detail: bool,
) -> Vec<LigneDeGrille> {
    let colonnes = colonnes.max(1);
    let mut lignes = Vec::new();
    for groupe in groupes {
        let replie = replies.contains(&groupe.titre);
        lignes.push(LigneDeGrille::Mois {
            titre: groupe.titre.clone(),
            resume: if avec_detail {
                resume_du_mois(groupe.nombre, groupe.a_l_abri)
            } else {
                nombre_de_photos(groupe.nombre)
            },
            replie,
        });
        if replie {
            continue;
        }
        let fin = groupe.debut + groupe.nombre;
        let mut debut = groupe.debut;
        while debut < fin {
            let nombre = colonnes.min(fin - debut);
            lignes.push(LigneDeGrille::Photos { debut, nombre });
            debut += nombre;
        }
    }
    lignes
}

/// Les photos du téléphone choisies pour la copie (`choisies[i]` pour `photos[i]`).
/// Celles déjà à l'abri sont ignorées.
pub fn photos_a_copier(photos: &[PhotoDeLaBoite], choisies: &[bool]) -> Vec<PhotoDuTelephone> {
    photos
        .iter()
        .zip(choisies)
        .filter(|(photo, choisie)| **choisie && !photo.est_a_l_abri())
        .filter_map(|(photo, _)| photo.telephone.clone())
        .collect()
}

/// Découpe une liste **déjà triée** (voir [`rassembler`]) en mois.
pub fn grouper_par_mois(photos: &[PhotoDeLaBoite]) -> Vec<GroupeDuMois> {
    let mut groupes: Vec<GroupeDuMois> = Vec::new();
    let mut mois_courant = None;
    for (index, photo) in photos.iter().enumerate() {
        let mois = (photo.annee, photo.mois);
        let a_l_abri = usize::from(photo.est_a_l_abri());
        match groupes.last_mut() {
            Some(groupe) if mois_courant == Some(mois) => {
                groupe.nombre += 1;
                groupe.a_l_abri += a_l_abri;
            }
            _ => {
                groupes.push(GroupeDuMois {
                    titre: titre_du_mois(photo.annee, photo.mois),
                    debut: index,
                    nombre: 1,
                    a_l_abri,
                });
                mois_courant = Some(mois);
            }
        }
    }
    groupes
}

/// « Novembre 2026 », ou « Date inconnue ».
pub fn titre_du_mois(annee: i32, mois: u32) -> String {
    match nom_du_mois(mois) {
        Some(nom) if annee > 0 => format!("{nom} {annee}"),
        _ => DOSSIER_DATE_INCONNUE.to_owned(),
    }
}

/// « 80 photos, dont 3 sur l'ordinateur ».
pub fn resume_du_mois(nombre: usize, a_l_abri: usize) -> String {
    let photos = nombre_de_photos(nombre);
    match a_l_abri {
        0 => format!("{photos}, aucune sur l'ordinateur"),
        n if n == nombre && n > 1 => format!("{photos}, toutes sur l'ordinateur"),
        n if n == nombre => format!("{photos}, sur l'ordinateur"),
        n => format!("{photos}, dont {n} sur l'ordinateur"),
    }
}

/// « 1 photo », « 12 photos ».
pub fn nombre_de_photos(nombre: usize) -> String {
    match nombre {
        0 => "Aucune photo".to_owned(),
        1 => "1 photo".to_owned(),
        n => format!("{n} photos"),
    }
}

/// Les mois sans date vont à la fin.
fn cle_de_tri(photo: &PhotoDeLaBoite) -> (bool, i32, u32) {
    (photo.annee > 0, photo.annee, photo.mois)
}

/// « 11 - Novembre » → 11.
fn numero_du_mois(nom: &str) -> Option<u32> {
    let (numero, _) = nom.split_once(" - ")?;
    let numero = numero.parse().ok()?;
    nom_du_mois(numero).map(|_| numero)
}

fn nom_de(chemin: &Path) -> String {
    chemin
        .file_name()
        .map(|nom| nom.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn sous_dossiers(dossier: &Path) -> io::Result<Vec<PathBuf>> {
    let mut resultat = Vec::new();
    for entree in fs::read_dir(dossier)? {
        let chemin = entree?.path();
        if chemin.is_dir() {
            resultat.push(chemin);
        }
    }
    Ok(resultat)
}

fn ajouter_photos_du_dossier(
    dossier: &Path,
    annee: i32,
    mois: u32,
    photos: &mut Vec<PhotoDeLaBoite>,
) -> io::Result<()> {
    for entree in fs::read_dir(dossier)? {
        let chemin = entree?.path();
        let nom = nom_de(&chemin);
        // Les fichiers cachés sont des copies en cours (voir `copie`).
        if nom.starts_with('.') || !chemin.is_file() || !est_une_photo_montree(&chemin) {
            continue;
        }
        photos.push(PhotoDeLaBoite {
            ordinateur: Some(chemin),
            telephone: None,
            nom,
            annee,
            mois,
        });
    }
    Ok(())
}

fn est_une_photo_montree(chemin: &Path) -> bool {
    let est_une_photo = chemin
        .extension()
        .map(|extension| extension.to_string_lossy().to_lowercase())
        .is_some_and(|extension| EXTENSIONS_MONTREES.contains(&extension.as_str()));
    est_une_photo || est_une_video(&nom_de(chemin))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::copie::copier_photos;
    use crate::telephone::Telephone;
    use crate::telephone::faux::FauxTelephone;

    struct DossierTemporaire(PathBuf);

    impl DossierTemporaire {
        fn nouveau(nom: &str) -> Self {
            let chemin = std::env::temp_dir().join(format!(
                "boite-a-photos-test-biblio-{nom}-{}",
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

    #[test]
    fn rien_de_copie_donne_une_liste_vide() {
        let dossier = DossierTemporaire::nouveau("vide");
        let absent = dossier.0.join("pas-encore-cree");
        assert!(photos_sur_ordinateur(&absent).unwrap().is_empty());
    }

    #[test]
    fn avant_et_apres_la_copie() {
        let dossier = DossierTemporaire::nouveau("copie");
        let tel = FauxTelephone::exemple();
        let sur_tel = tel.lister_photos().unwrap();

        // Avant : tout est seulement sur le téléphone (pastille jaune).
        let avant = rassembler(
            photos_sur_ordinateur(&dossier.0).unwrap(),
            &sur_tel,
            &dossier.0,
        );
        assert_eq!(avant.len(), sur_tel.len());
        assert!(avant.iter().all(|p| !p.est_a_l_abri()));

        // Après : tout est à l'abri, sans doublon.
        copier_photos(&tel, &sur_tel, &dossier.0, |_, _| {}).unwrap();
        let apres = rassembler(
            photos_sur_ordinateur(&dossier.0).unwrap(),
            &sur_tel,
            &dossier.0,
        );
        assert_eq!(apres.len(), sur_tel.len());
        assert!(apres.iter().all(PhotoDeLaBoite::est_a_l_abri));
    }

    #[test]
    fn copies_en_cours_et_autres_fichiers_ignores() {
        let dossier = DossierTemporaire::nouveau("ignores");
        let mois = dossier.0.join("2026/05 - Mai");
        fs::create_dir_all(&mois).unwrap();
        fs::write(mois.join("IMG_1.jpg"), b"x").unwrap();
        fs::write(mois.join("VID_1.mp4"), b"x").unwrap();
        fs::write(mois.join(".IMG_2.jpg.copie-en-cours"), b"x").unwrap();
        fs::write(mois.join(".VID_2.mp4.copie-en-cours"), b"x").unwrap();
        fs::write(mois.join("notes.txt"), b"x").unwrap();
        fs::create_dir_all(dossier.0.join("Noël")).unwrap();

        let mut photos = photos_sur_ordinateur(&dossier.0).unwrap();
        photos.sort_by(|a, b| a.nom.cmp(&b.nom));
        assert_eq!(photos.len(), 2);
        assert_eq!((photos[0].annee, photos[0].mois), (2026, 5));
        assert!(!photos[0].est_une_video());
        assert!(photos[1].est_une_video());
    }

    #[test]
    fn tri_et_groupes_par_mois() {
        let photo = |nom: &str, annee, mois| PhotoDeLaBoite {
            ordinateur: Some(PathBuf::from(nom)),
            telephone: None,
            nom: nom.into(),
            annee,
            mois,
        };
        let photos = rassembler(
            vec![
                photo("a.jpg", 2026, 10),
                photo("sans-date.jpg", 0, 0),
                photo("b.jpg", 2026, 11),
                photo("c.jpg", 2026, 11),
            ],
            &[],
            Path::new("/nulle-part"),
        );
        let noms: Vec<_> = photos.iter().map(|p| p.nom.as_str()).collect();
        assert_eq!(noms, ["c.jpg", "b.jpg", "a.jpg", "sans-date.jpg"]);

        let groupes = grouper_par_mois(&photos);
        let resume: Vec<_> = groupes
            .iter()
            .map(|g| (g.titre.as_str(), g.debut, g.nombre))
            .collect();
        assert_eq!(
            resume,
            [
                ("Novembre 2026", 0, 2),
                ("Octobre 2026", 2, 1),
                ("Date inconnue", 3, 1)
            ]
        );
    }

    #[test]
    fn seulement_les_photos_choisies_du_telephone() {
        let tel = FauxTelephone::exemple();
        let sur_tel = tel.lister_photos().unwrap();
        let mut photos = rassembler(Vec::new(), &sur_tel[..3], Path::new("/nulle-part"));
        photos.push(PhotoDeLaBoite {
            ordinateur: Some(PathBuf::from("deja.jpg")),
            telephone: None,
            nom: "deja.jpg".into(),
            annee: 2026,
            mois: 1,
        });
        let choisies = [true, false, true, true];
        let a_copier = photos_a_copier(&photos, &choisies);
        assert_eq!(a_copier.len(), 2);
        assert!(photos_a_copier(&photos, &[false; 4]).is_empty());
    }

    #[test]
    fn grille_par_lignes() {
        let groupes = [
            GroupeDuMois {
                titre: "Novembre 2026".into(),
                debut: 0,
                nombre: 5,
                a_l_abri: 2,
            },
            GroupeDuMois {
                titre: "Octobre 2026".into(),
                debut: 5,
                nombre: 1,
                a_l_abri: 0,
            },
        ];
        let aucun = HashSet::new();
        let lignes = lignes_de_grille(&groupes, 2, &aucun, false);
        assert_eq!(
            lignes,
            [
                LigneDeGrille::Mois {
                    titre: "Novembre 2026".into(),
                    resume: "5 photos".into(),
                    replie: false,
                },
                LigneDeGrille::Photos {
                    debut: 0,
                    nombre: 2
                },
                LigneDeGrille::Photos {
                    debut: 2,
                    nombre: 2
                },
                LigneDeGrille::Photos {
                    debut: 4,
                    nombre: 1
                },
                LigneDeGrille::Mois {
                    titre: "Octobre 2026".into(),
                    resume: "1 photo".into(),
                    replie: false,
                },
                LigneDeGrille::Photos {
                    debut: 5,
                    nombre: 1
                },
            ]
        );
        // Zéro colonne (fenêtre pas encore mesurée) : une photo par ligne, sans planter.
        assert_eq!(lignes_de_grille(&groupes, 0, &aucun, false).len(), 8);

        // Novembre replié : seulement son titre ; résumé détaillé.
        let replies = HashSet::from(["Novembre 2026".to_owned()]);
        let lignes = lignes_de_grille(&groupes, 2, &replies, true);
        assert_eq!(lignes.len(), 3);
        assert_eq!(
            lignes[0],
            LigneDeGrille::Mois {
                titre: "Novembre 2026".into(),
                resume: "5 photos, dont 2 sur l'ordinateur".into(),
                replie: true,
            }
        );
    }

    #[test]
    fn mots_affiches() {
        assert_eq!(nombre_de_photos(1), "1 photo");
        assert_eq!(nombre_de_photos(12), "12 photos");
        assert_eq!(resume_du_mois(80, 3), "80 photos, dont 3 sur l'ordinateur");
        assert_eq!(resume_du_mois(80, 0), "80 photos, aucune sur l'ordinateur");
        assert_eq!(resume_du_mois(80, 80), "80 photos, toutes sur l'ordinateur");
        assert_eq!(titre_du_mois(2026, 8), "Août 2026");
        assert_eq!(numero_du_mois("08 - Août"), Some(8));
        assert_eq!(numero_du_mois("13 - Rien"), None);
    }
}
