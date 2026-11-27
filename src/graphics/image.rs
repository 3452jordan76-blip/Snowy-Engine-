use std::path::Path;

pub struct ImageData {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl ImageData {
    pub fn load_png(path: &Path) -> Result<Self, String> {
        let data = std::fs::read(path)
            .map_err(|error| error.to_string())?;

        Self::from_bytes(&data)
    }

    pub fn from_bytes(data: &[u8]) -> Result<Self, String> {
        let image = image::load_from_memory(data)
            .map_err(|error| error.to_string())?;

        let rgba = image.to_rgba8();

        Ok(Self {
            width: rgba.width(),
            height: rgba.height(),
            pixels: rgba.into_raw(),
        })
    }

    pub fn crop(
        &self,
        x: u32,
        y: u32,
        width: u32,
        height: u32,
    ) -> Result<Self, String> {
        if width == 0 || height == 0 {
            return Err("El recorte no puede tener tamaño cero".to_string());
        }

        let right = x.checked_add(width)
            .ok_or("Coordenada horizontal fuera de rango")?;

        let bottom = y.checked_add(height)
            .ok_or("Coordenada vertical fuera de rango")?;

        if right > self.width || bottom > self.height {
            return Err("El recorte excede los límites de la imagen".to_string());
        }

        let source_stride = (self.width as usize)
            .checked_mul(4)
            .ok_or("Tamaño de imagen demasiado grande")?;

        let row_bytes = (width as usize)
            .checked_mul(4)
            .ok_or("Tamaño de recorte demasiado grande")?;

        let expected_size = source_stride
            .checked_mul(self.height as usize)
            .ok_or("Tamaño de imagen demasiado grande")?;

        if self.pixels.len() < expected_size {
            return Err("Los datos de píxeles están incompletos".to_string());
        }

        let capacity = row_bytes
            .checked_mul(height as usize)
            .ok_or("Tamaño de recorte demasiado grande")?;

        let mut pixels = Vec::with_capacity(capacity);

        for row in y..bottom {
            let start = (row as usize)
                .checked_mul(source_stride)
                .and_then(|offset| offset.checked_add(x as usize * 4))
                .ok_or("Posición de píxeles fuera de rango")?;

            let end = start + row_bytes;

            pixels.extend_from_slice(
                self.pixels.get(start..end)
                    .ok_or("No se pudo leer la fila de píxeles")?
            );
        }

        Ok(Self {
            width,
            height,
            pixels,
        })
    }

    pub fn pixel_count(&self) -> usize {
        self.width as usize * self.height as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recorta_un_rectangulo_rgba() {
        let image = ImageData {
            width: 2,
            height: 2,
            pixels: vec![
                1, 1, 1, 255, 2, 2, 2, 255,
                3, 3, 3, 255, 4, 4, 4, 255,
            ],
        };

        let cropped = image.crop(1, 0, 1, 2).unwrap();

        assert_eq!(cropped.width, 1);
        assert_eq!(cropped.height, 2);
        assert_eq!(
            cropped.pixels,
            vec![2, 2, 2, 255, 4, 4, 4, 255]
        );
    }

    #[test]
    fn rechaza_recortes_fuera_de_la_imagen() {
        let image = ImageData {
            width: 2,
            height: 2,
            pixels: vec![0; 16],
        };

        assert!(image.crop(1, 1, 2, 2).is_err());
        assert!(image.crop(0, 0, 0, 1).is_err());
    }
}
