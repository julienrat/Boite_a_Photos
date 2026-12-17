//! Faire de la place sur le téléphone : enlever des photos.
//!
//! Règles (AGENTS.md) :
//! - rien n'est enlevé sans demande **explicite** de la personne (bouton + confirmation) ;
//! - une photo qui a une copie sur l'ordinateur n'est enlevée que si cette copie est
//!   **identique octet par octet** ;
//! - une photo **sans copie** est d'abord rangée sur l'ordinateur et vérifiée
//!   (`SansCopie::CopierDAbord`, le choix conseillé), ou mise de côté dans la **poubelle**
//!   de l'ordinateur pendant 30 jours (`SansCopie::Poubelle`, choix explicite de la
//!   personne) : elle n'est jamais perdue d'un coup.

use std::fs::File;
use std::io::{self, BufReader, Read};
use std::path::Path;

use crate::copie::{ErreurCopie, copie_sur_ordinateur, copier_photos};
use crate::poubelle::{self, DUREE_EN_JOURS, ErreurPoubelle};
use crate::telephone::{
    ErreurDeFlux, ErreurTelephone, PhotoDuTelephone, TAILLE_DES_MORCEAUX, Telephone,
};

/// Que faire d'une photo à enlever qui n'est pas encore sur l'ordinateur.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SansCopie {
    /// La copier sur l'ordinateur, vérifier, puis l'enlever (conseillé).
    CopierDAbord,
    /// La mettre de côté dans la poubelle de l'ordinateur (30 jours, on peut la remettre),
    /// puis l'enlever du téléphone. Seulement sur demande explicite.
    Poubelle,
}

/// Résultat d'un enlèvement de plusieurs photos.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct BilanEnlevement {
    /// Photos enlevées du téléphone.
    pub enlevees: usize,
    /// Parmi elles, celles copiées sur l'ordinateur juste avant.
    pub copiees_avant: usize,
    /// Parmi elles, celles mises dans la poubelle de l'ordinateur.
    pub a_la_poubelle: usize,
}

impl BilanEnlevement {
    /// Message de fin, affiché sous « C'est fait ! ».
    pub fn message_pour_utilisateur(&self) -> String {
        let mut message = match self.enlevees {
            0 => "Aucune photo n'a été enlevée du téléphone.".to_owned(),
            1 => "1 photo est enlevée du téléphone.".to_owned(),
            n => format!("{n} photos sont enlevées du téléphone."),
        };
        match self.copiees_avant {
            0 => {}
            1 => message.push_str(" 1 photo a d'abord été copiée sur l'ordinateur."),
            n => message.push_str(&format!(
                " {n} photos ont d'abord été copiées sur l'ordinateur."
            )),
        }
        match self.a_la_poubelle {
            0 => {}
            1 => message.push_str(&format!(
                " 1 photo est dans la poubelle de l'ordinateur : vous pouvez la remettre \
                 pendant {DUREE_EN_JOURS} jours."
            )),
            n => message.push_str(&format!(
                " {n} photos sont dans la poubelle de l'ordinateur : vous pouvez les remettre \
                 pendant {DUREE_EN_JOURS} jours."
            )),
        }
        match (self.enlevees, self.a_la_poubelle) {
            (0, _) => {}
            (1, 0) => message.push_str(" Elle est à l'abri sur l'ordinateur."),
            (_, 0) => message.push_str(" Elles sont toutes à l'abri sur l'ordinateur."),
            (enlevees, poubelle) if enlevees == poubelle + 1 => {
                message.push_str(" L'autre est à l'abri sur l'ordinateur.");
            }
            (enlevees, poubelle) if enlevees > poubelle => {
                message.push_str(" Les autres sont à l'abri sur l'ordinateur.");
            }
            _ => {}
        }
        message
    }
}

/// Ce qui peut empêcher d'enlever une photo du téléphone.
#[derive(Debug)]
pub enum ErreurEnlevement {
    /// Pas de copie sur l'ordinateur : on n'enlève rien.
    PasDeCopie,
    /// La copie sur l'ordinateur n'est pas identique à la photo du téléphone.
    CopieDifferente,
    Telephone(ErreurTelephone),
    /// La copie faite juste avant d'enlever a échoué : rien n'est enlevé.
    Copie(ErreurCopie),
    /// La mise de côté dans la poubelle a échoué : rien n'est enlevé.
    Poubelle(ErreurPoubelle),
}

impl ErreurEnlevement {
    pub fn message_pour_utilisateur(&self) -> String {
        match self {
            Self::PasDeCopie => "Cette photo n'est pas encore sur l'ordinateur : je la laisse \
                                 sur le téléphone. Copiez-la d'abord."
                .into(),
            Self::CopieDifferente => "La photo de l'ordinateur n'est pas exactement la même que \
                                      celle du téléphone : par prudence, je la laisse sur le \
                                      téléphone."
                .into(),
            Self::Telephone(erreur) => erreur.message_pour_utilisateur(),
            Self::Copie(erreur) => erreur.message_pour_utilisateur(),
            Self::Poubelle(erreur) => erreur.message_pour_utilisateur(),
        }
    }
}

