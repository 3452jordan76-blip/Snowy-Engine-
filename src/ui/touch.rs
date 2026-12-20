//! Entrada táctil: mapeo de toques a zonas (carriles) con soporte multitáctil.
//!
//! Lógica pura, sin dibujo ni dependencias de plataforma. La app traduce los
//! eventos del sistema a [`TouchKind`], convierte los píxeles con [`Letterbox`]
//! y consulta los cambios de zona que devuelve [`TouchTracker`].

use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchKind {
    Started,
    Moved,
    Ended,
    Cancelled,
}

/// Rectángulo en coordenadas virtuales. Los bordes pueden ser infinitos.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Zone {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Zone {
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }

    /// Zona agrandada `amount` hacia todos los lados (área de toque mayor que el dibujo).
    pub fn expanded(&self, amount: f32) -> Zone {
        Zone {
            left: self.left - amount,
            top: self.top - amount,
            right: self.right + amount,
            bottom: self.bottom + amount,
        }
    }
}

/// Área de juego con barras negras (misma regla que el dibujo en `snowy.rs`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Letterbox {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    virtual_w: f32,
    virtual_h: f32,
}

impl Letterbox {
    pub fn new(screen_w: f32, screen_h: f32, virtual_w: f32, virtual_h: f32) -> Option<Self> {
        let values = [screen_w, screen_h, virtual_w, virtual_h];
        if values.iter().any(|v| !v.is_finite() || *v <= 0.0) {
            return None;
        }

        let target = virtual_w / virtual_h;
        let aspect = screen_w / screen_h;
        let (width, height) = if aspect > target {
            (screen_h * target, screen_h)
        } else {
            (screen_w, screen_w / target)
        };

        Some(Self {
            x: (screen_w - width) * 0.5,
            y: (screen_h - height) * 0.5,
            width,
            height,
            virtual_w,
            virtual_h,
        })
    }

