#![cfg_attr(not(test), windows_subsystem = "windows")]
mod controls;
mod labels;
use controls::{button, filter_box, Icon};
mod pixel;
mod report;

use diskdiff::*;
use eframe::egui::{self, Color32 as Col, RichText as Text, Ui};
use report::*;
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering::*},
        Arc,
    },
    thread::{self, JoinHandle},
    time::Instant,
};
const SKY: Col = Col::from_rgb(56, 189, 248);
const BLUE: Col = Col::from_rgb(22, 139, 255);
const HOVER: Col = Col::from_rgb(56, 163, 255);
const BASE: Col = Col::from_rgb(11, 18, 32);
const CARD: Col = Col::from_rgb(22, 35, 56);
const INK: Col = Col::from_rgb(245, 247, 250);
const SUB: Col = Col::from_rgb(160, 174, 192);
fn short_path(path: &str, limit: usize) -> String {
    if path.chars().count() <= limit {
        return path.to_owned();
    }
    let tail = path
        .chars()
        .rev()
        .take(limit.saturating_sub(4))
        .collect::<Vec<_>>();
    format!(
        "{}…{}",
        path.chars().take(3).collect::<String>(),
        tail.into_iter().rev().collect::<String>()
    )
}
fn snapshot_caption(title: &str, source: &str, width: f32) -> String {
    let complete = format!("{source} | {title}");
    if complete.chars().count() <= ((width - 46.) / 12.) as usize {
        return complete;
    }
    let prefix = source.split_whitespace().next().unwrap_or("");
    format!("{prefix} {title}")
}
fn aligned(ui: &mut Ui, w: f32, h: f32, label: &str, pt: f32, col: Col, right: bool) {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::hover());
    let g = egui::WidgetText::from(Text::new(label).size(pt).color(col)).into_galley(
        ui,
        Some(egui::TextWrapMode::Truncate),
        w,
        egui::TextStyle::Body,
    );
    let x = if right {
        rect.right() - g.size().x
    } else {
        rect.left()
    };
    ui.painter()
        .galley(egui::pos2(x, rect.center().y - g.size().y / 2.), g, col);
    resp.on_hover_text(label);
}
fn baseline_star(ui: &mut Ui, pinned: bool, hint: &str) -> bool {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(30., 30.), egui::Sense::click());
    let response = response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(hint);
    response
        .widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, pinned, hint));
    let center = rect.center();
    let hover = response.hovered() || response.has_focus();
    if hover {
        ui.painter()
            .rect_filled(rect, 6., Col::from_rgb(34, 68, 106));
    }
    let color = if pinned {
        Col::from_rgb(255, 201, 72)
    } else if hover {
        SKY
    } else {
        SUB
    };
    pixel::sprite(
        ui.painter(),
        center,
        if pinned { pixel::STAR } else { pixel::OUTLINE },
        2.,
        color,
    );
    response.clicked()
}
fn elapsed_text(ms: u64) -> String {
    format!(
        "{:02}:{:02}:{:02}.{:03}",
        ms / 3600000,
        ms / 60000 % 60,
        ms / 1000 % 60,
        ms % 1000
    )
}
fn hand_off(admin: bool, attempted: bool, launch: impl FnOnce() -> isize) -> bool {
    !admin && !attempted && launch() > 32
}

const RETRY_FLAG: &str = "--elevation-attempted";

fn request_elevation() -> isize {
    use std::{os::windows::ffi::OsStrExt, ptr::null};
    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteW(
            hwnd: isize,
            verb: *const u16,
            file: *const u16,
            args: *const u16,
            directory: *const u16,
            show: i32,
        ) -> isize;
    }
    let Ok(path) = std::env::current_exe() else {
        return 0;
    };
    let exe: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
    let verb: Vec<_> = "runas".encode_utf16().chain([0]).collect();
    let args: Vec<_> = RETRY_FLAG.encode_utf16().chain([0]).collect();
    // Only the fixed retry marker is passed to the elevated process.
    unsafe { ShellExecuteW(0, verb.as_ptr(), exe.as_ptr(), args.as_ptr(), null(), 1) }
}

#[test]
fn elevation_fallback() {
    assert!(!hand_off(false, false, || 5));
    assert!(!hand_off(false, false, || 0));
    assert!(hand_off(false, false, || 33));
    assert!(!hand_off(true, false, || panic!("already elevated")));
    assert!(!hand_off(false, true, || panic!("second prompt")));
}

