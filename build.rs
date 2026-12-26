//! Programa ikonunu ve Windows'un gösterdiği adı ekler.
fn main() {
    println!("cargo:rerun-if-changed=assets/dimdial.ico");
    let mut res = winresource::WindowsResource::new();
    res.set_icon("assets/dimdial.ico");
    res.set("FileDescription", "DimDial");
    res.set("ProductName", "DimDial");
    res.compile().expect("ikon eklenemedi (Windows SDK kurulu mu?)");
}
