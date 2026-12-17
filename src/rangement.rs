//! Où ranger les photos sur l'ordinateur.
//!
//! Règle : `Images › Photos du téléphone › 2026 › 11 - Novembre`.
//! Le numéro devant le mois garde les dossiers dans l'ordre du calendrier
//! dans le gestionnaire de fichiers.

use std::path::{Component, Path, PathBuf};

/// Nom du dossier principal, créé dans le dossier « Images » de l'utilisateur.
pub const DOSSIER_PRINCIPAL: &str = "Photos du téléphone";

/// Dossier utilisé quand la date d'une photo est inconnue ou invalide.
pub const DOSSIER_DATE_INCONNUE: &str = "Date inconnue";

const MOIS: [&str; 12] = [
    "Janvier",
    "Février",
    "Mars",
    "Avril",
    "Mai",
    "Juin",
    "Juillet",
    "Août",
    "Septembre",
    "Octobre",
    "Novembre",
    "Décembre",
];

/// Nom français du mois (1 = Janvier).
pub fn nom_du_mois(mois: u32) -> Option<&'static str> {
    let index = usize::try_from(mois).ok()?.checked_sub(1)?;
    MOIS.get(index).copied()
}

/// `racine/2026/11 - Novembre`, ou `racine/Date inconnue` si le mois est invalide.
pub fn dossier_du_mois(racine: &Path, annee: i32, mois: u32) -> PathBuf {
    match nom_du_mois(mois) {
        Some(nom) => racine
            .join(annee.to_string())
            .join(format!("{mois:02} - {nom}")),
        None => racine.join(DOSSIER_DATE_INCONNUE),
    }
}

