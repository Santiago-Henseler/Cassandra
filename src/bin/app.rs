use aerolineas_rusticas::config::config_struct::Config;
use aerolineas_rusticas::native_protocol::nperror_enum::NPError;
use aerolineas_rusticas::ui::demo::lib::MyApp;
use aerolineas_rusticas::ui::login::lib::{LoginApp, LoginAppWrapper};
use aerolineas_rusticas::user::user_struct::User;
use sasl::common::Credentials;
use std::sync::{Arc, Mutex};

fn main() -> Result<(), NPError> {
    let ips = vec![
        "172.20.10.2".to_string(),
        "172.20.10.3".to_string(),
        "172.20.10.4".to_string(),
        "172.20.10.5".to_string(),
        "172.20.10.6".to_string(),
        "172.20.10.7".to_string(),
        "172.20.10.8".to_string(),
        "172.20.10.9".to_string(),
    ];

    let config = Config::new()?;

    if config.get_with_auth() {
        let options = eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default().with_inner_size([300.0, 100.0]),
            ..Default::default()
        };
        let mut user: Option<User> = None;
        let mut login_failed = false;
        while user.is_none() {
            let login_app = LoginApp::new(login_failed);
            login_failed = true;
            let shared_login_app = Arc::new(Mutex::new(login_app));
            let login_app_thread = Arc::clone(&shared_login_app);

            eframe::run_native(
                "Planes",
                options.clone(),
                Box::new(|_| Ok(Box::new(LoginAppWrapper::new(login_app_thread.clone())))),
            )
            .map_err(|e| NPError::ServerError(e.to_string()))?;
            let app = shared_login_app.lock().unwrap();
            if !app.get_pressed_login() {
                return Ok(());
            }
            let creds = Credentials::default()
                .with_username(app.get_username())
                .with_password(app.get_password());
            user = match User::start_up(ips.clone(), Some(creds)) {
                Ok(u) => Some(u),
                Err(_) => None,
            }
        }

        eframe::run_native(
            "Planes",
            Default::default(),
            Box::new(|cc| Ok(Box::new(MyApp::new(cc.egui_ctx.clone(), user.unwrap())?))),
        )
        .map_err(|e| NPError::ServerError(e.to_string()))
    } else {
        let user = User::start_up(ips, None)?;

        eframe::run_native(
            "Planes",
            Default::default(),
            Box::new(|cc| Ok(Box::new(MyApp::new(cc.egui_ctx.clone(), user)?))),
        )
        .map_err(|e| NPError::ServerError(e.to_string()))
    }
}
