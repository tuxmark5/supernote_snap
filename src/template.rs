/**************************************************************************************************/

/// What a page has printed on it, as far as lines snap to it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Template {
    /// The 5 mm grid of the note app. Stands for all others too.
    #[default]
    Square,

    /// Those of `templates/`.
    Isometric,
}

impl Template {
    /// In the order of their numbers.
    pub const ALL: [Self; 2] = [Self::Square, Self::Isometric];

    /// Takes the name that the note app has for it, with some prefix of its own.
    pub fn from_name(name: &str) -> Self {
        if name.contains("isometric_5mm") {
            Self::Isometric
        } else {
            Self::Square
        }
    }

    /// The distance between two points where its lines cross, along any of them; in pixels.
    pub fn pitch(self) -> f64 {
        match self {
            Self::Square => 59.0,
            Self::Isometric => 60.0,
        }
    }

    /// Whether one of its lines goes through a pixel of a page of that size.
    pub fn has_line(self, x: i32, y: i32, (width, height): (i32, i32)) -> bool {
        match self {
            Self::Square => {
                let (left, top) = if width > height { (50, 53) } else { (52, 50) };
                (x - left) % 59 == 0 || (y - top) % 59 == 0
            }

            Self::Isometric => {
                // How far slanted lines are, down or up; times 52.
                let is_close = |slope: i32| {
                    let offset = ((y - height / 2) * 52 - slope * x * 30).rem_euclid(60 * 52);
                    offset.min(60 * 52 - offset) * 2 <= 52
                };

                x % 52 == 0 || is_close(1) || is_close(-1)
            }
        }
    }
}

/**************************************************************************************************/

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_the_names() {
        assert_eq!(
            Template::from_name("user_h_isometric_5mm_black"),
            Template::Isometric
        );
        assert_eq!(Template::from_name("style_h_5mm_grid"), Template::Square);
        assert_eq!(Template::from_name(""), Template::Square);
    }

    #[test]
    fn has_the_lines_of_the_files() {
        let has = |template: Template, x, y| template.has_line(x, y, (1872, 1404));
        assert!(has(Template::Isometric, 104, 702) && has(Template::Isometric, 130, 717));
        assert!(has(Template::Isometric, 52, 5) && !has(Template::Isometric, 130, 702));
        assert!(has(Template::Square, 109, 5) && has(Template::Square, 5, 112));
        assert!(!has(Template::Square, 110, 113));
    }

    #[test]
    fn is_in_the_order_of_numbers() {
        assert!(Template::ALL.iter().enumerate().all(|(i, &template)| template as usize == i));
    }
}

/**************************************************************************************************/
