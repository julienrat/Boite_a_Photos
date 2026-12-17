//! Photos en double sur le téléphone : exactement le même contenu sous deux noms, ou
//! dans deux dossiers (une photo reçue deux fois par WhatsApp, enregistrée deux fois…).
//! Dans le choix, chacune n'est montrée qu'une fois : elle n'est pas copiée deux fois.
//!
//! Lire toutes les photos par le câble serait très long. On compare d'abord les tailles
//! (déjà connues, sans rien lire), puis le début des photos de même taille (64 Ko), et
//! on ne lit en entier que celles dont le début est identique. Les empreintes sont
//! gardées (`MemoireDesEmpreintes`) : la fois suivante, c'est immédiat.
//!
//! Prudence : une photo illisible est considérée comme unique, elle reste montrée. Une
//! photo n'est cachée que si son contenu est **identique** à celui d'une photo montrée.
//! Rien n'est enlevé du téléphone ici : les doubles y restent.

use std::collections::{HashMap, HashSet};

use crate::empreinte::{CalculEmpreinte, Empreinte, empreinte_d_octets};
use crate::telephone::{PhotoDuTelephone, Telephone};

/// Octets comparés au début des photos de même taille.
pub const DEBUT_COMPARE: usize = 64 * 1024;

/// Les empreintes déjà calculées, par photo (chemin et taille : une photo modifiée sur le
/// téléphone change de taille, son empreinte est alors recalculée).
#[derive(Debug, Default)]
pub struct MemoireDesEmpreintes {
    debuts: HashMap<(String, u64), Empreinte>,
    entieres: HashMap<(String, u64), Empreinte>,
}

impl MemoireDesEmpreintes {
    fn debut(&mut self, telephone: &dyn Telephone, photo: &PhotoDuTelephone) -> Option<Empreinte> {
        let cle = (photo.chemin.clone(), photo.taille_octets);
        if let Some(empreinte) = self.debuts.get(&cle) {
            return Some(*empreinte);
        }
        let debut = telephone.lire_debut(photo, DEBUT_COMPARE).ok()?;
        let empreinte = empreinte_d_octets(&debut);
        self.debuts.insert(cle, empreinte);
        Some(empreinte)
    }

    fn entiere(
        &mut self,
        telephone: &dyn Telephone,
        photo: &PhotoDuTelephone,
    ) -> Option<Empreinte> {
        let cle = (photo.chemin.clone(), photo.taille_octets);
        if let Some(empreinte) = self.entieres.get(&cle) {
            return Some(*empreinte);
        }
        let mut calcul = CalculEmpreinte::nouveau();
        let lus = telephone
            .lire_par_morceaux(photo, &mut |morceau: &[u8]| {
                calcul.ajouter(morceau);
                Ok(())
            })
            .ok()?;
        // Lue en partie seulement (photo changée pendant la lecture ?) : dans le doute, unique.
        if lus != photo.taille_octets {
            return None;
        }
        let empreinte = calcul.finir();
        self.entieres.insert(cle, empreinte);
        Some(empreinte)
    }
}

/// Les groupes de photos identiques (deux ou plus par groupe), par leur position dans
/// `photos`. Chaque groupe est trié, et les groupes aussi.
pub fn chercher(
    telephone: &dyn Telephone,
    photos: &[PhotoDuTelephone],
    memoire: &mut MemoireDesEmpreintes,
) -> Vec<Vec<usize>> {
    // 1. Même taille (un fichier vide n'est le double de rien).
    let mut par_taille: HashMap<u64, Vec<usize>> = HashMap::new();
    for (position, photo) in photos.iter().enumerate() {
        if photo.taille_octets > 0 {
            par_taille
                .entry(photo.taille_octets)
                .or_default()
                .push(position);
        }
    }

    let mut groupes = Vec::new();
    for (taille, positions) in par_taille {
        if positions.len() < 2 {
            continue;
        }
        // 2. Même début.
        let par_debut = regrouper(&positions, |position| {
            memoire.debut(telephone, &photos[position])
        });
        for candidats in par_debut {
            // Photo plus petite que le début comparé : elle a été lue en entier.
            if taille <= DEBUT_COMPARE as u64 {
                groupes.push(candidats);
                continue;
            }
            // 3. Même contenu, en entier.
            groupes.extend(regrouper(&candidats, |position| {
                memoire.entiere(telephone, &photos[position])
            }));
        }
    }
    for groupe in &mut groupes {
        groupe.sort_unstable();
    }
    groupes.sort();
    groupes
}

/// Regroupe `positions` selon `empreinte` ; ne garde que les groupes de deux ou plus.
/// Une position sans empreinte (photo illisible) reste seule.
fn regrouper(
    positions: &[usize],
    mut empreinte: impl FnMut(usize) -> Option<Empreinte>,
) -> Vec<Vec<usize>> {
    let mut groupes: HashMap<Empreinte, Vec<usize>> = HashMap::new();
    for &position in positions {
        if let Some(cle) = empreinte(position) {
            groupes.entry(cle).or_default().push(position);
        }
    }
    groupes
        .into_values()
        .filter(|groupe| groupe.len() >= 2)
        .collect()
}

