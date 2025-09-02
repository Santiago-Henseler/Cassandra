use crate::native_protocol::body::Body;
use crate::native_protocol::nperror_enum::NPError;
use crate::native_protocol::utils_native_protocol::ALL;
use crate::native_protocol::utils_native_protocol::ONE;
use crate::ui::demo::aeropuertos;
use crate::ui::demo::aeropuertos::ClickWatcher;
use crate::user::user_struct::User;
use chrono::NaiveDate;
use egui::CollapsingHeader;
use egui::Context;
use egui::Id;
use egui::Ui;
use std::collections::HashMap;
use walkers::Position;
use walkers::{HttpOptions, HttpTiles, Map, MapMemory, Tiles};

use super::flights::Flights;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Provider {
    OpenStreetMap,
    Geoportal,
    MapboxStreets,
    MapboxSatellite,
    LocalTiles,
}

fn http_options() -> HttpOptions {
    HttpOptions {
        // Not sure where to put cache on Android, so it will be disabled for now.
        cache: if cfg!(target_os = "android") || std::env::var("NO_HTTP_CACHE").is_ok() {
            None
        } else {
            Some(".cache".into())
        },
        ..Default::default()
    }
}

fn providers(egui_ctx: Context) -> HashMap<Provider, Box<dyn Tiles + Send>> {
    let mut providers: HashMap<Provider, Box<dyn Tiles + Send>> = HashMap::default();

    providers.insert(
        Provider::OpenStreetMap,
        Box::new(HttpTiles::with_options(
            walkers::sources::OpenStreetMap,
            http_options(),
            egui_ctx.to_owned(),
        )),
    );

    // Pass in a mapbox access token at compile time. May or may not be what you want to do,
    // potentially loading it from application settings instead.
    let mapbox_access_token = "pk.eyJ1IjoiZmVkZXBhZ25vdHRhIiwiYSI6ImNtMmN1YzlpbDE2bWwyanExanp0bThsZ2YifQ.Cl4Yno-8Uufu1jMrC4AFgw";

    // We only show the mapbox map if we have an access token
    providers.insert(
        Provider::MapboxStreets,
        Box::new(HttpTiles::with_options(
            walkers::sources::Mapbox {
                style: walkers::sources::MapboxStyle::Streets,
                access_token: mapbox_access_token.to_string(),
                high_resolution: false,
            },
            http_options(),
            egui_ctx.to_owned(),
        )),
    );
    providers.insert(
        Provider::MapboxSatellite,
        Box::new(HttpTiles::with_options(
            walkers::sources::Mapbox {
                style: walkers::sources::MapboxStyle::Satellite,
                access_token: mapbox_access_token.to_string(),
                high_resolution: true,
            },
            http_options(),
            egui_ctx.to_owned(),
        )),
    );

    providers
}

#[derive(Debug)]
pub struct AirportInfo {
    name: Option<String>,
    date: Option<NaiveDate>,
    triggering_click: Option<Position>,
    changed: bool,
    flights: Vec<HashMap<String, String>>,
}

impl Default for AirportInfo {
    fn default() -> Self {
        Self::new()
    }
}

impl AirportInfo {
    pub fn new() -> AirportInfo {
        AirportInfo {
            name: None,
            date: None,
            triggering_click: None,
            changed: false,
            flights: Vec::new(),
        }
    }

    pub fn set_name(&mut self, name: String) {
        if let Some(curname) = &self.name {
            if curname != &name {
                self.changed = true;
            }
        }
        self.name = Some(name);
    }

    pub fn set_date(&mut self, date: NaiveDate) {
        self.changed = false;
        self.date = Some(date);
    }
}

pub struct MyApp {
    providers: HashMap<Provider, Box<dyn Tiles + Send>>,
    selected_provider: Provider,
    map_memory: MapMemory,
    click_watcher: ClickWatcher,
    airport: AirportInfo,
    flights: Vec<HashMap<String, String>>,
    airports: Vec<HashMap<String, String>>,
    user: User,
    query: String,
    rta_query: String,
}

