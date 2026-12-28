use super::*;
use egui::{pos2, vec2, Align2, FontId, Rect, Sense, Stroke, StrokeKind};
const HOT: Col = Col::from_rgb(255, 176, 68);
const MINT: Col = Col::from_rgb(66, 230, 173);
const COLORS: [Col; 5] = [
    BLUE,
    Col::from_rgb(53, 217, 248),
    HOT,
    MINT,
    Col::from_rgb(176, 143, 255),
];
const EDGE: Col = Col::from_rgb(69, 134, 193);
fn names(r: bool) -> [&'static str; 5] {
    tr!(
        r,
        ["Программы", "Кэш", "Видео", "Документы", "Прочее"],
        ["Apps", "Cache", "Video", "Documents", "Other"]
    )
}
fn category(path: &str) -> usize {
    let low = path.to_lowercase();
    if low.split('\\').any(|p| {
        matches!(
            p,
            "cache" | "caches" | "gpucache" | "code cache" | "shadercache" | "dxcache" | "glcache"
        )
    }) {
        return 1;
    }
    match low.rsplit_once('.').map(|x| x.1).unwrap_or("") {
        "exe" | "dll" | "sys" | "msi" | "msix" | "com" => 0,
        "cache" => 1,
        "mov" | "mp4" | "avi" | "mkv" | "webm" | "wmv" | "m4v" => 2,
        "pdf" | "txt" | "docx" | "doc" | "odt" | "xlsx" | "xls" | "pptx" | "md" | "rtf" => 3,
        _ => 4,
    }
}
#[derive(Default)]
pub(super) struct Summary {
    folders: Vec<(String, u64)>,
    groups: [u64; 5],
    stats: [(usize, u64); 4],
    unavailable: usize,
}
#[derive(Clone, Debug)]
pub(super) enum Focus {
    Folder(String),
    Category(usize),
}
impl Focus {
    pub fn accepts(&self, row: &Row) -> bool {
        !row.dir()
            && row.delta() > 0
            && match self {
                Self::Folder(p) => Path::new(&row.path).parent() == Some(Path::new(p)),
                Self::Category(i) => category(&row.path) == *i,
            }
    }
    pub fn caption(&self, r: bool) -> String {
        let name = match self {
            Self::Folder(p) => p.as_str(),
            Self::Category(i) => names(r)[*i],
        };
        format!("{}: {name}", tr!(r, "Прирост", "Growth"))
    }
}
enum Pick {
    Growth(Focus),
    Kind(usize),
}
impl Summary {
    fn collect(rows: &[Row]) -> Self {
        let mut out = Self::default();
        let mut dirs = HashMap::<&str, u64>::new();
        for row in rows {
            if row.dir() {
                continue;
            }
            let k = row.kind();
            if k >= 7 {
                out.unavailable += 1;
                continue;
            }
            if !(2..=5).contains(&k) {
                continue;
            }
            let n = row.delta().unsigned_abs();
            out.stats[k - 2].0 += 1;
            out.stats[k - 2].1 += n;
            if row.delta() > 0 {
                out.groups[category(&row.path)] += n;
                if let Some(dir) = Path::new(&row.path).parent().and_then(Path::to_str) {
                    *dirs.entry(dir).or_default() += n;
                }
            }
        }
        let mut ranking: Vec<_> = dirs.into_iter().collect();
        ranking.sort_unstable_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        out.folders = ranking
            .into_iter()
            .take(5)
            .map(|(p, n)| (p.to_owned(), n))
            .collect();
        out
    }
}
fn text(p: &egui::Painter, x: f32, y: f32, align: Align2, s: impl ToString, sz: f32, c: Col) {
    p.text(
        pos2(x, y),
        align,
        s.to_string(),
        FontId::proportional(sz),
        c,
    );
}
fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}
fn panel(p: &egui::Painter, b: Rect, name: &str) {
    p.rect(b, 0., CARD, Stroke::new(1_f32, EDGE), StrokeKind::Inside);
    p.hline(b.x_range(), b.top() + 34., Stroke::new(1_f32, EDGE));
    text(
        p,
        b.left() + 14.,
        b.top() + 17.,
        Align2::LEFT_CENTER,
        name,
        14.,
        INK,
    )
}
fn part(weights: &[u64; 5], fraction: f64) -> Option<usize> {
    let total = weights.iter().sum::<u64>();
    let point = fraction * total as f64;
    let mut acc = 0;
    weights.iter().position(|v| {
        acc += v;
        point < acc as f64
    })
}
fn angle(v: egui::Vec2) -> f64 {
    (v.x.atan2(-v.y) / std::f32::consts::TAU).rem_euclid(1.) as f64
}
fn amount(n: u64) -> String {
    size(n).replace(".0 ", " ")
}
impl Summary {
    fn draw(&self, ui: &mut Ui, a: &Snap, b: &Snap, r: bool) -> Option<Pick> {
        const L: Align2 = Align2::LEFT_CENTER;
        const R: Align2 = Align2::RIGHT_CENTER;
        const C: Align2 = Align2::CENTER_CENTER;
        let mut pick = None;
        let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), 554.), Sense::hover());
        let p = ui.painter().clone();
        let (x, y, w) = (area.left(), area.top(), area.width());
        let tip = tr!(r, "Показать файлы", "Show files");
        panel(
            &p,
            rect(x, y, w, 112.),
            tr!(r, "Занято на диске", "Disk usage"),
        );
        let mut used = [0; 2];
        for (i, s) in [a, b].iter().enumerate() {
            let yy = y + 55. + i as f32 * 32.;
            let n = s.capacity.saturating_sub(s.free);
            used[i] = n;
            text(
                &p,
                x + 16.,
                yy,
                L,
                tr!(r, ["Было", "Стало"], ["Before", "After"])[i],
                12.,
                INK,
            );
            let bar = rect(x + 105., yy - 11., w - 510., 22.);
            p.rect_filled(bar, 0., BASE);
            p.rect_filled(
                rect(
                    bar.left(),
                    bar.top(),
                    bar.width() * (n as f64 / s.capacity.max(1) as f64) as f32,
                    22.,
                ),
                0.,
                if i == 0 {
                    Col::from_rgb(40, 119, 210)
                } else {
                    BLUE
                },
            );
            text(
                &p,
                x + w - 188.,
                yy,
                R,
                format!("{} / {}", amount(n), amount(s.capacity)),
                10.,
                INK,
            );
        }
        let d = used[1] as i128 - used[0] as i128;
        let change = format!(
            "{}{}",
            if d < 0 {
                "-"
            } else if d > 0 {
                "+"
            } else {
                ""
            },
            amount(d.unsigned_abs() as u64)
        );
        text(
            &p,
            x + w - 92.,
            y + 59.,
            C,
            &change,
            (164. / change.len() as f32).min(21.),
            if d > 0 {
                HOT
            } else if d < 0 {
                MINT
            } else {
                INK
            },
        );
        text(
            &p,
            x + w - 92.,
            y + 88.,
            C,
            tr!(r, "Изменение", "Change"),
            11.,
            SUB,
        );
        let mid = y + 122.;
        let left = ((w - 10.) * 0.52).floor();
        let right = x + left + 10.;
        let rw = w - left - 10.;
        panel(
            &p,
            rect(x, mid, left, 216.),
            tr!(r, "Рост по папкам", "Growth by folder"),
        );
        panel(
            &p,
            rect(right, mid, rw, 216.),
            tr!(r, "Рост по категориям", "Growth by category"),
        );
        if self.folders.is_empty() {
            text(
                &p,
                x + 18.,
                mid + 100.,
                L,
                tr!(r, "Нет прироста", "No growth"),
                12.,
                SUB,
            )
        }
        for (i, (path, n)) in self.folders.iter().enumerate() {
            let yy = mid + 55. + i as f32 * 35.;
            let row = rect(x + 6., yy - 16., left - 12., 32.);
            let resp = ui
                .interact(row, ui.id().with(("folder", i)), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(format!("{path}\n{tip}"));
            if resp.hovered() {
                p.rect(row, 0., BASE, Stroke::new(1_f32, SKY), StrokeKind::Inside);
            }
            if resp.clicked() {
                pick = Some(Pick::Growth(Focus::Folder(path.clone())))
            }
            pixel::sprite(
                &p,
                pos2(x + 23., yy),
                pixel::FOLDER,
                2.,
                Col::from_rgb(255, 211, 74),
            );
            let name = Path::new(path)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or(path);
            let start = left * 0.44;
            text(
                &p,
                x + 40.,
                yy,
                L,
                short_path(name, ((start - 48.) / 11.) as usize),
                11.,
                INK,
            );
            let width = left - start - 142.;
            p.rect_filled(rect(x + start, yy - 8., width, 16.), 0., BASE);
            p.rect_filled(
                rect(
                    x + start,
                    yy - 8.,
                    (width * (*n as f32 / self.folders[0].1 as f32)).max(2.),
                    16.,
                ),
                0.,
                if resp.hovered() { SKY } else { BLUE },
            );
            text(
                &p,
                x + left - 14.,
                yy,
                R,
                format!("+{}", amount(*n)),
                11.,
                HOT,
            );
        }
        let total = self.groups.iter().sum::<u64>();
        let radius = ((rw - 214.) / 2.).clamp(54., 78.);
        let center = pos2(right + radius + 13., mid + 125.);
        let mut hover = None;
        let ring = ui.interact(
            Rect::from_center_size(center, vec2(radius * 2., radius * 2.)),
            ui.id().with("ring"),
            Sense::click(),
        );
        if let Some(pos) = ring.hover_pos() {
            let v = pos - center;
            if (radius * 0.60..=radius).contains(&v.length()) {
                if let Some(i) = part(&self.groups, angle(v)) {
                    hover = Some(i);
                    if ring.clicked() {
                        pick = Some(Pick::Growth(Focus::Category(i)))
                    }
                    ring.on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text(format!(
                            "{} · {}\n{tip}",
                            names(r)[i],
                            amount(self.groups[i])
                        ));
                }
            }
        }
        let lx = center.x + radius + 14.;
        for (i, &n) in self.groups.iter().enumerate() {
            let yy = mid + 55. + i as f32 * 35.;
            let row = rect(lx, yy - 15., right + rw - lx - 6., 30.);
            if n > 0 {
                let resp = ui
                    .interact(row, ui.id().with(("legend", i)), Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(format!("{}\n{tip}", amount(n)));
                if resp.hovered() {
                    hover = Some(i)
                }
                if resp.clicked() {
                    pick = Some(Pick::Growth(Focus::Category(i)))
                }
            }
            if hover == Some(i) {
                p.rect_filled(row, 0., BASE);
            }
            p.rect_filled(rect(lx + 4., yy - 6., 12., 12.), 0., COLORS[i]);
            text(
                &p,
                lx + 24.,
                yy,
                L,
                names(r)[i],
                11.,
                if n > 0 { INK } else { SUB },
            );
            text(
                &p,
                right + rw - 13.,
                yy,
                R,
                format!("{:.0}%", 100. * n as f64 / total.max(1) as f64),
                11.,
                INK,
            );
        }
        for dy in -26..26 {
            for dx in -26..26 {
                let step = radius / 26.;
                let v = vec2(dx as f32 + 0.5, dy as f32 + 0.5) * step;
                if (radius * 0.6..=radius).contains(&v.length()) {
                    let color = part(&self.groups, angle(v))
                        .map(|k| {
                            if hover.is_some() && hover != Some(k) {
                                COLORS[k].gamma_multiply(0.45)
                            } else {
                                COLORS[k]
                            }
                        })
                        .unwrap_or(BASE);
                    p.rect_filled(
                        Rect::from_center_size(center + v, vec2(step + 0.25, step + 0.25)),
                        0.,
                        color,
                    );
                }
            }
        }
        let value = amount(hover.map_or(total, |i| self.groups[i]));
        text(
            &p,
            center.x,
            center.y,
            C,
            &value,
            (radius * 1.1 / value.len() as f32).min(12.),
            INK,
        );
        let bottom = y + 348.;
        panel(
            &p,
            rect(x, bottom, w, 206.),
            tr!(r, "Изменения файлов", "File changes"),
        );
        let cols = [(x + 16., L), (x + w * 0.68, R), (x + w - 18., R)];
        for (i, h) in tr!(
            r,
            ["Статус", "Файлов", "Объём"],
            ["Status", "Files", "Size"]
        )
        .iter()
        .enumerate()
        {
            text(&p, cols[i].0, bottom + 51., cols[i].1, h, 11., SUB)
        }
        for (i, &(count, n)) in self.stats.iter().enumerate() {
            let yy = bottom + 83. + i as f32 * 34.;
            let row = rect(x + 1., yy - 16., w - 2., 32.);
            let plus = i % 2 == 0;
            let color = if plus { HOT } else { MINT };
            if count > 0 {
                let resp = ui
                    .interact(row, ui.id().with(("status", i)), Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(tip);
                if resp.hovered() {
                    p.rect_filled(row, 0., BASE);
                }
                if resp.clicked() {
                    pick = Some(Pick::Kind(i + 2))
                }
            }
            p.hline(
                row.x_range(),
                yy - 17.,
                Stroke::new(1_f32, Col::from_rgb(40, 69, 105)),
            );
            let icon = [
                [
                    "...#...", "...#...", "...#...", "#######", "...#...", "...#...", "...#...",
                ],
                [
                    ".......", ".......", ".......", "#######", ".......", ".......", ".......",
                ],
                [
                    "...#...", "..###..", ".#####.", "##.#.##", "...#...", "...#...", "...#...",
                ],
                [
                    "...#...", "...#...", "...#...", "##.#.##", ".#####.", "..###..", "...#...",
                ],
            ][i];
            pixel::sprite(&p, pos2(x + 23., yy), &icon, 2., color);
            text(
                &p,
                x + 44.,
                yy,
                L,
                tr!(
                    r,
                    ["Новые", "Исчезли", "Увеличились", "Уменьшились"],
                    ["New", "Removed", "Grew", "Shrank"]
                )[i],
                12.,
                INK,
            );
            text(&p, cols[1].0, yy, R, count, 12., INK);
            text(
                &p,
                cols[2].0,
                yy,
                R,
                format!(
                    "{}{}",
                    if n == 0 {
                        ""
                    } else if plus {
                        "+"
                    } else {
                        "-"
                    },
                    amount(n)
                ),
                12.,
                color,
            );
        }
        pick
    }
}

impl App {
    pub(super) fn comparison_tabs(&mut self, ui: &mut Ui) {
        let r = self.ru;
        let a = self.a.as_ref().unwrap();
        let b = self.b.as_ref().unwrap();
        let title = format!(
            "{}  /  {}    ·    {}",
            self.display_name(a),
            self.display_name(b),
            b.roots
        );
        let mismatch = different_access(a, b);
        ui.horizontal(|ui| {
            let width = ui.available_width() - 175.;
            ui.allocate_ui_with_layout(
                vec2(width, 36.),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.set_width(width);
                    ui.add(egui::Label::new(Text::new(&title).color(SKY)).truncate())
                        .on_hover_text(&title);
                },
            );
            if button(ui, Icon::Export, tr!(r, "Экспорт", "Export"))
                .on_hover_text(tr!(
                    r,
                    "Экспорт текущей выборки вкладки «Файлы».",
                    "Export the current Files selection."
                ))
                .clicked()
            {
                self.export_from = self.page;
                self.page = 3;
                self.generate();
            }
        });
        ui.horizontal(|ui| {
            for (page, icon, title) in [
                (2, Icon::Files, tr!(r, "Файлы", "Files")),
                (4, Icon::Map, tr!(r, "Карта диска", "Space map")),
                (6, Icon::Chart, tr!(r, "Аналитика", "Analytics")),
            ] {
                if controls::tab(ui, icon, title, self.page == page).clicked() && self.page != page
                {
                    self.page = page;
                    if page == 4 {
                        self.map()
                    }
                }
            }
        });
        if mismatch {
            access_warning(ui, r)
        }
    }
    fn choose(&mut self, pick: Pick) {
        self.focus = None;
        self.query.clear();
        self.scope.clear();
        self.sort = 0;
        self.min = 0;
        self.typ = 2;
        self.kind = match pick {
            Pick::Kind(k) => k,
            Pick::Growth(f) => {
                self.focus = Some(f);
                1
            }
        };
        self.page = 2;
        self.filter();
    }
    pub(super) fn analytics(&mut self, ui: &mut Ui) {
        let data = self
            .summary
            .get_or_insert_with(|| Summary::collect(&self.rows));
        let r = self.ru;
        let pick=egui::ScrollArea::vertical().id_salt("analytics").show(ui,|ui|{
            let pick=data.draw(ui,self.a.as_ref().unwrap(),self.b.as_ref().unwrap(),r);
            let note=tr!(r,"Рост учитывает новые файлы и увеличение размера без вычета удалений.","Growth counts new files and size increases before deletions.");
            ui.add(egui::Label::new(Text::new(note).color(SUB)).wrap()).on_hover_text(tr!(r,
                "Каждая папка учитывает только свои файлы. Категории определяются по пути и расширению. Графики охватывают всё сравнение.",
                "Folders count direct files only. Categories use paths and extensions. Charts cover the full comparison."));
            if data.unavailable>0{
                ui.colored_label(HOT,format!("{}: {}",tr!(r,"Исключено недоступных файлов","Unavailable files excluded"),data.unavailable));
            }
            pick
        }).inner;
        if let Some(action) = pick {
            self.choose(action)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn file(path: &str, before: Option<u64>, after: Option<u64>) -> Row {
        let item = |size| Item {
            size,
            ..Default::default()
        };
        Row {
            path: path.into(),
            a: before.map(item),
            b: after.map(item),
            ..Default::default()
        }
    }
    #[test]
    fn dashboard_clicks() {
        let data = Summary::collect(&[file(r"C:\Cache\test", None, Some(500))]);
        let click = |x, y| {
            let ctx = egui::Context::default();
            let pos = pos2(x, y);
            let mut action = None;
            for frame in 0..3 {
                let mut input = egui::RawInput::default();
                input.screen_rect = Some(rect(0., 0., 1000., 650.));
                input.events.push(egui::Event::PointerMoved(pos));
                if frame > 0 {
                    input.events.push(egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed: frame == 1,
                        modifiers: Default::default(),
                    });
                }
                let _ = ctx.run(input, |ctx| {
                    egui::CentralPanel::default()
                        .frame(egui::Frame::NONE)
                        .show(ctx, |ui| {
                            action = data.draw(ui, &Snap::default(), &Snap::default(), true);
                        });
                });
            }
            action
        };
        assert!(matches!(
            click(120., 177.),
            Some(Pick::Growth(Focus::Folder(_)))
        ));
        assert!(matches!(
            click(675., 247.),
            Some(Pick::Growth(Focus::Category(1)))
        ));
        assert!(matches!(
            click(800., 212.),
            Some(Pick::Growth(Focus::Category(1)))
        ));
        assert!(matches!(click(60., 431.), Some(Pick::Kind(2))));
        assert!(click(60., 465.).is_none());
    }
    #[test]
    fn groups_drill_down() {
        let mut app = App::default();
        let mut unknown = file(r"C:\Cache\skip", None, Some(500));
        unknown.unavailable = 7;
        let mut folder = file(r"C:\Cache", None, Some(200));
        folder.b.as_mut().unwrap().attr = 16;
        app.rows = vec![
            file(r"C:\Cache\a.exe", None, Some(10)),
            file(r"C:\Cache\b", Some(2), Some(8)),
            file(r"C:\Cache\sub\c", Some(10), Some(5)),
            file(r"C:\d.txt", Some(40), None),
            file(r"C:\v.mp4", None, Some(4)),
            unknown,
            folder,
        ];
        let data = Summary::collect(&app.rows);
        assert_eq!(data.groups, [0, 16, 4, 0, 0]);
        assert_eq!(data.stats, [(2, 14), (1, 40), (1, 6), (1, 5)]);
        assert_eq!(data.unavailable, 1);
        assert_eq!(part(&data.groups, 0.), Some(1));
        assert_eq!(part(&data.groups, 0.9), Some(2));
        assert_eq!(part(&[0; 5], 0.), None);
        app.choose(Pick::Growth(Focus::Folder(data.folders[0].0.clone())));
        assert_eq!(app.shown, [0, 1]);
        app.choose(Pick::Growth(Focus::Category(2)));
        assert_eq!(app.shown, [4]);
        for k in 2..=5 {
            app.choose(Pick::Kind(k));
            assert_eq!(app.shown.len(), data.stats[k - 2].0);
            assert!(app.shown.iter().all(|&i| app.rows[i].kind() == k));
        }
    }
}