/// Dans chaque groupe, une seule photo reste montrée : de préférence celle qui est déjà à
/// l'abri sur l'ordinateur, puis celle de l'appareil photo (`DCIM`), puis celle au nom le
/// plus court. Renvoie les chemins (sur le téléphone) des autres, à cacher.
pub fn chemins_a_cacher(
    groupes: &[Vec<usize>],
    photos: &[PhotoDuTelephone],
    deja_copiee: impl Fn(&PhotoDuTelephone) -> bool,
) -> HashSet<String> {
    let mut a_cacher = HashSet::new();
    for groupe in groupes {
        let membres: Vec<&PhotoDuTelephone> = groupe
            .iter()
            .filter_map(|&position| photos.get(position))
            .collect();
        let gardee = membres.iter().min_by_key(|photo| {
            (
                !deja_copiee(photo),
                !photo.chemin.contains("/DCIM/") && !photo.chemin.starts_with("DCIM/"),
                photo.nom.len(),
                photo.chemin.clone(),
            )
        });
        let Some(gardee) = gardee else {
            continue;
        };
        for photo in &membres {
            if photo.chemin != gardee.chemin {
                a_cacher.insert(photo.chemin.clone());
            }
        }
    }
    a_cacher
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::telephone::faux::FauxTelephone;

    fn photo(chemin: &str, contenu: &[u8]) -> (PhotoDuTelephone, Vec<u8>) {
        let nom = chemin.rsplit('/').next().unwrap_or(chemin).to_owned();
        (
            PhotoDuTelephone {
                chemin: chemin.into(),
                nom,
                taille_octets: contenu.len() as u64,
                annee: 2026,
                mois: 7,
            },
            contenu.to_vec(),
        )
    }

    #[test]
    fn trouve_les_photos_identiques() {
        let grande_a: Vec<u8> = (0..200_000u32).map(|i| (i % 249) as u8).collect();
        // Même taille et même début que `grande_a`, mais pas la même fin.
        let mut grande_b = grande_a.clone();
        let dernier = grande_b.len() - 1;
        grande_b[dernier] ^= 0xFF;
        let tel = FauxTelephone::avec_photos(vec![
            photo(
                "Pictures/WhatsApp/IMG-20260704-WA0001.jpg",
                b"photo de la plage",
            ),
            photo("DCIM/Camera/IMG_20260704_101010.jpg", b"photo de la plage"),
            photo("DCIM/Camera/IMG_20260704_101011.jpg", b"photo du jardin!!"), // même taille
            photo("Pictures/IMG-20260704-WA0002.jpg", b"photo de la plage"),
            photo("DCIM/Camera/VID_1.mp4", &grande_a),
            photo("Pictures/VID_1 (copie).mp4", &grande_a),
            photo("Pictures/VID_2.mp4", &grande_b),
            photo("DCIM/vide.jpg", b""),
            photo("Pictures/vide.jpg", b""),
        ]);
        let photos = tel.lister_photos().unwrap();
        let mut memoire = MemoireDesEmpreintes::default();
        let groupes = chercher(&tel, &photos, &mut memoire);
        assert_eq!(groupes, vec![vec![0, 1, 3], vec![4, 5]]);

        // Une deuxième fois : même réponse (empreintes gardées).
        assert_eq!(chercher(&tel, &photos, &mut memoire), groupes);

        // On garde celle de l'appareil photo, on cache les autres.
        let caches = chemins_a_cacher(&groupes, &photos, |_| false);
        let mut caches: Vec<_> = caches.into_iter().collect();
        caches.sort();
        assert_eq!(
            caches,
            [
                "Pictures/IMG-20260704-WA0002.jpg",
                "Pictures/VID_1 (copie).mp4",
                "Pictures/WhatsApp/IMG-20260704-WA0001.jpg",
            ]
        );
    }

    #[test]
    fn celle_qui_est_a_l_abri_reste_montree() {
        let tel = FauxTelephone::avec_photos(vec![
            photo("DCIM/Camera/IMG_1.jpg", b"pareil"),
            photo("Pictures/IMG-WA0001.jpg", b"pareil"),
        ]);
        let photos = tel.lister_photos().unwrap();
        let groupes = chercher(&tel, &photos, &mut MemoireDesEmpreintes::default());
        let caches = chemins_a_cacher(&groupes, &photos, |p| p.nom == "IMG-WA0001.jpg");
        assert_eq!(
            caches.into_iter().collect::<Vec<_>>(),
            ["DCIM/Camera/IMG_1.jpg"]
        );
    }

    #[test]
    fn aucune_photo_en_double() {
        let tel = FauxTelephone::exemple();
        let photos = tel.lister_photos().unwrap();
        let groupes = chercher(&tel, &photos, &mut MemoireDesEmpreintes::default());
        assert!(groupes.is_empty());
        assert!(chemins_a_cacher(&groupes, &photos, |_| false).is_empty());
    }

    #[test]
    fn telephone_debranche_rien_n_est_cache() {
        let tel = FauxTelephone::avec_photos(vec![
            photo("DCIM/a.jpg", b"pareil"),
            photo("DCIM/b.jpg", b"pareil"),
        ]);
        let photos = tel.lister_photos().unwrap();
        let debranche = FauxTelephone::debranche();
        assert!(chercher(&debranche, &photos, &mut MemoireDesEmpreintes::default()).is_empty());
    }
}