    /// Píxeles de pantalla a coordenadas virtuales. No recorta: un toque en
    /// las barras negras da valores fuera de `0..virtual`.
    pub fn to_virtual(&self, px: f32, py: f32) -> Option<(f32, f32)> {
        if !px.is_finite() || !py.is_finite() {
            return None;
        }

        Some((
            (px - self.x) / self.width * self.virtual_w,
            (py - self.y) / self.height * self.virtual_h,
        ))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HitboxLayout {
    zones: Vec<Zone>,
    layers: Vec<i32>,
}

impl HitboxLayout {
    /// Todas las zonas en la capa 0.
    pub fn new(zones: Vec<Zone>) -> Self {
        let layers = vec![0; zones.len()];
        Self { zones, layers }
    }

    /// Zonas con capa. Gana la capa más alta; a igual capa, la definida después.
    pub fn with_layers(zones: Vec<(Zone, i32)>) -> Self {
        let (zones, layers): (Vec<Zone>, Vec<i32>) = zones.into_iter().unzip();
        Self { zones, layers }
    }

    /// Cuatro carriles verticales iguales. Los bordes exteriores se extienden
    /// al infinito para que toda la pantalla (incluidas las barras) responda.
    pub fn four_lanes(virtual_w: f32) -> Self {
        let quarter = virtual_w / 4.0;
        let zones = (0..4)
            .map(|i| Zone {
                left: if i == 0 { f32::NEG_INFINITY } else { quarter * i as f32 },
                right: if i == 3 { f32::INFINITY } else { quarter * (i + 1) as f32 },
                top: f32::NEG_INFINITY,
                bottom: f32::INFINITY,
            })
            .collect();

        Self::new(zones)
    }

    pub fn len(&self) -> usize {
        self.zones.len()
    }

    pub fn is_empty(&self) -> bool {
        self.zones.is_empty()
    }

    /// Índice de la zona más alta que contiene el punto. A igual capa gana la
    /// definida después (la que queda "encima").
    pub fn zone_at(&self, x: f32, y: f32) -> Option<usize> {
        let mut best: Option<usize> = None;

        for (index, zone) in self.zones.iter().enumerate() {
            if !zone.contains(x, y) {
                continue;
            }
            match best {
                Some(current) if self.layers[index] < self.layers[current] => {}
                _ => best = Some(index),
            }
        }

        best
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ZoneChange {
    pub zone: usize,
    pub down: bool,
}

/// Sigue cada dedo por su id. Cada dedo queda ligado a la zona donde empezó
/// (versión 1: sin deslizar entre zonas). Una zona está pulsada mientras tenga
/// al menos un dedo.
pub struct TouchTracker {
    layout: HitboxLayout,
    fingers: HashMap<u64, usize>,
    counts: Vec<u32>,
}

impl TouchTracker {
    pub fn new(layout: HitboxLayout) -> Self {
        let zones = layout.len();
        Self {
            layout,
            fingers: HashMap::new(),
            counts: vec![0; zones],
        }
    }

    pub fn is_down(&self, zone: usize) -> bool {
        self.counts.get(zone).is_some_and(|&count| count > 0)
    }

    /// Procesa un evento con coordenadas virtuales y devuelve los cambios de
    /// estado de zona que provocó (vacío si no hubo ninguno).
    pub fn handle(&mut self, kind: TouchKind, id: u64, x: f32, y: f32) -> Vec<ZoneChange> {
        let mut changes = Vec::new();

        match kind {
            TouchKind::Started => {
                // Por si el sistema reutiliza un id sin avisar del final.
                self.release_finger(id, &mut changes);

                if let Some(zone) = self.layout.zone_at(x, y) {
                    self.fingers.insert(id, zone);
                    self.counts[zone] += 1;
                    if self.counts[zone] == 1 {
                        changes.push(ZoneChange { zone, down: true });
                    }
                }
            }
            TouchKind::Moved => {}
            TouchKind::Ended | TouchKind::Cancelled => {
                self.release_finger(id, &mut changes);
            }
        }

        changes
    }

    /// Suelta todo (al perder el foco o cambiar de pantalla).
    pub fn release_all(&mut self) -> Vec<ZoneChange> {
        self.fingers.clear();

        let mut changes = Vec::new();
        for (zone, count) in self.counts.iter_mut().enumerate() {
            if *count > 0 {
                *count = 0;
                changes.push(ZoneChange { zone, down: false });
            }
        }
        changes
    }

    fn release_finger(&mut self, id: u64, changes: &mut Vec<ZoneChange>) {
        if let Some(zone) = self.fingers.remove(&id) {
            self.counts[zone] = self.counts[zone].saturating_sub(1);
            if self.counts[zone] == 0 {
                changes.push(ZoneChange { zone, down: false });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(zone: usize) -> ZoneChange {
        ZoneChange { zone, down: true }
    }

    fn release(zone: usize) -> ZoneChange {
        ZoneChange { zone, down: false }
    }

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.01
    }

    #[test]
    fn letterbox_16_9_escala_sin_barras() {
        let lb = Letterbox::new(1920.0, 1080.0, 1280.0, 720.0).unwrap();
        let (cx, cy) = lb.to_virtual(960.0, 540.0).unwrap();
        assert!(near(cx, 640.0) && near(cy, 360.0));
        let (ex, ey) = lb.to_virtual(1920.0, 1080.0).unwrap();
        assert!(near(ex, 1280.0) && near(ey, 720.0));
    }

    #[test]
    fn letterbox_panoramico_tiene_barras_laterales() {
        let lb = Letterbox::new(2400.0, 1080.0, 1280.0, 720.0).unwrap();
        let (x0, y0) = lb.to_virtual(240.0, 0.0).unwrap();
        assert!(near(x0, 0.0) && near(y0, 0.0));
        let (x1, y1) = lb.to_virtual(2160.0, 1080.0).unwrap();
        assert!(near(x1, 1280.0) && near(y1, 720.0));
        let (bar, _) = lb.to_virtual(0.0, 540.0).unwrap();
        assert!(near(bar, -160.0));
    }

    #[test]
    fn letterbox_rechaza_valores_invalidos() {
        assert!(Letterbox::new(0.0, 1080.0, 1280.0, 720.0).is_none());
        assert!(Letterbox::new(f32::NAN, 1080.0, 1280.0, 720.0).is_none());
        let lb = Letterbox::new(1920.0, 1080.0, 1280.0, 720.0).unwrap();
        assert!(lb.to_virtual(f32::NAN, 0.0).is_none());
    }

    #[test]
    fn cuatro_carriles_cubren_toda_la_pantalla() {
        let layout = HitboxLayout::four_lanes(1280.0);
        assert_eq!(layout.len(), 4);
        assert_eq!(layout.zone_at(100.0, 300.0), Some(0));
        assert_eq!(layout.zone_at(319.0, 0.0), Some(0));
        assert_eq!(layout.zone_at(320.0, 0.0), Some(1));
        assert_eq!(layout.zone_at(639.0, 0.0), Some(1));
        assert_eq!(layout.zone_at(640.0, 0.0), Some(2));
        assert_eq!(layout.zone_at(1279.0, 0.0), Some(3));
        assert_eq!(layout.zone_at(-50.0, -100.0), Some(0));
        assert_eq!(layout.zone_at(5000.0, 5000.0), Some(3));
        assert_eq!(layout.zone_at(f32::NAN, 0.0), None);
    }

    #[test]
    fn dos_dedos_en_zonas_distintas() {
        let mut t = TouchTracker::new(HitboxLayout::four_lanes(1280.0));
        assert_eq!(t.handle(TouchKind::Started, 1, 100.0, 0.0), vec![press(0)]);
        assert_eq!(t.handle(TouchKind::Started, 2, 1000.0, 0.0), vec![press(3)]);
        assert!(t.is_down(0) && t.is_down(3));
        assert_eq!(t.handle(TouchKind::Ended, 1, 100.0, 0.0), vec![release(0)]);
        assert!(!t.is_down(0) && t.is_down(3));
    }

    #[test]
    fn dos_dedos_en_la_misma_zona() {
        let mut t = TouchTracker::new(HitboxLayout::four_lanes(1280.0));
        assert_eq!(t.handle(TouchKind::Started, 1, 100.0, 0.0), vec![press(0)]);
        assert!(t.handle(TouchKind::Started, 2, 150.0, 0.0).is_empty());
        assert!(t.handle(TouchKind::Ended, 1, 100.0, 0.0).is_empty());
        assert!(t.is_down(0));
        assert_eq!(t.handle(TouchKind::Ended, 2, 150.0, 0.0), vec![release(0)]);
        assert!(!t.is_down(0));
    }

    #[test]
    fn cancelar_libera_la_zona() {
        let mut t = TouchTracker::new(HitboxLayout::four_lanes(1280.0));
        t.handle(TouchKind::Started, 5, 700.0, 0.0);
        assert_eq!(t.handle(TouchKind::Cancelled, 5, 0.0, 0.0), vec![release(2)]);
    }

    #[test]
    fn mover_no_cambia_de_zona() {
        let mut t = TouchTracker::new(HitboxLayout::four_lanes(1280.0));
        t.handle(TouchKind::Started, 1, 100.0, 0.0);
        assert!(t.handle(TouchKind::Moved, 1, 700.0, 0.0).is_empty());
        assert!(t.is_down(0) && !t.is_down(2));
    }

    #[test]
    fn id_reutilizado_libera_la_zona_anterior() {
        let mut t = TouchTracker::new(HitboxLayout::four_lanes(1280.0));
        t.handle(TouchKind::Started, 1, 100.0, 0.0);
        assert_eq!(
            t.handle(TouchKind::Started, 1, 700.0, 0.0),
            vec![release(0), press(2)]
        );
    }

    #[test]
    fn release_all_suelta_todo() {
        let mut t = TouchTracker::new(HitboxLayout::four_lanes(1280.0));
        t.handle(TouchKind::Started, 1, 100.0, 0.0);
        t.handle(TouchKind::Started, 2, 1000.0, 0.0);
        let mut changes = t.release_all();
        changes.sort_by_key(|c| c.zone);
        assert_eq!(changes, vec![release(0), release(3)]);
        assert!(!t.is_down(0) && !t.is_down(3));
        assert!(t.release_all().is_empty());
    }

    #[test]
    fn ignora_toques_fuera_de_las_zonas_y_ids_desconocidos() {
        let layout = HitboxLayout::new(vec![Zone {
            left: 0.0,
            top: 0.0,
            right: 100.0,
            bottom: 100.0,
        }]);
        let mut t = TouchTracker::new(layout);
        assert!(t.handle(TouchKind::Started, 1, 500.0, 500.0).is_empty());
        assert!(t.handle(TouchKind::Ended, 1, 500.0, 500.0).is_empty());
        assert!(t.handle(TouchKind::Ended, 99, 0.0, 0.0).is_empty());
        assert!(!t.is_down(0));
    }

    fn solid(left: f32, top: f32, right: f32, bottom: f32) -> Zone {
        Zone { left, top, right, bottom }
    }

    fn everywhere() -> Zone {
        solid(f32::NEG_INFINITY, f32::NEG_INFINITY, f32::INFINITY, f32::INFINITY)
    }

    /// Fondo a pantalla completa (capa 0) con un botón encima (capa 10).
    fn fondo_con_boton() -> TouchTracker {
        TouchTracker::new(HitboxLayout::with_layers(vec![
            (everywhere(), 0),
            (solid(100.0, 100.0, 200.0, 200.0), 10),
        ]))
    }

    #[test]
    fn el_boton_encima_consume_el_toque() {
        let mut t = fondo_con_boton();
        assert_eq!(t.handle(TouchKind::Started, 1, 150.0, 150.0), vec![press(1)]);
        assert!(t.is_down(1) && !t.is_down(0));
    }

    #[test]
    fn fuera_del_boton_el_toque_va_al_fondo() {
        let mut t = fondo_con_boton();
        assert_eq!(t.handle(TouchKind::Started, 1, 500.0, 500.0), vec![press(0)]);
        assert!(t.is_down(0) && !t.is_down(1));
    }

    #[test]
    fn la_capa_manda_aunque_el_boton_se_defina_antes() {
        let mut t = TouchTracker::new(HitboxLayout::with_layers(vec![
            (solid(100.0, 100.0, 200.0, 200.0), 10),
            (everywhere(), 0),
        ]));
        assert_eq!(t.handle(TouchKind::Started, 1, 150.0, 150.0), vec![press(0)]);
    }

    #[test]
    fn a_igual_capa_gana_la_zona_definida_despues() {
        let layout = HitboxLayout::with_layers(vec![
            (solid(0.0, 0.0, 100.0, 100.0), 5),
            (solid(50.0, 50.0, 150.0, 150.0), 5),
        ]);
        assert_eq!(layout.zone_at(75.0, 75.0), Some(1));
        assert_eq!(layout.zone_at(10.0, 10.0), Some(0));
    }

    #[test]
    fn deslizar_no_cambia_de_capa() {
        let mut t = fondo_con_boton();
        // Empieza en el fondo y se desliza sobre el botón: sigue siendo del fondo.
        t.handle(TouchKind::Started, 1, 500.0, 500.0);
        assert!(t.handle(TouchKind::Moved, 1, 150.0, 150.0).is_empty());
        assert!(t.is_down(0) && !t.is_down(1));
        // Empieza en el botón y se desliza fuera: sigue siendo del botón.
        t.handle(TouchKind::Started, 2, 150.0, 150.0);
        assert!(t.handle(TouchKind::Moved, 2, 900.0, 900.0).is_empty());
        assert!(t.is_down(1));
    }

    #[test]
    fn expanded_agranda_el_area_de_toque() {
        let base = solid(100.0, 100.0, 200.0, 200.0);
        assert!(!base.contains(90.0, 90.0));
        let grande = base.expanded(16.0);
        assert!(grande.contains(90.0, 90.0));
        assert!(!grande.contains(80.0, 150.0));
    }
}
