fn main() {
    if let Err(erreur) = slint_build::compile("ui/app.slint") {
        panic!("Impossible de compiler l'interface Slint : {erreur}");
    }
}