impl From<ErreurTelephone> for ErreurEnlevement {
    fn from(erreur: ErreurTelephone) -> Self {
        Self::Telephone(erreur)
    }
}

impl From<ErreurPoubelle> for ErreurEnlevement {
    fn from(erreur: ErreurPoubelle) -> Self {
        Self::Poubelle(erreur)
    }
}

impl From<ErreurCopie> for ErreurEnlevement {
    fn from(erreur: ErreurCopie) -> Self {
        Self::Copie(erreur)
    }
}

/// Enlève plusieurs photos du téléphone (voir les règles en tête du module).
/// S'arrête au premier problème : ce qui est déjà fait le reste, le reste est intact.
/// `progression(fait, total)` est appelé après chaque photo.
pub fn enlever_plusieurs(
    telephone: &dyn Telephone,
    racine: &Path,
    dossier_poubelle: &Path,
    photos: &[PhotoDuTelephone],
    sans_copie: SansCopie,
    mut progression: impl FnMut(usize, usize),
) -> Result<BilanEnlevement, ErreurEnlevement> {
    let mut bilan = BilanEnlevement::default();
    for (index, photo) in photos.iter().enumerate() {
        match (copie_sur_ordinateur(racine, photo), sans_copie) {
            (Some(copie), _) => enlever_du_telephone(telephone, photo, &copie)?,
            (None, SansCopie::CopierDAbord) => {
                copier_photos(telephone, std::slice::from_ref(photo), racine, |_, _| {})?;
                let copie =
                    copie_sur_ordinateur(racine, photo).ok_or(ErreurEnlevement::PasDeCopie)?;
                enlever_du_telephone(telephone, photo, &copie)?;
                bilan.copiees_avant += 1;
            }
            (None, SansCopie::Poubelle) => {
                // D'abord mise de côté (vérifiée), ensuite seulement enlevée du téléphone.
                poubelle::garder_depuis_le_telephone(
                    telephone,
                    photo,
                    dossier_poubelle,
                    std::time::SystemTime::now(),
                )?;
                telephone.enlever_photo(photo)?;
                bilan.a_la_poubelle += 1;
            }
        }
        bilan.enlevees += 1;
        progression(index + 1, photos.len());
    }
    Ok(bilan)
}

/// Enlève `photo` du téléphone, après avoir vérifié que `copie` (sur l'ordinateur) est
/// identique octet par octet. En cas de doute, rien n'est enlevé.
pub fn enlever_du_telephone(
    telephone: &dyn Telephone,
    photo: &PhotoDuTelephone,
    copie: &Path,
) -> Result<(), ErreurEnlevement> {
    if !copie_identique(telephone, photo, copie)? {
        return Err(ErreurEnlevement::CopieDifferente);
    }
    telephone.enlever_photo(photo)?;
    Ok(())
}