/// Le chemin à montrer à la personne pour retrouver les photos d'un mois,
/// à partir du dossier qui contient « Photos du téléphone » :
/// `["Images", "Photos du téléphone", "2026", "11 - Novembre"]`.
pub fn chemin_a_montrer(racine: &Path, annee: i32, mois: u32) -> Vec<String> {
    let dossier = dossier_du_mois(racine, annee, mois);
    let depart = racine
        .parent()
        .and_then(Path::parent)
        .unwrap_or(Path::new(""));
    dossier
        .strip_prefix(depart)
        .unwrap_or(&dossier)
        .components()
        .filter_map(|partie| match partie {
            Component::Normal(nom) => Some(nom.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect()
}

/// Un dossier écrit pour la personne : sans le début `/home/…`, les parties séparées
/// par « › ». `/home/jeannine/Images/Photos du téléphone` → « Images › Photos du téléphone ».
/// Sur un disque branché, sans `/media/jeannine/` : « CLE › Photos du téléphone ».
pub fn chemin_lisible(dossier: &Path, maison: Option<&Path>) -> String {
    let relatif = maison
        .and_then(|maison| {
            dossier.strip_prefix(maison).ok().or_else(|| {
                racines_des_disques(maison)
                    .iter()
                    .find_map(|racine| dossier.strip_prefix(racine).ok())
            })
        })
        .unwrap_or(dossier);
    let parties: Vec<String> = relatif
        .components()
        .filter_map(|partie| match partie {
            Component::Normal(nom) => Some(nom.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect();
    if parties.is_empty() {
        "Dossier personnel".to_owned()
    } else {
        parties.join(" › ")
    }
}

/// Où le bureau monte les disques et les clés de la personne : `/media/<nom>` (Ubuntu,
/// Mint, Debian) et `/run/media/<nom>` (Fedora…), `<nom>` étant celui du dossier personnel.
pub fn racines_des_disques(maison: &Path) -> Vec<PathBuf> {
    let Some(nom) = maison.file_name() else {
        return Vec::new();
    };
    vec![
        Path::new("/media").join(nom),
        Path::new("/run/media").join(nom),
    ]
}

/// Un dossier de la personne d'après `~/.config/user-dirs.dirs` (`XDG_DOCUMENTS_DIR`,
/// `XDG_DESKTOP_DIR`…), sinon `~/<par_defaut>`.
pub fn dossier_de_la_personne(cle_xdg: &str, par_defaut: &str) -> Option<PathBuf> {
    let maison = PathBuf::from(std::env::var_os("HOME")?);
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| maison.join(".config"));
    let depuis_xdg = std::fs::read_to_string(config.join("user-dirs.dirs"))
        .ok()
        .and_then(|contenu| lire_dossier_xdg(&contenu, cle_xdg, &maison));
    Some(depuis_xdg.unwrap_or_else(|| maison.join(par_defaut)))
}

/// `…/Images/Photos du téléphone` pour l'utilisateur courant.
pub fn racine_des_photos() -> Option<PathBuf> {
    dossier_images().map(|images| images.join(DOSSIER_PRINCIPAL))
}

/// Dossier « Images » de l'utilisateur (XDG_PICTURES_DIR), `~/Images` à défaut.
pub fn dossier_images() -> Option<PathBuf> {
    dossier_de_la_personne("XDG_PICTURES_DIR", "Images")
}

/// Lit la ligne `XDG_PICTURES_DIR="$HOME/Images"` d'un fichier `user-dirs.dirs`.
#[cfg(test)]
fn lire_dossier_images_xdg(contenu: &str, maison: &Path) -> Option<PathBuf> {
    lire_dossier_xdg(contenu, "XDG_PICTURES_DIR", maison)
}

/// Lit la ligne `<cle>="$HOME/…"` d'un fichier `user-dirs.dirs`.
fn lire_dossier_xdg(contenu: &str, cle: &str, maison: &Path) -> Option<PathBuf> {
    let valeur = contenu
        .lines()
        .map(str::trim)
        .filter(|ligne| !ligne.starts_with('#'))
        .find_map(|ligne| ligne.strip_prefix(cle)?.strip_prefix('='))?
        .trim_matches('"');
    match valeur.strip_prefix("$HOME") {
        Some(reste) => Some(maison.join(reste.trim_start_matches('/'))),
        None if valeur.starts_with('/') => Some(PathBuf::from(valeur)),
        None => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noms_des_mois() {
        assert_eq!(nom_du_mois(1), Some("Janvier"));
        assert_eq!(nom_du_mois(8), Some("Août"));
        assert_eq!(nom_du_mois(12), Some("Décembre"));
        assert_eq!(nom_du_mois(0), None);
        assert_eq!(nom_du_mois(13), None);
    }

    #[test]
    fn dossier_annee_puis_mois() {
        let racine = Path::new("/home/jeannine/Images/Photos du téléphone");
        assert_eq!(
            dossier_du_mois(racine, 2026, 11),
            racine.join("2026").join("11 - Novembre")
        );
        assert_eq!(
            dossier_du_mois(racine, 2026, 3),
            racine.join("2026").join("03 - Mars")
        );
    }

    #[test]
    fn mois_invalide_va_dans_date_inconnue() {
        let racine = Path::new("/r");
        assert_eq!(
            dossier_du_mois(racine, 2026, 0),
            racine.join("Date inconnue")
        );
    }

    #[test]
    fn chemin_montre_a_la_personne() {
        let racine = Path::new("/home/jeannine/Images/Photos du téléphone");
        assert_eq!(
            chemin_a_montrer(racine, 2026, 11),
            ["Images", "Photos du téléphone", "2026", "11 - Novembre"]
        );
        assert_eq!(
            chemin_a_montrer(racine, 2026, 0),
            ["Images", "Photos du téléphone", "Date inconnue"]
        );
    }

    #[test]
    fn chemin_lisible_pour_la_personne() {
        let maison = Path::new("/home/jeannine");
        assert_eq!(
            chemin_lisible(
                Path::new("/home/jeannine/Images/Photos du téléphone"),
                Some(maison)
            ),
            "Images › Photos du téléphone"
        );
        assert_eq!(
            chemin_lisible(Path::new("/media/disque/Photos"), Some(maison)),
            "media › disque › Photos"
        );
        assert_eq!(chemin_lisible(maison, Some(maison)), "Dossier personnel");
        // Une clé branchée : sans « media › jeannine ».
        assert_eq!(
            chemin_lisible(
                Path::new("/media/jeannine/CLE/Photos du téléphone"),
                Some(maison)
            ),
            "CLE › Photos du téléphone"
        );
        assert_eq!(
            chemin_lisible(Path::new("/run/media/jeannine/DISQUE"), Some(maison)),
            "DISQUE"
        );
    }

    #[test]
    fn lecture_user_dirs() {
        let maison = Path::new("/home/jeannine");
        let contenu =
            "# commentaire\nXDG_DESKTOP_DIR=\"$HOME/Bureau\"\nXDG_PICTURES_DIR=\"$HOME/Images\"\n";
        assert_eq!(
            lire_dossier_images_xdg(contenu, maison),
            Some(PathBuf::from("/home/jeannine/Images"))
        );
        assert_eq!(
            lire_dossier_images_xdg("XDG_PICTURES_DIR=\"/data/photos\"", maison),
            Some(PathBuf::from("/data/photos"))
        );
        assert_eq!(lire_dossier_images_xdg("", maison), None);
        assert_eq!(
            lire_dossier_xdg(contenu, "XDG_DESKTOP_DIR", maison),
            Some(PathBuf::from("/home/jeannine/Bureau"))
        );
        // Une clé dont le nom commence pareil n'est pas confondue.
        assert_eq!(
            lire_dossier_xdg("XDG_DESKTOP_DIRS=\"/x\"", "XDG_DESKTOP_DIR", maison),
            None
        );
    }
}
