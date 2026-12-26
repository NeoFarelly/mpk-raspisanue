#![cfg(target_os = "android")]
use eframe::egui;
use std::sync::{Arc, Mutex};
use winit::platform::android::{activity::AndroidApp, EventLoopBuilderExtAndroid};

const LIST: &str = "https://guo-mpk.by/raspisanie/";
const BELLS: &str = "https://guo-mpk.by/raspisanie-zvonkov/";

#[derive(Clone)]
struct Item { key: String, title: String, url: String }

#[derive(Default)]
struct State { items: Vec<Item>, status: String }

fn get(url: &str) -> Result<String, String> {
    ureq::get(url)
        .timeout(std::time::Duration::from_secs(20))
        .call().map_err(|e| e.to_string())?
        .into_string().map_err(|e| e.to_string())
}

// Ссылки вида .../raspisanie/28-12-2026-raspisanie-uchashhihsya/?occurrence=...
fn parse(html: &str) -> Vec<Item> {
    let mut items: Vec<Item> = html
        .split(|c| c == '"' || c == '\'')
        .filter_map(|url| {
            let slug = url.strip_prefix(LIST)?.split('/').next()?;
            if !slug.contains("-raspisanie-") { return None; }
            let p: Vec<&str> = slug.split('-').collect();
            let (d, m, y) = (p.first()?, p.get(1)?, p.get(2)?);
            let who = if slug.contains("prepodavatel") { "преподаватели" } else { "учащиеся" };
            Some(Item {
                key: format!("{y}{m}{d}{who}"),
                title: format!("{d}.{m}.{y} · {who}"),
                url: url.to_string(),
            })
        })
        .collect();
    items.sort_by(|a, b| b.key.cmp(&a.key));
    items.dedup_by(|a, b| a.key == b.key);
    items
}

// На странице дня лежит встроенный просмотрщик .doc
fn viewer(page: &str) -> Option<String> {
    let start = page.find("view.officeapps.live.com/op/embed.aspx?src=")?;
    let rest = &page[start..];
    let end = rest.find(|c| c == '"' || c == '\'' || c == '&').unwrap_or(rest.len());
    Some(format!("https://{}", rest[..end].replace("embed.aspx", "view.aspx")))
}

fn load(state: Arc<Mutex<State>>, ctx: egui::Context) {
    state.lock().unwrap().status = "Загрузка…".into();
    std::thread::spawn(move || {
        let result = get(LIST).map(|h| parse(&h));
        let mut s = state.lock().unwrap();
        match result {
            Ok(items) if !items.is_empty() => { s.items = items; s.status.clear(); }
            Ok(_) => s.status = "На сайте не найдено расписаний".into(),
            Err(e) => s.status = format!("Нет связи с сайтом: {e}"),
        }
        ctx.request_repaint();
    });
}

fn open(item: Item, state: Arc<Mutex<State>>, ctx: egui::Context) {
    state.lock().unwrap().status = "Открываю…".into();
    std::thread::spawn(move || {
        let url = get(&item.url).ok().and_then(|p| viewer(&p)).unwrap_or(item.url);
        let failed = webbrowser::open(&url).is_err();
        state.lock().unwrap().status = if failed { "Не удалось открыть браузер".into() } else { String::new() };
        ctx.request_repaint();
    });
}

struct App { state: Arc<Mutex<State>>, bells: bool }

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.add_space(36.0);
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.bells, false, "Уроки");
                ui.selectable_value(&mut self.bells, true, "Звонки");
            });
            ui.separator();
            egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
                if self.bells {
                    for line in include_str!("../bells.txt").lines() {
                        ui.label(line);
                    }
                    if ui.button("Открыть расписание звонков на сайте").clicked() {
                        let _ = webbrowser::open(BELLS);
                    }
                    return;
                }
                if ui.button("Обновить").clicked() {
                    load(self.state.clone(), ctx.clone());
                }
                let (items, status) = {
                    let s = self.state.lock().unwrap();
                    (s.items.clone(), s.status.clone())
                };
                ui.label(status);
                for item in items {
                    let size = [ui.available_width(), 48.0];
                    if ui.add_sized(size, egui::Button::new(&item.title)).clicked() {
                        open(item, self.state.clone(), ctx.clone());
                    }
                }
            });
        });
    }
}

#[no_mangle]
fn android_main(app: AndroidApp) {
    let options = eframe::NativeOptions {
        event_loop_builder: Some(Box::new(move |b| { b.with_android_app(app); })),
        ..Default::default()
    };
    let _ = eframe::run_native("Расписание МПК", options, Box::new(|cc| {
        cc.egui_ctx.set_zoom_factor(1.3);
        let state = Arc::new(Mutex::new(State::default()));
        load(state.clone(), cc.egui_ctx.clone());
        Ok(Box::new(App { state, bells: false }))
    }));
}