/// Compare la photo du téléphone et sa copie, octet par octet, morceau par morceau (une
/// vidéo n'est jamais entière en mémoire). Une copie illisible n'est pas identique.
fn copie_identique(
    telephone: &dyn Telephone,
    photo: &PhotoDuTelephone,
    copie: &Path,
) -> Result<bool, ErreurEnlevement> {
    let mut sur_ordinateur = match File::open(copie) {
        Ok(fichier) => BufReader::with_capacity(TAILLE_DES_MORCEAUX, fichier),
        Err(erreur) if erreur.kind() == io::ErrorKind::NotFound => {
            return Err(ErreurEnlevement::PasDeCopie);
        }
        Err(_) => return Ok(false),
    };
    let mut attendu = Vec::new();
    let comparaison = telephone.lire_par_morceaux(photo, &mut |morceau: &[u8]| {
        attendu.resize(morceau.len(), 0);
        // Copie plus courte : `read_exact` échoue, donc « différente ».
        sur_ordinateur.read_exact(&mut attendu)?;
        if attendu.as_slice() == morceau {
            Ok(())
        } else {
            Err(io::Error::other("la copie est différente"))
        }
    });
    match comparaison {
        Ok(_) => {}
        Err(ErreurDeFlux::Telephone(erreur)) => return Err(erreur.into()),
        Err(ErreurDeFlux::Destination(_)) => return Ok(false),
    }
    // La copie ne doit pas non plus être plus longue.
    let mut reste = [0u8; 1];
    Ok(matches!(sur_ordinateur.read(&mut reste), Ok(0)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::copie::{copie_sur_ordinateur, copier_photos};
    use crate::telephone::faux::FauxTelephone;
    use std::fs;
    use std::path::PathBuf;

    struct DossierTemporaire(PathBuf);

    impl DossierTemporaire {
        fn nouveau(nom: &str) -> Self {
            let chemin = std::env::temp_dir().join(format!(
                "boite-a-photos-test-menage-{nom}-{}",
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
    fn enleve_seulement_apres_verification() {
        let dossier = DossierTemporaire::nouveau("ok");
        let tel = FauxTelephone::exemple();
        let photos = tel.lister_photos().unwrap();
        copier_photos(&tel, &photos[..1], &dossier.0, |_, _| {}).unwrap();
        let copie = copie_sur_ordinateur(&dossier.0, &photos[0]).unwrap();

        enlever_du_telephone(&tel, &photos[0], &copie).unwrap();
        assert_eq!(tel.lister_photos().unwrap().len(), photos.len() - 1);
        // La copie, elle, est toujours là.
        assert!(copie.is_file());
    }

    #[test]
    fn plusieurs_photos_copier_d_abord() {
        let dossier = DossierTemporaire::nouveau("plusieurs");
        let tel = FauxTelephone::exemple();
        let photos = tel.lister_photos().unwrap();
        // La première est déjà copiée, les deux suivantes non.
        copier_photos(&tel, &photos[..1], &dossier.0, |_, _| {}).unwrap();

        let mut appels = 0;
        let bilan = enlever_plusieurs(
            &tel,
            &dossier.0,
            &dossier.0.join("poubelle"),
            &photos[..3],
            SansCopie::CopierDAbord,
            |_, _| appels += 1,
        )
        .unwrap();
        assert_eq!(
            bilan,
            BilanEnlevement {
                enlevees: 3,
                copiees_avant: 2,
                a_la_poubelle: 0
            }
        );
        assert_eq!(appels, 3);
        assert_eq!(tel.lister_photos().unwrap().len(), photos.len() - 3);
        // Les trois sont à l'abri sur l'ordinateur.
        for photo in &photos[..3] {
            assert!(copie_sur_ordinateur(&dossier.0, photo).is_some());
        }
        assert!(
            bilan
                .message_pour_utilisateur()
                .contains("3 photos sont enlevées")
        );
    }

    #[test]
    fn plusieurs_photos_poubelle_pour_celles_sans_copie() {
        let dossier = DossierTemporaire::nouveau("poubelle");
        let dossier_poubelle = dossier.0.join("poubelle");
        let tel = FauxTelephone::exemple();
        let photos = tel.lister_photos().unwrap();
        copier_photos(&tel, &photos[..1], &dossier.0, |_, _| {}).unwrap();
        let contenu = tel.lire_photo(&photos[1]).unwrap();

        let bilan = enlever_plusieurs(
            &tel,
            &dossier.0,
            &dossier_poubelle,
            &photos[..2],
            SansCopie::Poubelle,
            |_, _| {},
        )
        .unwrap();
        assert_eq!(bilan.a_la_poubelle, 1);
        assert_eq!(bilan.copiees_avant, 0);
        assert_eq!(tel.lister_photos().unwrap().len(), photos.len() - 2);
        // Celle qui avait une copie l'a toujours ; l'autre est dans la poubelle, intacte.
        assert!(copie_sur_ordinateur(&dossier.0, &photos[0]).is_some());
        let dans_la_poubelle = poubelle::lister(&dossier_poubelle).unwrap();
        assert_eq!(dans_la_poubelle.len(), 1);
        assert_eq!(fs::read(&dans_la_poubelle[0].fichier).unwrap(), contenu);
        assert!(bilan.message_pour_utilisateur().contains("poubelle"));
    }

    #[test]
    fn rien_n_est_enleve_sans_copie_identique() {
        let dossier = DossierTemporaire::nouveau("refus");
        let tel = FauxTelephone::exemple();
        let photos = tel.lister_photos().unwrap();

        // Pas de copie du tout.
        let absente = dossier.0.join("absente.jpg");
        assert!(matches!(
            enlever_du_telephone(&tel, &photos[0], &absente),
            Err(ErreurEnlevement::PasDeCopie)
        ));

        // Une « copie » de même taille mais au contenu différent.
        let fausse = dossier.0.join("fausse.jpg");
        fs::write(&fausse, vec![0; photos[1].taille_octets as usize]).unwrap();
        let erreur = enlever_du_telephone(&tel, &photos[1], &fausse).unwrap_err();
        assert!(matches!(erreur, ErreurEnlevement::CopieDifferente));
        assert!(!erreur.message_pour_utilisateur().is_empty());

        // Une copie coupée, ou trop longue : pas identique non plus.
        let vraie = tel.lire_photo(&photos[2]).unwrap();
        let coupee = dossier.0.join("coupee.jpg");
        fs::write(&coupee, &vraie[..vraie.len() - 1]).unwrap();
        assert!(matches!(
            enlever_du_telephone(&tel, &photos[2], &coupee),
            Err(ErreurEnlevement::CopieDifferente)
        ));
        let trop_longue = dossier.0.join("trop-longue.jpg");
        fs::write(&trop_longue, [vraie.as_slice(), b"x"].concat()).unwrap();
        assert!(matches!(
            enlever_du_telephone(&tel, &photos[2], &trop_longue),
            Err(ErreurEnlevement::CopieDifferente)
        ));

        assert_eq!(tel.lister_photos().unwrap().len(), photos.len());
    }
}
