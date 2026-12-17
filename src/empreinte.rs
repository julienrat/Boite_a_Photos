//! Empreinte d'une photo : sa taille et deux sommes de contrôle de 64 bits (FNV-1a et
//! CRC-64), calculées morceau par morceau. Sert à reconnaître deux photos identiques
//! (`doublons`) et à vérifier une photo mise dans la poubelle (`poubelle`) sans jamais
//! garder une grosse vidéo entière en mémoire.
//!
//! Deux fichiers de même taille et de même empreinte sont considérés comme identiques :
//! le risque de se tromper est d'environ une chance sur 10^38. Aucune dépendance.

use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

use crate::telephone::TAILLE_DES_MORCEAUX;

/// L'empreinte d'un contenu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Empreinte {
    taille: u64,
    fnv: u64,
    crc: u64,
}

/// Calcul d'une empreinte, morceau par morceau : le résultat ne dépend pas de la façon
/// dont le contenu est découpé.
#[derive(Debug, Clone)]
pub struct CalculEmpreinte {
    taille: u64,
    fnv: u64,
    crc: u64,
}

const FNV_DEPART: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PREMIER: u64 = 0x0000_0100_0000_01b3;
/// Polynôme du CRC-64 « XZ » (forme réfléchie).
const CRC_POLYNOME: u64 = 0xc96c_5795_d787_0f42;
const TABLE_CRC: [u64; 256] = table_crc();

const fn table_crc() -> [u64; 256] {
    let mut table = [0; 256];
    let mut i = 0;
    while i < 256 {
        let mut valeur = i as u64;
        let mut bit = 0;
        while bit < 8 {
            valeur = if valeur & 1 == 1 {
                (valeur >> 1) ^ CRC_POLYNOME
            } else {
                valeur >> 1
            };
            bit += 1;
        }
        table[i] = valeur;
        i += 1;
    }
    table
}

impl Default for CalculEmpreinte {
    fn default() -> Self {
        Self::nouveau()
    }
}

impl CalculEmpreinte {
    pub fn nouveau() -> Self {
        Self {
            taille: 0,
            fnv: FNV_DEPART,
            crc: !0,
        }
    }

    pub fn ajouter(&mut self, octets: &[u8]) {
        for &octet in octets {
            self.fnv = (self.fnv ^ u64::from(octet)).wrapping_mul(FNV_PREMIER);
            self.crc = TABLE_CRC[usize::from((self.crc as u8) ^ octet)] ^ (self.crc >> 8);
        }
        self.taille += octets.len() as u64;
    }

    pub fn finir(&self) -> Empreinte {
        Empreinte {
            taille: self.taille,
            fnv: self.fnv,
            crc: !self.crc,
        }
    }
}

/// L'empreinte d'un contenu déjà en mémoire.
pub fn empreinte_d_octets(octets: &[u8]) -> Empreinte {
    let mut calcul = CalculEmpreinte::nouveau();
    calcul.ajouter(octets);
    calcul.finir()
}

/// L'empreinte d'un fichier de l'ordinateur, lu par morceaux.
pub fn empreinte_du_fichier(chemin: &Path) -> io::Result<Empreinte> {
    let mut fichier = File::open(chemin)?;
    let mut tampon = vec![0; TAILLE_DES_MORCEAUX];
    let mut calcul = CalculEmpreinte::nouveau();
    loop {
        match fichier.read(&mut tampon) {
            Ok(0) => return Ok(calcul.finir()),
            Ok(lus) => calcul.ajouter(&tampon[..lus]),
            Err(erreur) if erreur.kind() == io::ErrorKind::Interrupted => {}
            Err(erreur) => return Err(erreur),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valeurs_de_reference() {
        // Valeurs publiées : CRC-64/XZ("123456789") et FNV-1a 64("a").
        let e = empreinte_d_octets(b"123456789");
        assert_eq!(e.crc, 0x995d_c9bb_df19_39fa);
        assert_eq!(e.taille, 9);
        assert_eq!(empreinte_d_octets(b"a").fnv, 0xaf63_dc4c_8601_ec8c);
    }

    #[test]
    fn le_decoupage_ne_change_rien() {
        let contenu: Vec<u8> = (0..10_000u32).map(|i| (i * 7 % 251) as u8).collect();
        let entiere = empreinte_d_octets(&contenu);
        let mut calcul = CalculEmpreinte::nouveau();
        for morceau in contenu.chunks(333) {
            calcul.ajouter(morceau);
        }
        assert_eq!(calcul.finir(), entiere);
    }

    #[test]
    fn contenus_differents() {
        assert_ne!(
            empreinte_d_octets(b"photo 1"),
            empreinte_d_octets(b"photo 2")
        );
        assert_ne!(empreinte_d_octets(b""), empreinte_d_octets(b"\0"));
    }

    #[test]
    fn fichier() {
        let chemin = std::env::temp_dir().join(format!(
            "boite-a-photos-test-empreinte-{}",
            std::process::id()
        ));
        std::fs::write(&chemin, b"123456789").unwrap();
        assert_eq!(
            empreinte_du_fichier(&chemin).unwrap(),
            empreinte_d_octets(b"123456789")
        );
        let _ = std::fs::remove_file(&chemin);
    }
}
