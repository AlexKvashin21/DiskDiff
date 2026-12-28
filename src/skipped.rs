use super::*;
use std::os::windows::process::CommandExt;

pub fn reveal(path: &str, ru: bool) -> Result<(), String> {
    explorer(path, ru, false)
}
fn explorer_arg(path: &str, ru: bool, open_folder: bool) -> Result<String, String> {
    let p = Path::new(path);
    if !p.is_absolute()
        || p.as_os_str().is_empty()
        || path.as_bytes().get(1) != Some(&b':')
        || path.contains(['"', '\0'])
    {
        return Err(tr!(ru, "Некорректный локальный путь.", "Invalid local path.").into());
    }
    let metadata = fs::metadata(p).map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            tr!(ru, "Объект удалён или перемещён", "Item moved or deleted").to_string()
        } else {
            e.to_string()
        }
    })?;
    Ok(if open_folder && metadata.is_dir() {
        format!("\"{path}\"")
    } else {
        format!("/select,\"{path}\"")
    })
}
fn explorer(path: &str, ru: bool, open_folder: bool) -> Result<(), String> {
    let arg = explorer_arg(path, ru, open_folder)?;
    let windows = std::env::var_os("WINDIR").ok_or("Windows directory unavailable")?;
    std::process::Command::new(PathBuf::from(windows).join("explorer.exe"))
        .raw_arg(arg)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

fn path_clicked(ui: &mut Ui, label: &str, tip: &str) -> bool {
    ui.add(
        egui::Label::new(Text::new(label).color(SKY).underline())
            .wrap()
            .selectable(false)
            .sense(egui::Sense::click()),
    )
    .on_hover_cursor(egui::CursorIcon::PointingHand)
    .on_hover_text(tip)
    .clicked()
}

fn error_folder(item: &Skipped) -> &str {
    // Entry errors already store the parent because the entry name is unknown.
    if matches!(item.reason, SkipReason::Entry(_)) {
        return &item.path;
    }
    Path::new(&item.path)
        .parent()
        .and_then(Path::to_str)
        .unwrap_or(&item.path)
}

fn explain(item: &Skipped, ru: bool) -> String {
    match &item.reason {
        SkipReason::Reparse => match &item.target {
            Some(Ok(path)) => format!("{}: {path}", tr!(ru, "Ведёт в", "Target")),
            Some(Err(e)) => format!(
                "{}: {e}",
                tr!(ru, "Не удалось определить назначение", "Target unavailable")
            ),
            None => tr!(
                ru,
                "Назначение не сохранено. Создайте новый снимок для просмотра адреса ссылки.",
                "Target was not recorded. Take a new snapshot to see the target."
            )
            .into(),
        },
        SkipReason::Encoding => tr!(
            ru,
            "Имя содержит некорректные символы Unicode. Путь показан с заменой символов.",
            "Invalid Unicode. The displayed path uses replacement characters."
        )
        .into(),
        SkipReason::Entry(e) => format!(
            "{}: {e}",
            tr!(
                ru,
                "Ошибка чтения записи. Имя неизвестно, указан родительский каталог",
                "Entry read failed. Name unavailable, showing parent directory"
            )
        ),
        SkipReason::Directory(e) => format!(
            "{}: {e}",
            tr!(ru, "Не удалось открыть папку", "Cannot open folder")
        ),
        SkipReason::Metadata(e) => format!(
            "{}: {e}",
            tr!(ru, "Не удалось прочитать свойства", "Cannot read metadata")
        ),
    }
}

#[derive(Default)]
pub struct Log {
    title: String,
    counts: (u64, u64),
    items: Option<Vec<Skipped>>,
    query: String,
    links: bool,
    visible: Vec<usize>,
    open_error: Option<(usize, String)>,
}
impl Log {
    pub fn heading(&self, r: bool) -> &'static str {
        if self.links {
            tr!(r, "Пропущенные ссылки", "Skipped links")
        } else {
            tr!(r, "Ошибки чтения", "Read errors")
        }
    }
    pub fn load(s: &Snap, title: String, links: bool) -> std::io::Result<Self> {
        let mut log = Self {
            title,
            links,
            counts: (s.skip, s.links),
            items: s.skipped()?,
            ..Default::default()
        };
        log.filter();
        Ok(log)
    }
    fn filter(&mut self) {
        let q = self.query.to_lowercase();
        let Some(items) = self.items.as_ref() else {
            return;
        };
        self.visible = items
            .iter()
            .enumerate()
            .filter(|(_, x)| {
                let link = matches!(x.reason, SkipReason::Reparse);
                self.links == link
                    && (q.is_empty()
                        || x.path.to_lowercase().contains(&q)
                        || matches!(&x.target,Some(Ok(t)) if t.to_lowercase().contains(&q)))
            })
            .map(|(i, _)| i)
            .collect()
    }
    pub fn show(&mut self, ui: &mut Ui, r: bool) {
        ui.colored_label(SKY, &self.title);
        if self.links {
            ui.add(egui::Label::new(tr!(r,"Ссылки пропущены для защиты от циклов и двойного подсчёта. У некоторых системных объектов нет пути назначения.","Links are skipped to avoid cycles and double counting. Some system objects have no target path.")).wrap());
        }
        let count = if self.links {
            self.counts.1
        } else {
            self.counts.0
        };
        if count == 0 {
            ui.label(if self.links {
                tr!(r, "Нет пропущенных ссылок.", "No skipped links.")
            } else {
                tr!(r, "Нет ошибок чтения.", "No read errors.")
            });
            return;
        }
        if self.items.is_none() {
            ui.add(egui::Label::new(tr!(r,"В этом снимке сохранено только количество пропусков. Создайте новый снимок, чтобы увидеть пути и причины пропусков при следующем сканировании.","This older snapshot only contains totals. Create a new snapshot to see skipped paths and reasons for that scan.")).wrap());
            return;
        }
        let hint = if self.links {
            tr!(
                r,
                "Поиск по пути ссылки или назначению",
                "Search link paths or targets"
            )
        } else {
            tr!(r, "Поиск по пути", "Search paths")
        };
        if ui
            .add_sized(
                [ui.available_width(), 36.],
                egui::TextEdit::singleline(&mut self.query)
                    .hint_text(hint)
                    .vertical_align(egui::Align::Center),
            )
            .changed()
        {
            self.filter()
        }
        ui.colored_label(
            SUB,
            format!(
                "{}: {} / {count}",
                tr!(r, "Найдено", "Results"),
                self.visible.len()
            ),
        );
        let rows = self.items.as_ref().unwrap();
        egui::ScrollArea::vertical()
            .id_salt(("skipped", &self.title, self.links, &self.query))
            .show(ui, |ui| {
                let width = ui.available_width() - 14.;
                for &idx in &self.visible {
                    let item = &rows[idx];
                    let kind = if self.links {
                        if matches!(item.target, Some(Ok(_))) {
                            tr!(r, "Системная ссылка", "System link")
                        } else {
                            tr!(r, "Системный объект", "System object")
                        }
                    } else {
                        match item.directory {
                            Some(true) => tr!(r, "Папка", "Folder"),
                            Some(false) => tr!(r, "Файл", "File"),
                            None => tr!(r, "Запись", "Entry"),
                        }
                    };
                    egui::Frame::new()
                        .fill(CARD)
                        .inner_margin(12.)
                        .show(ui, |ui| {
                            ui.set_width(width - 24.);
                            ui.horizontal(|ui| {
                                ui.colored_label(
                                    if matches!(item.reason, SkipReason::Reparse) {
                                        SKY
                                    } else {
                                        Col::LIGHT_RED
                                    },
                                    kind,
                                );
                                if ui.button(tr!(r, "Копировать путь", "Copy path")).clicked()
                                {
                                    ui.ctx().copy_text(item.path.clone());
                                }
                                if let Some(Ok(dest)) = &item.target {
                                    if ui
                                        .button(tr!(r, "Копировать назначение", "Copy target"))
                                        .clicked()
                                    {
                                        ui.ctx().copy_text(dest.clone());
                                    }
                                }
                            });
                            let label = explain(item, r);
                            if self.links {
                                ui.add(egui::Label::new(&item.path).selectable(true).wrap());
                                if let Some(Ok(dest)) = &item.target {
                                    if path_clicked(
                                        ui,
                                        &label,
                                        tr!(r, "Открыть в Проводнике", "Open in Explorer"),
                                    ) {
                                        self.open_error =
                                            explorer(dest, r, true).err().map(|e| (idx, e));
                                    }
                                } else {
                                    ui.add(egui::Label::new(Text::new(label).color(SUB)).wrap());
                                }
                            } else {
                                if path_clicked(
                                    ui,
                                    &item.path,
                                    tr!(
                                        r,
                                        "Открыть папку в Проводнике",
                                        "Open containing folder in Explorer"
                                    ),
                                ) {
                                    self.open_error = explorer(error_folder(item), r, true)
                                        .err()
                                        .map(|e| (idx, e));
                                }
                                ui.add(egui::Label::new(Text::new(label).color(SUB)).wrap());
                            }
                            if let Some((i, error)) = &self.open_error {
                                if *i == idx {
                                    ui.add(
                                        egui::Label::new(Text::new(error).color(Col::LIGHT_RED))
                                            .wrap(),
                                    );
                                }
                            }
                        });
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn read_error_paths() {
        let mut item = Skipped {
            path: r"C:\Мои файлы\missing.txt".into(),
            directory: None,
            target: None,
            reason: SkipReason::Metadata("denied".into()),
        };
        assert_eq!(error_folder(&item), r"C:\Мои файлы");
        item.path = r"C:\Мои файлы".into();
        assert_eq!(error_folder(&item), r"C:\");
        item.reason = SkipReason::Entry("denied".into());
        assert_eq!(error_folder(&item), r"C:\Мои файлы");
    }
    #[test]
    fn explorer_targets() {
        let exe = std::env::current_exe().unwrap();
        let file = exe.to_str().unwrap();
        let dir = exe.parent().unwrap().to_str().unwrap();
        assert_eq!(explorer_arg(dir, true, true).unwrap(), format!("\"{dir}\""));
        assert_eq!(
            explorer_arg(file, true, true).unwrap(),
            format!("/select,\"{file}\"")
        );
        assert_eq!(
            explorer_arg(dir, true, false).unwrap(),
            format!("/select,\"{dir}\"")
        );
        assert!(explorer_arg("relative", true, true).is_err());
    }
    #[test]
    fn log_roundtrip_and_legacy() {
        let dir = std::env::temp_dir().join(format!("DiskDiff-log-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let data = dir.join("data");
        fs::create_dir(&data).unwrap();
        fs::write(data.join("file.txt"), "test").unwrap();
        let missing = dir.join("missing");
        let roots = vec![data.display().to_string(), missing.display().to_string()];
        let stop = AtomicBool::new(false);
        let mut s = Snap::scan(
            &dir,
            roots,
            "demo".into(),
            String::new(),
            &stop,
            &AtomicUsize::new(0),
        )
        .unwrap();
        s.name = "updated".into();
        s.edit().unwrap();
        let mut s = Snap::load(&s.file).unwrap();
        let log = s.skipped().unwrap().unwrap();
        assert_eq!(log.len(), 1);
        assert_eq!(log[0].path, missing.display().to_string());
        assert!(matches!(log[0].reason, SkipReason::Metadata(_)));
        assert_eq!(compare(None, &s, &stop).unwrap().len(), 1);
        s.skip_offset = None;
        assert!(s.skipped().unwrap().is_none());
        assert!(reveal(&log[0].path, true).is_err());
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn link_scan() {
        let dir = std::env::temp_dir().join(format!("DiskDiff-links-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let data = dir.join("data");
        let target = dir.join("target-test");
        fs::create_dir(&data).unwrap();
        fs::create_dir(&target).unwrap();
        let link = data.join("junction");
        let status=std::process::Command::new("powershell.exe").args(["-NoProfile","-NonInteractive","-Command","New-Item -ItemType Junction -Path $env:DD_LINK -Target $env:DD_DEST -ErrorAction Stop | Out-Null"]).env("DD_LINK",&link).env("DD_DEST",&target).status().unwrap();
        assert!(status.success());
        let s = Snap::scan(
            &dir,
            vec![
                data.display().to_string(),
                dir.join("missing").display().to_string(),
            ],
            String::new(),
            String::new(),
            &AtomicBool::new(false),
            &AtomicUsize::new(0),
        )
        .unwrap();
        fs::remove_dir(&link).unwrap();
        let mut links = Log::load(&s, String::new(), true).unwrap();
        assert_eq!(links.visible.len(), 1);
        assert_eq!(
            Log::load(&s, String::new(), false).unwrap().visible.len(),
            1
        );
        links.query = "TARGET-TEST".into();
        links.filter();
        assert_eq!(links.visible.len(), 1);
        assert_eq!(
            fs::canonicalize(
                links.items.unwrap()[links.visible[0]]
                    .target
                    .as_ref()
                    .unwrap()
                    .as_ref()
                    .unwrap()
            )
            .unwrap(),
            fs::canonicalize(&target).unwrap()
        );
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn map_click_only_for_files() {
        let ctx = egui::Context::default();
        for files in [true, false] {
            let mut selected = None;
            let pos = egui::pos2(145., 50.);
            for frame in 0..3 {
                let mut input = egui::RawInput::default();
                input.events.push(egui::Event::PointerMoved(pos));
                if frame > 0 {
                    input.events.push(egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed: frame == 1,
                        modifiers: Default::default(),
                    })
                }
                let _ = ctx.run(input, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        draw(
                            ui,
                            egui::Rect::from_min_size(egui::pos2(10., 10.), egui::vec2(200., 100.)),
                            &[("x".into(), 10), ("y".into(), 10)],
                            0,
                            files,
                            &mut selected,
                        );
                    });
                });
            }
            assert_eq!(selected, files.then_some(1));
        }
    }
}
