//! Ce que la Boîte demande à l'ordinateur pour lire le téléphone, et qu'elle ne peut pas
//! emporter dans l'AppImage : les services gvfs du bureau (le téléphone y apparaît comme un
//! dossier), et `usbmuxd` pour un iPhone.
//!
//! Ils sont livrés avec les bureaux Cinnamon, GNOME, MATE et Xfce (Linux Mint, Ubuntu,
//! Debian…) : rien à installer. Ailleurs (bureau KDE, installation minimale), l'accueil dit
//! ce qui manque, avec la commande à donner à un proche, au lieu d'attendre un téléphone
//! qu'il ne verra jamais.

use std::path::{Path, PathBuf};

/// Où les distributions rangent les services de gvfs (`gvfsd-mtp`, `gvfsd-fuse`…).
const DOSSIERS_DES_SERVICES: [&str; 4] = [
    "/usr/libexec",
    "/usr/lib/gvfs",
    "/usr/libexec/gvfs",
    "/usr/lib",
];

/// Où chercher `gio` et `usbmuxd`, en plus du `PATH`.
const DOSSIERS_DES_PROGRAMMES: [&str; 4] = ["/usr/bin", "/bin", "/usr/sbin", "/sbin"];

/// Les paquets à installer (noms Debian, Ubuntu et Mint), pour Android et pour iPhone.
/// Vides : tout est là.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CeQuiManque {
    pub android: Vec<&'static str>,
    pub iphone: Vec<&'static str>,
}

impl CeQuiManque {
    /// Message pour l'accueil : la personne le montre à un proche. Vide si rien ne manque.
    pub fn message_pour_un_proche(paquets: &[&str]) -> String {
        if paquets.is_empty() {
            return String::new();
        }
        format!(
            "Il manque quelque chose à l'ordinateur pour lire le téléphone. Montrez ce \
             message à un proche. Pour lui : sudo apt install {}",
            paquets.join(" ")
        )
    }
}

/// Regarde ce qui manque sur cet ordinateur.
pub fn chercher() -> CeQuiManque {
    let mut programmes: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|chemin| std::env::split_paths(&chemin).collect())
        .unwrap_or_default();
    programmes.extend(DOSSIERS_DES_PROGRAMMES.iter().map(PathBuf::from));
    let services: Vec<PathBuf> = DOSSIERS_DES_SERVICES.iter().map(PathBuf::from).collect();
    // Le dossier FUSE de gvfs existe : gvfs-fuse est là, quoi qu'il arrive.
    let fuse_en_marche = std::env::var_os("XDG_RUNTIME_DIR")
        .is_some_and(|dossier| Path::new(&dossier).join("gvfs").is_dir());
    chercher_dans(&services, &programmes, fuse_en_marche)
}

/// [`chercher`], avec des dossiers donnés (pour les tests).
fn chercher_dans(
    services: &[PathBuf],
    programmes: &[PathBuf],
    fuse_en_marche: bool,
) -> CeQuiManque {
    let service = |nom: &str| services.iter().any(|dossier| dossier.join(nom).is_file());
    let programme = |nom: &str| programmes.iter().any(|dossier| dossier.join(nom).is_file());

    let mut android = Vec::new();
    if !service("gvfsd-mtp") {
        android.push("gvfs-backends");
    }
    if !fuse_en_marche && !service("gvfsd-fuse") {
        android.push("gvfs-fuse");
    }
    if !programme("gio") {
        android.push("libglib2.0-bin");
    }

    let mut iphone = android.clone();
    if !service("gvfsd-afc") && !iphone.contains(&"gvfs-backends") {
        iphone.push("gvfs-backends");
    }
    if !programme("usbmuxd") {
        iphone.push("usbmuxd");
    }
    CeQuiManque { android, iphone }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    struct DossierTemporaire(PathBuf);

    impl DossierTemporaire {
        fn nouveau(nom: &str) -> Self {
            let chemin = std::env::temp_dir().join(format!(
                "boite-a-photos-test-installation-{nom}-{}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&chemin);
            fs::create_dir_all(&chemin).unwrap();
            Self(chemin)
        }

        fn fichier(&self, nom: &str) {
            fs::write(self.0.join(nom), b"").unwrap();
        }
    }

    impl Drop for DossierTemporaire {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn tout_est_la() {
        let services = DossierTemporaire::nouveau("services-complets");
        let programmes = DossierTemporaire::nouveau("programmes-complets");
        for nom in ["gvfsd-mtp", "gvfsd-fuse", "gvfsd-afc"] {
            services.fichier(nom);
        }
        programmes.fichier("gio");
        programmes.fichier("usbmuxd");
        let manque = chercher_dans(
            std::slice::from_ref(&services.0),
            std::slice::from_ref(&programmes.0),
            false,
        );
        assert_eq!(manque, CeQuiManque::default());
        assert_eq!(CeQuiManque::message_pour_un_proche(&manque.android), "");
    }

    #[test]
    fn bureau_sans_gvfs() {
        let vide = DossierTemporaire::nouveau("vide");
        let programmes = DossierTemporaire::nouveau("programmes-gio");
        programmes.fichier("gio");
        let manque = chercher_dans(
            std::slice::from_ref(&vide.0),
            std::slice::from_ref(&programmes.0),
            false,
        );
        assert_eq!(manque.android, ["gvfs-backends", "gvfs-fuse"]);
        assert_eq!(manque.iphone, ["gvfs-backends", "gvfs-fuse", "usbmuxd"]);
        let message = CeQuiManque::message_pour_un_proche(&manque.android);
        assert!(message.ends_with("sudo apt install gvfs-backends gvfs-fuse"));
        assert!(message.contains("Montrez ce message à un proche"));
    }

    #[test]
    fn fuse_deja_en_marche() {
        let services = DossierTemporaire::nouveau("services-sans-fuse");
        let programmes = DossierTemporaire::nouveau("programmes-sans-usbmuxd");
        services.fichier("gvfsd-mtp");
        programmes.fichier("gio");
        let manque = chercher_dans(
            std::slice::from_ref(&services.0),
            std::slice::from_ref(&programmes.0),
            true,
        );
        assert!(manque.android.is_empty());
        // iPhone : il manque le service « afc » (dans gvfs-backends) et usbmuxd.
        assert_eq!(manque.iphone, ["gvfs-backends", "usbmuxd"]);
    }
}
