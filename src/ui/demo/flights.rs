use std::collections::HashMap;

use egui::{Color32, Painter, Response};
use walkers::{extras::Style, Plugin, Position, Projector};

pub struct Flights {
    style: Style,
    flights: Vec<HashMap<String, String>>,
}

impl Flights {
    pub fn new(flights: Vec<HashMap<String, String>>) -> Flights {
        Flights {
            style: Style::default(),
            flights,
        }
    }

    fn paint_airport_icon(&self, painter: &Painter, screen_position: egui::Vec2) {
        painter.text(
            screen_position.to_pos2(),
            egui::Align2::CENTER_CENTER,
            "✈",
            self.style.symbol_font.clone(),
            Color32::BLACK,
        );
    }
}

impl Plugin for Flights {
    fn run(&mut self, _response: &Response, painter: Painter, projector: &Projector) {
        if self.flights.is_empty() {
            return;
        }

        for flight in &self.flights {
            if let (Ok(lon), Ok(lat)) = (
                flight
                    .get("Destino_x")
                    .unwrap_or(&"0.0".to_string())
                    .parse::<f64>(),
                flight
                    .get("Destino_y")
                    .unwrap_or(&"0.0".to_string())
                    .parse::<f64>(),
            ) {
                let screen_position = projector.project(Position::from_lon_lat(lon, lat));
                self.paint_airport_icon(&painter, screen_position);
            };
        }
    }
}