fn get_airports(user: &mut User) -> Result<Vec<HashMap<String, String>>, NPError> {
    let mut airports: Vec<HashMap<String, String>> = Vec::new();

    let queryt = String::from(
        "SELECT Nombre, Latitud, Longitud, Continente FROM aeropuertos WHERE Continente = America",
    );
    let response = user.send_query(&queryt, 0x2, ALL)?;
    match response.get_body() {
        Body::RowsResult { rows, .. } => {
            airports.extend(rows.to_owned());
        }
        Body::VoidResult() => (),
        _ => {
            unreachable!();
        }
    };
    let queryt =
        String::from("SELECT Nombre, Latitud, Longitud FROM aeropuertos WHERE Continente = Europa");
    let response = user.send_query(&queryt, 0x2, ALL)?;
    match response.get_body() {
        Body::RowsResult { rows, .. } => {
            airports.extend(rows.to_owned());
        }
        Body::VoidResult() => (),
        _ => {
            unreachable!();
        }
    };
    let queryt =
        String::from("SELECT Nombre, Latitud, Longitud FROM aeropuertos WHERE Continente = Asia");
    let response = user.send_query(&queryt, 0x2, ALL)?;
    match response.get_body() {
        Body::RowsResult { rows, .. } => {
            airports.extend(rows.to_owned());
        }
        Body::VoidResult() => (),
        _ => {
            unreachable!();
        }
    };
    let queryt =
        String::from("SELECT Nombre, Latitud, Longitud FROM aeropuertos WHERE Continente = Africa");
    let response = user.send_query(&queryt, 0x2, ALL)?;
    match response.get_body() {
        Body::RowsResult { rows, .. } => {
            airports.extend(rows.to_owned());
        }
        Body::VoidResult() => (),
        _ => {
            unreachable!();
        }
    };
    let queryt = String::from(
        "SELECT Nombre, Latitud, Longitud FROM aeropuertos WHERE Continente = Oceania",
    );
    let response = user.send_query(&queryt, 0x2, ALL)?;
    match response.get_body() {
        Body::RowsResult { rows, .. } => {
            airports.extend(rows.to_owned());
        }
        Body::VoidResult() => (),
        _ => {
            unreachable!();
        }
    };

    Ok(airports)
}

impl MyApp {
    pub fn new(egui_ctx: Context, mut user: User) -> Result<Self, NPError> {
        egui_extras::install_image_loaders(&egui_ctx);
        let mut map_memory = MapMemory::default();
        let _ = map_memory.set_zoom(7.579915);

        let query_init = String::from("USE Aviones");
        let _ = user.send_query(&query_init, 0x2, 1)?;
        Ok(Self {
            providers: providers(egui_ctx.to_owned()),
            selected_provider: Provider::OpenStreetMap,
            map_memory,
            click_watcher: Default::default(),
            airport: AirportInfo::new(),
            airports: get_airports(&mut user)?,
            flights: Vec::new(),
            user,
            query: String::new(),
            rta_query: String::new(),
        })
    }

    fn get_coords_of_airport(&self, airport: &HashMap<String, String>) -> (f64, f64) {
        let lon = airport
            .get("Longitud")
            .unwrap_or(&"0.0".to_string())
            .parse::<f64>()
            .unwrap_or(0.0);
        let lat = airport
            .get("Latitud")
            .unwrap_or(&"0.0".to_string())
            .parse::<f64>()
            .unwrap_or(0.0);
        (lon, lat)
    }

    fn click_is_on_airport(&self, lon: f64, lat: f64, position_last_click: Position) -> bool {
        ((lon as f32 - (80.0 / self.map_memory.zoom()) * 0.009)
            ..(lon as f32 + (80.0 / self.map_memory.zoom()) * 0.009))
            .contains(&(position_last_click.lon() as f32))
            && ((lat as f32 - (80.0 / self.map_memory.zoom()) * 0.009)
                ..(lat as f32 + (80.0 / self.map_memory.zoom()) * 0.009))
                .contains(&(position_last_click.lat() as f32))
    }

    fn clicked_airport(&mut self) {
        if let Some(position_last_click) = self.click_watcher.clicked_at {
            for airport in &self.airports {
                let (lon, lat) = self.get_coords_of_airport(airport);
                if self.click_is_on_airport(lon, lat, position_last_click) {
                    if let (Some(curname), Some(air_name)) =
                        (&self.airport.name, airport.get("Nombre"))
                    {
                        if curname != air_name {
                            self.airport.changed = true;
                            self.airport.name = Some(air_name.to_string());
                            self.airport.triggering_click = Some(position_last_click);
                        } else {
                            self.airport.changed = false;
                        }
                    } else if let Some(air_name) = airport.get("Nombre") {
                        self.airport.changed = true;
                        self.airport.name = Some(air_name.to_string());
                        self.airport.triggering_click = Some(position_last_click);
                    }
                    return;
                }
            }
            self.airport.name = None;
            self.airport.date = None;
            self.airport.changed = false;
            self.airport.triggering_click = None;
        }
    }

