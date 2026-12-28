use super::*;

pub fn install(ctx: &egui::Context, style: &mut egui::Style) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "Press Start 2P".into(),
        egui::FontData::from_static(include_bytes!("../assets/PressStart2P.ttf")).into(),
    );
    for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        fonts
            .families
            .get_mut(&family)
            .unwrap()
            .insert(0, "Press Start 2P".into());
    }
    ctx.set_fonts(fonts);
    for (key, pt) in [
        (egui::TextStyle::Small, 11.),
        (egui::TextStyle::Body, 12.),
        (egui::TextStyle::Button, 13.),
        (egui::TextStyle::Heading, 16.),
        (egui::TextStyle::Monospace, 12.),
    ] {
        style
            .text_styles
            .insert(key, egui::FontId::proportional(pt));
    }
    style.spacing.button_padding = egui::vec2(10., 7.);
    style.spacing.combo_width = 176.;
    style.visuals.widgets.inactive.bg_stroke =
        egui::Stroke::new(1_f32, Col::from_rgb(55, 102, 156));
    style.visuals.widgets.inactive.weak_bg_fill = Col::from_rgb(28, 56, 93);
    style.visuals.widgets.noninteractive.corner_radius = egui::CornerRadius::ZERO;
    style.visuals.window_corner_radius = egui::CornerRadius::ZERO;
    style.visuals.menu_corner_radius = egui::CornerRadius::ZERO;
}

pub fn meter(ui: &mut Ui, w: f32, fraction: f32) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(w, 12.), egui::Sense::hover());
    let count = (w / 16.).round().max(1.) as usize;
    for i in 0..count {
        let x = |n: usize| rect.left() + (n as f32 * w / count as f32).round();
        let tile = egui::Rect::from_min_max(
            egui::pos2(x(i), rect.top()),
            egui::pos2(x(i + 1) - 2., rect.bottom()),
        );
        let t = i as f32 / count as f32;
        let fill = if i < (fraction * count as f32).round() as usize {
            Col::from_rgb(14, (199. - 64. * t) as u8, 255)
        } else {
            Col::from_rgb(44, 69, 106)
        };
        ui.painter().rect_filled(tile, 0., fill);
    }
    response
}

pub fn sprite(p: &egui::Painter, center: egui::Pos2, rows: &[&str], scale: f32, ink: Col) {
    let origin = center - egui::vec2(rows[0].len() as f32, rows.len() as f32) * scale * 0.5;
    for (y, row) in rows.iter().enumerate() {
        for (x, c) in row.bytes().enumerate() {
            let color = match c {
                b'#' => ink,
                b'+' => INK,
                b'o' => Col::from_rgb(41, 76, 121),
                _ => continue,
            };
            let pos = origin + egui::vec2(x as f32, y as f32) * scale;
            p.rect_filled(
                egui::Rect::from_min_size(
                    egui::pos2(pos.x.round(), pos.y.round()),
                    egui::vec2(scale, scale),
                ),
                0.,
                color,
            );
        }
    }
}

pub const FOLDER: &[&str] = &[
    "###.....", "########", "oooooooo", "########", "########", "########", "########",
];
pub const FILE: &[&str] = &[
    "+++++..", "+++++o.", "+++++oo", "+++++++", "+ooooo+", "+++++++", "+ooo+++", "+++++++",
    "+++++++",
];
pub const STAR: &[&str] = &[
    ".....#.....",
    ".....#.....",
    "....###....",
    "###########",
    ".#########.",
    "..#######..",
    "..#######..",
    "..###.###..",
    ".###...###.",
    ".#.......#.",
];
pub const OUTLINE: &[&str] = &[
    ".....#.....",
    ".....#.....",
    "....#.#....",
    "####...####",
    ".#.......#.",
    "..#.....#..",
    "..#..#..#..",
    "..#.#.#.#..",
    ".#.#...#.#.",
    ".#.......#.",
];
