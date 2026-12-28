use super::*;
#[derive(Clone, Copy, PartialEq)]
pub enum Icon {
    Files,
    Chart,
    Trash,
    Compare,
    Export,
    Map,
    Reset,
    Back,
    English,
    Russian,
}

impl Icon {
    fn paint(self, ui: &Ui, center: egui::Pos2, ink: Col) {
        use Icon::*;
        let rows: &[&str] = match self {
            Files => pixel::FILE,
            Chart => &[
                "......##.",
                "......##.",
                "......##.",
                "...##.##.",
                "...##.##.",
                "...##.##.",
                "##.##.##.",
                "##.##.##.",
                "##.##.##.",
            ],
            Trash => &[
                "...###...",
                "#########",
                ".........",
                ".#######.",
                ".#o###o#.",
                ".#o###o#.",
                ".#o###o#.",
                ".#o###o#.",
                ".#######.",
            ],
            Compare => &[
                ".....#...",
                "......#..",
                "########.",
                "......#..",
                "..#..#...",
                ".#.......",
                "#########",
                ".#.......",
                "..#......",
            ],
            Export => &[
                "....#....",
                "....#....",
                "....#....",
                ".#..#..#.",
                "..#.#.#..",
                "...###...",
                "#...#...#",
                "#.......#",
                "#########",
            ],
            Map => &[
                "####.####",
                "####.####",
                "####.....",
                "####.####",
                "####.####",
                "####.####",
                ".........",
                "##.######",
                "##.######",
            ],
            Reset => &[
                "...####..",
                "#.#....#.",
                "##......#",
                "####....#",
                "........#",
                "........#",
                ".#.....#.",
                "..#####..",
            ],
            Back => &[
                "....#....",
                "...##....",
                "..##.....",
                ".##......",
                "#########",
                ".##......",
                "..##.....",
                "...##....",
                "....#....",
            ],
            English | Russian => {
                let flag = egui::Rect::from_center_size(center, egui::vec2(24., 15.));
                let p = ui.painter().with_clip_rect(flag);
                let red = Col::from_rgb(223, 38, 61);
                if self == Russian {
                    for (n, c) in [Col::WHITE, Col::from_rgb(27, 88, 209), red]
                        .into_iter()
                        .enumerate()
                    {
                        p.rect_filled(
                            egui::Rect::from_min_size(
                                flag.min + egui::vec2(0., 5. * n as f32),
                                egui::vec2(24., 5.),
                            ),
                            0.,
                            c,
                        );
                    }
                } else {
                    p.rect_filled(flag, 0., Col::from_rgb(26, 59, 157));
                    for (color, k) in [(Col::WHITE, 3_f32), (red, 1_f32)] {
                        p.line_segment(
                            [flag.left_top(), flag.right_bottom()],
                            egui::Stroke::new(k, color),
                        );
                        p.line_segment(
                            [flag.left_bottom(), flag.right_top()],
                            egui::Stroke::new(k, color),
                        );
                    }
                    for (c, w) in [(Col::WHITE, 6.), (red, 3.)] {
                        for dim in [egui::vec2(24., w), egui::vec2(w, 15.)] {
                            p.rect_filled(egui::Rect::from_center_size(center, dim), 0., c);
                        }
                    }
                }
                return;
            }
        };
        pixel::sprite(ui.painter(), center, rows, 2., ink);
    }
}
pub fn button(ui: &mut Ui, icon: Icon, label: &str) -> egui::Response {
    tab(ui, icon, label, icon == Icon::Compare)
}
pub fn tab(ui: &mut Ui, icon: Icon, label: &str, primary: bool) -> egui::Response {
    let ink = if icon == Icon::Trash {
        Col::LIGHT_RED
    } else {
        INK
    };
    let text = ui
        .painter()
        .layout_no_wrap(label.to_string(), egui::FontId::proportional(13.), ink);
    let w = if icon == Icon::Compare {
        160.
    } else {
        text.size().x + 52.
    };
    let (rect, response) = ui.allocate_exact_size(egui::vec2(w, 36.), egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
    });
    let style = ui.style().interact(&response);
    let fill = if primary {
        if response.hovered() {
            HOVER
        } else {
            BLUE
        }
    } else {
        style.weak_bg_fill
    };
    ui.painter()
        .rect(rect, 0., fill, style.bg_stroke, egui::StrokeKind::Inside);
    let x = rect.center().x - (text.size().x + 29.) / 2.;
    icon.paint(
        ui,
        egui::pos2(x + 10., rect.center().y),
        if primary || icon == Icon::Trash {
            ink
        } else {
            SKY
        },
    );
    ui.painter().galley(
        egui::pos2(x + 29., rect.center().y - text.size().y / 2.),
        text,
        ink,
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn filter_box(
    ui: &mut Ui,
    width: f32,
    title: &str,
    id: &str,
    value: &mut usize,
    labels: &[&str],
) {
    export_box(ui, width, title, id, value, labels, "");
}
pub fn export_box(
    ui: &mut Ui,
    width: f32,
    title: &str,
    id: &str,
    value: &mut usize,
    labels: &[&str],
    tip: &str,
) {
    ui.allocate_ui_with_layout(
        egui::vec2(width, 58.),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing.y = 6.;
            let label = ui.colored_label(SUB, title);
            if !tip.is_empty() {
                label.on_hover_text(tip);
            }
            let combo = egui::ComboBox::from_id_salt(id)
                .width(width)
                .truncate()
                .selected_text(labels[*value])
                .show_ui(ui, |ui| {
                    for (i, label) in labels.iter().enumerate() {
                        ui.selectable_value(value, i, *label);
                    }
                });
            if !tip.is_empty() {
                combo.response.on_hover_text(tip);
            }
        },
    );
}