    fn show_map(&mut self, rimless: egui::Frame, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(rimless)
            .show(ctx, |ui| {
                let my_position = Position::from_lon_lat(-58.5358, -34.8222);

                let tiles = self
                    .providers
                    .get_mut(&self.selected_provider)
                    .unwrap()
                    .as_mut();

                let attribution = tiles.attribution();

                let map = Map::new(Some(tiles), &mut self.map_memory, my_position);

                let map = map
                    .with_plugin(aeropuertos::AirpoirtsShapes::new(self.airports.clone()))
                    .with_plugin(&mut self.click_watcher)
                    .with_plugin(Flights::new(self.flights.clone()));

                ui.add(map);
                {
                    use crate::ui::demo::windows::*;
                    zoom(ui, &mut self.map_memory);
                    acknowledge(ui, attribution);
                }
            });
    }

    fn get_flights(&mut self) -> Result<(), NPError> {
        let mut airport = String::from("");
        if let Some(name) = &self.airport.name {
            airport = name.to_string();
            if self.airport.changed {
                if let Some(date) = self.airport.date {
                    let query = format!("SELECT Salida, Destino, Horario_salida, Horario_llegada,Numero,Velocidad, Fecha FROM vuelos WHERE Fecha = {:?} AND (Salida = {:?} OR Destino = {:?});", date.to_string(), name, name);

                    let response = self.user.send_query(&query, 0x2, ALL)?;

                    if let Body::RowsResult { rows, .. } = response.get_body() {
                        self.airport.flights = rows.to_owned();
                    }
                }
            }
        }
        self.show_flights(airport)
    }

    fn show_flights(&mut self, airport: String) -> Result<(), NPError> {
        self.flights.clear();
        let query = format!("SELECT Destino_x, Destino_y, Numero FROM vuelos WHERE Fecha = {:?} AND (Salida = {:?} OR Destino = {:?});", chrono::offset::Utc::now().date_naive().to_string(), airport, airport);
        let response = self.user.send_query(&query, 0x2, ONE)?;
        if let Body::RowsResult { rows, size, .. } = response.get_body() {
            if size == &0 {
                return Ok(());
            }
            for flight in rows {
                self.flights.push(flight.clone());
            }
        }
        Ok(())
    }

    fn show_departures_panel(&mut self, ui: &mut Ui) {
        egui::TopBottomPanel::top("departures_panel")
            .resizable(false)
            .min_height(ui.available_height() / 2.0)
            .show_inside(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.heading(egui::RichText::new("Salidas").size(20.0));
                });
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.with_layout(
                        egui::Layout::top_down(egui::Align::LEFT).with_cross_justify(true),
                        |ui| {
                            self.show_flights_text(false, ui);
                            ui.add_space(10.0);
                        },
                    );
                });
            });
    }

    fn show_arrivals_panel(&mut self, ui: &mut Ui) {
        egui::TopBottomPanel::top("arrivals_panel")
            .resizable(false)
            .min_height(ui.available_height())
            .show_inside(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.heading(egui::RichText::new("Llegadas").size(20.0));
                });
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.with_layout(
                        egui::Layout::top_down(egui::Align::LEFT).with_cross_justify(true),
                        |ui| {
                            self.show_flights_text(true, ui);
                            ui.add_space(10.0);
                        },
                    );
                });
            });
    }

    fn show_flights_text(&mut self, arrival: bool, ui: &mut Ui) {
        if let (Some(airport), Some(fecha)) = (&self.airport.name, &self.airport.date) {
            for departures in &self.airport.flights {
                let (salida, destino, horario_llegada, horario_salida, numero, velocidad) =
                    get_flight_info(departures);
                if (&salida == airport && !arrival) || (arrival && &destino == airport) {
                    ui.horizontal(|ui| {
                        CollapsingHeader::new("Vuelo ".to_string() + numero.as_str())
                            .default_open(false)
                            .show(ui, |ui| {
                                ui.label(
                                    egui::RichText::new(if arrival { salida } else { destino })
                                        .size(15.0),
                                );

                                ui.group(|ui| {
                                    ui.label(format!("Velocidad: {velocidad}"));
                                });

                                ui.horizontal(|ui| {
                                    ui.group(|ui| {
                                        ui.label("Salida:");
                                        ui.label(horario_salida);
                                    });
                                    ui.group(|ui| {
                                        ui.label("Llegada:");
                                        ui.label(horario_llegada);
                                    });
                                });
                            });
                        if ui.button("❌").clicked() {
                            let query = format!(
                                "DELETE * FROM vuelos WHERE Fecha = {:?} AND Numero = {:?};",
                                fecha.to_string(),
                                numero
                            );
                            let _ = self.user.send_query(&query, 0x2, ONE);
                            self.airport.changed = true;
                        }
                    });
                }
            }
            ui.add_space(10.0);
        }
    }

    fn show_date_selector(&mut self, ui: &mut Ui) {
        #[cfg(feature = "chrono")]
        {
            ui.horizontal(|ui| {
                let prev_date = &self.airport.date.clone();
                let date = self
                    .airport
                    .date
                    .get_or_insert_with(|| chrono::offset::Utc::now().date_naive());
                ui.add_space(10.0);
                ui.add(egui::Label::new(
                    egui::RichText::new("Seleccionar fecha para ver vuelos: ").size(16.0),
                ));
                ui.add(egui_extras::DatePickerButton::new(date).format("%d-%m-%Y"));
                ui.add_space(10.0);
                if *prev_date != self.airport.date {
                    self.airport.changed = true;
                }
            });
            ui.add(egui::Separator::default().grow(15.0));
        }
    }

    fn show_flights_info(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left(Id::new("left panel"))
            .min_width(400.0)
            .max_width(400.0)
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    if let Some(name) = &self.airport.name {
                        ui.add_space(10.0);
                        ui.heading(egui::RichText::new(name.to_string()).size(26.0).monospace())
                            .highlight();
                        ui.add_space(10.0);
                    }
                    ui.add(egui::Separator::default().grow(15.0));
                });

                {
                    self.show_date_selector(ui);
                    let _ = self.get_flights();
                    self.show_departures_panel(ui);
                    self.show_arrivals_panel(ui);
                }
            });
    }
}

