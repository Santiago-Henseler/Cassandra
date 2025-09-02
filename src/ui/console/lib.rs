use std::sync::{Arc, Mutex};

use egui::Color32;

pub struct ConsoleApp {
    username: String,
    password: String,
    previous_fail: bool,
    pressed_login: bool,
}

impl ConsoleApp {
    pub fn new(previous_fail: bool) -> ConsoleApp {
        ConsoleApp {
            username: "".to_string(),
            password: "".to_string(),
            previous_fail,
            pressed_login: false,
        }
    }

    pub fn get_username(&self) -> &String {
        &self.username
    }

    pub fn get_password(&self) -> &String {
        &self.password
    }

    pub fn get_pressed_login(&self) -> bool {
        self.pressed_login
    }
}

pub struct ConsoleAppWrapper {
    app_data: Arc<Mutex<ConsoleApp>>,
}

impl ConsoleAppWrapper {
    pub fn new(app_data: Arc<Mutex<ConsoleApp>>) -> ConsoleAppWrapper {
        ConsoleAppWrapper { app_data }
    }
}

impl eframe::App for ConsoleAppWrapper {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        let mut app = self.app_data.lock().unwrap();
        ctx.set_visuals(egui::Visuals::light());
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.vertical(|ui| {
                if app.previous_fail {
                    ui.add(egui::Label::new(
                        egui::RichText::new("Credenciales incorrectas, intente nuevamente")
                            .color(Color32::RED),
                    ));
                }
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut app.username)
                            .hint_text("Nombre de usuario"),
                    );
                });
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut app.password)
                            .hint_text("Contraseña")
                            .password(true),
                    );
                });
                if ui.button("Iniciar sesión").clicked() {
                    let ctx = ctx.clone();
                    app.pressed_login = true;
                    std::thread::spawn(move || {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    });
                    return;
                }
            })
        });
    }
}