fn main() -> eframe::Result<()> {
    let attempted = std::env::args_os().skip(1).any(|a| a == RETRY_FLAG);
    if hand_off(admin(), attempted, request_elevation) {
        return Ok(());
    }
    eframe::run_native(
        "DiskDiff",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_icon(
                    eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png"))
                        .unwrap(),
                )
                .with_inner_size([1160., 780.])
                .with_min_inner_size([890., 580.]),
            ..Default::default()
        },
        Box::new(|cc| {
            let mut style = (*cc.egui_ctx.style()).clone();
            style.spacing.interact_size.y = 36.;
            style.spacing.item_spacing = egui::vec2(10., 10.);
            style.spacing.button_padding = egui::vec2(12., 8.);
            style.visuals = egui::Visuals::dark();

            style.visuals.panel_fill = BASE;
            style.visuals.window_fill = CARD;
            style.visuals.extreme_bg_color = Col::from_rgb(13, 25, 43);
            style.visuals.faint_bg_color = CARD;
            style.visuals.selection.bg_fill = Col::from_rgb(18, 76, 144);
            style.visuals.selection.stroke = egui::Stroke::new(1_f32, SKY);
            style.visuals.hyperlink_color = SKY;
            style.visuals.widgets.noninteractive.fg_stroke.color = INK;
            style.visuals.widgets.noninteractive.bg_stroke.color = Col::from_rgb(45, 64, 90);
            style.visuals.widgets.inactive.bg_fill = CARD;
            style.visuals.widgets.inactive.weak_bg_fill = Col::from_rgb(32, 50, 76);
            style.visuals.widgets.inactive.fg_stroke.color = INK;
            style.visuals.widgets.hovered.bg_fill = Col::from_rgb(34, 68, 106);
            style.visuals.widgets.hovered.weak_bg_fill = Col::from_rgb(34, 68, 106);
            style.visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1_f32, HOVER);
            style.visuals.widgets.active.weak_bg_fill = Col::from_rgb(20, 78, 149);
            for w in [
                &mut style.visuals.widgets.inactive,
                &mut style.visuals.widgets.hovered,
                &mut style.visuals.widgets.active,
            ] {
                w.corner_radius = egui::CornerRadius::ZERO;
            }
            pixel::install(&cc.egui_ctx, &mut style);
            cc.egui_ctx.set_style(style);
            let mut app = App::new();
            let logo =
                eframe::icon_data::from_png_bytes(include_bytes!("../assets/logo.png")).unwrap();
            app.logo = Some(cc.egui_ctx.load_texture(
                "DiskDiff",
                egui::ColorImage::from_rgba_unmultiplied([128, 128], &logo.rgba),
                Default::default(),
            ));
            Ok(Box::new(app))
        }),
    )
}
fn primary(ui: &mut Ui, label: &str) -> bool {
    ui.scope(|ui| {
        ui.visuals_mut().widgets.inactive.weak_bg_fill = BLUE;
        ui.visuals_mut().widgets.hovered.weak_bg_fill = HOVER;
        ui.visuals_mut().widgets.active.weak_bg_fill = Col::from_rgb(0, 105, 212);
        ui.add(
            egui::Button::new(Text::new(label).color(Col::WHITE).size(14.))
                .min_size(egui::vec2(0., 36.)),
        )
        .clicked()
    })
    .inner
}
const LIMITS: [Option<usize>; 5] = [None, Some(100), Some(1000), Some(10000), Some(50000)];
const PREVIEW_ROWS: usize = 200;
fn pick(ui: &mut Ui, id: &str, value: &mut usize, labels: &[&str]) {
    egui::ComboBox::from_id_salt(id)
        .selected_text(labels[*value])
        .show_ui(ui, |ui| {
            for (i, label) in labels.iter().enumerate() {
                ui.selectable_value(value, i, *label);
            }
        });
}
macro_rules! tr {
    ($r:expr,$a:expr,$b:expr) => {
        if $r {
            $a
        } else {
            $b
        }
    };
}
fn access_warning(ui: &mut Ui, r: bool) {
    ui.add(egui::Label::new(Text::new(tr!(r,"Снимки созданы с разными правами доступа. Размеры папок могут отличаться из-за пропусков.","Access levels differ. Skipped paths may affect folder totals.")).color(Col::LIGHT_YELLOW)).wrap());
}
mod analytics;
mod counter;
mod skipped;
use counter::Counter;
#[derive(Default)]
struct App {
    summary: Option<analytics::Summary>,
    focus: Option<analytics::Focus>,
    export_from: u8,
    limited: bool,
    number: u64,
    counter: Counter,
    font_info: bool,
    logo: Option<egui::TextureHandle>,
    home: PathBuf,
    folder: PathBuf,
    ru: bool,
    msg: String,
    star: String,
    lib: Vec<Snap>,
    sources: Vec<String>,
    display_names: Vec<String>,
    before: usize,
    after: usize,
    page: u8,
    pending_delete: Option<usize>,
    skipped: skipped::Log,
    name: String,
    note: String,
    roots: Vec<String>,
    edit: Option<usize>,
    task: Option<JoinHandle<std::io::Result<Option<Vec<Row>>>>>,
    stop: Arc<AtomicBool>,
    count: Arc<AtomicUsize>,
    started: Option<Instant>,
    a: Option<Snap>,
    b: Option<Snap>,
    rows: Vec<Row>,
    shown: Vec<usize>,
    query: String,
    kind: usize,
    typ: usize,
    min: usize,
    sort: usize,
    scope: String,
    selected: Option<usize>,
    format: usize,
    privacy: usize,
    limit: usize,
    preview: String,
    mode: usize,
    tiles: Vec<(String, u64)>,
}
impl App {
    fn new() -> Self {
        let home = std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .to_owned();
        let mut app = Self::default();
        match Counter::settings(&home) {
            Ok((folder, ru)) => {
                app.folder = folder;
                app.ru = ru;
            }
            Err(e) => {
                app.folder = home.join("Snapshots");
                app.msg = e.to_string();
            }
        }
        app.home = home;
        app.limited = !admin();
        app.privacy = 1;
        app.refresh();
        app
    }
    fn save(&mut self) {
        if let Err(e) = Counter::save_settings(&self.home, &self.folder, self.ru) {
            self.msg = e.to_string()
        }
    }
    fn refresh(&mut self) {
        self.page = 0;
        self.rows = vec![];
        self.shown = vec![];
        self.preview.clear();
        self.lib.clear();
        self.star = fs::read_to_string(self.folder.join("baseline.txt")).unwrap_or_default();
        if self.folder.exists() {
            match fs::read_dir(&self.folder) {
                Ok(files) => {
                    for f in files.flatten() {
                        if f.path().extension().is_some_and(|x| x == "ddsnap") {
                            match Snap::load(&f.path()) {
                                Ok(s) => self.lib.push(s),
                                Err(e) => self.msg = e.to_string(),
                            }
                        }
                    }
                }
                Err(e) => self.msg = e.to_string(),
            }
        }
        self.lib.sort_by(|x, y| y.time.cmp(&x.time));
        self.sources = self.lib.iter().map(labels::source).collect();
        if !self.home.as_os_str().is_empty() {
            match Counter::init(&self.home, &self.lib) {
                Ok(state) => self.counter = state,
                Err(e) => self.msg = e.to_string(),
            }
        }
        self.display_names = self.lib.iter().map(|s| self.counter.display(s)).collect();
        self.after = 0;
        self.before = self
            .lib
            .iter()
            .position(|s| s.file.ends_with(&self.star) && !self.star.is_empty())
            .unwrap_or(1)
            .min(self.lib.len().saturating_sub(1));
    }
    fn begin(&mut self) {
        self.stop = Default::default();
        self.count = Default::default();
        self.started = Some(Instant::now());
        self.msg.clear();
    }
    fn display_name(&self, s: &Snap) -> String {
        self.lib
            .iter()
            .position(|x| x.file == s.file)
            .and_then(|i| self.display_names.get(i))
            .cloned()
            .unwrap_or_else(|| s.name.clone())
    }
    fn open(&mut self, cmp: bool) {
        let a = cmp.then(|| self.lib[self.before].clone());
        let b = self.lib[self.after].clone();
        if a.as_ref()
            .is_some_and(|x| x.file == b.file || x.volumes != b.volumes || x.roots != b.roots)
        {
            self.msg = tr!(
                self.ru,
                "Выберите два разных снимка одних и тех же дисков или папки.",
                "Choose different snapshots of identical sources"
            )
            .into();
            return;
        }
        self.a = a.clone();
        self.b = Some(b.clone());
        self.begin();
        let stop = self.stop.clone();
        self.task = Some(thread::spawn(move || {
            compare(a.as_ref(), &b, &stop).map(Some)
        }));
    }
    fn remove_snapshot(&mut self, i: usize) -> std::io::Result<()> {
        let snap = &self.lib[i];
        let path = &snap.file;
        if path.parent() != Some(&self.folder)
            || path.extension().and_then(|x| x.to_str()) != Some("ddsnap")
            || fs::symlink_metadata(path)?.file_type().is_symlink()
        {
            return Err(std::io::Error::other("Invalid snapshot path"));
        }
        let current = Snap::load(path)?;
        if current.time != snap.time || current.name != snap.name || current.roots != snap.roots {
            return Err(std::io::Error::other(tr!(
                self.ru,
                "Снимок изменён. Обновите список.",
                "Snapshot changed. Reload the library."
            )));
        }
        fs::remove_file(path)?;
        if !self.star.is_empty() && path.ends_with(&self.star) {
            let _ = fs::remove_file(self.folder.join("baseline.txt"));
        }
        self.refresh();
        Ok(())
    }
    fn library(&mut self, ui: &mut Ui) {
        let r = self.ru;
        ui.horizontal(|ui|{
            if ui.button(tr!(r,"Папка снимков…","Storage folder…")).on_hover_text(tr!(r,"Выберите папку для хранения и просмотра снимков. Существующие снимки останутся на месте.","Choose where to read and save snapshots. Existing files stay in place.")).clicked(){
                if let Some(f)=rfd::FileDialog::new().pick_folder(){self.folder=f;self.save();self.refresh();}
            }
            ui.add(egui::Label::new(Text::new(self.folder.display().to_string()).color(SUB)).truncate()).on_hover_text(self.folder.display().to_string());
        });
        if self.lib.is_empty() {
            ui.add_space(90.);
            ui.vertical_centered(|ui| {
                ui.heading(tr!(r, "Снимков пока нет", "No snapshots yet"));
                ui.label(tr!(
                    r,
                    "Нажмите «Создать снимок» и выберите диски или папку.",
                    "Select New snapshot and choose drives or a folder."
                ));
            });
            return;
        }
        if self.lib.len() > 1 {
            let width = ((ui.available_width() - 184.) / 2.).floor();
            ui.horizontal(|ui| {
                for (id, title, idx) in [
                    (
                        "before",
                        tr!(r, "Исходный снимок", "Original snapshot"),
                        &mut self.before,
                    ),
                    (
                        "after",
                        tr!(r, "Сравниваемый снимок", "Comparison snapshot"),
                        &mut self.after,
                    ),
                ] {
                    ui.allocate_ui_with_layout(
                        egui::vec2(width, 64.),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.set_width(width);
                            ui.colored_label(SUB, title);
                            let chosen = &self.display_names[*idx];
                            egui::ComboBox::from_id_salt(id)
                                .width(width)
                                .truncate()
                                .selected_text(
                                    Text::new(snapshot_caption(chosen, &self.sources[*idx], width))
                                        .size(12.),
                                )
                                .show_ui(ui, |ui| {
                                    for (i, s) in self.lib.iter().enumerate() {
                                        ui.selectable_value(
                                            idx,
                                            i,
                                            Text::new(snapshot_caption(
                                                &self.display_names[i],
                                                &self.sources[i],
                                                width,
                                            ))
                                            .size(12.),
                                        )
                                        .on_hover_text(labels::choice(s, &self.sources[i]));
                                    }
                                });
                        },
                    );
                }
                ui.vertical(|ui| {
                    ui.colored_label(SUB, " ");
                    let a = &self.lib[self.before];
                    let b = &self.lib[self.after];
                    let valid = a.file != b.file && a.roots == b.roots && a.volumes == b.volumes;
                    if ui
                        .add_enabled_ui(valid, |ui| {
                            button(ui, Icon::Compare, tr!(r, "Сравнить", "Compare"))
                        })
                        .inner
                        .on_disabled_hover_text(tr!(
                            r,
                            "Выберите два разных снимка одного источника.",
                            "Select two different snapshots of the same source."
                        ))
                        .clicked()
                    {
                        self.open(true)
                    }
                });
            });
        }
        if self.lib.len() > 1 && different_access(&self.lib[self.before], &self.lib[self.after]) {
            access_warning(ui, r);
        }
        ui.separator();
        let max = self.lib.iter().map(|s| s.bytes).max().unwrap_or(1).max(1);
        egui::ScrollArea::vertical().id_salt("library").auto_shrink([false,false]).show(ui,|ui|{
            let width=ui.available_width().min(ui.clip_rect().right()-ui.cursor().left());
            for i in 0..self.lib.len(){
                let s=self.lib[i].clone();
                let file=s.file.file_name().unwrap().to_string_lossy().to_string();
                let pinned=self.star==file;
                let tip=tr!(r,"Основной снимок автоматически выбирается исходным для сравнения. Его можно заменить в любой момент.","The baseline is preselected for comparisons. You can change it at any time.");
                let card=egui::Frame::new().fill(CARD).stroke(egui::Stroke::new(1_f32,Col::from_rgb(40,86,136))).corner_radius(0.).inner_margin(15.).show(ui,|ui|{
                    let inner=width-32.;
                    ui.set_width(inner);
                    ui.horizontal(|ui|{
                        let action=if pinned{tr!(r,"Основной снимок","Baseline")}else{tr!(r,"Сделать основным","Set baseline")};
                        if baseline_star(ui,pinned,&format!("{action}. {tip}")) && !pinned {
                            match fs::write(self.folder.join("baseline.txt"),&file){
                                Ok(())=>{self.star=file;self.before=i;if self.after==i&&self.lib.len()>1{self.after=if i==0{1}else{0}}}
                                Err(e)=>self.msg=e.to_string()
                            }
                        }
                        let source=&self.sources[i];
                        let width=(ui.painter().layout_no_wrap(source.clone(),egui::FontId::proportional(16.),SKY).size().x.ceil()+2.).min(inner*0.42);
                        aligned(ui,width,26.,source,16.,SKY,false);
                        aligned(ui,inner-214.-width,26.,&self.display_names[i],14.,INK,false);
                        aligned(ui,154.,26.,&size(s.bytes),15.,INK,true);
                    });
                    let mut created=format!("{}: {}",tr!(r,"Дата создания","Created"),date(&s));
                    if let Some(ms)=s.duration_ms{created+=&format!("   ·   {} {}",tr!(r,"Создан за","Created in"),labels::duration(ms,r));}
                    ui.colored_label(SUB,created);
                    let meta=format!("{} {} · {} {}",s.count,tr!(r,"записей","entries"),size(s.free),tr!(r,"свободно","free"));
                    if s.elevated==Some(false){ui.colored_label(Col::from_rgb(255,176,77),tr!(r,"Ограниченный доступ","Limited access")).on_hover_text(tr!(r,"Снимок создан без прав администратора.","Taken without administrator privileges."));}
                    ui.add(egui::Label::new(Text::new(&meta).color(SUB)).wrap()).on_hover_text(format!("{meta}\n{}: {}",tr!(r,"Размер снимка","Snapshot file"),size(s.file.metadata().map_or(0,|m|m.len()))));
                    pixel::meter(ui,inner,s.bytes as f32/max as f32).on_hover_text(tr!(r,"Объём файлов относительно самого большого снимка в списке.","File size relative to the largest snapshot listed."));
                    if !s.note.trim().is_empty(){ui.add(egui::Label::new(Text::new(&s.note).color(SUB)).truncate()).on_hover_text(&s.note);}
                    ui.horizontal_wrapped(|ui|{
                        for (links,label,count,color,tip) in [
                            (false,tr!(r,"Ошибки чтения","Read errors"),s.skip,Col::from_rgb(255,176,77),tr!(r,"Показать пути и причины ошибок чтения.","Show paths and read errors.")),
                            (true,tr!(r,"Пропущено ссылок","Skipped links"),s.links,SKY,tr!(r,"Показать ссылки и их назначения на момент сканирования.","Show links and their targets at scan time."))] {
                            if ui.button(Text::new(format!("{label}: {count}")).color(color)).on_hover_text(tip).clicked(){
                                match skipped::Log::load(&s,format!("{} | {} | {}",self.sources[i],self.display_names[i],date(&s)),links){
                                    Ok(log)=>{self.skipped=log;self.page=5;self.msg.clear();}
                                    Err(e)=>self.msg=e.to_string()
                                }
                            }
                        }
                    });
                    ui.horizontal(|ui|{
                        if ui.button(tr!(r,"Открыть","Open")).clicked(){self.after=i;self.open(false)}
                        if ui.button(tr!(r,"Изменить","Edit")).clicked(){self.name=self.display_names[i].clone();self.note=s.note.clone();self.edit=Some(i);self.page=1;self.msg.clear();}
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{
                            if button(ui,Icon::Trash,tr!(r,"Удалить","Delete")).on_hover_text(tr!(r,"Удалить только файл снимка","Delete only the snapshot file")).clicked(){self.pending_delete=Some(i);}
                        });
                    });
                });
                debug_assert!(card.response.rect.right()<=ui.clip_rect().right()+1.);
            }
        });
    }
    fn create(&mut self) {
        self.page = 1;
        self.edit = None;
        self.roots.clear();
        self.number = match Counter::load(&self.home).and_then(|state| state.next()) {
            Ok(n) => n,
            Err(e) => {
                self.page = 0;
                self.msg = e.to_string();
                return;
            }
        };
        self.name = labels::automatic(self.number, self.ru);
        self.note.clear();
    }
    fn form(&mut self, ui: &mut Ui) {
        ui.spacing_mut().text_edit_width = (ui.available_width() - 24.).min(600.);
        ui.spacing_mut().interact_size.y = 36.;
        let r = self.ru;
        ui.label(tr!(r, "Название", "Name"));
        ui.add(
            egui::TextEdit::singleline(&mut self.name)
                .min_size(egui::vec2(0., 36.))
                .vertical_align(egui::Align::Center),
        );
        ui.label(tr!(r, "Комментарий", "Note"));
        ui.add(
            egui::TextEdit::singleline(&mut self.note)
                .min_size(egui::vec2(0., 36.))
                .vertical_align(egui::Align::Center),
        );
        if let Some(i) = self.edit {
            ui.horizontal(|ui| {
                if primary(ui, tr!(r, "Сохранить", "Save")) {
                    if self.name.trim().is_empty() {
                        self.msg =
                            tr!(r, "Укажите название снимка.", "Enter a snapshot name.").into();
                        return;
                    }
                    let mut s = self.lib[i].clone();
                    s.name = self.name.clone();
                    s.note = self.note.clone();
                    match s.edit() {
                        Ok(_) => self.refresh(),
                        Err(e) => self.msg = e.to_string(),
                    }
                }
                if ui.button(tr!(r, "Отмена", "Cancel")).clicked() {
                    self.page = 0;
                    self.msg.clear();
                }
            });
            return;
        }
        ui.separator();
        ui.heading(tr!(r, "Источники", "Sources"));
        ui.horizontal_wrapped(|ui| {
            let mask = unsafe { GetLogicalDrives() };
            for i in 0..26 {
                if mask & (1 << i) == 0 {
                    continue;
                }
                let drive = format!("{}:\\", (b'A' + i) as char);
                if ui
                    .selectable_label(self.roots.contains(&drive), &drive)
                    .clicked()
                {
                    self.roots.retain(|p| p.len() == 3);
                    if self.roots.contains(&drive) {
                        self.roots.retain(|p| p != &drive)
                    } else {
                        self.roots.push(drive);
                        self.roots.sort()
                    }
                }
            }
            if ui.button(tr!(r, "Или папка…", "Or folder…")).clicked() {
                if let Some(p) = rfd::FileDialog::new().pick_folder() {
                    self.roots = vec![p.display().to_string()]
                }
            }
        });
        ui.colored_label(SKY, self.roots.join("   "));
        ui.weak(tr!(
            r,
            "Сохраняются пути и метаданные. Содержимое файлов не копируется.",
            "Paths and metadata only. File contents are not copied."
        ));
        if primary(ui, tr!(r, "Начать сканирование", "Start scan")) {
            if self.roots.is_empty() || self.name.trim().is_empty() {
                self.msg = tr!(
                    r,
                    "Укажите название и источник сканирования.",
                    "Choose a name and source"
                )
                .into();
                return;
            }
            self.begin();
            let home = self.home.clone();
            let number = self.number;
            let (dest, roots, name, note, stop, count) = (
                self.folder.clone(),
                self.roots.clone(),
                self.name.clone(),
                self.note.clone(),
                self.stop.clone(),
                self.count.clone(),
            );
            self.task = Some(thread::spawn(move || {
                Counter::create(&home, number, r, || {
                    Snap::scan(&dest, roots, name, note, &stop, &count)
                })
                .map(|_| None)
            }));
        }
    }
    fn filter(&mut self) {
        let q = self.query.to_lowercase();
        let min = [0, 1, 100, 500, 1024][self.min] * 1048576u64;
        let rows = &self.rows;
        self.shown = (0..rows.len())
            .filter(|&i| {
                let c = &rows[i];
                (self.scope.is_empty()
                    || Path::new(&c.path).parent() == Some(Path::new(&self.scope)))
                    && (self.kind == 0
                        || if self.kind == 1 {
                            c.kind() != 0
                        } else {
                            c.kind() == self.kind
                        })
                    && (self.typ == 0 || (self.typ == 1) == c.dir())
                    && c.delta().unsigned_abs() >= min
                    && self.focus.as_ref().is_none_or(|f| f.accepts(c))
                    && (q.is_empty() || c.path.to_lowercase().contains(&q))
            })
            .collect();
        self.shown.sort_unstable_by(|&i, &j| {
            let (x, y) = (&rows[i], &rows[j]);
            match self.sort {
                1 => y.now().cmp(&x.now()),
                2 => x.path.cmp(&y.path),
                3 => y.delta().cmp(&x.delta()),
                _ => y.delta().unsigned_abs().cmp(&x.delta().unsigned_abs()),
            }
            .then_with(|| x.path.cmp(&y.path))
        });
        self.selected = None;
    }

    fn results(&mut self, ui: &mut Ui) {
        let r = self.ru;
        let b = self.b.as_ref().unwrap();
        let cmp = self.a.is_some();
        if !cmp {
            let title = self.display_name(b);
            ui.horizontal(|ui| {
                let w = ui.available_width() - 386.;
                ui.allocate_ui_with_layout(
                    egui::vec2(w, 36.),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.set_width(w);
                        ui.add(egui::Label::new(Text::new(&title).size(12.).color(INK)).wrap())
                            .on_hover_text(&title);
                    },
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if button(ui, Icon::Export, tr!(r, "Экспорт", "Export"))
                        .on_hover_text(tr!(
                            r,
                            "Предпросмотр и сохранение выборки в Markdown или JSON.",
                            "Preview and save filtered rows as Markdown or JSON."
                        ))
                        .clicked()
                    {
                        self.export_from = 2;
                        self.page = 3;
                        self.generate()
                    }
                    if button(ui, Icon::Map, tr!(r, "Карта диска", "Space map"))
                        .on_hover_text(tr!(
                            r,
                            "Размеры файлов и категорий в выбранном снимке.",
                            "Explore files and categories by size."
                        ))
                        .clicked()
                    {
                        self.page = 4;
                        self.map()
                    }
                });
            });
        }
        if let Some(f) = &self.focus {
            let label = f.caption(r);
            ui.horizontal(|ui| {
                if ui.button(tr!(r, "Снять фильтр", "Clear filter")).clicked() {
                    self.focus = None;
                    self.kind = 1;
                    self.typ = 0;
                    self.filter()
                }
                ui.add(egui::Label::new(Text::new(&label).color(SKY)).truncate())
                    .on_hover_text(label);
            });
        }
        let kinds = tr!(
            r,
            [
                "Все",
                "Изменения",
                "Новые",
                "Исчезли",
                "Выросли",
                "Уменьшились",
                "Метаданные",
                "Ранее недоступно",
                "Сейчас недоступно",
                "Недоступно в обоих"
            ],
            [
                "All",
                "Changed",
                "New",
                "Removed",
                "Grew",
                "Shrank",
                "Metadata",
                "Previously unavailable",
                "Now unavailable",
                "Both unavailable"
            ]
        );
        ui.horizontal(|ui| {
            let w = ui.available_width() - 328.;
            let search = ui.add_sized(
                [w, 36.],
                egui::TextEdit::singleline(&mut self.query)
                    .vertical_align(egui::Align::Center)
                    .hint_text(tr!(
                        r,
                        "Поиск по имени файла или пути",
                        "Search file names and paths"
                    )),
            );
            let enter = search.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if primary(ui, tr!(r, "Применить", "Apply")) || enter {
                self.filter()
            }
            if button(ui, Icon::Reset, tr!(r, "Сбросить", "Reset")).clicked() {
                self.focus = None;
                self.scope.clear();
                self.query.clear();
                self.kind = 0;
                self.typ = 0;
                self.min = 0;
                self.sort = 0;
                self.filter()
            }
        });
        ui.horizontal(|ui| {
            let n = if cmp { 4. } else { 3. };
            let width = ((ui.available_width() - (n - 1.) * 10.) / n).floor();
            if cmp {
                filter_box(
                    ui,
                    width,
                    tr!(r, "Изменение", "Change"),
                    "kind",
                    &mut self.kind,
                    &kinds,
                )
            }
            filter_box(
                ui,
                width,
                tr!(r, "Тип объекта", "Item type"),
                "typ",
                &mut self.typ,
                &tr!(
                    r,
                    ["Все типы", "Папки", "Файлы"],
                    ["All types", "Folders", "Files"]
                ),
            );
            filter_box(
                ui,
                width,
                if cmp {
                    tr!(r, "Размер изменения", "Change size")
                } else {
                    tr!(r, "Размер", "Size")
                },
                "min",
                &mut self.min,
                &tr!(
                    r,
                    [
                        "Любой размер",
                        "От 1 МиБ",
                        "От 100 МиБ",
                        "От 500 МиБ",
                        "От 1 ГиБ"
                    ],
                    [
                        "Any size",
                        "Min 1 MiB",
                        "Min 100 MiB",
                        "Min 500 MiB",
                        "Min 1 GiB"
                    ]
                ),
            );
            if cmp {
                filter_box(
                    ui,
                    width,
                    tr!(r, "Сортировка", "Sort by"),
                    "sort",
                    &mut self.sort,
                    &tr!(
                        r,
                        ["По разнице", "По размеру", "По пути", "По росту"],
                        ["By change", "Largest", "Path", "Growth"]
                    ),
                )
            } else {
                let mut idx = usize::from(self.sort == 2);
                filter_box(
                    ui,
                    width,
                    tr!(r, "Сортировка", "Sort by"),
                    "single_sort",
                    &mut idx,
                    &tr!(r, ["По размеру", "По пути"], ["Largest", "Path"]),
                );
                self.sort = 1 + idx;
            }
        });
        ui.horizontal(|ui| {
            if !self.scope.is_empty() {
                if ui
                    .button(tr!(r, "Все файлы и папки", "All files and folders"))
                    .clicked()
                {
                    self.scope.clear();
                    self.filter()
                }
                if ui
                    .button(tr!(r, "На уровень выше", "Parent folder"))
                    .clicked()
                {
                    self.scope = Path::new(&self.scope)
                        .parent()
                        .filter(|x| x.as_os_str().len() > 3)
                        .map_or(String::new(), |x| x.display().to_string());
                    self.filter()
                }
            }
            ui.colored_label(
                SKY,
                format!("{}: {}", tr!(r, "Найдено", "Results"), self.shown.len()),
            );
            let caption = if self.scope.is_empty() {
                tr!(
                    r,
                    "Дважды щёлкните по папке, чтобы открыть её.",
                    "Double-click a folder to open it."
                )
            } else {
                &self.scope
            };
            ui.add(egui::Label::new(Text::new(caption).color(SUB)).truncate())
                .on_hover_text(caption);
        });
        if let Some(i) = self.selected {
            let c = &self.rows[i];
            let item = c.b.or(c.a).unwrap();
            ui.horizontal_wrapped(|ui| {
                if ui.button(tr!(r, "Проводник", "Explorer")).clicked() {
                    self.msg = skipped::reveal(&c.path, r).err().unwrap_or_default();
                }
                if ui.button(tr!(r, "Копировать путь", "Copy path")).clicked() {
                    ui.ctx().copy_text(c.path.clone())
                }
                ui.label(&c.path);
                if let Some(p) = &c.related {
                    ui.colored_label(
                        SKY,
                        format!("{}: {p}", tr!(r, "Связанный путь", "Related path")),
                    );
                }
                if !c.dir() && item.disk != u64::MAX {
                    ui.weak(format!(
                        "{} {}",
                        tr!(r, "На диске", "Disk"),
                        size(item.disk)
                    ));
                }
            });
        }
        ui.separator();
        ui.spacing_mut().interact_size.y = 24.;
        ui.spacing_mut().item_spacing.y = 5.;
        let columns = if cmp { 4 } else { 1 };
        let cell = 134.;
        let extra = if cmp {
            (ui.available_width() - 830.).clamp(0., 148.)
        } else {
            0.
        };
        let path_width = ui.available_width() - extra - columns as f32 * (cell + 10.) - 20.;
        ui.horizontal(|ui| {
            aligned(ui, path_width, 24., tr!(r, "Путь", "Path"), 12., SUB, false);
            let headers = if cmp {
                tr!(
                    r,
                    ["Было", "Стало", "Разница", "Статус"],
                    ["Before", "After", "Delta", "State"]
                )
            } else {
                tr!(r, ["Размер", "", "", ""], ["Size", "", "", ""])
            };
            for title in headers.iter().take(columns) {
                aligned(
                    ui,
                    if cmp && *title == headers[3] {
                        cell + extra
                    } else {
                        cell
                    },
                    24.,
                    title,
                    12.,
                    SUB,
                    true,
                );
            }
        });
        let mut drill = None;
        egui::ScrollArea::vertical()
            .id_salt(("files", &self.scope))
            .auto_shrink([false, false])
            .show_rows(ui, 28., self.shown.len(), |ui, range| {
                for j in range {
                    let i = self.shown[j];
                    let c = &self.rows[i];
                    let (rect, resp) = ui.allocate_exact_size(
                        egui::vec2(path_width + columns as f32 * (cell + 10.), 28.),
                        egui::Sense::click(),
                    );
                    let painter = ui.painter();
                    if self.selected == Some(i) || resp.hovered() || j % 2 == 0 {
                        painter.rect_filled(
                            rect,
                            4.,
                            if self.selected == Some(i) {
                                Col::from_rgb(18, 76, 144)
                            } else if resp.hovered() {
                                CARD
                            } else {
                                Col::from_rgb(16, 28, 47)
                            },
                        );
                    }
                    let y = rect.center().y;
                    let x = rect.left() + 6.;
                    pixel::sprite(
                        painter,
                        egui::pos2(x + 8., y),
                        if c.dir() { pixel::FOLDER } else { pixel::FILE },
                        2.,
                        SKY,
                    );
                    let font = egui::FontId::proportional(12.);
                    let galley = egui::WidgetText::from(short_path(
                        &c.path,
                        ((path_width - 36.) / 12.) as usize,
                    ))
                    .into_galley(
                        ui,
                        Some(egui::TextWrapMode::Truncate),
                        path_width - 32.,
                        egui::TextStyle::Body,
                    );
                    painter.galley(egui::pos2(x + 24., y - galley.size().y / 2.), galley, INK);
                    let d = c.delta();
                    let mut values = vec![(size(c.now()), INK)];
                    if cmp {
                        values.insert(0, (size(c.old()), SUB));
                        values.push((
                            format!(
                                "{}{}",
                                if d < 0 {
                                    "-"
                                } else if d > 0 {
                                    "+"
                                } else {
                                    ""
                                },
                                size(d.unsigned_abs())
                            ),
                            if d > 0 { Col::LIGHT_RED } else { SKY },
                        ));
                        values.push((
                            if c.kind() == 0 { "-" } else { kinds[c.kind()] }.to_string(),
                            SUB,
                        ));
                    }
                    if cmp && c.kind() >= 7 {
                        if c.kind() != 8 {
                            values[0].0 = "-".into()
                        }
                        if c.kind() != 7 {
                            values[1].0 = "-".into()
                        }
                        values[2].0 = "-".into();
                        values[3].1 = Col::LIGHT_YELLOW;
                        if extra < if r { 84. } else { 132. } {
                            values[3].0 = tr!(
                                r,
                                ["Нет ранее", "Нет сейчас", "Нет данных"],
                                ["No prior", "No current", "No data"]
                            )[c.kind() - 7]
                                .into();
                        }
                    }
                    for (n, (v, col)) in values.into_iter().enumerate() {
                        painter.text(
                            egui::pos2(
                                rect.left()
                                    + path_width
                                    + (n + 1) as f32 * (cell + 10.)
                                    + if n == 3 { extra } else { 0. }
                                    - 4.,
                                y,
                            ),
                            egui::Align2::RIGHT_CENTER,
                            v,
                            font.clone(),
                            col,
                        );
                    }
                    let resp = if cmp && c.kind() >= 7 {
                        resp.on_hover_text(format!("{}\n{}", kinds[c.kind()], c.path))
                    } else {
                        resp.on_hover_text(&c.path)
                    };
                    if resp.clicked() {
                        self.selected = Some(i)
                    }
                    if resp.double_clicked() && c.dir() {
                        drill = Some(c.path.clone())
                    }
                }
            });
        if let Some(dir) = drill {
            self.scope = dir;
            self.query.clear();
            self.typ = 0;
            self.kind = 0;
            self.min = 0;
            self.filter()
        }
    }
    fn report_text(&self) -> String {
        let mut bytes = Vec::new();
        self.render_report(&mut bytes, None).unwrap();
        String::from_utf8(bytes).unwrap()
    }
    fn export_count(&self) -> usize {
        let n = self.shown.len();
        LIMITS[self.limit].unwrap_or(n).min(n)
    }
    fn generate(&mut self) {
        let mut bytes = Vec::new();
        self.render_report(&mut bytes, Some(PREVIEW_ROWS)).unwrap();
        self.preview = String::from_utf8(bytes).unwrap();
    }
    fn render_report(
        &self,
        out: impl std::io::Write,
        preview_rows: Option<usize>,
    ) -> std::io::Result<()> {
        write_report(
            out,
            self.a.as_ref(),
            self.b.as_ref().unwrap(),
            self.shown.iter().map(|&i| &self.rows[i]),
            self.privacy,
            self.format == 1,
            LIMITS[self.limit],
            preview_rows,
        )
    }
    fn save_report(&self, path: &Path) -> std::io::Result<()> {
        let file = fs::File::create(path)?;
        self.render_report(std::io::BufWriter::new(file), None)
    }
    fn export(&mut self, ui: &mut Ui) {
        let r = self.ru;
        let old = (self.format, self.privacy, self.limit);
        ui.horizontal(|ui|{
            let width=ui.available_width()-20.;
            for (id,title,w,value,labels,tip) in [
            ("fmt",tr!(r,"Формат","Format"),width*0.22,&mut self.format,&["Markdown","JSON"][..],tr!(r,"Markdown для чтения, JSON для обработки программами.","Markdown for reading, JSON for software.")),
            ("privacy",tr!(r,"Конфиденциальность отчёта","Report privacy"),width*0.46,&mut self.privacy,&tr!(r,["Без скрытия данных","Скрыть имя пользователя","Скрыть все названия"],["Show full paths","Hide profile name","Hide all names"])[..],tr!(r,"Меняет пути в файле и буфере обмена. Исходный снимок сохраняется без изменений.","Only changes paths in the saved or copied report.")),
            ("limit",tr!(r,"Записей в отчёте","Report entry limit"),width*0.32,&mut self.limit,&[tr!(r,"Без ограничений","No limit"),"100","1000","10000","50000"][..],tr!(r,"Все результаты вкладки «Файлы» или первые N записей с учётом фильтров и сортировки.","All results from Files or the first N entries in the current filter and sort order."))]{

            controls::export_box(ui,w,title,id,value,labels,tip);
            }
        });
        if old != (self.format, self.privacy, self.limit) {
            self.generate()
        }
        ui.horizontal(|ui| {
            if primary(ui, tr!(r, "Сохранить…", "Save…")) {
                let ext = ["md", "json"][self.format];
                if let Some(p) = rfd::FileDialog::new()
                    .add_filter(ext, &[ext])
                    .set_file_name(format!("DiskDiff-report.{ext}"))
                    .save_file()
                {
                    if p.extension().is_some_and(|x| x == ext) {
                        match self.save_report(&p) {
                            Ok(_) => self.msg = tr!(r, "Сохранено", "Saved").into(),
                            Err(e) => self.msg = e.to_string(),
                        }
                    } else {
                        self.msg = format!("Use .{ext}")
                    }
                }
            }
            if ui.button(tr!(r, "Копировать", "Copy")).clicked() {
                ui.ctx().copy_text(self.report_text())
            }
            let n = self.shown.len();
            let count = self.export_count();
            ui.colored_label(
                SKY,
                if r {
                    format!("В отчёте {count} из {n}")
                } else {
                    format!("Exporting {count} of {n}")
                },
            );
        });
        let help = tr!(
            r,
            [
                r"Видны полные пути, включая имя пользователя. Пример: C:\Users\Alex\Docs\plan.txt",
                r"Имя в пути профиля скрыто. Имена файлов видны. Пример: %USERPROFILE%\Docs\plan.txt",
                "Названия дисков, папок и файлов заменены номерами. Пример: #1/#2/#3/#4/#5"
            ],
            [
                r"Full paths include account names. Example: C:\Users\Alex\Docs\plan.txt",
                r"Profile name hidden. File names remain visible. Example: %USERPROFILE%\Docs\plan.txt",
                "Drive, folder and file names replaced with numbers. Example: #1/#2/#3/#4/#5"
            ]
        );
        ui.add(egui::Label::new(Text::new(help[self.privacy]).color(SUB)).wrap());
        if self.export_count() > PREVIEW_ROWS {
            ui.label(tr!(r,format!("В предпросмотре первые {PREVIEW_ROWS} записей. Сохранение и копирование — по выбранному лимиту."),format!("Preview shows the first {PREVIEW_ROWS} entries. Save and Copy use the selected limit.")));
        }
        let lines = self.preview.lines().collect::<Vec<_>>();
        egui::ScrollArea::both().show_rows(ui, 16., lines.len(), |ui, range| {
            for j in range {
                ui.add(egui::Label::new(Text::new(lines[j]).monospace()).extend());
            }
        });
    }
    fn map(&mut self) {
        let mut items = HashMap::<String, u64>::new();
        for c in self.rows.iter().filter(|x| !x.dir() && x.now() > 0) {
            let ext = Path::new(&c.path)
                .extension()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase();
            let key = match self.mode {
                0 => c.path.clone(),
                1 => format!(".{ext}"),
                _ => match ext.as_str() {
                    "png" | "jpg" | "webp" | "jpeg" => "Images",
                    "mov" | "mp4" | "avi" | "mkv" => "Video",
                    "exe" | "dll" | "sys" => "Apps",
                    "zip" | "7z" | "rar" | "gz" => "Archives",
                    "rs" | "cs" | "cpp" | "js" | "py" => "Code",
                    "mp3" | "wav" | "flac" => "Audio",
                    "pdf" | "txt" | "docx" => "Documents",
                    _ => "Other",
                }
                .to_owned(),
            };
            *items.entry(key).or_default() += c.now();
        }
        self.tiles = items.into_iter().collect();
        self.tiles.sort_by_key(|x| std::cmp::Reverse(x.1));
        self.tiles.truncate(50);
    }
}
fn draw(
    ui: &mut Ui,
    area: egui::Rect,
    tiles: &[(String, u64)],
    idx: usize,
    files: bool,
    clicked: &mut Option<usize>,
) {
    if tiles.is_empty() {
        return;
    }
    if tiles.len() > 1 {
        let sum = tiles.iter().map(|x| x.1).sum::<u64>();
        let mut n = 0;
        let mut sub = 0;
        while n < tiles.len() - 1 && sub < sum.div_ceil(2) {
            sub += tiles[n].1;
            n += 1
        }
        let frac = sub as f32 / sum as f32;
        let (mut a, mut b) = (area, area);
        if area.width() > area.height() {
            a.max.x += area.width() * (frac - 1.);
            b.min.x = a.max.x
        } else {
            a.max.y += area.height() * (frac - 1.);
            b.min.y = a.max.y
        }
        draw(ui, a, &tiles[..n], idx, files, clicked);
        draw(ui, b, &tiles[n..], idx + n, files, clicked);
        return;
    }
    let (name, bytes) = &tiles[0];
    if area.width() < 3. || area.height() < 3. {
        return;
    }
    let painter = ui.painter().with_clip_rect(area);
    painter.rect_filled(
        area.shrink(1.),
        4.,
        [
            Col::from_rgb(12, 104, 189),
            Col::from_rgb(47, 76, 137),
            Col::from_rgb(15, 79, 125),
        ][idx % 3],
    );
    painter.text(
        area.left_top() + egui::vec2(6., 6.),
        egui::Align2::LEFT_TOP,
        format!("{}\n{}", size(*bytes), name.rsplit('\\').next().unwrap()),
        egui::FontId::proportional(14.),
        Col::WHITE,
    );
    let response = ui
        .interact(
            area,
            ui.id().with(("map", idx)),
            if files {
                egui::Sense::click()
            } else {
                egui::Sense::hover()
            },
        )
        .on_hover_text(format!("{name} · {}", size(*bytes)));
    if files {
        if response.hovered() {
            painter.rect_stroke(
                area.shrink(1.),
                0.,
                egui::Stroke::new(2_f32, SKY),
                egui::StrokeKind::Inside,
            );
        }
        if response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            *clicked = Some(idx)
        }
    }
}
impl Drop for App {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
        if let Some(t) = self.task.take() {
            let _ = t.join();
        }
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        let r = self.ru;
        egui::Window::new("Press Start 2P / SIL OFL")
            .open(&mut self.font_info)
            .default_width(640.)
            .vscroll(true)
            .show(ctx, |ui| {
                ui.add(egui::Label::new(include_str!("../assets/PressStart2P-OFL.txt")).wrap());
            });
        if self.task.as_ref().is_some_and(|t| t.is_finished()) {
            match self.task.take().unwrap().join() {
                Ok(Ok(Some(rows))) => {
                    self.page = 2;
                    self.summary = None;
                    self.focus = None;
                    self.rows = rows;
                    self.sort = 0;
                    self.kind = self.a.is_some() as usize;
                    self.query.clear();
                    self.scope.clear();
                    self.typ = 0;
                    self.min = 0;
                    self.filter()
                }
                Ok(Ok(None)) => self.refresh(),
                Ok(Err(e)) => self.msg = e.to_string(),
                Err(_) => self.msg = "Worker failed".into(),
            }
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::central_panel(&ctx.style()).inner_margin(24.))
            .show(ctx, |ui| {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                if self.task.is_some() {
                    ctx.request_repaint_after(std::time::Duration::from_millis(100));
                    ui.add_space(150.);
                    ui.vertical_centered(|ui| {
                        let n = self.count.load(Relaxed);
                        ui.spinner();
                        ui.heading(tr!(r, "Обработка…", "Working…"));
                        let elapsed = self.started.unwrap().elapsed();
                        ui.label(
                            Text::new(elapsed_text(elapsed.as_millis() as u64))
                                .monospace()
                                .size(24.)
                                .color(SKY),
                        );
                        if n > 0 {
                            ui.label(format!(
                                "{} · {:.0}/s",
                                n,
                                n as f64 / elapsed.as_secs_f64().max(0.001)
                            ));
                        }
                        if ui.button(tr!(r, "Отмена", "Cancel")).clicked() {
                            self.stop.store(true, Relaxed)
                        }
                    });
                    return;
                }
                if let Some(idx)=self.pending_delete{
                    let s=&self.lib[idx];
                    ui.add_space(60.);
                    ui.heading(tr!(r,"Удалить снимок?","Delete snapshot?"));
                    ui.colored_label(SKY,format!("{} | {} | {}",self.sources[idx],self.display_names[idx],date(s)));
                    ui.add(egui::Label::new(tr!(r,"Будет удалён только файл снимка. Исходные файлы и папки сохранятся. Отменить удаление нельзя.","Only the snapshot file will be deleted. Scanned files and folders are untouched. This cannot be undone.")).wrap());
                    ui.label(s.file.display().to_string());
                    ui.horizontal(|ui|{
                        if ui.button(tr!(r,"Отмена","Cancel")).clicked()||ctx.input(|i|i.key_pressed(egui::Key::Escape)){self.pending_delete=None;}
                        if button(ui,Icon::Trash,tr!(r,"Удалить снимок","Delete snapshot")).clicked(){
                            self.pending_delete=None;
                            if let Err(e)=self.remove_snapshot(idx){self.msg=e.to_string()}
                        }
                    });return
                }
                ui.horizontal(|ui|{
                    if let Some(logo)=&self.logo{ui.image((logo.id(),egui::vec2(40.,40.)));}
                    if ui.add(egui::Label::new(Text::new("DiskDiff").color(INK).size(24.)).sense(egui::Sense::click())).on_hover_text(tr!(r,"Лицензия шрифта","Font license")).clicked(){self.font_info=true;}
                    ui.add_space(8.);
                    let title=match self.page{
                        0=>tr!(r,"Снимки","Snapshots"),
                        1 if self.edit.is_some()=>tr!(r,"Изменение снимка","Edit snapshot"),
                        1=>tr!(r,"Новый снимок","New snapshot"),
                        2|4|6 if self.a.is_some()=>tr!(r,"Сравнение","Comparison"),
                        2=>tr!(r,"Содержимое снимка","Snapshot contents"),
                        3=>tr!(r,"Экспорт","Export"),
                        5=>self.skipped.heading(r),
                        _=>tr!(r,"Карта пространства","Space map")
                    };
                    ui.label(Text::new(title).color(SUB).size(if ui.available_width()<700.{13.}else{16.}));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{
                        if self.page==0{
                            if primary(ui,tr!(r,"+ Создать снимок","+ New snapshot")){self.create()}
                        }else if button(ui,Icon::Back,if ui.available_width()<750.{tr!(r,"Назад","Back")}else if self.page==3 || (self.page==4 && self.a.is_none()){tr!(r,"Назад к результатам","Back to results")}else{tr!(r,"Назад к снимкам","Back to snapshots")}).clicked()||ctx.input(|i|i.key_pressed(egui::Key::Escape)){
                            self.page=if self.page==3{self.export_from}else if self.page==4 && self.a.is_none(){2}else{0};self.msg.clear();
                            if self.page==0{self.rows=vec![];self.shown=vec![];}
                        }
                        if button(ui,if r{Icon::Russian}else{Icon::English},tr!(r,"RU","EN")).on_hover_text(tr!(r,"Переключить язык","Switch language")).clicked(){self.ru=!r;self.save()}
                    });
                });
                ui.separator();
                if self.limited {
                    ui.colored_label(Col::from_rgb(255,176,77),tr!(r,"Ограниченный доступ","Limited access")).on_hover_text(tr!(r,"Некоторые папки могут быть недоступны. Для более полного снимка запустите DiskDiff от имени администратора.","Some folders may be inaccessible. Run DiskDiff as administrator for wider coverage."));
                }
                if !self.msg.is_empty() {
                    ui.colored_label(Col::LIGHT_YELLOW, &self.msg);
                }
                if self.a.is_some() && matches!(self.page,2|4|6){self.comparison_tabs(ui);}
                match self.page {
                    6=>self.analytics(ui),
                    0 => self.library(ui),
                    1 => self.form(ui),
                    2 => self.results(ui),
                    3 => self.export(ui),
                    5 => self.skipped.show(ui,r),
                    _ => {
                        let prev = self.mode;
                        pick(
                            ui,
                            "mode",
                            &mut self.mode,
                            &tr!(
                                r,
                                ["Топ файлов", "Расширения", "Категории"],
                                ["Top files", "Extensions", "Categories"]
                            ),
                        );
                        if prev != self.mode {
                            self.map()
                        }
                        ui.weak(tr!(
                            r,
                            "50 крупнейших элементов последнего выбранного снимка",
                            "Top 50 from the after snapshot"
                        ));
                        if self.mode==0{ui.colored_label(SKY,tr!(r,"Нажмите на файл, чтобы выделить его в Проводнике.","Click a file to select it in Explorer."));}
                        let area = ui.available_rect_before_wrap();
                        let mut clicked=None;
                        draw(ui,area,&self.tiles,0,self.mode==0,&mut clicked);
                        if let Some(i)=clicked{self.msg=skipped::reveal(&self.tiles[i].0,r).err().unwrap_or_default();}
                    }
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compact_labels() {
        assert_eq!(short_path("D:\\Games", 12), "D:\\Games");
        assert!(short_path("D:\\LongFolder\\file.txt", 14).ends_with("file.txt"));
        assert_eq!(
            snapshot_caption("Снимок 1", "C: System", 320.),
            "C: System | Снимок 1"
        );
    }
    #[test]
    fn duration_and_legacy() {
        assert_eq!(elapsed_text(3_661_042), "01:01:01.042");
        assert_eq!(elapsed_text(0), "00:00:00.000");
        let old = serde_json::to_value(Snap::default()).unwrap();
        assert!(old.get("DurationMs").is_none());
        assert_eq!(
            serde_json::from_value::<Snap>(old).unwrap().duration_ms,
            None
        );
    }
    #[test]
    fn roundtrip() {
        let dir = std::env::temp_dir().join(format!("DiskDiff-test-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let root = dir.join("sample");
        fs::create_dir(&root).unwrap();
        let sub = root.join("Тест");
        fs::create_dir(&sub).unwrap();
        let scan = |cancel| {
            Snap::scan(
                &dir,
                vec![root.display().to_string()],
                "Тест".into(),
                "note".into(),
                &AtomicBool::new(cancel),
                &AtomicUsize::new(0),
            )
        };
        fs::write(sub.join("old"), "abc").unwrap();
        fs::write(sub.join("grow"), "a").unwrap();
        let a = scan(false).unwrap();
        fs::rename(sub.join("old"), sub.join("new")).unwrap();
        fs::write(sub.join("grow"), "abc").unwrap();
        let mut b = scan(false).unwrap();
        assert!(b.duration_ms.is_some());
        assert_eq!(Snap::load(&b.file).unwrap().duration_ms, b.duration_ms);
        b.name = "edited".into();
        b.edit().unwrap();
        assert_eq!(Snap::load(&b.file).unwrap().duration_ms, b.duration_ms);
        assert_eq!(Snap::load(&b.file).unwrap().name, "edited");
        let rows = compare(Some(&a), &b, &AtomicBool::new(false)).unwrap();
        assert_eq!(rows.iter().filter(|x| x.related.is_some()).count(), 2);
        assert_eq!(rows.iter().find(|x| x.dir()).unwrap().delta(), 2);
        assert!(scan(true).is_err());
        assert_eq!(Snap::load(&a.file).unwrap().elevated, Some(admin()));
        let mut partial = a.clone();
        partial.skip_offset = Some(fs::metadata(&a.file).unwrap().len());
        partial.skip = 1;
        partial.links = 0;
        let file = fs::OpenOptions::new()
            .append(true)
            .open(&partial.file)
            .unwrap();
        let mut encoder = flate2::write::GzEncoder::new(file, flate2::Compression::fast());
        serde_json::to_writer(
            &mut encoder,
            &[Skipped {
                target: None,
                path: sub.join("new").display().to_string(),
                directory: None,
                reason: SkipReason::Metadata("denied".into()),
            }],
        )
        .unwrap();
        encoder.finish().unwrap();
        for (x, y, k) in [(&partial, &b, 7), (&b, &partial, 8)] {
            let compared = compare(Some(x), y, &AtomicBool::new(false)).unwrap();
            let entry = compared.iter().find(|c| c.path.ends_with(r"\new")).unwrap();
            assert_eq!(entry.kind(), k);
            assert!(entry.related.is_none());
        }
        let json = make(Some(&a), &b, rows.iter(), 2, true, Some(100));
        assert!(!json.contains("Тест"));
        assert!(serde_json::from_str::<serde_json::Value>(&json).is_ok());
        assert!(make(None, &b, rows.iter(), 0, false, Some(100)).contains("Тест"));
        let mut app = App::default();
        app.folder = dir.clone();
        app.lib = vec![a.clone(), b.clone()];
        app.star = a.file.file_name().unwrap().to_string_lossy().to_string();
        fs::write(dir.join("baseline.txt"), &app.star).unwrap();
        app.remove_snapshot(0).unwrap();
        assert!(!a.file.exists());
        assert!(b.file.exists());
        assert!(!dir.join("baseline.txt").exists());
        assert_eq!(fs::read_to_string(sub.join("grow")).unwrap(), "abc");
        app.lib[0].file = sub.join("grow");
        assert!(app.remove_snapshot(0).is_err());
        assert!(sub.join("grow").exists());
        fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn export_preview_does_not_limit_clipboard_or_file() {
    let mut app = App::default();
    app.b = Some(Snap::default());
    app.format = 1;
    app.rows = (0..1002)
        .map(|i| Row {
            path: format!("item-{i}"),
            b: Some(Item::default()),
            ..Row::default()
        })
        .collect();
    app.shown = (1..1002).rev().collect();
    app.generate();
    let preview: serde_json::Value = serde_json::from_str(&app.preview).unwrap();
    assert_eq!(preview["rows"].as_array().unwrap().len(), PREVIEW_ROWS);
    assert_eq!(preview["exportedEntries"], 1001);
    let full: serde_json::Value = serde_json::from_str(&app.report_text()).unwrap();
    assert_eq!(full["rows"].as_array().unwrap().len(), 1001);
    assert_eq!(full["rows"][0]["path"], "item-1001");
    assert_eq!(full["rows"][1000]["path"], "item-1");
    app.limit = 1;
    assert_eq!(app.export_count(), 100);
    app.format = 0;
    assert!(app.report_text().contains("Exported 100 of 1001 entries."));
}