fn get_flight_info(
    d: &HashMap<String, String>,
) -> (String, String, String, String, String, String) {
    if let (Some(s), Some(d), Some(hl), Some(hs), Some(numero), Some(v)) = (
        d.get("Salida"),
        d.get("Destino"),
        d.get("Horario_llegada"),
        d.get("Horario_salida"),
        d.get("Numero"),
        d.get("Velocidad"),
    ) {
        (
            s.to_string(),
            d.to_string(),
            hl.to_string(),
            hs.to_string(),
            numero.to_string(),
            v.to_string(),
        )
    } else {
        unreachable!();
    }
}

impl eframe::App for MyApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let rimless = egui::Frame {
            fill: ctx.style().visuals.panel_fill,
            ..Default::default()
        };
        if self.map_memory.zoom() > 9.200984 {
            let _ = self.map_memory.set_zoom(9.200984);
        }
        self.clicked_airport();
        if let (Some(tc), Some(click_w)) =
            (self.airport.triggering_click, self.click_watcher.clicked_at)
        {
            if tc == click_w {
                self.show_flights_info(ctx);
            }
        }

        self.show_map(rimless, ctx);

        egui::Area::new(Id::new("console"))
            .fixed_pos(egui::pos2(0.0, ctx.screen_rect().height() - 40.0))
            .show(ctx, |ui| {
                ui.allocate_space(egui::vec2(0.0, 10.0));
                ui.painter()
                    .rect_filled(ui.max_rect(), 0.0, egui::Color32::BLACK);
                ui.painter().rect_stroke(
                    ui.max_rect(),
                    0.5,
                    egui::Stroke {
                        width: 2.0,
                        color: egui::Color32::DARK_GRAY,
                    },
                );

                ui.add(
                    egui::Label::new(
                        egui::RichText::new("Introduce una query:")
                            .size(16.0)
                            .color(egui::Color32::WHITE),
                    )
                    .halign(egui::Align::RIGHT),
                );

                ui.group(|ui| {
                    let response = ui.text_edit_singleline(&mut self.query);

                    if response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        match self.user.send_query(&self.query, 0x2, ALL) {
                            Err(e) => self.rta_query = e.to_string(),
                            Ok(_) => self.rta_query = "Query ejecutada correctamente".to_string(),
                        };
                        self.query.clear();
                    }

                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(&self.rta_query)
                                .size(14.0)
                                .color(egui::Color32::WHITE),
                        )
                        .halign(egui::Align::RIGHT),
                    );
                });
            });
    }
}
