use std::collections::HashMap;

use egui::{vec2, Color32, FontId, Painter, Response, Stroke};
use walkers::{extras::Style, Plugin, Position, Projector};

pub struct AirpoirtsShapes {
    data: Vec<HashMap<String, String>>,
    style: Style,
}

impl AirpoirtsShapes {
    pub fn new(data: Vec<HashMap<String, String>>) -> AirpoirtsShapes {
        AirpoirtsShapes {
            data,
            style: Style::default(),
        }
    }

    fn paint_airport_label(
        &self,
        airport: &HashMap<String, String>,
        painter: &Painter,
        screen_position: egui::Vec2,
    ) {
        let offset = vec2(8., 8.);

        if let Some(name) = airport.get("Nombre") {
            let label = painter.layout_no_wrap(
                name.to_string(),
                self.style.label_font.clone(),
                self.style.label_color,
            );

            painter.rect_filled(
                label
                    .rect
                    .translate(screen_position)
                    .translate(offset)
                    .expand(5.),
                10.,
                self.style.label_background,
            );

            painter.galley(
                (screen_position + offset).to_pos2(),
                label,
                egui::Color32::BLACK,
            );
        }
    }

    fn paint_airport_icon(
        &self,
        painter: &Painter,
        screen_position: egui::Vec2,
        hovered: bool,
        radius: f32,
    ) {
        painter.circle(
            screen_position.to_pos2(),
            if hovered { 15.0 } else { radius },
            Color32::WHITE,
            Stroke::new(2., Color32::BLACK.gamma_multiply(0.8)),
        );
        painter.text(
            screen_position.to_pos2(),
            egui::Align2::CENTER_CENTER,
            "✈",
            if hovered {
                FontId::proportional(20.)
            } else {
                self.style.symbol_font.clone()
            },
            Color32::BLACK,
        );
    }
}

impl Plugin for AirpoirtsShapes {
    fn run(&mut self, response: &Response, painter: Painter, projector: &Projector) {
        for airport in &self.data {
            if let (Ok(lon), Ok(lat)) = (
                airport
                    .get("Longitud")
                    .unwrap_or(&"0.0".to_string())
                    .parse::<f64>(),
                airport
                    .get("Latitud")
                    .unwrap_or(&"0.0".to_string())
                    .parse::<f64>(),
            ) {
                let screen_position = projector.project(Position::from_lon_lat(lon, lat));

                self.paint_airport_label(airport, &painter, screen_position);

                let radius = 10.0;

                let hovered = response
                    .hover_pos()
                    .map(|hover_pos| hover_pos.distance(screen_position.to_pos2()) < radius)
                    .unwrap_or(false);

                self.paint_airport_icon(&painter, screen_position, hovered, radius);
            };
        }
    }
}

#[derive(Default, Clone)]
pub struct ClickWatcher {
    pub clicked_at: Option<Position>,
}

impl Plugin for &mut ClickWatcher {
    fn run(&mut self, response: &Response, _painter: Painter, projector: &Projector) {
        if !response.changed() && response.clicked_by(egui::PointerButton::Primary) {
            self.clicked_at = response
                .interact_pointer_pos()
                .map(|p| projector.unproject(p - response.rect.center()));
        }
    }
}
