//! `cargo run -p byetex-export --example dump -- paper.typ`: prints the neutral
//! model, for working on the reader.
fn main() {
    let path = std::env::args().nth(1).expect("path to a .typ file");
    match byetex_export::read(path.as_ref(), &Default::default()) {
        Ok(mut paper) => {
            for asset in &mut paper.assets {
                asset.data.truncate(4);
            }
            for bib in &mut paper.bib {
                bib.text.truncate(40);
            }
            println!("{paper:#?}");
        }
        Err(err) => eprintln!("{err}"),
    }
}
