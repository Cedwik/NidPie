// Icône du programme NidPieBar.exe (visible dans l'Explorateur et la barre des tâches de Windows).
fn main() {
    println!("cargo:rerun-if-changed=assets/nidpie.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/nidpie.ico");
        if let Err(e) = res.compile() {
            println!("cargo:warning=icône non intégrée : {e}");
        }
    }
}
