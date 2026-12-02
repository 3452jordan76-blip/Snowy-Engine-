#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VirtualResolution {
    pub width: f32,
    pub height: f32,
}

impl VirtualResolution {
    pub const FNF: Self = Self {
        width: 1280.0,
        height: 720.0,
    };

    pub fn new(width: f32, height: f32) -> Option<Self> {
        if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
            return None;
        }

        Some(Self { width, height })
    }

    /// Convierte coordenadas virtuales (origen arriba a la izquierda)
    /// a [centro_x, centro_y, ancho, alto] en NDC del viewport.
    pub fn to_ndc_rect(&self, x: f32, y: f32, width: f32, height: f32) -> Option<[f32; 4]> {
        let values = [self.width, self.height, x, y, width, height];

        if values.iter().any(|v| !v.is_finite())
            || self.width <= 0.0
            || self.height <= 0.0
            || width <= 0.0
            || height <= 0.0
        {
            return None;
        }

        let center_x = x + width * 0.5;
        let center_y = y + height * 0.5;

        Some([
            (center_x / self.width) * 2.0 - 1.0,
            1.0 - (center_y / self.height) * 2.0,
            (width / self.width) * 2.0,
            (height / self.height) * 2.0,
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::VirtualResolution;

    #[test]
    fn convierte_rectangulo_completo() {
        let rect = VirtualResolution::FNF
            .to_ndc_rect(0.0, 0.0, 1280.0, 720.0)
            .unwrap();

        assert_eq!(rect, [0.0, 0.0, 2.0, 2.0]);
    }

    #[test]
    fn conserva_posiciones_virtuales() {
        let resolution = VirtualResolution::FNF;

        let top_left = resolution.to_ndc_rect(0.0, 0.0, 100.0, 100.0).unwrap();

        let center = resolution.to_ndc_rect(590.0, 310.0, 100.0, 100.0).unwrap();

        assert!((top_left[0] - (-0.921875)).abs() < 0.0001);
        assert!((top_left[1] - 0.8611111).abs() < 0.0001);
        assert!((center[0] - 0.0).abs() < 0.0001);
        assert!((center[1] - 0.0).abs() < 0.0001);
    }

    #[test]
    fn rechaza_dimensiones_invalidas() {
        let resolution = VirtualResolution::FNF;

        assert!(resolution.to_ndc_rect(0.0, 0.0, -100.0, 100.0).is_none());
        assert!(resolution.to_ndc_rect(0.0, 0.0, 100.0, 0.0).is_none());
    }
}
