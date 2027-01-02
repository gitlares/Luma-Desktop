use krilla::{
    Document,
    geom::Point,
    page::PageSettings,
    text::{Font, TextDirection},
};
fn main() {
    let count: usize = std::env::args().nth(1).unwrap().parse().unwrap();
    let bytes = std::fs::read("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf").unwrap();
    let font = Font::new(bytes.into(), 0).unwrap();
    let mut doc = Document::new();
    for p in 1..=count {
        let mut page = doc.start_page_with(PageSettings::from_wh(612., 792.).unwrap());
        let mut surface = page.surface();
        for i in 1..=48 {
            let s = format!(
                "{p:03} / {i:02}    Luma Desktop    Información y edición    Águila    Αθήνα    123,45 €"
            );
            surface.draw_text(
                Point::from_xy(40., 40. + 14. * i as f32),
                font.clone(),
                10.,
                &s,
                false,
                TextDirection::Auto,
            );
        }
        surface.finish();
        page.finish();
    }
    std::fs::write("krilla.pdf", doc.finish().unwrap()).unwrap();
}
