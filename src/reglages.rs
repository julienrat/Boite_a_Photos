//! Réglages gardés d'une fois sur l'autre : l'endroit où ranger les photos, la taille
//! du texte choisie avec le bouton « Agrandir le texte » (Simone n'a pas à la refaire
//! à chaque fois), et la sorte de téléphone (Android ou iPhone) pour montrer les bonnes
//! consignes de branchement dès l'ouverture.
//!
//! Fichier texte simple `~/.config/boite-a-photos/reglages.txt` (lignes `clé=valeur`),
//! écrit par fichier temporaire puis renommage.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const NOM_DU_FICHIER: &str = "reglages.txt";
const CLE_DESTINATION: &str = "destination";
const CLE_TAILLE_DU_TEXTE: &str = "taille-du-texte";
const CLE_TELEPHONE: &str = "telephone";

/// Les trois tailles du bouton « Texte » (facteur appliqué à tous les textes).
pub const TAILLES_DU_TEXTE: [f32; 3] = [1.0, 1.25, 1.5];

/// La sorte de téléphone de la personne : les consignes de branchement diffèrent.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SorteDeTelephone {
    /// Le cas le plus courant (Samsung, Xiaomi, Google, Huawei…).
    #[default]
    Android,
    Iphone,
}

impl SorteDeTelephone {
    /// Le mot écrit dans le fichier de réglages.
    fn mot(self) -> &'static str {
        match self {
            Self::Android => "android",
            Self::Iphone => "iphone",
        }
    }

    fn depuis_le_mot(mot: &str) -> Option<Self> {
        match mot {
            "android" => Some(Self::Android),
            "iphone" => Some(Self::Iphone),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Reglages {
    /// Où ranger les photos (`None` : `Images › Photos du téléphone`).
    pub destination: Option<PathBuf>,
    /// Taille du texte (`None` : taille normale, 1,0).
    pub taille_du_texte: Option<f32>,
    /// Téléphone Android (par défaut) ou iPhone.
    pub telephone: SorteDeTelephone,
}

impl Reglages {
    /// Lit les réglages dans `dossier` ; réglages par défaut s'il n'y en a pas encore.
    pub fn lire(dossier: &Path) -> Self {
        let Ok(contenu) = fs::read_to_string(dossier.join(NOM_DU_FICHIER)) else {
            return Self::default();
        };
        let mut reglages = Self::default();
        for ligne in contenu.lines() {
            let Some((cle, valeur)) = ligne.split_once('=') else {
                continue;
            };
            let valeur = valeur.trim();
            match cle.trim() {
                CLE_DESTINATION if !valeur.is_empty() => {
                    reglages.destination = Some(PathBuf::from(valeur));
                }
                CLE_TAILLE_DU_TEXTE => {
                    reglages.taille_du_texte = valeur.parse().ok().and_then(taille_connue);
                }
                CLE_TELEPHONE => {
                    reglages.telephone =
                        SorteDeTelephone::depuis_le_mot(valeur).unwrap_or_default();
                }
                _ => {}
            }
        }
        reglages
    }

    /// Écrit les réglages dans `dossier` (créé si besoin).
    pub fn ecrire(&self, dossier: &Path) -> io::Result<()> {
        fs::create_dir_all(dossier)?;
        let mut contenu = String::new();
        if let Some(destination) = &self.destination {
            contenu.push_str(&format!("{CLE_DESTINATION}={}\n", destination.display()));
        }
        if let Some(taille) = self.taille_du_texte.and_then(taille_connue) {
            contenu.push_str(&format!("{CLE_TAILLE_DU_TEXTE}={taille}\n"));
        }
        contenu.push_str(&format!("{CLE_TELEPHONE}={}\n", self.telephone.mot()));
        let temporaire = dossier.join(format!(".{NOM_DU_FICHIER}.en-cours"));
        fs::write(&temporaire, contenu)?;
        fs::rename(&temporaire, dossier.join(NOM_DU_FICHIER))
    }

    /// Le facteur de taille du texte à appliquer au démarrage (1,0 si rien n'est gardé).
    pub fn zoom(&self) -> f32 {
        self.taille_du_texte.unwrap_or(1.0)
    }
}

/// Garde seulement l'une des trois tailles connues (un fichier abîmé ne dérègle rien).
fn taille_connue(taille: f32) -> Option<f32> {
    TAILLES_DU_TEXTE
        .iter()
        .copied()
        .find(|connue| (connue - taille).abs() < 0.01)
}

/// `~/.config/boite-a-photos` (ou `$XDG_CONFIG_HOME/boite-a-photos`).
pub fn dossier_des_reglages() -> Option<PathBuf> {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|maison| PathBuf::from(maison).join(".config")))?;
    Some(config.join("boite-a-photos"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dossier_de_test(nom: &str) -> PathBuf {
        let dossier = std::env::temp_dir().join(format!(
            "boite-a-photos-test-reglages-{nom}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dossier);
        dossier
    }

    #[test]
    fn ecrire_puis_relire() {
        let dossier = dossier_de_test("relire");

        // Rien d'écrit : réglages par défaut.
        assert_eq!(Reglages::lire(&dossier), Reglages::default());
        assert_eq!(Reglages::default().zoom(), 1.0);

        let reglages = Reglages {
            destination: Some(PathBuf::from("/media/disque/Photos de maman")),
            taille_du_texte: Some(1.5),
            telephone: SorteDeTelephone::Iphone,
        };
        reglages.ecrire(&dossier).unwrap();
        assert_eq!(Reglages::lire(&dossier), reglages);
        assert_eq!(Reglages::lire(&dossier).zoom(), 1.5);

        // Ligne inconnue ou abîmée : ignorée.
        fs::write(dossier.join(NOM_DU_FICHIER), "n'importe quoi\nautre=1\n").unwrap();
        assert_eq!(Reglages::lire(&dossier), Reglages::default());

        let _ = fs::remove_dir_all(&dossier);
    }

    #[test]
    fn une_taille_inconnue_est_ignoree() {
        let dossier = dossier_de_test("taille");
        fs::create_dir_all(&dossier).unwrap();
        fs::write(
            dossier.join(NOM_DU_FICHIER),
            "taille-du-texte=7\ndestination=\n",
        )
        .unwrap();
        assert_eq!(Reglages::lire(&dossier), Reglages::default());

        // Une taille connue, même écrite « 1.25 », est reconnue ; seule, sans destination.
        fs::write(dossier.join(NOM_DU_FICHIER), "taille-du-texte=1.25\n").unwrap();
        let lus = Reglages::lire(&dossier);
        assert_eq!(lus.destination, None);
        assert_eq!(lus.taille_du_texte, Some(1.25));

        // Écrire une taille farfelue ne l'enregistre pas.
        Reglages {
            destination: None,
            taille_du_texte: Some(3.0),
            telephone: SorteDeTelephone::Android,
        }
        .ecrire(&dossier)
        .unwrap();
        assert_eq!(Reglages::lire(&dossier), Reglages::default());

        let _ = fs::remove_dir_all(&dossier);
    }

    #[test]
    fn la_sorte_de_telephone_est_gardee() {
        let dossier = dossier_de_test("telephone");
        fs::create_dir_all(&dossier).unwrap();

        // Rien d'écrit, ou un mot inconnu : Android, le cas le plus courant.
        assert_eq!(
            Reglages::lire(&dossier).telephone,
            SorteDeTelephone::Android
        );
        fs::write(dossier.join(NOM_DU_FICHIER), "telephone=blackberry\n").unwrap();
        assert_eq!(
            Reglages::lire(&dossier).telephone,
            SorteDeTelephone::Android
        );

        // Changer de téléphone ne touche pas aux autres réglages.
        let mut reglages = Reglages {
            destination: Some(PathBuf::from("/media/disque/Photos")),
            taille_du_texte: Some(1.25),
            telephone: SorteDeTelephone::Android,
        };
        reglages.ecrire(&dossier).unwrap();
        reglages.telephone = SorteDeTelephone::Iphone;
        reglages.ecrire(&dossier).unwrap();
        assert_eq!(Reglages::lire(&dossier), reglages);

        let _ = fs::remove_dir_all(&dossier);
    }
}
